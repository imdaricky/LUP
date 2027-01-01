// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Todo sobre repositorios de mentira. Lo primero que se mira siempre es lo que no puede pasar: que la carpeta de
//! verdad cambie sin querer.

use std::collections::BTreeMap;
use std::fs;

use super::quitar::quita_de;
use super::*;
use crate::repo::pruebas::{Carpeta, guarda_todo, pendiente, pon, repo_de_usar_y_tirar};

/// Un proyecto con de todo: guardado, cambiado, preparado, nuevo, borrado y lo que git no sigue.
fn revuelto(nombre: &str) -> Carpeta {
    let base = repo_de_usar_y_tirar(nombre);
    pon(&base, ".gitignore", ".env\nnode_modules/\n");
    pon(&base, "pan.txt", "uno\ndos\ntres\ncuatro\ncinco\nseis\nsiete\nocho\n");
    pon(&base, "src/con espacio y ñ [1].txt", "hola\n");
    pon(&base, "se borra.txt", "adiós\n");
    pon(&base, "guion.sh", "echo uno\necho dos\n");
    guarda_todo(&base, "primero");
    pon(&base, "preparado.txt", "a medias de guardar\n");
    git(&base, &["add", "preparado.txt"]);
    pon(&base, "pan.txt", "uno\ndos\ntres\ncuatro\ncinco\nseis\nsiete\nocho y nueve\n");
    pon(&base, "nuevo ñ/sin seguir.txt", "nuevo\n");
    fs::remove_file(base.join("se borra.txt")).unwrap();
    fs::write(base.join("foto.bin"), [0, 159, 146, 150, 0, 13, 10, 255]).unwrap();
    pon(&base, ".env", "CLAVE=de mentira\n");
    pon(&base, "node_modules/algo/index.js", "1\n");
    base
}

pub(super) fn git(base: &Path, argumentos: &[&str]) -> String {
    Git::en(base).texto(argumentos).unwrap()
}

/// Todo lo que hay en una carpeta, letra por letra.
fn huella(base: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut todo = BTreeMap::new();
    let mut quedan = vec![base.to_path_buf()];
    while let Some(carpeta) = quedan.pop() {
        for dentro in fs::read_dir(carpeta).unwrap().map(|uno| uno.unwrap().path()) {
            let ruta = dentro.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            // Lo que se apunta en git aparte de lo suyo: objetos sueltos, las copias y sus ramas.
            let de_lup = [".git/objects", ".git/worktrees", ".git/lup", ".git/refs/lup"].contains(&ruta.as_str());
            if de_lup || ruta.ends_with("heads/lup") {
                continue;
            }
            if dentro.is_dir() {
                // En git una carpeta vacía no quiere decir nada.
                if !ruta.starts_with(".git") {
                    todo.insert(ruta, vec![]);
                }
                quedan.push(dentro);
            } else {
                todo.insert(ruta, fs::read(dentro).unwrap());
            }
        }
    }
    todo
}

/// Lo mismo sin mirar dentro de git.
fn archivos(base: &Path) -> BTreeMap<String, Vec<u8>> {
    huella(base).into_iter().filter(|(ruta, _)| ruta != ".git" && !ruta.starts_with(".git/")).collect()
}

/// Una que no existe, para lo que solo la cuenta.
pub fn de_mentira(de: &str, encargo: u64) -> Copia {
    let nombre = format!("{}-{encargo}", de.to_lowercase());
    Copia {
        raiz: Path::new(r"C:\copias\pan").join(&nombre),
        prefijo: String::new(),
        proyecto: r"C:\pan".into(),
        rama: format!("{MARCA}/{nombre}"),
        base: "0ff3bbb".into(),
        encargo,
        titulo: "La carta de otoño".into(),
        de: de.into(),
        ocupa: 0,
        a_medias: false,
        llevada: None,
        hilos: vec![],
        sin_leer: vec![],
        vienen: vec![],
        puerto: None,
    }
}

/// La misma, con sus cambios ya en la carpeta de verdad.
pub fn llevada(copia: Copia) -> Copia {
    let de = |cual: &str| cual.to_string();
    let llevada = Llevada {
        antes: de("a"),
        despues: de("b"),
        habia: de("a"),
        copia: de("c"),
        archivos: 1,
        sin: vec![],
        sin_leer: vec![],
    };
    Copia { llevada: Some(llevada), ..copia }
}

pub fn con_dentro(sin_llevar: usize, fuera_de_git: &[&str]) -> Dentro {
    let fuera_de_git = fuera_de_git.iter().map(ToString::to_string).collect();
    Dentro { sello: "4b825dc".into(), sin_llevar, fuera_de_git, ..Default::default() }
}

/// Un sitio para las copias, aparte del proyecto.
pub(super) fn otro_sitio(nombre: &str) -> Carpeta {
    Carpeta::nueva(&format!("copias-{nombre}"))
}

