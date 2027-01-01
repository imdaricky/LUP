// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que va haciendo una IA, para leerlo de un vistazo: un renglón por cada tramo de trabajo, con sus imágenes debajo. Al
//! abrirlo salen los pasos y, al pulsar uno, su ventanita. Vale igual para el chat y para lo que hace un agente por dentro.
//!
//! Lo que se entiende de cada cosa está en `leido`, los colores del código en `colores`, qué se junta en `juntos` y las
//! imágenes en `imagen`. Aquí, en qué orden se dibuja y lo que tienen en común.

mod buscado;
mod codigo;
mod colores;
mod imagen;
mod juntos;
mod leido;
mod terminal;
mod web;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::piezas::fijo;
use super::{Adjunto, AvisoHilo, Conversacion};
use crate::charla::{Paso, Pieza};
use crate::efectos;
use crate::hilo::{Estado, glifo};
use crate::motor::herramienta::{Cambio, Clase, Como, cambios, describe};
use crate::motor::texto;
use crate::piezas::{Pulsable as _, boton, duracion, ruta_corta};
use crate::tema::{ConTintes as _, esquina};
use imagen::{DeDonde, es_dibujo, es_imagen};
pub(super) use imagen::Miniaturas;
pub(super) use juntos::Tandas;
use juntos::Tanda;
pub use leido::sitio_de;

/// Lo alto que es lo abierto, antes de moverse por dentro.
const ABIERTA: Pixels = px(420.);
/// Lo que se dibuja como mucho de un archivo abierto aquí. Entero, en su propia ventana.
const TOPE_LINEAS: usize = 400;

/// Con menos ancho que esto, de cada paso solo queda lo que lo distingue de los demás.
const JUSTA: Pixels = px(440.);

/// Las imágenes que se ven de un tramo sin abrirlo. De más, se dice cuántas faltan.
const IMAGENES: usize = 4;

/// Entre las abiertas, la línea de una tanda se apunta desde el final: el número de su primer paso es del paso.
fn clave(tanda: Tanda) -> usize {
    usize::MAX - 1 - tanda.primero
}

/// Y que un paso de una tanda tenga sacada su ventanita, desde la mitad.
fn sacada(ix: usize) -> usize {
    usize::MAX / 2 - ix
}

/// Los que se ven en una ventanita, con su principio a la vista. Los demás ya son un renglón que se abre.
fn tiene_ventanita(clase: Clase) -> bool {
    matches!(clase, Clase::Web | Clase::Busqueda | Clase::Orden | Clase::Lectura | Clase::Edicion)
}

/// Desde cuándo está con el tramo de ahora: el número de su primer paso, y cuándo empezó.
#[derive(Default)]
pub(in crate::conversacion) struct DeAhora(Option<(usize, Instant)>);

// ---------------------------------------------------------------------------------------------
// Las tandas: qué se junta y qué se ve

impl Conversacion {
    /// Si esa pieza lleva encima el renglón de su tramo, y si ella misma se ve.
    pub(super) fn en_su_tanda(&mut self, ix: usize) -> (Option<Tanda>, bool) {
        self.repasa_las_tandas();
        let Some(tanda) = self.tandas.la_de(ix) else { return (None, true) };
        // Lo que piensa sin hacer nada se dice mientras dura, y después no ocupa sitio.
        if tanda.solo_piensa() && !self.es_lo_de_ahora(tanda) {
            return (None, false);
        }
        (Some(tanda).filter(|tanda| tanda.primero == ix), self.las_abiertas().contains(&clave(tanda)))
    }

    fn repasa_las_tandas(&mut self) {
        let mut tandas = std::mem::take(&mut self.tandas);
        tandas.al_dia(self.a_quien_se_mira(), &self.la_charla().piezas);
        self.tandas = tandas;
    }

