// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se ve de limpiar: la línea que queda en el chat, con su nota, y la que lo ofrece o dice por dónde va, encima del
//! cuadro de escribir.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::antes::raya;
use super::super::piezas::ANCHO;
use super::{Conversacion, Fase};
use crate::idioma::t;
use crate::largos::Limpieza;
use crate::piezas::boton;
use crate::tema::ConTintes as _;

impl Conversacion {
    pub(in crate::conversacion) fn contexto_limpio(&self, ix: usize, como: Limpieza, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let abierto = self.las_abiertas().contains(&ix);
        let ver = Button::new(("la-nota", ix))
            .ghost()
            .xsmall()
            .label(if abierto { t!("Plegar la nota") } else { t!("Ver la nota") })
            .aria_expanded(abierto)
            .on_click(cx.listener(move |este, _, _, cx| este.cambia_abierta(ix, cx)));
        let vuelve = self.es_la_ultima_limpieza(ix).then(|| {
            Button::new(("antes-de-limpiar", ix))
                .ghost()
                .xsmall()
                .label(t!("Volver"))
                .tooltip(t!("Sigue con la conversación de antes, entera"))
                .disabled(self.ocupada() || self.de_mudanza)
                .on_click(cx.listener(move |este, _, _, cx| este.vuelve_a_antes_de_limpiar(ix, cx)))
        });
        let dicho = div().h_flex().flex_wrap().justify_center().gap_x_2().child(t!("Contexto limpio")).child(ver).children(vuelve);
        let de_quien = como.de_lup.then(|| t!("La ha hecho Lup con lo que se ve: {} no la escribió.", self.hilo.ia.nombre()));
        let trozo = self.marcado.trozo(como.nota.clone());
        div()
            .v_flex()
            .gap_2()
            .child(raya(dicho, cx))
            .when(abierto, |caja| {
                caja.child(
                    div()
                        .v_flex()
                        .gap_2()
                        .px_4()
                        .text_sm()
                        .line_height(relative(1.5))
                        .text_color(t.lana_media())
                        .children(de_quien.map(|dicho| div().text_color(t.lana_tenue()).child(dicho)))
                        .child(trozo.pinta(0, como.nota, cx)),
                )
            })
            .into_any_element()
    }

    /// Encima del cuadro: por dónde va, o si se quiere.
    pub(in crate::conversacion) fn lo_de_limpiar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.t();
        let fila = |dicho: String| {
            let fila = div().h_flex().flex_wrap().w_full().max_w(ANCHO).min_h(px(28.)).gap_x_2().gap_y_1().text_sm();
            fila.text_color(t.lana_tenue()).child(div().min_w_0().child(dicho))
        };
        let va = match &self.limpio.fase {
            Fase::Parando { .. } => Some(t!("Va a parar en un buen sitio, para seguir con el contexto limpio.")),
            Fase::Nota { .. } => Some(t!("Escribiendo la nota para seguir con el contexto limpio.")),
            Fase::Nada | Fase::Descarta { .. } | Fase::QueSiga => None,
        };
        if let Some(dicho) = va {
            let deja = Button::new("deja-de-limpiar").ghost().xsmall().label(t!("Dejarlo")).on_click(cx.listener(|este, _, _, cx| {
                // Con el encargo en marcha, dejarlo es que siga con él.
                if matches!(este.limpio.fase, Fase::Parando { leido: false, entre_turnos: false, .. }) {
                    este.deja_de_limpiar();
                    este.limpio.parado = false;
                    cx.notify();
                } else {
                    este.para(cx);
                }
            }));
            return Some(fila(dicho.into()).child(deja).into_any_element());
        }
        let tanto = self.se_ofrece(cx)?;
        let si = Button::new("sigue-limpio")
            .outline()
            .xsmall()
            .label(t!("Seguir limpio"))
            .tooltip(t!("Escribe una nota de lo hablado y sigue solo con ella. Luego puedes volver"))
            .on_click(cx.listener(|este, _, _, cx| este.limpia(cx)));
        let no = boton("no-limpies", IconName::X, t!("Ahora no")).xsmall().on_click(cx.listener(|este, _, _, cx| este.ahora_no_limpia(cx)));
        let dicho = t!("Este chat va al {tanto} %: con el contexto limpio gasta menos y atiende mejor.");
        Some(fila(dicho).child(div().h_flex().gap_1().child(si).child(no)).into_any_element())
    }
}
