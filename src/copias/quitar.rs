// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Quitar una copia: decir antes qué se pierde, no tocar nada que no sea de Lup y que lo borre git. Si no acaba, la
//! copia sigue en la lista y la próxima vez se termina.

use std::fs;
use std::io;
use std::os::windows::fs::FileTypeExt as _;
use std::path::{Component, Path, PathBuf};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use super::equipaje::menos_lo_que_vino;
use super::leer::es_de_windows;
use super::{
    Copia, Git, IGNORADOS, MARCA, comprueba, es_de_git, instantanea, llevar, lo_que_falta, quita_la_rama, sitio_de, sitios,
};
use crate::guardado::{Lectura, escribe_json, insiste, lee_json};
use crate::idioma::t;

/// Lo que hay dentro de una copia que se quiere quitar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dentro {
    /// Cómo está ahora. Vacío si la carpeta ya no está o git no la reconoce.
    pub(super) sello: String,
    /// Los archivos con cambios que no están en la carpeta de verdad.
    pub sin_llevar: usize,
    /// Lo que ha hecho la IA y git no sigue: también se va.
    pub fuera_de_git: Vec<String>,
    /// Los que no se han podido leer: no se sabe si han cambiado, y también se van.
    pub sin_leer: Vec<String>,
    /// Lo que hay guardado en su rama con algo distinto de lo que se ve en su carpeta.
    pub guardados: usize,
    /// Dónde está lo que se rescató de un corte. Eso se queda.
    pub rescatado: Vec<PathBuf>,
    /// Se empezó a quitar y no se pudo acabar: lo que hay son restos.
    pub a_medio_quitar: bool,
}

impl Dentro {
    /// La carpeta no está, o git ya no la reconoce.
    pub fn ya_no_esta(&self) -> bool {
        self.sello.is_empty()
    }
}

pub fn que_lleva(copia: &Copia) -> anyhow::Result<Dentro> {
    let suyo = sitios(&copia.proyecto).ok().map(|donde| llevar::lo_de(&donde, copia));
    let rescatado = suyo.as_deref().map(llevar::rescatado).unwrap_or_default();
    if comprueba(copia).is_err() {
        let a_medio_quitar = suyo.is_some_and(|suyo| suyo.join(QUITANDO).exists());
        return Ok(Dentro { rescatado, a_medio_quitar, ..Default::default() });
    }
    let git = Git::en(&copia.raiz);
    let ahora = instantanea(&copia.raiz, std::slice::from_ref(&copia.base), t!("Como estaba la copia"))?;
    let ya_estaba = copia.llevada.as_ref().map_or(&copia.base, |llevada| &llevada.copia);
    let distintos = git.trozos(&["diff-tree", "-r", "-z", "--name-only", "--no-renames", ya_estaba, &ahora.arbol])?;
    let puntas = puntas(git, copia)?;
    Ok(Dentro {
        sin_llevar: distintos.len(),
        fuera_de_git: lo_que_falta(ahora.aparte.iter().cloned().chain(menos_lo_que_vino(copia, git.trozos(&IGNORADOS)?))),
        guardados: guardados_aparte(git, copia, &puntas, &ahora.arbol)?,
        sin_leer: ahora.sin_leer,
        sello: format!("{} {}", ahora.arbol, puntas.join(" ")),
        rescatado,
        a_medio_quitar: false,
    })
}

/// El último guardado de su rama y el de donde esté puesta, que puede ser otro.
fn puntas(git: Git, copia: &Copia) -> anyhow::Result<Vec<String>> {
    let rama = format!("refs/heads/{}", copia.rama);
    let mut puntas: Vec<String> = [rama.as_str(), "HEAD"]
        .iter()
        .filter_map(|cual| git.texto(&["rev-parse", "--quiet", "--verify", &format!("{cual}^{{commit}}")]).ok())
        .collect();
    puntas.dedup();
    Ok(puntas)
}

