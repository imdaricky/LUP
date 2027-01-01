// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una copia del proyecto para cada IA, para que varias trabajen a la vez sin pisarse.
//!
//! Cada copia es un «git worktree» en una rama suya, `lup/…`, y sale de como está la carpeta en ese momento, con lo
//! que aún no se ha guardado. Aquí está todo lo que se le pide a git. Tres reglas protegen el trabajo de la persona:
//! - hacerla no cambia nada del proyecto: ni un archivo, ni lo preparado para guardar, ni sus ramas;
//! - llevar los cambios a la carpeta de verdad es todo o nada, y lo que hubiera se aparta, no se borra (`llevar.rs`);
//! - solo se quita lo que ha hecho Lup, con la orden de git y habiendo dicho antes qué se pierde.

mod apuntadas;
mod equipaje;
mod leer;
mod llevar;
pub mod puerto;
mod quitar;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::guardado::insiste;
use crate::idioma::{di, t};
use crate::otro_lado::enlace_de_paso;
use crate::piezas::nombre_de;
use crate::repo::{self, Estado, Foto, Tocado, literal};
use crate::sistema;

pub use apuntadas::Copias;
pub use llevar::{Hecho, Llevada, NoSePuede, devuelve, lleva, recupera, ya_apuntado};
pub use quitar::{Dentro, que_lleva, quita};

/// Con qué empiezan las ramas de las copias, y cómo se llama lo que se apunta de ellas dentro de git.
const MARCA: &str = "lup";
/// La que llevan las de cuando esto se llamaba Llop: siguen valiendo, cada una donde se hizo.
const DE_ANTES: &str = "llop";
const MARCAS: [&str; 2] = [MARCA, DE_ANTES];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Copia {
    /// Su carpeta de arriba.
    pub raiz: PathBuf,
    /// Por dónde cae el proyecto dentro de ella, acabado en «/». Vacío si son la misma.
    #[serde(default)]
    pub prefijo: String,
    /// La carpeta de verdad, de la que ha salido.
    pub proyecto: PathBuf,
    pub rama: String,
    /// El guardado con el que empezó: lo que ha cambiado se cuenta desde aquí.
    pub base: String,
    /// Las que empezaron a la vez llevan el mismo número.
    pub encargo: u64,
    /// Lo que se les pidió, en una línea.
    #[serde(default)]
    pub titulo: String,
    /// Para quién es: «Claude».
    pub de: String,
    #[serde(default)]
    pub ocupa: u64,
    /// Se apunta antes de hacerla. Si Lup se cierra a mitad, así se sabe que hay que deshacerla.
    #[serde(default)]
    pub a_medias: bool,
    /// Sus cambios ya están en la carpeta de verdad.
    #[serde(default)]
    pub llevada: Option<Llevada>,
    /// Los hilos que se fueron detrás de sus cambios: si se deshace, vuelven.
    #[serde(default)]
    pub hilos: Vec<u64>,
    /// Lo que no se dejaba leer al hacerla: no va en ella.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sin_leer: Vec<String>,
    /// Lo que va en ella aunque git no lo siga.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vienen: Vec<String>,
    /// Donde la IA abre lo que prueba, para no chocar con otra copia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub puerto: Option<u16>,
}

impl Copia {
    /// «claude-3».
    pub fn nombre(&self) -> &str {
        self.marca().map_or(&self.rama, |marca| &self.rama[marca.len() + 1..])
    }

    /// La de su rama. Si no lleva ninguna, no la ha hecho Lup.
    fn marca(&self) -> Option<&'static str> {
        MARCAS.into_iter().find(|marca| self.rama.strip_prefix(marca).is_some_and(|resto| resto.starts_with('/')))
    }

    /// Donde trabaja la IA: lo mismo que el proyecto, dentro de la copia.
    pub fn carpeta(&self) -> PathBuf {
        dentro(&self.raiz, &self.prefijo)
    }
}

/// Una ruta de git, con «/», desde una carpeta de Windows.
fn dentro(raiz: &Path, ruta: &str) -> PathBuf {
    ruta.split('/').filter(|trozo| !trozo.is_empty()).fold(raiz.to_path_buf(), |hasta, trozo| hasta.join(trozo))
}

/// Dónde van todas: en este ordenador y no con lo demás de Lup, que Windows puede llevarse a otros.
pub fn sitio() -> PathBuf {
    sitio_de(MARCA)
}

/// Las de antes no se mueven: git las tiene apuntadas donde están.
fn sitio_de(marca: &str) -> PathBuf {
    if let Some(de_prueba) = std::env::var_os("LUP_DATOS") {
        return PathBuf::from(de_prueba).join("copias");
    }
    sitio_en(&std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from), marca)
}

fn sitio_en(base: &Path, marca: &str) -> PathBuf {
    base.join(if marca == DE_ANTES { "Llop" } else { crate::edicion::carpeta() }).join("copias")
}

