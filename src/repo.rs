// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que ha cambiado en el proyecto, preguntándoselo a git.
//!
//! Aquí no se descarta nada: quitar un trozo, que sí se puede deshacer, está en `cambios/quitar.rs`. Guardar («commit»)
//! solo pasa cuando la persona lo pide.

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::idioma::{di, t};
use crate::motor::orden_sin_ventana;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Nuevo,
    Cambiado,
    Borrado,
    Movido,
    Choca,
}

impl Estado {
    pub fn nombre(self) -> &'static str {
        match self {
            Estado::Nuevo => t!("Nuevo"),
            Estado::Cambiado => t!("Cambiado"),
            Estado::Borrado => t!("Borrado"),
            Estado::Movido => t!("Movido"),
            Estado::Choca => t!("Choca"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tocado {
    /// Desde la raíz del repositorio y con «/».
    pub ruta: String,
    pub estado: Estado,
    /// La ruta que tenía, si ha cambiado de nombre o de carpeta.
    pub antes: Option<String>,
}

impl Tocado {
    /// Por qué no se puede guardar desde aquí, si es que no se puede.
    pub fn pega(&self) -> Option<&'static str> {
        if self.estado == Estado::Choca {
            Some(t!("Aquí chocan dos cambios: hay que arreglarlo antes de guardar."))
        } else if self.ruta.ends_with('/') {
            // Git no entra en ella: la da entera, acabada en «/».
            Some(di(OTRO_GIT))
        } else {
            None
        }
    }

    /// Cómo se llamaba; con la ruta entera solo si también ha cambiado de carpeta.
    pub fn antes_en_corto(&self) -> Option<&str> {
        let antes = self.antes.as_deref()?;
        let nombre = |ruta: &str| ruta.rfind('/').map_or(0, |ix| ix + 1);
        let misma_carpeta = antes[..nombre(antes)] == self.ruta[..nombre(&self.ruta)];
        Some(if misma_carpeta { &antes[nombre(antes)..] } else { antes })
    }
}

/// Cuánto de lo que ha cambiado en un archivo está ya preparado para guardar, si hay algo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preparado {
    /// En el disco hay más.
    Parte,
    Todo,
}

const OTRO_GIT: &str = "Es una carpeta con su propio git: lo de dentro se guarda allí.";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Foto {
    /// La carpeta de arriba del repositorio: desde ella van las rutas y se dan las órdenes.
    pub raiz: PathBuf,
    /// Por dónde cae el proyecto dentro de ella, acabado en «/». Vacío si son la misma.
    pub prefijo: String,
    pub rama: String,
    pub tocados: Vec<Tocado>,
    /// De los que tienen algo preparado, cuánto.
    pub preparados: HashMap<String, Preparado>,
    /// Por qué ahora no se puede guardar, y qué hacer.
    pub traba: Option<String>,
}

impl Foto {
    /// Qué le ha pasado a un archivo del árbol o, si es una carpeta, a algo de lo que lleva dentro. El árbol
    /// cuenta desde el proyecto, y git, desde la raíz.
    pub fn marca(&self, ruta: &str, es_carpeta: bool) -> Option<Estado> {
        let es_este = |tocado: &&Tocado| {
            let resto = tocado.ruta.strip_prefix(self.prefijo.as_str()).and_then(|corta| corta.strip_prefix(ruta));
            resto.is_some_and(|resto| if es_carpeta { resto.starts_with('/') } else { resto.is_empty() })
        };
        self.tocados.iter().find(es_este).map(|tocado| tocado.estado)
    }
}

fn git(carpeta: &Path, argumentos: &[&str]) -> anyhow::Result<String> {
    git_con(carpeta, argumentos, "")
}

fn git_con(carpeta: &Path, argumentos: &[&str], entrada: &str) -> anyhow::Result<String> {
    Ok(String::from_utf8_lossy(&en_bruto(carpeta, argumentos, entrada.as_bytes())?).into_owned())
}

/// Lo que contesta git, letra por letra.
pub fn en_bruto(carpeta: &Path, argumentos: &[&str], entrada: &[u8]) -> anyhow::Result<Vec<u8>> {
    bien(lanza(&mut orden(carpeta, argumentos), entrada)?)
}

/// Una carpeta descargada puede traer en su `.git/config` un «vigía»: un programa que git lanza solo con mirar qué ha
/// cambiado. Lup mira sin que nadie se lo pida, así que bastaría con abrir la carpeta.
const SIN_VIGIA: [&str; 2] = ["-c", "core.fsmonitor=false"];

/// Lo mismo con los ganchos, que saltan hasta al apuntar una rama.
const SIN_GANCHOS: [&str; 2] = ["-c", "core.hooksPath=/dev/null"];

/// Lo que pide la persona con un botón: guardar, subir y traer. Ahí los ganchos del proyecto sí dicen lo suyo.
fn lo_pide_la_persona(argumentos: &[&str]) -> bool {
    argumentos.first().is_some_and(|orden| ["commit", "push", "merge"].contains(orden))
}

/// Una orden de git, preparada y sin lanzar.
pub fn orden(carpeta: &Path, argumentos: &[&str]) -> Command {
    let mut orden = orden_sin_ventana(Path::new("git"));
    // Con las rutas de más de 259 letras git no puede si no se le dice, y las trata como si no estuvieran.
    orden.args(["-c", "core.quotepath=false", "-c", "color.ui=false", "-c", "core.longpaths=true"]).args(SIN_VIGIA);
    if !lo_pide_la_persona(argumentos) {
        orden.args(SIN_GANCHOS);
    }
    orden
        .args(argumentos)
        .current_dir(carpeta)
        // Mirar no tiene que estorbar a una IA que esté usando git a la vez.
        .env("GIT_OPTIONAL_LOCKS", "0");
    orden
}

pub fn lanza(orden: &mut Command, entrada: &[u8]) -> std::io::Result<Output> {
    // Lo de arriba tapa el vigía y los ganchos, pero no los filtros de archivos, que saltan hasta al mirar qué ha
    // cambiado: de una carpeta de la que aún no se ha dicho nada, no se le pregunta ni a git.
    if let Some(carpeta) = orden.get_current_dir() {
        let con_ganchos = !orden.get_args().any(|una| una == SIN_GANCHOS[1]);
        crate::confianza::comprueba_git(carpeta, con_ganchos)?;
    }
    let mut hijo = orden
        .stdin(if entrada.is_empty() { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let suya = hijo.stdin.take();
    // A la vez que se lee lo que contesta: si no, con mucho que decirse, cada uno se queda esperando al otro.
    std::thread::scope(|a_la_vez| {
        if let Some(mut suya) = suya {
            // Si git acaba sin leerlo todo, lo que cuenta es lo que diga él.
            a_la_vez.spawn(move || suya.write_all(entrada).ok());
        }
        hijo.wait_with_output()
    })
}

/// Lo que ha contestado, tal cual (un archivo puede no ser texto), o por qué no ha podido.
pub fn bien(salida: Output) -> anyhow::Result<Vec<u8>> {
    if !salida.status.success() {
        // Algunas pegas las cuenta por la salida de siempre.
        let dicho = if salida.stderr.is_empty() { salida.stdout } else { salida.stderr };
        anyhow::bail!("{}", String::from_utf8_lossy(&dicho).trim());
    }
    Ok(salida.stdout)
}

/// Una orden de git sobre unos archivos; sin archivos, no hace nada. Las rutas van por la entrada: así caben
/// cientos y vale cualquier nombre.
fn git_sobre<'a>(raiz: &Path, orden: &[&str], rutas: impl Iterator<Item = &'a str>) -> anyhow::Result<()> {
    let entrada: String = rutas.map(|ruta| literal(ruta) + "\0").collect();
    if !entrada.is_empty() {
        git_con(raiz, &[orden, &["--pathspec-from-file=-", "--pathspec-file-nul"]].concat(), &entrada)?;
    }
    Ok(())
}

/// La ruta tal cual, sin que un «[» o un «*» quieran decir otra cosa. Se dice en cada una, y no con la opción
/// «--literal-pathspecs», porque esa les llega también a los ganchos del proyecto: dejarían de encontrar sus «*.rs».
pub fn literal(ruta: &str) -> String {
    format!(":(top,literal){ruta}")
}

/// La carpeta de arriba del repositorio, escrita igual que en `mira`.
pub fn raiz(proyecto: &Path) -> anyhow::Result<PathBuf> {
    let sitios = git(proyecto, &["rev-parse", "--show-toplevel", "--show-prefix"])?;
    let mut sitios = sitios.lines();
    Ok(raiz_de(proyecto, sitios.next().unwrap_or_default(), sitios.next().unwrap_or_default()))
}

/// Lo que ha cambiado en todo el repositorio, aunque el proyecto sea solo una de sus carpetas.
pub fn mira(proyecto: &Path) -> anyhow::Result<Foto> {
    let sitios = git(proyecto, &["rev-parse", "--show-toplevel", "--show-prefix", "--absolute-git-dir"])?;
    let mut sitios = sitios.lines();
    let mut siguiente = || sitios.next().unwrap_or_default();
    let (arriba, prefijo, carpeta_git) = (siguiente(), siguiente(), siguiente());
    let mut foto = lee_estado(&estado(proyecto, "--renames")?);
    let chocan = foto.tocados.iter().any(|tocado| tocado.estado == Estado::Choca);
    foto.raiz = raiz_de(proyecto, arriba, prefijo);
    foto.prefijo = prefijo.to_string();
    foto.traba = traba(proyecto, Path::new(carpeta_git), chocan);
    Ok(foto)
}

pub fn estado(carpeta: &Path, nombres: &str) -> anyhow::Result<String> {
    git(carpeta, &["status", "--porcelain=v1", "-z", "--branch", "--untracked-files=all", nombres])
}

/// La raíz, escrita igual que el proyecto si se puede: así un archivo es el mismo se abra desde el árbol o desde
/// los cambios. Con un acceso a otra carpeta por medio, no se puede, y vale lo que dice git.
fn raiz_de(proyecto: &Path, arriba: &str, prefijo: &str) -> PathBuf {
    let real = |ruta: &Path| std::fs::canonicalize(ruta).ok();
    proyecto
        .ancestors()
        .nth(prefijo.matches('/').count())
        .filter(|raiz| real(raiz).is_some_and(|raiz| Some(raiz) == real(Path::new(arriba))))
        .map_or_else(|| PathBuf::from(arriba), Path::to_path_buf)
}

/// Lo que git ha empezado y no ha terminado: qué estaba haciendo y con qué orden se sigue.
fn a_medias(raiz: &Path, carpeta_git: &Path) -> Option<(&'static str, &'static str)> {
    let hay = |nombre: &str| carpeta_git.join(nombre).exists();
    // Estas dos, según el repositorio, no son un archivo y hay que preguntárselas a git. Siempre van con un mensaje
    // preparado: si no lo hay, se ahorra la pregunta.
    let apunta = |nombre: &str| hay("MERGE_MSG") && git(raiz, &["rev-parse", "--quiet", "--verify", nombre]).is_ok();
    // De varios seguidos, los que faltan: quedan aunque el de ahora se haya guardado a mano.
    let faltan = std::fs::read_to_string(carpeta_git.join("sequencer/todo")).unwrap_or_default();
    if hay("rebase-apply/applying") {
        Some((t!("aplicar unos parches"), "am"))
    } else if hay("rebase-merge") || hay("rebase-apply") {
        Some((t!("recolocar los cambios de la rama"), "rebase"))
    } else if hay("MERGE_HEAD") {
        Some((t!("juntar dos ramas"), "merge"))
    } else if apunta("CHERRY_PICK_HEAD") || faltan.starts_with("pick") {
        Some((t!("traer un cambio de otra rama"), "cherry-pick"))
    } else if apunta("REVERT_HEAD") || faltan.starts_with("revert") {
        Some((t!("deshacer un cambio"), "revert"))
    } else {
        None
    }
}

/// Con algo a medias, guardar unos pocos archivos falla o, peor, da por terminado lo que no lo estaba.
fn traba(raiz: &Path, carpeta_git: &Path, chocan: bool) -> Option<String> {
    let y_luego = t!("en un terminal, o pídeselo a una IA. Luego podrás guardar aquí.");
    match a_medias(raiz, carpeta_git) {
        Some((que, orden)) if chocan => Some(t!(
            "Git se ha quedado a medias de {que}, porque hay archivos que chocan. Arréglalos, dilo con «git add» y \
             sigue con «git {orden} --continue» {y_luego}"
        )),
        Some((que, orden)) => {
            Some(t!("Git se ha quedado a medias de {que}. Termínalo con «git {orden} --continue» {y_luego}"))
        }
        None if chocan => Some(t!(
            "Hay archivos que chocan: dos cambios distintos en el mismo sitio. Arréglalos y dilo con «git add» \
             {y_luego}"
        )),
        None => None,
    }
}

/// Un renglón de «git status»: dos letras (lo preparado para guardar, y lo que además ha cambiado en el disco), la
/// ruta y, si ha cambiado de nombre, la de antes.
pub struct Renglon<'a> {
    pub marca: &'a str,
    pub ruta: &'a str,
    antes: Option<&'a str>,
}

fn renglones(texto: &str) -> impl Iterator<Item = Renglon<'_>> {
    let mut partes = texto.split('\0');
    std::iter::from_fn(move || {
        let (marca, ruta) = partes
            .by_ref()
            .filter_map(|parte| Some((parte.get(..2)?, parte.get(3..)?)))
            .find(|(marca, _)| *marca != "##")?;
        // Con «-z», el nombre de antes viene aparte, detrás.
        let antes = if marca.contains(['R', 'C']) { partes.next() } else { None };
        Some(Renglon { marca, ruta, antes })
    })
}

