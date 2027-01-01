// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que ya se habló: se trae al abrir el chat, se puede subir hasta el principio aunque haya empezado de nuevo o
//! resumido por el camino, y se distingue lo que la IA ya no recuerda.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Conversacion;
use super::ir::Ida;
use crate::charla::{Charla, Pieza};
use crate::guardado;
use crate::historial;
use crate::ias::Ia;
use crate::idioma::t;
use crate::resguardo::{self, Repuesto};
use crate::tema::ConTintes as _;
use crate::volver::antes::{Arriba, Traido, el_final, trae};

/// Lo que ya no recuerda se ve más tenue, pero se sigue leyendo bien. Al pasar por encima, como lo demás.
const OLVIDADO: f32 = 0.7;

/// Una raya fina con lo que quiere decir en medio.
pub(super) fn raya(dentro: impl IntoElement, cx: &App) -> Div {
    let t = cx.t();
    let raya = || div().flex_1().min_w(px(12.)).h(px(1.)).bg(t.hebra());
    div()
        .h_flex()
        .gap_3()
        .text_sm()
        .text_color(t.lana_tenue())
        .child(raya())
        .child(div().min_w_0().text_center().child(dentro))
        .child(raya())
}

impl Conversacion {
    /// Lee lo que ya se habló sin parar la ventana.
    pub(super) fn trae_lo_de_antes(&mut self, cx: &mut Context<Self>) {
        self.cargando = true;
        self.lee_lo_de_antes(0, cx);
    }

    /// Lo lee otra vez entero. Mientras tanto se sigue viendo lo que hay.
    pub(super) fn relee(&mut self, cx: &mut Context<Self>) {
        self.ida = Ida::default();
        self.lee_lo_de_antes(self.charla.piezas.len(), cx);
    }