pub(super) fn copias(sitio: &Carpeta, proyecto: &Path, para: &[&str]) -> Vec<Copia> {
    let copias = prepara_en(sitio, proyecto, para, "Pon un pan nuevo", 7, false).unwrap();
    haz(&copias, |_| {}).unwrap();
    copias.into_iter().map(|copia| Copia { a_medias: false, ..copia }).collect()
}

fn una(nombre: &str) -> (Carpeta, Carpeta, Copia) {
    let (base, sitio) = (revuelto(nombre), otro_sitio(nombre));
    let copia = copias(&sitio, &base, &["Claude"]).remove(0);
    (base, sitio, copia)
}

pub(super) fn lee(base: &Path, ruta: &str) -> String {
    fs::read_to_string(base.join(ruta)).unwrap()
}

fn lleva(copia: &Copia, otra: Option<&Copia>) -> Result<Llevada, NoSePuede> {
    super::lleva(copia, otra).map(|hecho| hecho.llevada.unwrap())
}

fn chocan(dicho: Result<impl std::fmt::Debug, NoSePuede>) -> Vec<String> {
    match dicho {
        Err(NoSePuede::Chocan(archivos)) => archivos,
        otro => panic!("tenía que chocar: {otro:?}"),
    }
}

fn porque(dicho: Result<impl std::fmt::Debug, NoSePuede>) -> String {
    match dicho {
        Err(NoSePuede::Porque(porque)) => porque,
        otro => panic!("no tenía que poderse: {otro:?}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Hacerlas

#[test]
fn hacer_copias_no_cambia_nada_del_proyecto() {
    let (base, sitio) = (revuelto("copias-huella"), otro_sitio("huella"));
    let (antes, ramas) = (huella(&base), git(&base, &["branch", "--format=%(refname:short)"]));
    let dos = copias(&sitio, &base, &["Claude", "OpenCode"]);
    assert_eq!(huella(&base), antes);
    assert_eq!(ramas, "main");
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "lup/claude-1\nlup/opencode-1\nmain");
    // Cada una sale de como estaba la carpeta, con lo que no estaba guardado y sin lo que git no sigue.
    let mut suyo = archivos(&base);
    suyo.retain(|ruta, _| ruta != ".env" && !ruta.starts_with("node_modules"));
    for copia in &dos {
        let nombre = base.file_name().unwrap();
        assert_eq!(copia.raiz, sitio.join(nombre).join(copia.nombre()));
        assert_eq!(archivos(&copia.raiz), suyo);
        assert_eq!(pendiente(&copia.raiz), Vec::<String>::new());
        assert_eq!(mira(copia).unwrap().foto.tocados, []);
    }
    assert_eq!((dos[0].nombre(), dos[1].nombre()), ("claude-1", "opencode-1"));
}

/// En Windows git suele cambiar los finales de línea al escribir. En la copia tienen que quedar como aquí.
#[test]
fn los_finales_de_linea_quedan_como_estaban() {
    let (base, sitio) = (repo_de_usar_y_tirar("copias-finales"), otro_sitio("finales"));
    git(&base, &["config", "core.autocrlf", "true"]);
    pon(&base, "guion.sh", "echo uno\necho dos\n");
    pon(&base, "de windows.txt", "uno\r\ndos\r\n");
    guarda_todo(&base, "primero");
    let copia = copias(&sitio, &base, &["Claude"]).remove(0);
    assert_eq!(archivos(&copia.raiz), archivos(&base));
    assert_eq!(mira(&copia).unwrap().foto.tocados, []);
    // Y al volver, igual.
    pon(&copia.raiz, "guion.sh", "echo uno\necho tres\n");
    pon(&copia.raiz, "de windows.txt", "uno\r\ntres\r\n");
    lleva(&copia, None).unwrap();
    assert_eq!(lee(&base, "guion.sh"), "echo uno\necho tres\n");
    assert_eq!(lee(&base, "de windows.txt"), "uno\r\ntres\r\n");
}

#[test]
fn sin_nada_guardado_tambien() {
    let (base, sitio) = (repo_de_usar_y_tirar("copias-vacio"), otro_sitio("vacio"));
    pon(&base, "primero.txt", "hola\n");
    let antes = huella(&base);
    let copia = copias(&sitio, &base, &["Claude"]).remove(0);
    assert_eq!(huella(&base), antes);
    pon(&copia.raiz, "segundo.txt", "adiós\n");
    lleva(&copia, None).unwrap();
    assert_eq!(lee(&base, "segundo.txt"), "adiós\n");
    assert_eq!(pendiente(&base), ["?? primero.txt", "?? segundo.txt"]);
}

#[test]
fn si_la_carpeta_es_un_trozo_de_un_proyecto_mas_grande() {
    let (base, sitio) = (repo_de_usar_y_tirar("copias-trozo"), otro_sitio("trozo"));
    pon(&base, "arriba.txt", "arriba\n");
    pon(&base, "partes/la mía/uno.txt", "uno\n");
    guarda_todo(&base, "primero");
    let mia = base.join("partes").join("la mía");
    let copia = copias(&sitio, &mia, &["Claude"]).remove(0);
    assert_eq!(copia.carpeta(), copia.raiz.join("partes").join("la mía"));
    assert_eq!(copia.raiz, sitio.join("la mía").join("claude-1"));
    // La IA puede cambiar también lo de fuera: viene todo.
    pon(&copia.carpeta(), "uno.txt", "otro\n");
    pon(&copia.raiz, "arriba.txt", "más arriba\n");
    assert_eq!(mira(&copia).unwrap().foto.tocados.len(), 2);
    lleva(&copia, None).unwrap();
    assert_eq!((lee(&mia, "uno.txt"), lee(&base, "arriba.txt")), ("otro\n".into(), "más arriba\n".into()));
    // Una que no se sigue no se puede copiar.
    pon(&base, ".gitignore", "aparte/\n");
    pon(&base, "aparte/uno.txt", "uno\n");
    assert_eq!(mira_si_se_puede(&base.join("aparte"), &sitio).unwrap_err(), "git no sigue nada de lo que hay en esta");
}

#[test]
fn dice_por_que_no_se_puede() {
    let sitio = otro_sitio("no");
    let suelta = Carpeta::nueva("copias-suelta");
    assert_eq!(mira_si_se_puede(&suelta, &sitio).unwrap_err(), "esta carpeta no usa git");

    // Un proyecto de git dentro de otro, apuntado en el de fuera: en la copia iría vacío.
    let (dentro, fuera) = (repo_de_usar_y_tirar("copias-dentro"), repo_de_usar_y_tirar("copias-fuera"));
    pon(&dentro, "algo.txt", "algo\n");
    guarda_todo(&dentro, "primero");
    let de_dentro = dentro.to_string_lossy().replace('\\', "/");
    git(&fuera, &["-c", "protocol.file.allow=always", "submodule", "--quiet", "add", &de_dentro, "piezas/motor"]);
    let dicho = mira_si_se_puede(&fuera, &sitio).unwrap_err();
    assert!(dicho.contains("«piezas/motor»"), "{dicho}");

    // A medias de juntar dos ramas.
    let choque = repo_de_usar_y_tirar("copias-choque");
    pon(&choque, "a.txt", "uno\n");
    guarda_todo(&choque, "primero");
    git(&choque, &["switch", "-q", "-c", "otra"]);
    pon(&choque, "a.txt", "dos\n");
    guarda_todo(&choque, "otra");
    git(&choque, &["switch", "-q", "main"]);
    pon(&choque, "a.txt", "tres\n");
    guarda_todo(&choque, "esta");
    Git::en(&choque).texto(&["merge", "otra"]).unwrap_err();
    assert_eq!(mira_si_se_puede(&choque, &sitio).unwrap_err(), "en esta git se ha quedado a medias de juntar cambios");
}

#[test]
fn dice_lo_que_no_va_en_la_copia_y_lo_que_ocupa() {
    let (base, sitio) = (revuelto("copias-cabida"), otro_sitio("cabida"));
    // Una carpeta con su propio git que nadie ha apuntado se queda fuera, y se dice.
    fs::create_dir(base.join("otro proyecto")).unwrap();
    git(&base.join("otro proyecto"), &["init", "-q"]);
    pon(&base, "otro proyecto/suyo.txt", "suyo\n");
    let cabida = mira_si_se_puede(&base, &sitio).unwrap();
    assert_eq!(cabida.sin, [".env", "node_modules", "otro proyecto"]);
    let pesan: usize = archivos(&base)
        .iter()
        .filter(|(ruta, _)| !cabida.sin.iter().any(|sin| ruta.starts_with(sin)))
        .map(|(_, datos)| datos.len())
        .sum();
    assert_eq!(cabida.ocupa, pesan as u64);
    let copia = copias(&sitio, &base, &["Claude"]).remove(0);
    assert!(!copia.raiz.join("otro proyecto").exists());

    let mucho = |ocupa, libre| Cabida { ocupa, libre, ..Default::default() };
    const GB: u64 = 1_000_000_000;
    assert!(mucho(GB, 10 * GB).holgadas(3));
    assert!(mucho(3 * GB, 12 * GB).caben(2) && !mucho(3 * GB, 12 * GB).holgadas(3));
    assert!(!mucho(4 * GB, 12 * GB).caben(3));
}

#[test]
fn cada_encargo_estrena_numero() {
    let (base, sitio, primera) = una("copias-numeros");
    let siguientes = copias(&sitio, &base, &["Claude", "Pi"]);
    let nombres: Vec<&str> = siguientes.iter().map(Copia::nombre).collect();
    assert_eq!((primera.nombre(), nombres), ("claude-1", vec!["claude-2", "pi-2"]));
}

#[test]
fn una_ruta_demasiado_larga_se_dice_antes_de_empezar() {
    let (base, sitio) = (repo_de_usar_y_tirar("copias-largas"), otro_sitio("largas"));
    git(&base, &["config", "core.longpaths", "false"]);
    let largo = format!("{}/{}.txt", "a".repeat(80), "b".repeat(60));
    pon(&base, &largo, "hola\n");
    let hondo = Carpeta(sitio.join("c".repeat(90)));
    let error = prepara_en(&hondo, &base, &["Claude"], "", 1, false).unwrap_err().to_string();
    assert!(error.contains("demasiado larga") && error.contains(&largo), "{error}");
    assert_eq!(git(&base, &["worktree", "list", "--porcelain"]).matches("worktree ").count(), 1);
    // Si en ese git están permitidas, adelante.
    git(&base, &["config", "core.longpaths", "true"]);
    let copia = prepara_en(&hondo, &base, &["Claude"], "", 1, false).unwrap();
    haz(&copia, |_| {}).unwrap();
    assert_eq!(lee(&copia[0].raiz, &largo), "hola\n");
}

/// Un gancho del proyecto podría tocar cualquier cosa.
#[test]
fn no_se_llama_a_los_ganchos() {
    let (base, sitio) = (revuelto("copias-ganchos"), otro_sitio("ganchos"));
    let gancho = "#!/bin/sh\necho tocado > \"$(git rev-parse --git-common-dir)/../tocado.txt\"\n";
    pon(&base, ".git/hooks/post-checkout", gancho);
    let copia = copias(&sitio, &base, &["Claude"]).remove(0);
    assert!(!base.join("tocado.txt").exists() && !copia.raiz.join("tocado.txt").exists());
}

/// Si git falla a mitad de la segunda, tampoco queda la primera.
#[test]
fn si_una_falla_no_queda_ninguna() {
    let (base, sitio) = (revuelto("copias-falla"), otro_sitio("falla"));
    let dos = prepara_en(&sitio, &base, &["Claude", "Pi"], "", 1, false).unwrap();
    // Alguien coge ese nombre de rama justo entonces.
    git(&base, &["branch", "lup/pi-1"]);
    let antes = huella(&base);
    let error = haz(&dos, |_| {}).unwrap_err().to_string();
    assert!(error.starts_with("No se ha podido hacer la copia para Pi"), "{error}");
    assert_eq!(huella(&base), antes);
    assert!(dos.iter().all(|copia| !copia.raiz.exists()));
    assert_eq!(git(&base, &["worktree", "list", "--porcelain"]).matches("worktree ").count(), 1);
    // Y la rama que no era suya sigue.
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "lup/pi-1\nmain");
}

/// Git se corta mientras escribe los archivos, como con el disco lleno.
#[test]
fn si_git_se_corta_escribiendo_no_queda_nada() {
    let (base, sitio) = (revuelto("copias-corta"), otro_sitio("corta"));
    pon(&base, ".gitattributes", "*.roto filter=roto\n");
    pon(&base, "algo.roto", "algo\n");
    git(&base, &["config", "filter.roto.clean", "cat"]);
    git(&base, &["config", "filter.roto.smudge", "false"]);
    git(&base, &["config", "filter.roto.required", "true"]);
    let copia = prepara_en(&sitio, &base, &["Claude"], "", 1, false).unwrap();
    let antes = huella(&base);
    haz(&copia, |_| {}).unwrap_err();
    assert_eq!(huella(&base), antes);
    assert!(!copia[0].raiz.exists());
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "main");
}