// ---------------------------------------------------------------------------------------------
// Hablar con git

/// Un repositorio, con su índice de siempre o con otro aparte para no tocar el suyo.
#[derive(Clone, Copy)]
struct Git<'a> {
    carpeta: &'a Path,
    indice: Option<&'a Path>,
}

impl<'a> Git<'a> {
    fn en(carpeta: &'a Path) -> Self {
        Self { carpeta, indice: None }
    }

    fn con(self, indice: &'a Indice) -> Self {
        Self { indice: Some(&indice.0), ..self }
    }

    fn orden(&self, argumentos: &[&str]) -> Command {
        let mut orden = repo::orden(self.carpeta, argumentos);
        for ajena in ["DIR", "WORK_TREE", "COMMON_DIR", "OBJECT_DIRECTORY", "INDEX_FILE", "PREFIX"] {
            orden.env_remove(format!("GIT_{ajena}"));
        }
        if let Some(indice) = self.indice {
            orden.env("GIT_INDEX_FILE", indice);
        }
        // Lo que guarda Lup por su cuenta no va a nombre de nadie.
        for quien in ["GIT_AUTHOR", "GIT_COMMITTER"] {
            orden.env(format!("{quien}_NAME"), "Lup").env(format!("{quien}_EMAIL"), "lup@localhost");
        }
        orden
    }

    /// Lo que contesta, tal cual.
    fn bruto(&self, argumentos: &[&str], entrada: &[u8]) -> anyhow::Result<Vec<u8>> {
        repo::bien(repo::lanza(&mut self.orden(argumentos), entrada)?)
    }

    fn texto(&self, argumentos: &[&str]) -> anyhow::Result<String> {
        Ok(String::from_utf8_lossy(&self.bruto(argumentos, b"")?).trim_end().to_string())
    }

    /// Lo que contesta con «-z», en trozos.
    fn trozos(&self, argumentos: &[&str]) -> anyhow::Result<Vec<String>> {
        Ok(en_trozos(&self.bruto(argumentos, b"")?))
    }

    /// Una orden sobre unas rutas, que van por la entrada: así caben cientos.
    fn sobre(&self, argumentos: &[&str], rutas: &[String]) -> anyhow::Result<()> {
        if !rutas.is_empty() {
            let argumentos = [argumentos, &["--pathspec-from-file=-", "--pathspec-file-nul"]].concat();
            self.bruto(&argumentos, rutas.join("\0").as_bytes())?;
        }
        Ok(())
    }
}

fn en_trozos(bruto: &[u8]) -> Vec<String> {
    let trozos = bruto.split(|letra| *letra == 0).filter(|trozo| !trozo.is_empty());
    trozos.map(|trozo| String::from_utf8_lossy(trozo).into_owned()).collect()
}

/// El índice de un repositorio copiado aparte, de usar y tirar: con él se mira y se guarda sin tocar el suyo.
pub struct Indice(PathBuf);

impl Indice {
    pub fn del_repositorio(raiz: &Path) -> anyhow::Result<Self> {
        Self::de(Git::en(raiz))
    }

    pub fn ruta(&self) -> &Path {
        &self.0
    }

    fn de(git: Git) -> anyhow::Result<Self> {
        static CUAL: AtomicU64 = AtomicU64::new(0);
        let cual = CUAL.fetch_add(1, Ordering::Relaxed);
        let aparte = Self(std::env::temp_dir().join(format!("lup-indice-{}-{cual}", std::process::id())));
        let suyo = PathBuf::from(git.texto(&["rev-parse", "--path-format=absolute", "--git-path", "index"])?);
        // En un repositorio recién hecho todavía no hay.
        if suyo.exists() {
            insiste(5, || fs::copy(&suyo, &aparte.0)).context(t!("No se ha podido leer el índice de git"))?;
        }
        Ok(aparte)
    }
}

impl Drop for Indice {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
    }
}

/// Dónde está cada cosa de un repositorio.
struct Sitios {
    raiz: PathBuf,
    prefijo: String,
    carpeta_git: PathBuf,
}

fn sitios(proyecto: &Path) -> anyhow::Result<Sitios> {
    let dicho = Git::en(proyecto).texto(&["rev-parse", "--show-toplevel", "--absolute-git-dir", "--show-prefix"])?;
    let mut lineas = dicho.lines();
    let mut siguiente = || lineas.next().unwrap_or_default();
    let [raiz, carpeta_git] = [siguiente(), siguiente()].map(PathBuf::from);
    Ok(Sitios { raiz, carpeta_git, prefijo: siguiente().to_string() })
}

// ---------------------------------------------------------------------------------------------
// Cómo está una carpeta ahora mismo

