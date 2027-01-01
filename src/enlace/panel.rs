// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Lup en el móvil»: encenderlo, el código que se enfoca, los móviles que hay dentro y apagarlo.

use std::mem::{Discriminant, discriminant};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Escape;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Apunte;
use crate::efectos::Codigo;
use crate::idioma::t;
use crate::marca::{self, Cara};
use crate::piezas::{boton, es_ahora, es_ayer, hace};
use crate::tema::ConTintes as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pide {
    Enciende { aunque_sea_publica: bool },
    Apaga,
    /// Un código para otro móvil.
    Codigo,
    Cierra,
}

pub enum AvisoPanel {
    Pide(Pide),
    Quita(String),
}

/// Cómo está todo. Lo pone el taller.
#[derive(Clone, Default)]
pub enum Va {
    #[default]
    Apagado,
    /// No se ha encendido, o se ha apagado solo, y por qué.
    NoPuede(String),
    Buscando,
    /// Windows la tiene por pública, y se llama así.
    RedPublica(String),
    Puesto { sitio: String, codigo: Option<Enfoca>, moviles: Vec<Apunte> },
}

#[derive(Clone)]
pub struct Enfoca {
    pub dibujo: Codigo,
    pub queda: Duration,
}

pub struct PanelMovil {
    foco: FocusHandle,
    va: Va,
    recoge_el_foco: bool,
}

impl EventEmitter<AvisoPanel> for PanelMovil {}

impl Focusable for PanelMovil {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

/// Lo que cambia qué botones hay.
fn forma(va: &Va) -> (Discriminant<Va>, bool, usize) {
    let (codigo, moviles) = match va {
        Va::Puesto { codigo, moviles, .. } => (codigo.is_some(), moviles.len()),
        _ => (false, 0),
    };
    (discriminant(va), codigo, moviles)
}

impl PanelMovil {
    pub fn nuevo(va: Va, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        Self { foco, va, recoge_el_foco: false }
    }

    pub fn pon(&mut self, va: Va, cx: &mut Context<Self>) {
        // El botón que se acaba de pulsar puede ya no estar, y con él se iría el teclado: Esc no cerraría esto.
        self.recoge_el_foco |= forma(&self.va) != forma(&va);
        self.va = va;
        cx.notify();
    }

    fn pide(id: &'static str, nombre: &'static str, que: Pide, cx: &mut Context<Self>) -> Button {
        Button::new(id).label(nombre).on_click(cx.listener(move |_, _, _, cx| cx.emit(AvisoPanel::Pide(que))))
    }

