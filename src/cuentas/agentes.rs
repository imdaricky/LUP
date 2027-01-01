// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Agentes»: todo lo de tus IA en una hoja. En una pestaña se conectan, con tu cuenta; en la otra van las claves y los
//! modelos de tu ordenador.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, MoveLeft, MoveRight};
use gpui_kit::component::{Icon, Selectable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AvisoPanel, Panel, Paso};
use crate::claves::ContenidoDeClaves;
use crate::ias::Ia;
use crate::idioma::t;
use crate::piezas::boton;
use crate::tema::ConTintes as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pestana {
    Conectar,
    Claves,
}

impl Pestana {
    const TODAS: [Self; 2] = [Self::Conectar, Self::Claves];

    fn nombre(self) -> &'static str {
        match self {
            Self::Conectar => t!("Conectar"),
            Self::Claves => t!("Claves y modelos locales"),
        }
    }

    fn icono(self) -> IconName {
        match self {
            Self::Conectar => IconName::Bot,
            Self::Claves => IconName::KeyRound,
        }
    }

    fn explica(self) -> &'static str {
        match self {
            Self::Conectar => t!("Se entra en tu navegador, con tu cuenta de cada una. Lup no ve tus contraseñas."),
            Self::Claves => t!("Con una clave pagas por uso, y la guarda Windows. En tu ordenador no hace falta."),
        }
    }
}

pub enum AvisoAgentes {
    /// Se empieza ese paso con esa IA.
    Pide(Ia, Paso),
    /// Empezar un hilo con ella.
    Usa(Ia),
    Cierra,
}

pub struct Agentes {
    en: Pestana,
    conectar: Entity<Panel>,
    /// Hasta que se mira no se hace: sus cuadros se quedan con el teclado.
    claves: Option<Entity<ContenidoDeClaves>>,
    _oye: Subscription,
}

impl EventEmitter<AvisoAgentes> for Agentes {}

impl Focusable for Agentes {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match (&self.claves, self.en) {
            (Some(claves), Pestana::Claves) => claves.focus_handle(cx),
            _ => self.conectar.focus_handle(cx),
        }
    }
}

impl Agentes {
    /// Con una IA ya desplegada, si se ha abierto por ella.
    pub fn nueva(en: Pestana, abierta: Option<Ia>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let conectar = cx.new(|cx| Panel::nuevo(abierta, window, cx));
        let _oye = cx.subscribe(&conectar, |_, _, aviso, cx| {
            cx.emit(match aviso {
                AvisoPanel::Pide(ia, paso) => AvisoAgentes::Pide(*ia, *paso),
                AvisoPanel::Usa(ia) => AvisoAgentes::Usa(*ia),
            });
        });
        let mut este = Self { en: Pestana::Conectar, conectar, claves: None, _oye };
        este.va_a(en, window, cx);
        este
    }

    fn va_a(&mut self, en: Pestana, window: &mut Window, cx: &mut Context<Self>) {
        self.en = en;
        if en == Pestana::Claves && self.claves.is_none() {
            self.claves = Some(cx.new(|cx| ContenidoDeClaves::nuevo(window, cx)));
        }
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Con las flechas de los lados. Donde se está escribiendo son del cursor.
    fn a_la_otra(&mut self, en: Pestana, window: &mut Window, cx: &mut Context<Self>) {
        if self.en != en && self.focus_handle(cx).is_focused(window) {
            cx.stop_propagation();
            self.va_a(en, window, cx);
        }
    }

    fn escapa(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let claves = self.claves.clone().filter(|_| self.en == Pestana::Claves);
        // En las claves, primero vuelve un paso atrás.
        if !claves.is_some_and(|claves| claves.update(cx, |claves, cx| claves.escapa(window, cx))) {
            cx.emit(AvisoAgentes::Cierra);
        }
    }

    fn las_pestanas(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        div().h_flex().flex_none().gap(px(4.)).px(px(14.)).pb(px(8.)).children(Pestana::TODAS.into_iter().enumerate().map(|(n, una)| {
            let aqui = una == self.en;
            let tinta = if aqui { t.lana() } else { t.lana_media() };
            Button::new(("pestana", n))
                .ghost()
                .selected(aqui)
                .accessibility_label(una.nombre())
                .h(px(32.))
                .px(px(10.))
                .rounded(crate::tema::esquina(8.))
                .text_color(tinta)
                .child(Icon::new(una.icono()).size(px(15.)).flex_none().text_color(tinta))
                .child(una.nombre())
                .on_click(cx.listener(move |este, _, window, cx| este.va_a(una, window, cx)))
        }))
    }
}

impl Render for Agentes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let titulo = div().text_size(rems(1.25)).line_height(rems(1.6)).font_weight(FontWeight::SEMIBOLD).child(t!("Agentes"));
        let explica = div().text_sm().line_height(rems(1.3)).text_color(t.lana_tenue()).child(self.en.explica());
        let cabecera = div()
            .flex()
            .flex_none()
            .items_start()
            .gap_3()
            .pl(px(20.))
            .pr(px(12.))
            .pt(px(16.))
            .pb(px(10.))
            .child(div().v_flex().flex_1().min_w_0().gap(px(2.)).child(titulo).child(explica))
            .child(
                boton("cierra-agentes", IconName::X, t!("Cerrar (Esc)"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoAgentes::Cierra))),
            );
        let claves = self.claves.clone().filter(|_| self.en == Pestana::Claves);
        div()
            .id("velo-agentes")
            .absolute()
            .inset_0()
            .occlude()
            .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(AvisoAgentes::Cierra)))
            .child(
                div()
                    .id("agentes")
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
                    .capture_action(cx.listener(|este, _: &Escape, window, cx| este.escapa(window, cx)))
                    .capture_action(cx.listener(|este, _: &MoveLeft, window, cx| este.a_la_otra(Pestana::Conectar, window, cx)))
                    .capture_action(cx.listener(|este, _: &MoveRight, window, cx| este.a_la_otra(Pestana::Claves, window, cx)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(cabecera)
                    .child(self.las_pestanas(cx))
                    .map(|hoja| match claves {
                        Some(claves) => hoja.child(claves),
                        None => hoja.child(self.conectar.clone()),
                    }),
            )
    }
}