#[derive(Debug, Clone, PartialEq)]
struct Instantanea {
    guardado: String,
    arbol: String,
    /// Las carpetas con su propio git, que no van dentro. Acabadas en «/».
    aparte: Vec<String>,
    /// Los que no se han podido leer: están como los tenía git o, si no los tenía, no van.
    sin_leer: Vec<String>,
}

/// Guarda cómo está la carpeta, con lo nuevo y lo que falta, sin que se note: ni el índice ni las ramas se enteran. De
/// lo que lleven los `conocidos` se mira también lo que git ya no siga.
fn instantanea(raiz: &Path, conocidos: &[String], dice: &str) -> anyhow::Result<Instantanea> {
    instantanea_sin(&[], raiz, conocidos, dice)
}

/// Lo mismo, dejando esas rutas como las tuviera git.
fn instantanea_sin(
    fuera: &[String],
    raiz: &Path,
    conocidos: &[String],
    dice: &str,
) -> anyhow::Result<Instantanea> {
    // Mientras se mira, otro programa puede crear y borrar archivos de paso.
    insiste_con(3, || {
        let indice = Indice::de(Git::en(raiz))?;
        let git = Git::en(raiz).con(&indice);
        sin_marcas(git)?;
        let aparte = con_su_git(&git.trozos(&NUEVOS)?);
        let menos = aparte.iter().chain(fuera).map(|ruta| format!(":(top,literal,exclude){ruta}"));
        let todo: Vec<String> = std::iter::once(":(top)".to_string()).chain(menos).collect();
        let sin_leer = leer::pon_todo(git, &todo, conocidos)?;
        let arbol = git.texto(&["write-tree"])?;
        let ultimo = git.texto(&["rev-parse", "--quiet", "--verify", "HEAD^{commit}"]).ok();
        let guardado = guarda(git, &arbol, ultimo.as_slice(), dice)?;
        Ok(Instantanea { guardado, arbol, aparte, sin_leer })
    })
}

const NUEVOS: [&str; 4] = ["ls-files", "--others", "--exclude-standard", "-z"];
const IGNORADOS: [&str; 6] = ["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"];

/// A git se le puede pedir que no mire si un archivo cambia. Aquí hay que mirarlos todos: lo que no se vea se podría
/// pisar luego. Se quita solo en el índice de usar y tirar.
fn sin_marcas(git: Git) -> anyhow::Result<()> {
    let todos = git.trozos(&["ls-files", "-v", "-z"])?;
    // «H» es uno normal; en minúscula, uno que no se mira; «S», uno que se deja fuera, esté o no en el disco.
    let marcados: Vec<&str> = todos
        .iter()
        .filter(|linea| linea.starts_with('S') || linea.starts_with(|marca: char| marca.is_ascii_lowercase()))
        .filter_map(|linea| linea.get(2..))
        .filter(|ruta| dentro(git.carpeta, ruta).symlink_metadata().is_ok())
        .collect();
    if !marcados.is_empty() {
        for marca in ["--no-assume-unchanged", "--no-skip-worktree"] {
            git.bruto(&["update-index", marca, "-z", "--stdin"], marcados.join("\0").as_bytes())?;
        }
    }
    Ok(())
}

/// Git no entra en ellas: las da enteras, acabadas en «/».
fn con_su_git(nuevos: &[String]) -> Vec<String> {
    nuevos.iter().filter(|ruta| ruta.ends_with('/')).cloned().collect()
}

