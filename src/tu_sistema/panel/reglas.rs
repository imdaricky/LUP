// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las reglas sueltas, debajo de las instrucciones: cada una en su línea, con cuándo se lee.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::Contexto;
use super::piezas::{grupo, tenue};
use crate::idioma::t;
use crate::tema::ConTintes as _;
use crate::tu_sistema::reglas::Regla;

pub fn reglas(todas: &[Regla], con: &Contexto, cx: &App) -> Option<Div> {
    if todas.is_empty() {
        return None;
    }
    let t = cx.t();
    // Si son todas de la misma, basta con decirlo una vez.
    let de_varias = todas.iter().any(|una| una.ia != todas[0].ia);
    let filas = todas.iter().enumerate().map(|(n, una)| {
        let (con, ruta) = (con.clone(), una.ruta.clone());
        div()
            .h_flex()
            .flex_none()
            .min_h(px(36.))
            .gap(px(12.))
            .px(px(8.))
            .child(div().flex_none().max_w(px(220.)).truncate().child(una.nombre.clone()))
            .child(div().flex_1().min_w_0().truncate().text_sm().text_color(t.lana_media()).child(una.cuando.clone()))
            .children(de_varias.then(|| tenue(una.ia.nombre(), cx).flex_none()))
            .child(
                Button::new(("abre-regla", n))
                    .small()
                    .ghost()
                    .flex_none()
                    .label(t!("Abrir"))
                    .accessibility_label(t!("Abrir la regla {}", una.nombre))
                    .on_click(move |_, _, cx| con.abre(ruta.clone(), cx)),
            )
    });
    let titulo = if de_varias { t!("Reglas sueltas").to_string() } else { t!("Reglas de {}", todas[0].ia.nombre()) };
    Some(div().v_flex().child(grupo(titulo).px(px(8.)).pb(px(2.))).children(filas))
}