/// Si Lup se cierra mientras la hace, al volver se deshace.
#[test]
fn una_a_medias_se_deshace() {
    let (base, sitio) = (revuelto("copias-medias"), otro_sitio("medias"));
    let antes = huella(&base);
    let copia = prepara_en(&sitio, &base, &["Claude"], "", 1, false).unwrap().remove(0);
    // Aún no se había empezado.
    deshaz(&copia).unwrap();
    haz_una(&copia).unwrap();
    fs::remove_file(copia.raiz.join("pan.txt")).unwrap();
    deshaz(&copia).unwrap();
    assert!(!copia.raiz.exists());
    assert_eq!(huella(&base), antes);
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "main");
}

// ---------------------------------------------------------------------------------------------
// Compararlas

#[test]
fn cuenta_lo_que_ha_cambiado_este_guardado_o_no() {
    let (_base, _sitio, copia) = una("copias-cuenta");
    pon(&copia.raiz, "pan.txt", "uno\ndos\ntres y medio\ncuatro\ncinco\nseis\nsiete\nocho y nueve\n");
    guarda_todo(&copia.raiz, "La IA también guarda en git");
    fs::remove_file(copia.raiz.join("guion.sh")).unwrap();
    pon(&copia.raiz, "ñandú nuevo.txt", "uno\ndos\n");
    fs::rename(copia.raiz.join("nuevo ñ/sin seguir.txt"), copia.raiz.join("mudado.txt")).unwrap();
    fs::write(copia.raiz.join("foto.bin"), [0, 1, 2, 3]).unwrap();
    let su_indice = PathBuf::from(git(&copia.raiz, &["rev-parse", "--absolute-git-dir"])).join("index");
    let antes = fs::read(&su_indice).unwrap();

    let comparada = mira(&copia).unwrap();
    let mut tocados: Vec<(String, Estado)> =
        comparada.foto.tocados.iter().map(|tocado| (tocado.ruta.clone(), tocado.estado)).collect();
    tocados.sort_by(|una, otra| una.0.cmp(&otra.0));
    let quiere = [
        ("foto.bin", Estado::Cambiado),
        ("guion.sh", Estado::Borrado),
        ("mudado.txt", Estado::Movido),
        ("pan.txt", Estado::Cambiado),
        ("ñandú nuevo.txt", Estado::Nuevo),
    ];
    assert_eq!(tocados, quiere.map(|(ruta, estado)| (ruta.to_string(), estado)));
    assert_eq!(comparada.cuentas["pan.txt"], (1, 1));
    assert_eq!(comparada.cuentas["ñandú nuevo.txt"], (2, 0));
    assert_eq!(comparada.cuentas["guion.sh"], (0, 2));
    assert_eq!(comparada.total(), (3, 3));
    let parche = |ruta: &str| {
        let tocado = comparada.foto.tocados.iter().find(|tocado| tocado.ruta == ruta).unwrap();
        comparada.parche(tocado).map(|parche| String::from_utf8(parche).unwrap()).map_err(|error| error.to_string())
    };
    assert!(parche("pan.txt").unwrap().contains("-tres\n+tres y medio\n"));
    assert!(parche("ñandú nuevo.txt").unwrap().contains("+uno\n+dos"));
    assert!(parche("guion.sh").unwrap().contains("-echo uno\n"));
    parche("foto.bin").unwrap_err();
    // Mirar no toca el índice de la copia: la IA puede estar usándolo.
    assert_eq!(fs::read(&su_indice).unwrap(), antes);
}