fn insiste_con<T>(veces: usize, mut prueba: impl FnMut() -> anyhow::Result<T>) -> anyhow::Result<T> {
    for _ in 1..veces {
        if let Ok(bien) = prueba() {
            return Ok(bien);
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    prueba()
}

fn guarda(git: Git, arbol: &str, detras_de: &[String], dice: &str) -> anyhow::Result<String> {
    let mut orden = vec!["commit-tree", arbol, "-m", dice];
    detras_de.iter().for_each(|padre| orden.extend(["-p", padre.as_str()]));
    git.texto(&orden)
}

/// Un archivo guardado: de qué clase es y qué lleva, con el número de git.
#[derive(Debug, Clone, PartialEq)]
struct Hoja {
    modo: String,
    lleva: String,
}

impl Hoja {
    fn es_otro_git(&self) -> bool {
        self.modo == "160000"
    }

    fn es_archivo(&self) -> bool {
        self.modo.starts_with("100")
    }
}

fn hojas(git: Git, arbol: &str) -> anyhow::Result<HashMap<String, Hoja>> {
    let lineas = git.trozos(&["ls-tree", "-r", "-z", "--full-tree", arbol])?;
    Ok(lineas
        .iter()
        .filter_map(|linea| {
            // «100644 blob 0ff3bbb<tabulador>ruta»
            let (ficha, ruta) = linea.split_once('\t')?;
            let mut ficha = ficha.split(' ');
            let (modo, lleva) = (ficha.next()?.to_string(), ficha.nth(1)?.to_string());
            Some((ruta.to_string(), Hoja { modo, lleva }))
        })
        .collect())
}

// ---------------------------------------------------------------------------------------------
// Si se puede

/// Lo que hay que saber antes de hacer copias de una carpeta.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cabida {
    /// Lo que ocupa cada una.
    pub ocupa: u64,
    pub libre: u64,
    /// Lo que está en la carpeta y no va en la copia, porque git no lo sigue: lo que más se echa en falta, delante.
    pub sin: Vec<String>,
    /// Lo que git no sigue y va de todos modos, porque el proyecto lo tiene apuntado.
    pub vienen: Vec<String>,
    /// Los archivos de claves que irían si la persona quiere.
    pub claves: Vec<String>,
}

/// Lo que se deja siempre sin tocar en el disco.
const DE_RESERVA: u64 = 1_000_000_000;

impl Cabida {
    pub fn caben(&self, cuantas: usize) -> bool {
        self.ocupa * cuantas as u64 + DE_RESERVA <= self.libre
    }

    /// Si caben sin llevarse más de la mitad de lo que queda libre: si no, no se ponen sin que alguien lo pida.
    pub fn holgadas(&self, cuantas: usize) -> bool {
        self.caben(cuantas) && self.ocupa * cuantas as u64 <= self.libre / 2
    }
}

/// Mira si de esa carpeta se pueden hacer copias. Si no, por qué, para poner detrás de «porque».
pub fn se_puede(proyecto: &Path) -> Result<Cabida, String> {
    mira_si_se_puede(proyecto, &sitio())
}

fn mira_si_se_puede(proyecto: &Path, sitio: &Path) -> Result<Cabida, String> {
    let no_contesta = |error: anyhow::Error| {
        let dicho = error.to_string();
        if dicho.contains("not a git repository") { di(SIN_GIT).into() } else { t!("git no ha contestado: {dicho}") }
    };
    let foto = repo::mira(proyecto).map_err(no_contesta)?;
    if foto.traba.is_some() {
        return Err(t!("en esta git se ha quedado a medias de juntar cambios").into());
    }
    // Se está esperando a esto para empezar: las tres a la vez.
    let git = Git::en(&foto.raiz);
    let [seguidos, nuevos, ignorados] = std::thread::scope(|hilos| {
        let pide = |orden: &'static [&'static str]| hilos.spawn(move || git.trozos(orden));
        let pedidas = [pide(&["ls-files", "--stage", "-z"]), pide(&NUEVOS), pide(&IGNORADOS)];
        pedidas.map(|una| una.join().unwrap_or_else(|_| Err(anyhow::anyhow!(t!("se ha parado")))))
    });
    let seguidos = seguidos.map_err(no_contesta)?;
    let ruta = |linea: &str| linea.split_once('\t').map(|(_, ruta)| ruta.to_string());
    if let Some(otro) = seguidos.iter().find(|linea| linea.starts_with("160000")).and_then(|linea| ruta(linea)) {
        return Err(t!("lleva dentro otro proyecto de git, «{otro}», que en la copia iría vacío"));
    }
    let nuevos = nuevos.map_err(no_contesta)?;
    let sueltos = nuevos.iter().filter(|ruta| !ruta.ends_with('/')).cloned();
    let archivos: HashSet<String> = seguidos.iter().filter_map(|linea| ruta(linea)).chain(sueltos).collect();
    if !foto.prefijo.is_empty() && !archivos.iter().any(|ruta| ruta.starts_with(&foto.prefijo)) {
        return Err(t!("git no sigue nada de lo que hay en esta").into());
    }
    let mut ignorados = ignorados.map_err(no_contesta)?;
    let mut vienen = equipaje::apuntado(git).map_err(no_contesta)?;
    vienen.retain(|ruta| !archivos.contains(ruta));
    // De una carpeta entera que git no sigue solo dice el nombre: si va algo de ella, ya no falta.
    ignorados.retain(|ruta| !vienen.iter().any(|va| va == ruta || (ruta.ends_with('/') && va.starts_with(ruta))));
    Ok(Cabida {
        ocupa: archivos.iter().chain(&vienen).filter_map(|ruta| Some(dentro(&foto.raiz, ruta).symlink_metadata().ok()?.len())).sum(),
        libre: sistema::libre(sitio).unwrap_or(u64::MAX),
        claves: equipaje::claves(&foto.raiz, &ignorados),
        sin: lo_que_falta(con_su_git(&nuevos).into_iter().chain(ignorados)),
        vienen,
    })
}

const SIN_GIT: &str = "esta carpeta no usa git";

