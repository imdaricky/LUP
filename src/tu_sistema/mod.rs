// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Tu sistema»: todo lo que se les configura a las IA, en un sitio y sin buscar archivos por el ordenador.
//!
//! Los archivos son de la persona y de sus IA, no de Lup: aquí se leen, se cuentan en llano y se cambia lo justo. Cada
//! parte es un archivo de lógica, que se prueba sin ventana, y otro que la pinta en `panel/`. Para añadir una, una
//! línea en `panel::Parte`.
//!
//! Las rutas y los formatos salen de la documentación de cada IA (estudio/claves-e-instrucciones.md, 2026-12-27).

mod cabecera;
mod como_va;
mod conexiones;
mod cosas;
mod escribe;
mod instrucciones;
pub(crate) mod json;
mod panel;
mod permisos;
mod peticion;
mod portapapeles;
mod reglas;
pub(crate) mod toml;
mod variables;

use std::path::{Path, PathBuf};

pub(crate) use cosas::cuando_salta;
pub use panel::{AvisoSistema, PanelSistema, teclas};
pub use permisos::{opencode_de_siempre, opencode_ya_lo_tiene_dicho};

/// Hasta dónde llega lo que se cambia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Donde {
    /// En todas las carpetas de la persona.
    ParaTodo,
    /// Solo en la que está abierta.
    Proyecto,
}

/// Dónde guarda sus cosas cada IA. Se dice desde fuera para poder probarlo en una casa inventada.
#[derive(Debug, Clone, PartialEq)]
pub struct Sitios {
    pub casa: PathBuf,
    pub proyecto: PathBuf,
    pub claude: PathBuf,
    /// Donde Claude apunta sus conexiones: no está con lo demás.
    pub claude_json: PathBuf,
    pub codex: PathBuf,
    pub opencode: PathBuf,
    pub copilot: PathBuf,
    pub gemini: PathBuf,
    pub grok: PathBuf,
}

impl Sitios {
    #[cfg(test)]
    pub fn de(casa: &Path, proyecto: &Path) -> Self {
        Self::con(casa, proyecto, |_| None)
    }

    /// Los de este ordenador, contando con quien los haya cambiado de sitio con una variable.
    pub fn de_verdad(proyecto: &Path) -> Option<Self> {
        let variable = |nombre: &str| std::env::var_os(nombre).filter(|valor| !valor.is_empty()).map(PathBuf::from);
        Some(Self::con(&crate::ias::casa()?, proyecto, variable))
    }

    fn con(casa: &Path, proyecto: &Path, variable: impl Fn(&str) -> Option<PathBuf>) -> Self {
        let otra_de_claude = variable("CLAUDE_CONFIG_DIR");
        Self {
            casa: casa.into(),
            proyecto: proyecto.into(),
            claude_json: otra_de_claude.as_deref().unwrap_or(casa).join(".claude.json"),
            claude: otra_de_claude.unwrap_or_else(|| casa.join(".claude")),
            codex: variable("CODEX_HOME").unwrap_or_else(|| casa.join(".codex")),
            opencode: variable("XDG_CONFIG_HOME").unwrap_or_else(|| casa.join(".config")).join("opencode"),
            copilot: variable("COPILOT_HOME").unwrap_or_else(|| casa.join(".copilot")),
            gemini: variable("GEMINI_CLI_HOME").unwrap_or_else(|| casa.into()).join(".gemini"),
            grok: variable("GROK_HOME").unwrap_or_else(|| casa.join(".grok")),
        }
    }

    /// Una ruta como se enseña: desde el proyecto o, si es de la casa, con «~».
    pub fn en_corto(&self, ruta: &Path) -> String {
        let (dentro, delante) = match (ruta.strip_prefix(&self.proyecto), ruta.strip_prefix(&self.casa)) {
            (Ok(dentro), _) => (dentro, ""),
            (_, Ok(dentro)) => (dentro, "~/"),
            _ => (ruta, ""),
        };
        format!("{delante}{}", dentro.to_string_lossy().replace('\\', "/"))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_respeta_a_quien_ha_movido_sus_cosas() {
        let sitios = Sitios::con(Path::new(r"C:\casa"), Path::new(r"C:\obra"), |nombre| {
            (nombre == "CLAUDE_CONFIG_DIR").then(|| r"D:\claude".into())
        });
        assert_eq!(sitios.claude_json, Path::new(r"D:\claude\.claude.json"));
        assert_eq!(sitios.claude, Path::new(r"D:\claude"));
        assert_eq!(sitios.codex, Path::new(r"C:\casa\.codex"));
        assert_eq!(
            Sitios::de(Path::new(r"C:\casa"), Path::new(r"C:\obra")).claude_json,
            Path::new(r"C:\casa\.claude.json")
        );
    }

    #[test]
    fn las_rutas_se_dicen_cortas() {
        // El proyecto suele estar dentro de la casa: manda él.
        let sitios = Sitios::de(Path::new(r"C:\casa"), Path::new(r"C:\casa\obra"));
        assert_eq!(sitios.en_corto(Path::new(r"C:\casa\obra\.claude\settings.json")), ".claude/settings.json");
        assert_eq!(sitios.en_corto(Path::new(r"C:\casa\.claude.json")), "~/.claude.json");
        assert_eq!(sitios.en_corto(Path::new(r"D:\otra\cosa.md")), "D:/otra/cosa.md");
    }
}
