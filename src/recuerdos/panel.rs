// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La memoria de un proyecto, para verla, cambiarla y borrarla.

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Apuntada, Nota, Recuerdos};
use crate::idioma::t;
use crate::largos::hoja::{AvisoHoja, Marco, una};
use crate::piezas::{boton, hace, nombre_de, nota};
use crate::tema::ConTintes as _;

/// Con una nota a medio cambiar, cuál es.
struct Cambiando {
    cual: usize,
    cuadro: Entity<TextareaState>,
    _oye: Subscription,
}

pub struct PanelRecuerdos {
    foco: FocusHandle,
    proyecto: PathBuf,
    nueva: Entity<TextareaState>,
    cambiando: Option<Cambiando>,
    /// La última que se ha borrado, y dónde estaba.
    borrada: Option<(usize, Nota)>,
    /// Lo que no ha podido ser.
    dicho: Option<&'static str>,
    _oyen: [Subscription; 2],
}

impl EventEmitter<AvisoHoja> for PanelRecuerdos {}

impl Focusable for PanelRecuerdos {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

/// De quién es, si no la escribió la persona, y de cuándo.
fn de_cuando(nota: &Nota) -> String {
    let cuando = match hace(nota.cuando) {
        dicho if dicho == t!("ahora") => t!("ahora mismo").to_string(),
        dicho if dicho == t!("ayer") => dicho,
        otro => t!("hace {otro}"),
    };
    nota.de.map_or(cuando.clone(), |ia| t!("La propuso {}, {cuando}", ia.nombre()))
}

impl PanelRecuerdos {
    /// `escrito` es algo que se quiere recordar y hay que acortar antes.
    pub fn nuevo(proyecto: PathBuf, escrito: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nueva = cx.new(|cx| {
            let cuadro = TextareaState::new(window, cx).auto_grow(1, 6).submit_on_enter(true);
            cuadro.placeholder(t!("Algo que deban saber todos sus chats")).default_value(escrito)
        });
        nueva.update(cx, |cuadro, cx| cuadro.focus(window, cx));
        let _oyen = [
            cx.subscribe_in(&nueva, window, |este, _, suceso: &InputEvent, window, cx| match suceso {
                InputEvent::PressEnter { shift: false, .. } => este.recuerda(window, cx),
                InputEvent::Change => {
                    este.dicho = None;
                    cx.notify();
                }
                _ => {}
            }),
            cx.observe_global::<Recuerdos>(|_, cx| cx.notify()),
        ];
        Self { foco: cx.focus_handle(), proyecto, nueva, cambiando: None, borrada: None, dicho: None, _oyen }
    }

    fn recuerda(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let escrito = self.nueva.read(cx).value().to_string();
        let proyecto = self.proyecto.clone();
        let como = Recuerdos::cambia(cx, |recuerdos| recuerdos.apunta(&proyecto, &escrito, None));
        self.dicho = (como != Apuntada::Si).then(|| como.dicho());
        if como == Apuntada::Si {
            self.borrada = None;
            self.nueva.update(cx, |cuadro, cx| cuadro.set_value("", window, cx));
        }
        cx.notify();
    }

