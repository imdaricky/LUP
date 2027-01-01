// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Tus IA»: todas las que Lup sabe manejar, cuáles están listas y lo que le falta a cada una.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Escape, MoveDown, MoveUp};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::vista::lo_siguiente;
use super::{Cuentas, Paso, Situacion, conexion};
use crate::ias::{Ia, Instaladas};
use crate::logos::Casa;
use crate::piezas::{Pulsable as _, boton};
use crate::tema::ConTintes as _;

pub enum AvisoPanel {
    /// Se empieza ese paso con esa IA.
    Pide(Ia, Paso),
    /// Empezar un hilo con ella.
    Usa(Ia),
    Cierra,
}

pub struct Panel {
    foco: FocusHandle,
    /// Por cuál se va, y la que está desplegada.
    en: usize,
    abierta: Option<Ia>,
    _miran: [Subscription; 2],
}

impl EventEmitter<AvisoPanel> for Panel {}

impl Focusable for Panel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

fn todas() -> impl Iterator<Item = Ia> {
    Ia::TODAS.into_iter().filter(|ia| ia.conversa())
}

/// Lo que se dice de ella a la derecha, si no hay un botón.
fn palabra(como: Situacion) -> &'static str {
    match como {
        Situacion::EnMarcha(Paso::Instala) => "Instalando",
        Situacion::EnMarcha(Paso::Entra) => "Te espera en el navegador",
        Situacion::EnMarcha(Paso::PonAlDia) => "Poniéndose al día",
        Situacion::HaFallado(_) => "No ha salido",
        Situacion::Lista => "Lista",
        Situacion::NoEsta | Situacion::FaltaEntrar | Situacion::NoSeSabe => "",
    }
}

impl Panel {
    /// Con una ya desplegada, si se ha abierto por ella.
    pub fn nuevo(abierta: Option<Ia>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        Cuentas::pregunta_quien_esta(cx);
        Cuentas::mira_si_hay_nuevas(cx);
        let en = todas().position(|ia| Some(ia) == abierta).unwrap_or(0);
        let _miran = [
            cx.observe_global::<Cuentas>(|_, cx| cx.notify()),
            cx.observe_global::<Instaladas>(|_, cx| {
                Cuentas::pregunta_quien_esta(cx);
                cx.notify();
            }),
        ];
        Self { foco, en, abierta, _miran }
    }

    pub fn ensena(&mut self, ia: Ia, cx: &mut Context<Self>) {
        self.en = todas().position(|otra| otra == ia).unwrap_or(0);
        self.abierta = Some(ia);
        cx.notify();
    }

    fn mueve(&mut self, atras: bool, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let ultima = todas().count() - 1;
        self.en = if atras { self.en.saturating_sub(1) } else { (self.en + 1).min(ultima) };
        cx.notify();
    }

    /// Con Intro: primero la despliega y, si ya lo está, hace lo que toque.
    fn elige(&mut self, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let Some(ia) = todas().nth(self.en) else { return };
        let siguiente = lo_siguiente(ia, Cuentas::como_esta(ia, cx), Cuentas::hay_nueva(ia, cx));
        match siguiente.filter(|_| self.abierta == Some(ia)) {
            Some((_, paso)) => cx.emit(AvisoPanel::Pide(ia, paso)),
            None if self.abierta == Some(ia) && Cuentas::como_esta(ia, cx) == Situacion::Lista => cx.emit(AvisoPanel::Usa(ia)),
            None => self.ensena(ia, cx),
        }
    }

