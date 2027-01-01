// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Se pega y sale cada trozo con su explicación, sin esperar y sin IA.

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{PanelClase, callado, por_partes};
use crate::clase::explica::{explica, parece_error};
use crate::escribir;
use crate::idioma::t;
use crate::tema::ConTintes as _;

impl PanelClase {
    pub(super) fn explica_lo_pegado(&mut self, cx: &mut Context<Self>) {
        self.trozos = explica(&self.pegado.read(cx).value());
        cx.notify();
    }

    pub(super) fn hoja_de_explicar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let pegado = self.pegado.read(cx).value().to_string();
        let algo = !pegado.trim().is_empty();
        let linea = div()
            .pb_1()
            .border_b_1()
            .border_color(t.hebra_fuerte())
            .child(div().ml(px(-10.)).child(escribir::texto(&self.pegado)));
        let nada = algo && self.trozos.is_empty();
        let pregunta = if parece_error(&pegado) { t!("Me ha salido esto. ¿Qué significa y qué miro?") } else { t!("Explícame esto por partes.") };
        let profe = algo.then(|| {
            self.boton_del_profe("al-profe", cx, move |este, cx| {
                let pegado = este.pegado.read(cx).value().to_string();
                este.al_profe(pregunta, &pegado, cx);
            })
        });
        div()
            .v_flex()
            .gap_4()
            .child(linea)
            .when(!algo, |hoja| {
                hoja.child(callado(t!("Lo lee Mr. Lup con su chuleta: no hace falta IA, y no ejecuta nada de lo que pegas."), cx))
            })
            .when(nada, |hoja| hoja.child(callado(t!("Esto no está en la chuleta. Pregúntaselo al profe."), cx)))
            .child(por_partes(&self.trozos, cx))
            .children(profe.map(|boton| div().h_flex().ml(px(-8.)).child(boton)))
            .into_any_element()
    }
}
