// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que tiene permitido Claude: las reglas que se han ido guardando, dichas en llano y con su sitio, y cómo quitarlas.
//! De las demás IA se sabe en qué archivo están, y se abre.

use std::path::PathBuf;

use super::escribe::{self, Pega};
use super::json::{self, Nodo};
use super::{Donde, Sitios};
use crate::ias::Ia;
use crate::motor::permisos_claude;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trato {
    Puede,
    Pregunta,
    Nunca,
}

impl Trato {
    pub const TODOS: [Trato; 3] = [Trato::Puede, Trato::Pregunta, Trato::Nunca];

    pub fn nombre(self) -> &'static str {
        match self {
            Trato::Puede => "Puede sin preguntarte",
            Trato::Pregunta => "Te pregunta siempre",
            Trato::Nunca => "No puede nunca",
        }
    }
}

/// Qué es, y con eso, cómo se quita.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Clase {
    Regla(Trato),
    /// Una carpeta de fuera del proyecto en la que puede entrar.
    Carpeta,
    /// Cómo empieza cada sesión.
    Modo,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Regla {
    pub ruta: PathBuf,
    /// Tal como está escrita.
    pub escrita: String,
    /// En llano.
    pub dicha: String,
    /// La ha guardado la persona solo para ella, y no va con el proyecto.
    pub privada: bool,
    clase: Clase,
}

impl Regla {
    pub fn trato(&self) -> Trato {
        match self.clase {
            Clase::Regla(trato) => trato,
            Clase::Carpeta | Clase::Modo => Trato::Puede,
        }
    }

    /// Cómo se pregunta antes de quitarla.
    pub fn quitarla(&self) -> &'static str {
        match self.trato() {
            Trato::Puede => "¿Quito este permiso?",
            Trato::Pregunta => "¿Quito esta regla?",
            Trato::Nunca => "¿Quito esta prohibición?",
        }
    }

    /// Quitar un permiso hace que vuelva a preguntar; quitar una prohibición, que pueda.
    pub fn al_quitarla(&self) -> &'static str {
        match self.trato() {
            Trato::Puede => "Volverá a preguntarte.",
            Trato::Pregunta => "Seguirá la regla general, y puede que no te pregunte.",
            Trato::Nunca => "Dejará de estar prohibido.",
        }
    }

    pub fn quita(&self) -> Result<(), Pega> {
        let lista = match self.clase {
            Clase::Regla(Trato::Puede) => "allow",
            Clase::Regla(Trato::Pregunta) => "ask",
            Clase::Regla(Trato::Nunca) => "deny",
            Clase::Carpeta => "additionalDirectories",
            Clase::Modo => "defaultMode",
        };
        let camino = ["permissions", lista];
        escribe::cambia(&self.ruta, |texto| {
            let nuevo = match self.clase {
                Clase::Modo => json::quita(texto, &camino),
                _ => json::quita_de_la_lista(texto, &camino, |una| una.texto() == Some(self.escrita.as_str())),
            };
            nuevo.map_err(|roto| Pega::roto(&self.ruta, roto.0))
        })
    }
}

fn modo_en_llano(modo: &str) -> Option<&'static str> {
    Some(match modo {
        "acceptEdits" => "Crear y cambiar archivos, desde que empieza",
        "auto" => "Lo que él mismo dé por seguro, desde que empieza",
        "bypassPermissions" => "Todo, desde que empieza: también borrar y ejecutar cualquier orden",
        _ => return None,
    })
}

fn con_mayuscula(frase: &str) -> String {
    let mut letras = frase.chars();
    letras.next().map_or_else(String::new, |primera| primera.to_uppercase().chain(letras).collect())
}

/// Los archivos de reglas de Claude, y si son solo de la persona.
fn archivos(donde: Donde, sitios: &Sitios) -> Vec<(PathBuf, bool)> {
    match donde {
        Donde::ParaTodo => vec![(sitios.claude.join("settings.json"), false)],
        Donde::Proyecto => {
            let suya = sitios.proyecto.join(".claude");
            vec![(suya.join("settings.local.json"), true), (suya.join("settings.json"), false)]
        }
    }
}