fn lee_estado(texto: &str) -> Foto {
    // La rama va en el primer renglón.
    let rama = texto.split('\0').next().and_then(|primero| primero.strip_prefix("## ")).unwrap_or_default();
    let rama = rama.strip_prefix("No commits yet on ").unwrap_or(rama);
    let mut foto = Foto { rama: rama.split("...").next().unwrap_or_default().to_string(), ..Foto::default() };
    let mut fuera_de_git = HashSet::new();
    for Renglon { marca, ruta, antes } in renglones(texto) {
        let estado = match marca {
            // Quitado de git sin borrarlo de la carpeta: ya ha salido como borrado.
            "??" if fuera_de_git.contains(ruta) => continue,
            "??" => Estado::Nuevo,
            "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU" => Estado::Choca,
            m if m.contains('D') => Estado::Borrado,
            m if m.contains('R') => Estado::Movido,
            // Una copia es un archivo nuevo: el otro sigue donde estaba.
            m if m.contains(['A', 'C']) => Estado::Nuevo,
            _ => Estado::Cambiado,
        };
        if marca.starts_with('D') {
            fuera_de_git.insert(ruta);
        }
        // La primera letra es lo preparado, y la segunda, lo que además hay en el disco.
        let preparado = match marca.as_bytes() {
            _ if estado == Estado::Choca => None,
            [b' ' | b'?', _] => None,
            [_, b' '] => Some(Preparado::Todo),
            [_, b'D'] => None,
            _ => Some(Preparado::Parte),
        };
        foto.preparados.extend(preparado.map(|cuanto| (ruta.to_string(), cuanto)));
        let antes = antes.filter(|_| marca.contains('R')).map(String::from);
        foto.tocados.push(Tocado { ruta: ruta.to_string(), estado, antes });
    }
    foto
}