    /// Lo que se trae va en lugar de las primeras piezas que haya.
    fn lee_lo_de_antes(&mut self, sobran: usize, cx: &mut Context<Self>) {
        let hilo = self.hilo.clone();
        let lee = cx.background_spawn(async move {
            if hilo.ia != Ia::Claude {
                let piezas = guardado::lee_charla(&guardado::sitio(), hilo.id);
                return (Traido { piezas, ..Traido::default() }, None, Repuesto::default());
            }
            // Si Claude la ha borrado, primero vuelve de la copia de Lup.
            let repuesto = resguardo::repone(&guardado::sitio(), &hilo);
            let sesion = hilo.sesion.unwrap_or_default();
            let donde = |sesion: &str| historial::archivo_de(&hilo.proyecto, sesion);
            let hasta = hilo.corte.as_ref().and_then(|corte| corte.antes_de.as_deref());
            let traido = el_final(&donde, &hilo.antes, &sesion, hasta);
            // Cortada por en medio, lo que ocupaba al final ya no es lo que ocupa.
            let lleva = if hilo.corte.is_none() { historial::lo_que_llevaba(&hilo.proyecto, &sesion) } else { None };
            (traido, lleva, repuesto)
        });
        cx.spawn(async move |este, cx| {
            let (traido, lleva, repuesto) = lee.await;
            este.update(cx, |este, cx| {
                este.cargando = false;
                este.llevaba(lleva, cx);
                // Si ya se ha empezado a hablar, lo nuevo va detrás.
                let Traido { piezas, desde, delante, arriba } = traido;
                let nuevas = std::mem::replace(&mut este.charla, Charla::con(piezas)).piezas;
                este.se_corren(sobran, este.charla.piezas.len(), cx);
                este.charla.piezas.extend(nuevas.into_iter().skip(sobran));
                este.textos.clear();
                let cuantas = este.charla.piezas.len();
                este.lista.update(cx, |lista, cx| {
                    lista.reset(cuantas, cx);
                    lista.scroll_to_end(cx);
                });
                este.ida.arriba = arriba;
                este.ha_llegado_lo_de_antes(desde, delante, cx);
                este.ha_vuelto_la_copia(&repuesto, cx);
                este.es_de_otro_dia(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Un trozo más hacia arriba. Lo que se está leyendo no se mueve: lo nuevo sale por encima.
    fn trae_mas(&mut self, cx: &mut Context<Self>) {
        if self.ida.subiendo {
            return;
        }
        let Some(arriba) = self.ida.arriba.clone() else { return };
        self.ida.subiendo = true;
        cx.notify();
        let (proyecto, pide) = (self.hilo.proyecto.clone(), arriba.clone());
        let lee = cx.background_spawn(async move {
            let donde = |sesion: &str| historial::archivo_de(&proyecto, sesion);
            trae(&donde, pide, historial::COLA_CHARLA)
        });
        cx.spawn(async move |este, cx| {
            let traido = lee.await;
            este.update(cx, |este, cx| {
                este.ida.subiendo = false;
                // Mientras se leía se ha ido a otro mensaje, o se ha vuelto a leer entero: esto ya no va aquí.
                if este.ida.arriba.as_ref() == Some(&arriba) {
                    este.pon_encima(traido, &arriba, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pon_encima(&mut self, traido: Traido, venia: &Arriba, cx: &mut Context<Self>) {
        let cuantas = traido.piezas.len();
        // Si va justo encima de lo que se trajo del final, es todo lo mismo.
        if self.ida.delante == 0 && venia.es_de(self.hilo.sesion.as_deref().unwrap_or_default()) {
            (self.ida.desde, self.ida.delante) = (traido.desde, traido.delante);
        } else {
            self.ida.delante += cuantas;
        }
        self.ida.arriba = traido.arriba;
        self.charla.piezas.splice(..0, traido.piezas);
        self.textos.clear();
        self.se_corren(0, cuantas, cx);
        self.lista.update(cx, |lista, cx| {
            lista.prepend(cuantas, cx);
        });
    }

    /// Encima de lo primero que se ve, si aún hay más.
    pub(super) fn mas_arriba(&self, ix: usize, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if ix > 0 || !self.se_ve_lo_hablado() || self.ida.arriba.is_none() {
            return None;
        }
        let nombre = if self.ida.subiendo { t!("Trayendo lo de antes") } else { t!("Ver lo de antes") };
        let boton = Button::new("lo-de-antes")
            .ghost()
            .small()
            .icon(Icon::new(IconName::ArrowUp))
            .label(nombre)
            .on_click(cx.listener(|este, _, _, cx| este.trae_mas(cx)));
        Some(div().h_flex().justify_center().pb_2().text_color(cx.t().lana_tenue()).child(boton))
    }

    /// De lo que hay por encima de la última raya, la IA no recuerda nada, o solo un resumen.
    pub(super) fn ya_no_lo_recuerda(&self, ix: usize) -> bool {
        self.se_ve_lo_hablado() && olvidado(&self.charla.piezas, ix)
    }

    /// Donde resumió lo anterior: qué recuerda desde ahí y, a un toque, el resumen.
    pub(super) fn resumido(&self, ix: usize, resumen: String, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let abierto = self.las_abiertas().contains(&ix);
        let dicho = t!("Aquí hizo un resumen: de lo de arriba recuerda poco más que eso");
        let ver = (!resumen.is_empty()).then(|| {
            Button::new(("resumen", ix))
                .ghost()
                .xsmall()
                .label(if abierto { t!("Plegar el resumen") } else { t!("Ver el resumen") })
                .aria_expanded(abierto)
                .on_click(cx.listener(move |este, _, _, cx| este.cambia_abierta(ix, cx)))
        });
        let trozo = self.marcado.trozo(resumen.clone());
        div()
            .v_flex()
            .gap_1()
            .child(raya(dicho, cx))
            .children(ver.map(|ver| div().h_flex().justify_center().text_color(t.lana_tenue()).child(ver)))
            .when(abierto, |caja| {
                let dentro = div().text_sm().text_color(t.lana_tenue()).child(trozo.pinta(0, resumen, cx));
                caja.child(div().mt_1().px_4().py_3().rounded(crate::tema::esquina(9.)).bg(t.hundido()).child(dentro))
            })
            .into_any_element()
    }
}

fn olvidado(piezas: &[Pieza], ix: usize) -> bool {
    piezas.get(ix + 1..).is_some_and(|detras| detras.iter().any(Pieza::es_raya))
}

/// Con el tono de lo que ya no recuerda, si es el caso.
pub(super) fn con_su_tono(fila: Div, olvidada: bool) -> Div {
    fila.when(olvidada, |fila| fila.opacity(OLVIDADO).hover(|fila| fila.opacity(1.)))
}

#[cfg(test)]
mod pruebas {
    use super::olvidado;
    use crate::charla::Pieza;

    #[test]
    fn lo_olvidado_es_lo_de_encima_de_la_ultima_raya() {
        let respuesta = || Pieza::Respuesta { texto: "Vale".into(), acabada: true, cuando: None };
        let de = |piezas: &[Pieza]| (0..piezas.len()).map(|ix| olvidado(piezas, ix)).collect::<Vec<_>>();
        assert_eq!(de(&[respuesta(), respuesta()]), [false, false]);
        let piezas = [respuesta(), Pieza::DeNuevo, respuesta(), Pieza::Resumido(String::new()), respuesta()];
        assert_eq!(de(&piezas), [true, true, true, false, false]);
    }
}