/// Las reglas, y lo que no se ha podido leer.
pub fn mira(donde: Donde, sitios: &Sitios) -> (Vec<Regla>, Vec<(PathBuf, Pega)>) {
    let (mut reglas, mut pegas): (Vec<Regla>, Vec<(PathBuf, Pega)>) = (vec![], vec![]);
    for (ruta, privada) in archivos(donde, sitios) {
        let leido = escribe::lee(&ruta).and_then(|texto| match texto.filter(|texto| !texto.trim().is_empty()) {
            Some(texto) => json::lee(&texto).map(Some).map_err(|roto| Pega::roto(&ruta, roto.0)),
            None => Ok(None),
        });
        match leido {
            Err(pega) => pegas.push((ruta, pega)),
            Ok(None) => {}
            Ok(Some(todo)) => reglas.extend(las_de(&todo).into_iter().map(|(escrita, dicha, clase)| Regla {
                ruta: ruta.clone(),
                escrita,
                dicha: con_mayuscula(&dicha),
                privada,
                clase,
            })),
        }
    }
    // Repetida en el mismo sitio es la misma: se quitan las dos a la vez.
    let mut vistas = std::collections::HashSet::new();
    reglas.retain(|regla| vistas.insert(regla.clone()));
    (reglas, pegas)
}

fn las_de(todo: &Nodo) -> Vec<(String, String, Clase)> {
    let Some(permisos) = todo.en(&["permissions"]) else { return vec![] };
    let en = |lista: &str| -> Vec<String> {
        let suyas = permisos.en(&[lista]).map(Nodo::lista).unwrap_or_default();
        suyas.iter().filter_map(|una| una.texto().map(String::from)).collect()
    };
    let mut hay = vec![];
    if let Some(modo) = permisos.texto_en("defaultMode")
        && let Some(dicho) = modo_en_llano(modo)
    {
        hay.push((modo.to_string(), dicho.to_string(), Clase::Modo));
    }
    for (lista, trato) in [("allow", Trato::Puede), ("ask", Trato::Pregunta), ("deny", Trato::Nunca)] {
        hay.extend(
            en(lista).into_iter().map(|una| (una.clone(), permisos_claude::en_llano(&una), Clase::Regla(trato))),
        );
    }
    let entra = |carpeta: String| (carpeta.clone(), format!("Entrar en «{carpeta}»"), Clase::Carpeta);
    hay.extend(en("additionalDirectories").into_iter().map(entra));
    hay
}

