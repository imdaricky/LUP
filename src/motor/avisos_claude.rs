// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que Claude avisa antes de usar cada herramienta, cuando el chat está encerrado en una carpeta.
//!
//! Son sus «hooks», pero contestados por aquí y no por un programa. Lo que se diga vale también para sus ayudantes y
//! aunque se le haya dicho que no pregunte nada.

use serde_json::{Value, json};

use super::texto;
use crate::encierro::{Encierro, Juicio};
use crate::idioma::t;

const ANTES: &str = "PreToolUse";

/// Lo que se añade al saludo. Sin decir de qué herramienta, avisa de todas: también de las que no se conozcan.
pub fn lo_que_se_pide() -> Value {
    json!({ANTES: [{"matcher": null, "hookCallbackIds": ["encierro"]}]})
}

pub fn contesta(linea: &Value, encierro: Option<&Encierro>) -> Value {
    let dicho = &linea["request"]["input"];
    let juicio = match encierro {
        Some(encierro) if texto(dicho, "hook_event_name") == ANTES => {
            encierro.mira(texto(dicho, "tool_name"), &dicho["tool_input"])
        }
        _ => Juicio::Deja,
    };
    let decide = |que: &str, porque: &str| {
        json!({"hookSpecificOutput":
            {"hookEventName": ANTES, "permissionDecision": que, "permissionDecisionReason": porque}})
    };
    let respuesta = match juicio {
        // Sin decir nada sigue su camino: lo que tuviera que preguntar, lo pregunta.
        Juicio::Deja => json!({}),
        Juicio::No(porque) => decide("deny", &porque),
        Juicio::Pregunta => decide("ask", t!("Este chat está encerrado en una carpeta, y esto puede tocar cualquier cosa.")),
    };
    json!({"type": "control_response", "response":
        {"subtype": "success", "request_id": linea["request_id"], "response": respuesta}})
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use serde_json::{Value, json};

    use crate::encierro::Encierro;
    use crate::motor::claude::Claude;
    use crate::motor::{Lengua, Suceso};

    fn avisa(claude: &mut Claude, herramienta: &str, entrada: Value) -> Value {
        let (sucesos, mut salen) = claude.oye(&json!({"type": "control_request", "request_id": "r1", "request": {
            "subtype": "hook_callback", "callback_id": "encierro", "tool_use_id": "t1",
            "input": {"hook_event_name": "PreToolUse", "tool_name": herramienta, "tool_input": entrada}}}));
        assert_eq!((sucesos, salen.len()), (Vec::<Suceso>::new(), 1));
        assert_eq!((&salen[0]["response"]["request_id"], &salen[0]["response"]["subtype"]), (&json!("r1"), &json!("success")));
        salen.remove(0)["response"]["response"].take()
    }

    #[test]
    fn solo_avisa_si_esta_encerrado() {
        assert!(Claude::nueva(false).saludo()[1]["request"].get("hooks").is_none());
        let mut claude = Claude::nueva(false).encerrado(Some(Encierro::nuevo(Path::new(r"C:\casa"), "src")));
        let pide = &claude.saludo()[1]["request"]["hooks"]["PreToolUse"][0];
        assert_eq!(pide, &json!({"matcher": null, "hookCallbackIds": ["encierro"]}));
    }

    #[test]
    fn fuera_se_niega_y_por_las_ordenes_se_pregunta() {
        let mut claude = Claude::nueva(false).encerrado(Some(Encierro::nuevo(Path::new(r"C:\casa"), "src")));
        let decide = |dicho: &Value| dicho["hookSpecificOutput"]["permissionDecision"].as_str().map(String::from);
        let fuera = avisa(&mut claude, "Write", json!({"file_path": r"C:\casa\LEEME.md"}));
        assert_eq!(decide(&fuera).as_deref(), Some("deny"));
        assert!(fuera["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap().contains("«LEEME.md»"));
        assert_eq!(decide(&avisa(&mut claude, "Bash", json!({"command": "ls"}))).as_deref(), Some("ask"));
        assert_eq!(avisa(&mut claude, "Write", json!({"file_path": r"C:\casa\src\pan.rs"})), json!({}));
        assert_eq!(avisa(&mut claude, "Read", json!({"file_path": r"C:\casa\LEEME.md"})), json!({}));
    }
}