/// De todo lo que git no sigue, cada nombre una vez, y delante las claves y lo que hay que instalar.
fn lo_que_falta(rutas: impl Iterator<Item = String>) -> Vec<String> {
    let mut vistos = HashSet::new();
    let mut nombres: Vec<String> = rutas
        .filter_map(|ruta| Some(ruta.trim_end_matches('/').rsplit('/').next()?.to_string()))
        .filter(|nombre| vistos.insert(nombre.clone()))
        .collect();
    nombres.sort_by_key(|nombre| match nombre.as_str() {
        clave if clave.starts_with(".env") => 0,
        "node_modules" | ".venv" | "venv" | "target" => 1,
        _ => 2,
    });
    nombres
}

// ---------------------------------------------------------------------------------------------
// Hacerlas

/// Decide cómo serán las copias de un encargo, todas con el mismo comienzo. Aún no se crea ninguna: primero se
/// apuntan (`Copias::apunta`) y luego se hacen (`haz`).
pub fn prepara(
    proyecto: &Path,
    para: &[&str],
    titulo: &str,
    encargo: u64,
    con_claves: bool,
) -> anyhow::Result<Vec<Copia>> {
    prepara_en(&sitio(), proyecto, para, titulo, encargo, con_claves)
}

fn prepara_en(
    sitio: &Path,
    proyecto: &Path,
    para: &[&str],
    titulo: &str,
    encargo: u64,
    con_claves: bool,
) -> anyhow::Result<Vec<Copia>> {
    let cabida = mira_si_se_puede(proyecto, sitio).map_err(|porque| anyhow::anyhow!(t!("No se puede, porque {porque}.")))?;
    anyhow::ensure!(cabida.caben(para.len()), t!("No caben en el disco: libera espacio o trabaja en la misma carpeta."));
    let mut vienen = cabida.vienen;
    vienen.extend(cabida.claves.into_iter().filter(|_| con_claves));
    let Sitios { raiz, prefijo, .. } = sitios(proyecto)?;
    let git = Git::en(&raiz);
    let ahora = instantanea(&raiz, &[], t!("Como estaba la carpeta al hacer la copia"))?;
    let lleva = hojas(git, &ahora.arbol)?;

    let suyas = sitio.join(nombre_de(proyecto));
    let libre = |nombre: &str| {
        // En las listas van por el nombre corto: tampoco vale el de una de antes.
        let no_esta = |marca: &str| {
            git.texto(&["show-ref", "--verify", "--quiet", &format!("refs/heads/{marca}/{nombre}")]).is_err()
        };
        !suyas.join(nombre).exists() && MARCAS.into_iter().all(no_esta)
    };
    let nombres = |n: usize| para.iter().enumerate().map(move |(en, de)| {
        // La misma IA puede ir dos veces con el mismo modelo.
        let otra = para[..en].iter().filter(|otra| corto(otra) == corto(de)).count();
        if otra > 0 { format!("{}-{n}-{}", corto(de), otra + 1) } else { format!("{}-{n}", corto(de)) }
    });
    let numero = (1..).find(|n| nombres(*n).all(|nombre| libre(&nombre))).unwrap_or(1);

    let copias: Vec<Copia> = para
        .iter()
        .zip(nombres(numero))
        .map(|(de, nombre)| Copia {
            raiz: suyas.join(&nombre),
            prefijo: prefijo.clone(),
            proyecto: proyecto.to_path_buf(),
            rama: format!("{MARCA}/{nombre}"),
            base: ahora.guardado.clone(),
            encargo,
            titulo: titulo.to_string(),
            de: de.to_string(),
            ocupa: cabida.ocupa,
            a_medias: true,
            llevada: None,
            hilos: vec![],
            sin_leer: ahora.sin_leer.clone(),
            vienen: vienen.clone(),
            puerto: None,
        })
        .collect();
    let largas = valen_las_largas(git);
    if let Some(ruta) = lleva.keys().chain(&vienen).find(|ruta| !largas && copias.iter().any(|copia| no_cabe(&copia.raiz, ruta))) {
        anyhow::bail!(t!("En la copia, la ruta de «{ruta}» sería demasiado larga para Windows."));
    }
    Ok(copias)
}

/// «Claude con Haiku 5.5» → «claude-con-haiku-5-5»: vale de carpeta y de rama, y deja sitio a las rutas.
fn corto(de: &str) -> String {
    const LETRAS: usize = 32;
    let letras = de.to_lowercase().chars().map(|letra| if letra.is_alphanumeric() { letra } else { '-' }).collect::<String>();
    let corto: String = letras.split('-').filter(|parte| !parte.is_empty()).collect::<Vec<_>>().join("-").chars().take(LETRAS).collect();
    corto.trim_end_matches('-').to_string()
}

