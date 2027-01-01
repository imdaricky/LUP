// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! Un texto por el que pasa la luz, de izquierda a derecha (de «ShinyText»): el de lo que se está haciendo ahora.

use std::time::Duration;

use gpui_kit::*;

use super::reloj::{self, SeMueve};
use super::suave;
use crate::tema::ConTintes as _;

/// Lo que tarda en volver a pasar, en segundos, y qué parte de ese rato está pasando.
const VUELTA: f32 = 2.4;
const PASA: f32 = 0.7;
/// Lo ancha que es la luz, en letras.
const ANCHA: f32 = 5.5;

/// Por dónde va la luz, de 0 a 1. Todos los textos van a la vez.
#[derive(Default)]
struct Luz(f32);

impl SeMueve for Luz {
    fn pasa(&mut self, segundos: f32) -> Duration {
        self.0 = (self.0 + segundos / VUELTA).fract();
        Duration::from_millis(50)
    }
}

#[derive(Default)]
struct LaLuz(Option<Entity<Luz>>);

impl Global for LaLuz {}

fn la_luz(cx: &mut App) -> Entity<Luz> {
    if let Some(luz) = &cx.default_global::<LaLuz>().0 {
        return luz.clone();
    }
    let luz = cx.new(|_| Luz::default());
    cx.set_global(LaLuz(Some(luz.clone())));
    luz
}

/// Cuánta luz tiene la letra número `ix` de `cuantas`.
fn da_en(ix: usize, cuantas: usize, parte: f32) -> f32 {
    let centro = -ANCHA + (cuantas as f32 + 2. * ANCHA) * (parte / PASA).min(1.);
    1. - suave((ix as f32 + 0.5 - centro).abs() / ANCHA)
}

/// El texto apagado y, encima, el mismo con la luz pasando. Con menos movimiento se queda encendido y quieto.
pub fn reluce(texto: SharedString, cx: &App) -> impl IntoElement + use<> {
    let t = cx.t();
    let (apagado, encendido) = (t.lana_tenue(), t.lana());
    let quieto = cx.reduce_motion();
    let encima = texto.clone();
    let coloca = move |zona: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
        if quieto {
            return;
        }
        // Aquí se sabe con qué letra va; al pintar encima, ya no.
        let (estilo, rem) = (window.text_style(), window.rem_size());
        let mide = estilo.font_size.to_pixels(rem);
        let (texto, letra) = (encima.clone(), estilo.font());
        let luz = la_luz(cx);
        let pinta = move |luz: &mut Luz, window: &mut Window, cx: &mut Context<Luz>| {
            let cuantas = texto.chars().count();
            let tiras: Vec<TextRun> = texto
                .chars()
                .enumerate()
                .map(|(ix, una)| TextRun {
                    len: una.len_utf8(),
                    font: letra.clone(),
                    color: apagado.blend(encendido.opacity(da_en(ix, cuantas, luz.0))),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                })
                .collect();
            let linea = window.text_system().shape_line(texto.clone(), mide, &tiras, None);
            linea.paint(zona.origin, zona.size.height, TextAlign::Left, None, window, cx).ok();
        };
        reloj::pon(&luz, pinta, window, cx);
    };
    // Debajo solo ocupa el sitio: pintado dos veces se vería más gordo.
    let debajo = if quieto { encendido } else { transparent_black() };
    div()
        .relative()
        .flex_none()
        .child(div().text_color(debajo).child(texto))
        .child(canvas(coloca, |_, _, _, _| {}).absolute().inset_0())
}

#[cfg(test)]
mod pruebas {
    use super::{PASA, da_en};

    #[test]
    fn la_luz_entra_y_sale_entera() {
        let hay = |parte: f32| (0..20).map(|ix| da_en(ix, 20, parte)).fold(0_f32, f32::max);
        assert!(hay(0.) < 0.02 && hay(PASA) < 0.02 && hay(1.) < 0.02);
        assert!(hay(PASA / 2.) > 0.9);
    }

    #[test]
    fn va_de_izquierda_a_derecha() {
        let mas = |parte: f32| (0..20).max_by(|a, b| da_en(*a, 20, parte).total_cmp(&da_en(*b, 20, parte))).unwrap();
        assert!(mas(PASA * 0.3) < mas(PASA * 0.5) && mas(PASA * 0.5) < mas(PASA * 0.7));
    }
}
