// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Que lo haga una IA»: de una frase, la petición entera, con el formato y el sitio que tocan. Se deja escrita en un
//! hilo nuevo y no se manda: la persona la lee, la cambia y elige con qué modelo.

use super::cosas::{self, Clase};
use super::{Donde, Sitios};
use crate::ias::Ia;
use crate::idioma::t;

/// Dónde cuenta cada IA cómo se escriben: así quien lo haga lo mira, y no se lo inventa.
fn su_guia(clase: Clase, ia: Ia) -> &'static str {
    match (ia, clase) {
        (Ia::Claude, Clase::Agente) => "https://code.claude.com/docs/en/sub-agents",
        (Ia::Claude, Clase::Gancho) => "https://code.claude.com/docs/en/hooks",
        (Ia::Claude, _) => "https://code.claude.com/docs/en/skills",
        (Ia::Codex, Clase::Agente) => "https://learn.chatgpt.com/docs/agent-configuration/subagents",
        (Ia::Codex, _) => "https://learn.chatgpt.com/docs/build-skills",
        (Ia::OpenCode, Clase::Agente) => "https://opencode.ai/docs/agents",
        (Ia::OpenCode, Clase::Orden) => "https://opencode.ai/docs/commands",
        (Ia::OpenCode, _) => "https://opencode.ai/docs/skills",
        (Ia::Copilot, Clase::Agente) => {
            "https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/create-custom-agents-for-cli"
        }
        (Ia::Copilot, _) => "https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-skills",
        (Ia::Gemini, Clase::Agente) => "https://github.com/google-gemini/gemini-cli/blob/main/docs/core/subagents.md",
        (Ia::Gemini, Clase::Orden) => {
            "https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/custom-commands.md"
        }
        (Ia::Gemini, _) => "https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/skills.md",
        (Ia::Antigravity, Clase::Agente) => "https://antigravity.google/docs/subagents",
        (Ia::Antigravity, _) => "https://antigravity.google/docs/skills",
        (Ia::Grok, _) => {
            "https://github.com/xai-org/grok-build/tree/main/crates/codegen/xai-grok-pager/docs/user-guide"
        }
        (Ia::Terminal, _) => "",
    }
}

/// Qué tiene que cumplir, además de hacer lo que se pide.
fn que_cumpla(clase: Clase) -> Vec<&'static str> {
    match clase {
        Clase::Habilidad => vec![
            t!("La descripción dice qué hace y cuándo usarla, con las palabras que diría yo: con ella se decide si hace falta."),
            t!("Corta: los pasos y lo que no hay que hacer. Lo largo, en otro archivo al lado."),
        ],
        Clase::Orden => vec![t!("Dice qué hacer con lo que yo escriba detrás del nombre, y qué si no escribo nada.")],
        Clase::Agente => vec![
            t!("La descripción dice cuándo pasarle trabajo."),
            t!("Solo puede usar lo que le haga falta. Si le basta con leer, no puede escribir."),
            t!("Acaba diciendo qué ha encontrado y dónde."),
        ],
        Clase::Gancho => vec![
            t!("Es rápido, y si falla no deja a medias lo que se estaba haciendo."),
            t!("Déjalo escrito sin ponerlo. Enséñame qué línea hay que añadir en los ajustes y no la añadas hasta que te diga que sí."),
        ],
        Clase::Script => vec![
            t!("Funciona en Windows con lo que ya hay en este ordenador. Si hiciera falta instalar algo, dímelo antes."),
            t!("Empieza con un comentario que diga qué hace y cómo se usa."),
            t!("Si algo falla lo dice claro. No borra ni pisa nada sin preguntar."),
        ],
    }
}

pub fn escribe(clase: Clase, ia: Option<Ia>, donde: Donde, sitios: &Sitios, quiero: &str) -> String {
    let quiero = quiero.trim();
    let (articulo, nombre) = match clase {
        Clase::Habilidad | Clase::Orden => ("una", clase.nombre().to_lowercase()),
        _ => ("un", clase.nombre().to_lowercase()),
    };
    let para = ia.map(|ia| t!(" para {}", ia.nombre())).unwrap_or_default();
    let mut lineas = vec![
        t!("Hazme {articulo} {nombre}{para} que haga esto:"),
        String::new(),
        quiero.to_string(),
        String::new(),
    ];
    if let Some(ruta) = cosas::sitio(clase, ia, donde, sitios, "nombre") {
        let ruta = sitios.en_corto(&ruta);
        let alcance = match donde {
            Donde::ParaTodo => t!("Es para todos mis proyectos"),
            Donde::Proyecto => t!("Es solo para este proyecto"),
        };
        lineas
            .push(t!("- {alcance}. Va en `{ruta}`: cambia «nombre» por uno corto, en minúsculas y con guiones."));
    }
    if let Some(ia) = ia {
        lineas.push(t!("- El formato lo cuenta {}. Míralo antes de escribir.", su_guia(clase, ia)));
    }
    lineas.extend(que_cumpla(clase).iter().map(|una| format!("- {una}")));
    lineas.push(t!("- Mira primero si ya hay algo parecido, para no hacerlo dos veces.").into());
    lineas.push(t!("- No escribas dentro ninguna clave. Si hace falta una, que la lea de una variable.").into());
    lineas.push(t!("- Pruébalo antes de decir que está, y cuéntame en dos frases cómo se usa.").into());
    lineas.join("\n")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::Path;

    #[test]
    fn la_peticion_lleva_lo_que_hace_falta() {
        let sitios = Sitios::de(Path::new(r"C:\casa"), Path::new(r"C:\casa\obra"));
        let dicha =
            escribe(Clase::Habilidad, Some(Ia::Codex), Donde::Proyecto, &sitios, "  buscar clientes por ciudad\n");
        assert!(dicha.starts_with("Hazme una habilidad para Codex que haga esto:\n\nbuscar clientes por ciudad\n\n- Es solo para este proyecto."), "{dicha}");
        assert!(dicha.contains("`.agents/skills/nombre/SKILL.md`"), "{dicha}");
        assert!(dicha.contains("https://learn.chatgpt.com/"));
        let script = escribe(Clase::Script, None, Donde::ParaTodo, &sitios, "buscar en internet");
        assert!(
            script.starts_with("Hazme un script que haga esto:") && script.contains("`~/scripts/nombre.ps1`"),
            "{script}"
        );
        assert!(
            escribe(Clase::Gancho, Some(Ia::Claude), Donde::Proyecto, &sitios, "x")
                .contains("no la añadas hasta que te diga")
        );
    }

    #[test]
    fn todas_tienen_su_guia() {
        for ia in Ia::TODAS.into_iter().filter(|ia| ia.conversa()) {
            for clase in Clase::TODAS {
                assert!(su_guia(clase, ia).starts_with("https://"));
            }
        }
    }
}