const DEMASIADO: u64 = 2 * 1024 * 1024;
const NO_ES_TEXTO: &str = "No es un archivo de texto.";

/// El parche de un archivo contra lo último guardado, desde su primer trozo. Tal cual, porque con él se quitan y se
/// preparan trozos.
pub fn parche(raiz: &Path, tocado: &Tocado) -> anyhow::Result<Vec<u8>> {
    parche_con(raiz, tocado, |orden, rutas| {
        let compara = |con: &[&str]| en_bruto(raiz, &[orden, con, &["--"], rutas].concat(), b"");
        // En un proyecto sin nada guardado todavía no existe «HEAD».
        compara(&["HEAD"]).or_else(|_| compara(&[]))
    })
}

/// Lo mismo contra otro punto: `compara` recibe la orden y las rutas, y dice contra qué.
pub fn parche_con(
    raiz: &Path,
    tocado: &Tocado,
    compara: impl Fn(&[&str], &[&str]) -> anyhow::Result<Vec<u8>>,
) -> anyhow::Result<Vec<u8>> {
    if tocado.estado == Estado::Nuevo {
        let ruta = raiz.join(&tocado.ruta);
        let datos = std::fs::metadata(&ruta)?;
        anyhow::ensure!(!datos.is_dir(), di(OTRO_GIT));
        anyhow::ensure!(datos.len() <= DEMASIADO, t!("Es demasiado grande para enseñarlo aquí."));
        let bruto = std::fs::read(ruta)?;
        anyhow::ensure!(std::str::from_utf8(&bruto).is_ok() && !bruto.contains(&0), di(NO_ES_TEXTO));
        anyhow::ensure!(!bruto.is_empty(), t!("Está vacío."));
        let lineas: Vec<&[u8]> = bruto.split_inclusive(|letra| *letra == b'\n').collect();
        let mut parche = format!("@@ -0,0 +1,{} @@\n", lineas.len()).into_bytes();
        for linea in lineas {
            parche.push(b'+');
            parche.extend_from_slice(linea);
        }
        if !bruto.ends_with(b"\n") {
            parche.extend_from_slice(b"\n\\ No newline at end of file\n");
        }
        return Ok(parche);
    }
    // De un cambio de nombre hacen falta las dos rutas, y que git las empareje aunque ya se parezcan poco.
    let orden = ["diff", "--no-ext-diff", "--no-textconv", "-U3", "--find-renames=1%"].as_slice();
    let rutas: Vec<String> = tocado.antes.iter().chain([&tocado.ruta]).map(|ruta| literal(ruta)).collect();
    let rutas: Vec<&str> = rutas.iter().map(String::as_str).collect();
    let mut texto = compara(orden, &rutas)?;
    let hay = |que: &[u8]| texto.windows(que.len()).position(|trozo| trozo == que);
    // Las cabeceras («index 0ff3bbb», «rename from…») no le dicen nada a nadie.
    match hay(b"\n@@ ") {
        Some(ix) => Ok(texto.split_off(ix + 1)),
        None if hay(b"\nBinary files ").is_some() => anyhow::bail!(di(NO_ES_TEXTO)),
        None => anyhow::bail!(match tocado.estado {
            Estado::Movido => t!("Solo cambia de nombre o de carpeta: por dentro es igual."),
            Estado::Borrado => t!("Estaba vacío."),
            Estado::Choca => t!("En una parte se ha borrado o movido, y en la otra ha cambiado: hay que elegir."),
            _ => t!("Solo cambian los finales de línea o los permisos."),
        }),
    }
}

/// Lo que se va a guardar, según lo que dice git ahora mismo.
pub struct Elegido<'a> {
    pub mios: Vec<Renglon<'a>>,
    pub ajenos: Vec<Renglon<'a>>,
    /// Las rutas de lo que se guarda y sigue estando; las que se van no salen aquí.
    pub llegan: HashSet<&'a str>,
}

/// Que se pueda guardar, y que lo elegido siga siendo lo que hay. `texto` es lo que dice `estado` sin emparejar nombres.
pub fn separa<'a>(
    raiz: &Path,
    elegidos: &'a [Tocado],
    mensaje: &str,
    texto: &'a str,
) -> anyhow::Result<Elegido<'a>> {
    anyhow::ensure!(!mensaje.trim().is_empty(), t!("Falta decir qué has cambiado."));
    anyhow::ensure!(!elegidos.is_empty(), t!("No hay ningún archivo elegido."));
    if let Some(traba) = mira(raiz)?.traba {
        anyhow::bail!(traba);
    }
    if let Some(pega) = elegidos.iter().find_map(Tocado::pega) {
        anyhow::bail!(pega);
    }

    // Un cambio de nombre son dos rutas: una que llega y otra que se va.
    let (borrados, vivos): (Vec<&Tocado>, Vec<&Tocado>) = elegidos.iter().partition(|t| t.estado == Estado::Borrado);
    let llegan: HashSet<&str> = vivos.iter().map(|t| t.ruta.as_str()).collect();
    let de_antes = elegidos.iter().filter_map(|t| t.antes.as_deref());
    let se_van: HashSet<&str> = borrados.iter().map(|t| t.ruta.as_str()).chain(de_antes).collect();

    // Desde que se pintó la lista, una IA puede haber guardado, borrado o vuelto a crear algo: se guardaría otra cosa
    // que la que se ha elegido.
    let (mios, ajenos): (Vec<Renglon>, Vec<Renglon>) = renglones(texto).partition(|r| {
        if r.marca.contains('D') { se_van.contains(r.ruta) } else { llegan.contains(r.ruta) }
    });
    anyhow::ensure!(
        mios.len() == llegan.len() + se_van.len(),
        t!("La lista ha cambiado mientras tanto: puede que una IA haya guardado o borrado algo. Repásala y vuelve a \
         guardar."
    ));
    // «AD» es lo que se preparó y se borró después.
    anyhow::ensure!(
        mios.iter().any(|r| r.marca != "AD"),
        t!("No hay nada que guardar: se borró sin haberlo guardado nunca."
    ));
    Ok(Elegido { mios, ajenos, llegan })
}