#[test]
fn si_alguien_la_ha_borrado_lo_dice() {
    let (base, sitio, copia) = una("copias-borrada");
    fs::remove_dir_all(&copia.raiz).unwrap();
    assert_eq!(mira(&copia).err().unwrap().to_string(), YA_NO_ESTA);
    let antes = huella(&base);
    assert_eq!(porque(lleva(&copia, None)), YA_NO_ESTA);
    assert_eq!(huella(&base), antes);
    // Y se puede quitar lo que quede apuntado.
    let visto = que_lleva(&copia).unwrap();
    assert_eq!(visto, Dentro::default());
    assert_eq!(quita_de(&sitio, &copia, &visto).unwrap(), None);
    assert_eq!(git(&base, &["worktree", "list", "--porcelain"]).matches("worktree ").count(), 1);
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "main");
}

/// Si lo que falta es solo su git, en esa carpeta contestaría el proyecto de más arriba: no se le puede preguntar.
#[test]
fn una_sin_su_git_no_se_confunde_con_la_de_arriba() {
    let base = revuelto("copias-huerfana");
    // Las copias, dentro del proyecto, para que haya uno más arriba.
    let sitio = Carpeta(base.join("node_modules").join("copias"));
    let copia = copias(&sitio, &base, &["Claude"]).remove(0);
    fs::remove_file(copia.raiz.join(".git")).unwrap();
    pon(&copia.raiz, "de la IA.txt", "importante\n");
    let antes = huella(&base);
    assert!(mira(&copia).err().unwrap().to_string().contains("ya no reconoce esta copia"));
    assert!(porque(lleva(&copia, None)).contains("ya no reconoce esta copia"));
    // Quitarla la olvida, pero la carpeta se queda: Lup no borra a mano.
    let visto = que_lleva(&copia).unwrap();
    assert_eq!(quita_de(&sitio, &copia, &visto).unwrap(), Some(copia.raiz.clone()));
    assert_eq!(huella(&base), antes);
}