    /// Sigue en ello, y detrás no hay nada.
    fn es_lo_de_ahora(&self, tanda: Tanda) -> bool {
        self.sigue_lo_que_se_ve() && tanda.ultimo + 1 == self.la_charla().piezas.len()
    }

    /// Ha llegado algo nuevo, o se ha acabado: el último tramo puede haber crecido.
    pub(super) fn remide_las_tandas(&mut self, cx: &mut Context<Self>) {
        self.repasa_las_tandas();
        let Some(desde) = self.tandas.de_las_ultimas() else { return };
        let cuantas = self.la_charla().piezas.len();
        self.la_lista().clone().update(cx, |lista, cx| {
            lista.remeasure_items(desde..cuantas, cx);
        });
    }

    fn abre_la_tanda(&mut self, tanda: Tanda, cx: &mut Context<Self>) {
        if !self.las_abiertas_mut().remove(&clave(tanda)) {
            self.las_abiertas_mut().insert(clave(tanda));
        }
        self.la_lista().clone().update(cx, |lista, cx| {
            lista.remeasure_items(tanda.primero..tanda.ultimo + 1, cx);
        });
        cx.notify();
    }

    /// Con un solo paso, al abrir el renglón sale su ventanita; con más, primero la lista.
    fn va_en_la_lista(&self, ix: usize) -> bool {
        self.tandas.la_de(ix).is_some_and(|tanda| tanda.pasos > 1)
    }

    /// Saca la ventanita de un paso de la lista, o la guarda.
    fn saca(&mut self, ix: usize, cx: &mut Context<Self>) {
        if !self.las_abiertas_mut().remove(&sacada(ix)) {
            self.las_abiertas_mut().insert(sacada(ix));
        }
        self.la_lista().clone().update(cx, |lista, cx| {
            lista.remeasure_items(ix..ix + 1, cx);
        });
        cx.notify();
    }

    /// Los segundos que lleva con el tramo de ahora.
    fn lleva_en_ello(&mut self, tanda: Tanda) -> u64 {
        if let Some(agente) = self.a_quien_se_mira().and_then(|id| self.agentes.el(id)) {
            return agente.lleva().as_secs();
        }
        let (_, desde) = match self.de_ahora.0 {
            Some(sabido) if sabido.0 == tanda.primero => sabido,
            _ => *self.de_ahora.0.insert((tanda.primero, Instant::now())),
        };
        desde.elapsed().as_secs()
    }

    /// El renglón de un tramo y, debajo, las imágenes que han salido en él.
    pub(super) fn linea_de_la_tanda(&mut self, tanda: Tanda, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let abierta = self.las_abiertas().contains(&clave(tanda));
        // Al dibujarse solo para copiar, nada puede moverse.
        let ahora = self.es_lo_de_ahora(tanda) && !self.marcado.leyendo();
        let hecho = juntos::dicho(tanda, &self.la_charla().piezas);
        let espera = self.se_ve_lo_hablado() && self.estado == Estado::Espera;
        let dicho = match ahora {
            true if espera => "Esperando a que le digas".into(),
            true => juntos::ahora(tanda, &self.la_charla().piezas),
            false => hecho.dicho,
        };
        let lleva = ahora.then(|| self.lleva_en_ello(tanda)).filter(|segundos| *segundos > 0);
        let imagenes = self.imagenes_de(tanda, cx);
        let detalle = |dicho: String| div().flex_none().text_sm().text_color(t.lana_tenue()).child(dicho);
        let (pone, quita) = hecho.cuenta;
        let renglon = div()
            .id(("tanda", tanda.primero))
            .pulsable(if abierta { format!("Plegar: {dicho}") } else { format!("Ver paso a paso: {dicho}") })
            .aria_expanded(abierta)
            .h_flex()
            .gap_2()
            .h(px(30.))
            .mx(px(-8.))
            .px_2()
            .rounded(esquina(7.))
            .cursor_pointer()
            .text_color(t.lana_media())
            .hover(|fila| fila.bg(t.roce()).text_color(t.lana()))
            .map(|fila| {
                if !ahora {
                    return fila.child(div().min_w_0().truncate().child(self.marcado.llano(dicho, cx).con_mano(true)));
                }
                let estado = if espera { Estado::Espera } else { Estado::Trabaja };
                let color = if espera { t.azul_letra() } else { t.azul() };
                fila.child(glifo(estado, color, cx)).child(efectos::reluce(dicho.into(), cx))
            })
            .children(lleva.map(|segundos| detalle(duracion(segundos))))
            .when(!ahora && (pone, quita) != (0, 0), |fila| fila.child(detalle(format!("+{pone} −{quita}"))))
            .when(!ahora && hecho.mal > 0, |fila| {
                let dicho = if hecho.mal == 1 { "Uno falló".to_string() } else { format!("{} fallaron", hecho.mal) };
                fila.child(detalle(dicho).text_color(t.grana()))
            })
            .child(self.flecha(abierta, cx))
            .on_click(cx.listener(move |este, _, _, cx| {
                if !este.marcado.ha_arrastrado() {
                    este.abre_la_tanda(tanda, cx);
                }
            }));
        div().v_flex().child(renglon).children(imagenes).into_any_element()
    }

