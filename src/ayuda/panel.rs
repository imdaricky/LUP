// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «El lobo te ayuda»: qué puede hacer, con qué modelo, lo que gasta y lo que se le dice.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Escape, InputEvent, MoveDown, MoveUp, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::elige::Eligiendo;
use super::quien::dinero;
use super::{Ayuda, Cosa, Titulos};
use crate::claves::Claves;
use crate::cuentas::{Cuentas, Situacion};
use crate::ias::Ia;
use crate::idioma::t;
use crate::marca::{self, Cara};
use crate::motor::Capacidades;
use crate::piezas::{Pulsable as _, boton, con_puntos};
use crate::tema::ConTintes as _;

/// Lo que suele gastar cada cosa, para decirlo antes de encenderla.
const DE_UNO: u64 = 2_000;
const DE_AL_DIA: u64 = 3_000;
pub(super) const DE_UNA_PETICION: u64 = 2_500;

/// «2.000 fichas» y, si va por uso y se sabe, lo que es eso en dinero.
pub(super) fn lo_que_gasta(ayuda: &Ayuda, fichas: u64) -> String {
    let en_dinero = ayuda.costaria(fichas).map(|dinero| format!(" ({dinero})")).unwrap_or_default();
    t!("{} fichas{en_dinero}", con_puntos(fichas))
}

pub enum AvisoAyuda {
    /// Ponérselo también a los chats que ya hay.
    PonATodos,
    Para,
    ConectaClaude,
    /// Abrir «Agentes» por las claves.
    Claves,
    Cierra,
}

pub struct PanelAyuda {
    pub(super) foco: FocusHandle,
    /// Los modelos de Claude que tiene la persona.
    pub(super) sabe: Arc<Capacidades>,
    /// La lista de modelos, si está abierta.
    pub(super) eligiendo: Option<Eligiendo>,
    /// De qué IA es cada chat que sigue sin título.
    sin_titulo: Vec<Ia>,
    /// Lo que se le dice al modelo, mientras se cambia.
    encargo: Option<(Cosa, Entity<TextareaState>, Subscription)>,
    _miran: [Subscription; 3],
}

impl EventEmitter<AvisoAyuda> for PanelAyuda {}

impl Focusable for PanelAyuda {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl PanelAyuda {
    pub fn nuevo(sabe: Arc<Capacidades>, sin_titulo: Vec<Ia>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        Cuentas::pregunta_quien_esta(cx);
        let _miran = [
            cx.observe_global::<Ayuda>(|_, cx| cx.notify()),
            cx.observe_global::<Cuentas>(|_, cx| cx.notify()),
            cx.observe_global::<Claves>(|_, cx| cx.notify()),
        ];
        Self { foco, sabe, eligiendo: None, sin_titulo, encargo: None, _miran }
    }

    pub fn quedan(&mut self, sin_titulo: Vec<Ia>, cx: &mut Context<Self>) {
        self.sin_titulo = sin_titulo;
        cx.notify();
    }

