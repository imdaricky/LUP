// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La tarjeta en la que el lobo enseña lo suyo, encima del cuadro de escribir: igual en un chat que al empezar uno.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::*;

use crate::idioma::t;
use crate::marca::{self, Cara};
use crate::piezas::boton;
use crate::tema::ConTintes as _;

type AlPulsar = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

fn caja(cx: &App) -> Div {
    let t = cx.t();
    div().v_flex().w_full().rounded(crate::tema::esquina(11.)).border_1().border_color(t.hebra()).bg(t.hondo()).text_sm()
}

/// Una sola línea: lo que ofrece, lo que está haciendo o por qué no ha podido. A la derecha, sus botones.
pub fn linea(dicho: impl Into<SharedString>, botones: Vec<AnyElement>, cierra: (&'static str, AlPulsar), cx: &App) -> AnyElement {
    let (nombre, al_cerrar) = cierra;
    caja(cx)
        .child(
            div()
                .h_flex()
                .gap_2()
                .pl_3()
                .pr_1()
                .py(px(5.))
                .min_h(px(36.))
                .child(marca::lobo(20., Cara::Tranquila, cx))
                .child(div().flex_1().min_w_0().line_height(rems(1.25)).child(dicho.into()))
                .children(botones)
                .child(boton("cierra-lo-del-lobo", IconName::X, nombre).xsmall().on_click(al_cerrar)),
        )
        .into_any_element()
}

/// Con más que decir: un título, lo que sea y sus botones debajo.
pub fn hoja(titulo: &'static str, dentro: impl IntoElement, botones: Option<Div>, al_cerrar: AlPulsar, cx: &App) -> AnyElement {
    caja(cx)
        .child(
            div()
                .h_flex()
                .gap_2()
                .pl_3()
                .pr_1()
                .pt(px(6.))
                .pb(px(2.))
                .child(marca::lobo(20., Cara::Atenta, cx))
                .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(titulo))
                .child(boton("cierra-lo-del-lobo", IconName::X, t!("Cerrar (Esc)")).xsmall().on_click(al_cerrar)),
        )
        .child(
            div().id("lo-del-lobo").max_h(px(260.)).overflow_y_scroll().pt(px(2.)).pl(px(40.)).pr_4().pb_3().line_height(rems(1.4)).child(dentro),
        )
        .children(botones.map(|botones| botones.pl(px(36.)).pr_3().pb_3()))
        .into_any_element()
}
