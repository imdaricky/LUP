// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo van las comprobaciones de una rama en GitHub, preguntándoselo a `gh`, que es el programa suyo. Solo si está
//! instalado y la persona ya ha entrado con él: aquí no se le pide ninguna cuenta.

use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

use super::subir::{Destino, Rama};
use crate::idioma::t;
use crate::motor::orden_sin_ventana;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Como {
    Falla,
    EnMarcha,
    Bien,
    /// Se ha saltado o se ha parado.
    Nada,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Una {
    pub nombre: String,
    pub como: Como,
    /// La página en la que se cuenta.
    pub pagina: String,
}

pub(super) fn gh(raiz: &Path, argumentos: &[&str]) -> std::io::Result<Output> {
    // Por dentro llama a git.
    crate::confianza::comprueba_git(raiz, false)?;
    // En las pruebas contesta uno de mentira: el de verdad lleva la cuenta de la persona.
    let de_mentira = std::env::var_os("LUP_GH").filter(|_| cfg!(feature = "manejo")).map(std::path::absolute);
    let mut orden: Command = orden_sin_ventana(&de_mentira.transpose()?.unwrap_or("gh".into()));
    orden.args(argumentos).current_dir(raiz).stdin(Stdio::null());
    // Que no pregunte, no pinte y no mire si hay otra versión suya.
    orden.env("GH_PROMPT_DISABLED", "1").env("NO_COLOR", "1").env("GH_NO_UPDATE_NOTIFIER", "1").output()
}

/// `None`: no es GitHub, no está `gh`, no se ha entrado, o no hay ninguna. Las que fallan, delante.
pub fn mira(raiz: &Path, rama: &Rama) -> Option<Vec<Una>> {
    let (Destino { rama: alli, es_nueva: false, .. }, ultimo) = (rama.destino.as_ref()?, rama.ultimo.as_ref()?) else {
        return None;
    };
    let casa = rama.destino.as_ref()?.casa().filter(|casa| casa.split('.').any(|parte| parte == "github"))?;
    if !gh(raiz, &["auth", "status", "--hostname", &casa]).ok()?.status.success() {
        return None;
    }
    // Las de la petición de juntarla, si la hay: ahí salen todas. Si alguna falla o sigue, acaba en otro número, pero
    // contesta igual.
    let pedida = gh(raiz, &["pr", "checks", alli, "--json", "bucket,name,link"]).ok()?;
    let todas = lee(&pedida.stdout).filter(|todas| !todas.is_empty()).or_else(|| {
        let orden = ["run", "list", "--branch", alli, "--commit", ultimo, "--json", "status,conclusion,workflowName,url"];
        lee(&gh(raiz, &orden).ok()?.stdout)
    });
    todas.filter(|todas| !todas.is_empty())
}

/// Entiende las dos: «gh pr checks», que ya las trae agrupadas, y «gh run list».
fn lee(dicho: &[u8]) -> Option<Vec<Una>> {
    let lista: Vec<Value> = serde_json::from_slice(dicho).ok()?;
    let mut todas: Vec<Una> = lista
        .iter()
        .map(|una| {
            let dice = |cual: &str| una[cual].as_str().unwrap_or_default();
            let como = match (dice("bucket"), dice("status"), dice("conclusion")) {
                ("pass", ..) | ("", "completed", "success") => Como::Bien,
                ("fail", ..) | ("", "completed", "failure" | "timed_out" | "startup_failure" | "action_required") => Como::Falla,
                ("pending", ..) => Como::EnMarcha,
                ("", estado, _) if estado != "completed" => Como::EnMarcha,
                _ => Como::Nada,
            };
            let nombre = [dice("name"), dice("workflowName")].into_iter().find(|nombre| !nombre.is_empty());
            let pagina = [dice("link"), dice("url")].into_iter().find(|pagina| pagina.starts_with("https://"));
            Una { nombre: nombre.unwrap_or(t!("Sin nombre")).into(), como, pagina: pagina.unwrap_or_default().into() }
        })
        .collect();
    todas.sort_by(|una, otra| (una.como, &una.nombre).cmp(&(otra.como, &otra.nombre)));
    todas.dedup_by(|una, otra| una.nombre == otra.nombre);
    Some(todas)
}

/// «1 falla, 2 en marcha y 5 bien».
pub fn en_corto(todas: &[Una]) -> String {
    let cuantas = |como| todas.iter().filter(|una| una.como == como).count();
    let falla = match cuantas(Como::Falla) {
        0 => None,
        1 => Some("1 falla".to_string()),
        varias => Some(t!("{varias} fallan")),
    };
    let partes: Vec<String> = [
        falla,
        Some(cuantas(Como::EnMarcha)).filter(|cuantas| *cuantas > 0).map(|cuantas| t!("{cuantas} en marcha")),
        Some(cuantas(Como::Bien)).filter(|cuantas| *cuantas > 0).map(|cuantas| t!("{cuantas} bien")),
    ]
    .into_iter()
    .flatten()
    .collect();
    match partes.as_slice() {
        [] => t!("Se han saltado").into(),
        [una] => una.clone(),
        [varias @ .., ultima] => t!("{} y {ultima}", varias.join(", ")),
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Como, Una, en_corto, lee};

    fn una(nombre: &str, como: Como, pagina: &str) -> Una {
        Una { nombre: nombre.into(), como, pagina: pagina.into() }
    }

    #[test]
    fn las_que_fallan_van_delante() {
        let dicho = br#"[{"bucket":"pass","link":"https://github.com/a/b/1","name":"pruebas"},
            {"bucket":"pending","link":"","name":"compila"},{"bucket":"fail","link":"javascript:x","name":"estilo"},
            {"bucket":"skipping","link":"","name":"publica"}]"#;
        let todas = lee(dicho).unwrap();
        assert_eq!(todas, [
            una("estilo", Como::Falla, ""),
            una("compila", Como::EnMarcha, ""),
            una("pruebas", Como::Bien, "https://github.com/a/b/1"),
            una("publica", Como::Nada, ""),
        ]);
        assert_eq!(en_corto(&todas), "1 falla, 1 en marcha y 1 bien");
    }

    #[test]
    fn sin_peticion_valen_las_de_la_rama() {
        let dicho = br#"[{"conclusion":"success","status":"completed","url":"https://github.com/a/b/1","workflowName":"CI"},
            {"conclusion":"","status":"in_progress","url":"https://github.com/a/b/2","workflowName":"Web"},
            {"conclusion":"failure","status":"completed","url":"https://github.com/a/b/3","workflowName":"Mac"}]"#;
        let todas = lee(dicho).unwrap();
        assert_eq!(todas.iter().map(|una| (una.nombre.as_str(), una.como)).collect::<Vec<_>>(), [
            ("Mac", Como::Falla), ("Web", Como::EnMarcha), ("CI", Como::Bien),
        ]);
    }

    #[test]
    fn lo_que_no_se_entiende_no_es_nada() {
        assert_eq!(lee(b"no pull requests found for branch \"a\""), None);
        assert_eq!(en_corto(&[una("a", Como::Bien, ""), una("b", Como::Bien, "")]), "2 bien");
        assert_eq!(en_corto(&[una("a", Como::Nada, "")]), "Se han saltado");
    }
}
