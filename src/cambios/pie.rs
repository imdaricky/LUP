// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo de debajo de la lista: lo último que ha pasado, el mensaje con el que se guarda y la rama.

use std::collections::HashSet;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Cambios, archivos};
use crate::idioma::t;
use crate::marcar::Zona;
use crate::piezas::boton;
use crate::repo::Tocado;
use crate::tema::ConTintes as _;

/// La pieza de lo que se marca aquí. Va después de todas las de la lista.
pub const PIEZA: usize = usize::MAX - 1;

impl Cambios {
    /// Lo que no deja guardar, y cómo ha ido lo último que se ha hecho.
    pub(super) fn lo_dicho(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.t();
        self.marcado.pieza(PIEZA);
        let traba = self.foto.traba.clone().filter(|_| self.se_guarda()).map(|traba| self.marcado.llano(traba, cx));
        let dicho = self.dicho.as_ref().map(|dicho| (self.marcado.llano(dicho.texto.clone(), cx), dicho));
        if traba.is_none() && dicho.is_none() {
            return None;
        }
        let traba = traba.map(|traba| {
            div()
                .flex()
                .gap_2()
                .text_color(t.lana_media())
                .child(div().pt(px(3.)).child(Icon::new(IconName::Info).small()))
                .child(div().min_w_0().child(traba))
        });
        let dicho = dicho.map(|(texto, dicho)| {
            div()
                .flex()
                .items_start()
                .gap_2()
                .text_color(if dicho.ha_fallado { t.grana() } else { t.lana_media() })
                .child(div().flex_1().min_w_0().py(px(1.)).child(texto))
                .when(dicho.con_vuelta, |fila| {
                    fila.child(
                        Button::new("deshaz")
                            .outline()
                            .xsmall()
                            .label(t!("Deshacer"))
                            .tooltip("Ctrl+Z")
                            .on_click(cx.listener(|este, _, window, cx| este.deshaz(window, cx))),
                    )
                })
                .child(boton("olvida-lo-dicho", IconName::X, t!("Quitar el aviso")).xsmall().on_click(cx.listener(|este, _, _, cx| {
                    este.dicho = None;
                    cx.notify();
                })))
        });
        let zona = self.marcado.zona(Zona::Fija).v_flex().gap_2().px_4().py_2().border_t_1().border_color(t.hebra()).text_sm();
        Some(self.marcado.con_menu(zona.children(traba).children(dicho)).into_any_element())
    }

    pub(super) fn el_pie(&self, cx: &mut Context<Self>) -> Div {
        div()
            .v_flex()
            .flex_none()
            .children(self.lo_dicho(cx))
            .when(self.se_guarda() && !self.foto.tocados.is_empty(), |pie| pie.child(self.para_guardar(cx)))
            .child(self.la_rama(cx))
    }

    fn para_guardar(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let elegidos: Vec<&Tocado> = self.foto.tocados.iter().filter(|tocado| self.elegido(tocado)).collect();
        let a_medias = elegidos.iter().any(|tocado| self.a_medias(tocado));
        let total = self.foto.tocados.iter().filter(|tocado| tocado.pega().is_none()).count();
        let hay_mensaje = !self.mensaje.read(cx).value().trim().is_empty();
        let puede = !elegidos.is_empty() && hay_mensaje && self.foto.traba.is_none() && !self.guardando && !self.tocando;
        let nota = if a_medias { t!("De alguno, solo lo preparado") } else { t!("No se sube nada") };
        let nota = div().min_w_0().truncate().text_xs().text_color(t.lana_tenue()).child(nota);
        // En una columna estrecha no cabe al lado del botón: si dice algo que no se espera, va encima.
        let (encima, al_lado) = match self.estrecha {
            true => (a_medias.then_some(nota), div()),
            false => (None, nota),
        };
        div()
            .v_flex()
            .flex_none()
            .gap_2()
            .px_4()
            .pb_3()
            .pt_3()
            .border_t_1()
            .border_color(t.hebra())
            .child(
                div()
                    .rounded(crate::tema::esquina(11.))
                    .border_1()
                    .border_color(t.hebra())
                    .bg(t.hondo())
                    .px_1p5()
                    .py_1()
                    .child(Textarea::new(&self.mensaje).appearance(false)),
            )
            .children(encima)
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        Checkbox::new("todos")
                            .label(t!("Todos"))
                            .checked(total > 0 && elegidos.len() == total && !a_medias)
                            .indeterminate(a_medias || (!elegidos.is_empty() && elegidos.len() < total))
                            .disabled(total == 0)
                            .on_click(cx.listener(|este, todos: &bool, _, cx| {
                                este.fuera = match todos {
                                    true => HashSet::new(),
                                    false => este.foto.tocados.iter().map(|tocado| tocado.ruta.clone()).collect(),
                                };
                                cx.notify();
                            })),
                    )
                    .child(al_lado.flex_1())
                    .child(
                        Button::new("guarda")
                            .primary()
                            .small()
                            .label(letrero(self.guardando, elegidos.len()))
                            .tooltip(t!("Ctrl+Intro. Se queda en este ordenador"))
                            .disabled(!puede)
                            .on_click(cx.listener(|este, _, window, cx| este.guarda(window, cx))),
                    ),
            )
    }
}

fn letrero(guardando: bool, elegidos: usize) -> String {
    match (guardando, elegidos) {
        (true, _) => t!("Guardando").into(),
        (false, 0) => t!("Guardar").into(),
        (false, elegidos) => t!("Guardar {}", archivos(elegidos)),
    }
}

#[cfg(test)]
mod pruebas {
    use super::letrero;

    #[test]
    fn el_boton_dice_cuantos_se_guardan_si_hay_alguno() {
        assert_eq!(letrero(false, 0), "Guardar");
        assert_eq!(letrero(false, 1), "Guardar 1 archivo");
        assert_eq!(letrero(false, 12), "Guardar 12 archivos");
        assert_eq!(letrero(true, 3), "Guardando");
    }
}
