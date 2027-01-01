// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo va cada habilidad: sola, cuando la pides o aparte. Lo dice su cabecera, y solo Claude hace caso de eso.

use std::collections::HashMap;
use std::path::PathBuf;

use super::cabecera;
use super::cosas::{Clase, Cosa, principio};
use crate::ias::Ia;
use crate::idioma::t;

/// En pocas palabras, lo de cada habilidad que usa Claude.
pub fn de_todas(hay: &[Cosa]) -> HashMap<PathBuf, String> {
    hay.iter()
        .filter(|una| una.clase == Clase::Habilidad && una.de.contains(&Ia::Claude))
        .map(|una| (una.ruta.clone(), en_palabras(&principio(&una.ruta).unwrap_or_default())))
        .collect()
}

fn en_palabras(texto: &str) -> String {
    let suya = cabecera::de(texto).unwrap_or_default();
    let es = |clave, dicho: &str| cabecera::dice(suya, clave).is_some_and(|puesto| puesto.eq_ignore_ascii_case(dicho));
    let (solo_tu, solo_ella) = (es("disable-model-invocation", "true"), es("user-invocable", "false"));
    let cuando = match (solo_tu, solo_ella) {
        (true, true) => return t!("Apagada").into(),
        (true, false) => t!("Cuando la pides"),
        (false, true) => t!("Sola"),
        (false, false) => t!("Sola o cuando la pides"),
    };
    if !es("context", "fork") {
        return cuando.into();
    }
    let quien = match cabecera::dice(suya, "agent").filter(|quien| *quien != "general-purpose") {
        Some(quien) => t!("con «{quien}»"),
        None => t!("con un ayudante").into(),
    };
    if solo_tu { t!("Cuando la pides, aparte, {quien}") } else { t!("Aparte, {quien}") }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_una_dice_como_va() {
        for (cabecera, dicho) in [
            ("name: x", "Sola o cuando la pides"),
            ("disable-model-invocation: true", "Cuando la pides"),
            ("user-invocable: false", "Sola"),
            ("context: fork", "Aparte, con un ayudante"),
            ("context: fork\nagent: general-purpose", "Aparte, con un ayudante"),
            ("context: fork\nagent: revisor", "Aparte, con «revisor»"),
            ("context: fork\ndisable-model-invocation: true", "Cuando la pides, aparte, con un ayudante"),
            ("disable-model-invocation: true\nuser-invocable: false", "Apagada"),
        ] {
            assert_eq!(en_palabras(&format!("---\n{cabecera}\n---\n\nHaz esto.\n")), dicho, "{cabecera}");
        }
        assert_eq!(en_palabras("# Sin cabecera"), "Sola o cuando la pides");
    }
}
