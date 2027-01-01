// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las imágenes de una conversación de antes. Claude las guarda enteras, con letras, en la línea de su mensaje o de su
//! paso: pesan demasiado para traerlas con lo hablado, así que cada una se busca cuando se va a ver.

use std::fs::File;
use std::io::{BufRead as _, BufReader, Seek as _, SeekFrom};
use std::path::Path;

use base64::Engine as _;
use serde_json::Value;

use crate::motor::imagenes::imagenes_en;
use crate::motor::{Imagen, texto};

/// Hasta dónde se busca desde el final. Los archivos pueden pesar más de un giga.
const TOPE: u64 = 400 << 20;

/// La imagen número `cual` del mensaje o del paso `de`, y de qué tipo es.
pub fn imagen_de(archivo: &Path, de: &str, cual: usize) -> Option<(String, Vec<u8>)> {
    if de.is_empty() {
        return None;
    }
    let mut lector = BufReader::with_capacity(1 << 20, File::open(archivo).ok()?);
    let largo = lector.get_ref().metadata().ok()?.len();
    lector.seek(SeekFrom::Start(largo.saturating_sub(TOPE))).ok()?;
    let mut linea = vec![];
    while lector.read_until(b'\n', &mut linea).ok()? > 0 {
        let suya = std::str::from_utf8(&linea).ok().filter(|linea| linea.contains(de) && linea.contains("\"image\""));
        let fila: Option<Value> = suya.and_then(|linea| serde_json::from_str(linea).ok());
        if let Some(Imagen { tipo, base64 }) = fila.and_then(|fila| las_de(&fila, de).into_iter().nth(cual)) {
            return Some((tipo, base64::engine::general_purpose::STANDARD.decode(base64).ok()?));
        }
        linea.clear();
    }
    None
}

fn las_de(fila: &Value, de: &str) -> Vec<Imagen> {
    let dentro = &fila["message"]["content"];
    if texto(fila, "uuid") == de {
        return imagenes_en(dentro);
    }
    let suyo = |trozo: &&Value| texto(trozo, "type") == "tool_result" && texto(trozo, "tool_use_id") == de;
    dentro.as_array().into_iter().flatten().find(suyo).map(|trozo| imagenes_en(&trozo["content"])).unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::imagen_de;
    use crate::repo::pruebas::{Carpeta, pon};

    #[test]
    fn cada_imagen_se_busca_por_su_mensaje_o_por_su_paso() {
        let imagen = |dentro: &str| json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": dentro}});
        let filas = [
            json!({"type": "user", "uuid": "m1", "message": {"content": [{"type": "text", "text": "mira"}, imagen("QQ=="), imagen("Qg==")]}}),
            // La nombra, pero no es suya.
            json!({"type": "assistant", "uuid": "m2", "message": {"content": [{"type": "text", "text": "en m1 y en p1 hay una \"image\""}]}}),
            json!({"type": "user", "uuid": "m3", "message": {"content": [{"type": "tool_result", "tool_use_id": "p1", "content": [imagen("Qw==")]}]}}),
        ];
        let carpeta = Carpeta::nueva("imagenes-de-antes");
        pon(&carpeta, "a.jsonl", &filas.map(|fila| format!("{fila}\n")).concat());
        let busca = |de: &str, cual| imagen_de(&carpeta.join("a.jsonl"), de, cual).map(|(_, bytes)| bytes);
        assert_eq!((busca("m1", 0), busca("m1", 1), busca("m1", 2)), (Some(b"A".into()), Some(b"B".into()), None));
        assert_eq!((busca("p1", 0), busca("m2", 0), busca("", 0)), (Some(b"C".into()), None, None));
        assert!(imagen_de(&carpeta.join("no está.jsonl"), "m1", 0).is_none());
    }
}