/// Dónde guarda sus permisos cada una de las demás, si ya hay algo guardado.
pub fn las_de_otras(ias: &[Ia], donde: Donde, sitios: &Sitios) -> Vec<(Ia, PathBuf)> {
    let suyo = |ia: Ia| -> Vec<PathBuf> {
        match (ia, donde) {
            (Ia::Codex, Donde::ParaTodo) => vec![sitios.codex.join("config.toml")],
            (Ia::Codex, Donde::Proyecto) => vec![sitios.proyecto.join(".codex/config.toml")],
            (Ia::OpenCode, _) => super::conexiones::de_opencode(donde, sitios),
            (Ia::Copilot, Donde::ParaTodo) => vec![sitios.copilot.join("permissions-config.json")],
            (Ia::Gemini, Donde::ParaTodo) => vec![sitios.gemini.join("settings.json")],
            (Ia::Gemini, Donde::Proyecto) => vec![sitios.proyecto.join(".gemini/settings.json")],
            (Ia::Antigravity, Donde::ParaTodo) => vec![sitios.gemini.join("antigravity-cli/settings.json")],
            (Ia::Grok, Donde::ParaTodo) => vec![sitios.grok.join("config.toml")],
            (Ia::Grok, Donde::Proyecto) => vec![sitios.proyecto.join(".grok/config.toml")],
            _ => vec![],
        }
    };
    ias.iter().filter_map(|ia| Some((*ia, suyo(*ia).into_iter().find(|ruta| ruta.is_file())?))).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::{Carpeta, pon};

    const PRIVADAS: &str = r#"{
  "permissions": {
    "allow": [
      "Bash(npm test:*)",
      "WebFetch(domain:example.com)",
      "mcp__supabase"
    ],
    "deny": ["Read(./.env)"],
    "additionalDirectories": ["../otra"],
    "defaultMode": "acceptEdits"
  }
}
"#;

    fn casa(nombre: &str, archivos: &[(&str, &str)]) -> (Carpeta, Sitios) {
        let base = Carpeta::nueva(&format!("permisos-{nombre}"));
        archivos.iter().for_each(|(ruta, texto)| pon(&base, ruta, texto));
        let sitios = Sitios::de(&base, &base.join("obra"));
        (base, sitios)
    }

    fn dichas(reglas: &[Regla], trato: Trato) -> Vec<&str> {
        reglas.iter().filter(|regla| regla.trato() == trato).map(|regla| regla.dicha.as_str()).collect()
    }

    #[test]
    fn se_dicen_en_llano_y_por_grupos() {
        let (_base, sitios) = casa(
            "llano",
            &[
                ("obra/.claude/settings.local.json", PRIVADAS),
                ("obra/.claude/settings.json", r#"{"permissions":{"ask":["Bash(git push *)"]}}"#),
                (".claude/settings.json", r#"{"permissions":{"allow":["WebSearch"]}, "env": {}}"#),
            ],
        );
        let (reglas, pegas) = mira(Donde::Proyecto, &sitios);
        assert!(pegas.is_empty());
        assert_eq!(
            dichas(&reglas, Trato::Puede),
            [
                "Crear y cambiar archivos, desde que empieza",
                "Lo que empiece por «npm test»",
                "Abrir example.com",
                "Usar todo lo de supabase",
                "Entrar en «../otra»",
            ]
        );
        assert_eq!(dichas(&reglas, Trato::Pregunta), ["Lo que empiece por «git push»"]);
        assert_eq!(dichas(&reglas, Trato::Nunca), ["Leer «./.env»"]);
        assert!(reglas[0].privada && !reglas.last().unwrap().privada);
        assert_eq!(dichas(&mira(Donde::ParaTodo, &sitios).0, Trato::Puede), ["Buscar en internet"]);
    }

    #[test]
    fn quitar_una_la_quita_de_su_archivo_y_deja_lo_demas() {
        let (_base, sitios) = casa("quita", &[("obra/.claude/settings.local.json", PRIVADAS)]);
        let ruta = sitios.proyecto.join(".claude/settings.local.json");
        let quita = |dicha: &str| {
            let (reglas, _) = mira(Donde::Proyecto, &sitios);
            reglas.iter().find(|regla| regla.dicha == dicha).unwrap().quita().unwrap();
            std::fs::read_to_string(&ruta).unwrap()
        };
        let sin_una = PRIVADAS.replace("      \"WebFetch(domain:example.com)\",\n", "");
        assert_eq!(quita("Abrir example.com"), sin_una);
        let sin_modo = sin_una.replace(",\n    \"defaultMode\": \"acceptEdits\"", "");
        assert_eq!(quita("Crear y cambiar archivos, desde que empieza"), sin_modo);
        assert_eq!(quita("Leer «./.env»"), sin_modo.replace("[\"Read(./.env)\"]", "[]"));
    }

    #[test]
    fn uno_roto_se_dice_y_no_se_toca() {
        let roto = "{\n  \"permissions\": {\n    \"allow\": [\"Bash(ls)\"\n  }\n}";
        let (_base, sitios) = casa(
            "roto",
            &[
                ("obra/.claude/settings.json", roto),
                ("obra/.claude/settings.local.json", r#"{"permissions":{"allow":["Read"]}}"#),
            ],
        );
        let (reglas, pegas) = mira(Donde::Proyecto, &sitios);
        assert_eq!(dichas(&reglas, Trato::Puede), ["Leer cualquier archivo"]);
        assert!(pegas[0].1.dicha().contains("línea 4"), "{pegas:?}");
        let falsa = Regla { ruta: pegas[0].0.clone(), ..reglas[0].clone() };
        assert!(falsa.quita().is_err());
        assert_eq!(std::fs::read_to_string(&pegas[0].0).unwrap(), roto);
    }
}