/// Los guardados que se van con la copia y no se ven mirando su carpeta: la IA guardó algo y luego se puso en otro
/// sitio, o lo cambió. No cuentan los que también están en otra rama.
fn guardados_aparte(git: Git, copia: &Copia, puntas: &[String], arbol: &str) -> anyhow::Result<usize> {
    let llevado = copia.llevada.as_ref().map(|llevada| llevada.copia.as_str());
    let a_la_vista = |punta: &&String| {
        let suyo = git.texto(&["rev-parse", &format!("{punta}^{{tree}}")]);
        suyo.is_ok_and(|suyo| suyo == arbol || Some(suyo.as_str()) == llevado)
    };
    let escondidas: Vec<&str> = puntas.iter().filter(|punta| !a_la_vista(punta)).map(String::as_str).collect();
    if escondidas.is_empty() {
        return Ok(0);
    }
    let menos_la_suya = format!("--exclude={}", copia.rama);
    let menos = ["--not", &copia.base, &menos_la_suya, "--branches", "--remotes", "--tags"];
    Ok(git.texto(&[&["rev-list", "--count"], &escondidas[..], &menos].concat())?.parse()?)
}

/// Quita una copia que ha hecho Lup, con todo lo que tenga. `visto` es lo que se le ha contado a la persona: si desde
/// entonces ha cambiado algo, no se quita. Devuelve la carpeta si se ha quedado en el disco porque git ya no la
/// reconoce: Lup no borra carpetas a mano.
pub fn quita(copia: &Copia, visto: &Dentro) -> anyhow::Result<Option<PathBuf>> {
    quita_de(&sitio_de(copia.marca().unwrap_or(MARCA)), copia, visto)
}

/// Se apunta justo antes de empezar a borrar. Si no se acaba, git ya no sabe de quién es lo que queda: esto sí.
const QUITANDO: &str = "quitando.json";

#[derive(Serialize, Deserialize)]
struct Quitando {
    /// El último guardado de su rama, el que la persona ha dicho que se puede perder.
    punta: Option<String>,
}

pub(super) fn quita_de(sitio: &Path, copia: &Copia, visto: &Dentro) -> anyhow::Result<Option<PathBuf>> {
    let _turno = llevar::turno();
    let suya = copia.marca().is_some() && esta_dentro(sitio, &copia.raiz);
    anyhow::ensure!(suya, t!("Esa carpeta no la ha hecho Lup: no se toca."));
    let falta = || t!("Para quitar la copia hace falta {}, y git no la encuentra", copia.proyecto.display());
    let donde = sitios(&copia.proyecto).with_context(falta)?;
    let git = Git::en(&donde.raiz);
    anyhow::ensure!(que_lleva(copia)?.sello == visto.sello, t!("La copia ha cambiado mientras tanto: vuelve a mirarla."));
    let nota = llevar::lo_de(&donde, copia).join(QUITANDO);
    let de_antes = match lee_json::<Quitando>(&nota) {
        // Si la copia sigue entera, se empieza otra vez: la IA puede haber seguido trabajando en ella.
        Lectura::Bien(quitando) if visto.a_medio_quitar => Some(quitando),
        _ => None,
    };
    let la_tiene_git = es_de_git(git, copia)?;
    if copia.raiz.exists() && de_antes.is_none() {
        if !la_tiene_git || visto.ya_no_esta() {
            llevar::olvida(&donde, copia)?;
            return Ok(Some(copia.raiz.clone()));
        }
        nadie_la_usa(&copia.raiz)?;
    }
    let rama = format!("refs/heads/{}", copia.rama);
    let ultimo = git.texto(&["rev-parse", "--quiet", "--verify", &rama]).ok();
    // Si la carpeta la borró alguien, lo que la IA guardó en git es lo único que queda de ella: se deja.
    let punta = match de_antes {
        Some(quitando) => quitando.punta,
        None => ultimo.filter(|ultimo| !visto.ya_no_esta() || *ultimo == copia.base),
    };
    escribe_json(&nota, &Quitando { punta: punta.clone() })?;
    if copia.raiz.exists() {
        // Escrita así, Windows no mira qué nombres son ni lo largos que son.
        suelta_los_accesos(&fs::canonicalize(&copia.raiz)?)
            .context(t!("En la copia hay un acceso a otra carpeta que no se deja quitar"))?;
    }
    if la_tiene_git {
        // Lo que no haya podido con ello se mira abajo.
        git.bruto(&["worktree", "remove", "--force", &copia.raiz.to_string_lossy()], b"").ok();
    }
    if copia.raiz.exists() {
        let queda = || {
            let donde = copia.raiz.display();
            t!("Aún queda algo en {donde}, y la copia sigue en la lista para que lo vuelvas a probar")
        };
        quita_los_restos(git, copia).with_context(queda)?;
    }
    if let Some(punta) = punta {
        quita_la_rama(git, copia, &punta)?;
    }
    llevar::olvida(&donde, copia)?;
    Ok(None)
}

