// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que va haciendo una IA, para leerlo de un vistazo: una ventanita por paso, con lo que importa a la vista y el resto
//! a un toque. Vale igual para el chat y para lo que hace un agente por dentro.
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

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::piezas::fijo;
use super::{AvisoHilo, Conversacion};
use crate::charla::{Paso, Pieza};
use crate::hilo::{Estado, glifo};
use crate::motor::herramienta::{Clase, describe};
use crate::motor::texto;
use crate::piezas::{Pulsable as _, boton, ruta_corta};
use crate::tema::ConTintes as _;
use imagen::DeDonde;
pub(super) use imagen::Miniaturas;
pub(super) use juntos::Tandas;
use juntos::{Familia, Tanda};
pub use leido::sitio_de;

/// Lo alto que es lo abierto, antes de moverse por dentro.
const ABIERTA: Pixels = px(420.);
/// Lo que se dibuja como mucho de un archivo abierto aquí. Entero, en su propia ventana.
const TOPE_LINEAS: usize = 400;

/// Con menos ancho que esto, de cada paso solo queda lo que lo distingue de los demás.
const JUSTA: Pixels = px(440.);

/// Entre las abiertas, la línea de una tanda se apunta desde el final: el número de su primer paso es del paso.
fn clave(tanda: Tanda) -> usize {
    usize::MAX - 1 - tanda.primero
}

// ---------------------------------------------------------------------------------------------
// Las tandas: qué se junta y qué se ve

impl Conversacion {
    /// Si esa pieza lleva encima la línea de su tanda, y si ella misma se ve.
    pub(super) fn en_su_tanda(&mut self, ix: usize) -> (Option<Tanda>, bool) {
        self.repasa_las_tandas();
        let Some(tanda) = self.tandas.la_de(ix) else { return (None, true) };
        let abierta = self.las_abiertas().contains(&clave(tanda));
        let ahora = ix == tanda.ultimo && self.es_lo_de_ahora(tanda);
        // Una orden que falla no se esconde nunca.
        let falla = tanda.familia == Familia::Ordenes
            && matches!(&self.la_charla().piezas[ix], Pieza::Paso(paso) if ha_fallado(paso));
        (Some(tanda).filter(|tanda| tanda.primero == ix), abierta || ahora || falla)
    }

    fn repasa_las_tandas(&mut self) {
        let mut tandas = std::mem::take(&mut self.tandas);
        tandas.al_dia(self.a_quien_se_mira(), &self.la_charla().piezas);
        self.tandas = tandas;
    }

    /// Sigue en ello, y detrás no hay más que lo que piensa.
    fn es_lo_de_ahora(&self, tanda: Tanda) -> bool {
        let detras = &self.la_charla().piezas[tanda.ultimo + 1..];
        self.sigue_lo_que_se_ve() && detras.iter().all(|pieza| matches!(pieza, Pieza::Pensado { .. }))
    }

    /// Ha llegado algo nuevo, o se ha acabado: la última tanda puede haberse juntado o plegado.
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

    pub(super) fn linea_de_la_tanda(&self, tanda: Tanda, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let (dicho, nombres, mal) = juntos::dicho(tanda, &self.la_charla().piezas);
        let abierta = self.las_abiertas().contains(&clave(tanda));
        let icono = match tanda.familia {
            Familia::Mira => IconName::Files,
            Familia::Internet => IconName::Globe,
            Familia::Ordenes => IconName::SquareTerminal,
        };
        let ahora = self.es_lo_de_ahora(tanda);
        div()
            .id(("tanda", tanda.primero))
            .pulsable(if abierta { format!("Plegar: {dicho}") } else { format!("Ver uno a uno: {dicho}") })
            .aria_expanded(abierta)
            .h_flex()
            .gap_2()
            .h(px(28.))
            .mx(px(-8.))
            .px_2()
            .rounded(px(7.))
            .text_sm()
            .cursor_pointer()
            .hover(|fila| fila.bg(t.roce()))
            .child(self.dibujo(icono, ahora, cx))
            .child(
                div()
                    .flex_none()
                    .text_color(if ahora { t.lana() } else { t.lana_media() })
                    .child(self.marcado.llano(dicho, cx).con_mano(true)),
            )
            .child(div().min_w_0().truncate().text_color(t.lana_tenue()).child(self.marcado.llano(nombres, cx).con_mano(true)))
            .when(mal > 0, |fila| {
                let dicho = if mal == 1 { "Uno ha fallado".to_string() } else { format!("{mal} han fallado") };
                fila.child(div().flex_none().text_color(t.grana()).child(dicho))
            })
            .child(self.flecha(abierta, cx))
            .on_click(cx.listener(move |este, _, _, cx| {
                if !este.marcado.ha_arrastrado() {
                    este.abre_la_tanda(tanda, cx);
                }
            }))
            .into_any_element()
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
        match describe(&paso.nombre, &paso.entrada).clase {
            Clase::Web => self.de_internet(ix, paso, cx),
            Clase::Busqueda => self.buscado(ix, paso, cx),
            Clase::Orden => self.orden(ix, paso, cx),
            Clase::Lectura if imagen::es_imagen(ruta_de(paso)) => self.imagen_leida(ix, paso, cx),
            Clase::Lectura => self.leido(ix, paso, cx),
            Clase::Edicion => self.cambiado(ix, paso, cx),
            _ => self.otro_paso(ix, paso, cx),
        }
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
        div().v_flex().rounded(px(9.)).border_1().border_color(t.hebra()).bg(t.hondo()).overflow_hidden()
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
        let abierta = self.las_abiertas().contains(&ix);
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
                    .on_click(cx.listener(move |este, _, _, cx| {
                        if !este.marcado.ha_arrastrado() {
                            este.cambia_abierta(ix, cx);
                        }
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
                let suya = |pieza: &Pieza| matches!(pieza, Pieza::Paso(paso) if paso.id == id);
                if let Some(ix) = este.la_charla().piezas.iter().rposition(suya) {
                    este.la_lista().clone().update(cx, |lista, cx| {
                        lista.remeasure_items(ix..ix + 1, cx);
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
        let t = cx.t();
        div()
            .h_flex()
            .items_end()
            .gap_3()
            .px_3()
            .pb_3()
            .child(
                img(mini.imagen.clone())
                    .w(px(mini.ancho))
                    .h(px(mini.alto))
                    .flex_none()
                    .rounded(px(6.))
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