// ---------------------------------------------------------------------------------------------
// Quedarse con una

#[test]
fn lleva_los_cambios_y_los_deja_sin_guardar() {
    let (base, _sitio, copia) = una("copias-lleva");
    pon(&copia.raiz, "pan.txt", "cero\nuno\ndos\ntres\ncuatro\ncinco\nseis\nsiete\nocho y nueve\n");
    guarda_todo(&copia.raiz, "La IA lo ha guardado en su rama");
    pon(&copia.raiz, "carpeta nueva/más ñ.txt", "nuevo\n");
    fs::remove_file(copia.raiz.join("guion.sh")).unwrap();
    fs::rename(copia.raiz.join("src/con espacio y ñ [1].txt"), copia.raiz.join("mudado.txt")).unwrap();
    fs::write(copia.raiz.join("foto.bin"), [9, 0, 13, 10, 9]).unwrap();
    pon(&copia.raiz, ".env", "la IA se ha hecho el suyo\n");
    let git_antes = |base: &Path| -> BTreeMap<String, Vec<u8>> {
        huella(base).into_iter().filter(|(ruta, _)| ruta.starts_with(".git/")).collect()
    };
    let (dentro_de_git, mut quiere) = (git_antes(&base), archivos(&copia.raiz));

    let llevada = lleva(&copia, None).unwrap();
    assert_eq!((llevada.archivos, llevada.sin), (6, vec![".env".to_string()]));
    // Todo como en la copia, y lo que git no sigue, como estaba.
    let mut hay = archivos(&base);
    assert_eq!(hay.remove(".env").unwrap(), b"CLAVE=de mentira\n");
    hay.retain(|ruta, _| !ruta.starts_with("node_modules"));
    quiere.remove(".env");
    // Al mudar su único archivo, en la copia `src` se ha quedado vacía. En la carpeta de verdad se va, como con git.
    assert_eq!(quiere.remove("src"), Some(vec![]));
    assert_eq!(hay, quiere);
    // Ni un guardado, ni una rama, ni lo que estaba preparado.
    assert_eq!(git_antes(&base), dentro_de_git);
    assert!(pendiente(&base).contains(&"A  preparado.txt".to_string()));
    assert!(pendiente(&base).contains(&"?? carpeta nueva/más ñ.txt".to_string()));
}