/// Si la persona le ha dicho a su git que las admita. Aquí se le dice siempre, pero en la copia también usará git la
/// IA: si el suyo no las ve, las daría por borradas.
fn valen_las_largas(git: Git) -> bool {
    let pregunta = ["config", "--show-scope", "--type=bool", "--get-all", "core.longpaths"];
    let dicho = git.texto(&pregunta).unwrap_or_default();
    dicho.lines().rfind(|linea| !linea.starts_with("command")).is_some_and(|linea| linea.ends_with("true"))
}

/// Windows no deja que una ruta pase de 259 letras, ni la de una carpeta de 247.
fn no_cabe(raiz: &Path, ruta: &str) -> bool {
    let largo = |ruta: &str| raiz.to_string_lossy().encode_utf16().count() + 1 + ruta.encode_utf16().count();
    largo(ruta) > 259 || ruta.rsplit_once('/').is_some_and(|(carpeta, _)| largo(carpeta) > 247)
}

/// Hace las copias, una detrás de otra. Si una falla no queda ninguna.
pub fn haz(copias: &[Copia], empieza: impl Fn(usize)) -> anyhow::Result<()> {
    for (n, copia) in copias.iter().enumerate() {
        empieza(n);
        if let Err(error) = haz_una(copia) {
            let queda = copias[..=n].iter().filter_map(|copia| Some(deshaz(copia).err()?.to_string()));
            let queda: Vec<String> = queda.collect();
            let y_ademas = if queda.is_empty() { String::new() } else { t!(" Además: {}", queda.join(" ")) };
            return Err(anyhow::anyhow!(t!("No se ha podido hacer la copia para {}: {error}{y_ademas}", copia.de)));
        }
    }
    Ok(())
}

fn haz_una(copia: &Copia) -> anyhow::Result<()> {
    fs::create_dir_all(copia.raiz.parent().context(t!("La copia no tiene dónde ir"))?)?;
    anyhow::ensure!(!copia.raiz.exists(), t!("Ya hay una carpeta con ese nombre: {}", copia.raiz.display()));
    // Los ganchos del proyecto podrían tocar cualquier cosa: aquí no se les llama.
    let sin_ganchos = ["-c", "core.hooksPath=/dev/null", "-c", "checkout.workers=0"];
    let aqui = copia.raiz.to_string_lossy();
    let crea = ["worktree", "add", "--quiet", "--no-track", "-b", &copia.rama, &aqui, &copia.base];
    let Sitios { raiz, .. } = sitios(&copia.proyecto)?;
    Git::en(&raiz).bruto(&[&sin_ganchos, &crea[..]].concat(), b"")?;
    iguala(&raiz, copia)?;
    equipaje::pon(&raiz, copia)?;
    // Git no crea carpetas vacías.
    fs::create_dir_all(copia.carpeta())?;
    Ok(())
}

/// Git puede haber cambiado los finales de línea al escribir los archivos. Los que no han quedado como en la carpeta de
/// verdad se copian de allí tal cual: si no, un guion que allí funciona, en la copia no.
fn iguala(de_verdad: &Path, copia: &Copia) -> anyhow::Result<()> {
    let git = Git::en(&copia.raiz);
    let archivos: Vec<String> =
        hojas(git, "HEAD")?.into_iter().filter(|(_, hoja)| hoja.es_archivo()).map(|(ruta, _)| ruta).collect();
    let trozo = archivos.len().div_ceil(4).max(1);
    let traidos: Vec<&str> = std::thread::scope(|hilos| {
        let trae = |ruta: &&str| trae(de_verdad, &copia.raiz, ruta);
        let tandas: Vec<_> = archivos
            .chunks(trozo)
            .map(|tanda| hilos.spawn(move || tanda.iter().map(String::as_str).filter(trae).collect::<Vec<_>>()))
            .collect();
        tandas.into_iter().flat_map(|tanda| tanda.join().unwrap_or_default()).collect()
    });
    if !traidos.is_empty() {
        // Para git, uno que pesa distinto ha cambiado, aunque diga lo mismo: hay que presentárselo otra vez.
        let presenta = ["-c", "core.safecrlf=false", "update-index", "-z", "--stdin"];
        git.bruto(&presenta, traidos.join("\0").as_bytes())?;
        // Lo que haya cambiado en la carpeta de verdad en este rato no cuenta: todas empiezan igual.
        let distintos = git.trozos(&["diff-index", "--name-only", "-z", "HEAD"])?;
        let distintos: Vec<String> = distintos.iter().map(|ruta| literal(ruta)).collect();
        git.sobre(&["checkout", "--quiet", "HEAD"], &distintos)?;
    }
    let igual = git.trozos(&["status", "--porcelain", "-z"])?.is_empty();
    anyhow::ensure!(igual, t!("La copia no ha quedado igual que la carpeta."));
    Ok(())
}

