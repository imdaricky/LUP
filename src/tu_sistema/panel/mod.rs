// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La ventana de «Tu sistema»: arriba, si es para todo o solo para este proyecto; a la izquierda, las partes.
//!
//! Para añadir una parte: su archivo aquí al lado, con una `Vista` que se haga con `Vista::nueva(contexto, window, cx)`,
//! y su línea en cada función de `Parte`. Lo demás (dónde, qué IA hay, abrir un archivo) le llega en el `Contexto`.

mod conexiones;
mod cosas;
mod instrucciones;
mod permisos;
mod piezas;
mod reglas;
mod variables;

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Escape;
use gpui_kit::component::{FocusTrapElement as _, Icon, Selectable as _, StyledExt as _};
use gpui_kit::*;

use super::{Donde, Sitios};
use crate::conversacion::Conversacion;
use crate::ias::{Ia, Instaladas};
use crate::idioma::t;
use crate::piezas::{boton, nombre_de};
use crate::tema::ConTintes as _;

pub enum AvisoSistema {
    /// Abrir ese archivo en el editor.
    Abre(PathBuf),
    /// Dejar escrita esa petición en un hilo nuevo, sin mandarla.
    Encarga(String),
    Cierra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parte {
    Instrucciones,
    Variables,
    Permisos,
    Conexiones,
    Cosas,
}

impl Parte {
    const TODAS: [Parte; 5] =
        [Parte::Instrucciones, Parte::Variables, Parte::Permisos, Parte::Conexiones, Parte::Cosas];

    fn nombre(self) -> &'static str {
        match self {
            Parte::Instrucciones => t!("Instrucciones"),
            Parte::Variables => t!("Variables"),
            Parte::Permisos => t!("Permisos"),
            Parte::Conexiones => t!("Conexiones"),
            Parte::Cosas => t!("Lo que saben hacer"),
        }
    }

    fn icono(self) -> IconName {
        match self {
            Parte::Instrucciones => IconName::BookOpen,
            Parte::Variables => IconName::KeyRound,
            Parte::Permisos => IconName::ShieldCheck,
            Parte::Conexiones => IconName::Plug,
            Parte::Cosas => IconName::Wrench,
        }
    }

    /// Para qué sirve, en una frase.
    fn frase(self) -> &'static str {
        match self {
            Parte::Instrucciones => t!("Lo que cada IA lee antes de empezar, siempre."),
            Parte::Variables => {
                t!("Las claves y los datos que usa tu proyecto. Lup no las guarda ni se las manda a ninguna IA.")
            }
            Parte::Permisos => t!("Lo que Claude puede hacer sin preguntarte, y lo que no puede hacer nunca."),
            Parte::Conexiones => t!("Otros programas y servicios que pueden usar tus IA. Ellas las llaman MCP."),
            Parte::Cosas => t!("Lo que les has enseñado: habilidades, órdenes, agentes, ganchos y scripts."),
        }
    }

    fn abre(self, con: Contexto, window: &mut Window, cx: &mut App) -> AnyView {
        match self {
            Parte::Instrucciones => cx.new(|cx| instrucciones::Vista::nueva(con, cx)).into(),
            Parte::Variables => cx.new(|cx| variables::Vista::nueva(con, window, cx)).into(),
            Parte::Permisos => cx.new(|cx| permisos::Vista::nueva(con, cx)).into(),
            Parte::Conexiones => cx.new(|cx| conexiones::Vista::nueva(con, window, cx)).into(),
            Parte::Cosas => cx.new(|cx| cosas::Vista::nueva(con, window, cx)).into(),
        }
    }
}

/// Lo que necesita saber una parte, y cómo pide lo que no puede hacer ella.
#[derive(Clone)]
pub struct Contexto {
    pub sitios: Sitios,
    pub donde: Donde,
    pub hay_proyecto: bool,
    /// Las que hay en este ordenador.
    pub ias: Vec<Ia>,
    /// Un chat de Claude abierto en este proyecto, si hay.
    pub charla: Option<WeakEntity<Conversacion>>,
    panel: WeakEntity<PanelSistema>,
}

