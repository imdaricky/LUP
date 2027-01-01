// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Enseñarle a git todo lo que hay en una carpeta, aunque algo no se deje leer. En Windows pasa a menudo: un archivo
//! que se llama «nul», que lo deja cualquier «orden > nul» de Git Bash, o uno que tiene cogido otro programa. Git se
//! para en el primero. Aquí se salta, se recuerda cuál es y se sigue con los demás.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

use super::{Git, NUEVOS, dentro};
use crate::repo::literal;

const PON: [&str; 7] =
    ["-c", "core.safecrlf=false", "-c", "core.fsmonitor=false", "add", "--all", "--ignore-errors"];

/// Pone en un índice de usar y tirar cómo está todo ahora: lo nuevo, lo cambiado y lo que falta. `conocidos` son
/// guardados con archivos que hay que mirar aunque git ya no los siga. Devuelve los que no se han podido leer: los que
/// git ya tenía se quedan como estaban, y los demás, fuera.
pub(super) fn pon_todo(git: Git, todo: &[String], conocidos: &[String]) -> anyhow::Result<Vec<String>> {
    let mut quedan = vec![];
    if let Err(error) = git.sobre(&PON, todo) {
        quedan = sin_poner(git)?;
        anyhow::ensure!(!quedan.is_empty(), error);
    }
    // Un antivirus o una copia de seguridad cogen un archivo un momento y lo sueltan.
    for _ in 0..2 {
        if quedan.iter().all(|ruta| es_de_windows(ruta)) {
            break;
        }
        thread::sleep(Duration::from_millis(80));
        git.sobre(&PON, &literales(&quedan)).ok();
        quedan = sin_poner(git)?;
    }
    for arbol in conocidos {
        let fuera = ya_no_sigue(git, arbol)?;
        if git.sobre(&[&PON[..], &["--force"]].concat(), &literales(&fuera)).is_err() {
            quedan.extend(ya_no_sigue(git, arbol)?);
        }
    }
    Ok(quedan)
}

/// Anuncia los nuevos sin leerlos, para poder compararlos. Devuelve los que git no admite.
pub(super) fn anuncia(git: Git, nuevos: &[String]) -> anyhow::Result<Vec<String>> {
    let orden = ["-c", "core.safecrlf=false", "add", "--intent-to-add", "--force", "--ignore-errors"];
    let Err(error) = git.sobre(&orden, &literales(nuevos)) else { return Ok(vec![]) };
    let quedan = sueltos(git)?;
    anyhow::ensure!(!quedan.is_empty() && !quedan.iter().any(|ruta| se_lee(git.carpeta, ruta)), error);
    Ok(quedan)
}

/// De los que han cambiado, los que ahora no se dejan leer.
pub(super) fn cogidos(git: Git) -> anyhow::Result<Vec<String>> {
    let cambiados = git.trozos(&["diff-files", "--name-only", "-z"])?;
    let esta = |ruta: &String| dentro(git.carpeta, ruta).is_file();
    Ok(cambiados.into_iter().filter(|ruta| esta(ruta) && !se_lee(git.carpeta, ruta)).collect())
}

/// Lo que git conocía y sigue en el disco, aunque ahora esté en un `.gitignore` o alguien lo haya sacado de git: que
/// no lo siga no quiere decir que no esté.
pub(super) fn ya_no_sigue(git: Git, arbol: &str) -> anyhow::Result<Vec<String>> {
    let orden = ["diff-index", "--cached", "--diff-filter=D", "--name-only", "-z", arbol, "--"];
    let mut faltan = git.trozos(&orden)?;
    faltan.retain(|ruta| dentro(git.carpeta, ruta).symlink_metadata().is_ok_and(|datos| !datos.is_dir()));
    if !faltan.is_empty() {
        // Con otras mayúsculas, para Windows es el mismo archivo: ese sí lo sigue.
        let sigue: HashSet<String> = git.trozos(&["ls-files", "-z"])?.iter().map(|ruta| ruta.to_lowercase()).collect();
        faltan.retain(|ruta| !sigue.contains(&ruta.to_lowercase()));
    }
    Ok(faltan)
}

/// Lo que no ha entrado en el índice, o no como está ahora.
fn sin_poner(git: Git) -> anyhow::Result<Vec<String>> {
    let cambiados = git.trozos(&["diff-files", "--name-only", "-z", "--ignore-submodules"])?;
    Ok(sueltos(git)?.into_iter().chain(cambiados).collect())
}

/// Los nuevos. Una carpeta con su propio git sale acabada en «/», y esa va aparte.
fn sueltos(git: Git) -> anyhow::Result<Vec<String>> {
    let mut nuevos = git.trozos(&NUEVOS)?;
    nuevos.retain(|ruta| !ruta.ends_with('/'));
    Ok(nuevos)
}

fn literales(rutas: &[String]) -> Vec<String> {
    rutas.iter().map(|ruta| literal(ruta)).collect()
}

fn se_lee(raiz: &Path, ruta: &str) -> bool {
    let entero = |mut archivo: fs::File| io::copy(&mut archivo, &mut io::sink());
    !es_de_windows(ruta) && fs::File::open(dentro(raiz, ruta)).and_then(entero).is_ok()
}

/// Los nombres que Windows se guarda para sí, también con apellido («nul.txt»), y los que acaban en espacio o en
/// punto. Se pueden crear dando un rodeo, y luego casi ningún programa sabe abrirlos ni borrarlos.
pub(super) fn es_de_windows(ruta: &str) -> bool {
    let suyo = |trozo: &str| {
        let llano = trozo.split(['.', ':']).next().unwrap_or_default().trim_end().to_ascii_lowercase();
        let puerto = llano.strip_prefix("com").or_else(|| llano.strip_prefix("lpt"));
        let puerto = puerto.is_some_and(|numero| matches!(numero.as_bytes(), [b'0'..=b'9']));
        puerto || ["nul", "con", "prn", "aux", "conin$", "conout$"].contains(&&*llano) || trozo.ends_with([' ', '.'])
    };
    ruta.split('/').any(suyo)
}

#[cfg(test)]
mod pruebas {
    use super::es_de_windows;

    #[test]
    fn conoce_los_nombres_que_se_guarda_windows() {
        for suyo in ["nul", "web/NUL", "con/pan.txt", "aux.js", "com1", "LPT9.log", "raro.", "web/raro "] {
            assert!(es_de_windows(suyo), "{suyo}");
        }
        for normal in ["nulo.txt", "web/anul", "com.txt", "com10", "consola.log", ".env", "a..b/c", "~$informe.docx"] {
            assert!(!es_de_windows(normal), "{normal}");
        }
    }
}