/// La IA puede haber puesto en su copia un acceso a otra carpeta, como el «node_modules» de la de verdad. Git no sabe
/// quitarlo, y uno más viejo podría entrar en él y borrar lo que hay al otro lado. Se quita solo el acceso: no se entra
/// en ninguno.
pub(super) fn suelta_los_accesos(carpeta: &Path) -> io::Result<()> {
    for uno in fs::read_dir(carpeta)? {
        let uno = uno?;
        let clase = uno.file_type()?;
        if clase.is_symlink_dir() {
            fs::remove_dir(uno.path())?;
        } else if clase.is_symlink_file() {
            fs::remove_file(uno.path())?;
        } else if clase.is_dir() {
            suelta_los_accesos(&uno.path())?;
        }
    }
    Ok(())
}

/// A git se le puede atragantar una carpeta: no sabe borrar un archivo que se llame «nul», y aunque no acabe deja de
/// reconocer la copia. Se les cambia el nombre a esos, se le vuelve a presentar lo que queda y lo quita él.
fn quita_los_restos(git: Git, copia: &Copia) -> anyhow::Result<()> {
    // Escrita así, Windows no mira qué nombres son.
    cambia_los_nombres(&fs::canonicalize(&copia.raiz)?).context(t!("Hay un archivo que no se deja quitar"))?;
    let aqui = copia.raiz.to_string_lossy();
    if !es_de_git(git, copia)? {
        // En una carpeta con cosas git no hace una copia: se hace al lado, vacía, y se le dice que ahora es esta.
        let al_lado = copia.raiz.with_extension("resto");
        let ruta = al_lado.to_string_lossy();
        if al_lado.exists() {
            // De otra vez que tampoco acabó.
            git.bruto(&["worktree", "remove", "--force", &ruta], b"").ok();
            fs::remove_dir(&al_lado).ok();
        }
        let nueva = ["worktree", "add", "--quiet", "--force", "--no-checkout", "--detach"];
        git.bruto(&[&nueva[..], &[&ruta, &copia.base]].concat(), b"")?;
        insiste(5, || fs::rename(al_lado.join(".git"), copia.raiz.join(".git")))?;
        fs::remove_dir(&al_lado)?;
        git.bruto(&["worktree", "repair", &aqui], b"")?;
    }
    git.bruto(&["worktree", "remove", "--force", &aqui], b"").context(t!("Git no ha podido con ello"))?;
    anyhow::ensure!(!copia.raiz.exists(), t!("Git no ha podido con ello"));
    Ok(())
}

fn cambia_los_nombres(carpeta: &Path) -> io::Result<()> {
    for (n, uno) in fs::read_dir(carpeta)?.enumerate() {
        let uno = uno?;
        let mut ruta = uno.path();
        if es_de_windows(&uno.file_name().to_string_lossy()) {
            let otro = carpeta.join(format!("lup-quita-{n}"));
            fs::rename(&ruta, &otro)?;
            ruta = otro;
        }
        if uno.file_type()?.is_dir() {
            cambia_los_nombres(&ruta)?;
        }
    }
    Ok(())
}

/// Dentro de verdad: ni la carpeta de todas ni una a la que se llegue con «..» o por un acceso.
fn esta_dentro(sitio: &Path, raiz: &Path) -> bool {
    let limpia = |ruta: &Path| !ruta.components().any(|trozo| matches!(trozo, Component::ParentDir));
    let real = |ruta: &Path| fs::canonicalize(ruta).ok();
    let cuelga = |sitio: &Path, raiz: &Path| raiz.starts_with(sitio) && raiz != sitio;
    // Una que ya no existe solo se puede mirar por su nombre.
    let de_verdad = || real(raiz).is_none_or(|raiz| real(sitio).is_some_and(|sitio| cuelga(&sitio, &raiz)));
    limpia(raiz) && cuelga(sitio, raiz) && de_verdad()
}

/// Windows no deja cambiarle el nombre a una carpeta si algo de dentro está abierto. Mejor saberlo antes de empezar a
/// borrar que quedarse a mitad.
fn nadie_la_usa(raiz: &Path) -> anyhow::Result<()> {
    let otro = raiz.with_extension("quitando");
    insiste(10, || fs::rename(raiz, &otro))
        .context(t!("Algo tiene abierta esa copia: un terminal, un programa o un archivo. Ciérralo y vuelve a probar"))?;
    insiste(40, || fs::rename(&otro, raiz)).with_context(|| t!("La copia se ha quedado en {}", otro.display()))
}