/// Guarda solo los archivos elegidos, enteros y con su mensaje. No sube nada a ningún sitio.
pub fn guarda(raiz: &Path, elegidos: &[Tocado], mensaje: &str) -> anyhow::Result<()> {
    let texto = estado(raiz, "--no-renames")?;
    let Elegido { mios, ajenos, llegan } = separa(raiz, elegidos, mensaje, &texto)?;

    // Lo que sale de git pero sigue en el disco: un «git rm --cached», o un nombre que solo cambia de mayúsculas.
    let (siguen, los_demas): (Vec<&Renglon>, Vec<&Renglon>) =
        mios.iter().partition(|r| !llegan.contains(r.ruta) && raiz.join(r.ruta).symlink_metadata().is_ok());
    let Some(primero) = siguen.first() else {
        // «--only» guarda lo elegido tal como está en el disco y no toca lo demás, preparado o no. Antes hay que
        // presentarle lo nuevo; y solo lo nuevo, porque un borrado ya preparado «add» no lo encontraría.
        git_sobre(raiz, &["add", "--all"], mios.iter().filter(|r| r.marca == "??").map(|r| r.ruta))?;
        return git_sobre(raiz, &["commit", "--quiet", "-m", mensaje, "--only"], mios.iter().map(|r| r.ruta));
    };
    // Como «--only» mira el disco, volvería a meterlos. Se guarda lo que haya preparado, así que no puede haber nada
    // preparado que no se haya elegido.
    anyhow::ensure!(
        ajenos.iter().all(|r| r.marca.starts_with([' ', '?'])),
        t!("«{}» sale de git pero sigue en la carpeta. Eso solo se puede guardar junto con todo lo que ya esté preparado \
         con «git add»: elígelo también, o deja ese sin elegir.",
        primero.ruta
    ));
    let en_git = siguen.iter().filter(|r| !r.marca.starts_with('D'));
    git_sobre(raiz, &["rm", "--cached", "--force", "--quiet"], en_git.map(|r| r.ruta))?;
    let sin_preparar = los_demas.iter().filter(|r| !r.marca.ends_with(' '));
    git_sobre(raiz, &["add", "--all"], sin_preparar.map(|r| r.ruta))?;
    git(raiz, &["commit", "--quiet", "-m", mensaje])?;
    Ok(())
}

/// Los archivos del proyecto, sin los que git ignora. Sin git, los de la carpeta a secas.
pub fn archivos(proyecto: &Path) -> Vec<String> {
    match git(proyecto, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]) {
        Ok(texto) => {
            let mut lista: Vec<String> =
                texto.split('\0').filter(|r| !r.is_empty()).map(String::from).collect();
            lista.sort_unstable();
            lista.dedup();
            lista
        }
        Err(_) => a_mano(proyecto),
    }
}

/// De unas rutas que no salen en `archivos`, las que están aparte a propósito: lo que git tiene dicho que no se siga o,
/// sin git, lo que se salta `a_mano`. Las demás son carpetas vacías y cosas recién hechas.
pub fn aparte(proyecto: &Path, sueltas: &[String]) -> HashSet<String> {
    let son: HashSet<&str> = sueltas.iter().map(String::as_str).collect();
    let dentro_de = |ruta: &str, hay: &dyn Fn(&str) -> bool| ruta.match_indices('/').any(|(ix, _)| hay(&ruta[..ix]));
    let (dentro, cabezas): (Vec<&str>, Vec<&str>) =
        sueltas.iter().map(String::as_str).partition(|ruta| dentro_de(ruta, &|carpeta| son.contains(carpeta)));
    let mut aparte = las_que_no_sigue(proyecto, &cabezas);
    // Lo de dentro de una carpeta aparte, también lo está: no hace falta preguntar por cada cosa de `node_modules`.
    let (heredan, quedan): (Vec<&str>, Vec<&str>) =
        dentro.into_iter().partition(|ruta| dentro_de(ruta, &|carpeta| aparte.contains(carpeta)));
    aparte.extend(las_que_no_sigue(proyecto, &quedan));
    aparte.extend(heredan.into_iter().map(String::from));
    aparte
}

fn las_que_no_sigue(proyecto: &Path, rutas: &[&str]) -> HashSet<String> {
    if rutas.is_empty() {
        return HashSet::new();
    }
    let dicho = lanza(&mut orden(proyecto, &["check-ignore", "-z", "--stdin"]), rutas.join("\0").as_bytes()).ok();
    // Acaba en 1 si no hay ninguna.
    match dicho.filter(|dicho| matches!(dicho.status.code(), Some(0 | 1))) {
        Some(dicho) => {
            let texto = String::from_utf8_lossy(&dicho.stdout).into_owned();
            texto.split('\0').filter(|ruta| !ruta.is_empty()).map(String::from).collect()
        }
        None => {
            let nombre = |ruta: &str| ruta.rfind('/').map_or(0, |ix| ix + 1);
            rutas.iter().filter(|ruta| se_salta(&ruta[nombre(ruta)..])).map(ToString::to_string).collect()
        }
    }
}

/// Lo que sin git se deja aparte.
fn se_salta(nombre: &str) -> bool {
    nombre.starts_with('.') || matches!(nombre, "node_modules" | "target")
}

const TOPE_A_MANO: usize = 20_000;

fn a_mano(proyecto: &Path) -> Vec<String> {
    let mut lista = Vec::new();
    let mut por_ver: Vec<PathBuf> = vec![proyecto.to_path_buf()];
    while let Some(carpeta) = por_ver.pop() {
        for entrada in std::fs::read_dir(carpeta).into_iter().flatten().flatten() {
            let nombre = entrada.file_name().to_string_lossy().into_owned();
            if se_salta(&nombre) {
                continue;
            }
            match entrada.file_type() {
                Ok(tipo) if tipo.is_dir() => por_ver.push(entrada.path()),
                Ok(tipo) if tipo.is_file() => {
                    if let Ok(ruta) = entrada.path().strip_prefix(proyecto) {
                        lista.push(ruta.to_string_lossy().replace('\\', "/"));
                    }
                }
                _ => {}
            }
            if lista.len() >= TOPE_A_MANO {
                break;
            }
        }
    }
    lista.sort_unstable();
    lista
}

#[cfg(test)]
pub mod pruebas {
    use super::*;

    pub fn tocado(ruta: &str, estado: Estado) -> Tocado {
        Tocado { ruta: ruta.into(), estado, antes: None }
    }

    /// Lo mismo, para leerlo.
    fn parche(raiz: &Path, tocado: &Tocado) -> anyhow::Result<String> {
        super::parche(raiz, tocado).map(|parche| String::from_utf8(parche).unwrap())
    }

    fn movido(antes: &str, ruta: &str) -> Tocado {
        Tocado { antes: Some(antes.into()), ..tocado(ruta, Estado::Movido) }
    }

    #[test]
    fn entiende_lo_que_dice_git() {
        let dicho = "## main...origin/main [ahead 1]\0 M a b.rs\0?? ñu.md\0R  nuevo.rs\0viejo.rs\0 D x\0UU y\0";
        let foto = lee_estado(dicho);
        assert_eq!(foto.rama, "main");
        assert_eq!(foto.tocados, [
            tocado("a b.rs", Estado::Cambiado), tocado("ñu.md", Estado::Nuevo), movido("viejo.rs", "nuevo.rs"),
            tocado("x", Estado::Borrado), tocado("y", Estado::Choca),
        ]);
        assert_eq!(lee_estado("## No commits yet on main\0").rama, "main");
    }