/// Trae un archivo si en la copia no pesa lo mismo. Si no se deja leer, se queda como lo ha puesto git.
fn trae(de_verdad: &Path, copia: &Path, ruta: &str) -> bool {
    if [de_verdad, copia].iter().any(|raiz| enlace_de_paso(raiz, ruta).is_some()) {
        return false;
    }
    let (suyo, mio) = (dentro(de_verdad, ruta), dentro(copia, ruta));
    let pesa = |ruta: &Path| ruta.symlink_metadata().ok().filter(|datos| datos.is_file()).map(|datos| datos.len());
    matches!((pesa(&suyo), pesa(&mio)), (Some(suyo), Some(mio)) if suyo != mio) && fs::copy(suyo, mio).is_ok()
}

/// Deshace una que no ha llegado a usarse: se ha quedado a mitad, o ha fallado la de al lado.
pub fn deshaz(copia: &Copia) -> anyhow::Result<()> {
    let Sitios { raiz, .. } = sitios(&copia.proyecto)?;
    let git = Git::en(&raiz);
    if es_de_git(git, copia)? {
        if copia.raiz.exists() {
            // Git puede entrar en un acceso a otra carpeta y borrar lo que hay al otro lado.
            quitar::suelta_los_accesos(&fs::canonicalize(&copia.raiz)?)
                .context(t!("En la copia hay un acceso a otra carpeta que no se deja quitar"))?;
        }
        git.bruto(&["worktree", "remove", "--force", &copia.raiz.to_string_lossy()], b"")?;
    }
    anyhow::ensure!(!copia.raiz.exists(), t!("Ha quedado una carpeta a medio hacer en {}.", copia.raiz.display()));
    quita_la_rama(git, copia, &copia.base)
}

/// Si git tiene esa carpeta apuntada como una copia de este proyecto, en su rama o donde la haya dejado la IA.
fn es_de_git(git: Git, copia: &Copia) -> anyhow::Result<bool> {
    let todas = git.trozos(&["worktree", "list", "--porcelain", "-z"])?;
    // La primera es siempre la carpeta de verdad.
    let copias = todas.iter().filter_map(|linea| linea.strip_prefix("worktree ")).skip(1);
    Ok(copias.map(Path::new).any(|ruta| la_misma(ruta, &copia.raiz)))
}

