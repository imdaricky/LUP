// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La rama en la que se está, lo que falta por subir y por bajar, y subirlo.
//!
//! Se sube con el git de la persona y su cuenta, como desde un terminal, y nunca a la fuerza: si allí hay algo que aquí
//! no está, se dice y no se pisa. Antes de subir se enseña adónde va, y va eso y no otra cosa, aunque entretanto una IA
//! haya guardado algo más.

use std::io::Read;
use std::path::Path;
use std::process::{Output, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::idioma::t;
use crate::repo::{en_bruto, orden};
use crate::sistema::{self, Atadura, abre_solo};
use crate::taller::enumera;

/// Dónde se sube: un repositorio de fuera y el nombre de la rama allí.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destino {
    pub remoto: String,
    pub rama: String,
    /// La dirección, sin la cuenta ni la clave que pudiera llevar.
    pub direccion: String,
    /// Allí todavía no hay ninguna rama con ese nombre.
    pub es_nueva: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rama {
    /// `None`: no se está en ninguna, solo en un guardado suelto.
    pub nombre: Option<String>,
    /// El último guardado. `None`: no hay ninguno.
    pub ultimo: Option<String>,
    /// `None`: este repositorio no está en ningún otro sitio.
    pub destino: Option<Destino>,
    pub sin_subir: usize,
    pub sin_bajar: usize,
    /// Lo que dice cada uno de los que faltan por subir, el último delante. Solo los primeros.
    pub dicen: Vec<String>,
    /// Cuándo se miró por última vez lo que hay allí.
    pub mirado: Option<SystemTime>,
}

/// Los que se enseñan antes de subir.
const DICEN: &str = "--max-count=6";

fn dice(raiz: &Path, orden: &[&str]) -> Option<String> {
    let dicho = en_bruto(raiz, orden, b"").ok()?;
    Some(String::from_utf8_lossy(&dicho).trim_end().to_string()).filter(|dicho| !dicho.is_empty())
}

/// No sale a internet: cuenta con lo que se supo la última vez.
pub fn mira(raiz: &Path) -> Rama {
    let nombre = dice(raiz, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let ultimo = dice(raiz, &["rev-parse", "--quiet", "--verify", "HEAD^{commit}"]);
    let destino = nombre.as_ref().and_then(|nombre| destino(raiz, nombre));
    let mut rama = Rama { nombre, ultimo, ..Rama::default() };
    if let (Some(destino), Some(_)) = (&destino, &rama.ultimo) {
        let alli = format!("refs/remotes/{}/{}", destino.remoto, destino.rama);
        // De una rama que allí es nueva, lo que no esté en ninguna de las suyas.
        let menos = if destino.es_nueva { format!("--remotes={}", destino.remoto) } else { alli.clone() };
        let cuenta = |orden: &[&str]| dice(raiz, orden).and_then(|dicho| dicho.parse().ok()).unwrap_or(0);
        rama.sin_subir = cuenta(&["rev-list", "--count", "HEAD", "--not", &menos]);
        rama.sin_bajar = if destino.es_nueva { 0 } else { cuenta(&["rev-list", "--count", &format!("HEAD..{alli}")]) };
        let dicen = dice(raiz, &["log", "--format=%s", DICEN, "HEAD", "--not", &menos]);
        rama.dicen = dicen.iter().flat_map(|dicho| dicho.lines()).map(String::from).collect();
        let apunte = dice(raiz, &["rev-parse", "--path-format=absolute", "--git-path", "FETCH_HEAD"]);
        rama.mirado = apunte.and_then(|apunte| std::fs::metadata(apunte).ok()?.modified().ok());
    }
    rama.destino = destino;
    rama
}

/// A dónde iría esa rama. Con el mismo nombre que aquí: una rama nueva sacada de «origin/main» sigue a «main», y subirla
/// ahí sin que nadie lo haya pedido sería una sorpresa.
fn destino(raiz: &Path, nombre: &str) -> Option<Destino> {
    // De una vez y solo estos: cada pregunta a git es un programa que se abre.
    let cuales = r"^(branch\..*\.(remote|pushremote|merge)|remote\.pushdefault|push\.default)$";
    let ajustes = dice(raiz, &["config", "-z", "--get-regexp", cuales]).unwrap_or_default();
    // Si uno está puesto en varios sitios, vale el último.
    let ajuste = |cual: &str| {
        let pares = ajustes.split('\0').filter_map(|par| par.split_once('\n'));
        pares.filter(|(clave, _)| *clave == cual).next_back().map(|(_, valor)| valor.to_string())
    };
    let remotos = dice(raiz, &["remote"])?;
    let hay = |remoto: &String| remotos.lines().any(|otro| otro == remoto);
    let sigue = ajuste(&format!("branch.{nombre}.remote"));
    let remoto = [ajuste(&format!("branch.{nombre}.pushremote")), ajuste("remote.pushdefault"), sigue.clone(), Some("origin".into())];
    let remoto = remoto.into_iter().flatten().find(hay).or_else(|| remotos.lines().next().map(String::from))?;
    let alli = ajuste(&format!("branch.{nombre}.merge")).and_then(|rama| rama.strip_prefix("refs/heads/").map(String::from));
    // Menos si la persona le tiene dicho a git que suba siempre a la que sigue.
    let la_que_sigue = matches!(ajuste("push.default").as_deref(), Some("upstream" | "tracking")) && sigue.as_ref() == Some(&remoto);
    let rama = alli.filter(|_| la_que_sigue).unwrap_or_else(|| nombre.to_string());
    let direccion = sin_cuenta(&dice(raiz, &["remote", "get-url", "--push", &remoto])?);
    let es_nueva = dice(raiz, &["rev-parse", "--quiet", "--verify", &format!("refs/remotes/{remoto}/{rama}")]).is_none();
    Some(Destino { remoto, rama, direccion, es_nueva })
}

/// La dirección, sin lo que vaya delante de la arroba en las de internet: puede llevar una clave.
fn sin_cuenta(direccion: &str) -> String {
    let Some((como, resto)) = direccion.split_once("://") else { return direccion.to_string() };
    let hasta = resto.find('/').unwrap_or(resto.len());
    match resto[..hasta].rfind('@') {
        Some(arroba) => format!("{como}://{}", &resto[arroba + 1..]),
        None => direccion.to_string(),
    }
}

/// El sitio y el camino dentro de él: «github.com» y «ana/pan». `None`: es una carpeta.
fn sitio(direccion: &str) -> Option<(String, String)> {
    let (sitio, camino) = match direccion.split_once("://") {
        Some(("file", _)) => return None,
        Some((_, resto)) => sin_cuenta(&format!("x://{resto}"))[4..].split_once('/').map(|(a, b)| (a.to_string(), b.to_string()))?,
        // «git@github.com:ana/pan.git». Con una letra delante es un disco.
        None => {
            let (sitio, camino) = direccion.split_once(':').filter(|(sitio, _)| sitio.len() > 1 && !sitio.contains(['/', '\\']))?;
            (sitio.rsplit('@').next().unwrap_or(sitio).to_string(), camino.to_string())
        }
    };
    let sitio = sitio.split(':').next().unwrap_or_default().to_lowercase();
    let camino = camino.trim_matches('/').trim_end_matches(".git").to_string();
    (!sitio.is_empty() && !camino.is_empty()).then_some((sitio, camino))
}

impl Destino {
    /// «github.com/ana/pan», o la carpeta.
    pub fn en_corto(&self) -> String {
        sitio(&self.direccion).map_or_else(|| self.direccion.clone(), |(sitio, camino)| format!("{sitio}/{camino}"))
    }

    /// Solo «github.com».
    pub fn casa(&self) -> Option<String> {
        sitio(&self.direccion).map(|(sitio, _)| sitio)
    }

    /// La página en la que se pide que junten esta rama con la principal, ya preparada. `None`: no se sabe cuál es.
    pub fn para_juntar(&self) -> Option<String> {
        let (sitio, camino) = sitio(&self.direccion)?;
        let (rama, en_el_camino) = (en_direccion(&self.rama, false), en_direccion(&self.rama, true));
        let base = format!("https://{sitio}/{camino}");
        // Las que se llaman de otra manera son las que tiene una empresa en su casa.
        let es = |nombre: &str| sitio.split('.').any(|parte| parte == nombre);
        if es("github") {
            Some(format!("{base}/compare/{en_el_camino}?expand=1"))
        } else if es("gitlab") {
            Some(format!("{base}/-/merge_requests/new?merge_request%5Bsource_branch%5D={rama}"))
        } else if sitio == "bitbucket.org" {
            Some(format!("{base}/pull-requests/new?source={rama}"))
        } else if es("codeberg") || es("gitea") {
            Some(format!("{base}/compare/{en_el_camino}"))
        } else {
            None
        }
    }
}

/// Lo que en una dirección querría decir otra cosa, con su número.
fn en_direccion(texto: &str, con_barras: bool) -> String {
    let vale = |letra: u8| letra.is_ascii_alphanumeric() || b"-_.~".contains(&letra) || (con_barras && letra == b'/');
    texto.bytes().map(|letra| if vale(letra) { char::from(letra).to_string() } else { format!("%{letra:02X}") }).collect()
}

/// Lo que se está hablando con el sitio de fuera, para poder dejarlo a medias.
#[derive(Clone, Default)]
pub struct EnCurso(Arc<Mutex<Option<(u32, Atadura)>>>);

impl EnCurso {
    /// Con los que haya abierto git para hablar con el sitio, que si no seguirían subiendo sin él. El navegador que se
    /// haya abierto para entrar es de la persona y se queda.
    pub fn corta(&self) {
        if let Some((pid, atadura)) = self.0.lock().unwrap().take() {
            let suyos = los_de_git(pid);
            atadura.corta();
            suyos.into_iter().for_each(sistema::cierra);
        }
    }
}

fn los_de_git(pid: u32) -> Vec<u32> {
    let es_de_git = |programa: &str| {
        let programa = programa.to_lowercase();
        programa.starts_with("git") || programa.starts_with("ssh") || ["sh.exe", "bash.exe"].contains(&programa.as_str())
    };
    let suyos = sistema::hijos(pid).into_iter().filter(|hijo| es_de_git(&hijo.programa));
    suyos.flat_map(|hijo| std::iter::once(hijo.pid).chain(los_de_git(hijo.pid))).collect()
}

/// Lee aparte lo que diga, según llega.
fn lee_aparte(de: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (dice, oye) = channel();
    std::thread::spawn(move || {
        let (Some(mut de), mut hueco) = (de, [0; 4096]) else { return };
        while let Ok(cuantos @ 1..) = de.read(&mut hueco) {
            if dice.send(hueco[..cuantos].to_vec()).is_err() {
                break;
            }
        }
    });
    oye
}

/// Lo que ya haya dicho. No se espera a que cierre: un programa abierto por git puede quedarse con su salida para él.
fn lo_dicho(oye: &Receiver<Vec<u8>>) -> Vec<u8> {
    let mut dicho = vec![];
    while let Ok(mas) = oye.recv_timeout(Duration::from_millis(300)) {
        dicho.extend(mas);
    }
    dicho
}

/// Una orden de git que sale a internet. No puede quedarse esperando a que alguien escriba una clave en un terminal que
/// no hay: si le hace falta, que la pida el programa que guarda las suyas, que abre su ventana.
fn sale(raiz: &Path, argumentos: &[&str], en_curso: &EnCurso) -> anyhow::Result<Output> {
    let mut orden = orden(raiz, argumentos);
    orden.env("GIT_TERMINAL_PROMPT", "0").env("LC_ALL", "C");
    orden.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Para entrar puede abrir el navegador de la persona, que tiene que seguir cuando esto acabe.
    let (mut hijo, atadura) = abre_solo(&mut orden)?;
    *en_curso.0.lock().unwrap() = Some((hijo.id(), atadura));
    let (dice, se_queja) = (lee_aparte(hijo.stdout.take()), lee_aparte(hijo.stderr.take()));
    let status = hijo.wait();
    let cortada = en_curso.0.lock().unwrap().take().is_none();
    anyhow::ensure!(!cortada, CORTADO);
    Ok(Output { status: status?, stdout: lo_dicho(&dice), stderr: lo_dicho(&se_queja) })
}

pub const CORTADO: &str = "Lo has parado.";

/// Sube la rama hasta ese guardado, que es el que se ha enseñado.
pub fn sube(raiz: &Path, rama: &Rama, en_curso: &EnCurso) -> anyhow::Result<()> {
    let (Some(nombre), Some(ultimo), Some(destino)) = (&rama.nombre, &rama.ultimo, &rama.destino) else {
        anyhow::bail!(t!("No hay ninguna rama que subir."));
    };
    let que = format!("{ultimo}:refs/heads/{}", destino.rama);
    let salida = sale(raiz, &["push", "--porcelain", &destino.remoto, &que], en_curso)?;
    if !salida.status.success() {
        let dicho = [salida.stdout, salida.stderr].concat();
        anyhow::bail!(porque(&String::from_utf8_lossy(&dicho), destino));
    }
    // Que git sepa con cuál va, si no seguía a ninguna. Si no puede, lo de subir ya está hecho.
    if dice(raiz, &["config", "--get", &format!("branch.{nombre}.merge")]).is_none() {
        let sigue = format!("--set-upstream-to={}/{}", destino.remoto, destino.rama);
        en_bruto(raiz, &["branch", "--quiet", &sigue, nombre], b"").ok();
    }
    Ok(())
}

/// Pregunta allí qué hay de nuevo. Aquí no cambia ningún archivo.
pub fn pregunta(raiz: &Path, destino: &Destino, en_curso: &EnCurso) -> anyhow::Result<()> {
    let salida = sale(raiz, &["fetch", "--quiet", &destino.remoto], en_curso)?;
    anyhow::ensure!(salida.status.success(), porque(&String::from_utf8_lossy(&salida.stderr), destino));
    Ok(())
}

/// Trae lo de allí, solo si aquí no hay nada por subir: así no hay nada que mezclar.
pub fn baja(raiz: &Path, destino: &Destino) -> anyhow::Result<()> {
    let alli = format!("refs/remotes/{}/{}", destino.remoto, destino.rama);
    let dicho = en_bruto(raiz, &["merge", "--quiet", "--ff-only", &alli], b"");
    dicho.map(drop).map_err(|error| match error.to_string() {
        dicho if dicho.contains("would be overwritten") => {
            // Git los pone uno por línea, con un tabulador delante.
            let cuales: Vec<String> = dicho.lines().filter_map(|linea| linea.strip_prefix('\t')).map(String::from).collect();
            anyhow::anyhow!(t!("Lo que hay allí cambia algo que tienes sin guardar: {}. Guárdalo antes, y no se pierde nada.", enumera(&cuales)))
        }
        dicho if dicho.contains("fast-forward") => anyhow::anyhow!(
            t!("Aquí y allí hay guardados distintos, y hay que mezclarlos. Pídeselo a una IA o hazlo en un terminal."
        )),
        dicho => anyhow::anyhow!(dicho),
    })
}

/// Lo que ha dicho git, en una frase que diga qué hacer.
fn porque(dicho: &str, destino: &Destino) -> String {
    let (casa, hay) = (destino.casa().unwrap_or_else(|| destino.en_corto()), |que: &str| dicho.contains(que));
    if hay("fetch first") || hay("non-fast-forward") || hay("stale info") {
        return t!("En «{}» hay guardados que aquí no tienes, y no se han pisado. Tráelos primero y vuelve a subir.", destino.rama);
    }
    if hay("protected branch") || hay("GH006") || hay("GH013") {
        return t!("{casa} no deja subir directamente a «{}». Crea una rama y sube esa.", destino.rama);
    }
    if ["terminal prompts disabled", "Authentication failed", "could not read Username", "could not read Password", "Permission denied"].into_iter().any(hay) {
        return t!("Git no ha podido entrar en {casa} con tu cuenta. Entra una vez desde un terminal, con «git push», y vuelve a probar.");
    }
    if hay("Host key verification failed") {
        return t!("Tu ordenador aún no conoce a {casa}. Entra una vez desde un terminal, con «git push», y vuelve a probar.");
    }
    if hay("Could not resolve host") || hay("Could not connect") || hay("Connection timed out") {
        return t!("No se llega a {casa}. Mira si tienes conexión.");
    }
    if hay("Repository not found") || hay("does not appear to be a git repository") {
        return t!("No se encuentra {}, o tu cuenta no puede entrar.", destino.en_corto());
    }
    // Lo que diga un gancho del proyecto o el sitio, tal cual, sin lo que es solo para programas.
    let lineas = dicho.lines().filter(|linea| !linea.trim().is_empty() && !linea.starts_with("To ") && *linea != "Done");
    let lineas: Vec<&str> = lineas.collect();
    lineas[lineas.len().saturating_sub(8)..].join("\n")
}

/// Un nombre de rama con lo que ha escrito la persona: git no admite espacios ni unas cuantas cosas más.
pub fn nombre_de_rama(escrito: &str) -> String {
    let mut nombre = String::new();
    for letra in escrito.trim().chars() {
        let vale = !letra.is_control() && !" ~^:?*[\\\"'<>|".contains(letra);
        match vale {
            true => nombre.push(letra),
            false if !nombre.ends_with('-') => nombre.push('-'),
            false => {}
        }
    }
    let nombre = nombre.replace("..", ".").replace("@{", "-").replace("//", "/");
    nombre.trim_matches(['-', '/', '.']).trim_end_matches(".lock").to_string()
}

/// Crea una rama desde donde se está y se pasa a ella. Lo que haya sin guardar se viene detrás, sin tocarse.
pub fn crea(raiz: &Path, escrito: &str) -> anyhow::Result<String> {
    let nombre = nombre_de_rama(escrito);
    anyhow::ensure!(!nombre.is_empty(), t!("Falta ponerle un nombre."));
    let vale = en_bruto(raiz, &["check-ref-format", &format!("refs/heads/{nombre}")], b"").is_ok();
    anyhow::ensure!(vale, t!("Git no admite «{nombre}» como nombre de rama."));
    let esta = dice(raiz, &["rev-parse", "--quiet", "--verify", &format!("refs/heads/{nombre}")]).is_some();
    anyhow::ensure!(!esta, t!("Ya hay una rama que se llama «{nombre}»."));
    en_bruto(raiz, &["switch", "--quiet", "--no-track", "--create", &nombre], b"")?;
    Ok(nombre)
}

/// Para probar que se corta: la carpeta en la que está git de esta rama.
#[cfg(test)]
fn carpeta_git(raiz: &Path) -> std::path::PathBuf {
    std::path::PathBuf::from(dice(raiz, &["rev-parse", "--absolute-git-dir"]).unwrap())
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{Destino, EnCurso, baja, carpeta_git, crea, dice, mira, nombre_de_rama, porque, pregunta, sin_cuenta, sitio, sube};
    use crate::repo::en_bruto;
    use crate::repo::pruebas::{Carpeta, guarda_todo, pendiente, pon, repo_de_usar_y_tirar};

    /// Un repositorio con otro de fuera, que es una carpeta de al lado: aquí no se sale a internet.
    fn con_uno_de_fuera(nombre: &str) -> (Carpeta, Carpeta) {
        let fuera = Carpeta::nueva(&format!("fuera de {nombre}"));
        en_bruto(&fuera, &["init", "--quiet", "--bare", "-b", "main"], b"").unwrap();
        let base = repo_de_usar_y_tirar(nombre);
        pon(&base, "a.txt", "uno\n");
        guarda_todo(&base, "El primero");
        en_bruto(&base, &["remote", "add", "origin", &fuera.to_string_lossy()], b"").unwrap();
        (base, fuera)
    }

    fn guarda(base: &Path, dice: &str) {
        pon(base, "a.txt", dice);
        guarda_todo(base, dice);
    }

    fn alli(fuera: &Path, rama: &str) -> Option<String> {
        dice(fuera, &["log", "-1", "--format=%s", rama])
    }

    #[test]
    fn se_sube_la_rama_y_se_sabe_lo_que_falta() {
        let (base, fuera) = con_uno_de_fuera("subir");
        guarda(&base, "El segundo");
        let rama = mira(&base);
        let destino = rama.destino.clone().unwrap();
        assert_eq!((rama.nombre.as_deref(), rama.sin_subir, rama.sin_bajar), (Some("main"), 2, 0));
        assert_eq!(rama.dicen, ["El segundo", "El primero"]);
        assert!(destino.es_nueva && destino.rama == "main" && destino.remoto == "origin", "{destino:?}");
        sube(&base, &rama, &EnCurso::default()).unwrap();
        assert_eq!(alli(&fuera, "main").as_deref(), Some("El segundo"));
        let rama = mira(&base);
        assert!(rama.sin_subir == 0 && !rama.destino.unwrap().es_nueva);
        assert_eq!(dice(&base, &["config", "branch.main.merge"]).as_deref(), Some("refs/heads/main"));
        guarda(&base, "El tercero");
        assert_eq!((mira(&base).sin_subir, mira(&base).dicen), (1, vec!["El tercero".into()]));
    }

    #[test]
    fn sube_lo_que_se_ha_ensenado_y_no_lo_que_llegue_despues() {
        let (base, fuera) = con_uno_de_fuera("subir-justo");
        let rama = mira(&base);
        guarda(&base, "Esto lo acaba de guardar una IA");
        sube(&base, &rama, &EnCurso::default()).unwrap();
        assert_eq!(alli(&fuera, "main").as_deref(), Some("El primero"));
        assert_eq!(mira(&base).sin_subir, 1);
    }

    #[test]
    fn una_rama_nueva_sube_con_su_nombre_aunque_salga_de_la_principal() {
        let (base, fuera) = con_uno_de_fuera("subir-rama");
        sube(&base, &mira(&base), &EnCurso::default()).unwrap();
        // Así las hacen otros programas: siguiendo a «origin/main».
        en_bruto(&base, &["switch", "--quiet", "--track", "--create", "arreglo", "origin/main"], b"").unwrap();
        guarda(&base, "El arreglo");
        let rama = mira(&base);
        let destino = rama.destino.clone().unwrap();
        assert_eq!((destino.rama.as_str(), destino.es_nueva, rama.sin_subir), ("arreglo", true, 1));
        sube(&base, &rama, &EnCurso::default()).unwrap();
        assert_eq!((alli(&fuera, "main").as_deref(), alli(&fuera, "arreglo").as_deref()), (Some("El primero"), Some("El arreglo")));
    }

    #[test]
    fn lo_de_otro_no_se_pisa_nunca() {
        let (base, fuera) = con_uno_de_fuera("subir-choca");
        sube(&base, &mira(&base), &EnCurso::default()).unwrap();
        let otro = Carpeta::nueva("otro clon");
        en_bruto(&otro, &["clone", "--quiet", &fuera.to_string_lossy(), "."], b"").unwrap();
        for (cual, vale) in [("user.name", "Otro"), ("user.email", "otro@example.com"), ("core.autocrlf", "false")] {
            en_bruto(&otro, &["config", cual, vale], b"").unwrap();
        }
        pon(&otro, "b.txt", "b\n");
        guarda_todo(&otro, "Lo de otro");
        en_bruto(&otro, &["push", "--quiet"], b"").unwrap();

        // Aún no se sabe nada de eso: hasta que no se pregunta, no.
        assert_eq!(mira(&base).sin_bajar, 0);
        guarda(&base, "Lo mío");
        let error = sube(&base, &mira(&base), &EnCurso::default()).unwrap_err().to_string();
        assert!(error.contains("no se han pisado"), "{error}");
        assert_eq!(alli(&fuera, "main").as_deref(), Some("Lo de otro"));

        let destino = mira(&base).destino.unwrap();
        pregunta(&base, &destino, &EnCurso::default()).unwrap();
        let rama = mira(&base);
        assert_eq!((rama.sin_subir, rama.sin_bajar, rama.mirado.is_some()), (1, 1, true));
        assert!(baja(&base, &destino).unwrap_err().to_string().contains("hay que mezclarlos"));

        // Sin nada mío por medio, se trae sin más; y si pisara algo sin guardar, no.
        en_bruto(&base, &["reset", "--quiet", "--hard", "HEAD~1"], b"").unwrap();
        pon(&base, "b.txt", "mío, sin guardar\n");
        assert!(baja(&base, &destino).unwrap_err().to_string().contains("sin guardar"));
        assert_eq!(pendiente(&base), ["?? b.txt"]);
        std::fs::remove_file(base.join("b.txt")).unwrap();
        baja(&base, &destino).unwrap();
        assert_eq!((mira(&base).sin_bajar, base.join("b.txt").exists()), (0, true));
    }

    #[test]
    fn se_dice_lo_que_diga_el_proyecto_si_no_deja_subir() {
        let (base, fuera) = con_uno_de_fuera("subir-gancho");
        pon(&base, ".git/hooks/pre-push", "#!/bin/sh\necho 'Faltan las pruebas' >&2\nexit 1\n");
        let error = sube(&base, &mira(&base), &EnCurso::default()).unwrap_err().to_string();
        assert!(error.contains("Faltan las pruebas"), "{error}");
        assert_eq!(alli(&fuera, "main"), None);
    }

    #[test]
    fn se_puede_parar_a_medias() {
        let (base, _fuera) = con_uno_de_fuera("subir-para");
        let empezado = carpeta_git(&base).join("empezado");
        pon(&base, ".git/hooks/pre-push", "#!/bin/sh\necho > .git/empezado\nsleep 20\n");
        let (rama, en_curso, desde) = (mira(&base), EnCurso::default(), std::time::Instant::now());
        let error = std::thread::scope(|a_la_vez| {
            let sube = a_la_vez.spawn(|| sube(&base, &rama, &en_curso));
            while !empezado.exists() && desde.elapsed().as_secs() < 15 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            en_curso.corta();
            sube.join().unwrap().unwrap_err().to_string()
        });
        assert_eq!(error, super::CORTADO);
        assert!(desde.elapsed().as_secs() < 18);
    }

    #[test]
    fn sin_otro_sitio_o_sin_nada_guardado_no_hay_que_subir() {
        let base = repo_de_usar_y_tirar("sin-fuera");
        let rama = mira(&base);
        assert_eq!((rama.nombre.as_deref(), rama.ultimo, rama.destino), (Some("main"), None, None));
        pon(&base, "a.txt", "a\n");
        guarda_todo(&base, "a");
        en_bruto(&base, &["checkout", "--quiet", "--detach"], b"").unwrap();
        let rama = mira(&base);
        assert!(rama.nombre.is_none() && rama.ultimo.is_some());
        sube(&base, &rama, &EnCurso::default()).unwrap_err();
    }

    #[test]
    fn se_crea_una_rama_con_lo_que_haya_sin_guardar() {
        let (base, _fuera) = con_uno_de_fuera("crea");
        pon(&base, "a.txt", "a medias\n");
        assert_eq!(crea(&base, "  Arreglo de la cuenta ").unwrap(), "Arreglo-de-la-cuenta");
        assert_eq!((mira(&base).nombre.as_deref(), pendiente(&base)), (Some("Arreglo-de-la-cuenta"), vec![" M a.txt".into()]));
        assert!(crea(&base, "Arreglo de la cuenta").unwrap_err().to_string().contains("Ya hay una rama"));
        assert!(crea(&base, " ").unwrap_err().to_string().contains("Falta"));
        assert_eq!(nombre_de_rama("ana/ñandú: ¿va?"), "ana/ñandú-¿va");
        assert_eq!(nombre_de_rama("..//a..b.lock"), "a.b");
    }

    #[test]
    fn la_direccion_se_dice_corta_y_sin_claves() {
        assert_eq!(sin_cuenta("https://ana:clave@github.com/ana/pan.git"), "https://github.com/ana/pan.git");
        assert_eq!(sin_cuenta("https://github.com/ana/p@n"), "https://github.com/ana/p@n");
        let sitios = [
            "https://github.com/ana/pan.git", "git@github.com:ana/pan.git", "ssh://git@github.com:22/ana/pan", "https://GitHub.com/ana/pan/",
        ];
        for direccion in sitios {
            assert_eq!(sitio(direccion), Some(("github.com".into(), "ana/pan".into())), "{direccion}");
        }
        for carpeta in [r"C:\copias\pan.git", "C:/copias/pan.git", "../pan.git", "file:///C:/pan.git", r"\\casa\pan"] {
            assert_eq!(sitio(carpeta), None, "{carpeta}");
        }
    }

    #[test]
    fn la_pagina_para_que_lo_junten_ya_lleva_la_rama() {
        let en = |direccion: &str, rama: &str| {
            Destino { remoto: "origin".into(), rama: rama.into(), direccion: direccion.into(), es_nueva: false }.para_juntar()
        };
        let dichas = [
            en("git@github.com:ana/pan.git", "ana/ñu").unwrap(),
            en("https://gitlab.com/grupo/sub/pan.git", "ana/a b").unwrap(),
            en("https://gitlab.empresa.es/pan/pan", "a").unwrap(),
            en("https://bitbucket.org/ana/pan.git", "a/b").unwrap(),
        ];
        assert_eq!(dichas, [
            "https://github.com/ana/pan/compare/ana/%C3%B1u?expand=1",
            "https://gitlab.com/grupo/sub/pan/-/merge_requests/new?merge_request%5Bsource_branch%5D=ana%2Fa%20b",
            "https://gitlab.empresa.es/pan/pan/-/merge_requests/new?merge_request%5Bsource_branch%5D=a",
            "https://bitbucket.org/ana/pan/pull-requests/new?source=a%2Fb",
        ]);
        assert_eq!((en("https://git.casa.es/pan", "a"), en(r"C:\pan.git", "a")), (None, None));
    }

    #[test]
    fn lo_que_dice_git_se_cuenta_con_lo_que_hay_que_hacer() {
        let destino = Destino {
            remoto: "origin".into(),
            rama: "main".into(),
            direccion: "https://github.com/ana/pan.git".into(),
            es_nueva: false,
        };
        let casos = [
            ("fatal: could not read Username for 'https://github.com': terminal prompts disabled", "no ha podido entrar en github.com"),
            ("remote: error: GH006: Protected branch update failed", "Crea una rama"),
            ("fatal: unable to access '…': Could not resolve host: github.com", "Mira si tienes conexión"),
            ("!\trefs/heads/main:refs/heads/main\t[rejected] (non-fast-forward)", "no se han pisado"),
            ("To https://github.com/ana/pan\nerror: algo raro\nDone\n", "error: algo raro"),
        ];
        for (dicho, quiere) in casos {
            assert!(porque(dicho, &destino).contains(quiere), "{dicho} → {}", porque(dicho, &destino));
        }
    }
}
