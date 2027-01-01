// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que ocupa en la memoria cada chat abierto, debajo de lo gastado del plan. Solo se mide mientras se está mirando.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use super::Detalle;
use crate::idioma::t;
use crate::piezas::peso;
use crate::solo::memoria;
use crate::tema::ConTintes as _;

const CADA: Duration = Duration::from_secs(3);

/// Un chat con su IA abierta.
pub struct Abierto {
    pub titulo: String,
    pub proceso: u32,
}

/// Para el lateral, cuando no hay nada gastado que enseñar.
pub fn linea(cuantos: usize, cx: &App) -> impl IntoElement + use<> {
    let dicho = if cuantos == 1 { t!("1 chat abierto").into() } else { t!("{cuantos} chats abiertos") };
    div().h_flex().h(px(22.)).text_xs().text_color(cx.t().lana_tenue()).child(dicho)
}

pub(super) fn vigila(cx: &mut Context<Detalle>) -> Task<()> {
    cx.spawn(async move |este, cx| {
        loop {
            let Ok(procesos) = este.update(cx, |este, _| este.abiertos.iter().map(|uno| uno.proceso).collect::<Vec<_>>()) else {
                return;
            };
            let sin_nada = procesos.is_empty();
            let medido = cx.background_spawn(async move {
                let ocupan = memoria::de_cada_uno(&procesos);
                procesos.into_iter().zip(ocupan).collect::<HashMap<u32, u64>>()
            });
            let medido = medido.await;
            este.update(cx, |este, cx| {
                este.ocupan = medido;
                cx.notify();
            })
            .ok();
            // Recién abierta aún no le han dicho cuáles hay.
            cx.background_executor().timer(if sin_nada { CADA / 10 } else { CADA }).await;
        }
    })
}

impl Detalle {
    pub(super) fn lo_que_ocupan(&self, cx: &App) -> Option<Div> {
        let t = cx.t();
        let uno = |uno: &Abierto| {
            let ocupa = self.ocupan.get(&uno.proceso).filter(|ocupa| **ocupa > 0);
            div()
                .h_flex()
                .justify_between()
                .gap(px(12.))
                .child(div().min_w_0().truncate().child(uno.titulo.clone()))
                .child(div().flex_none().text_color(t.lana_media()).children(ocupa.map(|ocupa| peso(*ocupa))))
        };
        let titular = div().pb(px(4.)).text_sm().text_color(t.lana_tenue()).child(t!("Memoria que ocupa cada chat abierto"));
        (!self.abiertos.is_empty())
            .then(|| div().v_flex().gap(px(6.)).child(titular).children(self.abiertos.iter().map(uno)))
    }
}
