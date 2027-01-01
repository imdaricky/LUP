// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La mesa de la clase, en un panel: explicar por partes, los apuntes, la chuleta, el repaso y los laboratorios. Nada de
//! aquí ejecuta lo que enseña.

mod apuntes;
mod chuleta;
mod explicar;
mod laboratorio;
mod repaso;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::apuntes::Apuntes;
use super::explica::{Clase as Trocea, Trozo};
use super::puerta::Pide;
use super::repaso::Repaso;
use super::{Clase, no_deja, profe};
use crate::conversacion::LADO;
use crate::escribir::ajuste;
use crate::idioma::t;
use crate::tema::{ConTintes as _, FIJA};

/// Lo ancho que llega a ser lo que se lee.
const ANCHO: Pixels = px(860.);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hoja {
    Explicar,
    Apuntes,
    Chuleta,
    Repaso,
    Laboratorio,
}

impl Hoja {
    pub const TODAS: [Hoja; 5] = [Hoja::Explicar, Hoja::Apuntes, Hoja::Chuleta, Hoja::Repaso, Hoja::Laboratorio];

    pub fn nombre(self) -> &'static str {
        match self {
            Hoja::Explicar => t!("Explicar"),
            Hoja::Apuntes => t!("Apuntes"),
            Hoja::Chuleta => t!("Chuleta"),
            Hoja::Repaso => t!("Repaso"),
            Hoja::Laboratorio => t!("Laboratorio"),
        }
    }
}

/// Lo que le toca hacer a la ventana.
#[derive(Debug, Clone, PartialEq)]
pub enum AvisoPanel {
    /// Dejarle esto escrito al profe. No se manda.
    Pregunta(String),
    /// Entrar en el laboratorio que se llama así.
    Entra(String),
    Dice(String),
    Falla(String),
}

pub struct PanelClase {
    foco: FocusHandle,
    hoja: Hoja,
    pegado: Entity<TextareaState>,
    trozos: Vec<Trozo>,
    busca: Entity<InputState>,
    /// La línea que se ha abierto, en la hoja que se mira.
    abierta: Option<String>,
    /// Se ha pedido borrar, y falta decir que sí.
    borrar: bool,
    repaso: repaso::EnMarcha,
    laboratorio: laboratorio::Escrito,
    corre: ScrollHandle,
}

impl EventEmitter<AvisoPanel> for PanelClase {}

impl Focusable for PanelClase {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.hoja {
            Hoja::Explicar => self.pegado.focus_handle(cx),
            Hoja::Chuleta => self.busca.focus_handle(cx),
            _ => self.foco.clone(),
        }
    }
}

impl PanelClase {
    pub fn nuevo(hoja: Hoja, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pegado = cx.new(|cx| {
            TextareaState::new(window, cx).auto_grow(1, 10).placeholder(t!("Pega una orden, un error o lo que te ha salido"))
        });
        let busca = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Busca una orden o lo que quieres hacer: borrar, permisos…")));
        cx.subscribe(&pegado, |este, _, suceso: &InputEvent, cx| {
            if matches!(suceso, InputEvent::Change) {
                este.explica_lo_pegado(cx);
            }
        })
        .detach();
        cx.subscribe(&busca, |este, _, suceso: &InputEvent, cx| {
            if matches!(suceso, InputEvent::Change) {
                este.abierta = None;
                cx.notify();
            }
        })
        .detach();
        cx.observe_global::<Clase>(|_, cx| cx.notify()).detach();
        cx.observe_global::<Apuntes>(|_, cx| cx.notify()).detach();
        cx.observe_global::<Repaso>(|_, cx| cx.notify()).detach();
        Self {
            foco: cx.focus_handle().tab_stop(true),
            hoja,
            pegado,
            trozos: vec![],
            busca,
            abierta: None,
            borrar: false,
            repaso: repaso::EnMarcha::default(),
            laboratorio: laboratorio::Escrito::nuevo(window, cx),
            corre: ScrollHandle::new(),
        }
    }

    pub fn hoja(&self) -> Hoja {
        self.hoja
    }

    pub fn pon(&mut self, hoja: Hoja, window: &mut Window, cx: &mut Context<Self>) {
        if self.hoja != hoja {
            self.hoja = hoja;
            (self.abierta, self.borrar) = (None, false);
            self.repaso = repaso::EnMarcha::default();
            self.corre.set_offset(Point::default());
        }
        let foco = self.focus_handle(cx);
        window.focus(&foco, cx);
        cx.notify();
    }

    /// Abre esa línea, o la cierra si es la que está abierta.
    fn abre(&mut self, cual: &str, cx: &mut Context<Self>) {
        self.abierta = if self.abierta.as_deref() == Some(cual) { None } else { Some(cual.into()) };
        cx.notify();
    }

