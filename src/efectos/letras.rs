// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! Letras que se encienden de una en una (de «SplitText»).

use gpui_kit::*;

use super::suave;
use crate::tema::ConTintes as _;

/// Cuánto se ve un sitio cuando las letras van encendidas hasta `parte`, de izquierda a derecha.
fn encendido(en: f32, parte: f32) -> f32 {
    const BORDE: f32 = 0.6;
    suave((parte * (1. + BORDE) - en) / BORDE)
}

/// Cada letra, con su sitio de 0 a 1.
fn letras(texto: &str) -> impl Iterator<Item = (std::ops::Range<usize>, f32)> + '_ {
    let cuantas = texto.chars().count().max(1) as f32;
    texto
        .char_indices()
        .enumerate()
        .map(move |(ix, (desde, letra))| (desde..desde + letra.len_utf8(), (ix as f32 + 0.5) / cuantas))
}

/// Un texto que se enciende de izquierda a derecha sobre el fondo de trabajo. Con `parte` en 1 está
/// entero.
pub fn se_enciende(texto: impl Into<SharedString>, parte: f32, cx: &App) -> StyledText {
    let (t, texto) = (cx.t(), texto.into());
    // El color va ya mezclado: uno transparente se pintaría encima del de siempre y no se notaría.
    let color = |en| t.pano().blend(t.lana().opacity(encendido(en, parte))).into();
    let colores: Vec<_> = letras(&texto).map(|(donde, en)| (donde, color(en))).collect();
    StyledText::new(texto).with_highlights(colores)
}

#[cfg(test)]
mod pruebas {
    use super::{encendido, letras};

    #[test]
    fn se_encienden_en_orden_y_acaban_todas() {
        assert!(encendido(0.05, 0.) < 0.01 || encendido(0.05, 0.) == 0.);
        assert!(encendido(0.1, 0.4) > encendido(0.9, 0.4));
        assert!(encendido(1., 1.) > 0.99);
    }

    #[test]
    fn no_parte_una_letra_con_tilde() {
        let texto = "¿Qué hacéis?";
        let trozos: Vec<_> = letras(texto).map(|(donde, _)| &texto[donde]).collect();
        assert_eq!(trozos.concat(), texto);
        assert_eq!(trozos.len(), texto.chars().count());
    }
}
