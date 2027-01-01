// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un recado suelto a un modelo barato: se abre Claude sin nada de lo suyo, contesta y se cierra. No queda guardado
//! como conversación, no lee las instrucciones del proyecto ni puede tocar nada.

use std::io::{Read as _, Write as _};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;

use crate::claves::{Claves, Contestado};
use crate::idioma::t;
use crate::motor::claude::ocupa;
use crate::motor::{orden_sin_ventana, texto};
use crate::sistema;

/// Suele tardar dos segundos.
const PACIENCIA: Duration = Duration::from_secs(45);

/// Lo manda y espera a que conteste. `programa` es el Claude de la persona, y `carpeta`, una vacía.
pub fn manda(programa: &Path, carpeta: &Path, modelo: &str, encargo: &str, dice: &str) -> Result<Contestado, String> {
    let no_va = |error: std::io::Error| t!("No ha podido abrirse Claude: {error}");
    std::fs::create_dir_all(carpeta).map_err(no_va)?;
    let mut orden = orden_sin_ventana(programa);
    // Con el plan de la persona, aunque tenga una clave en Windows.
    Claves::solo_con_la_cuenta().viste(&mut orden);
    orden.args(argumentos(modelo, encargo)).current_dir(carpeta);
    orden.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let (mut hijo, atadura) = sistema::abre_atado(&mut orden).map_err(no_va)?;
    let (entrada, salida) = (hijo.stdin.take(), hijo.stdout.take());
    let (avisa, espera) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut dicho = vec![];
        salida.map(|mut salida| salida.read_to_end(&mut dicho));
        avisa.send(String::from_utf8_lossy(&dicho).into_owned()).ok();
    });
    // Al soltar la entrada sabe que ya está todo dicho.
    entrada.map(|mut entrada| entrada.write_all(dice.as_bytes()));
    let dicho = espera.recv_timeout(PACIENCIA);
    atadura.corta();
    hijo.wait().ok();
    entiende(&dicho.map_err(|_| t!("Claude tarda demasiado en contestar.").to_string())?)
}

/// Lo que se le pide va en una sola línea: el Claude que viene con npm se abre con un archivo de órdenes, y a esos
/// Windows no les deja pasar más de una.
fn argumentos(modelo: &str, encargo: &str) -> Vec<String> {
    let encargo = &encargo.split_whitespace().collect::<Vec<_>>().join(" ");
    ["-p", "--model", modelo, "--safe-mode", "--strict-mcp-config", "--tools", "", "--no-session-persistence"]
        .into_iter()
        .chain(["--output-format", "json", "--system-prompt", encargo])
        .map(String::from)
        .collect()
}

fn entiende(salida: &str) -> Result<Contestado, String> {
    let fin: Value = serde_json::from_str(salida.trim()).map_err(|_| t!("Claude no ha contestado.").to_string())?;
    let dicho = texto(&fin, "result").to_string();
    if dicho.starts_with("Not logged in") {
        return Err(t!("Falta entrar con tu cuenta de Claude, en «Agentes».").into());
    }
    if fin["is_error"] != false {
        return Err(if dicho.is_empty() { t!("Claude no ha podido contestar.").into() } else { dicho });
    }
    // Va con el plan de la persona: lo que costaría por uso no lo paga nadie.
    Ok(Contestado { dicho, fichas: ocupa(&fin["usage"]).unwrap_or_default(), cuesta: None })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_sin_nada_de_lo_suyo_y_no_se_guarda() {
        let van = argumentos("haiku", "Pon un título");
        for hace_falta in ["-p", "--safe-mode", "--strict-mcp-config", "--no-session-persistence"] {
            assert!(van.iter().any(|uno| uno == hace_falta), "{hace_falta}");
        }
        let detras = |de: &str| van.iter().position(|uno| uno == de).map(|ix| van[ix + 1].as_str());
        assert_eq!((detras("--model"), detras("--tools")), (Some("haiku"), Some("")));
        assert_eq!((detras("--system-prompt"), detras("--output-format")), (Some("Pon un título"), Some("json")));
        assert!(argumentos("haiku", "En verso.\nY corto").contains(&"En verso. Y corto".to_string()));
        // Con esto dejaría de ir con el plan de la persona y pediría una clave.
        assert!(!van.iter().any(|uno| uno == "--bare"));
    }

    #[test]
    fn se_sabe_lo_que_dice_y_lo_que_ha_gastado() {
        // Recortado de lo que contesta la 2.1.356.
        let bien = r#"{"usage":{"input_tokens":2,"cache_creation_input_tokens":1052,"cache_read_input_tokens":0,"output_tokens":25},"is_error":false,"subtype":"success","result":"Lateral lento","type":"result"}"#;
        assert_eq!(entiende(bien), Ok(Contestado { dicho: "Lateral lento".into(), fichas: 1_079, cuesta: None }));
        let mal = r#"{"is_error":true,"subtype":"success","result":"Invalid API key · Please run /login","type":"result"}"#;
        assert_eq!(entiende(mal), Err("Invalid API key · Please run /login".into()));
        // Sin haber entrado, aunque haya una clave en Windows: con ella no paga nunca.
        let sin_entrar = r#"{"is_error":true,"subtype":"success","result":"Not logged in · Please run /login","type":"result"}"#;
        assert_eq!(entiende(sin_entrar), Err("Falta entrar con tu cuenta de Claude, en «Agentes».".into()));
        assert!(entiende("").is_err() && entiende("no es json").is_err());
    }
}