    /// Lo ancho que es lo hablado.
    fn cabe_de_ancho(&self) -> f32 {
        const LADOS: f32 = 40.;
        self.hueco.map_or(imagen::ANCHA, |hueco| f32::from(hueco.size.width) - LADOS).clamp(120., imagen::ANCHA)
    }

    /// Las imágenes que ha mirado, dibujado o mandado en ese tramo, a la vista sin abrir nada. Una, a todo lo ancho; si
    /// hay más, de dos en dos.
    fn imagenes_de(&mut self, tanda: Tanda, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut suyas: Vec<(String, PathBuf, Option<String>)> = vec![];
        for paso in juntos::los_pasos(tanda, &self.la_charla().piezas) {
            if paso.resultado.as_ref().is_none_or(|fin| fin.error) {
                continue;
            }
            for (ix, (ruta, dibujo)) in imagenes_de_un_paso(paso).into_iter().enumerate() {
                let ruta = self.hilo.proyecto.join(ruta);
                // La misma vuelta a mirar es una, y vale cómo ha quedado.
                suyas.retain(|(_, otra, _)| *otra != ruta);
                suyas.push((format!("{}{SEPARA}{ix}", paso.id), ruta, dibujo));
            }
        }
        let sobran = suyas.len().saturating_sub(IMAGENES);
        let listas: Vec<(PathBuf, imagen::Miniatura)> = suyas
            .into_iter()
            .skip(sobran)
            .filter_map(|(id, ruta, dibujo)| {
                let de = dibujo.map_or_else(|| DeDonde::Archivo(ruta.clone()), DeDonde::Escrito);
                Some((ruta, self.miniatura(&id, |_| de, cx)?))
            })
            .collect();
        if listas.is_empty() {
            return None;
        }
        let (t, cabe) = (cx.t(), self.cabe_de_ancho());
        let (sola, moverse) = (listas.len() == 1, !cx.reduce_motion() && !self.marcado.leyendo());
        let cada = if sola { cabe } else { ((cabe - 8.) / 2.).floor() };
        let una = |(ix, (ruta, mini)): (usize, (PathBuf, imagen::Miniatura))| {
            let encoge = (cada / mini.ancho).min(1.);
            let nombre = crate::motor::herramienta::nombre_de_archivo(&ruta.to_string_lossy());
            let caja = div()
                .id(("imagen-de", tanda.primero * 16 + ix))
                .pulsable(format!("Abrir {nombre}"))
                .flex_none()
                .cursor_pointer()
                .rounded(esquina(14.))
                .overflow_hidden()
                .border_1()
                .border_color(t.hebra())
                .hover(|caja| caja.border_color(t.hebra_fuerte()))
                .child(
                    img(mini.imagen)
                        .w(px((mini.ancho * encoge).floor()))
                        .h(px((mini.alto * encoge).floor()))
                        .rounded(esquina(13.)),
                )
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(AvisoHilo::Archivo(ruta.clone(), None))));
            if !moverse {
                return caja.into_any_element();
            }
            // Aparecen con suavidad (de «FadeContent»), y solo la primera vez que se ven.
            let entra = Animation::new(Duration::from_millis(320));
            caja.with_animation(("entra", tanda.primero * 16 + ix), entra, |caja, va| caja.opacity(efectos::frena(va))).into_any_element()
        };
        let cuantas = (sobran > 0).then(|| {
            let dicho = if sobran == 1 { "Y una más, al abrirlo".to_string() } else { format!("Y {sobran} más, al abrirlo") };
            div().w_full().text_sm().text_color(t.lana_tenue()).child(dicho)
        });
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(px(8.))
                .pt_2()
                .pb_1()
                .children(listas.into_iter().enumerate().map(una))
                .children(cuantas)
                .into_any_element(),
        )
    }

    /// Apunta las imágenes de lo que se acaba de mandar, para enseñarlas con ello.
    pub(super) fn apunta_las_mandadas(&mut self, adjuntos: &[Adjunto]) {
        if let (Some(Pieza::Persona { texto, cuando: Some(cuando), .. }), false) = (self.charla.piezas.last(), adjuntos.is_empty()) {
            self.mandadas.insert((*cuando, texto.clone()), adjuntos.to_vec());
        }
    }

    /// Las que mandó la persona con ese mensaje, si fue desde aquí.
    pub(super) fn las_mandadas(&self, ix: usize, cx: &App) -> Option<Div> {
        let Some(Pieza::Persona { texto, cuando: Some(cuando), .. }) = self.la_charla().piezas.get(ix) else { return None };
        let suyas = self.mandadas.get(&(*cuando, texto.clone()))?;
        let borde = cx.t().hebra();
        Some(div().flex().flex_wrap().gap_2().children(suyas.iter().map(|una| {
            div().rounded(esquina(10.)).overflow_hidden().border_1().border_color(borde).child(
                img(una.0.clone()).h(px(170.)).max_w(px(340.)).object_fit(ObjectFit::Contain).rounded(esquina(9.)),
            )
        })))
    }
}