#[test]
fn se_junta_con_lo_que_se_haya_hecho_mientras() {
    let (base, _sitio, copia) = una("copias-junta");
    pon(&copia.raiz, "pan.txt", "UNO\ndos\ntres\ncuatro\ncinco\nseis\nsiete\nocho y nueve\n");
    pon(&base, "pan.txt", "uno\ndos\ntres\ncuatro\ncinco\nseis\nsiete\nOCHO\n");
    pon(&base, "mío.txt", "hecho mientras tanto\n");
    guarda_todo(&base, "Y además lo he guardado");
    assert_eq!(lleva(&copia, None).unwrap().archivos, 1);
    assert_eq!(lee(&base, "pan.txt"), "UNO\ndos\ntres\ncuatro\ncinco\nseis\nsiete\nOCHO\n");
    assert_eq!(lee(&base, "mío.txt"), "hecho mientras tanto\n");
    assert_eq!(pendiente(&base), [" M pan.txt"]);
}

#[test]
fn si_choca_no_toca_nada_y_dice_donde() {
    let (base, _sitio, copia) = una("copias-choca");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    pon(&copia.raiz, "este sí cabría.txt", "nuevo\n");
    fs::remove_file(copia.raiz.join("src/con espacio y ñ [1].txt")).unwrap();
    pon(&base, "pan.txt", "mío\n");
    pon(&base, "src/con espacio y ñ [1].txt", "mío también\n");
    let antes = huella(&base);
    let mut dicho = chocan(lleva(&copia, None));
    dicho.sort();
    assert_eq!(dicho, ["pan.txt", "src/con espacio y ñ [1].txt"]);
    assert_eq!(huella(&base), antes);
}

/// Git no sabe nada de un `.env`: lo pisaría sin avisar.
#[test]
fn no_pisa_lo_que_git_no_sigue() {
    let (base, _sitio, copia) = una("copias-claves");
    pon(&copia.raiz, ".gitignore", "node_modules/\n");
    pon(&copia.raiz, ".env", "CLAVE=la de la IA\n");
    let antes = huella(&base);
    assert_eq!(chocan(lleva(&copia, None)), [".env"]);
    assert_eq!(huella(&base), antes);
}

/// Con otras mayúsculas, para Windows es el mismo archivo.
#[test]
fn ni_uno_que_solo_cambia_en_las_mayusculas() {
    let (base, _sitio, copia) = una("copias-mayusculas");
    pon(&copia.raiz, "Notas.txt", "de la IA\n");
    pon(&base, "notas.txt", "mías\n");
    let antes = huella(&base);
    assert_eq!(chocan(lleva(&copia, None)), ["Notas.txt"]);
    assert_eq!(huella(&base), antes);
}

/// Un archivo que otro programa tiene cogido no se deja cambiar: se vuelve atrás del todo.
#[test]
fn si_un_archivo_esta_cogido_se_queda_como_estaba() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let (base, _sitio, copia) = una("copias-cogido");
    fs::remove_file(copia.raiz.join("guion.sh")).unwrap();
    pon(&copia.raiz, "otra/carpeta/nueva.txt", "nueva\n");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    pon(&copia.raiz, "src/con espacio y ñ [1].txt", "de la IA\n");
    let antes = huella(&base);
    // Se deja leer, pero no mover: como un programa que lo tiene abierto.
    let cogido = fs::File::options().read(true).share_mode(1).open(base.join("src/con espacio y ñ [1].txt")).unwrap();
    let dicho = porque(lleva(&copia, None));
    drop(cogido);
    assert!(dicho.contains("src/con espacio y ñ [1].txt"), "{dicho}");
    assert_eq!(huella(&base), antes);
    lleva(&copia, None).unwrap();
    assert_eq!(lee(&base, "otra/carpeta/nueva.txt"), "nueva\n");
}