    /// Enseña lo que se le pide para eso, o lo guarda si ya se veía.
    fn abre_el_encargo(&mut self, cosa: Cosa, window: &mut Window, cx: &mut Context<Self>) {
        if self.encargo.take().is_none_or(|(abierto, ..)| abierto != cosa) {
            let dice = Ayuda::puesta(cx).encargo(cosa).to_string();
            let cuadro = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 9).default_value(dice));
            let oye = cx.subscribe(&cuadro, move |_, cuadro, suceso: &InputEvent, cx| {
                if matches!(suceso, InputEvent::Change) {
                    let dice = cuadro.read(cx).value().to_string();
                    Ayuda::cambia(cx, |ayuda| ayuda.pon_encargo(cosa, &dice));
                }
            });
            self.encargo = Some((cosa, cuadro, oye));
        }
        cx.notify();
    }

    fn el_de_siempre(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((cosa, cuadro, _)) = &self.encargo {
            Ayuda::cambia(cx, |ayuda| ayuda.pon_encargo(*cosa, ""));
            cuadro.update(cx, |cuadro, cx| cuadro.set_value(cosa.el_de_siempre(), window, cx));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Cada cosa que sabe hacer

    /// Un nombre, lo que se elige a su derecha y, debajo, lo que hace y lo que cuesta.
    pub(super) fn una(&self, nombre: &'static str, elige: impl IntoElement, explica: String, cx: &App) -> Div {
        div()
            .v_flex()
            .gap(px(4.))
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(10.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(nombre))
                    .child(elige),
            )
            .child(div().max_w(px(470.)).text_sm().line_height(rems(1.35)).text_color(cx.t().lana_tenue()).child(explica))
    }

    fn los_titulos(&self, ayuda: &Ayuda, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let elige = div().h_flex().p(px(2.)).rounded(crate::tema::esquina(9.)).border_1().border_color(t.hebra()).text_sm().children(
            Titulos::TODOS.into_iter().enumerate().map(|(n, uno)| {
                let aqui = uno == ayuda.titulos;
                div()
                    .id(("titulos", n))
                    .pulsable(uno.nombre())
                    .px(px(9.))
                    .py(px(3.))
                    .rounded(crate::tema::esquina(7.))
                    .cursor_pointer()
                    .whitespace_nowrap()
                    .text_color(if aqui { t.lana() } else { t.lana_tenue() })
                    .map(|uno| if aqui { uno.bg(t.pulsado()) } else { uno.hover(|uno| uno.text_color(t.lana())) })
                    .child(uno.nombre())
                    .on_click(move |_, _, cx| Ayuda::cambia(cx, |ayuda| ayuda.titulos = uno))
            }),
        );
        let explica = t!(
            "Lee cada chat y le pone un nombre que se reconozca entre ochenta. Son unas {} cada vez, y como mucho cinco \
             veces por chat, según crece. El que pongas tú no se toca.",
            lo_que_gasta(ayuda, DE_UNO),
        );
        // Quien lee esos chats no es la IA con la que se hablaron.
        let pasan = match (&ayuda.con, ayuda.titulos) {
            (_, Titulos::No) | (None, Titulos::DeClaude) => None,
            (None, Titulos::Todos) => Some(t!("Lo que hables con las demás IA también pasa por Claude para esto.").to_string()),
            (Some(otro), _) => Some(t!("Lo que hables en esos chats también pasa por {} para esto.", otro.proveedor.nombre)),
        };
        self.una(t!("Títulos claros"), elige, explica, cx)
            .children(pasan.map(|dicho| div().text_sm().text_color(t.lana_media()).child(dicho)))
            .children(self.los_que_ya_hay(ayuda, cx))
            .when(ayuda.titulos != Titulos::No, |fila| fila.child(self.lo_que_se_le_dice(Cosa::Titulo, ayuda, cx)))
    }

    /// Ponérselo a los que ya había gasta de golpe: se dice cuánto y solo se hace si se pide.
    fn los_que_ya_hay(&self, ayuda: &Ayuda, cx: &mut Context<Self>) -> Option<Div> {
        let t = cx.t();
        let fila = div().h_flex().flex_wrap().gap(px(10.)).pt(px(4.)).text_sm();
        if let Some((van, todos)) = ayuda.tanda {
            let para = Button::new("deja-de-titular").small().ghost().label(t!("Parar"));
            return Some(
                fila.child(div().text_color(t.lana()).child(t!("Van {van} de {todos}")))
                    .child(para.on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoAyuda::Para)))),
            );
        }
        let cuantos = self.sin_titulo.iter().filter(|ia| ayuda.titula_a(**ia)).count();
        if cuantos == 0 {
            return None;
        }
        let nombre = if cuantos == 1 { t!("Ponérselo al que ya hay").into() } else { t!("Ponérselo a los {cuantos} que ya hay") };
        let gasta = t!("Unas {} en total", lo_que_gasta(ayuda, DE_UNO * cuantos as u64));
        Some(
            fila.child(
                Button::new("titula-los-que-hay")
                    .small()
                    .outline()
                    .label(nombre)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoAyuda::PonATodos))),
            )
            .child(div().text_color(t.lana_tenue()).child(gasta)),
        )
    }

    fn lo_que_se_le_dice(&self, cosa: Cosa, ayuda: &Ayuda, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let suyo = self.encargo.as_ref().filter(|(abierto, ..)| *abierto == cosa);
        let (abierto, cambiado) = (suyo.is_some(), ayuda.cambiado(cosa).is_some());
        let abre = div()
            .id(("lo-que-se-le-dice", cosa as usize))
            .pulsable(t!("Lo que se le dice al modelo"))
            .h_flex()
            .gap(px(4.))
            .py(px(4.))
            .text_sm()
            .cursor_pointer()
            .text_color(t.lana_tenue())
            .hover(|fila| fila.text_color(t.lana()))
            .child(t!("Lo que se le dice"))
            .when(cambiado, |fila| fila.child(t!("(cambiado por ti)")))
            .child(Icon::new(if abierto { IconName::ChevronDown } else { IconName::ChevronRight }).xsmall())
            .on_click(cx.listener(move |este, _, window, cx| este.abre_el_encargo(cosa, window, cx)));
        div().v_flex().child(div().h_flex().child(abre)).children(suyo.map(|(_, cuadro, _)| {
            div()
                .v_flex()
                .gap(px(6.))
                .child(Textarea::new(cuadro).text_sm())
                .when(cambiado, |caja| {
                    let vuelve = Button::new("el-de-siempre").small().ghost().label(t!("Volver al de siempre"));
                    caja.child(div().h_flex().child(
                        vuelve.on_click(cx.listener(|este, _, window, cx| este.el_de_siempre(window, cx))),
                    ))
                })
        }))
    }

    /// Algo que solo pasa al pulsar su botón: encenderlo es que el botón salga.
    fn con_su_boton(&self, cosa: Cosa, ayuda: &Ayuda, cx: &mut Context<Self>) -> Option<Div> {
        let (id, nombre, puesto, explica) = match cosa {
            Cosa::Titulo => return None,
            Cosa::AlDia => (
                "con-al-dia",
                t!("Ponerte al día"),
                ayuda.al_dia,
                t!(
                    "Si vuelves a un chat que ha hecho mucho, o que dejaste hace horas, sale un botón. Al pulsarlo, el lobo lo \
                     lee y te cuenta en cuatro líneas qué está hecho y qué te toca. Unas {} cada vez.",
                    lo_que_gasta(ayuda, DE_AL_DIA)
                ),
            ),
            Cosa::Peticion => (
                "con-peticion",
                t!("Ordenar lo que escribes"),
                ayuda.ordena,
                t!(
                    "Con veinte palabras escritas sale «Ordenar» debajo del cuadro, y también vale Ctrl E. Lo deja más claro ahí \
                     mismo, sin añadir nada, y puedes volver a lo tuyo. Solo gasta si lo pulsas: unas {} cada vez.",
                    lo_que_gasta(ayuda, DE_UNA_PETICION)
                ),
            ),
        };
        let elige = Switch::new(id).small().checked(puesto).on_click(move |si: &bool, _, cx| {
            Ayuda::cambia(cx, |ayuda| if cosa == Cosa::AlDia { ayuda.al_dia = *si } else { ayuda.ordena = *si });
        });
        let fila = self.una(nombre, elige, explica, cx);
        Some(fila.when(puesto, |fila| fila.child(self.lo_que_se_le_dice(cosa, ayuda, cx))))
    }

    fn los_pasos(&self, ayuda: &Ayuda, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let elige = Switch::new("con-pasos")
            .small()
            .checked(ayuda.pasos)
            .on_click(|si: &bool, _, cx| Ayuda::cambia(cx, |ayuda| ayuda.pasos = *si));
        let explica = t!("Claude se apunta lo que le queda y lo ves como «3 de 7», encima del cuadro. Suma unas 1.700 fichas a cada chat, y \
                       vale para los que abras desde ahora.");
        self.una(t!("Lista de pasos de Claude"), elige, explica.into(), cx)
    }

    fn lo_gastado(&self, ayuda: &Ayuda, cx: &App) -> Option<Div> {
        let t = cx.t();
        let fallo = ayuda.fallo.as_ref().map(|porque| div().text_color(t.grana()).child(t!("Lo último no ha salido. {porque}")));
        let veces = if ayuda.veces == 1 { t!("una vez").into() } else { t!("{} veces", con_puntos(ayuda.veces)) };
        let por_uso = if ayuda.dolares > 0. { t!(". Con tus claves, {}", dinero(ayuda.dolares)) } else { String::new() };
        let lleva = t!("Te ha ayudado {veces} y ha gastado {} fichas{por_uso}.", con_puntos(ayuda.fichas));
        let lleva = (ayuda.veces > 0).then(|| div().child(lleva));
        (fallo.is_some() || lleva.is_some()).then(|| {
            div()
                .v_flex()
                .flex_none()
                .gap(px(4.))
                .px(px(20.))
                .py(px(12.))
                .border_t_1()
                .border_color(t.hebra())
                .text_sm()
                .text_color(t.lana_tenue())
                .children(fallo)
                .children(lleva)
        })
    }

    /// Sin Claude no hay con qué hacerlo, y mejor saberlo antes de encender nada.
    fn falta_claude(&self, cx: &mut Context<Self>) -> Option<Div> {
        let con_otro = Ayuda::puesta(cx).con.is_some();
        if con_otro || !matches!(Cuentas::como_esta(Ia::Claude, cx), Situacion::NoEsta | Situacion::FaltaEntrar) {
            return None;
        }
        let conecta = Button::new("conecta-claude").small().primary().label(t!("Conectar Claude"));
        Some(
            div()
                .h_flex()
                .flex_wrap()
                .justify_between()
                .gap(px(10.))
                .text_sm()
                .child(div().child(t!("Va con tu cuenta de Claude, que aún no está conectada, o con una clave de otra IA.")))
                .child(conecta.on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoAyuda::ConectaClaude)))),
        )
    }

    fn cabecera(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(12.))
            .pl(px(20.))
            .pr(px(12.))
            .pt(px(16.))
            .pb(px(14.))
            .child(marca::lobo(40., Cara::Atenta, cx).flex_none())
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div().text_size(rems(1.25)).line_height(rems(1.6)).font_weight(FontWeight::SEMIBOLD).child(t!("El lobo te ayuda")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .line_height(rems(1.3))
                            .text_color(t.lana_tenue())
                            .child(t!("Hace solo lo que esté encendido aquí, y te dice lo que gasta.")),
                    ),
            )
            .child(boton("cierra-ayuda", IconName::X, t!("Cerrar (Esc)")).on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoAyuda::Cierra))))
    }
}