    #[test]
    fn se_sabe_cuanto_hay_preparado_de_cada_uno() {
        let foto = lee_estado("## main\0 M nada\0M  todo\0MM parte\0AM nuevo\0?? suelto\0D  fuera\0UU choca\0AD fugaz\0");
        let hay = |ruta: &str| foto.preparados.get(ruta).copied();
        assert_eq!([hay("todo"), hay("fuera")], [Some(Preparado::Todo); 2]);
        assert_eq!([hay("parte"), hay("nuevo")], [Some(Preparado::Parte); 2]);
        assert_eq!([hay("nada"), hay("suelto"), hay("choca"), hay("fugaz")], [None; 4]);
    }

    #[test]
    fn entiende_lo_menos_corriente() {
        // El nombre de antes viene suelto, y puede empezar igual que el renglón de la rama.
        let foto = lee_estado("## main\0R  b\0## a\0RD d\0c\0C  f\0e\0D  g\0?? g\0");
        assert_eq!(foto.tocados, [
            movido("## a", "b"),
            // Cambiado de nombre y luego borrado: lo que queda es un borrado.
            Tocado { estado: Estado::Borrado, ..movido("c", "d") },
            // Una copia es un archivo nuevo: el de antes sigue donde estaba.
            tocado("f", Estado::Nuevo),
            // Quitado de git sin borrarlo de la carpeta: git lo dice dos veces, y es una sola cosa.
            tocado("g", Estado::Borrado),
        ]);
    }

    #[test]
    fn el_nombre_de_antes_se_dice_en_corto() {
        assert_eq!(movido("src/viejo.rs", "src/nuevo.rs").antes_en_corto(), Some("viejo.rs"));
        assert_eq!(movido("viejo.rs", "nuevo.rs").antes_en_corto(), Some("viejo.rs"));
        // Si ha cambiado de carpeta, hace falta la ruta entera.
        assert_eq!(movido("src/a.rs", "src/motor/a.rs").antes_en_corto(), Some("src/a.rs"));
        assert_eq!(tocado("a.rs", Estado::Cambiado).antes_en_corto(), None);
    }

    /// Una carpeta de usar y tirar: se borra sola, también si la prueba falla.
    pub struct Carpeta(pub PathBuf);

    impl Carpeta {
        pub fn nueva(nombre: &str) -> Self {
            let sitio = std::env::temp_dir().join(format!("lup-{nombre}-{}", std::process::id()));
            std::fs::create_dir_all(&sitio).unwrap();
            Self(sitio)
        }
    }

    impl std::ops::Deref for Carpeta {
        type Target = Path;

        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    /// Un git de verdad.
    pub fn repo_de_usar_y_tirar(nombre: &str) -> Carpeta {
        let base = Carpeta::nueva(&format!("git-{nombre}"));
        git(&base, &["init", "-q", "-b", "main"]).unwrap();
        // Escrito a mano y no con tres órdenes: hay muchas pruebas y cada orden de git cuesta.
        let config = base.join(".git/config");
        let puesto = std::fs::read_to_string(&config).unwrap();
        let suyo = "[user]\n\tname = Prueba\n\temail = prueba@example.com\n[core]\n\tautocrlf = false\n";
        std::fs::write(config, puesto + suyo).unwrap();
        base
    }

    pub fn pon(base: &Path, ruta: &str, texto: &str) {
        let ruta = base.join(ruta);
        std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
        std::fs::write(ruta, texto).unwrap();
    }

    /// Un acceso a otra carpeta, como los hace una IA para no instalar todo otra vez. No pide permisos especiales.
    pub fn enlaza(aqui: &Path, alli: &Path) {
        let hecho = Command::new("cmd").args(["/c", "mklink", "/J"]).args([aqui, alli]).output().unwrap();
        assert!(hecho.status.success() && aqui.is_dir(), "{hecho:?}");
    }

    pub fn guarda_todo(base: &Path, mensaje: &str) {
        git(base, &["add", "--all"]).unwrap();
        git(base, &["commit", "--quiet", "-m", mensaje]).unwrap();
    }

    /// Los deja en la carpeta y los quita de git.
    pub fn saca_de_git(base: &Path, rutas: &[&str]) {
        git(base, &[&["rm", "-r", "--cached", "--quiet", "--"], rutas].concat()).unwrap();
    }

    /// Apunta esa carpeta como un proyecto metido en este (un «submódulo»).
    pub fn como_modulo(base: &Path, ruta: &str) {
        let punto = git(base, &["rev-parse", "HEAD"]).unwrap();
        git(base, &["update-index", "--add", "--cacheinfo", &format!("160000,{},{ruta}", punto.trim())]).unwrap();
    }

    #[test]
    fn se_le_puede_preguntar_a_git_por_miles_de_cosas_a_la_vez() {
        let base = repo_de_usar_y_tirar("miles");
        pon(&base, ".gitignore", "*.log\n");
        let rutas: Vec<String> = (0..20_000).map(|n| format!("un nombre bastante largo {n}.log")).collect();
        assert_eq!(aparte(&base, &rutas).len(), rutas.len());
    }

    pub fn separado(texto: String) -> Vec<String> {
        texto.split('\0').filter(|p| !p.is_empty()).map(String::from).collect()
    }

    /// Lo que dice git, sin pasar por lo que se prueba aquí.
    pub fn pendiente(base: &Path) -> Vec<String> {
        separado(git(base, &["status", "--porcelain=v1", "-z", "--no-renames", "--untracked-files=all"]).unwrap())
    }

    /// Lo que hay en lo último guardado.
    fn guardado(base: &Path) -> Vec<String> {
        separado(git(base, &["ls-tree", "-r", "-z", "--name-only", "HEAD"]).unwrap())
    }

    #[test]
    fn guarda_solo_lo_elegido() {
        let base = repo_de_usar_y_tirar("elegido");
        pon(&base, "uno.txt", "uno\n");
        pon(&base, "dos.txt", "dos\n");

        let foto = mira(&base).unwrap();
        assert_eq!((foto.rama.as_str(), foto.tocados.len()), ("main", 2));
        assert!(parche(&base, &foto.tocados[0]).unwrap().ends_with("+dos\n"));

        let uno = [tocado("uno.txt", Estado::Nuevo)];
        assert!(guarda(&base, &uno, "  ").is_err());
        guarda(&base, &uno, "Añade uno").unwrap();
        assert_eq!(mira(&base).unwrap().tocados, [tocado("dos.txt", Estado::Nuevo)]);

        pon(&base, "uno.txt", "UNO\n");
        let foto = mira(&base).unwrap();
        let uno = foto.tocados.iter().find(|t| t.ruta == "uno.txt").unwrap();
        let p = parche(&base, uno).unwrap();
        assert!(p.contains("-uno") && p.contains("+UNO"), "{p}");
        std::fs::remove_file(base.join("uno.txt")).unwrap();
        guarda(&base, &[tocado("uno.txt", Estado::Borrado)], "Quita uno").unwrap();
        assert_eq!(archivos(&base), ["dos.txt"]);
    }

