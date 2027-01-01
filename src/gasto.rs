// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo gastado del plan de cada IA. En el lateral, una línea por IA; al tocarla, cada límite y cuándo vuelve a cero.

pub mod ocupan;
mod ritmo;

use std::collections::HashMap;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::{Enter, Escape, IndentInline, OutdentInline};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::efectos::tendida;
use crate::flotante::{Junto, hoja};
use crate::ias::Ia;
use crate::idioma::t;
use crate::motor::Limite;
use crate::piezas::ahora;
use crate::sistema;
use crate::selector::Percha;
use crate::tema::{ConTintes as _, Tintes};
pub use ritmo::fecha;
use ritmo::{Llega, llega, momento, rato};

/// De una IA, lo gastado de cada una de las ventanas de su plan.
pub type Gasto = (Ia, Vec<Limite>);

/// Desde cuánto se avisa.
const CASI: f32 = 0.8;

/// Lo que lleva gastado ahora mismo: si ya se ha renovado, nada, aunque ella no lo haya vuelto a decir.
fn lleva(limite: &Limite, ahora: u64) -> f32 {
    let renovado = limite.renueva > 0 && limite.renueva as u64 <= ahora;
    if renovado { 0. } else { limite.usado.clamp(0., 1.) }
}

/// El que antes la va a parar: el primero que se acabe a este ritmo o, si llegan todos, el más gastado.
fn el_que_aprieta(limites: &[Limite], ahora: u64) -> Option<(&Limite, f32)> {
    let se_acaba = |limite: &Limite| match llega(limite, ahora) {
        Some(Llega::Acabado) => 0,
        Some(Llega::No { se_acaba }) => se_acaba,
        _ => u64::MAX,
    };
    let con = limites.iter().map(|limite| (limite, lleva(limite, ahora), se_acaba(limite)));
    let aprieta = con.reduce(|a, b| if b.2 < a.2 || (b.2 == a.2 && b.1 > a.1) { b } else { a });
    aprieta.map(|(limite, lleva, _)| (limite, lleva))
}

/// La luz y la letra: callado mientras sobre, azul cuando falta poco y rojo cuando se ha acabado.
fn color(lleva: f32, t: &Tintes) -> (Hsla, Hsla) {
    match lleva {
        1.0.. => (t.grana(), t.grana()),
        CASI.. => (t.azul(), t.azul_letra()),
        _ => (t.lana_media(), t.lana_media()),
    }
}

fn tanto(lleva: f32) -> String {
    // Con lo último sin gastar no se dice «100 %».
    let tanto = if lleva < 1. { (lleva * 100.).round().min(99.) } else { 100. };
    format!("{tanto} %")
}

/// Lo que falta para que se reinicie, en segundos.
fn falta(limite: &Limite, ahora: u64) -> Option<u64> {
    u64::try_from(limite.renueva).ok()?.checked_sub(ahora).filter(|falta| *falta > 0)
}

/// «Se reinicia en 2 h 10 min», para el lateral.
fn cuando_vuelve(limite: &Limite, ahora: u64) -> Option<String> {
    Some(t!("Se reinicia en {}", rato(falta(limite, ahora)?)))
}

/// «Se reinicia el jueves a las 9:00, en 4 días», para el detalle.
fn cuando_exacto(limite: &Limite, ahora: u64) -> Option<String> {
    let falta = falta(limite, ahora)?;
    let dia = momento(sistema::de_aqui(ahora + falta), sistema::de_aqui(ahora));
    Some(t!("Se reinicia {dia}, en {}", rato(falta)))
}

/// Lo que se dice de si llega, con su color: solo se señala cuando no.
fn color_de(llega: Llega, t: &Tintes) -> Hsla {
    match llega {
        Llega::No { .. } => t.azul_letra(),
        Llega::Acabado => t.grana(),
        _ => t.lana_tenue(),
    }
}

fn nombre_de(limite: &Limite) -> &'static str {
    match limite.nombre {
        "Semana" => t!("Esta semana"),
        "Mes" => t!("Este mes"),
        "5 horas" => t!("Estas 5 horas"),
        otro => otro,
    }
}

