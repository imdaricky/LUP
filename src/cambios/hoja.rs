// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se abre encima de la vista: una hoja con su título, lo de dentro y sus botones.

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Escape;
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::{Cambios, Hoja, Mira};
use crate::idioma::t;
use crate::piezas::{boton, nombre_de};
use crate::repo::{Estado, Tocado};
use crate::tema::ConTintes as _;

impl Cambios {
    pub(super) fn abre_la_hoja(&mut self, hoja: Hoja, window: &mut Window, cx: &mut Context<Self>) {
        // Si lleva algo que escribir, ahí va el teclado.
        let foco = match &hoja {
            Hoja::Manda(manda) => manda.foco(cx),
            _ => self.foco_hoja.clone(),
        };
        self.hoja = Some(hoja);
        foco.focus(window, cx);
        cx.notify();
    }

    pub(super) fn cierra_la_hoja(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hoja.take().is_some() {
            self.foco.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn pinta_la_hoja(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let t = cx.t();
        let (titulo, dentro, pie) = match self.hoja.as_ref()? {
            Hoja::Manda(manda) => self.la_hoja_de_mandar(manda, window, cx),
            Hoja::Rama => self.la_hoja_de_la_rama(cx),
            Hoja::Quita(tocado) => self.la_hoja_de_quitar(tocado, cx),
        };
        let cabecera = div()
            .h_flex()
            .flex_none()
            .gap_2()
            .pl_4()
            .pr_2()
            .pt_3()
            .pb_2()
            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(titulo))
            .child(
                boton("cierra-la-hoja", IconName::X, t!("Cerrar (Esc)"))
                    .on_click(cx.listener(|este, _, window, cx| este.cierra_la_hoja(window, cx))),
            );
        let hoja = div()
            .id("la-hoja")
            .v_flex()
            .w(px(520.))
            .max_w(relative(0.94))
            .max_h(relative(0.92))
            .rounded(crate::tema::esquina(14.))
            .border_1()
            .border_color(t.hebra_fuerte())
            .bg(t.realce())
            .shadow_lg()
            .text_sm()
            .track_focus(&self.foco_hoja)
            .key_context("Input")
            .capture_action(cx.listener(|este, _: &Escape, window, cx| {
                cx.stop_propagation();
                este.cierra_la_hoja(window, cx);
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(cabecera)
            .child(div().id("dentro-de-la-hoja").flex_1().min_h_0().overflow_y_scroll().px_4().pt_1().pb_4().child(dentro))
            .children(pie.map(|pie| div().flex_none().px_4().py_3().border_t_1().border_color(t.hebra()).child(pie)));
        Some(
            div()
                .id("velo-de-los-cambios")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .justify_center()
                .items_center()
                .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|este, _, window, cx| {
                        // Al pulsar fuera, el teclado se iría a lo de debajo.
                        window.prevent_default();
                        este.cierra_la_hoja(window, cx);
                    }),
                )
                .child(hoja),
        )
    }

    // -----------------------------------------------------------------------------------------
    // Quitar un archivo entero, que se pregunta antes

    fn la_hoja_de_quitar(&self, tocado: &Tocado, cx: &mut Context<Self>) -> (String, AnyElement, Option<AnyElement>) {
        let t = cx.t();
        let nombre = nombre_de(std::path::Path::new(&tocado.ruta));
        let entonces = if self.mira == Mira::Todo { t!("en lo último guardado") } else { t!("cuando le escribiste") };
        let cuenta = self.cuentas.get(&tocado.ruta).copied();
        let cuenta = cuenta.or_else(|| self.parches.get(&tocado.ruta).map(|parche| parche.cuenta())).unwrap_or_default();
        let (titulo, que, boton) = match tocado.estado {
            Estado::Nuevo => (
                t!("¿Tirar «{nombre}» a la papelera?"),
                t!("Es un archivo nuevo: no está en lo de antes.").to_string(),
                t!("Tirarlo a la papelera"),
            ),
            Estado::Borrado => (
                t!("¿Recuperar «{nombre}»?"),
                t!("Vuelve a estar en su sitio, como estaba {entonces}."),
                t!("Recuperarlo"),
            ),
            _ => (
                t!("¿Quitar lo que cambia en «{nombre}»?"),
                t!("Se queda como estaba {entonces}.{}", lo_que_se_va(cuenta)),
                t!("Quitar lo que cambia"),
            ),
        };
        let dentro = div()
            .v_flex()
            .gap_2()
            .child(que)
            .child(div().text_color(t.lana_tenue()).child(t!("Se puede deshacer mientras Lup siga abierto. Está en {}.", tocado.ruta)));
        let botones = div()
            .h_flex()
            .justify_end()
            .gap_2()
            .child(
                Button::new("no-lo-quites")
                    .ghost()
                    .small()
                    .label(t!("Dejarlo como está"))
                    .on_click(cx.listener(|este, _, window, cx| este.cierra_la_hoja(window, cx))),
            )
            .child(Button::new("quita-el-archivo").primary().small().label(boton).on_click(cx.listener({
                let tocado = tocado.clone();
                move |este, _, window, cx| {
                    este.cierra_la_hoja(window, cx);
                    este.quita_el_archivo(tocado.clone(), window, cx);
                }
            })));
        (titulo, dentro.into_any_element(), Some(botones.into_any_element()))
    }
}

/// Las líneas que se van y las que vuelven, al quitar lo que cambia un archivo.
fn lo_que_se_va((pone, quita): (usize, usize)) -> String {
    let van = match pone {
        0 => None,
        1 => Some(t!("se quita 1 línea nueva").to_string()),
        varias => Some(t!("se quitan {varias} líneas nuevas")),
    };
    let vuelven = match quita {
        0 => None,
        1 => Some(t!("vuelve 1 de antes").to_string()),
        varias => Some(t!("vuelven {varias} de antes")),
    };
    let frase = van.into_iter().chain(vuelven).collect::<Vec<_>>().join(t!(" y "));
    let mut letras = frase.chars();
    letras.next().map_or(String::new(), |primera| format!(" {}{}.", primera.to_uppercase(), letras.as_str()))
}

#[cfg(test)]
mod pruebas {
    use super::lo_que_se_va;

    #[test]
    fn se_dice_cuantas_lineas_se_van_y_cuantas_vuelven() {
        assert_eq!(lo_que_se_va((0, 0)), "");
        assert_eq!(lo_que_se_va((1, 0)), " Se quita 1 línea nueva.");
        assert_eq!(lo_que_se_va((0, 3)), " Vuelven 3 de antes.");
        assert_eq!(lo_que_se_va((1, 1)), " Se quita 1 línea nueva y vuelve 1 de antes.");
        assert_eq!(lo_que_se_va((4, 6)), " Se quitan 4 líneas nuevas y vuelven 6 de antes.");
    }
}