impl Render for PanelAyuda {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (t, ayuda) = (cx.t(), Ayuda::puesta(cx));
        let raya = || div().flex_none().h(px(1.)).bg(t.hebra());
        let dentro = div()
            .id("lo-que-hace-el-lobo")
            .v_flex()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(16.))
            .px(px(20.))
            .pt(px(2.))
            .pb(px(20.))
            .children(self.falta_claude(cx))
            .child(self.el_modelo(&ayuda, cx))
            .child(raya())
            .child(self.los_titulos(&ayuda, cx))
            .children([Cosa::AlDia, Cosa::Peticion].into_iter().filter_map(|cosa| {
                let suya = self.con_su_boton(cosa, &ayuda, cx)?;
                Some(div().v_flex().gap(px(16.)).child(raya()).child(suya))
            }))
            .child(raya())
            .child(self.lo_siguiente(&ayuda, cx))
            .child(raya())
            .child(self.los_pasos(&ayuda, cx));
        div()
            .id("velo-ayuda")
            .absolute()
            .inset_0()
            .occlude()
            .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(AvisoAyuda::Cierra)))
            .child(
                div()
                    .id("el-lobo-te-ayuda")
                    .v_flex()
                    .mx_auto()
                    .mt(px(64.))
                    .w(px(620.))
                    .max_w(relative(0.94))
                    .max_h(relative(0.86))
                    .rounded(crate::tema::esquina(14.))
                    .border_1()
                    .border_color(t.hebra_fuerte())
                    .bg(t.realce())
                    .shadow_lg()
                    .track_focus(&self.foco)
                    .key_context("Input")
                    .capture_action(cx.listener(|este, _: &MoveUp, window, cx| este.mueve(true, window, cx)))
                    .capture_action(cx.listener(|este, _: &MoveDown, window, cx| este.mueve(false, window, cx)))
                    .capture_action(cx.listener(|este, _: &Enter, window, cx| este.intro(window, cx)))
                    .capture_action(cx.listener(|este, _: &Escape, window, cx| {
                        cx.stop_propagation();
                        if !este.cierra_los_modelos(window, cx) {
                            cx.emit(AvisoAyuda::Cierra);
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(self.cabecera(cx))
                    .child(dentro)
                    .children(self.lo_gastado(&ayuda, cx)),
            )
    }
}
