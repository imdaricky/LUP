// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que va haciendo una IA, para leerlo de un vistazo: un renglón por cada tramo de trabajo, con sus imágenes debajo. Al
//! abrirlo salen los pasos y, al pulsar uno, su ventanita. Vale igual para el chat y para lo que hace un agente por dentro.
//!
//! Lo que se entiende de cada cosa está en `leido`, los colores del código en `colores` y qué se junta en `juntos`. Las
//! imágenes, en `conversacion::imagenes`. Aquí, en qué orden se dibuja y lo que tienen en común.

mod buscado;
mod codigo;
mod colores;
mod cuanto;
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
use crate::charla::Paso;
use crate::efectos;
use crate::hilo::{Estado, glifo};
use crate::idioma::t;
use crate::imagenes::es_imagen;
use crate::motor::herramienta::{Clase, describe};
use crate::motor::texto;
use crate::piezas::{Pulsable as _, boton, duracion, ruta_corta};
use crate::red;
use crate::tema::{ConTintes as _, esquina};
pub(in crate::conversacion) use cuanto::DeAhora;
pub(super) use juntos::{Tanda, Tandas};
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

/// Y que un paso de una tanda tenga sacada su ventanita, desde la mitad.
fn sacada(ix: usize) -> usize {
    usize::MAX / 2 - ix
}

/// Los que se ven en una ventanita, con su principio a la vista. Los demás ya son un renglón que se abre.
fn tiene_ventanita(clase: Clase) -> bool {
    matches!(clase, Clase::Web | Clase::Busqueda | Clase::Orden | Clase::Lectura | Clase::Edicion)
}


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

    /// Con otro tamaño de letra, todo ocupa otra cosa.
    pub fn cambia_la_letra(&mut self, cx: &mut Context<Self>) {
        let cuantas = self.la_charla().piezas.len();
        self.la_lista().clone().update(cx, |lista, cx| {
            lista.remeasure_items(0..cuantas, cx);
        });
        cx.notify();
    }

    /// Ha cambiado lo que ocupa esa pieza, o el renglón de su tramo, que va en la primera.
    pub(super) fn remide_su_tramo(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.repasa_las_tandas();
        let (desde, hasta) = self.tandas.la_de(ix).map_or((ix, ix), |tanda| (tanda.primero, tanda.ultimo));
        let hasta = (hasta + 1).min(self.la_charla().piezas.len());
        self.la_lista().clone().update(cx, |lista, cx| {
            lista.remeasure_items(desde..hasta, cx);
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


    /// El renglón de un tramo y, debajo, las imágenes que han salido en él.
    pub(super) fn linea_de_la_tanda(&mut self, tanda: Tanda, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let abierta = self.las_abiertas().contains(&clave(tanda));
        // Al dibujarse solo para copiar, nada puede moverse.
        let ahora = self.es_lo_de_ahora(tanda) && !self.marcado.leyendo();
        let hecho = juntos::dicho(tanda, &self.la_charla().piezas);
        let espera = self.se_ve_lo_hablado() && self.estado == Estado::Espera;
        let dicho = match ahora {
            true if espera => t!("Esperando a que le digas").into(),
            true => juntos::ahora(tanda, &self.la_charla().piezas),
            false => hecho.dicho,
        };
        let lleva = if ahora && !espera { self.lleva_en_ello(tanda) } else { None };
        let imagenes = self.imagenes_de(tanda, cx);
        let detalle = |dicho: String| div().flex_none().text_sm().text_color(t.lana_tenue()).child(dicho);
        let (pone, quita) = hecho.cuenta;
        let renglon = div()
            .id(("tanda", tanda.primero))
            .pulsable(if abierta { t!("Plegar: {dicho}") } else { t!("Ver paso a paso: {dicho}") })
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
                let dicho = if hecho.mal == 1 { t!("Uno falló").to_string() } else { t!("{} fallaron", hecho.mal) };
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
            Clase::Lectura if es_imagen(ruta_de(paso)) => self.imagen_leida(ix, paso, cx),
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
            .pulsable(t!("Ver: {} {}", que.verbo, que.objeto))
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

    pub(super) fn flecha(&self, abierta: bool, cx: &App) -> Icon {
        let icono = if abierta { IconName::ChevronDown } else { IconName::ChevronRight };
        Icon::new(icono).xsmall().text_color(cx.t().lana_tenue())
    }

    /// La ventanita de un paso: su línea de arriba y, debajo, lo que se le ponga.
    fn ventanita(&self, cx: &App) -> Div {
        let t = cx.t();
        div().v_flex().rounded(crate::tema::esquina(9.)).bg(t.hundido()).overflow_hidden()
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
                fila.pulsable(format!("{} {verbo} {objeto}", if abierta { t!("Plegar:") } else { t!("Ver:") }))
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

    /// Solo si no ha salido como se esperaba. Mientras sigue, lo que lleva si se hace esperar.
    fn como_ha_ido(&self, paso: &Paso, cx: &App) -> Option<Div> {
        let t = cx.t();
        if let Some(lleva) = self.lleva_el_paso(paso) {
            return Some(div().flex_none().text_color(t.lana_tenue()).child(duracion(lleva)));
        }
        let (dicho, color) = match paso.resultado.as_ref()? {
            fin if fin.es_un_no() => (t!("Has dicho que no"), t.lana_tenue()),
            fin if fin.error => (t!("Ha fallado"), t.grana()),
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
        let ruta = red::desde(&self.hilo.proyecto, ruta).filter(|ruta| ruta.is_file())?;
        let abre = boton(("abre", ix), IconName::SquareArrowOutUpRight, t!("Abrir el archivo")).xsmall().on_click(cx.listener(
            move |_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(AvisoHilo::Archivo(ruta.clone(), None));
            },
        ));
        Some(div().flex_none().opacity(0.).group_hover("paso", |boton| boton.opacity(1.)).child(abre))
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
        let suya = self.la_del_paso(ix, cx);
        let abre = self.abre_el_archivo(ix, &ruta, cx);
        self.ventanita(cx)
            .child(self.cabeza(ix, paso, IconName::Image, false, (t!("Mira"), nombre, self.carpeta_de(&ruta)), cx).children(abre))
            .children(suya.map(|(una, mini)| self.marco_de(una, &mini, cx)))
            .into_any_element()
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
                            marco.child(self.todo("ayudante", ix).child(fijo(hecho, t.lana_media(), cx)))
                        })
                        .when_some(salida, |marco, salida| {
                            let color = if ha_fallado(paso) { t.grana() } else { t.lana_media() };
                            marco.child(self.todo("salida", ix).child(fijo(self.marcado.llano(salida.to_string(), cx), color, cx)))
                        }),
                )
            })
            .into_any_element()
    }
}
