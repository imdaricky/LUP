// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El marco de «Chats largos» y de la memoria del proyecto: por encima de todo, y se van con Esc o al pulsar fuera.

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Escape;
use gpui_kit::*;

use crate::idioma::t;
use crate::piezas::boton;
use crate::tema::ConTintes as _;

pub enum AvisoHoja {
    Cierra,
    /// De «Chats largos» a la memoria del proyecto.
    Memoria,
}

/// Lo que se deja a los lados.
const LADO: Pixels = px(20.);

pub struct Marco<'a> {
    pub id: &'static str,
    pub titulo: &'static str,
    pub explica: SharedString,
    pub foco: &'a FocusHandle,
}

impl Marco<'_> {
    /// `escapa` deja lo que se esté cambiando, y devuelve si había algo.
    pub fn con<P: EventEmitter<AvisoHoja>>(
        self,
        dentro: Div,
        escapa: fn(&mut P, &mut Window, &mut Context<P>) -> bool,
        cx: &mut Context<P>,
    ) -> impl IntoElement + use<P> {
        let t = cx.t();
        let cabecera = div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(12.))
            .pl(LADO)
            .pr(px(12.))
            .pt(px(16.))
            .pb(px(12.))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().text_size(rems(1.25)).line_height(rems(1.6)).font_weight(FontWeight::SEMIBOLD).child(self.titulo))
                    .child(div().text_sm().line_height(rems(1.3)).text_color(t.lana_tenue()).child(self.explica)),
            )
            .child(boton("cierra-la-hoja", IconName::X, t!("Cerrar (Esc)")).on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoHoja::Cierra))));
        let dentro = dentro.id("lo-de-la-hoja").v_flex().min_h_0().overflow_y_scroll().px(LADO).pt(px(2.)).pb(px(20.));
        div()
            .id("velo-de-la-hoja")
            .absolute()
            .inset_0()
            .occlude()
            .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(AvisoHoja::Cierra)))
            .child(
                div()
                    .id(self.id)
                    .v_flex()
                    .mx_auto()
                    .mt(px(64.))
                    .w(px(580.))
                    .max_w(relative(0.94))
                    .max_h(relative(0.86))
                    .rounded(crate::tema::esquina(14.))
                    .border_1()
                    .border_color(t.hebra_fuerte())
                    .bg(t.realce())
                    .shadow_lg()
                    .track_focus(self.foco)
                    .key_context("Input")
                    .capture_action(cx.listener(move |este, _: &Escape, window, cx| {
                        cx.stop_propagation();
                        if !escapa(este, window, cx) {
                            cx.emit(AvisoHoja::Cierra);
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(cabecera)
                    .child(dentro),
            )
    }
}

/// Un nombre, lo que se elige a su derecha y, debajo, qué hace.
pub fn una(nombre: &'static str, elige: impl IntoElement, explica: impl Into<SharedString>, cx: &App) -> Div {
    let linea = div().h_flex().flex_wrap().justify_between().gap(px(10.));
    div()
        .v_flex()
        .gap(px(4.))
        .child(linea.child(div().font_weight(FontWeight::SEMIBOLD).child(nombre)).child(elige))
        .child(div().max_w(px(470.)).text_sm().line_height(rems(1.35)).text_color(cx.t().lana_tenue()).child(explica.into()))
}