/// «Claude ───●──── 24 %» y, debajo, cuándo se reinicia y si llega. Para el lateral: solo el límite que más aprieta.
pub fn linea((ia, limites): &Gasto, cx: &App) -> Option<impl IntoElement + use<>> {
    let t = cx.t();
    let ahora = ahora();
    let (limite, lleva) = el_que_aprieta(limites, ahora)?;
    let (luz, letra) = color(lleva, &t);
    let hebra = div().flex_1().min_w_0().child(tendida(lleva, None, 6., luz, t.hebra_fuerte()));
    let cifras = div()
        .h_flex()
        .gap(px(8.))
        .h(px(22.))
        .text_xs()
        .child(div().w(px(62.)).flex_none().truncate().text_color(t.lana_tenue()).child(ia.nombre()))
        .child(hebra)
        .child(div().w(px(34.)).flex_none().text_right().text_color(letra).child(tanto(lleva)));
    let debajo = cuando_vuelve(limite, ahora).map(|vuelve| {
        let llega = llega(limite, ahora).filter(|llega| !llega.corto().is_empty());
        div()
            .h_flex()
            .justify_between()
            .gap(px(8.))
            .pb(px(4.))
            .text_xs()
            .child(div().min_w_0().truncate().text_color(t.lana_tenue()).child(vuelve))
            .children(llega.map(|llega| div().flex_none().text_color(color_de(llega, &t)).child(llega.corto())))
    });
    Some(div().id(("gasto-de", *ia as usize)).v_flex().child(cifras).children(debajo))
}

pub struct CierraGasto;

/// La hoja con todo, por encima de su línea.
pub struct Detalle {
    gastos: Vec<Gasto>,
    abiertos: Vec<ocupan::Abierto>,
    /// Por su proceso.
    ocupan: HashMap<u32, u64>,
    _mide: Task<()>,
    foco: FocusHandle,
    percha: Percha,
    _al_irse: Subscription,
}

impl EventEmitter<CierraGasto> for Detalle {}

impl Focusable for Detalle {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Detalle {
    pub fn nuevo(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        // El teclado se ha ido a otra parte.
        let _al_irse = cx.on_blur(&foco, window, |_, _, cx| cx.emit(CierraGasto));
        let _mide = ocupan::vigila(cx);
        Self { gastos: vec![], abiertos: vec![], ocupan: HashMap::new(), _mide, foco, percha: Percha::default(), _al_irse }
    }

    pub fn percha(&self) -> Percha {
        self.percha.clone()
    }

    /// Con lo que se sepa ahora mismo. En el primer fotograma no sale: aún no se sabe dónde está su línea.
    pub fn flota(este: &Entity<Self>, gastos: Vec<Gasto>, abiertos: Vec<ocupan::Abierto>, cx: &mut App) -> Option<Deferred> {
        este.update(cx, |este, _| (este.gastos, este.abiertos) = (gastos, abiertos));
        let linea = este.read(cx).percha.sitio()?;
        Some(deferred(Junto::a(linea).por_encima().con(este.clone())))
    }