/// Entre el número de un paso y el de su imagen.
const SEPARA: char = '#';

/// Las rutas de las imágenes que salen en un paso y, si la ha dibujado él, su dibujo.
fn imagenes_de_un_paso(paso: &Paso) -> Vec<(String, Option<String>)> {
    let ruta = ruta_de(paso);
    if paso.nombre == "SendUserFile" {
        let archivos = paso.entrada["files"].as_array().into_iter().flatten().filter_map(|uno| uno.as_str());
        return archivos.filter(|ruta| es_imagen(ruta)).map(|ruta| (ruta.to_string(), None)).collect();
    }
    match describe(&paso.nombre, &paso.entrada).clase {
        Clase::Lectura if es_imagen(ruta) => vec![(ruta.into(), None)],
        Clase::Edicion => match cambios(&paso.nombre, &paso.entrada).as_slice() {
            [Cambio { ruta, como: Como::Reescribe, .. }] if es_dibujo(ruta) => {
                vec![(ruta.clone(), Some(texto(&paso.entrada, "content").into()))]
            }
            _ => vec![],
        },
        _ => vec![],
    }
}

// ---------------------------------------------------------------------------------------------
// Un paso

fn ha_fallado(paso: &Paso) -> bool {
    paso.resultado.as_ref().is_some_and(|fin| fin.error && !fin.es_un_no())
}

