// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una hebra cerrada en un arco: la luz corre por ella hasta donde llega lo que mide, y ahí lleva un nudo.

use std::f32::consts::TAU;

use gpui_kit::*;

/// Lo que mide de lado a lado, y lo gruesas que van la hebra, la luz y su nudo.
const LADO: f32 = 15.;
const HEBRA: f32 = 1.5;
const LUZ: f32 = 2.;
const NUDO: f32 = 4.4;

/// `parte` va de 0 a 1. Al cambiar, la luz va hasta el sitio nuevo sin saltos.
pub fn arco(parte: f32, luz: Hsla, hebra: Hsla) -> impl IntoElement {
    // Un punto más abajo: así va centrado con las cifras, que no llegan a lo alto de su línea.
    let hueco = div().relative().top(px(1.)).flex_none().size(px(LADO));
    hueco.with_spring("arco", corre_hasta(parte), move |hueco, parte| {
        let pinta = move |zona: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
            traza(zona, 1., HEBRA, hebra, window);
            traza(zona, parte, LUZ, luz, window);
            let nudo = Bounds::centered_at(en(zona, parte), size(px(NUDO), px(NUDO)));
            window.paint_quad(fill(nudo, luz).corner_radii(px(NUDO / 2.)));
        };
        hueco.child(canvas(|_, _, _| {}, pinta).size_full())
    })
}

/// Cómo corre la luz por una hebra que mide algo: llega y se queda, sin rebotar.
pub fn corre_hasta(parte: f32) -> SpringAnimation<f32> {
    SpringAnimation::new(SpringConfig::new(90., 19., 1.)).to(parte)
}

/// Un sitio de la vuelta, que empieza arriba y va hacia la derecha.
fn en(zona: Bounds<Pixels>, parte: f32) -> Point<Pixels> {
    let radio = (LADO - NUDO) / 2.;
    let (seno, coseno) = (parte * TAU).sin_cos();
    zona.center() + point(px(radio * seno), px(-radio * coseno))
}

fn traza(zona: Bounds<Pixels>, hasta: f32, grosor: f32, color: Hsla, window: &mut Window) {
    const PASOS: f32 = 48.;
    let mut camino = PathBuilder::stroke(px(grosor));
    camino.move_to(en(zona, 0.));
    for paso in 1..=(PASOS * hasta).ceil() as u32 {
        camino.line_to(en(zona, (paso as f32 / PASOS).min(hasta)));
    }
    if let Ok(camino) = camino.build() {
        window.paint_path(camino, color);
    }
}