    fn de_una(&self, (ia, limites): &Gasto, cx: &App) -> impl IntoElement + use<> {
        let (t, ahora) = (cx.t(), ahora());
        let ventana = |(n, limite): (usize, &Limite)| {
            let lleva = lleva(limite, ahora);
            let (luz, letra) = color(lleva, &t);
            let cifras = div()
                .h_flex()
                .justify_between()
                .gap(px(12.))
                .child(div().min_w_0().truncate().child(nombre_de(limite)))
                .child(div().flex_none().text_color(if lleva < CASI { t.lana() } else { letra }).child(tanto(lleva)));
            let vuelve = cuando_exacto(limite, ahora).unwrap_or_else(|| t!("Recién puesto a cero").into());
            let llega = llega(limite, ahora);
            // Un nudo flojo donde acabaría a este ritmo.
            let al_final = llega.and_then(|llega| match llega {
                Llega::Si(al_final) => Some((al_final, t.lana_tenue())),
                _ => None,
            });
            let dicho = llega.map(|llega| {
                let dice = llega.largo(limite.renueva as u64, sistema::de_aqui, ahora);
                div().text_xs().text_color(color_de(llega, &t)).child(dice)
            });
            div()
                .id(("ventana", n))
                .v_flex()
                .gap(px(5.))
                .child(cifras)
                .child(tendida(lleva, al_final, 8., luz, t.hebra_fuerte()))
                .child(div().text_xs().text_color(t.lana_tenue()).child(vuelve))
                .children(dicho)
        };
        div()
            .id(("de", *ia as usize))
            .v_flex()
            .gap(px(12.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(ia.nombre()))
            .children(limites.iter().enumerate().map(ventana))
    }
}

impl Render for Detalle {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let cierra = |cx: &mut Context<Self>| {
            cx.stop_propagation();
            cx.emit(CierraGasto);
        };
        let suyos: Vec<_> = self.gastos.iter().enumerate().map(|(n, gasto)| {
            let raya = |caja: Div| caja.mt(px(14.)).pt(px(14.)).border_t_1().border_color(t.hebra());
            div().when(n > 0, raya).child(self.de_una(gasto, cx))
        }).collect();
        let con_gastos = !self.gastos.is_empty();
        let titular = || div().pb(px(12.)).text_sm().text_color(t.lana_tenue()).child(t!("Lo que llevas gastado de tu plan"));
        hoja(cx)
            .id("gasto")
            .track_focus(&self.foco)
            .key_context("Input")
            .capture_action(cx.listener(move |_, _: &Escape, _, cx| cierra(cx)))
            .capture_action(cx.listener(move |_, _: &Enter, _, cx| cierra(cx)))
            .capture_action(cx.listener(move |_, _: &IndentInline, _, cx| cierra(cx)))
            .capture_action(cx.listener(move |_, _: &OutdentInline, _, cx| cierra(cx)))
            .on_mouse_down_out(cx.listener(|este, raton: &MouseDownEvent, _, cx| {
                // Su línea la cierra ella: si no, el mismo toque la cerraría y la volvería a abrir.
                if !este.percha.sitio().is_some_and(|sitio| sitio.contains(&raton.position)) {
                    cx.emit(CierraGasto);
                }
            }))
            .child(
                div()
                    .v_flex()
                    .px(px(12.))
                    .py(px(9.))
                    .children(con_gastos.then(titular))
                    .children(suyos)
                    .children(self.lo_que_ocupan(cx).map(|suyo| suyo.when(con_gastos, |suyo| suyo.pt(px(18.))))),
            )
    }
}

#[cfg(test)]
mod pruebas {
    use super::{cuando_vuelve, el_que_aprieta, lleva, tanto};
    use crate::motor::Limite;

    fn limite(nombre: &'static str, usado: f32, renueva: i64) -> Limite {
        Limite { nombre, usado, renueva, dura: 0 }
    }

    #[test]
    fn en_el_lateral_sale_el_limite_que_antes_la_va_a_parar() {
        let limites = [limite("5 horas", 0.24, 9_000), limite("Semana", 0.61, 90_000)];
        let (cual, cuanto) = el_que_aprieta(&limites, 1_000).unwrap();
        assert_eq!((cual.nombre, tanto(cuanto).as_str()), ("Semana", "61 %"));
        assert!(el_que_aprieta(&[], 1_000).is_none());
        // Las 5 horas llevan menos, pero a este ritmo se acaban antes de reiniciarse. La semana llega.
        let deprisa = Limite { dura: 18_000, ..limite("5 horas", 0.5, 15_000) };
        let semana = Limite { dura: 604_800, ..limite("Semana", 0.61, 101_000) };
        assert_eq!(el_que_aprieta(&[semana.clone(), deprisa], 1_000).unwrap().0.nombre, "5 horas");
        assert_eq!(el_que_aprieta(&[semana], 1_000).unwrap().0.nombre, "Semana");
    }

    #[test]
    fn lo_que_ya_se_ha_renovado_vuelve_a_cero_aunque_ella_no_lo_haya_dicho() {
        let gastado = limite("5 horas", 0.97, 9_000);
        assert_eq!(lleva(&gastado, 8_999), 0.97);
        assert_eq!(lleva(&gastado, 9_000), 0.);
        assert_eq!(cuando_vuelve(&gastado, 9_000), None);
        // Si no dice cuándo, se cree lo que diga.
        assert_eq!(lleva(&limite("5 horas", 0.4, 0), 9_000), 0.4);
    }

    #[test]
    fn solo_dice_que_se_ha_acabado_cuando_se_ha_acabado() {
        assert_eq!([0., 0.244, 0.996, 1.].map(tanto), ["0 %", "24 %", "99 %", "100 %"]);
    }

    #[test]
    fn dice_cuanto_falta_como_se_habla() {
        let en = |falta: i64| cuando_vuelve(&limite("5 horas", 0.5, 1_000 + falta), 1_000).unwrap();
        assert_eq!(en(30), "Se reinicia en 1 min");
        assert_eq!(en(7_800), "Se reinicia en 2 h 10 min");
        assert_eq!(en(4 * 86_400 + 5), "Se reinicia en 4 días");
    }
}