    fn cabecera(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let puesto = matches!(self.va, Va::Puesto { .. });
        let dicho = if puesto { t!("Encendido. Se apaga aquí, arriba en la barra o al cerrar Lup.") } else { t!("Apagado. Nadie puede entrar.") };
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(12.))
            .pl(px(20.))
            .pr(px(12.))
            .pt(px(16.))
            .pb(px(14.))
            .child(marca::lobo(40., if puesto { Cara::Atenta } else { Cara::Tranquila }, cx).flex_none())
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().text_size(rems(1.25)).line_height(rems(1.6)).font_weight(FontWeight::SEMIBOLD).child(t!("Lup en el móvil")))
                    .child(div().text_sm().line_height(rems(1.3)).text_color(t.lana_tenue()).child(dicho)),
            )
            .child(
                boton("cierra-movil", IconName::X, t!("Cerrar (Esc)"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoPanel::Pide(Pide::Cierra)))),
            )
    }

    fn sin_encender(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let cosa = |icono: IconName, dicho: &'static str| {
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(Icon::new(icono).small().flex_none().mt(px(2.)).text_color(t.lana_tenue()))
                .child(div().flex_1().min_w_0().line_height(rems(1.4)).text_color(t.lana_media()).child(dicho))
        };
        let explica = t!("Lee tus chats desde el móvil con cualquier IA, escríbeles, páralas y dales permiso. Sin cuentas: se enfoca un \
                       código y ya está.");
        let mut enciende = |nombre| Self::pide("enciende-movil", nombre, Pide::Enciende { aunque_sea_publica: false }, cx).primary();
        let abajo = match &self.va {
            Va::Buscando => div().text_color(t.lana_tenue()).child(t!("Mirando en qué red estás")),
            Va::NoPuede(porque) => div()
                .v_flex()
                .items_start()
                .gap(px(12.))
                .child(div().line_height(rems(1.4)).text_color(t.grana()).child(porque.clone()))
                .child(enciende(t!("Probar otra vez"))),
            _ => div().h_flex().child(enciende(t!("Encender"))),
        };
        div()
            .v_flex()
            .gap(px(14.))
            .child(div().max_w(px(500.)).line_height(rems(1.45)).child(explica))
            .child(cosa(IconName::Wifi, t!("El móvil tiene que estar en la misma wifi que este ordenador. Lup no abre nada a internet.")))
            .child(cosa(
                IconName::ShieldCheck,
                t!("La primera vez, Windows preguntará si Lup puede usar la red. Di que sí solo en las redes privadas."),
            ))
            .child(cosa(
                IconName::Lock,
                t!("Quien entre podrá mandar mensajes a tus IA. Lo delicado y los ajustes siguen siendo cosa de este ordenador."),
            ))
            .child(abajo.pt(px(4.)))
    }

    /// Azul no: no es que alguien te espere. Se dice claro, y el botón de siempre es el de dejarlo.
    fn en_una_publica(&self, nombre: &str, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let cual = if nombre.is_empty() { t!("Esta red").into() } else { t!("La red «{nombre}»") };
        let dicho = t!("Es lo que pone en una cafetería o un hotel: puede haber desconocidos en la misma wifi, y alguno podría intentar \
                     colarse. Si es la de tu casa, cámbiala a privada en la configuración de red de Windows y vuelve aquí.");
        div()
            .v_flex()
            .gap(px(12.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(t!("{cual} es pública para Windows")))
            .child(div().max_w(px(500.)).line_height(rems(1.45)).text_color(t.lana_media()).child(dicho))
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .pt(px(4.))
                    .child(Self::pide("deja-movil", t!("Dejarlo apagado"), Pide::Cierra, cx).primary())
                    .child(
                        Self::pide("enciende-en-publica", t!("Encenderlo de todas formas"), Pide::Enciende { aunque_sea_publica: true }, cx)
                            .ghost(),
                    ),
            )
    }

    fn el_codigo(enfoca: &Enfoca, cx: &App) -> Div {
        let t = cx.t();
        let minutos = enfoca.queda.as_secs().div_ceil(60);
        let queda = if minutos <= 1 { t!("Vale para un móvil, menos de un minuto más.").into() } else { t!("Vale para un móvil, {minutos} minutos más.") };
        let paso = |n: &'static str, dicho: &'static str| {
            div()
                .flex()
                .gap(px(10.))
                .child(div().flex_none().w(px(12.)).text_color(t.lana_tenue()).child(n))
                .child(div().flex_1().min_w_0().line_height(rems(1.4)).child(dicho))
        };
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(22.))
            .child(enfoca.dibujo.pinta(px(200.)))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w(px(220.))
                    .gap(px(10.))
                    .pt(px(4.))
                    .child(paso("1", t!("Pon el móvil en la misma wifi.")))
                    .child(paso("2", t!("Abre la cámara y enfoca el código.")))
                    .child(paso("3", t!("Toca el enlace que sale.")))
                    .child(div().pt(px(6.)).text_sm().line_height(rems(1.4)).text_color(t.lana_tenue()).child(queda))
                    .child(
                        div()
                            .text_sm()
                            .line_height(rems(1.4))
                            .text_color(t.lana_tenue())
                            .child(t!("Es como una llave: no lo enseñes ni lo mandes a nadie.")),
                    ),
            )
    }

    fn los_moviles(moviles: &[Apunte], cx: &mut Context<Self>) -> Option<Div> {
        let t = cx.t();
        if moviles.is_empty() {
            return None;
        }
        let filas = moviles.iter().enumerate().map(|(n, uno)| {
            let id = uno.id.clone();
            let cuando = match hace(uno.visto) {
                _ if uno.dentro => t!("Dentro ahora").into(),
                ya if es_ahora(&ya) => t!("Acaba de salir").into(),
                ayer if es_ayer(&ayer) => t!("Estuvo ayer").into(),
                hace => t!("Estuvo hace {hace}"),
            };
            div()
                .h_flex()
                .gap(px(10.))
                .py(px(7.))
                .border_t_1()
                .border_color(t.hebra())
                .child(Icon::new(IconName::Smartphone).small().text_color(if uno.dentro { t.azul_letra() } else { t.lana_tenue() }))
                .child(div().flex_1().min_w_0().truncate().child(uno.nombre.clone()))
                .child(div().flex_none().text_sm().text_color(t.lana_tenue()).child(cuando))
                .child(
                    Button::new(("quita-movil", n))
                        .ghost()
                        .small()
                        .label(t!("Quitar"))
                        .accessibility_label(t!("Quitar {}", uno.nombre))
                        .tooltip(t!("No podrá volver a entrar sin un código nuevo"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(AvisoPanel::Quita(id.clone())))),
                )
        });
        Some(div().v_flex().child(div().pb(px(6.)).text_sm().text_color(t.lana_tenue()).child(t!("Pueden entrar"))).children(filas))
    }

    fn encendido(sitio: &str, codigo: Option<&Enfoca>, moviles: &[Apunte], cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let otro = (codigo.is_none()).then(|| {
            let nombre = if moviles.is_empty() { t!("Sacar un código") } else { t!("Añadir otro móvil") };
            Self::pide("otro-codigo", nombre, Pide::Codigo, cx).map(|b| if moviles.is_empty() { b.primary() } else { b.outline() })
        });
        let vuelve = t!("Para volver a entrar desde uno de ellos, abre en él http://{sitio}");
        div()
            .v_flex()
            .gap(px(18.))
            .children(codigo.map(|codigo| Self::el_codigo(codigo, cx)))
            .children(Self::los_moviles(moviles, cx))
            .when(!moviles.is_empty() && codigo.is_none(), |caja| {
                caja.child(div().text_sm().line_height(rems(1.4)).text_color(t.lana_tenue()).child(vuelve))
            })
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(otro)
                    .child(Self::pide("apaga-movil", t!("Apagar"), Pide::Apaga, cx).outline()),
            )
    }
}

impl Render for PanelMovil {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.recoge_el_foco) {
            self.foco.focus(window, cx);
        }
        let t = cx.t();
        let dentro = match self.va.clone() {
            Va::RedPublica(nombre) => self.en_una_publica(&nombre, cx),
            Va::Puesto { sitio, codigo, moviles } => Self::encendido(&sitio, codigo.as_ref(), &moviles, cx),
            _ => self.sin_encender(cx),
        };
        div()
            .id("velo-movil")
            .absolute()
            .inset_0()
            .occlude()
            .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(AvisoPanel::Pide(Pide::Cierra))))
            .child(
                div()
                    .id("lup-en-el-movil")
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
                    .track_focus(&self.foco)
                    .key_context("Input")
                    .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                        cx.stop_propagation();
                        cx.emit(AvisoPanel::Pide(Pide::Cierra));
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(self.cabecera(cx))
                    .child(
                        div()
                            .id("movil-dentro")
                            .v_flex()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(20.))
                            .pt(px(2.))
                            .pb(px(20.))
                            .child(dentro),
                    ),
            )
    }
}
