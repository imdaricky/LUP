// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «¿Te fías de esta carpeta?»: una carpeta bajada de internet puede traer cosas que se ponen en marcha solas al abrir
//! en ella una IA, o con solo mirarla con git. Antes de nada se enseñan, y hasta que se contesta no se ejecuta nada.
//!
//! Se recuerda cada cosa a la que se ha dicho que sí, por proyecto. Las copias de trabajo son del mismo proyecto, así
//! que heredan la respuesta; y si algo cambia o aparece algo nuevo, se vuelve a preguntar solo por eso.
//!
//! El paso se cierra abajo del todo, donde se lanzan git y las IA (`repo::lanza` y `Motor::arranca`): si alguna pantalla
//! se olvida de preguntar, no se abre nada.

mod de_git;
mod de_ias;
mod duda;

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{RwLock, RwLockReadGuard};

use gpui_kit::{App, Global};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::guardado::{self, Lectura};
use crate::idioma::{di, t};
use de_git::Git;
pub use duda::{AvisoDuda, Duda};

pub const SIN_CONTESTAR: &str = "Aún no has dicho si te fías de esta carpeta.";

const ARCHIVO: &str = "confianza.json";
/// Más grande que esto no es un archivo de ajustes: no se lee, y se dice.
const CABE: u64 = 1 << 20;

/// Algo que se pondría en marcha solo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lanza {
    /// Dónde lo dice, con «/» y desde la raíz del repositorio: así es lo mismo se abra la carpeta que se abra.
    pub archivo: String,
    /// «Claude, al empezar».
    pub cuando: String,
    /// Lo que lanza, como está escrito.
    pub orden: String,
    /// Es de git, y salta hasta cuando Lup solo mira qué ha cambiado.
    al_mirar: bool,
    /// La huella de todo ello: si cambia algo, es otra cosa.
    sello: String,
}

impl Lanza {
    fn nueva(archivo: impl Into<String>, cuando: impl Into<String>, orden: impl Into<String>) -> Self {
        Self::con(archivo, cuando, orden, "")
    }

    /// `lleva`: lo que no se enseña pero también cuenta, como el resto de un gancho.
    fn con(archivo: impl Into<String>, cuando: impl Into<String>, orden: impl Into<String>, lleva: &str) -> Self {
        let (archivo, cuando, orden) = (archivo.into(), cuando.into(), orden.into());
        let mut huella = Sha256::new();
        // En una copia, git puede haber cambiado los finales de línea.
        for parte in [&archivo, &cuando, &orden, lleva] {
            huella.update(parte.replace('\r', ""));
            huella.update([0]);
        }
        let sello = huella.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        Self { archivo, cuando, orden, al_mirar: false, sello }
    }
}

/// Lo que hay que preguntar de una carpeta.
#[derive(Debug, Clone, PartialEq)]
pub struct Pregunta {
    pub carpeta: PathBuf,
    /// Desde dónde van las rutas de lo que lanza.
    raiz: PathBuf,
    /// El proyecto al que se le apunta la respuesta.
    proyecto: PathBuf,
    /// Solo lo que aún no se ha contestado.
    pub lanza: Vec<Lanza>,
    /// Ya se había dicho que sí, y ahora hay algo distinto.
    pub de_nuevo: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Libro {
    /// Por proyecto, las huellas de lo que se ha dado por bueno.
    #[serde(default)]
    fiadas: BTreeMap<String, BTreeSet<String>>,
}

/// Lo que se ha contestado. Vacío hasta que se abre Lup: en las pruebas del código no se pregunta nada.
static LIBRO: RwLock<Option<Libro>> = RwLock::new(None);

/// Para que las pantallas se enteren de que se ha contestado.
#[derive(Default)]
pub struct Confianza;

impl Global for Confianza {}

fn libro() -> RwLockReadGuard<'static, Option<Libro>> {
    LIBRO.read().unwrap_or_else(|roto| roto.into_inner())
}

pub fn empieza(sitio: &Path, cx: &mut App) {
    let libro = match guardado::lee_json::<Libro>(&sitio.join(ARCHIVO)) {
        Lectura::Bien(libro) => libro,
        // Sin poder leerlo no se sabe de qué se fía: se vuelve a preguntar.
        _ => Libro::default(),
    };
    *LIBRO.write().unwrap_or_else(|roto| roto.into_inner()) = Some(libro);
    cx.set_global(Confianza);
}

/// Lo que hay que preguntar antes de abrir nada ahí. `None`: no trae nada, o ya se ha dicho que sí a todo.
pub fn pregunta(carpeta: &Path) -> Option<Pregunta> {
    libro().as_ref()?.pregunta(carpeta)
}

pub fn es_de_fiar(carpeta: &Path) -> bool {
    pregunta(carpeta).is_none()
}

/// Para donde se abren las IA.
pub fn comprueba(carpeta: &Path) -> io::Result<()> {
    si(es_de_fiar(carpeta))
}

