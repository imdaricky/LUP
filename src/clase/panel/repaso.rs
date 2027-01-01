// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El repaso: se ve una orden tuya, piensas qué hace cada parte, y luego se enseña. Y el rato sin red, para intentarlo solo.

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{PanelClase, callado, por_partes, tal_cual};
use crate::clase::Clase;
use crate::clase::explica::explica;
use crate::clase::repaso::{Repaso, Tarjeta};
use crate::idioma::t;
use crate::tema::{ConTintes as _, FIJA};

#[derive(Default)]
pub(super) struct EnMarcha {
    /// Ya se ha enseñado lo que hace la que se está mirando.
    vista: bool,
    /// Cuántas se han contestado y cuántas se sabían.
    hechas: usize,
    sabidas: usize,
}

impl PanelClase {
    pub(super) fn hoja_de_repaso(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (tocan, esperan) = (Repaso::tocan(cx), Repaso::esperan(cx));
        let de_hoy = match tocan.first() {
            Some(una) => self.una_tarjeta(una, tocan.len(), cx).into_any_element(),
            None => {
                let hechas = self.repaso.hechas;
                let dice = match (hechas, esperan.first()) {
                    (0, None) => t!("Aún no hay nada que repasar. Marca órdenes en los apuntes y vuelven a los 1, 3, 7, 14 y 30 días.").into(),
                    (0, Some(una)) => t!("Hoy no toca ninguna. La siguiente, {}.", una.cuando()),
                    _ => t!("Repaso hecho: sabías {} de {hechas}.", self.repaso.sabidas),
                };
                div().text_color(cx.t().lana_media()).child(dice).into_any_element()
            }
        };
        let lista = (!esperan.is_empty()).then(|| {
            div().v_flex().gap_1().child(callado(t!("Las que esperan"), cx)).children(esperan.iter().take(12).map(|una| {
                div()
                    .h_flex()
                    .gap_4()
                    .text_sm()
                    .text_color(cx.t().lana_media())
                    .child(div().flex_1().min_w_0().truncate().font_family(FIJA).child(una.orden.clone()))
                    .child(div().flex_none().text_color(cx.t().lana_tenue()).child(una.cuando()))
            }))
        });
        let sabidas = Some(Repaso::sabidas(cx)).filter(|cuantas| *cuantas > 0).map(|cuantas| {
            callado(if cuantas == 1 { t!("Ya te sabes 1 de memoria.").into() } else { t!("Ya te sabes {cuantas} de memoria.") }, cx)
        });
        div()
            .v_flex()
            .gap_6()
            .child(de_hoy)
            .child(self.el_rato_sin_red(cx))
            .children(lista)
            .children(sabidas)
            .into_any_element()
    }

    fn una_tarjeta(&self, una: &Tarjeta, quedan: usize, cx: &mut Context<Self>) -> Div {
        let contesta = |id: &'static str, dice: &'static str, la_sabia: bool, cx: &mut Context<Self>| {
            let orden = una.orden.clone();
            Self::letra(id, dice, cx).on_click(cx.listener(move |este, _, _, cx| {
                este.repaso.vista = false;
                este.repaso.hechas += 1;
                este.repaso.sabidas += usize::from(la_sabia);
                Repaso::contesta(&orden, la_sabia, cx);
            }))
        };
        let botones = if self.repaso.vista {
            div()
                .child(contesta("la-sabia", t!("La sabía"), true, cx))
                .child(contesta("no-la-sabia", t!("No la sabía: mañana otra vez"), false, cx))
        } else {
            div().child(Self::letra("ensena", t!("Enséñamelo"), cx).on_click(cx.listener(|este, _, _, cx| {
                este.repaso.vista = true;
                cx.notify();
            })))
        };
        div()
            .v_flex()
            .gap_3()
            .child(callado(if quedan == 1 { t!("Queda 1 para hoy").into() } else { t!("Quedan {quedan} para hoy") }, cx))
            .child(tal_cual(una.orden.clone(), cx).text_base().text_color(cx.t().lana()))
            .child(div().text_color(cx.t().lana()).child(t!("¿Qué hace cada parte? Piénsalo antes de mirarlo.")))
            .when(self.repaso.vista, |tarjeta| tarjeta.child(por_partes(&explica(&una.orden), cx)))
            .child(botones.h_flex().flex_wrap().ml(px(-8.)).gap_x_1())
    }

    fn el_rato_sin_red(&self, cx: &mut Context<Self>) -> Div {
        let quedan = Clase::puesta(cx).quedan();
        let (dice, hace) = match quedan {
            Some(quedan) => (t!("Estás sin red: quedan {quedan} min. Inténtalo tú; la chuleta sigue aquí."), t!("Acabar antes")),
            None => (t!("Un rato sin IA, para intentarlo por tu cuenta.").into(), t!("20 minutos sin red")),
        };
        div()
            .h_flex()
            .flex_wrap()
            .gap_x_2()
            .text_color(if quedan.is_some() { cx.t().azul_letra() } else { cx.t().lana_media() })
            .child(dice)
            .child(Self::letra("sin-red", hace, cx).on_click(cx.listener(|_, _, _, cx| Clase::sin_red(cx))))
    }
}
