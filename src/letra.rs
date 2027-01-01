// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuánto mide la letra, de 12 a 20: la de leer y la del código, cada una la suya. Se elige en una hoja que no oscurece
//! lo de debajo, para ver cómo queda el chat mientras se cambia.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, MoveDown, MoveUp};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::edicion;
use crate::flotante::hoja;
use crate::idioma::t;
use crate::piezas::{Pulsable as _, boton};
use crate::tema::{ConTintes as _, FIJA};

pub const MENOR: f32 = 12.;
pub const MAYOR: f32 = 20.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letras {
    pub texto: f32,
    pub codigo: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cual {
    Texto,
    Codigo,
}

fn cabe(letra: f32) -> f32 {
    letra.round().clamp(MENOR, MAYOR)
}

impl Letras {
    /// Las de siempre.
    pub fn de_serie() -> Self {
        let texto = if edicion::es_mr() { 14. } else { 15. };
        Self { texto, codigo: texto - 2. }
    }

    /// Las que se guardaron. Un Lup de antes solo apuntaba la de leer, y la del código iba detrás de ella.
    pub fn guardadas(texto: f32, codigo: f32) -> Self {
        let codigo = if codigo > 0. { codigo } else { texto.clamp(MENOR, MAYOR) - 2. };
        Self { texto: cabe(texto), codigo: cabe(codigo) }
    }

    /// Las dos a la vez, con Ctrl + y Ctrl −.
    pub fn con(self, paso: f32) -> Self {
        Self { texto: cabe(self.texto + paso), codigo: cabe(self.codigo + paso) }
    }

    fn la(self, cual: Cual) -> f32 {
        match cual {
            Cual::Texto => self.texto,
            Cual::Codigo => self.codigo,
        }
    }

    fn pon(&mut self, cual: Cual, mide: f32) {
        match cual {
            Cual::Texto => self.texto = cabe(mide),
            Cual::Codigo => self.codigo = cabe(mide),
        }
    }
}

pub enum AvisoLetra {
    Pon(Letras),
    Cierra,
}

pub struct PanelLetra {
    foco: FocusHandle,
    letras: Letras,
    /// La que cambian las flechas.
    en: Cual,
}

impl EventEmitter<AvisoLetra> for PanelLetra {}

impl Focusable for PanelLetra {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl PanelLetra {
    pub fn nuevo(letras: Letras, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        Self { foco, letras, en: Cual::Texto }
    }

    /// También cambian con Ctrl + y Ctrl −, sin pasar por aquí.
    pub fn pon(&mut self, letras: Letras, cx: &mut Context<Self>) {
        self.letras = letras;
        cx.notify();
    }

    fn elige(&mut self, cual: Cual, mide: f32, cx: &mut Context<Self>) {
        self.en = cual;
        self.letras.pon(cual, mide);
        cx.emit(AvisoLetra::Pon(self.letras));
        cx.notify();
    }

    fn teclea(&mut self, suceso: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if suceso.keystroke.modifiers.modified() {
            return;
        }
        let paso = match suceso.keystroke.key.as_str() {
            "left" => -1.,
            "right" => 1.,
            _ => return,
        };
        self.elige(self.en, self.letras.la(self.en) + paso, cx);
        cx.stop_propagation();
    }

    fn cambia_de_fila(&mut self, cual: Cual, cx: &mut Context<Self>) {
        self.en = cual;
        cx.notify();
    }

    fn fila(&self, cual: Cual, nombre: &'static str, cx: &mut Context<Self>) -> Div {
        let (t, aqui, puesta) = (cx.t(), self.en == cual, self.letras.la(cual));
        let medidas = (MENOR as u32..=MAYOR as u32).map(|mide| {
            let esta = puesta == mide as f32;
            let raya = div().absolute().left(px(6.)).right(px(6.)).bottom(px(3.)).h(px(1.)).bg(t.lana());
            div()
                .id((nombre, mide as usize))
                .relative()
                .h_flex()
                .justify_center()
                .w(px(30.))
                .h(px(30.))
                .rounded(crate::tema::esquina(6.))
                .text_size(px(14.))
                .text_color(if esta { t.lana() } else { t.lana_tenue() })
                .when(esta, |numero| numero.font_weight(FontWeight::SEMIBOLD).child(raya))
                .hover(|numero| numero.bg(t.roce()).text_color(t.lana()))
                .cursor_pointer()
                .pulsable(format!("{nombre}: {mide}"))
                .child(mide.to_string())
                .on_click(cx.listener(move |este, _, _, cx| este.elige(cual, mide as f32, cx)))
        });
        div()
            .h_flex()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .w(px(74.))
                    .text_size(px(14.))
                    .text_color(if aqui { t.lana() } else { t.lana_media() })
                    .when(cual == Cual::Codigo, |letrero| letrero.font_family(FIJA).text_size(px(13.)))
                    .child(nombre),
            )
            .child(div().h_flex().children(medidas))
    }
}

impl Render for PanelLetra {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let de_siempre = self.letras == Letras::de_serie();
        let cabecera = div()
            .h_flex()
            .justify_between()
            .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child(t!("Tamaño de la letra")))
            .child(boton("cierra-la-letra", IconName::X, t!("Cerrar (Esc)")).on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoLetra::Cierra))));
        let pie = div()
            .h_flex()
            .justify_between()
            .text_size(px(13.))
            .text_color(t.lana_tenue())
            .child(t!("Las dos a la vez, con Ctrl + y Ctrl −"))
            .when(!de_siempre, |pie| {
                pie.child(
                    Button::new("la-de-siempre").ghost().small().label(t!("Como siempre")).tooltip(t!("Volver al tamaño de siempre (Ctrl 0)")).on_click(
                        cx.listener(|este, _, _, cx| {
                            este.letras = Letras::de_serie();
                            cx.emit(AvisoLetra::Pon(este.letras));
                            cx.notify();
                        }),
                    ),
                )
            });
        // Lo suyo va en píxeles: los números no se pueden mover de debajo del ratón mientras se eligen.
        let dentro = div()
            .v_flex()
            .gap(px(6.))
            .pl(px(12.))
            .pr(px(6.))
            .py(px(6.))
            .line_height(px(22.))
            .child(cabecera)
            .child(self.fila(Cual::Texto, t!("El chat"), cx))
            .child(self.fila(Cual::Codigo, t!("El código"), cx))
            .child(div().h(px(30.)).child(pie));
        div().absolute().top(px(54.)).left_0().right_0().h_flex().justify_center().child(
            hoja(cx)
                .id("la-letra")
                .track_focus(&self.foco)
                .key_context("Input")
                .capture_action(cx.listener(|este, _: &MoveUp, _, cx| este.cambia_de_fila(Cual::Texto, cx)))
                .capture_action(cx.listener(|este, _: &MoveDown, _, cx| este.cambia_de_fila(Cual::Codigo, cx)))
                .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                    cx.stop_propagation();
                    cx.emit(AvisoLetra::Cierra);
                }))
                .capture_key_down(cx.listener(Self::teclea))
                .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(AvisoLetra::Cierra)))
                .child(dentro),
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::Letras;

    #[test]
    fn quien_viene_de_antes_tiene_la_del_codigo_detras_de_la_otra() {
        assert_eq!(Letras::guardadas(15., 0.), Letras::de_serie());
        assert_eq!(Letras::guardadas(18., 0.), Letras { texto: 18., codigo: 16. });
        // De 12 a 20, también si alguien ha tocado el archivo.
        assert_eq!(Letras::guardadas(12., 0.), Letras { texto: 12., codigo: 12. });
        assert_eq!(Letras::guardadas(99., 3.), Letras { texto: 20., codigo: 12. });
    }

    #[test]
    fn las_dos_suben_a_la_vez_y_ninguna_se_pasa() {
        let sube = Letras { texto: 19., codigo: 13. }.con(1.);
        assert_eq!(sube, Letras { texto: 20., codigo: 14. });
        assert_eq!(sube.con(1.), Letras { texto: 20., codigo: 15. });
        assert_eq!(Letras { texto: 15., codigo: 12. }.con(-1.), Letras { texto: 14., codigo: 12. });
    }
}
