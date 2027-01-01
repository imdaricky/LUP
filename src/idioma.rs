// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! En qué idioma habla Lup. Las frases se escriben en español en el código, dentro de `t!`, y en inglés están en
//! `recursos/ingles/`, un archivo por parte del programa.

#[path = "../idioma/src/tabla.rs"]
mod tabla;

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

pub use lup_idioma::t;
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

/// Lo que ha elegido la persona.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Idioma {
    /// El de Windows, si es español. Si no, inglés.
    #[default]
    DeWindows,
    Espanol,
    Ingles,
}

static INGLES: AtomicBool = AtomicBool::new(false);

/// Lo pregunta `t!` cada vez: cambiar de idioma no pide abrir Lup otra vez.
#[inline]
pub fn en_ingles() -> bool {
    INGLES.load(Ordering::Relaxed)
}

impl Idioma {
    pub const TODOS: [Self; 3] = [Self::DeWindows, Self::Espanol, Self::Ingles];

    /// Cada uno, en el suyo: quien no entiende lo que pone tiene que poder encontrarlo.
    pub fn nombre(self) -> &'static str {
        match self {
            Self::DeWindows => t!("El de Windows"),
            Self::Espanol => "Español",
            Self::Ingles => "English",
        }
    }

    pub fn pon(self) {
        let ingles = match self {
            Self::DeWindows => !windows_en_espanol(),
            otro => otro == Self::Ingles,
        };
        INGLES.store(ingles, Ordering::Relaxed);
        // Lo que dicen las piezas del kit, como «Copiar» al pulsar con el botón derecho.
        gpui_kit::component::set_locale(if ingles { "en" } else { "es" });
    }
}

fn windows_en_espanol() -> bool {
    // El idioma va en los diez primeros bits; lo demás dice de qué país.
    const ESPANOL: u16 = 0x0a;
    unsafe { GetUserDefaultUILanguage() & 0x3ff == ESPANOL }
}

fn traducida(frase: &str) -> Option<&'static str> {
    static TABLA: OnceLock<HashMap<String, String>> = OnceLock::new();
    let tabla = TABLA.get_or_init(|| ARCHIVOS.iter().flat_map(|uno| tabla::lee(uno)).collect());
    tabla.get(frase).map(String::as_str)
}

/// Una frase que no se sabe hasta que corre, como las de una constante. Si no está traducida, tal cual.
pub fn di(frase: &'static str) -> &'static str {
    if en_ingles() { traducida(frase).unwrap_or(frase) } else { frase }
}

/// La misma en los dos idiomas, para reconocer algo que se escribió cuando estaba puesto el otro.
pub fn en_los_dos(frase: &'static str) -> [&'static str; 2] {
    [frase, traducida(frase).unwrap_or(frase)]
}

/// Un aviso que ya estaba escrito en un chat. Los que Lup reconoce después se guardan siempre en español, solos o
/// seguidos de dos puntos y de qué se habla.
pub fn al_ensenar(aviso: &str) -> String {
    if !en_ingles() {
        return aviso.into();
    }
    let con_algo = || aviso.split_once(": ").and_then(|(frase, que)| Some(format!("{}: {que}", traducida(frase)?)));
    traducida(aviso).map(String::from).or_else(con_algo).unwrap_or_else(|| aviso.into())
}

include!(concat!(env!("OUT_DIR"), "/ingles.rs"));

#[cfg(test)]
mod pruebas {
    use super::tabla;
    use super::*;

    #[test]
    fn cada_frase_tiene_lo_mismo_entre_llaves_en_los_dos_idiomas() {
        let llaves = |frase: &str| {
            let mut suyas: Vec<String> = frase.split('{').skip(1).filter_map(|trozo| Some(trozo.split_once('}')?.0.into())).collect();
            // Con número o sin él, lo que cambia es el orden: eso puede ser otro.
            suyas.iter_mut().for_each(|una| *una = una.trim_start_matches(|letra: char| letra.is_ascii_digit()).into());
            suyas.sort();
            suyas
        };
        for (es, en) in ARCHIVOS.iter().flat_map(|uno| tabla::lee(uno)) {
            assert_eq!(llaves(&es), llaves(&en), "{es} → {en}");
            assert!(!en.trim().is_empty(), "{es} no dice nada en inglés");
        }
    }

    #[test]
    fn no_falta_ninguna_frase_por_traducir() {
        let traducidas: HashMap<String, String> = ARCHIVOS.iter().flat_map(|uno| tabla::lee(uno)).collect();
        let mut faltan = vec![];
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for uno in ignore::WalkBuilder::new(raiz).build().flatten().filter(|uno| uno.path().extension().is_some_and(|clase| clase == "rs")) {
            let codigo = std::fs::read_to_string(uno.path()).unwrap();
            for (donde, _) in codigo.match_indices(concat!("t", "!(")) {
                // «assert!(» y «format!(» también acaban así.
                let suelta = codigo[..donde].chars().next_back().is_none_or(|letra| !letra.is_alphanumeric() && letra != '_' && letra != '`');
                let Some(frase) = la_cadena(codigo[donde + 3..].trim_start()).filter(|_| suelta) else { continue };
                let Some(frase) = tabla::sin_comillas(frase) else { continue };
                if !traducidas.contains_key(&frase) {
                    faltan.push(format!("{}: {frase}", uno.path().display()));
                }
            }
        }
        assert!(faltan.is_empty(), "Faltan {} frases en recursos/ingles:\n{}", faltan.len(), faltan.join("\n"));
    }

    /// La cadena con la que empieza, con sus comillas.
    fn la_cadena(codigo: &str) -> Option<&str> {
        if let Some(cruda) = codigo.strip_prefix('r') {
            let almohadillas = cruda.len() - cruda.trim_start_matches('#').len();
            let fin = format!("\"{}", "#".repeat(almohadillas));
            let hasta = cruda.get(almohadillas + 1..)?.find(&fin)?;
            return codigo.get(..1 + almohadillas + 1 + hasta + fin.len());
        }
        let mut escapada = false;
        let fin = codigo.strip_prefix('"')?.find(|letra| {
            let acaba = letra == '"' && !escapada;
            escapada = letra == '\\' && !escapada;
            acaba
        })?;
        codigo.get(..fin + 2)
    }
}
