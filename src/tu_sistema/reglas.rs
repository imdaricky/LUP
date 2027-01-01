// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las reglas sueltas de un proyecto: archivos pequeños que una IA lee siempre, o solo al tocar ciertos archivos.

use std::path::PathBuf;

use super::cosas::{dentro_de, principio};
use super::{Donde, Sitios, cabecera};
use crate::ias::Ia;
use crate::idioma::t;

#[derive(Debug, Clone, PartialEq)]
pub struct Regla {
    pub ia: Ia,
    pub nombre: String,
    /// Cuándo la lee, en una frase.
    pub cuando: String,
    pub ruta: PathBuf,
}

/// Dónde las busca cada IA, cómo acaban y con qué clave dicen para qué archivos son.
fn sitios_de(ia: Ia, donde: Donde, sitios: &Sitios) -> Option<(PathBuf, &'static str, &'static str)> {
    match (ia, donde) {
        (Ia::Claude, Donde::ParaTodo) => Some((sitios.claude.join("rules"), ".md", "paths")),
        (Ia::Claude, Donde::Proyecto) => Some((sitios.proyecto.join(".claude/rules"), ".md", "paths")),
        (Ia::Copilot, Donde::Proyecto) => {
            Some((sitios.proyecto.join(".github/instructions"), ".instructions.md", "applyTo"))
        }
        _ => None,
    }
}

pub fn mira(ias: &[Ia], donde: Donde, sitios: &Sitios) -> Vec<Regla> {
    let de_una = |ia: &Ia| {
        let Some((carpeta, fin, clave)) = sitios_de(*ia, donde, sitios) else { return vec![] };
        let mut rutas = vec![];
        dentro_de(&carpeta, 3, &mut rutas);
        rutas.sort();
        let una = |ruta: PathBuf| {
            let nombre = ruta.strip_prefix(&carpeta).ok()?.to_string_lossy().replace('\\', "/");
            let nombre = nombre.strip_suffix(fin)?.to_string();
            let texto = principio(&ruta).unwrap_or_default();
            let para = cabecera::de(&texto).map(|suya| cabecera::varias(suya, clave)).unwrap_or_default();
            Some(Regla { ia: *ia, nombre, cuando: cuando(*ia, &para), ruta })
        };
        rutas.into_iter().filter_map(una).collect()
    };
    ias.iter().flat_map(de_una).collect()
}

fn cuando(ia: Ia, para: &[String]) -> String {
    match para {
        [] if ia == Ia::Copilot => t!("Solo si se la das").into(),
        [] => t!("Siempre").into(),
        todas if todas.iter().any(|una| matches!(una.as_str(), "**" | "**/*")) => t!("Siempre").into(),
        todas => t!("Al tocar {}", todas.join(", ")),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::{Carpeta, pon};

    #[test]
    fn cada_regla_dice_cuando_se_lee() {
        let base = Carpeta::nueva("reglas");
        pon(&base, "obra/.claude/rules/precios.md", "---\npaths:\n  - src/precios/**\n---\n\n# Precios\n");
        pon(&base, "obra/.claude/rules/web/tono.md", "# El tono\n\nCercano.\n");
        pon(&base, "obra/.claude/rules/foto.png", "no es una regla");
        pon(&base, "obra/.github/instructions/css.instructions.md", "---\napplyTo: \"**/*.css\"\n---\nSin sombras.\n");
        pon(&base, "obra/.github/instructions/suelta.instructions.md", "Sin decir para qué.\n");
        let sitios = Sitios::de(&base, &base.join("obra"));
        let dichas = |ias: &[Ia]| -> Vec<(String, String)> {
            mira(ias, Donde::Proyecto, &sitios).into_iter().map(|una| (una.nombre, una.cuando)).collect()
        };
        let dos = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(dichas(&[Ia::Claude]), [dos("precios", "Al tocar src/precios/**"), dos("web/tono", "Siempre")]);
        assert_eq!(dichas(&[Ia::Copilot]), [dos("css", "Al tocar **/*.css"), dos("suelta", "Solo si se la das")]);
        assert!(dichas(&[Ia::Codex]).is_empty());
        assert!(mira(&[Ia::Claude], Donde::ParaTodo, &sitios).is_empty());
    }
}