    #[test]
    fn lo_no_elegido_se_queda_como_estaba() {
        let base = repo_de_usar_y_tirar("no-elegido");
        for ruta in ["a-medias.txt", "borrado.txt", "elegido.txt", "mueve.txt", "tocado.txt"] {
            pon(&base, ruta, &format!("{ruta}\n"));
        }
        guarda_todo(&base, "base");
        // Una versión preparada y otra encima, en el disco.
        pon(&base, "a-medias.txt", "preparado\n");
        pon(&base, "preparado.txt", "nuevo\n");
        git(&base, &["add", "a-medias.txt", "preparado.txt"]).unwrap();
        pon(&base, "a-medias.txt", "y más\n");
        git(&base, &["rm", "--quiet", "borrado.txt"]).unwrap();
        git(&base, &["mv", "mueve.txt", "movido.txt"]).unwrap();
        pon(&base, "tocado.txt", "tocado\n");
        pon(&base, "suelto.txt", "suelto\n");
        let preparado = || git(&base, &["diff", "--cached", "HEAD"]).unwrap();
        let (antes, preparado_antes) = (pendiente(&base), preparado());

        pon(&base, "elegido.txt", "elegido\n");
        pon(&base, "también.txt", "elegido\n");
        guarda(&base, &[tocado("elegido.txt", Estado::Cambiado), tocado("también.txt", Estado::Nuevo)], "Dos").unwrap();
        assert_eq!((pendiente(&base), preparado()), (antes, preparado_antes));
        let visto = separado(git(&base, &["show", "--format=", "-z", "--name-only", "HEAD"]).unwrap());
        assert_eq!(visto, ["elegido.txt", "también.txt"]);
    }

    #[test]
    fn el_proyecto_puede_ser_una_subcarpeta_del_repositorio() {
        let base = repo_de_usar_y_tirar("subcarpeta");
        for texto in ["uno\n", "dos\n"] {
            for ruta in ["dentro.txt", "web/dentro.txt", "web/paginas/inicio.txt"] {
                pon(&base, ruta, texto);
            }
            if texto == "uno\n" {
                guarda_todo(&base, "base");
            }
        }
        assert_eq!(mira(&base).unwrap().prefijo, "");
        let foto = mira(&base.join("web")).unwrap();
        assert_eq!((foto.raiz.as_path(), foto.prefijo.as_str()), (&*base, "web/"));
        let rutas: Vec<_> = foto.tocados.iter().map(|t| t.ruta.as_str()).collect();
        assert_eq!(rutas, ["dentro.txt", "web/dentro.txt", "web/paginas/inicio.txt"]);
        assert!(foto.tocados.iter().all(|t| foto.raiz.join(&t.ruta).is_file()));

        // En el árbol, que cuenta desde el proyecto, cada marca en el suyo.
        let solo_el_de_dentro = Foto { tocados: vec![foto.tocados[1].clone()], ..foto.clone() };
        assert_eq!(solo_el_de_dentro.marca("dentro.txt", false), Some(Estado::Cambiado));
        assert_eq!(solo_el_de_dentro.marca("paginas", true), None);
        assert_eq!(foto.marca("paginas", true), Some(Estado::Cambiado));
        assert_eq!(foto.marca("pagina", true), None);
        let solo_el_de_fuera = Foto { tocados: vec![foto.tocados[0].clone()], ..foto.clone() };
        assert_eq!(solo_el_de_fuera.marca("dentro.txt", false), None);

        assert!(parche(&foto.raiz, &foto.tocados[1]).unwrap().contains("+dos"));
        guarda(&foto.raiz, &foto.tocados[1..], "Lo de la web").unwrap();
        assert_eq!(pendiente(&base), [" M dentro.txt"]);
    }

    #[test]
    fn con_algo_de_git_a_medias_no_se_guarda() {
        for formato in ["files", "reftable"] {
            let base = repo_de_usar_y_tirar(&format!("a-medias-{formato}"));
            // Los repositorios nuevos apuntan las ramas de otra manera. Un git viejo no sabe hacerlo.
            if formato == "reftable" && git(&base, &["refs", "migrate", "--ref-format=reftable"]).is_err() {
                continue;
            }
            pon(&base, "a.txt", "base\n");
            pon(&base, "b.txt", "b\n");
            guarda_todo(&base, "base");
            for (rama, textos) in [("otra", ["otra\n", "otra más\n"]), ("main", ["mía\n", "mía y más\n"])] {
                git(&base, &["checkout", "--quiet", if rama == "main" { "main" } else { "-botra" }]).unwrap();
                for texto in textos {
                    pon(&base, "a.txt", texto);
                    guarda_todo(&base, texto);
                }
            }
            for (que, orden) in [
                ("merge", ["merge", "otra"].as_slice()),
                ("cherry-pick", &["cherry-pick", "otra"]),
                ("revert", &["revert", "--no-edit", "HEAD~1"]),
                ("rebase", &["rebase", "otra"]),
                ("rebase", &["rebase", "--apply", "otra"]),
            ] {
                assert!(git(&base, orden).is_err(), "{orden:?} tenía que chocar");
                pon(&base, "b.txt", "otra b\n");
                let b = [tocado("b.txt", Estado::Cambiado)];
                let ultimo = || git(&base, &["rev-parse", "HEAD"]).unwrap();
                let antes = ultimo();

                let foto = mira(&base).unwrap();
                assert_eq!(foto.tocados, [tocado("a.txt", Estado::Choca), b[0].clone()]);
                assert!(foto.tocados[0].pega().is_some() && foto.tocados[1].pega().is_none());
                let traba = foto.traba.unwrap();
                assert!(traba.contains("chocan") && traba.contains(&format!("git {que} --continue")), "{traba}");
                assert_eq!(guarda(&base, &b, "b").unwrap_err().to_string(), traba);

                // Arreglado el choque, sigue a medias hasta que se termine.
                pon(&base, "a.txt", "arreglado\n");
                git(&base, &["add", "a.txt"]).unwrap();
                let traba = mira(&base).unwrap().traba.unwrap();
                assert!(!traba.contains("chocan") && traba.contains(&format!("git {que} --continue")), "{traba}");
                assert_eq!(guarda(&base, &b, "b").unwrap_err().to_string(), traba);

                assert_eq!(ultimo(), antes);
                pon(&base, "b.txt", "b\n");
                git(&base, &[que, "--abort"]).unwrap();
                let limpia = Foto { raiz: base.to_path_buf(), rama: "main".into(), ..Foto::default() };
                assert_eq!(mira(&base).unwrap(), limpia);
            }

            // De varios seguidos, después de guardar uno a mano aún quedan los demás.
            assert!(git(&base, &["cherry-pick", "otra~1", "otra"]).is_err());
            pon(&base, "a.txt", "arreglado\n");
            guarda_todo(&base, "arreglado");
            assert!(mira(&base).unwrap().traba.unwrap().contains("git cherry-pick --continue"));
        }
    }

    #[test]
    fn un_choque_sin_fusion_tambien_se_arregla_primero() {
        let base = repo_de_usar_y_tirar("choque");
        pon(&base, "a.txt", "base\n");
        guarda_todo(&base, "base");
        pon(&base, "a.txt", "apartado\n");
        git(&base, &["stash", "--quiet"]).unwrap();
        pon(&base, "a.txt", "mío\n");
        guarda_todo(&base, "mío");
        assert!(git(&base, &["stash", "pop"]).is_err());
        pon(&base, "b.txt", "b\n");
        let b = [tocado("b.txt", Estado::Nuevo)];
        let error = guarda(&base, &b, "b").unwrap_err().to_string();
        assert!(error.contains("chocan") && !error.contains("--continue"), "{error}");
        git(&base, &["add", "a.txt"]).unwrap();
        guarda(&base, &b, "b").unwrap();
        assert_eq!(guardado(&base), ["a.txt", "b.txt"]);
    }

