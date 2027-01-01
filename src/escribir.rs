// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Donde se escribe, igual al empezar que en un chat: el texto se apoya en una línea de lado a lado, el lobo se asoma
//! por detrás y es quien lo manda, y debajo van los ajustes, escritos y sin caja.

mod dichos;
mod etiquetas;
mod paseo;
mod pluma;
mod sigue;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{Disableable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::efectos::{LOBO, Linea, SITIO_DEL_LOBO};
use crate::flotante::{LETRA_DEL_CUADRO, LINEA_DEL_CUADRO};
use crate::tema::ConTintes as _;

pub use dichos::Dichos;
pub use etiquetas::el_suyo;
pub use pluma::Pluma;

actions!(escribir, [Ordena]);

/// Lo más que ocupa de ancho lo que se dice junto al lobo.
const DICHO: f32 = 150.;

/// El sitio que se le deja: el que pide, para que en una columna estrecha lo escrito no salte antes de tiempo.
fn sitio_de(dice: &str) -> f32 {
    (dice.chars().count() as f32 * 8.5 + 16.).min(DICHO)
}

/// Lo que el cuadro del kit deja siempre a la izquierda del texto: se quita, para que empiece donde la línea.
const SANGRIA_DEL_KIT: f32 = 10.;

/// El texto, sin su caja. Quien lo usa le añade lo que haga al pegar.
pub fn texto(entrada: &Entity<TextareaState>) -> Textarea {
    Textarea::new(entrada)
        .appearance(false)
        .text_size(LETRA_DEL_CUADRO)
        .line_height(LINEA_DEL_CUADRO)
        .px_0()
        .token(etiquetas::pinta)
}

/// El lobo, para mandarlo. `nombre` es lo que hace; `dice`, lo que se lee a su lado cuando hay algo que mandar.
pub struct Manda {
    pub nombre: SharedString,
    pub explica: SharedString,
    pub dice: Option<SharedString>,
    pub puede: bool,
}

impl Manda {
    /// Lo que va sobre la línea, y la línea.
    pub fn renglon(
        self,
        texto: impl IntoElement,
        linea: &Entity<Linea>,
        al_pulsar: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &App,
    ) -> Div {
        let t = cx.t();
        // Es él quien se pulsa, pero lo pinta la línea: aquí solo está su sitio.
        let lobo = Button::new("manda")
            .text()
            .absolute()
            .right(px(4.))
            .bottom_0()
            .w(px(LOBO + 20.))
            .h(px(LOBO * 0.82))
            .accessibility_label(self.nombre)
            .tooltip(self.explica)
            .disabled(!self.puede)
            .on_click(al_pulsar);
        let hueco = SITIO_DEL_LOBO + self.dice.as_ref().map_or(0., |dice| sitio_de(dice));
        let dice = self.dice.map(|dice| {
            div()
                .absolute()
                .right(px(SITIO_DEL_LOBO))
                .bottom(px(9.))
                .max_w(px(DICHO - 14.))
                .truncate()
                .text_sm()
                .text_color(t.lana_tenue())
                .child(dice)
        });
        div()
            .v_flex()
            .w_full()
            .child(div().relative().w_full().pb_1().child(div().ml(px(-SANGRIA_DEL_KIT)).pr(px(hueco)).child(texto)).children(dice).child(lobo))
            .child(Linea::en_su_sitio(linea))
    }
}

/// Los ajustes de debajo de la línea. Si no caben, siguen en otro renglón.
pub fn ajustes(cx: &App) -> Div {
    div().h_flex().flex_wrap().w_full().min_w_0().gap_x_2().min_h(px(38.)).pt_1().text_sm().text_color(cx.t().lana_media())
}

/// Un ajuste: se lee, y al pasar por encima se ve que se pulsa. El primero de la fila se alinea con el texto.
pub fn ajuste(id: impl Into<ElementId>, encendido: bool, cx: &App) -> Button {
    let t = cx.t();
    Button::new(id).ghost().h(px(28.)).px_2().text_color(if encendido { t.lana() } else { t.lana_media() }).when(encendido, |boton| {
        boton.font_weight(FontWeight::MEDIUM)
    })
}