/// El archivo del que habla, con la barra de siempre.
fn ruta_de(paso: &Paso) -> &str {
    match texto(&paso.entrada, "file_path") {
        "" => texto(&paso.entrada, "notebook_path"),
        ruta => ruta,
    }
}

impl Conversacion {
    /// Cada clase de paso, a su manera. Lo que no tiene una, con su línea de siempre.
    pub(super) fn paso(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let clase = describe(&paso.nombre, &paso.entrada).clase;
        // Quien copia un solo paso lo quiere entero, aunque en la lista sea un renglón.
        let entero = self.marcado.leyendo() && self.las_abiertas().contains(&ix);
        if tiene_ventanita(clase) && self.va_en_la_lista(ix) && !self.las_abiertas().contains(&sacada(ix)) && !entero {
            return self.en_un_renglon(ix, paso, clase, cx);
        }
        match clase {
            Clase::Web => self.de_internet(ix, paso, cx),
            Clase::Busqueda => self.buscado(ix, paso, cx),
            Clase::Orden => self.orden(ix, paso, cx),
            Clase::Lectura if imagen::es_imagen(ruta_de(paso)) => self.imagen_leida(ix, paso, cx),
            Clase::Lectura => self.leido(ix, paso, cx),
            Clase::Edicion => self.cambiado(ix, paso, cx),
            _ => self.otro_paso(ix, paso, cx),
        }
    }

    /// Un paso de la lista, con su ventanita guardada.
    fn en_un_renglon(&self, ix: usize, paso: &Paso, clase: Clase, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let que = describe(&paso.nombre, &paso.entrada);
        let icono = match clase {
            Clase::Orden => IconName::SquareTerminal,
            Clase::Edicion => IconName::PencilLine,
            Clase::Busqueda => IconName::TextSearch,
            Clase::Web => IconName::Globe,
            _ if es_imagen(ruta_de(paso)) => IconName::Image,
            _ => IconName::File,
        };
        let ahora = paso.resultado.is_none() && self.sigue_lo_que_se_ve();
        let hace = self.marcado.trozo(format!("{} {}", que.verbo, que.objeto).trim_end().to_string());
        let objeto = hace.pinta(que.verbo.len() + 1, que.objeto.clone(), cx).con_mano(true);
        let verbo = hace.pinta(0, que.verbo.clone(), cx).con_mano(true);
        div()
            .id(("en-la-lista", ix))
            .pulsable(format!("Ver: {} {}", que.verbo, que.objeto))
            .aria_expanded(false)
            .h_flex()
            .gap_2()
            .h(px(28.))
            .px_2()
            .rounded(esquina(7.))
            .text_sm()
            .cursor_pointer()
            .hover(|fila| fila.bg(t.roce()))
            .child(self.dibujo(icono, ahora, cx))
            .child(div().flex_none().text_color(t.lana_tenue()).child(verbo))
            .child(div().min_w_0().truncate().text_color(t.lana_media()).child(objeto))
            .children(self.como_ha_ido(paso, cx))
            .child(self.flecha(false, cx))
            .on_click(cx.listener(move |este, _, _, cx| {
                if !este.marcado.ha_arrastrado() {
                    este.saca(ix, cx);
                }
            }))
            .into_any_element()
    }

    /// Se lee en una columna muy estrecha, como con el esquema al lado en una ventana pequeña.
    pub(super) fn va_justa(&self) -> bool {
        self.hueco.is_some_and(|hueco| hueco.size.width < JUSTA)
    }

    /// El icono de lo que hace o, mientras lo hace, la hebra que se mueve.
    fn dibujo(&self, icono: IconName, ahora: bool, cx: &App) -> AnyElement {
        let t = cx.t();
        // Al dibujarse solo para copiar, nada puede moverse.
        if ahora && !self.marcado.leyendo() {
            return div().w(px(22.)).flex_none().child(glifo(Estado::Trabaja, Estado::Trabaja.color(&t), cx)).into_any_element();
        }
        div()
            .h_flex()
            .justify_center()
            .w(px(22.))
            .flex_none()
            .child(Icon::new(icono).small().text_color(t.lana_tenue()))
            .into_any_element()
    }

