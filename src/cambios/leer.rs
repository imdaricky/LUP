// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un archivo cambiado, leído de una vez: sus trozos, cómo está en el disco y cuánto hay preparado de cada uno.

use std::ops::Range;
use std::path::Path;

use gpui_kit::SharedString;

use super::colores::{self, Color};
use super::indice::Puesto;
use super::parche::{self, Trozo, huella};
use crate::copias::Comparada;
use crate::repo::{self, Preparado, Tocado};

pub struct Parche {
    pub trozos: Vec<Trozo>,
    /// Todas sus líneas juntas, para marcarlas y copiarlas, y en qué byte empieza cada una.
    pub texto: SharedString,
    pub empieza: Vec<Vec<usize>>,
    /// Lo que cambia dentro de cada línea.
    pub dentro: Vec<Vec<Vec<Range<usize>>>>,
    pub colores: Vec<Vec<Vec<Color>>>,
    pub preparados: Vec<Option<Preparado>>,
    /// Del archivo del disco cuando se leyó: si luego es otra, ha cambiado. Sin archivo, cero.
    pub huella: u64,
    /// Por qué no hay líneas que enseñar, si no las hay.
    pub sin_lineas: Option<String>,
}

/// Con más, ni se lee entero ni se le puede quitar nada.
const CABE: u64 = 20 * 1024 * 1024;

fn del_disco(ruta: &Path) -> Vec<u8> {
    let cabe = ruta.symlink_metadata().is_ok_and(|datos| datos.is_file() && datos.len() <= CABE);
    if cabe { std::fs::read(ruta).unwrap_or_default() } else { vec![] }
}

fn su_huella(ruta: &Path, dentro: &[u8]) -> u64 {
    if ruta.symlink_metadata().is_ok() { huella(dentro) } else { 0 }
}

/// Cómo está un archivo ahora mismo, para saber luego si ha cambiado. Sin él, cero.
pub fn huella_en(raiz: &Path, ruta: &str) -> u64 {
    let ruta = raiz.join(ruta);
    su_huella(&ruta, &del_disco(&ruta))
}

/// `comparada`, si no se mira desde lo último guardado. `de_git` es el mismo archivo para git, si tiene algo preparado.
pub fn lee(raiz: &Path, tocado: &Tocado, comparada: Option<&Comparada>, de_git: Option<&Tocado>) -> Parche {
    let ruta = raiz.join(&tocado.ruta);
    let mut va = 0;
    // Una IA puede estar escribiéndolo: que las líneas y la huella sean del mismo momento.
    let (disco, bruto, su_huella) = loop {
        let disco = del_disco(&ruta);
        let bruto = comparada.map_or_else(|| repo::parche(raiz, tocado), |comparada| comparada.parche(tocado));
        let antes = su_huella(&ruta, &disco);
        if su_huella(&ruta, &del_disco(&ruta)) == antes {
            break (disco, bruto, antes);
        }
        va += 1;
        if va == 3 {
            // No para quieto: se enseña lo que hay, y al ir a tocarlo ya se verá que es otro.
            break (disco, bruto, 1);
        }
    };
    let (trozos, sin_lineas) = match bruto {
        Ok(bruto) => (parche::lee(&bruto), None),
        // De una foto o de uno que solo cambia de nombre no hay líneas, pero también se puede quitar o dar por visto.
        Err(porque) => (vec![], Some(porque.to_string())),
    };
    let preparados = match de_git.map(|tocado| Puesto::de(raiz, tocado)) {
        Some(Ok(puesto)) => trozos.iter().map(|trozo| puesto.cuanto(trozo)).collect(),
        _ => vec![None; trozos.len()],
    };
    let mut parche = Parche::con(trozos, preparados, su_huella);
    parche.colores = colores::de_un_parche(&tocado.ruta, &disco, &parche.trozos);
    parche.sin_lineas = sin_lineas;
    parche
}

impl Parche {
    pub fn con(trozos: Vec<Trozo>, preparados: Vec<Option<Preparado>>, huella: u64) -> Self {
        let mut texto = String::new();
        let mut empieza = vec![];
        for trozo in &trozos {
            let suyas = trozo.lineas.iter().map(|linea| {
                if !texto.is_empty() {
                    texto.push('\n');
                }
                let desde = texto.len();
                texto.push_str(&linea.se_lee());
                desde
            });
            empieza.push(suyas.collect());
        }
        let dentro = trozos.iter().map(colores::por_dentro).collect();
        let colores = trozos.iter().map(|trozo| vec![vec![]; trozo.lineas.len()]).collect();
        Self { trozos, texto: texto.into(), empieza, dentro, colores, preparados, huella, sin_lineas: None }
    }

    pub fn cuenta(&self) -> (usize, usize) {
        let suma = |(pone, quita): (usize, usize), (p, q): (usize, usize)| (pone + p, quita + q);
        self.trozos.iter().map(Trozo::cuenta).fold((0, 0), suma)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Parche, huella_en, lee};
    use crate::repo::pruebas::{guarda_todo, pon, repo_de_usar_y_tirar, tocado};
    use crate::repo::{Estado, Preparado, en_bruto};

    #[test]
    fn se_sabe_donde_empieza_cada_linea_y_cuanto_hay_preparado() {
        let base = repo_de_usar_y_tirar("leer");
        let largo = |uno: &str, otro: &str| format!("{uno}\n{}{otro}\n", "igual\n".repeat(20));
        pon(&base, "año.js", &largo("a", "b"));
        guarda_todo(&base, "base");
        pon(&base, "año.js", &largo("año", "b"));
        en_bruto(&base, &["add", "--all"], b"").unwrap();
        pon(&base, "año.js", &largo("año", "c"));
        let suyo = tocado("año.js", Estado::Cambiado);
        let Parche { trozos, texto, empieza, preparados, huella, .. } = lee(&base, &suyo, None, Some(&suyo));
        assert_eq!(preparados, [Some(Preparado::Todo), None]);
        assert_eq!(texto.lines().take(3).collect::<Vec<_>>(), ["a", "año", "igual"]);
        for (trozo, empieza) in trozos.iter().zip(&empieza) {
            for (linea, desde) in trozo.lineas.iter().zip(empieza) {
                assert!(texto[*desde..].starts_with(&linea.se_lee()));
            }
        }
        assert_eq!(huella, huella_en(&base, "año.js"));
    }

    #[test]
    fn si_no_hay_lineas_se_dice_por_que() {
        let base = repo_de_usar_y_tirar("sin-lineas");
        std::fs::write(base.join("foto.png"), b"\x89PNG\0\0uno").unwrap();
        guarda_todo(&base, "base");
        std::fs::write(base.join("foto.png"), b"\x89PNG\0\0dos").unwrap();
        pon(&base, "nuevo.txt", "");
        let foto = lee(&base, &tocado("foto.png", Estado::Cambiado), None, None);
        assert_eq!((foto.sin_lineas.as_deref(), foto.trozos.len()), (Some("No es un archivo de texto."), 0));
        assert_eq!(foto.huella, huella_en(&base, "foto.png"), "y aun así se sabe cuál es");
        assert_eq!(lee(&base, &tocado("nuevo.txt", Estado::Nuevo), None, None).sin_lineas.unwrap(), "Está vacío.");
    }
}
