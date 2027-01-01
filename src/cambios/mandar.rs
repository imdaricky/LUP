// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Mandar los comentarios: a qué chat van y qué se le dice, que se ve y se puede cambiar antes.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::comentarios::{Comentario, Revision, para_la_ia};
use super::tocar::Dicho;
use super::{AvisoCambios, Cambios, Hoja, Mira, Turnos};
use crate::idioma::t;
use crate::piezas::nota;
use crate::tema::ConTintes as _;

/// Lo que se va a mandar.
pub struct Manda {
    numeros: Vec<u64>,
    /// `None`: a un chat nuevo.
    hilo: Option<u64>,
    /// La persona ya ha dicho a cuál.
    elegido: bool,
    cuadro: Entity<TextareaState>,
    /// Cuántos ya no están sobre las mismas líneas.
    cambiados: usize,
    /// Para no mandarlo dos veces con dos clics seguidos.
    ya: bool,
    _oye: Subscription,
}

impl Manda {
    pub(super) fn foco(&self, cx: &App) -> FocusHandle {
        self.cuadro.focus_handle(cx)
    }
}

/// Lleno, si es el elegido.
fn redondel(elegido: bool, cx: &App) -> Div {
    let t = cx.t();
    let borde = if elegido { t.lana() } else { t.hebra_fuerte() };
    let redondel = div().flex_none().size(px(14.)).rounded_full().border_1().border_color(borde);
    let punto = div().size(px(6.)).rounded_full().bg(t.lana());
    redondel.flex().items_center().justify_center().when(elegido, |redondel| redondel.child(punto))
}

impl Cambios {
    pub(super) fn sin_mandar(&self) -> Vec<&Comentario> {
        self.comentarios.iter().filter(|uno| uno.mandado.is_none()).collect()
    }