    fn una(&self, n: usize, ia: Ia, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let (como, nueva) = (Cuentas::como_esta(ia, cx), Cuentas::hay_nueva(ia, cx));
        let (abierta, elegida) = (self.abierta == Some(ia), self.en == n);
        let lista = como == Situacion::Lista;
        let mal = matches!(como, Situacion::HaFallado(_));
        let marca = match como {
            Situacion::Lista => Icon::new(IconName::CircleCheck).text_color(t.lana()),
            Situacion::HaFallado(_) => Icon::new(IconName::CircleAlert).text_color(t.grana()),
            Situacion::EnMarcha(_) => Icon::new(IconName::CircleDot).text_color(t.azul_letra()),
            _ => Icon::new(IconName::Circle).text_color(t.hebra_fuerte()),
        };
        // Desplegada, el botón está abajo, con su explicación.
        let siguiente = lo_siguiente(ia, como, nueva).filter(|_| !abierta && !mal).map(|(nombre, paso)| {
            let nombre = if paso == Paso::Entra { "Entrar" } else { nombre };
            Button::new(("empieza", n)).small().outline().label(nombre).on_click(cx.listener(move |este, _, _, cx| {
                este.ensena(ia, cx);
                cx.emit(AvisoPanel::Pide(ia, paso));
            }))
        });
        let color = if mal { t.grana() } else if lista { t.lana_media() } else { t.azul_letra() };
        let dice = siguiente.is_none().then(|| div().flex_none().text_sm().text_color(color).child(palabra(como)));
        // El botón va al lado, y no dentro: son dos cosas que se pueden pulsar.
        let nombrada = div()
            .id(("ia", n))
            .pulsable(ia.nombre())
            .h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .gap(px(12.))
            .cursor_pointer()
            .child(marca.size(px(16.)).flex_none())
            .child(Casa::de(ia, None).logo(18., if lista { t.lana() } else { t.lana_tenue() }))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.3)).child(ia.nombre()))
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .line_height(rems(1.1))
                            .text_color(t.lana_tenue())
                            .child(format!("De {}. {}", ia.ficha().de, ia.ficha().cuenta)),
                    ),
            )
            .children(dice)
            .on_click(cx.listener(move |este, _, _, cx| {
                este.en = n;
                este.abierta = if abierta { None } else { Some(ia) };
                cx.notify();
            }));
        let fila = div()
            .id(("fila", n))
            .h_flex()
            .gap(px(12.))
            .h(px(48.))
            .px(px(12.))
            .rounded(crate::tema::esquina(8.))
            .when(elegida && !abierta, |fila| fila.bg(t.roce()))
            .hover(|fila| fila.bg(t.roce()))
            .child(nombrada)
            .children(siguiente);
        let este = cx.entity().downgrade();
        div()
            .v_flex()
            .flex_none()
            .rounded(crate::tema::esquina(10.))
            .when(abierta, |caja| caja.bg(t.hondo()).border_1().border_color(t.hebra()))
            .child(fila)
            .when(abierta, |caja| {
                let camino = conexion(("camino", n), ia, move |paso, _, cx| {
                    este.update(cx, |_, cx| cx.emit(AvisoPanel::Pide(ia, paso))).ok();
                });
                let usa = lista.then(|| {
                    let boton = Button::new(("usa", n)).small().primary().label(format!("Empezar con {}", ia.nombre()));
                    div().h_flex().child(boton.on_click(cx.listener(move |_, _, _, cx| cx.emit(AvisoPanel::Usa(ia)))))
                });
                let dentro = div().v_flex().gap(px(10.)).pl(px(40.)).pr(px(14.)).pt(px(2.)).pb(px(14.));
                caja.child(dentro.child(camino).children(usa))
            })
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let filas: Vec<_> = todas().enumerate().map(|(n, ia)| self.una(n, ia, cx).into_any_element()).collect();
        let cabecera = div()
            .flex()
            .flex_none()
            .items_start()
            .gap_3()
            .pl(px(20.))
            .pr(px(12.))
            .pt(px(16.))
            .pb(px(10.))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().text_size(rems(1.25)).line_height(rems(1.6)).font_weight(FontWeight::SEMIBOLD).child("Tus IA"))
                    .child(
                        div().text_sm().line_height(rems(1.3)).text_color(t.lana_tenue()).child(
                            "Se entra en tu navegador, con tu cuenta de cada una. Lup no ve tus contraseñas.",
                        ),
                    ),
            )
            .child(
                boton("cierra-ias", IconName::X, "Cerrar (Esc)")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoPanel::Cierra))),
            );
        div()
            .id("velo-ias")
            .absolute()
            .inset_0()
            .occlude()
            .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(AvisoPanel::Cierra)))
            .child(
                div()
                    .id("tus-ia")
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
                    // Las teclas las recibe la hoja, que se hace pasar por un cuadro de escribir: son las mismas.
                    .track_focus(&self.foco)
                    .key_context("Input")
                    .capture_action(cx.listener(|este, _: &MoveUp, _, cx| este.mueve(true, cx)))
                    .capture_action(cx.listener(|este, _: &MoveDown, _, cx| este.mueve(false, cx)))
                    .on_action(cx.listener(|este, _: &Enter, _, cx| este.elige(cx)))
                    .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                        cx.stop_propagation();
                        cx.emit(AvisoPanel::Cierra);
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(cabecera)
                    .child(
                        div()
                            .id("las-ia")
                            .v_flex()
                            .min_h_0()
                            .overflow_y_scroll()
                            .gap(px(2.))
                            .px(px(8.))
                            .pb(px(10.))
                            .children(filas),
                    ),
            )
    }
}
