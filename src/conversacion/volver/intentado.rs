// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se intentó después de un mensaje, en pocas líneas: al volver atrás la IA lo olvida todo, y sin esto puede volver a
//! tropezar en lo mismo. Sale de lo que hay en el chat, sin preguntarle a ninguna IA.

use std::path::Path;

use crate::charla::{Paso, Pieza};
use crate::idioma::t;
use crate::motor::herramienta::{cambios, describe, primera_linea, recorta};
use crate::motor::texto;
use crate::piezas::ruta_corta;
use crate::volver::punto::Hecho;

/// De cada cosa, las últimas: son las que cuentan cómo acabó.
const PEDIDOS: usize = 4;
const ARCHIVOS: usize = 12;
const FALLOS: usize = 5;
const LARGO: usize = 200;

/// Lo que se hizo desde ahí con la consola, con agentes o en otros programas.
pub fn lo_hecho(piezas: &[Pieza]) -> Hecho {
    let mut hecho = Hecho::default();
    for paso in pasos(piezas) {
        hecho.suma(&paso.nombre, &paso.entrada);
    }
    hecho
}

fn pasos(piezas: &[Pieza]) -> impl Iterator<Item = &Paso> {
    piezas.iter().filter_map(|pieza| match pieza {
        Pieza::Paso(paso) => Some(paso),
        _ => None,
    })
}

/// La línea que dice qué ha fallado. Si no hay ninguna que lo diga, la última.
fn el_fallo(dicho: &str) -> String {
    let lineas = || dicho.lines().map(str::trim).filter(|linea| !linea.is_empty());
    let dice = |linea: &&str| ["error", "fail", "panic", "no se ", "cannot", "not found"].iter().any(|uno| linea.to_lowercase().contains(uno));
    recorta(lineas().find(dice).or_else(|| lineas().next_back()).unwrap_or_default(), LARGO)
}

fn los_ultimos(mut cosas: Vec<String>, tope: usize) -> Vec<String> {
    cosas.dedup();
    cosas.split_off(cosas.len().saturating_sub(tope))
}

/// `piezas`: desde el mensaje al que se vuelve, con él. Nada, si no llegó a hacer ni a decir nada.
pub fn resumen(piezas: &[Pieza], proyecto: &Path) -> Option<String> {
    let (mut pedidos, mut archivos, mut fallos, mut ultimo) = (vec![], vec![], vec![], None);
    for pieza in piezas {
        match pieza {
            Pieza::Persona { texto, .. } => pedidos.push(format!("«{}»", recorta(&primera_linea(texto), LARGO))),
            Pieza::Respuesta { texto, .. } if !texto.trim().is_empty() => ultimo = Some(texto.trim()),
            Pieza::Paso(paso) => {
                let suyos = cambios(&paso.nombre, &paso.entrada).into_iter().map(|cambio| ruta_corta(&cambio.ruta, proyecto));
                for ruta in suyos {
                    if !archivos.contains(&ruta) {
                        archivos.push(ruta);
                    }
                }
                if let Some(fin) = paso.resultado.as_ref().filter(|fin| fin.error && !fin.es_un_no()) {
                    let orden = primera_linea(texto(&paso.entrada, "command"));
                    let que = if orden.is_empty() { describe(&paso.nombre, &paso.entrada).frase() } else { orden };
                    fallos.push(format!("{} → {}", recorta(&que, LARGO), el_fallo(&fin.texto)));
                }
            }
            Pieza::Error(porque) => fallos.push(el_fallo(porque)),
            _ => {}
        }
    }
    if archivos.is_empty() && fallos.is_empty() && ultimo.is_none() {
        return None;
    }
    let mut dice = vec![t!("Esto es lo que se intentó después de este punto, y se ha dejado. Tenlo en cuenta para no repetir lo que no funcionó.").to_string()];
    let mut pon = |nombre: &str, cosas: Vec<String>, tope: usize| {
        if !cosas.is_empty() {
            dice.push(format!("{nombre}: {}.", los_ultimos(cosas, tope).join("; ")));
        }
    };
    pon(t!("- Se pidió"), pedidos, PEDIDOS);
    pon(t!("- Se cambiaron"), archivos, ARCHIVOS);
    pon(t!("- Falló"), fallos, FALLOS);
    if let Some(ultimo) = ultimo {
        dice.push(t!("- Lo último que dijiste: «{}»", recorta(&ultimo.split_whitespace().collect::<Vec<_>>().join(" "), 3 * LARGO)));
    }
    Some(dice.join("\n"))
}

#[cfg(test)]
mod pruebas {
    use serde_json::{Value, json};

    use super::*;
    use crate::charla::Fin;

    fn paso(nombre: &str, entrada: Value, fin: Option<(&str, bool)>) -> Pieza {
        let resultado = fin.map(|(texto, error)| Fin { texto: texto.into(), error });
        Pieza::Paso(Paso { id: "p".into(), nombre: nombre.into(), entrada, resultado, ayudante: vec![] })
    }

    fn persona(texto: &str) -> Pieza {
        Pieza::Persona { texto: texto.into(), imagenes: 0, cuando: None, numero: None }
    }

    #[test]
    fn cuenta_lo_que_se_pidio_lo_que_cambio_y_lo_que_fallo() {
        let charla = [
            persona("pon el horno a 200\ny avisa"),
            paso("Edit", json!({"file_path": "C:\\pan\\src\\horno.rs", "old_string": "1", "new_string": "2"}), Some(("ok", false))),
            paso("Bash", json!({"command": "cargo test"}), Some(("corriendo\n  error: no cuece\notra cosa", true))),
            paso("Bash", json!({"command": "git push"}), None),
            Pieza::Respuesta { texto: "No he\npodido.".into(), acabada: true, cuando: None },
        ];
        let dice = resumen(&charla, Path::new("C:\\pan")).unwrap();
        for trozo in ["Se pidió: «pon el horno a 200»", "Se cambiaron: src/horno.rs.", "Falló: cargo test → error: no cuece.", "«No he podido.»"] {
            assert!(dice.contains(trozo), "{trozo} no está en {dice}");
        }
        assert_eq!(lo_hecho(&charla).ordenes, ["cargo test", "git push"]);
        assert_eq!(resumen(&charla[..1], Path::new("C:\\pan")), None);
    }
}
