// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Quien devuelve los archivos a como estaban es Claude Code, que es quien guardó las copias. Se abre uno aparte solo
//! para eso: no se le dice nada, así que no gasta, y en la conversación no apunta nada. Comprobado con la 2.1.356.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};

use crate::idioma::t;
use crate::motor::claude::CON_PUNTOS;
use crate::motor::{orden_sin_ventana, texto, textos};
use crate::sistema;

/// Suele tardar medio segundo. Con muchos archivos, o un disco lento, bastante más.
const PACIENCIA: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq)]
pub enum NoVuelve {
    /// De ese mensaje no guardó cómo estaban los archivos.
    SinCopias,
    Falla(String),
}

/// A quién se le pide, y de qué mensaje.
#[derive(Debug, Clone)]
pub struct AQuien {
    pub claude: PathBuf,
    pub proyecto: PathBuf,
    pub sesion: String,
    pub numero: String,
}

impl AQuien {
    /// Los archivos que volverían. No toca nada.
    pub fn que_volveria(&self) -> Result<Vec<PathBuf>, NoVuelve> {
        let dicho = self.pide(true)?;
        Ok(textos(&dicho["filesChanged"]).into_iter().map(PathBuf::from).collect())
    }

    /// Los devuelve de verdad. Lo que se haya cambiado a mano en ellos también se lo lleva por delante.
    pub fn que_vuelvan(&self) -> Result<(), NoVuelve> {
        self.pide(false).map(drop)
    }

    fn pide(&self, solo_mira: bool) -> Result<Value, NoVuelve> {
        let falla = |error: std::io::Error| NoVuelve::Falla(t!("No ha podido abrirse Claude: {error}"));
        crate::confianza::comprueba(&self.proyecto).map_err(falla)?;
        let mut orden = orden_sin_ventana(&self.claude);
        orden.args(argumentos(&self.sesion)).envs([CON_PUNTOS]).current_dir(&self.proyecto);
        orden.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let (mut hijo, atadura) = sistema::abre_atado(&mut orden).map_err(falla)?;
        let (entrada, salida) = (hijo.stdin.take(), hijo.stdout.take());
        let (avisa, espera) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let lineas = salida.into_iter().flat_map(|salida| BufReader::new(salida).lines()).map_while(Result::ok);
            for linea in lineas {
                let dicha: Value = serde_json::from_str(&linea).unwrap_or_default();
                if es_la_respuesta(&dicha) {
                    avisa.send(dicha).ok();
                    return;
                }
            }
        });
        let mut entrada = entrada;
        if let Some(entrada) = &mut entrada {
            writeln!(entrada, "{}", lo_que_se_pide(&self.numero, solo_mira)).map_err(falla)?;
        }
        let dicho = espera.recv_timeout(PACIENCIA);
        drop(entrada);
        if dicho.is_ok() {
            // Que acabe por su pie. Si no se va, se le cierra: ya ha hecho lo suyo.
            for _ in 0..20 {
                if !matches!(hijo.try_wait(), Ok(None)) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        atadura.corta();
        hijo.wait().ok();
        entiende(&dicho.map_err(|_| NoVuelve::Falla(t!("Claude se ha cerrado, o tarda demasiado en contestar.").into()))?)
    }
}

/// El número con el que se le pide, para reconocer su respuesta.
const PEDIDO: &str = "lup-vuelve";

/// Sin guardar nada en la conversación, y sin las cosas que la persona le tenga puestas: aquí no hacen falta.
fn argumentos(sesion: &str) -> Vec<String> {
    let suyos = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"];
    let aparte = ["--no-session-persistence", "--safe-mode", "--strict-mcp-config", "--resume", sesion];
    suyos.into_iter().chain(aparte).map(String::from).collect()
}

fn lo_que_se_pide(numero: &str, solo_mira: bool) -> Value {
    let mut pide = json!({"subtype": "rewind_files", "user_message_id": numero});
    if solo_mira {
        pide["dry_run"] = json!(true);
    }
    json!({"type": "control_request", "request_id": PEDIDO, "request": pide})
}