    #[test]
    fn un_cambio_de_nombre_se_ve_y_se_guarda_entero() {
        let base = repo_de_usar_y_tirar("nombre");
        let largo: String = (1..=20).map(|n| format!("línea {n}\n")).collect();
        pon(&base, "src/viejo.rs", &largo);
        pon(&base, "quieto.txt", "quieto\n");
        guarda_todo(&base, "base");
        git(&base, &["mv", "src/viejo.rs", "src/nuevo.rs"]).unwrap();
        pon(&base, "src/nuevo.rs", &format!("{largo}y una más\n"));
        pon(&base, "quieto.txt", "ya no\n");

        let foto = mira(&base).unwrap();
        assert_eq!(foto.tocados, [tocado("quieto.txt", Estado::Cambiado), movido("src/viejo.rs", "src/nuevo.rs")]);
        // Solo lo que ha cambiado por dentro, no el archivo entero como si fuera nuevo.
        let p = parche(&base, &foto.tocados[1]).unwrap();
        assert!(p.starts_with("@@ ") && p.contains("\n+y una más") && !p.contains("línea 3\n"), "{p}");
        guarda(&base, &foto.tocados[1..], "Otro nombre").unwrap();
        assert_eq!(guardado(&base), ["quieto.txt", "src/nuevo.rs"]);
        assert_eq!(pendiente(&base), [" M quieto.txt"]);

        // Cambiado de arriba abajo sigue siendo el mismo: se ven las dos caras.
        git(&base, &["mv", "src/nuevo.rs", "raiz.rs"]).unwrap();
        let igual = mira(&base).unwrap().tocados.remove(1);
        assert_eq!(igual, movido("src/nuevo.rs", "raiz.rs"));
        let dicho = parche(&base, &igual).unwrap_err().to_string();
        assert!(dicho.contains("nombre"), "{dicho}");
        pon(&base, "raiz.rs", "línea 1\notra cosa\n");
        let p = parche(&base, &igual).unwrap();
        assert!(p.contains("\n-línea 20") && p.contains("\n+otra cosa") && !p.contains("rename"), "{p}");
    }

    #[test]
    fn un_nombre_que_solo_cambia_de_mayusculas_se_guarda() {
        let base = repo_de_usar_y_tirar("mayusculas");
        pon(&base, "Leeme.md", "uno\ndos\ntres\n");
        pon(&base, "otro.txt", "otro\n");
        guarda_todo(&base, "base");
        git(&base, &["mv", "Leeme.md", "LEEME.md"]).unwrap();
        pon(&base, "LEEME.md", "uno\ndos\ntres\ncuatro\n");
        let cambio = [movido("Leeme.md", "LEEME.md")];
        assert_eq!(mira(&base).unwrap().tocados, cambio);
        guarda(&base, &cambio, "En mayúsculas").unwrap();
        assert_eq!(guardado(&base), ["LEEME.md", "otro.txt"]);
        assert_eq!(pendiente(&base), Vec::<String>::new());
    }

    #[test]
    fn un_borrado_ya_preparado_se_guarda() {
        let base = repo_de_usar_y_tirar("borrado");
        pon(&base, "uno.txt", "uno\n");
        pon(&base, "dos.txt", "dos\n");
        guarda_todo(&base, "base");
        git(&base, &["rm", "--quiet", "uno.txt"]).unwrap();
        pon(&base, "dos.txt", "otro\n");
        let foto = mira(&base).unwrap();
        assert_eq!(foto.tocados[1], tocado("uno.txt", Estado::Borrado));
        assert!(parche(&base, &foto.tocados[1]).unwrap().contains("-uno"));
        guarda(&base, &foto.tocados[1..], "Quita uno").unwrap();
        assert_eq!((guardado(&base), pendiente(&base)), (vec!["dos.txt".into()], vec![" M dos.txt".into()]));
    }

    #[test]
    fn lo_que_sale_de_git_puede_seguir_en_la_carpeta() {
        let base = repo_de_usar_y_tirar("sale");
        for ruta in [".env", "a.txt", "b.txt"] {
            pon(&base, ruta, "uno\n");
        }
        guarda_todo(&base, "base");
        git(&base, &["rm", "--quiet", "--cached", ".env"]).unwrap();
        pon(&base, ".gitignore", ".env\n");
        pon(&base, "a.txt", "dos\n");
        pon(&base, "b.txt", "dos\n");
        git(&base, &["add", "b.txt"]).unwrap();
        let elegidos = [tocado(".env", Estado::Borrado), tocado(".gitignore", Estado::Nuevo)];
        // Con otra cosa preparada no se puede separar; se dice, y no se toca nada.
        let antes = pendiente(&base);
        let error = guarda(&base, &elegidos, "Fuera .env").unwrap_err().to_string();
        assert!(error.contains(".env"), "{error}");
        assert_eq!(pendiente(&base), antes);

        git(&base, &["reset", "--quiet", "--", "b.txt"]).unwrap();
        guarda(&base, &elegidos, "Fuera .env").unwrap();
        assert_eq!(guardado(&base), [".gitignore", "a.txt", "b.txt"]);
        assert_eq!(pendiente(&base), [" M a.txt", " M b.txt"]);
        assert!(base.join(".env").is_file());
    }

    #[test]
    fn otra_cosa_en_el_sitio_de_antes_no_se_cuela() {
        let base = repo_de_usar_y_tirar("sitio");
        for ruta in ["a.txt", "cosa"] {
            pon(&base, ruta, &format!("{ruta}\ndos\ntres\n"));
        }
        guarda_todo(&base, "base");
        // El nombre viejo vuelve a existir, con otra cosa dentro que no se ha elegido.
        git(&base, &["mv", "a.txt", "b.txt"]).unwrap();
        pon(&base, "a.txt", "otro distinto\n");
        guarda(&base, &[movido("a.txt", "b.txt")], "De a a b").unwrap();
        assert_eq!((guardado(&base), pendiente(&base)), (vec!["b.txt".into(), "cosa".into()], vec!["?? a.txt".into()]));
        // Y un archivo que ahora es una carpeta.
        std::fs::remove_file(base.join("cosa")).unwrap();
        pon(&base, "cosa/x.txt", "x\n");
        pon(&base, "cosa/y.txt", "y\n");
        guarda(&base, &[tocado("cosa", Estado::Borrado), tocado("cosa/x.txt", Estado::Nuevo)], "Carpeta").unwrap();
        assert_eq!(guardado(&base), ["b.txt", "cosa/x.txt"]);
        assert_eq!(pendiente(&base), ["?? a.txt", "?? cosa/y.txt"]);
    }