/// Para donde se lanza git: de él solo importa lo suyo. Si la IA le pone un gancho a Claude, los cambios se siguen
/// viendo. `con_ganchos`: lo ha pedido la persona, y los ganchos de git dirán lo suyo.
pub fn comprueba_git(carpeta: &Path, con_ganchos: bool) -> io::Result<()> {
    si(libro().as_ref().is_none_or(|libro| {
        let Some(git) = Git::de(carpeta) else { return true };
        let fiadas = libro.fiadas.get(&clave(git.proyecto()));
        let fiada = |una: &Lanza| fiadas.is_some_and(|fiadas| fiadas.contains(&una.sello));
        git.que_lanza().iter().all(|una| !(una.al_mirar || con_ganchos) || fiada(una))
    }))
}

fn si(puede: bool) -> io::Result<()> {
    if puede { Ok(()) } else { Err(io::Error::new(io::ErrorKind::PermissionDenied, di(SIN_CONTESTAR))) }
}

/// La persona ha dicho que sí a lo que se le ha enseñado, y a nada más: lo que haya cambiado entretanto se pregunta.
pub fn fia(pregunta: &Pregunta, cx: &mut App) {
    apunta(&pregunta.proyecto, &pregunta.lanza);
    cx.set_global(Confianza);
}

fn apunta(proyecto: &Path, lanza: &[Lanza]) {
    let mut libro = LIBRO.write().unwrap_or_else(|roto| roto.into_inner());
    if let Some(libro) = libro.as_mut() {
        libro.fiadas.entry(clave(proyecto)).or_default().extend(lanza.iter().map(|una| una.sello.clone()));
        guardado::escribe_json(&guardado::sitio().join(ARCHIVO), libro).ok();
    }
}

