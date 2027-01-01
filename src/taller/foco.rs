// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Solo el chat que se tiene delante, en medio de la noche: sin la barra, sin la lista y sin los demás paneles, que
//! siguen donde estaban. Se entra y se sale con «/foco» o con Alt C, y se sale también con Esc si no hay nada escrito.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _, TitleBar};
use gpui_kit::*;

use super::huecos::TAPA;
use super::{Puesto, Taller, Vivo};
use crate::capas;
use crate::conversacion::{ANCHO, Conversacion, LADO};
use crate::idioma::t;
use crate::tema::ConTintes as _;

actions!(lup, [Foco]);

/// Lo justo para los tres botones de la ventana, y para poder cogerla.
const BARRA: Pixels = px(38.);

pub(super) fn teclas() -> [KeyBinding; 2] {
    // En la línea de órdenes, Alt C es del programa.
    [KeyBinding::new("alt-c", Foco, None), KeyBinding::new("alt-c", NoAction {}, Some("Terminal"))]
}

impl Taller {
    pub(super) fn al_foco(&mut self, _: &Foco, window: &mut Window, cx: &mut Context<Self>) {
        if self.a_solas {
            return self.deja_el_foco(window, cx);
        }
        if self.visor.is_none() && self.el_chat_de_delante().is_some() {
            // Cuelgan de la barra, que ya no va a estar.
            (self.a_solas, self.carpetas, self.gasto) = (true, None, None);
            self.vuelve(window, cx);
        }
    }

    pub(super) fn deja_el_foco(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.a_solas) {
            self.vuelve(window, cx);
        }
    }

    /// El que se ve a solas. Si delante se pone otra cosa, un archivo o el principio, se acaba: no habría cómo salir de ella.
    pub(super) fn el_que_va_a_solas(&mut self) -> Option<Entity<Conversacion>> {
        let chat = self.a_solas.then(|| self.el_chat_de_delante()).flatten();
        self.a_solas = chat.is_some();
        chat
    }

    fn el_chat_de_delante(&self) -> Option<Entity<Conversacion>> {
        if self.mesa.tapada() {
            return None;
        }
        let Puesto::Hilo(id) = self.mesa.activo()?.cosa else { return None };
        match self.vivos.get(&id)? {
            Vivo::Charla(charla) => Some(charla.clone()),
            Vivo::Terminal { .. } => None,
        }
    }

    pub(super) fn pinta_el_foco(&self, charla: Entity<Conversacion>, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        charla.update(cx, |charla, cx| charla.esta_delante(true, cx));
        // La duna se ve a los lados, y el chat se va cerrando hacia el centro.
        let lado = |angulo| {
            div().flex_1().h_full().bg(linear_gradient(
                angulo,
                linear_color_stop(t.fondo(0.), 0.),
                linear_color_stop(t.fondo(TAPA), 1.),
            ))
        };
        let sale = Button::new("deja-el-foco")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Minimize2))
            .accessibility_label(t!("Volver a verlo todo"))
            .tooltip(t!("Volver a verlo todo (Alt C, o Esc con el cuadro vacío)"))
            .child(div().text_color(t.lana_tenue()).child(t!("Volver")))
            .on_click(cx.listener(|este, _, window, cx| este.deja_el_foco(window, cx)));
        let barra = div().h_flex().size_full().pl(px(2.)).child(capas::sitio_de_la_barra()).child(sale);
        div().v_flex().flex_1().min_h_0().child(TitleBar::new().h(BARRA).border_b_0().child(barra)).child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(lado(90.))
                .child(div().w_full().max_w(ANCHO + LADO * 2.).h_full().bg(t.fondo(TAPA)).child(charla))
                .child(lado(270.)),
        )
    }
}