impl Contexto {
    /// Cierra la ventana y abre el archivo en el editor de Lup.
    pub fn abre(&self, ruta: PathBuf, cx: &mut App) {
        self.panel.update(cx, |_, cx| cx.emit(AvisoSistema::Abre(ruta))).ok();
    }

    pub fn encarga(&self, peticion: String, cx: &mut App) {
        self.panel.update(cx, |_, cx| cx.emit(AvisoSistema::Encarga(peticion))).ok();
    }

    pub fn cambia_a(&self, donde: Donde, window: &mut Window, cx: &mut App) {
        self.panel.update(cx, |panel, cx| panel.va_a(panel.parte, donde, window, cx)).ok();
    }

    /// «En este proyecto» o «En todos».
    pub fn hasta_donde(&self) -> &'static str {
        if self.donde == Donde::Proyecto { t!("en este proyecto") } else { t!("para todo") }
    }
}

const CONTEXTO: &str = "TuSistema";

/// Esc cierra la ventana esté donde esté el teclado.
pub fn teclas() -> [KeyBinding; 1] {
    [KeyBinding::new("escape", Escape, Some(CONTEXTO))]
}

/// Por dónde se iba, para volver ahí: al abrir un archivo la ventana se cierra.
#[derive(Clone, Copy)]
struct PorDondeIba(Parte, Donde);

impl Global for PorDondeIba {}

pub struct PanelSistema {
    foco: FocusHandle,
    /// Puede no haber ninguno abierto: entonces todo es para todo.
    proyecto: Option<PathBuf>,
    charla: Option<WeakEntity<Conversacion>>,
    parte: Parte,
    donde: Donde,
    vista: Option<AnyView>,
    _miran: [Subscription; 2],
}

impl EventEmitter<AvisoSistema> for PanelSistema {}

impl Focusable for PanelSistema {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl PanelSistema {
    pub fn nuevo(
        proyecto: Option<PathBuf>,
        charla: Option<WeakEntity<Conversacion>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        let PorDondeIba(parte, donde) =
            cx.try_global::<PorDondeIba>().copied().unwrap_or(PorDondeIba(Parte::Instrucciones, Donde::Proyecto));
        // Hasta que no se sabe cuáles hay, salen todas.
        let _miran = [
            cx.observe_global_in::<Instaladas>(window, |este, window, cx| {
                este.va_a(este.parte, este.donde, window, cx)
            }),
            // Al pulsar algo que desaparece, el teclado se quedaría sin dueño y Esc no haría nada.
            cx.on_focus_lost(window, |este, window, cx| este.foco.focus(window, cx)),
        ];
        let mut este = Self { foco, proyecto, charla, parte, donde, vista: None, _miran };
        este.va_a(parte, donde, window, cx);
        este
    }

    fn va_a(&mut self, parte: Parte, donde: Donde, window: &mut Window, cx: &mut Context<Self>) {
        // Sin proyecto no se recuerda: al volver a tener uno, se sigue por donde se iba.
        cx.set_global(PorDondeIba(parte, donde));
        let donde = if self.proyecto.is_some() { donde } else { Donde::ParaTodo };
        (self.parte, self.donde) = (parte, donde);
        let proyecto = self.proyecto.clone().or_else(crate::ias::casa).unwrap_or_default();
        self.vista = Sitios::de_verdad(&proyecto).map(|sitios| {
            let hay = Instaladas::cuales(cx);
            let todas = || Ia::TODAS.into_iter().filter(|ia| ia.conversa()).collect();
            let con = Contexto {
                sitios,
                donde,
                hay_proyecto: self.proyecto.is_some(),
                ias: if hay.is_empty() { todas() } else { hay },
                charla: self.charla.clone(),
                panel: cx.entity().downgrade(),
            };
            parte.abre(con, window, cx)
        });
        cx.notify();
    }