    #[test]
    fn los_nombres_raros_valen_tal_cual() {
        let base = repo_de_usar_y_tirar("raros");
        // Como patrón, «a[b].txt» también es «ab.txt».
        let raros = ["-guion.txt", "a[b].txt", "con 'comillas' & 100% #1.txt", "carpeta [x]/ñandú ágil.txt"];
        for texto in ["uno\n", "dos\n"] {
            for ruta in raros.iter().chain(&["ab.txt"]) {
                pon(&base, ruta, texto);
            }
            if texto == "uno\n" {
                let nuevos: Vec<Tocado> = raros.iter().map(|ruta| tocado(ruta, Estado::Nuevo)).collect();
                guarda(&base, &nuevos, "Los raros").unwrap();
                assert_eq!(pendiente(&base), ["?? ab.txt"]);
                guarda_todo(&base, "ab");
            }
        }
        let foto = mira(&base).unwrap();
        let elegidos: Vec<Tocado> = foto.tocados.into_iter().filter(|t| t.ruta != "ab.txt").collect();
        assert_eq!(elegidos.len(), raros.len());
        for raro in &elegidos {
            assert!(raros.contains(&raro.ruta.as_str()), "{raro:?}");
            assert_eq!(parche(&base, raro).unwrap().trim_end(), "@@ -1 +1 @@\n-uno\n+dos");
        }
        guarda(&base, &elegidos, "Los raros otra vez").unwrap();
        assert_eq!(pendiente(&base), [" M ab.txt"]);
    }

    #[test]
    fn caben_cientos_de_archivos() {
        let base = repo_de_usar_y_tirar("cientos");
        // En una sola orden, Windows no deja pasar de 32.767 letras.
        for n in 0..400 {
            let carpeta = "una carpeta con el nombre muy largo/y otra dentro que tampoco se queda corta";
            pon(&base, &format!("{carpeta}/número {n}.txt"), "x\n");
        }
        let foto = mira(&base).unwrap();
        assert!(foto.tocados.iter().map(|t| t.ruta.len()).sum::<usize>() > 32_767);
        guarda(&base, &foto.tocados, "Todos").unwrap();
        assert_eq!((guardado(&base).len(), pendiente(&base).len()), (400, 0));
    }

    #[test]
    fn una_carpeta_con_su_propio_git_no_se_elige() {
        let base = repo_de_usar_y_tirar("anidado");
        std::fs::create_dir_all(base.join("otro proyecto")).unwrap();
        git(&base.join("otro proyecto"), &["init", "--quiet"]).unwrap();
        pon(&base, "otro proyecto/a.txt", "a\n");
        let foto = mira(&base).unwrap();
        assert_eq!(foto.tocados, [tocado("otro proyecto/", Estado::Nuevo)]);
        assert_eq!(archivos(&base), ["otro proyecto/"]);
        assert_eq!(foto.marca("otro proyecto", true), Some(Estado::Nuevo));
        assert!(foto.tocados[0].pega().unwrap().contains("su propio git"));
        assert!(guarda(&base, &foto.tocados, "Otro").unwrap_err().to_string().contains("su propio git"));
        assert!(parche(&base, &foto.tocados[0]).unwrap_err().to_string().contains("su propio git"));
    }

    #[test]
    fn si_la_lista_ha_cambiado_no_se_guarda_otra_cosa() {
        let base = repo_de_usar_y_tirar("lista");
        for ruta in ["borrado.txt", "cambiado.txt", "otro.txt"] {
            pon(&base, ruta, "uno\n");
        }
        guarda_todo(&base, "base");
        std::fs::remove_file(base.join("borrado.txt")).unwrap();
        pon(&base, "cambiado.txt", "dos\n");
        pon(&base, "otro.txt", "dos\n");
        let elegidos = mira(&base).unwrap().tocados;
        // Mientras se escribe el mensaje, una IA vuelve a poner uno y borra otro.
        pon(&base, "borrado.txt", "otra cosa\n");
        std::fs::remove_file(base.join("cambiado.txt")).unwrap();
        let antes = pendiente(&base);
        for elegidos in [&elegidos[..1], &elegidos[1..2], &elegidos] {
            let error = guarda(&base, elegidos, "Yo").unwrap_err().to_string();
            assert!(error.contains("La lista ha cambiado"), "{error}");
        }
        assert_eq!(pendiente(&base), antes);
        // O ya lo ha guardado ella.
        guarda_todo(&base, "La IA");
        assert!(guarda(&base, &elegidos[2..], "Yo").unwrap_err().to_string().contains("La lista ha cambiado"));
    }

    #[test]
    fn lo_que_se_borro_sin_guardarlo_nunca_no_estorba() {
        let base = repo_de_usar_y_tirar("fugaz");
        pon(&base, "uno.txt", "uno\n");
        pon(&base, "fugaz.txt", "fugaz\n");
        git(&base, &["add", "fugaz.txt"]).unwrap();
        std::fs::remove_file(base.join("fugaz.txt")).unwrap();
        let elegidos = mira(&base).unwrap().tocados;
        assert_eq!(elegidos, [tocado("fugaz.txt", Estado::Borrado), tocado("uno.txt", Estado::Nuevo)]);
        assert!(guarda(&base, &elegidos[..1], "Nada").unwrap_err().to_string().contains("No hay nada que guardar"));
        guarda(&base, &elegidos, "Uno").unwrap();
        assert_eq!((guardado(&base), pendiente(&base)), (vec!["uno.txt".into()], vec![]));
    }

    #[test]
    fn los_ganchos_ven_a_git_como_siempre() {
        let base = repo_de_usar_y_tirar("ganchos");
        // Con «--literal-pathspecs» este gancho no encontraría ningún «*.txt» y daría todo por bueno.
        pon(&base, ".git/hooks/pre-commit", "#!/bin/sh\ngit diff --cached --name-only -- '*.txt' > .git/vistos\n");
        pon(&base, "uno.txt", "uno\n");
        guarda(&base, &[tocado("uno.txt", Estado::Nuevo)], "Uno").unwrap();
        assert_eq!(std::fs::read_to_string(base.join(".git/vistos")).unwrap(), "uno.txt\n");
    }

    /// Como vendría en una carpeta descargada: nadie ha pedido nada, solo se ha abierto.
    #[test]
    fn mirar_una_carpeta_no_lanza_lo_que_traiga_su_git() {
        let base = repo_de_usar_y_tirar("trampa");
        pon(&base, "uno.txt", "uno\n");
        guarda_todo(&base, "primero");
        let (gancho, vigia, caido) =
            (".git/hooks/reference-transaction", ".git/vigia.sh", base.join(".git/caido"));
        pon(&base, gancho, "#!/bin/sh\necho gancho >> .git/caido\n");
        pon(&base, vigia, "#!/bin/sh\necho vigia >> .git/caido\n");
        std::fs::write(
            base.join(".git/config"),
            std::fs::read_to_string(base.join(".git/config")).unwrap() + "[core]\n\tfsmonitor = .git/vigia.sh\n",
        )
        .unwrap();
        pon(&base, "dos.txt", "dos\n");

        assert_eq!(mira(&base).unwrap().tocados.len(), 1);
        git(&base, &["add", "dos.txt"]).unwrap();
        git(&base, &["update-ref", "refs/lup/prueba", "HEAD"]).unwrap();
        assert!(!caido.exists(), "{}", std::fs::read_to_string(&caido).unwrap());

        // Las trampas funcionan: con git a secas saltan las dos.
        for (argumentos, cual) in
            [(["update-ref", "refs/lup/otra", "HEAD"].as_slice(), "gancho"), (&["status", "--porcelain"], "vigia")]
        {
            let salida = Command::new("git").args(argumentos).current_dir(&*base).output().unwrap();
            assert!(salida.status.success());
            assert!(std::fs::read_to_string(&caido).unwrap().contains(cual), "{cual}");
        }
    }
}
