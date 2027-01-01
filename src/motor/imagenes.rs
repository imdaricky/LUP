// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las imágenes que devuelve una herramienta: una captura, una página vista, un dibujo que ha hecho otro programa.

use serde_json::Value;

use super::{Imagen, Suceso, texto};

/// De un paso no se enseñan más, y de cada una no se guarda más que esto.
const CUANTAS: usize = 12;
const LETRAS: usize = 54 << 20;

/// Las que hay entre los trozos de un resultado. Claude las escribe de una manera, y el protocolo común y las
/// conexiones, de otra.
pub fn imagenes_en(trozos: &Value) -> Vec<Imagen> {
    let trozos = trozos.as_array().into_iter().flatten();
    let una = |trozo: &Value| {
        let trozo = if texto(trozo, "type") == "content" { &trozo["content"] } else { trozo };
        if texto(trozo, "type") != "image" {
            return None;
        }
        let (tipo, base64) = match &trozo["source"] {
            Value::Null => (texto(trozo, "mimeType"), texto(trozo, "data")),
            suya => (texto(suya, "media_type"), texto(suya, "data")),
        };
        let vale = tipo.starts_with("image/") && !base64.is_empty() && base64.len() <= LETRAS;
        vale.then(|| Imagen { tipo: tipo.into(), base64: base64.into() })
    };
    trozos.filter_map(una).take(CUANTAS).collect()
}

/// Lo que hay que contar de ellas, si trae alguna.
pub fn las_trae(id: &str, trozos: &Value) -> Option<Suceso> {
    let suyas = imagenes_en(trozos);
    (!suyas.is_empty()).then(|| Suceso::Imagenes { id: id.into(), suyas })
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::*;

    #[test]
    fn las_encuentra_las_escriba_como_las_escriba() {
        let de_claude = json!([{"type": "text", "text": "hola"}, {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "QQ=="}}]);
        let del_comun = json!([{"type": "content", "content": {"type": "image", "mimeType": "image/png", "data": "QQ=="}}]);
        let de_una_conexion = json!([{"type": "image", "mimeType": "image/png", "data": "QQ=="}]);
        for trozos in [de_claude, del_comun, de_una_conexion] {
            assert_eq!(imagenes_en(&trozos), [Imagen { tipo: "image/png".into(), base64: "QQ==".into() }], "{trozos}");
        }
    }

    #[test]
    fn lo_que_no_es_una_imagen_o_esta_en_otra_parte_no_cuenta() {
        // Con una dirección habría que ir a buscarla fuera.
        for trozos in [
            json!("texto"),
            json!([{"type": "text", "text": "[imagen]"}]),
            json!([{"type": "image", "source": {"type": "url", "url": "https://ejemplo.es/a.png"}}]),
            json!([{"type": "image", "mimeType": "text/html", "data": "QQ=="}]),
            json!([{"type": "image", "mimeType": "image/png", "data": ""}]),
        ] {
            assert!(las_trae("a", &trozos).is_none(), "{trozos}");
        }
    }
}
