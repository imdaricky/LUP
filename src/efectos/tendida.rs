// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una hebra tendida que mide algo: la luz corre por ella hasta donde llega, y ahí lleva su nudo.

use gpui_kit::*;

/// `parte` va de 0 a 1. `marca` es un nudo más, quieto, para señalar un sitio. En una lista de varias, cada una va dentro
/// de algo con su nombre.
pub fn tendida(parte: f32, marca: Option<(f32, Hsla)>, alto: f32, luz: Hsla, floja: Hsla) -> impl IntoElement {
    let grueso = if alto < 8. { 1.5 } else { 2. };
    let tramo = move |color: Hsla| {
        div().absolute().top(px((alto - grueso) / 2.)).left_0().h(px(grueso)).rounded_full().bg(color)
    };
    let nudo = move |en: f32, mide: f32, color: Hsla| {
        let nudo = div().absolute().left(relative(en)).ml(px(-mide / 2.)).top(px((alto - mide) / 2.));
        nudo.size(px(mide)).rounded_full().bg(color)
    };
    let encendida = div().absolute().inset_0().with_spring("luz", corre_hasta(parte), move |hueco, parte| {
        hueco.child(tramo(luz).w(relative(parte))).child(nudo(parte, alto, luz))
    });
    // El último nudo cabe entero.
    div().px(px(alto / 2.)).child(
        div()
            .relative()
            .h(px(alto))
            .child(tramo(floja).w_full())
            .children(marca.map(|(en, color)| nudo(en, alto * 0.6, color)))
            .child(encendida),
    )
}

/// Cómo corre la luz por una hebra que mide algo: llega y se queda, sin rebotar.
pub fn corre_hasta(parte: f32) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(90., 19., 1.)).to(parte)
}
