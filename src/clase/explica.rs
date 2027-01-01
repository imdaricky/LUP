// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una orden, un error o una línea de la consola, explicados por partes. Lo hace Lup con lo que hay en la chuleta: no
//! gasta, vale también sin IA y solo lee. Nada de aquí ejecuta lo que se pega.

mod errores;
mod letras;
mod lineas;
mod orden;

pub use errores::parece_error;
pub use lineas::sin_lo_de_delante;
use crate::idioma::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    /// Lo que se ejecuta.
    Orden,
    Opcion,
    /// Lo que se le da.
    Dato,
    /// Lo que junta unas con otras: `|`, `>`, `&&`…
    Signo,
    /// Un trozo de una línea que no es una orden.
    Parte,
    /// Qué significa un error, y qué mirar.
    Mira,
    /// No está en la chuleta.
    NoSe,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trozo {
    pub texto: String,
    pub dice: String,
    pub clase: Clase,
}

impl Trozo {
    fn nuevo(clase: Clase, texto: impl Into<String>, dice: impl Into<String>) -> Self {
        Self { texto: texto.into(), dice: dice.into(), clase }
    }
}

/// Más líneas que estas no se explican de una en una: es una salida larga, y lo que importa son sus errores.
const LINEAS: usize = 12;

/// Lo pegado, por partes. Las líneas que no se entienden y no importan no salen.
pub fn explica(pegado: &str) -> Vec<Trozo> {
    let limpio = letras::sin_dibujos(pegado);
    let unidas = limpio.replace("\\\n", " ");
    let llenas: Vec<&str> = unidas.lines().map(str::trim_end).filter(|linea| !linea.trim().is_empty()).collect();
    let una_sola = llenas.len() == 1;
    let mut trozos = vec![];
    let mut calladas = 0;
    for linea in &llenas {
        let suyos = match lineas::de_otra_cosa(linea) {
            Some(suyos) => suyos,
            None => {
                let (orden, con_consola) = match sin_lo_de_delante(linea) {
                    Some(orden) => (orden, true),
                    None => (linea.trim(), false),
                };
                if una_sola || con_consola || orden::lo_parece(orden) { orden::por_partes(orden) } else { vec![] }
            }
        };
        if suyos.is_empty() || trozos.len() > LINEAS * 4 {
            calladas += 1;
            continue;
        }
        trozos.extend(suyos);
    }
    if calladas > 0 && !trozos.is_empty() {
        let cuantas = if calladas == 1 { t!("1 línea más").into() } else { t!("{calladas} líneas más") };
        trozos.push(Trozo::nuevo(Clase::Parte, cuantas, t!("Lo que ha contestado. Si no lo entiendes, pregúntaselo al profe")));
    }
    trozos
}

#[cfg(test)]
mod pruebas;