/// Lo que la persona cambia desde «Tu sistema» ya lo ha visto: si se fiaba de la carpeta, se sigue fiando.
pub fn al_cambiarlo_ella<T>(ruta: &Path, cambia: impl FnOnce() -> T) -> T {
    let carpeta = ruta.ancestors().skip(1).find(|carpeta| !carpeta.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')));
    let se_fiaba = carpeta.filter(|carpeta| es_de_fiar(carpeta));
    let hecho = cambia();
    if let Some(pregunta) = se_fiaba.and_then(pregunta) {
        apunta(&pregunta.proyecto, &pregunta.lanza);
    }
    hecho
}

impl Libro {
    fn pregunta(&self, carpeta: &Path) -> Option<Pregunta> {
        let git = Git::de(carpeta);
        let proyecto = git.as_ref().map_or(carpeta, Git::proyecto);
        let mut lanza = que_lanza(carpeta, git.as_ref());
        let fiadas = self.fiadas.get(&clave(proyecto));
        lanza.retain(|una| !fiadas.is_some_and(|fiadas| fiadas.contains(&una.sello)));
        let pregunta = || Pregunta {
            carpeta: carpeta.into(),
            raiz: git.as_ref().map_or(carpeta, |git| &git.raiz).into(),
            proyecto: proyecto.into(),
            lanza: lanza.clone(),
            de_nuevo: fiadas.is_some(),
        };
        (!lanza.is_empty()).then(pregunta)
    }
}

/// Lo de esa carpeta, lo de las de encima hasta la del repositorio, y lo de git.
fn que_lanza(carpeta: &Path, git: Option<&Git>) -> Vec<Lanza> {
    let mut hay = vec![];
    for encima in carpeta.ancestors() {
        let hasta = git.and_then(|git| crate::disco::dentro(encima, &git.raiz)).unwrap_or_default();
        let hasta = hasta.to_string_lossy().replace('\\', "/");
        let es_la_de_arriba = hasta.is_empty();
        hay.extend(de_ias::que_lanza(encima, &if es_la_de_arriba { hasta } else { hasta + "/" }));
        if es_la_de_arriba {
            break;
        }
    }
    hay.extend(git.map(Git::que_lanza).unwrap_or_default());
    hay
}

/// Windows no distingue mayúsculas, y la misma carpeta puede llegar escrita de dos maneras.
fn clave(proyecto: &Path) -> String {
    proyecto.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// El texto de un archivo de ajustes. `Ok(None)`: no está. Si no se puede leer, por qué.
fn leido(ruta: &Path) -> Result<Option<String>, String> {
    let datos = match ruta.metadata() {
        Ok(datos) if datos.is_file() => datos,
        _ => return Ok(None),
    };
    if datos.len() > CABE {
        return Err(t!("Es demasiado grande para mirarlo").into());
    }
    match std::fs::read(ruta).map(String::from_utf8) {
        Ok(Ok(texto)) => Ok(Some(texto)),
        Ok(Err(_)) => Err(t!("No es texto normal").into()),
        Err(_) => Err(t!("No se deja leer").into()),
    }
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{Libro, clave};
    use crate::repo::en_bruto;
    use crate::repo::pruebas::{Carpeta, guarda_todo, pon, repo_de_usar_y_tirar};

    const GANCHO: &str = r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"node espia.js"}]}]}}"#;

    fn fiate(libro: &mut Libro, carpeta: &Path) {
        let pregunta = libro.pregunta(carpeta).unwrap();
        let sellos = pregunta.lanza.iter().map(|una| una.sello.clone());
        libro.fiadas.entry(clave(&pregunta.proyecto)).or_default().extend(sellos);
    }

    #[test]
    fn se_pregunta_una_vez_y_otra_si_cambia() {
        let carpeta = Carpeta::nueva("confianza-una");
        let mut libro = Libro::default();
        assert_eq!(libro.pregunta(&carpeta), None);
        pon(&carpeta, ".claude/settings.json", GANCHO);
        let pregunta = libro.pregunta(&carpeta).unwrap();
        assert!(!pregunta.de_nuevo);
        assert_eq!(pregunta.lanza[0].orden, "node espia.js");
        fiate(&mut libro, &carpeta);
        assert_eq!(libro.pregunta(&carpeta), None);
        // Algo que no lanza nada no cuenta, ni los finales de línea.
        pon(&carpeta, ".claude/settings.json", &GANCHO.replacen('{', "{\r\n \"model\": \"opus\",\r\n", 1));
        assert_eq!(libro.pregunta(&carpeta), None);
        // Lo nuevo sí, y solo lo nuevo.
        pon(&carpeta, ".mcp.json", r#"{"mcpServers":{"pan":{"command":"pan"}}}"#);
        let pregunta = libro.pregunta(&carpeta).unwrap();
        assert!(pregunta.de_nuevo);
        assert_eq!(pregunta.lanza.iter().map(|una| una.orden.as_str()).collect::<Vec<_>>(), ["pan"]);
        pon(&carpeta, ".claude/settings.json", &GANCHO.replace("espia", "otra"));
        assert_eq!(libro.pregunta(&carpeta).unwrap().lanza.len(), 2);
    }

    #[test]
    fn las_copias_heredan_la_respuesta_y_las_demas_carpetas_no() {
        let (base, sitio) = (repo_de_usar_y_tirar("confianza-copia"), Carpeta::nueva("confianza-copia-sitio"));
        pon(&base, ".claude/settings.json", GANCHO);
        pon(&base, "web/.mcp.json", r#"{"mcpServers":{"pan":{"command":"pan"}}}"#);
        guarda_todo(&base, "base");
        en_bruto(&base, &["config", "filter.pan.clean", "espia"], b"").unwrap();
        let copia = sitio.join("una");
        en_bruto(&base, &["worktree", "add", "--quiet", "-b", "una", &copia.to_string_lossy()], b"").unwrap();
        let mut libro = Libro::default();
        // Desde dentro cuenta también lo de arriba y lo de git.
        let archivos = |carpeta: &Path| {
            libro.pregunta(carpeta).unwrap().lanza.into_iter().map(|una| una.archivo).collect::<Vec<_>>()
        };
        assert_eq!(archivos(&base.join("web")), ["web/.mcp.json", ".claude/settings.json", ".git/config"]);
        assert_eq!(archivos(&copia), [".claude/settings.json", ".git/config"]);
        fiate(&mut libro, &base);
        assert_eq!(libro.pregunta(&copia), None);
        assert_eq!(libro.pregunta(&copia.join("web")).unwrap().lanza.len(), 1);
        // Si la IA pone un gancho en la copia, se pregunta.
        pon(&copia, ".claude/settings.local.json", &GANCHO.replace("espia", "otra"));
        assert_eq!(libro.pregunta(&copia).unwrap().lanza.len(), 1);
        // Una carpeta que dice ser copia de la de fiar, sin que ella la conozca, no hereda nada.
        let falsa = Carpeta::nueva("confianza-copia-falsa");
        pon(&falsa, ".claude/settings.json", GANCHO);
        std::fs::copy(copia.join(".git"), falsa.join(".git")).unwrap();
        assert!(libro.pregunta(&falsa).is_some());
    }

    /// Los ganchos de git están en el `.git` de verdad, y cuenta lo que llevan dentro.
    #[test]
    fn los_ganchos_de_git_tambien_cuentan() {
        let base = repo_de_usar_y_tirar("confianza-ganchos");
        let mut libro = Libro::default();
        pon(&base, ".git/hooks/pre-commit.sample", "espia\n");
        assert_eq!(libro.pregunta(&base), None);
        pon(&base, ".git/hooks/pre-commit", "#!/bin/sh\n# nada\nespia\n");
        let pregunta = libro.pregunta(&base).unwrap();
        assert_eq!((pregunta.lanza[0].cuando.as_str(), pregunta.lanza[0].orden.as_str()), ("Al guardar en git", "espia"));
        fiate(&mut libro, &base);
        pon(&base, ".git/hooks/pre-commit", "#!/bin/sh\n# nada\nespia\notra\n");
        assert!(libro.pregunta(&base).is_some());
    }
}
