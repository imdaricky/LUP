// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Chats largos»: quién decide cuándo limpiar, la copia de lo hablado con Claude y, desde aquí, la memoria del proyecto.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::hoja::{AvisoHoja, Marco, una};
use super::{Largos, Manera};
use crate::guardado;
use crate::idioma::t;
use crate::piezas::{Pulsable as _, peso};
use crate::resguardo;
use crate::sistema;
use crate::tema::ConTintes as _;

pub struct PanelLargos {
    foco: FocusHandle,
    /// Cuántas copias hay y lo que ocupan, cuando se sabe.
    copias: Option<(usize, u64)>,
    fallo: Option<String>,
    _mira: Subscription,
}

impl EventEmitter<AvisoHoja> for PanelLargos {}

impl Focusable for PanelLargos {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

fn lo_que_hay((cuantas, ocupan): (usize, u64)) -> String {
    match cuantas {
        0 => t!("Aún no hay ninguna guardada.").into(),
        1 => t!("Hay una guardada, y ocupa {}.", peso(ocupan)),
        _ => t!("Hay {cuantas} guardadas, y ocupan {}.", peso(ocupan)),
    }
}

impl PanelLargos {
    pub fn nuevo(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        let _mira = cx.observe_global::<Largos>(|este, cx| este.cuenta(cx));
        let mut este = Self { foco, copias: None, fallo: None, _mira };
        este.cuenta(cx);
        este
    }

    fn cuenta(&mut self, cx: &mut Context<Self>) {
        let cuenta = cx.background_spawn(async { resguardo::cuanto_hay(&guardado::sitio()) });
        cx.spawn(async move |este, cx| {
            let hay = cuenta.await;
            este.update(cx, |este, cx| {
                este.copias = Some(hay);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn quita_las_copias(&mut self, window: &Window, cx: &mut Context<Self>) {
        let ventana = sistema::asa(window);
        let quita = cx.background_spawn(async move { resguardo::quita_todas(&guardado::sitio(), ventana) });
        cx.spawn(async move |este, cx| {
            let fallo = quita.await.err();
            este.update(cx, |este, cx| {
                este.fallo = fallo;
                este.cuenta(cx);
            })
            .ok();
        })
        .detach();
    }

    fn limpiar(&self, puesto: Manera, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let elige = div().h_flex().text_sm().children(Manera::TODAS.into_iter().enumerate().map(|(n, uno)| {
            let aqui = uno == puesto;
            div()
                .id(("limpia", n))
                .pulsable(uno.nombre())
                .px(px(9.))
                .py(px(3.))
                .rounded(crate::tema::esquina(7.))
                .cursor_pointer()
                .whitespace_nowrap()
                .text_color(if aqui { t.lana() } else { t.lana_tenue() })
                .map(|uno| if aqui { uno.bg(t.pulsado()) } else { uno.hover(|uno| uno.text_color(t.lana())) })
                .child(uno.nombre())
                .on_click(move |_, _, cx| Largos::cambia(cx, |largos| largos.limpia = uno))
        }));
        let explica = match puesto {
            Manera::Solo => t!("Pasada la mitad, la IA escribe una nota de lo hablado y sigue solo con ella. Lo hace sola, cuando sale a cuenta."),
            Manera::Pregunta => t!("Pasada la mitad, y cuando sale a cuenta, te ofrece seguir con una nota de lo hablado en vez de con todo."),
            Manera::Nunca => t!("Solo si lo pides tú, en el tanto por ciento que hay debajo de donde escribes."),
        };
        una(t!("Seguir con el contexto limpio"), elige, explica, cx)
    }

    fn la_copia(&self, puesta: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let elige = Switch::new("con-copia")
            .small()
            .checked(puesta)
            .on_click(|si: &bool, _, cx| Largos::cambia(cx, |largos| largos.copia = *si));
        let explica = t!("Claude borra sus conversaciones a los 30 días. Lup se queda una copia de las tuyas, en este ordenador, y si \
                       falta alguna la vuelve a poner.");
        let borra = self.copias.filter(|(cuantas, _)| *cuantas > 0).map(|(cuantas, _)| {
            Button::new("borra-las-copias")
                .ghost()
                .xsmall()
                .label(if cuantas == 1 { t!("Borrarla") } else { t!("Borrarlas") })
                .tooltip(t!("Van a la papelera de Windows. Lo que aún guarde Claude sigue ahí"))
                .on_click(cx.listener(|este, _, window, cx| este.quita_las_copias(window, cx)))
        });
        let hay = self.copias.map(|hay| {
            let fila = div().h_flex().flex_wrap().gap_2().text_sm().text_color(t.lana_tenue());
            fila.child(lo_que_hay(hay)).children(borra)
        });
        let fallo = self.fallo.clone().map(|porque| div().text_sm().text_color(t.grana()).child(porque));
        una(t!("Una copia de lo que hablas con Claude"), elige, explica, cx).children(hay).children(fallo)
    }

    fn la_memoria(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let abre = Button::new("abre-la-memoria").small().outline().label(t!("Ver las notas"));
        let abre = abre.on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoHoja::Memoria)));
        una(t!("Memoria del proyecto"), abre, t!("Notas cortas que saben todos los chats de un proyecto, con la IA que sea."), cx)
    }
}

impl Render for PanelLargos {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (t, largos) = (cx.t(), Largos::puesto(cx));
        let raya = || div().flex_none().h(px(1.)).bg(t.hebra());
        let dentro = div()
            .gap(px(16.))
            .child(self.limpiar(largos.limpia, cx))
            .child(raya())
            .child(self.la_copia(largos.copia, cx))
            .child(raya())
            .child(self.la_memoria(cx));
        let foco = self.foco.clone();
        let marco = Marco {
            id: "chats-largos",
            titulo: t!("Chats largos"),
            explica: t!("Cuanto más lleva un chat, más gasta cada mensaje y peor atiende.").into(),
            foco: &foco,
        };
        marco.con(dentro, |_: &mut Self, _, _| false, cx)
    }
}

#[cfg(test)]
mod pruebas {
    use super::lo_que_hay;

    #[test]
    fn dice_cuantas_copias_hay_y_lo_que_ocupan() {
        assert_eq!(lo_que_hay((0, 0)), "Aún no hay ninguna guardada.");
        assert!(lo_que_hay((1, 2048)).starts_with("Hay una guardada, y ocupa "));
        assert!(lo_que_hay((12, 2048)).starts_with("Hay 12 guardadas, y ocupan "));
    }
}