/// Solo si sigue donde se dice y nadie está en ella: si alguien ha guardado algo más, no se toca.
fn quita_la_rama(git: Git, copia: &Copia, donde: &str) -> anyhow::Result<()> {
    let rama = format!("refs/heads/{}", copia.rama);
    let puesta = git.trozos(&["worktree", "list", "--porcelain", "-z"])?.contains(&format!("branch {rama}"));
    let sigue = git.texto(&["rev-parse", "--quiet", "--verify", &rama]).is_ok_and(|ultimo| ultimo == donde);
    if sigue && !puesta {
        git.bruto(&["update-ref", "-d", &rama, donde], b"")?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Qué ha cambiado en una

/// Lo que ha cambiado en una copia desde que se hizo, esté guardado en git o no.
#[derive(Clone)]
pub struct Comparada {
    pub foto: Foto,
    /// Cuántas líneas pone y quita en cada archivo.
    pub cuentas: HashMap<String, (usize, usize)>,
    /// Los que no se dejan leer: no salen, ni se llevarían.
    pub sin_leer: Vec<String>,
    base: String,
    /// Con lo nuevo ya presentado: sin él, git no lo compara.
    indice: Arc<Indice>,
}

impl Comparada {
    pub fn total(&self) -> (usize, usize) {
        self.cuentas.values().fold((0, 0), |(pone, quita), (p, q)| (pone + p, quita + q))
    }

    pub fn parche(&self, tocado: &Tocado) -> anyhow::Result<Vec<u8>> {
        repo::parche_con(&self.foto.raiz, tocado, |orden, rutas| {
            let git = Git::en(&self.foto.raiz).con(&self.indice);
            git.bruto(&[orden, &[&self.base, "--"], rutas].concat(), b"")
        })
    }
}

/// Que siga ahí y siga siendo ella: sin su git, en esa carpeta contestaría el de más arriba.
fn comprueba(copia: &Copia) -> anyhow::Result<()> {
    anyhow::ensure!(copia.raiz.is_dir(), di(YA_NO_ESTA));
    let de_git = sitios(&copia.raiz).is_ok_and(|sitios| la_misma(&sitios.raiz, &copia.raiz));
    anyhow::ensure!(de_git, t!("Git ya no reconoce esta copia. Lo que tiene está en {}", copia.raiz.display()));
    Ok(())
}

/// Dos maneras de escribir la misma carpeta.
fn la_misma(una: &Path, otra: &Path) -> bool {
    let real = |ruta: &Path| fs::canonicalize(ruta).unwrap_or_else(|_| ruta.to_path_buf());
    real(una) == real(otra)
}

pub fn mira(copia: &Copia) -> anyhow::Result<Comparada> {
    comprueba(copia)?;
    let mut comparada = desde(&copia.raiz, &copia.base)?;
    (comparada.foto.prefijo, comparada.foto.rama) = (copia.prefijo.clone(), copia.rama.clone());
    Ok(comparada)
}

/// Lo que ha cambiado en un repositorio desde ese guardado hasta como está ahora en el disco.
pub fn desde(raiz: &Path, base: &str) -> anyhow::Result<Comparada> {
    // Una IA puede estar creando y borrando archivos mientras se mira.
    insiste_con(3, || {
        let indice = Indice::de(Git::en(raiz))?;
        let git = Git::en(raiz).con(&indice);
        let nuevos = git.trozos(&NUEVOS)?;
        let mut archivos: Vec<String> = nuevos.iter().filter(|ruta| !ruta.ends_with('/')).cloned().collect();
        archivos.extend(leer::ya_no_sigue(git, base)?);
        let mut sin_leer = leer::anuncia(git, &archivos)?;
        let compara = |menos: &[String]| {
            let menos: Vec<String> = menos.iter().map(|ruta| format!(":(top,literal,exclude){ruta}")).collect();
            let menos: Vec<&str> = menos.iter().map(String::as_str).collect();
            let orden = ["diff", "--raw", "--numstat", "-z", "--find-renames", "--no-ext-diff", base, "--"];
            git.trozos_y_huecos(&[&orden[..], &menos].concat())
        };
        let dicho = compara(&[]).or_else(|error| {
            let cogidos = leer::cogidos(git)?;
            anyhow::ensure!(!cogidos.is_empty(), error);
            sin_leer.extend(cogidos);
            compara(&sin_leer)
        })?;
        let (mut tocados, cuentas) = lee_la_comparacion(&dicho);
        let otros = con_su_git(&nuevos).into_iter().map(|ruta| Tocado { ruta, estado: Estado::Nuevo, antes: None });
        tocados.extend(otros);
        let foto = Foto { raiz: raiz.to_path_buf(), tocados, ..Foto::default() };
        Ok(Comparada { foto, cuentas, sin_leer, base: base.to_string(), indice: Arc::new(indice) })
    })
}

mod retrato;
pub use retrato::{Grande, Retrato, retrata};

pub const YA_NO_ESTA: &str = "Esta copia ya no está en el disco.";

impl Git<'_> {
    /// Como `trozos`, con los vacíos en su sitio: en una lista de cambios quieren decir algo.
    fn trozos_y_huecos(&self, argumentos: &[&str]) -> anyhow::Result<Vec<String>> {
        let bruto = self.bruto(argumentos, b"")?;
        Ok(String::from_utf8_lossy(&bruto).split('\0').map(String::from).collect())
    }
}

/// Primero van los archivos («:100644 100644 0ff3bbb 0000000 M», ruta) y después sus líneas («3 1 ruta», con
/// tabuladores). De un cambio de nombre llegan las dos rutas aparte, la de antes delante.
fn lee_la_comparacion(trozos: &[String]) -> (Vec<Tocado>, HashMap<String, (usize, usize)>) {
    let (mut tocados, mut cuentas) = (vec![], HashMap::new());
    let mut trozos = trozos.iter();
    while let Some(trozo) = trozos.next() {
        if let Some(ficha) = trozo.strip_prefix(':') {
            let letra = ficha.rsplit(' ').next().and_then(|marca| marca.chars().next());
            let Some(primera) = trozos.next().cloned() else { break };
            let (ruta, antes) = match letra {
                Some('R') => (trozos.next().cloned().unwrap_or_default(), Some(primera)),
                Some('C') => (trozos.next().cloned().unwrap_or_default(), None),
                _ => (primera, None),
            };
            let estado = match letra {
                Some('A' | 'C') => Estado::Nuevo,
                Some('D') => Estado::Borrado,
                Some('R') => Estado::Movido,
                Some('U') => Estado::Choca,
                _ => Estado::Cambiado,
            };
            // Un choque sale además como un cambio.
            if !tocados.iter().any(|otro: &Tocado| otro.ruta == ruta) {
                tocados.push(Tocado { ruta, estado, antes });
            }
            continue;
        }
        let mut partes = trozo.splitn(3, '\t');
        let (Some(pone), Some(quita), Some(ruta)) = (partes.next(), partes.next(), partes.next()) else { continue };
        let ruta = if ruta.is_empty() { trozos.nth(1).cloned().unwrap_or_default() } else { ruta.to_string() };
        // De lo que no es texto git no cuenta líneas: pone un guion.
        cuentas.insert(ruta, (pone.parse().unwrap_or(0), quita.parse().unwrap_or(0)));
    }
    (tocados, cuentas)
}

#[cfg(test)]
pub mod pruebas;
#[cfg(test)]
mod tropiezos;
