// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La chuleta: se busca por el nombre o por lo que hace, y cada orden se abre con su ejemplo por partes.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{PanelClase, callado, por_partes, tal_cual};
use crate::clase::chuleta::{Ficha, GRUPOS, busca};
use crate::clase::explica::explica;
use crate::idioma::{di, t};
use crate::piezas::Pulsable as _;
use crate::tema::{ConTintes as _, FIJA};

impl PanelClase {
    pub(super) fn hoja_de_chuleta(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let pide = self.busca.read(cx).value().to_string();
        let linea = div()
            .pb_1()
            .border_b_1()
            .border_color(t.hebra_fuerte())
            .child(div().ml(px(-10.)).child(Input::new(&self.busca).appearance(false).px_0().pl(px(10.)).cleanable(true)));
        let mut hoja = div().v_flex().gap_3().child(linea);
        if pide.trim().is_empty() {
            for grupo in &GRUPOS {
                hoja = hoja.child(
                    div()
                        .v_flex()
                        .child(callado(di(grupo.nombre), cx).pb_1())
                        .children(grupo.fichas.iter().map(|ficha| self.una_ficha(ficha, cx))),
                );
            }
        } else {
            let casan = busca(&pide);
            hoja = hoja
                .when(casan.is_empty(), |hoja| hoja.child(callado(t!("No está. Prueba con lo que quieres hacer: copiar, buscar, permisos…"), cx)))
                .child(div().v_flex().children(casan.into_iter().map(|ficha| self.una_ficha(ficha, cx))));
        }
        hoja.into_any_element()
    }

    fn una_ficha(&self, ficha: &'static Ficha, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let abierta = self.abierta.as_deref() == Some(ficha.orden);
        let fila = div()
            .id(ficha.orden)
            .pulsable(format!("{}: {}", ficha.orden, di(ficha.hace)))
            .aria_expanded(abierta)
            .h_flex()
            .gap_4()
            .py_1()
            .cursor_pointer()
            .hover(|fila| fila.text_color(t.lana()))
            .text_color(if abierta { t.lana() } else { t.lana_media() })
            .child(div().w(px(110.)).flex_none().font_family(FIJA).text_sm().text_color(t.lana()).child(ficha.orden))
            .child(div().flex_1().min_w_0().when(!abierta, |dice| dice.truncate()).child(di(ficha.hace)))
            .on_click(cx.listener(move |este, _, _, cx| este.abre(ficha.orden, cx)));
        let dentro = abierta.then(|| {
            let opciones = (!ficha.opciones.is_empty()).then(|| {
                div().v_flex().gap_1().child(callado(t!("Lo que se le puede poner"), cx)).children(ficha.opciones.iter().map(|(como, hace)| {
                    div()
                        .flex()
                        .gap_4()
                        .child(div().w(px(220.)).flex_none().font_family(FIJA).text_sm().text_color(t.lana_media()).child(Ficha::como_se_pone(como)))
                        .child(div().flex_1().min_w_0().text_color(t.lana_media()).child(di(hace)))
                }))
            });
            div()
                .v_flex()
                .gap_3()
                .pt_1()
                .pb_4()
                .pl(px(20.))
                .child(tal_cual(ficha.ejemplo, cx))
                .child(por_partes(&explica(ficha.ejemplo), cx))
                .children(opciones)
                .when(!ficha.ojo.is_empty(), |dentro| dentro.child(div().text_color(t.azul_letra()).child(di(ficha.ojo))))
        });
        div().v_flex().child(fila).children(dentro)
    }
}