/// La que se espera o, si no puede ni abrir la conversación, el motivo.
fn es_la_respuesta(linea: &Value) -> bool {
    match texto(linea, "type") {
        "control_response" => texto(&linea["response"], "request_id") == PEDIDO,
        "result" => true,
        _ => false,
    }
}

fn entiende(linea: &Value) -> Result<Value, NoVuelve> {
    let respuesta = &linea["response"];
    let dicho = &respuesta["response"];
    if texto(respuesta, "subtype") == "success" && dicho["canRewind"] == true {
        return Ok(dicho.clone());
    }
    let porque = [texto(dicho, "error"), texto(respuesta, "error"), &textos(&linea["errors"]).join("\n")]
        .into_iter()
        .find(|porque| !porque.is_empty())
        .unwrap_or(t!("No ha dicho por qué."))
        .to_string();
    Err(if porque.starts_with("No file checkpoint found") { NoVuelve::SinCopias } else { NoVuelve::Falla(en_llano(porque)) })
}

/// Lo que puede contestar, sacado de su programa.
fn en_llano(porque: String) -> String {
    if porque.contains("still being copied") {
        t!("Claude aún está guardando las copias de los archivos. Prueba otra vez en un momento.").into()
    } else if porque.contains("rewinding is not enabled") || porque.contains("Unsupported control request") {
        t!("Esta versión de Claude Code no sabe devolver los archivos. Ponlo al día y prueba otra vez.").into()
    } else if porque.starts_with("No conversation found") {
        t!("Claude ya no tiene guardada esta conversación.").into()
    } else {
        t!("Claude no ha podido: {porque}")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn contesta(dicho: Value) -> Value {
        json!({"type": "control_response", "response": {"subtype": "success", "request_id": PEDIDO, "response": dicho}})
    }

    #[test]
    fn se_le_pide_sin_hablarle_y_sin_que_apunte_nada() {
        let van = argumentos("s1");
        assert!(van.windows(2).any(|dos| dos == ["--resume", "s1"]));
        assert!(van.contains(&"--no-session-persistence".to_string()));
        let pide = lo_que_se_pide("m2", true);
        assert_eq!(pide["request"], json!({"subtype": "rewind_files", "user_message_id": "m2", "dry_run": true}));
        // Lo que lo hace de verdad no lleva ese «solo mira», ni en falso.
        assert_eq!(lo_que_se_pide("m2", false)["request"], json!({"subtype": "rewind_files", "user_message_id": "m2"}));
        assert!(es_la_respuesta(&contesta(json!({}))));
        assert!(!es_la_respuesta(&json!({"type": "system", "subtype": "init"})));
    }

    #[test]
    fn se_entiende_lo_que_contesta_de_verdad() {
        let bien = contesta(json!({"canRewind": true, "filesChanged": [r"C:\obra\carta.md"], "insertions": 2, "deletions": 3}));
        assert_eq!(textos(&entiende(&bien).unwrap()["filesChanged"]), [r"C:\obra\carta.md"]);
        assert!(entiende(&contesta(json!({"canRewind": true, "skippedLinks": 0}))).is_ok());
        let sin = contesta(json!({"canRewind": false, "error": "No file checkpoint found for this message."}));
        assert_eq!(entiende(&sin), Err(NoVuelve::SinCopias));
        let apagado = contesta(json!({"canRewind": false, "error": "File rewinding is not enabled."}));
        assert!(matches!(entiende(&apagado), Err(NoVuelve::Falla(porque)) if porque.contains("Ponlo al día")));
        // Una versión que no lo conoce, y una conversación que ya no está.
        let no_sabe = json!({"type": "control_response", "response": {"subtype": "error", "request_id": PEDIDO,
            "error": "Unsupported control request subtype: rewind_files"}});
        assert!(matches!(entiende(&no_sabe), Err(NoVuelve::Falla(porque)) if porque.contains("Ponlo al día")));
        let no_esta = json!({"type": "result", "is_error": true, "errors": ["No conversation found with session ID: s1"]});
        assert_eq!(entiende(&no_esta), Err(NoVuelve::Falla("Claude ya no tiene guardada esta conversación.".into())));
    }
}