    fn cabecera(&self, cx: &mut Context<Self>) -> Div {
        let este = cx.entity().downgrade();
        let elige = self.proyecto.as_ref().map(|proyecto| {
            let proyecto = t!("Solo {}", crate::motor::herramienta::recorta(&nombre_de(proyecto), 28));
            let donde = [Donde::ParaTodo, Donde::Proyecto];
            let nombres = [SharedString::from(t!("Para todo")), proyecto.into()];
            piezas::segmentos(
                "hasta-donde",
                nombres.into_iter().zip(donde.map(|uno| uno == self.donde)).collect(),
                move |n, window, cx| {
                    este.update(cx, |este, cx| este.va_a(este.parte, donde[n], window, cx)).ok();
                },
                cx,
            )
        });
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(12.))
            .pl(px(20.))
            .pr(px(12.))
            .pt(px(14.))
            .pb(px(12.))
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .flex_1()
                    .min_w_0()
                    .gap_x(px(16.))
                    .gap_y(px(8.))
                    .child(
                        div()
                            .text_size(rems(1.25))
                            .line_height(rems(1.6))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("Tu sistema")),
                    )
                    .children(elige),
            )
            .child(
                boton("cierra-sistema", IconName::X, t!("Cerrar (Esc)"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoSistema::Cierra))),
            )
    }

    fn las_partes(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        div().v_flex().flex_none().w(px(190.)).gap(px(2.)).px(px(10.)).pb(px(12.)).children(
            Parte::TODAS.into_iter().enumerate().map(|(n, parte)| {
                let aqui = parte == self.parte;
                let tinta = if aqui { t.lana() } else { t.lana_media() };
                Button::new(("parte", n))
                    .ghost()
                    .selected(aqui)
                    .accessibility_label(parte.nombre())
                    .w_full()
                    .h(px(34.))
                    .justify_start()
                    .px(px(10.))
                    .rounded(crate::tema::esquina(8.))
                    .text_color(tinta)
                    .child(Icon::new(parte.icono()).size(px(16.)).flex_none().text_color(tinta))
                    .child(div().flex_1().min_w_0().truncate().text_left().child(parte.nombre()))
                    .on_click(cx.listener(move |este, _, window, cx| este.va_a(parte, este.donde, window, cx)))
            }),
        )
    }
}

impl Render for PanelSistema {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let dentro = div()
            .id("dentro-de-la-parte")
            .v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .pl(px(8.))
            .pr(px(20.))
            .pb(px(20.))
            .gap(px(12.))
            .child(piezas::tenue(self.parte.frase(), cx).flex_none().pt(px(6.)))
            .children(self.vista.clone());
        div()
            .id("velo-sistema")
            .absolute()
            .inset_0()
            .occlude()
            .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(AvisoSistema::Cierra)))
            .child(
                div()
                    .v_flex()
                    .mx_auto()
                    .mt(px(56.))
                    .w(px(860.))
                    .max_w(relative(0.95))
                    .h(relative(0.86))
                    .max_h(px(720.))
                    .rounded(crate::tema::esquina(14.))
                    .border_1()
                    .border_color(t.hebra_fuerte())
                    .bg(t.realce())
                    .shadow_lg()
                    .key_context(CONTEXTO)
                    // Dentro de un cuadro de escribir, Esc es suyo; fuera, llega como una tecla cualquiera.
                    .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                        cx.stop_propagation();
                        cx.emit(AvisoSistema::Cierra);
                    }))
                    .on_key_down(cx.listener(|este, tecla: &KeyDownEvent, window, cx| {
                        let en = Parte::TODAS.iter().position(|parte| *parte == este.parte).unwrap_or(0);
                        let va = match tecla.keystroke.key.as_str() {
                            "escape" => return cx.emit(AvisoSistema::Cierra),
                            "up" => en.saturating_sub(1),
                            "down" => (en + 1).min(Parte::TODAS.len() - 1),
                            _ => return,
                        };
                        if va != en && !tecla.keystroke.modifiers.modified() {
                            cx.stop_propagation();
                            este.va_a(Parte::TODAS[va], este.donde, window, cx);
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(self.cabecera(cx))
                    .child(div().flex().flex_1().min_h_0().child(self.las_partes(cx)).child(dentro))
                    // Con el tabulador se da la vuelta dentro: lo de detrás está tapado.
                    .focus_trap("tu-sistema", &self.foco),
            )
    }
}
