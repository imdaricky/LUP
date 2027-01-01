// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se dice mientras la IA trabaja: cómo pararla, que se le puede escribir y cuándo lo va a leer.

use gpui_kit::{Pixels, SharedString};
use crate::idioma::t;

/// Junto al reloj. Con una sola vez no para: es fácil darle sin querer.
pub(super) const COMO_PARAR: &str = "Esc dos veces para parar";

/// El cuadro vacío, mientras trabaja. Lo más largo que quepa en una línea.
pub(super) fn invita(nombre: &str, lee_a_mitad: bool, cabe: Pixels, mide: impl Fn(&SharedString) -> Pixels) -> SharedString {
    let cuando = if lee_a_mitad { t!("lo lee al acabar este paso") } else { t!("lo lee en cuanto acabe") };
    let frases = [
        t!("Puedes escribir a {nombre} mientras trabaja: {cuando}"),
        t!("Escribe mientras trabaja: {cuando}"),
        t!("Escribe mientras trabaja").into(),
    ];
    frases.into_iter().map(SharedString::from).find(|frase| mide(frase) <= cabe).unwrap_or_else(|| t!("Escribe aquí").into())
}

/// Cuándo va a leer lo que se le ha escrito, con lo que lleva el paso en el que está si se hace esperar.
pub(super) fn al_acabar_el_paso(lleva: Option<u64>) -> String {
    lleva.map_or_else(|| t!("Lo lee al acabar este paso").into(), |segundos| t!("Lo lee al acabar este paso, lleva {}", en_corto(segundos)))
}

/// Dentro de una frase, sin los segundos que sobran: «2 min».
fn en_corto(segundos: u64) -> String {
    match segundos {
        0..60 => format!("{segundos} s"),
        60..3_600 => format!("{} min", segundos / 60),
        _ => format!("{} h {} min", segundos / 3_600, segundos / 60 % 60),
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{SharedString, px};

    use super::{al_acabar_el_paso, invita};

    #[test]
    fn dice_que_se_puede_escribir_con_lo_que_quepa() {
        let mide = |texto: &SharedString| px(texto.chars().count() as f32 * 7.);
        let dice = |lee, cabe| invita("Claude", lee, px(cabe), mide);
        assert_eq!(dice(true, 800.), "Puedes escribir a Claude mientras trabaja: lo lee al acabar este paso");
        assert_eq!(dice(false, 800.), "Puedes escribir a Claude mientras trabaja: lo lee en cuanto acabe");
        assert_eq!(dice(true, 400.), "Escribe mientras trabaja: lo lee al acabar este paso");
        assert_eq!((dice(true, 200.), dice(true, 90.)), ("Escribe mientras trabaja".into(), "Escribe aquí".into()));
    }

    #[test]
    fn dice_cuanto_lleva_el_paso_solo_si_se_sabe() {
        assert_eq!(al_acabar_el_paso(None), "Lo lee al acabar este paso");
        assert_eq!(al_acabar_el_paso(Some(12)), "Lo lee al acabar este paso, lleva 12 s");
        assert_eq!(al_acabar_el_paso(Some(135)), "Lo lee al acabar este paso, lleva 2 min");
        assert_eq!(al_acabar_el_paso(Some(3_900)), "Lo lee al acabar este paso, lleva 1 h 5 min");
    }
}