    fn abre(&mut self, cual: usize, texto: String, window: &mut Window, cx: &mut Context<Self>) {
        let cuadro = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 6).submit_on_enter(true).default_value(texto));
        cuadro.update(cx, |cuadro, cx| cuadro.focus(window, cx));
        let _oye = cx.subscribe_in(&cuadro, window, |este, _, suceso: &InputEvent, window, cx| {
            if matches!(suceso, InputEvent::PressEnter { shift: false, .. }) {
                este.corrige(window, cx);
            }
        });
        (self.cambiando, self.dicho, self.borrada) = (Some(Cambiando { cual, cuadro, _oye }), None, None);
        cx.notify();
    }

    fn corrige(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Cambiando { cual, cuadro, .. }) = &self.cambiando else { return };
        let (cual, escrito, proyecto) = (*cual, cuadro.read(cx).value().to_string(), self.proyecto.clone());
        let como = Recuerdos::cambia(cx, |recuerdos| recuerdos.corrige(&proyecto, cual, &escrito));
        self.dicho = (como != Apuntada::Si).then(|| como.dicho());
        if como == Apuntada::Si {
            self.deja(window, cx);
        }
        cx.notify();
    }

    /// Deja como estaba la que se estaba cambiando. Devuelve si había alguna.
    fn deja(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let habia = self.cambiando.take().is_some();
        if habia {
            self.dicho = None;
            self.nueva.update(cx, |cuadro, cx| cuadro.focus(window, cx));
            cx.notify();
        }
        habia
    }

    fn borra(&mut self, cual: usize, cx: &mut Context<Self>) {
        let proyecto = self.proyecto.clone();
        self.cambiando = None;
        self.borrada = Recuerdos::cambia(cx, |recuerdos| recuerdos.borra(&proyecto, cual)).map(|nota| (cual, nota));
        cx.notify();
    }

    fn deshaz(&mut self, cx: &mut Context<Self>) {
        let Some((cual, nota)) = self.borrada.take() else { return };
        let proyecto = self.proyecto.clone();
        Recuerdos::cambia(cx, |recuerdos| recuerdos.devuelve(&proyecto, cual, nota));
        cx.notify();
    }

    fn fila(&self, cual: usize, nota: &Nota, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        if let Some(abierta) = self.cambiando.as_ref().filter(|abierta| abierta.cual == cual) {
            let guarda = Button::new("guarda-la-nota").small().outline().label(t!("Guardar"));
            let deja = Button::new("deja-la-nota").small().ghost().label(t!("Dejarla como estaba"));
            return div()
                .v_flex()
                .gap(px(6.))
                .py(px(6.))
                .child(Textarea::new(&abierta.cuadro).text_sm())
                .child(
                    div()
                        .h_flex()
                        .gap_1()
                        .child(guarda.on_click(cx.listener(|este, _, window, cx| este.corrige(window, cx))))
                        .child(deja.on_click(cx.listener(|este, _, window, cx| {
                            este.deja(window, cx);
                        }))),
                )
                .into_any_element();
        }
        let texto = nota.texto.clone();
        let cambia = boton(("cambia-nota", cual), IconName::PencilLine, t!("Cambiarla"))
            .xsmall()
            .on_click(cx.listener(move |este, _, window, cx| este.abre(cual, texto.clone(), window, cx)));
        let borra = boton(("borra-nota", cual), IconName::Trash, t!("Borrarla"))
            .xsmall()
            .on_click(cx.listener(move |este, _, _, cx| este.borra(cual, cx)));
        div()
            .flex()
            .items_start()
            .gap_2()
            .py(px(6.))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().line_height(rems(1.4)).child(nota.texto.clone()))
                    .child(div().text_xs().text_color(t.lana_tenue()).child(de_cuando(nota))),
            )
            .child(div().h_flex().flex_none().text_color(t.lana_tenue()).child(cambia).child(borra))
            .into_any_element()
    }
}

impl Render for PanelRecuerdos {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let recuerdos = Recuerdos::puestos(cx);
        let (se_usa, notas) = (recuerdos.se_usa(&self.proyecto), recuerdos.notas(&self.proyecto));
        let proyecto = self.proyecto.clone();
        let elige = Switch::new("con-memoria").small().checked(se_usa).on_click(move |si: &bool, _, cx| {
            Recuerdos::cambia(cx, |recuerdos| recuerdos.enciende(&proyecto, *si));
        });
        let explica = t!("Cada chat nuevo empieza con las seis que mejor le vienen, y su IA puede proponerte otras. Lo que Claude o \
                       Codex recuerden por su cuenta no se toca.");
        let algo = !self.nueva.read(cx).value().trim().is_empty();
        let recuerda = Button::new("recuerda").small().outline().label(t!("Recordar"));
        let nueva = div()
            .v_flex()
            .gap(px(6.))
            .child(Textarea::new(&self.nueva).text_sm())
            .children(self.dicho.map(|dicho| div().text_sm().text_color(t.azul_letra()).child(dicho)))
            .when(algo, |caja| {
                caja.child(div().h_flex().child(recuerda.on_click(cx.listener(|este, _, window, cx| este.recuerda(window, cx)))))
            });
        // Lo último apuntado, lo primero.
        let filas: Vec<_> = notas.iter().enumerate().rev().map(|(cual, nota)| self.fila(cual, nota, cx)).collect();
        let deshaz = self.borrada.as_ref().map(|_| {
            let boton = Button::new("devuelve-la-nota").small().ghost().label(t!("Deshacer"));
            let fila = div().h_flex().gap_2().text_sm().text_color(t.lana_tenue()).child(t!("Nota borrada."));
            fila.child(boton.on_click(cx.listener(|este, _, _, cx| este.deshaz(cx))))
        });
        let vacia = filas.is_empty().then(|| {
            nota(t!("Aún no hay ninguna. También puedes apuntar algo desde un chat: botón derecho, «Recordar esto»."), cx).text_sm()
        });
        let dentro = div()
            .gap(px(14.))
            .child(una(t!("Usarla en sus chats"), elige, explica, cx))
            .child(nueva)
            .children(deshaz)
            .children(vacia)
            .child(div().v_flex().when(!se_usa, |lista| lista.opacity(0.6)).children(filas));
        let foco = self.foco.clone();
        let marco = Marco {
            id: "memoria-del-proyecto",
            titulo: t!("Memoria del proyecto"),
            explica: t!("Lo que saben todos los chats de {}, con la IA que sea.", nombre_de(&self.proyecto)).into(),
            foco: &foco,
        };
        marco.con(dentro, Self::deja, cx)
    }
}
