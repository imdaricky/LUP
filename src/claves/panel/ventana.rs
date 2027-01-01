// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Claves y proveedores» en su propia hoja, por encima de todo.

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Escape;
use gpui_kit::*;

use super::Contenido;
use crate::piezas::boton;
use crate::tema::ConTintes as _;

pub enum AvisoClaves {
    Cierra,
}

pub struct VentanaDeClaves {
    contenido: Entity<Contenido>,
}

impl EventEmitter<AvisoClaves> for VentanaDeClaves {}

impl Focusable for VentanaDeClaves {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.contenido.focus_handle(cx)
    }
}

impl VentanaDeClaves {
    pub fn nueva(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self { contenido: cx.new(|cx| Contenido::nuevo(window, cx)) }
    }
}

impl Render for VentanaDeClaves {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let explica = "Para usar cualquier modelo pagando por uso, a quien tú quieras. Las claves las guarda Windows, no Lup.";
        let cabecera = div()
            .flex()
            .flex_none()
            .items_start()
            .gap_3()
            .pl(px(20.))
            .pr(px(12.))
            .pt(px(16.))
            .pb(px(12.))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(rems(1.25))
                            .line_height(rems(1.6))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Claves y proveedores"),
                    )
                    .child(div().text_sm().line_height(rems(1.3)).text_color(t.lana_tenue()).child(explica)),
            )
            .child(
                boton("cierra-claves", IconName::X, "Cerrar (Esc)")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoClaves::Cierra))),
            );
        div()
            .id("velo-claves")
            .absolute()
            .inset_0()
            .occlude()
            .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(AvisoClaves::Cierra)))
            .child(
                div()
                    .id("claves-y-proveedores")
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
                    .capture_action(cx.listener(|este, _: &Escape, window, cx| {
                        cx.stop_propagation();
                        if !este.contenido.update(cx, |contenido, cx| contenido.escapa(window, cx)) {
                            cx.emit(AvisoClaves::Cierra);
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(cabecera)
                    .child(self.contenido.clone()),
            )
    }
}