/// A git se le puede decir que no mire un archivo, para tener uno distinto sin que se note. Aquí se nota.
#[test]
fn no_pisa_lo_que_a_git_se_le_ha_dicho_que_no_mire() {
    let (base, sitio) = (revuelto("copias-marcas"), otro_sitio("marcas"));
    for (marca, ruta) in [("--skip-worktree", "guion.sh"), ("--assume-unchanged", "src/con espacio y ñ [1].txt")] {
        git(&base, &["update-index", marca, ruta]);
        pon(&base, ruta, "solo en mi ordenador\n");
    }
    let copia = copias(&sitio, &base, &["Claude"]).remove(0);
    assert_eq!(lee(&copia.raiz, "guion.sh"), "solo en mi ordenador\n");
    pon(&base, "guion.sh", "y ahora otra cosa\n");
    pon(&copia.raiz, "guion.sh", "de la IA\n");
    let antes = huella(&base);
    assert_eq!(chocan(lleva(&copia, None)), ["guion.sh"]);
    assert_eq!(huella(&base), antes);
}

#[test]
fn lo_que_no_se_puede_llevar_se_dice() {
    let (base, _sitio, copia) = una("copias-otro-git");
    fs::create_dir(copia.raiz.join("clonado")).unwrap();
    git(&copia.raiz.join("clonado"), &["init", "-q"]);
    pon(&copia.raiz, "clonado/algo.txt", "algo\n");
    let antes = huella(&base);
    assert!(porque(lleva(&copia, None)).contains("«clonado»"));
    assert_eq!(huella(&base), antes);
}

#[test]
fn se_puede_deshacer() {
    let (base, _sitio, mut copia) = una("copias-deshacer");
    let antes = archivos(&base);
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    pon(&copia.raiz, "una/nueva.txt", "nueva\n");
    fs::remove_file(copia.raiz.join("guion.sh")).unwrap();
    fs::write(copia.raiz.join("foto.bin"), [1, 0, 1]).unwrap();
    copia.llevada = Some(lleva(&copia, None).unwrap());
    // Git limpia lo que no tiene nombre: esto lo tiene.
    git(&base, &["-c", "gc.pruneExpire=now", "gc", "--quiet"]);
    pon(&base, "hecho después.txt", "mío\n");
    assert_eq!(devuelve(&copia).unwrap().se_queda, ["hecho después.txt"]);
    let mut quiere = antes;
    quiere.insert("hecho después.txt".into(), b"m\xc3\xado\n".to_vec());
    assert_eq!(archivos(&base), quiere);

    // Si después se ha tocado lo mismo, no se deshace a medias.
    copia.llevada = None;
    copia.llevada = Some(lleva(&copia, None).unwrap());
    pon(&base, "pan.txt", "de la IA, y arreglado por mí\n");
    let antes = huella(&base);
    assert_eq!(chocan(devuelve(&copia)), ["pan.txt"]);
    assert_eq!(huella(&base), antes);
}

#[test]
fn se_cambia_una_por_otra_de_una_vez() {
    let (base, sitio) = (revuelto("copias-cambiar"), otro_sitio("cambiar"));
    let al_principio = archivos(&base);
    let mut dos = copias(&sitio, &base, &["Claude", "Pi"]);
    pon(&dos[0].raiz, "pan.txt", "de Claude\n");
    pon(&dos[0].raiz, "solo de Claude.txt", "suyo\n");
    pon(&dos[1].raiz, "pan.txt", "de Pi\n");
    pon(&dos[1].raiz, "solo de Pi.txt", "suyo\n");
    dos[0].llevada = Some(lleva(&dos[0], None).unwrap());
    pon(&base, "mío.txt", "hecho entre medias\n");
    let segunda = lleva(&dos[1], Some(&dos[0])).unwrap();
    assert_eq!(lee(&base, "pan.txt"), "de Pi\n");
    assert!(base.join("solo de Pi.txt").exists() && !base.join("solo de Claude.txt").exists());
    dos[0].llevada = None;
    dos[1].llevada = Some(segunda);
    // Y al deshacer la segunda no vuelve la primera: queda como al principio.
    devuelve(&dos[1]).unwrap();
    let mut quiere = al_principio;
    quiere.insert("mío.txt".into(), "hecho entre medias\n".into());
    assert_eq!(archivos(&base), quiere);
}

// ---------------------------------------------------------------------------------------------
// Quitarlas