    fn flecha(&self, abierta: bool, cx: &App) -> Icon {
        let icono = if abierta { IconName::ChevronDown } else { IconName::ChevronRight };
        Icon::new(icono).xsmall().text_color(cx.t().lana_tenue())
    }

    /// La ventanita de un paso: su línea de arriba y, debajo, lo que se le ponga.
    fn ventanita(&self, cx: &App) -> Div {
        let t = cx.t();
        div().v_flex().rounded(crate::tema::esquina(9.)).border_1().border_color(t.hebra()).bg(t.hondo()).overflow_hidden()
    }

    /// La línea de arriba: qué hace y con qué. Al pulsarla se abre o se pliega lo de debajo.
    fn cabeza(
        &self,
        ix: usize,
        paso: &Paso,
        icono: IconName,
        se_abre: bool,
        (verbo, objeto, detras): (&str, String, Option<String>),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = cx.t();
        let ahora = paso.resultado.is_none() && self.sigue_lo_que_se_ve();
        // En la lista, su cabeza la guarda otra vez; suelta, enseña lo que falta.
        let de_la_lista = self.va_en_la_lista(ix);
        let se_abre = se_abre || de_la_lista;
        let abierta = de_la_lista || self.las_abiertas().contains(&ix);
        let detras = detras.filter(|_| !self.va_justa());
        // Verbo y objeto son un solo texto: así se copia «Lee pan.md» y no dos trozos.
        let hace = self.marcado.trozo(format!("{verbo} {objeto}").trim_end().to_string());
        let nombre = hace.pinta(verbo.len() + 1, objeto.clone(), cx).con_mano(se_abre);
        let verbo_pintado = hace.pinta(0, verbo.to_string(), cx).con_mano(se_abre);
        div()
            .id(("paso", ix))
            .group("paso")
            .h_flex()
            .gap_2()
            .h(px(34.))
            .pl(px(9.))
            .pr_2()
            .text_sm()
            .when(se_abre, |fila| {
                fila.pulsable(format!("{} {verbo} {objeto}", if abierta { "Plegar:" } else { "Ver:" }))
                    .aria_expanded(abierta)
                    .cursor_pointer()
                    .hover(|fila| fila.bg(t.roce()))
                    .on_click(cx.listener(move |este, _, _, cx| match este.marcado.ha_arrastrado() {
                        true => {}
                        false if de_la_lista => este.saca(ix, cx),
                        false => este.cambia_abierta(ix, cx),
                    }))
            })
            .child(self.dibujo(icono, ahora, cx))
            .child(div().flex_none().text_color(t.lana_tenue()).child(verbo_pintado))
            .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).text_color(t.lana()).child(nombre))
            .children(detras.map(|detras| div().min_w_0().flex_shrink(4.).truncate().text_color(t.lana_tenue()).child(detras)))
            .child(div().flex_1())
            .children(self.como_ha_ido(paso, cx))
    }

    /// Solo si no ha salido como se esperaba.
    fn como_ha_ido(&self, paso: &Paso, cx: &App) -> Option<Div> {
        let t = cx.t();
        let (dicho, color) = match paso.resultado.as_ref()? {
            fin if fin.es_un_no() => ("Has dicho que no", t.lana_tenue()),
            fin if fin.error => ("Ha fallado", t.grana()),
            _ => return None,
        };
        Some(div().flex_none().text_color(color).child(self.marcado.llano(dicho, cx).con_mano(true)))
    }

    /// Lo que va debajo de lo que se ve: cuánto hay, y al pulsarlo sale.
    fn ver_mas(&self, ix: usize, dicho: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.t();
        div()
            .id(("ver-mas", ix))
            .pulsable(dicho.clone())
            .h_flex()
            .flex_none()
            .h(px(28.))
            .px_3()
            .text_xs()
            .text_color(t.lana_tenue())
            .cursor_pointer()
            .hover(|fila| fila.text_color(t.lana()).bg(t.roce()))
            .child(dicho)
            .on_click(cx.listener(move |este, _, _, cx| este.cambia_abierta(ix, cx)))
    }

    /// Lleva al archivo entero. Sale al pasar por encima: en cada paso, sería ruido.
    fn abre_el_archivo(&self, ix: usize, ruta: &str, cx: &mut Context<Self>) -> Option<Div> {
        let ruta = self.hilo.proyecto.join(ruta);
        ruta.is_file().then(|| {
            div().flex_none().opacity(0.).group_hover("paso", |boton| boton.opacity(1.)).child(
                boton(("abre", ix), IconName::SquareArrowOutUpRight, "Abrir el archivo").xsmall().on_click(cx.listener(
                    move |_, _, _, cx| {
                        cx.stop_propagation();
                        cx.emit(AvisoHilo::Archivo(ruta.clone(), None));
                    },
                )),
            )
        })
    }

    /// La carpeta de un archivo, desde la del proyecto. Vacía si está en la primera.
    fn carpeta_de(&self, ruta: &str) -> Option<String> {
        let corta = ruta_corta(ruta, &self.hilo.proyecto).replace('\\', "/");
        corta.rsplit_once('/').map(|(carpeta, _)| carpeta.to_string()).filter(|carpeta| !carpeta.is_empty())
    }

    /// Una caja con todo, que se mueve por dentro si no cabe.
    fn todo(&self, id: &'static str, ix: usize) -> Stateful<Div> {
        div().id((id, ix)).w_full().max_h(ABIERTA).overflow_scroll()
    }

    // -----------------------------------------------------------------------------------------
    // Las imágenes

    fn imagen_leida(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let ruta = ruta_de(paso).to_string();
        let nombre = crate::motor::herramienta::nombre_de_archivo(&ruta);
        let esta = paso.resultado.as_ref().is_some_and(|fin| !fin.error);
        let mini = esta.then(|| self.miniatura(&paso.id, |este| DeDonde::Archivo(este.hilo.proyecto.join(&ruta)), cx)).flatten();
        let abre = self.abre_el_archivo(ix, &ruta, cx);
        self.ventanita(cx)
            .child(self.cabeza(ix, paso, IconName::Image, false, ("Mira", nombre, self.carpeta_de(&ruta)), cx).children(abre))
            .children(mini.map(|mini| self.marco_de(&mini, cx)))
            .into_any_element()
    }

    /// La imagen, lista, o nada mientras se abre. La primera vez la pide.
    fn miniatura(
        &mut self,
        id: &str,
        de: impl FnOnce(&Self) -> DeDonde,
        cx: &mut Context<Self>,
    ) -> Option<imagen::Miniatura> {
        if let Some(sabida) = self.miniaturas.0.get(id) {
            return sabida.clone();
        }
        self.miniaturas.0.insert(id.into(), None);
        let (que, id) = (de(self), id.to_string());
        let abre = cx.background_spawn(async move { imagen::abre(que) });
        cx.spawn(async move |este, cx| {
            let mini = abre.await;
            este.update(cx, |este, cx| {
                let Some(mini) = mini else { return };
                este.miniaturas.0.insert(id.clone(), Some(mini));
                let paso = id.split_once(SEPARA).map_or(id.as_str(), |(paso, _)| paso);
                let suya = |pieza: &Pieza| matches!(pieza, Pieza::Paso(otro) if otro.id == paso);
                if let Some(ix) = este.la_charla().piezas.iter().rposition(suya) {
                    // Se enseña en su paso o debajo del renglón de su tramo, que es el del primero.
                    este.repasa_las_tandas();
                    let (desde, hasta) = este.tandas.la_de(ix).map_or((ix, ix), |tanda| (tanda.primero, tanda.ultimo));
                    este.la_lista().clone().update(cx, |lista, cx| {
                        lista.remeasure_items(desde..hasta + 1, cx);
                    });
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        None
    }

    fn marco_de(&self, mini: &imagen::Miniatura, cx: &App) -> Div {
        /// Aquí va en pequeño: debajo del renglón ya está grande.
        const ANCHA: f32 = 320.;
        let (t, encoge) = (cx.t(), (ANCHA / mini.ancho).min(1.));
        div()
            .h_flex()
            .items_end()
            .gap_3()
            .px_3()
            .pb_3()
            .child(
                img(mini.imagen.clone())
                    .w(px((mini.ancho * encoge).floor()))
                    .h(px((mini.alto * encoge).floor()))
                    .flex_none()
                    .rounded(crate::tema::esquina(6.))
                    .border_1()
                    .border_color(t.hebra()),
            )
            .child(div().text_xs().text_color(t.lana_tenue()).child(format!("{} × {}", mini.mide.0, mini.mide.1)))
    }

    // -----------------------------------------------------------------------------------------
    // Lo demás

    /// Un paso sin ventanita: su línea y, al abrirla, lo que ha contestado.
    fn otro_paso(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let que = describe(&paso.nombre, &paso.entrada);
        let fin = paso.resultado.as_ref();
        let salida = fin.map(|fin| fin.texto.trim()).filter(|texto| !texto.is_empty());
        // Lo de un agente se ve entero en su sitio, no aquí plegado.
        let lleva_a = self.lleva_a(&paso.id);
        let hay_detalle = lleva_a || salida.is_some() || !paso.ayudante.is_empty();
        let abierto = hay_detalle && !lleva_a && self.las_abiertas().contains(&ix);
        let ahora = fin.is_none() && self.sigue_lo_que_se_ve();
        let icono = match que.clase {
            Clase::Encargo => IconName::Split,
            Clase::Lista => IconName::ListChecks,
            _ => IconName::Wrench,
        };
        let hace = self.marcado.trozo(format!("{} {}", que.verbo, que.objeto).trim_end().to_string());
        let objeto = hace.pinta(que.verbo.len() + 1, que.objeto, cx).con_mano(hay_detalle);
        let verbo = hace.pinta(0, que.verbo, cx).con_mano(hay_detalle);
        let renglon = self
            .renglon(ix, self.dibujo(icono, ahora, cx), hay_detalle, cx)
            .child(div().flex_none().text_color(t.lana_media()).child(verbo))
            .child(
                div().min_w_0().truncate().text_color(if fin.is_some() { t.lana_tenue() } else { t.lana() }).child(objeto),
            )
            .children(self.como_ha_ido(paso, cx))
            .when_some(paso.ayudante.last().filter(|_| fin.is_none() && !lleva_a), |fila, ultimo| {
                fila.child(div().min_w_0().truncate().text_color(t.lana_tenue()).child(ultimo.clone()))
            })
            .when(lleva_a, |fila| fila.child(self.flecha(false, cx)));
        div()
            .v_flex()
            .child(renglon)
            .when(abierto, |todo| {
                todo.child(
                    self.ventanita(cx)
                        .mt_1()
                        .mb_2()
                        .when(!paso.ayudante.is_empty(), |marco| {
                            let hecho = self.marcado.llano(paso.ayudante.join("\n"), cx);
                            marco.child(self.todo("ayudante", ix).child(fijo(hecho, t.lana_media())))
                        })
                        .when_some(salida, |marco, salida| {
                            let color = if ha_fallado(paso) { t.grana() } else { t.lana_media() };
                            marco.child(self.todo("salida", ix).child(fijo(self.marcado.llano(salida.to_string(), cx), color)))
                        }),
                )
            })
            .into_any_element()
    }
}