    pub(super) fn prepara_el_envio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.deja_de_escribir(cx);
        // Los números de las líneas, como están ahora en el disco: es lo que va a abrir la IA.
        let al_dia: Vec<(Comentario, bool)> = self
            .sin_mandar()
            .into_iter()
            .map(|uno| uno.al_dia(&std::fs::read_to_string(uno.raiz.join(&uno.ruta)).unwrap_or_default()))
            .collect();
        let cambiadas: Vec<u64> = al_dia.iter().filter(|(_, igual)| !igual).map(|(uno, _)| uno.numero).collect();
        let comentarios: Vec<Comentario> = al_dia.into_iter().map(|(uno, _)| uno).collect();
        if comentarios.is_empty() {
            return;
        }
        let recado = para_la_ia(&comentarios, &self.proyecto, &cambiadas);
        let cuadro = cx.new(|cx| TextareaState::new(window, cx).auto_grow(4, 14).default_value(recado));
        let _oye = cx.subscribe_in(&cuadro, window, |este, _, suceso: &InputEvent, window, cx| match suceso {
            InputEvent::PressEnter { secondary: true, .. } => este.manda(window, cx),
            _ => cx.notify(),
        });
        let numeros = comentarios.iter().map(|uno| uno.numero).collect();
        let manda = Manda { numeros, hilo: None, elegido: false, cuadro, cambiados: cambiadas.len(), ya: false, _oye };
        self.abre_la_hoja(Hoja::Manda(manda), window, cx);
        self.elige_a_quien(cx);
    }

    /// Si no lo ha dicho la persona, va al chat que hizo los cambios: el que se mira o el último que trabajó aquí.
    pub(super) fn elige_a_quien(&mut self, cx: &App) {
        let mirado = match self.mira {
            Mira::LoUltimo(hilo) => hilo,
            Mira::Todo => None,
        };
        let con_turno = Turnos::de(&self.foto.raiz, cx).into_iter().map(|turno| turno.hilo);
        let candidatos: Vec<u64> = mirado.into_iter().chain(con_turno).chain(self.chats.iter().map(|chat| chat.hilo)).collect();
        let suyo = candidatos.into_iter().find(|hilo| self.chat(*hilo).is_some());
        let esta = |hilo: u64| self.chats.iter().any(|chat| chat.hilo == hilo);
        if let Some(Hoja::Manda(manda)) = &mut self.hoja
            && (!manda.elegido || manda.hilo.is_some_and(|hilo| !esta(hilo)))
        {
            manda.hilo = suyo;
        }
    }

    fn manda(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Hoja::Manda(manda)) = &mut self.hoja else { return };
        let recado = manda.cuadro.read(cx).value().trim().to_string();
        if recado.is_empty() || std::mem::replace(&mut manda.ya, true) {
            return;
        }
        cx.emit(AvisoCambios::Manda { hilo: manda.hilo, recado, numeros: manda.numeros.clone() });
        self.cierra_la_hoja(window, cx);
    }

    /// Ya le han llegado a la IA. Se quedan aquí, apuntados como mandados.
    pub fn se_han_mandado(&mut self, numeros: &[u64], cx: &mut Context<Self>) {
        self.dicho = Some(match Revision::se_han_mandado(numeros, cx) {
            Ok(()) => Dicho::bien(match numeros.len() {
                1 => t!("Comentario mandado.").into(),
                varios => t!("{varios} comentarios mandados."),
            }),
            Err(error) => Dicho::mal(error),
        });
        self.rehaz(cx);
    }

    /// Guardado un archivo en git, los comentarios que ya se mandaron sobre él no pintan nada en los próximos cambios.
    pub(super) fn ya_han_servido(&mut self, rutas: &[String], cx: &mut Context<Self>) {
        let suyos = self.comentarios.iter().filter(|uno| uno.mandado.is_some() && rutas.contains(&uno.ruta));
        let suyos: Vec<u64> = suyos.map(|uno| uno.numero).collect();
        if !suyos.is_empty()
            && let Err(error) = Revision::quita(&suyos, cx)
        {
            self.dicho = Some(Dicho::mal(error));
        }
    }

    /// No han salido, y siguen aquí sin mandar.
    pub fn no_se_han_mandado(&mut self, porque: &str, cx: &mut Context<Self>) {
        self.dicho = Some(Dicho::mal(porque));
        cx.notify();
    }

    pub(super) fn la_hoja_de_mandar(
        &self,
        manda: &Manda,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> (String, AnyElement, Option<AnyElement>) {
        let t = cx.t();
        let titulo = match manda.numeros.len() {
            1 => t!("Mandar tu comentario").to_string(),
            varios => t!("Mandar tus {varios} comentarios"),
        };
        let uno = |id: usize, hilo: Option<u64>, nombre: String, detalle: String| {
            let aqui = manda.hilo == hilo;
            Button::new(("a-quien", id))
                .ghost()
                .small()
                .w_full()
                .selected(aqui)
                .accessibility_label(t!("Mandarlos a {nombre}, {detalle}"))
                .child(
                    div()
                        .h_flex()
                        .w_full()
                        .gap_2()
                        .child(redondel(aqui, cx))
                        .child(div().min_w_0().truncate().child(nombre))
                        .child(div().flex_none().text_xs().text_color(t.lana_tenue()).child(detalle)),
                )
                .on_click(cx.listener(move |este, _, _, cx| {
                    if let Some(Hoja::Manda(manda)) = &mut este.hoja {
                        (manda.hilo, manda.elegido) = (hilo, true);
                        cx.notify();
                    }
                }))
        };
        let chats = self.chats.iter().enumerate().map(|(ix, chat)| {
            let trabaja = if chat.trabaja { t!(", trabajando: lo leerá en cuanto pueda") } else { "" };
            uno(ix + 1, Some(chat.hilo), chat.titulo.clone(), format!("{}{trabaja}", chat.ia.nombre()))
        });
        let chats: Vec<_> = chats.collect();
        let cambiados = match manda.cambiados {
            0 => None,
            1 => Some(t!("En uno de los sitios ha cambiado algo desde que lo comentaste, y así se le dice.")),
            _ => Some(t!("En varios de los sitios ha cambiado algo desde que los comentaste, y así se le dice.")),
        };
        let dentro = div()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .id("los-chats")
                    .v_flex()
                    .gap_0p5()
                    .max_h(px(190.))
                    .overflow_y_scroll()
                    .children(chats)
                    .child(uno(0, None, t!("Un chat nuevo").into(), self.nuevo.nombre().into())),
            )
            .child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(nota(t!("Esto es lo que va a leer. Puedes cambiarlo."), cx))
                    .child(
                        div()
                            .rounded(crate::tema::esquina(9.))
                            .border_1()
                            .border_color(t.hebra())
                            .bg(t.hondo())
                            .px_1()
                            .py_1()
                            .child(Textarea::new(&manda.cuadro).appearance(false)),
                    ),
            )
            .children(cambiados.map(|dicho| div().text_color(t.lana_media()).child(dicho)));
        let vacio = manda.cuadro.read(cx).value().trim().is_empty();
        let botones = div()
            .h_flex()
            .justify_end()
            .gap_2()
            .child(
                Button::new("no-los-mandes")
                    .ghost()
                    .small()
                    .label(t!("Seguir comentando"))
                    .on_click(cx.listener(|este, _, window, cx| este.cierra_la_hoja(window, cx))),
            )
            .child(
                Button::new("mandalos")
                    .primary()
                    .small()
                    .label(t!("Mandar"))
                    .tooltip("Ctrl+Intro")
                    .disabled(vacio || manda.ya)
                    .on_click(cx.listener(|este, _, window, cx| este.manda(window, cx))),
            );
        (titulo, dentro.into_any_element(), Some(botones.into_any_element()))
    }
}