#[test]
fn quita_solo_la_suya_y_dice_lo_que_se_pierde() {
    let (base, sitio) = (revuelto("copias-quita"), otro_sitio("quita"));
    let antes = huella(&base);
    let dos = copias(&sitio, &base, &["Claude", "Pi"]);
    pon(&dos[0].raiz, "pan.txt", "de la IA\n");
    pon(&dos[0].raiz, "node_modules/otro/index.js", "2\n");
    let visto = que_lleva(&dos[0]).unwrap();
    assert_eq!((visto.sin_llevar, visto.fuera_de_git.clone()), (1, vec!["node_modules".to_string()]));
    // Si sigue trabajando después de haberlo mirado, no se quita.
    pon(&dos[0].raiz, "a última hora.txt", "algo\n");
    assert!(quita_de(&sitio, &dos[0], &visto).unwrap_err().to_string().contains("ha cambiado"));
    assert!(dos[0].raiz.exists());
    assert_eq!(quita_de(&sitio, &dos[0], &que_lleva(&dos[0]).unwrap()).unwrap(), None);
    assert!(!dos[0].raiz.exists() && dos[1].raiz.join("pan.txt").exists());
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "lup/pi-1\nmain");
    quita_de(&sitio, &dos[1], &que_lleva(&dos[1]).unwrap()).unwrap();
    assert_eq!(huella(&base), antes);
}

#[test]
fn lo_que_ya_esta_en_la_carpeta_no_cuenta_como_perdido() {
    let (base, sitio, mut copia) = una("copias-quita-llevada");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    copia.llevada = Some(lleva(&copia, None).unwrap());
    assert_eq!(que_lleva(&copia).unwrap().sin_llevar, 0);
    pon(&copia.raiz, "después.txt", "algo más\n");
    assert_eq!(que_lleva(&copia).unwrap().sin_llevar, 1);
    quita_de(&sitio, &copia, &que_lleva(&copia).unwrap()).unwrap();
    // Lo llevado se queda, y de lo apuntado para deshacerlo no queda nada.
    assert_eq!(lee(&base, "pan.txt"), "de la IA\n");
    assert_eq!(git(&base, &["for-each-ref", "refs/lup"]), "");
    assert_eq!(fs::read_dir(base.join(".git/lup")).unwrap().count(), 0);
}

#[test]
fn no_quita_lo_que_no_es_suyo() {
    let (base, sitio, copia) = una("copias-ajenas");
    // Otra copia de git que se ha hecho la persona, en su sitio y con su rama.
    let suya = Carpeta(base.with_extension("de la persona"));
    git(&base, &["worktree", "add", "-q", "-b", "mía", &suya.to_string_lossy()]);
    pon(&suya, "importante.txt", "algo\n");
    let no_se_deja = |falsa: Copia| {
        let visto = que_lleva(&falsa).unwrap();
        let error = quita_de(&sitio, &falsa, &visto).unwrap_err().to_string();
        assert!(error.contains("no la ha hecho Lup"), "{error}");
    };
    let falsa = |raiz: PathBuf, rama: &str| Copia { raiz, rama: rama.into(), ..copia.clone() };
    no_se_deja(falsa(suya.to_path_buf(), "mía"));
    no_se_deja(falsa(suya.to_path_buf(), "lup/claude-1"));
    no_se_deja(falsa(base.to_path_buf(), "lup/claude-1"));
    no_se_deja(falsa(sitio.to_path_buf(), "lup/claude-1"));
    no_se_deja(falsa(copia.raiz.join("..").join("..").join("..").join(suya.file_name().unwrap()), "lup/claude-1"));
    // Una carpeta cualquiera que alguien haya dejado entre las copias: se olvida, pero se queda.
    let ajena = falsa(sitio.join("ajena"), "lup/ajena");
    pon(&ajena.raiz, "importante.txt", "algo\n");
    assert_eq!(quita_de(&sitio, &ajena, &que_lleva(&ajena).unwrap()).unwrap(), Some(ajena.raiz.clone()));
    assert!(suya.join("importante.txt").exists() && ajena.raiz.join("importante.txt").exists());
    assert!(copia.raiz.exists() && base.join("pan.txt").exists());
}

#[test]
fn si_algo_la_tiene_abierta_no_se_empieza_a_quitar() {
    let (_base, sitio, copia) = una("copias-abierta");
    let antes = archivos(&copia.raiz);
    // Un terminal abierto en ella.
    let mut dentro = crate::motor::orden_sin_ventana("ping".as_ref())
        .args(["-n", "60", "127.0.0.1"])
        .current_dir(&copia.raiz)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let dicho = quita_de(&sitio, &copia, &que_lleva(&copia).unwrap());
    let quedan = archivos(&copia.raiz);
    dentro.kill().unwrap();
    dentro.wait().unwrap();
    assert!(dicho.unwrap_err().to_string().contains("tiene abierta"));
    assert_eq!(quedan, antes);
}

/// Si la persona se ha puesto en esa rama en su carpeta, no se le quita de debajo.
#[test]
fn no_quita_la_rama_si_alguien_esta_en_ella() {
    let (base, sitio, copia) = una("copias-rama");
    git(&copia.raiz, &["switch", "-q", "--detach"]);
    git(&base, &["stash", "-q", "--include-untracked"]);
    git(&base, &["switch", "-q", &copia.rama]);
    quita_de(&sitio, &copia, &que_lleva(&copia).unwrap()).unwrap();
    assert!(!copia.raiz.exists());
    assert_eq!(git(&base, &["branch", "--show-current"]), copia.rama);
}