    /// Un trozo de texto que se pulsa.
    fn letra(id: impl Into<ElementId>, dice: impl Into<SharedString>, cx: &App) -> Button {
        ajuste(id, false, cx).label(dice)
    }

    /// Lo que se le deja escrito al profe: lo suyo entre marcas, que es texto copiado, y la pregunta fuera.
    fn al_profe(&mut self, pregunta: &str, copiado: &str, cx: &mut Context<Self>) {
        let (tapado, _) = super::tapa::tapa(copiado);
        cx.emit(AvisoPanel::Pregunta(format!("{pregunta}\n\n{}", profe::copiado(&tapado))));
    }

    /// «Preguntar al profe», o por qué no se puede.
    fn boton_del_profe(
        &self,
        id: impl Into<ElementId>,
        cx: &mut Context<Self>,
        haz: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Button {
        let porque = no_deja(Pide::Explica);
        let boton = Self::letra(id, t!("Preguntar al profe"), cx).disabled(porque.is_some());
        let dice = porque.unwrap_or_else(|| t!("Se lo deja escrito, con las claves tapadas. Lo mandas tú").into());
        boton.tooltip(dice).on_click(cx.listener(move |este, _, _, cx| haz(este, cx)))
    }

    fn hojas(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let una = |hoja: Hoja, cx: &mut Context<Self>| {
            let aqui = hoja == self.hoja;
            let raya = div().absolute().left_0().right_0().bottom(px(-3.)).h(px(1.)).bg(t.lana());
            Button::new(hoja.nombre())
                .ghost()
                .small()
                .toggled(aqui)
                .accessibility_label(hoja.nombre())
                .child(
                    div()
                        .relative()
                        .text_color(if aqui { t.lana() } else { t.lana_tenue() })
                        .child(hoja.nombre())
                        .when(aqui, |letra| letra.child(raya)),
                )
                .on_click(cx.listener(move |este, _, window, cx| este.pon(hoja, window, cx)))
        };
        let tocan = Repaso::tocan(cx).len();
        div().h_flex().flex_wrap().flex_none().ml(px(-8.)).gap_x_1().children(Hoja::TODAS.map(|hoja| una(hoja, cx))).when(
            tocan > 0 && self.hoja != Hoja::Repaso,
            |fila| {
                let dice = t!("Hoy repasas {tocan}");
                fila.child(div().flex_1()).child(
                    Button::new("tocan")
                        .ghost()
                        .small()
                        .accessibility_label(dice.clone())
                        .child(div().text_color(t.azul_letra()).child(dice))
                        .on_click(cx.listener(|este, _, window, cx| este.pon(Hoja::Repaso, window, cx))),
                )
            },
        )
    }
}

/// Algo explicado por partes: cada trozo tal cual y, al lado, lo que hace.
fn por_partes(trozos: &[Trozo], cx: &App) -> Div {
    let t = cx.t();
    div().v_flex().gap_1().children(trozos.iter().map(|trozo| {
        let (tinta, dice) = match trozo.clase {
            Trocea::Orden => (t.lana(), t.lana()),
            Trocea::Mira => (t.azul_letra(), t.lana()),
            Trocea::NoSe => (t.lana_tenue(), t.lana_tenue()),
            _ => (t.lana_media(), t.lana_media()),
        };
        div()
            .flex()
            .flex_wrap()
            .gap_x_4()
            .child(div().w(px(220.)).flex_none().font_family(FIJA).text_sm().text_color(tinta).child(trozo.texto.clone()))
            .child(div().flex_1().min_w(px(200.)).text_color(dice).child(trozo.dice.clone()))
    }))
}

/// Una frase pequeña y callada.
fn callado(dice: impl Into<SharedString>, cx: &App) -> Div {
    div().text_sm().text_color(cx.t().lana_tenue()).child(dice.into())
}

/// Lo que dice un programa, tal cual.
fn tal_cual(dice: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .p_2()
        .bg(cx.t().hundido())
        .rounded(crate::tema::esquina(6.))
        .font_family(FIJA)
        .text_sm()
        .text_color(cx.t().lana_media())
        .child(dice.into())
}

impl Render for PanelClase {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dentro = match self.hoja {
            Hoja::Explicar => self.hoja_de_explicar(cx),
            Hoja::Apuntes => self.hoja_de_apuntes(cx),
            Hoja::Chuleta => self.hoja_de_chuleta(cx),
            Hoja::Repaso => self.hoja_de_repaso(cx),
            Hoja::Laboratorio => self.hoja_de_laboratorio(window, cx),
        };
        div()
            .v_flex()
            .size_full()
            .track_focus(&self.foco)
            .key_context("Clase")
            .px(LADO)
            .pt_1()
            .gap_3()
            .child(self.hojas(cx))
            .child(
                div()
                    .id("hoja")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.corre)
                    .child(div().v_flex().w_full().max_w(ANCHO).gap_3().pb_6().child(dentro)),
            )
    }
}
