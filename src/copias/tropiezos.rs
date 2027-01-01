// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se tuerce de verdad en un ordenador: archivos que no se dejan leer, rutas larguísimas, cortes a mitad y
//! una IA que toca git por su cuenta. Nada de eso puede bloquear lo demás ni llevarse nada sin decirlo.

use std::fs;
use std::os::windows::fs::OpenOptionsExt as _;

use super::llevar::Repaso;
use super::pruebas::*;
use super::quitar::quita_de;
use super::*;
use crate::repo::pruebas::{Carpeta, enlaza, guarda_todo, pendiente, pon, repo_de_usar_y_tirar};

/// Un proyecto pequeño y una copia suya. El sitio va lo último: se borra cuando ya no hace falta.
fn sencilla(nombre: &str) -> (Carpeta, Carpeta, Copia) {
    let (base, sitio) = (repo_de_usar_y_tirar(nombre), otro_sitio(nombre));
    pon(&base, "pan.txt", "uno\ndos\ntres\n");
    pon(&base, "notas.txt", "mías\n");
    guarda_todo(&base, "primero");
    let copia = copias(&sitio, &base, &["Claude"]).remove(0);
    (base, sitio, copia)
}

/// La ruta tal cual para Windows: así se puede crear un «nul» de verdad, como hace Git Bash con «algo > nul».
fn tal_cual(ruta: &Path) -> PathBuf {
    PathBuf::from(format!(r"\\?\{}", ruta.display()))
}

/// Como lo tiene cogido Word: nadie más puede ni leerlo.
fn coge(ruta: &Path) -> fs::File {
    fs::File::options().read(true).write(true).share_mode(0).open(ruta).unwrap()
}

/// Una ruta de más de 259 letras dentro de esa carpeta.
fn larga() -> String {
    format!("{}/hondo.txt", vec!["x".repeat(60); 5].join("/"))
}

fn rutas(vista: &Comparada) -> Vec<&str> {
    vista.foto.tocados.iter().map(|tocado| tocado.ruta.as_str()).collect()
}


fn porque(dicho: Result<Hecho, NoSePuede>) -> String {
    match dicho {
        Err(NoSePuede::Porque(porque)) => porque,
        otro => panic!("tenía que decir por qué no: {otro:?}"),
    }
}

fn pon_larga(base: &Path, texto: &str) {
    let ruta = dentro(base, &larga());
    fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    fs::write(ruta, texto).unwrap();
}

// ---------------------------------------------------------------------------------------------
// Archivos que no se dejan leer

#[test]
fn un_archivo_que_no_se_lee_no_bloquea_nada() {
    let (base, sitio, mut copia) = sencilla("tropiezo-nul");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    fs::write(tal_cual(&copia.raiz).join("nul"), "error\n").unwrap();
    pon(&copia.raiz, "node_modules/algo.js", "1\n");
    fs::write(tal_cual(&copia.raiz).join("node_modules").join("nul"), "error\n").unwrap();
    let nombrados = ["node_modules/nul", "nul"];
    let vista = mira(&copia).unwrap();
    assert_eq!((vista.cuentas["pan.txt"], &vista.sin_leer[..]), ((1, 3), &nombrados.map(String::from)[..]));
    copia.llevada = lleva(&copia, None).unwrap().llevada;
    assert_eq!(copia.llevada.as_ref().unwrap().sin_leer, nombrados);
    assert_eq!((lee(&base, "pan.txt").as_str(), base.join("node_modules/algo.js").exists()), ("de la IA\n", true));
    devuelve(&copia).unwrap();
    assert_eq!(lee(&base, "pan.txt"), "uno\ndos\ntres\n");
    let visto = que_lleva(&copia).unwrap();
    assert_eq!(visto.sin_leer, nombrados);
    assert_eq!(quita_de(&sitio, &copia, &visto).unwrap(), None);
    assert!(!copia.raiz.exists());
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "main");
}

#[test]
fn uno_cogido_en_la_carpeta_de_verdad_tampoco() {
    let (base, sitio, mut copia) = sencilla("tropiezo-cogido");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    pon(&base, "~$informe.docx", "Word\n");
    pon(&base, "notas.txt", "más mías\n");
    let _cogidos = [coge(&base.join("~$informe.docx")), coge(&base.join("notas.txt"))];
    let otra = copias(&sitio, &base, &["Pi"]).remove(0);
    assert_eq!(otra.sin_leer, ["~$informe.docx", "notas.txt"]);
    assert_eq!((lee(&otra.raiz, "notas.txt").as_str(), otra.raiz.join("~$informe.docx").exists()), ("mías\n", false));
    copia.llevada = lleva(&copia, None).unwrap().llevada;
    assert_eq!(lee(&base, "pan.txt"), "de la IA\n");
    devuelve(&copia).unwrap();
    assert_eq!(lee(&base, "pan.txt"), "uno\ndos\ntres\n");
}

/// Si hay que cambiar justo ese, no se puede saber qué hay dentro: se dice cuál es y no se toca nada.
#[test]
fn si_hay_que_cambiar_uno_cogido_se_dice_cual() {
    let (base, _sitio, copia) = sencilla("tropiezo-cogido-justo");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    pon(&copia.raiz, "notas.txt", "de la IA\n");
    pon(&base, "notas.txt", "más mías\n");
    let cogido = coge(&base.join("notas.txt"));
    assert!(porque(lleva(&copia, None)).contains("«notas.txt» no se deja leer"));
    drop(cogido);
    assert_eq!((lee(&base, "pan.txt"), lee(&base, "notas.txt")), ("uno\ndos\ntres\n".into(), "más mías\n".into()));
}

#[test]
fn uno_cogido_en_la_copia_no_impide_mirar_ni_llevar_lo_demas() {
    let (base, _sitio, copia) = sencilla("tropiezo-cogido-alli");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    pon(&copia.raiz, "notas.txt", "de la IA\n");
    pon(&copia.raiz, "datos.db", "una base de datos abierta\n");
    let _cogidos = [coge(&copia.raiz.join("datos.db")), coge(&copia.raiz.join("notas.txt"))];
    let vista = mira(&copia).unwrap();
    assert_eq!((rutas(&vista), vista.sin_leer.len()), (vec!["pan.txt"], 2));
    let visto = que_lleva(&copia).unwrap();
    assert_eq!((visto.sin_llevar, visto.sin_leer.len()), (1, 2));
    assert_eq!(lleva(&copia, None).unwrap().llevada.unwrap().sin_leer.len(), 2);
    assert_eq!((lee(&base, "pan.txt"), lee(&base, "notas.txt")), ("de la IA\n".into(), "mías\n".into()));
    assert!(!base.join("datos.db").exists());
}

// ---------------------------------------------------------------------------------------------
// Rutas larguísimas

#[test]
fn una_ruta_larguisima_se_ve_se_lleva_y_se_quita() {
    let (base, sitio, copia) = sencilla("tropiezo-larga");
    pon_larga(&copia.raiz, "hola\n");
    assert_eq!(rutas(&mira(&copia).unwrap()), [larga()]);
    assert_eq!(lleva(&copia, None).unwrap().llevada.unwrap().archivos, 1);
    assert_eq!(fs::read_to_string(dentro(&base, &larga())).unwrap(), "hola\n");
    assert_eq!(quita_de(&sitio, &copia, &que_lleva(&copia).unwrap()).unwrap(), None);
    assert!(!copia.raiz.exists());
}

// ---------------------------------------------------------------------------------------------
// Cortes a mitad

/// Git borra casi todo, se atraganta con lo último y olvida la copia. La lista sigue sabiendo que es suya.
#[test]
fn lo_que_se_queda_a_medio_quitar_se_puede_acabar() {
    let (base, sitio, copia) = sencilla("tropiezo-a-medias");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    guarda_todo(&copia.raiz, "La IA lo guarda");
    let punta = git(&copia.raiz, &["rev-parse", "HEAD"]);
    fs::write(tal_cual(&copia.raiz).join("nul"), "error\n").unwrap();
    pon(&base, ".git/lup/claude-1/quitando.json", &format!(r#"{{"punta":"{punta}"}}"#));
    let quita = ["worktree", "remove", "--force", &copia.raiz.to_string_lossy()];
    assert!(Git::en(&base).bruto(&quita, b"").is_err() && copia.raiz.exists());
    // Y otra vez que se probó y se cortó enseguida.
    fs::create_dir(copia.raiz.with_extension("resto")).unwrap();
    let visto = que_lleva(&copia).unwrap();
    assert!(visto.ya_no_esta() && visto.a_medio_quitar);
    assert_eq!(quita_de(&sitio, &copia, &visto).unwrap(), None);
    assert!(!copia.raiz.exists() && !base.join(".git/lup/claude-1").exists());
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "main");
    assert_eq!(git(&base, &["worktree", "list"]).lines().count(), 1);
}

/// Se probó a quitarla y no se pudo, y la IA siguió trabajando en ella: lo que se apuntó entonces ya no vale.
#[test]
fn lo_apuntado_de_otra_vez_no_vale_si_la_copia_sigue_entera() {
    let (base, sitio, copia) = sencilla("tropiezo-otra-vez");
    pon(&base, ".git/lup/claude-1/quitando.json", &format!(r#"{{"punta":"{}"}}"#, copia.base));
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    guarda_todo(&copia.raiz, "La IA lo guarda");
    let visto = que_lleva(&copia).unwrap();
    let abierto = fs::File::open(copia.raiz.join("pan.txt")).unwrap();
    assert!(quita_de(&sitio, &copia, &visto).unwrap_err().to_string().contains("Algo tiene abierta esa copia"));
    assert_eq!(lee(&copia.raiz, "notas.txt"), "mías\n");
    drop(abierto);
    assert_eq!(quita_de(&sitio, &copia, &visto).unwrap(), None);
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "main");
}

/// Si Lup se cierra con los cambios ya en su sitio, al volver se sabe qué se hizo y se puede deshacer.
#[test]
fn lo_que_no_dio_tiempo_a_apuntar_se_recuerda() {
    let (base, sitio) = (repo_de_usar_y_tirar("tropiezo-sin-apuntar"), otro_sitio("tropiezo-sin-apuntar"));
    pon(&base, "pan.txt", "uno\r\ndos\r\ntres\r\n");
    guarda_todo(&base, "primero");
    let mut copia = copias(&sitio, &base, &["Claude"]).remove(0);
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    let hecho = lleva(&copia, None).unwrap();
    // Lo último que se hace es poner en su sitio lo apartado: tampoco dio tiempo.
    let suyo = base.join(".git/lup/claude-1");
    let apartado = suyo.join(format!("antes-{}", &hecho.llevada.as_ref().unwrap().habia[..12]));
    fs::create_dir_all(suyo.join("en-marcha")).unwrap();
    fs::rename(&apartado, suyo.join("en-marcha/apartado")).unwrap();
    assert_eq!(recupera(&base).unwrap(), Repaso { a_un_lado: vec![], sin_apuntar: vec![hecho.clone()] });
    assert!(apartado.exists() && !suyo.join("en-marcha").exists());
    ya_apuntado(&base, &hecho).unwrap();
    assert_eq!(recupera(&base).unwrap(), Repaso::default());
    copia.llevada = hecho.llevada;
    let deshecho = devuelve(&copia).unwrap();
    assert_eq!(lee(&base, "pan.txt"), "uno\r\ndos\r\ntres\r\n");
    assert_eq!((recupera(&base).unwrap().sin_apuntar, deshecho.llevada.is_none()), (vec![deshecho.clone()], true));
}

/// Lo que se haya hecho en la carpeta después de llevarlos no se va con ellos: hay que decir qué es.
#[test]
fn al_sacarlos_se_sabe_lo_que_se_queda() {
    let (base, sitio) = (repo_de_usar_y_tirar("tropiezo-despues"), otro_sitio("tropiezo-despues"));
    pon(&base, "pan.txt", "uno\n");
    guarda_todo(&base, "primero");
    let mut dos = copias(&sitio, &base, &["Claude", "Pi"]);
    pon(&dos[0].raiz, "pan.txt", "de Claude\n");
    pon(&dos[1].raiz, "pan.txt", "de Pi\n");
    let hecho = lleva(&dos[0], None).unwrap();
    assert_eq!(hecho.se_queda, [""; 0]);
    dos[0].llevada = hecho.llevada;
    // El hilo sigue trabajando en la carpeta de verdad.
    pon(&base, "horno.txt", "de Claude, después\n");
    let hecho = lleva(&dos[1], Some(&dos[0])).unwrap();
    assert_eq!((hecho.en_vez_de.as_deref(), &hecho.se_queda[..]), (Some("claude-1"), &["horno.txt".to_string()][..]));
    dos[1].llevada = hecho.llevada;
    pon(&base, "vitrina.txt", "de Pi, después\n");
    assert_eq!(devuelve(&dos[1]).unwrap().se_queda, ["vitrina.txt"]);
    assert_eq!((lee(&base, "pan.txt").as_str(), base.join("horno.txt").exists()), ("uno\n", true));
}

/// Lo que la persona hizo con la carpeta a medias solo está ahí: no se va con la copia.
#[test]
fn quitar_la_copia_no_se_lleva_lo_rescatado() {
    let (base, sitio, copia) = sencilla("tropiezo-rescatado");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    let en_marcha = base.join(".git/lup/claude-1/en-marcha");
    pon(&en_marcha, "apartado/pan.txt", "uno\ndos\ntres\n");
    fs::create_dir_all(en_marcha.join("nuevo")).unwrap();
    pon(&en_marcha, "plan.json", r#"{"salen":["pan.txt"],"entran":["pan.txt"],"carpetas":[]}"#);
    pon(&base, "pan.txt", "de la IA, y tres horas mías encima\n");
    let aqui = recupera(&base).unwrap().a_un_lado.remove(0);
    let visto = que_lleva(&copia).unwrap();
    assert_eq!(visto.rescatado, [aqui.clone()]);
    quita_de(&sitio, &copia, &visto).unwrap();
    assert_eq!(lee(&aqui, "nuevo/pan.txt"), "de la IA, y tres horas mías encima\n");
}

// ---------------------------------------------------------------------------------------------
// De cuando se llamaba Llop

/// Una copia como las hacía entonces: su rama y lo que se apunta dentro de git llevan el nombre de antes.
fn de_antes(nombre: &str) -> (Carpeta, Carpeta, Copia) {
    let (base, sitio) = (repo_de_usar_y_tirar(nombre), otro_sitio(nombre));
    pon(&base, "pan.txt", "uno\n");
    guarda_todo(&base, "primero");
    let copia = prepara_en(&sitio, &base, &["Claude"], "Pon un pan nuevo", 1, false).unwrap().remove(0);
    let copia = Copia { rama: "llop/claude-1".into(), ..copia };
    haz(std::slice::from_ref(&copia), |_| {}).unwrap();
    (base, sitio, Copia { a_medias: false, ..copia })
}

/// Quien tuviera copias hechas las sigue llevando, deshaciendo y quitando, y no queda nada suelto de ellas.
#[test]
fn las_copias_de_cuando_se_llamaba_llop_siguen_valiendo() {
    let (base, sitio, mut copia) = de_antes("tropiezo-de-antes");
    assert_eq!(copia.nombre(), "claude-1");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    let hecho = lleva(&copia, None).unwrap();
    assert_eq!(lee(&base, "pan.txt"), "de la IA\n");
    assert_eq!(git(&base, &["for-each-ref", "--format=%(refname)", "refs/llop", "refs/lup"]), "refs/llop/claude-1");
    // Lo que no dio tiempo a apuntar se encuentra igual, y se olvida en cuanto se apunta.
    assert_eq!(recupera(&base).unwrap().sin_apuntar, [hecho.clone()]);
    ya_apuntado(&base, &hecho).unwrap();
    assert_eq!(recupera(&base).unwrap(), Repaso::default());
    copia.llevada = hecho.llevada;
    devuelve(&copia).unwrap();
    assert_eq!(lee(&base, "pan.txt"), "uno\n");
    copia.llevada = None;
    assert_eq!(quita_de(&sitio, &copia, &que_lleva(&copia).unwrap()).unwrap(), None);
    assert!(!copia.raiz.exists() && !base.join(".git/llop/claude-1").exists());
    assert_eq!(git(&base, &["for-each-ref", "--format=%(refname:short)"]), "main");
}

/// En la lista van por su nombre corto: dos «claude-1» se confundirían.
#[test]
fn una_copia_nueva_no_se_llama_como_una_de_antes() {
    let (base, _sitio, _copia) = de_antes("tropiezo-dos-nombres");
    let nueva = copias(&otro_sitio("tropiezo-dos-nombres-ahora"), &base, &["Claude"]).remove(0);
    assert_eq!(nueva.rama, "lup/claude-2");
}

/// Una se puede poner en vez de la otra, aunque sea de cada época.
#[test]
fn una_nueva_se_pone_en_vez_de_una_de_antes() {
    let (base, _sitio, mut vieja) = de_antes("tropiezo-en-vez");
    let sitio = otro_sitio("tropiezo-en-vez-ahora");
    let nueva = copias(&sitio, &base, &["Claude"]).remove(0);
    pon(&vieja.raiz, "pan.txt", "de la vieja\n");
    pon(&nueva.raiz, "pan.txt", "de la nueva\n");
    vieja.llevada = lleva(&vieja, None).unwrap().llevada;
    lleva(&nueva, Some(&vieja)).unwrap();
    assert_eq!(lee(&base, "pan.txt"), "de la nueva\n");
    // Lo último que se hizo con la vieja ya no vale: solo queda lo de la nueva.
    let sin_apuntar = recupera(&base).unwrap().sin_apuntar;
    assert_eq!(sin_apuntar.iter().map(|hecho| hecho.copia.as_str()).collect::<Vec<_>>(), ["claude-2"]);
}

#[test]
fn cada_copia_se_busca_donde_se_hizo() {
    let (ahora, antes) = (de_mentira("Claude", 1), Copia { rama: "llop/claude-1".into(), ..de_mentira("Claude", 1) });
    let base = Path::new(r"C:\local");
    assert_eq!(sitio_en(base, ahora.marca().unwrap()), Path::new(r"C:\local\Lup\copias"));
    assert_eq!(sitio_en(base, antes.marca().unwrap()), Path::new(r"C:\local\Llop\copias"));
    // Lo que no lleva ninguno de los dos nombres no es de Lup.
    assert_eq!(Copia { rama: "main".into(), ..ahora }.marca(), None);
}

// ---------------------------------------------------------------------------------------------
// Accesos a otras carpetas

/// Un proyecto y dos copias, cada una con dos accesos: a lo instalado en la carpeta de verdad y a una de fuera.
fn con_accesos(nombre: &str) -> (Carpeta, Carpeta, Carpeta, Vec<Copia>) {
    let (base, sitio) = (repo_de_usar_y_tirar(nombre), otro_sitio(nombre));
    let fuera = Carpeta::nueva(&format!("{nombre}-fuera"));
    pon(&base, ".gitignore", "node_modules/\n");
    pon(&base, "pan.txt", "uno\n");
    guarda_todo(&base, "primero");
    pon(&base, "node_modules/horno/index.js", "1\n");
    pon(&fuera, "fotos/pan.txt", "de fuera\n");
    let dos = copias(&sitio, &base, &["Claude", "Pi"]);
    for copia in &dos {
        enlaza(&copia.raiz.join("node_modules"), &base.join("node_modules"));
        fs::create_dir(copia.raiz.join("web")).unwrap();
        enlaza(&copia.raiz.join("web").join("acceso"), &fuera);
    }
    (base, sitio, fuera, dos)
}

/// Git no sabe quitar un acceso, y uno más viejo podría entrar en él y borrar lo de verdad.
#[test]
fn se_quita_con_accesos_dentro_y_no_se_toca_lo_de_fuera() {
    let (base, sitio, fuera, dos) = con_accesos("tropiezo-accesos");
    // La segunda ya se probó a quitar: git la ha olvidado y ha dejado los accesos.
    pon(&base, ".git/lup/pi-1/quitando.json", &format!(r#"{{"punta":"{}"}}"#, dos[1].base));
    Git::en(&base).bruto(&["worktree", "remove", "--force", &dos[1].raiz.to_string_lossy()], b"").unwrap();
    assert!(dos[1].raiz.join("node_modules").exists());
    for copia in &dos {
        assert_eq!(quita_de(&sitio, copia, &que_lleva(copia).unwrap()).unwrap(), None);
        assert!(!copia.raiz.exists());
        assert_eq!(lee(&base, "node_modules/horno/index.js"), "1\n");
        assert_eq!(lee(&fuera, "fotos/pan.txt"), "de fuera\n");
    }
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "main");
}

/// Lo mismo al deshacer una que no llegó a usarse.
#[test]
fn se_deshace_con_accesos_dentro_y_no_se_toca_lo_de_fuera() {
    let (base, _sitio, fuera, dos) = con_accesos("tropiezo-deshaz");
    for copia in &dos {
        deshaz(copia).unwrap();
        assert!(!copia.raiz.exists());
    }
    assert_eq!(lee(&base, "node_modules/horno/index.js"), "1\n");
    assert_eq!(lee(&fuera, "fotos/pan.txt"), "de fuera\n");
    assert_eq!(git(&base, &["branch", "--format=%(refname:short)"]), "main");
}

/// Para git, lo que se ve por un acceso está en la copia. Se cuenta y se lleva como archivos normales, y se puede
/// deshacer; lo de fuera no se entera. Lo que git no sigue no se lleva, como siempre.
#[test]
fn lo_que_se_ve_por_un_acceso_se_lleva_como_archivos_normales() {
    let (base, _sitio, fuera, mut dos) = con_accesos("tropiezo-accesos-lleva");
    let copia = &mut dos[0];
    assert_eq!(rutas(&mira(copia).unwrap()), ["web/acceso/fotos/pan.txt"]);
    let visto = que_lleva(copia).unwrap();
    assert_eq!((visto.sin_llevar, &visto.fuera_de_git[..]), (1, &["node_modules".to_string()][..]));
    copia.llevada = lleva(copia, None).unwrap().llevada;
    assert_eq!(copia.llevada.as_ref().unwrap().sin, ["node_modules"]);
    assert!(!base.join("web/acceso").symlink_metadata().unwrap().is_symlink());
    assert_eq!(lee(&base, "web/acceso/fotos/pan.txt"), "de fuera\n");
    devuelve(copia).unwrap();
    assert!(!base.join("web").exists() && base.join("node_modules/horno/index.js").exists());
    assert_eq!(lee(&fuera, "fotos/pan.txt"), "de fuera\n");
}

/// Al revés: el enlace está en la carpeta de verdad. En la copia sus archivos son corrientes, y la IA puede cambiarlos;
/// al llevarlos se escribiría en la carpeta de fuera.
#[test]
fn no_se_lleva_nada_al_otro_lado_de_un_enlace() {
    let (base, sitio) = (repo_de_usar_y_tirar("tropiezo-enlace-tuyo"), otro_sitio("tropiezo-enlace-tuyo"));
    let fuera = Carpeta::nueva("tropiezo-enlace-tuyo-fuera");
    pon(&base, "pan.txt", "uno\n");
    guarda_todo(&base, "primero");
    pon(&fuera, "fotos.txt", "de fuera\n");
    enlaza(&base.join("acceso"), &fuera);
    let copia = &copias(&sitio, &base, &["Claude"])[0];
    pon(&copia.raiz, "pan.txt", "dos\n");
    pon(&copia.raiz, "acceso/fotos.txt", "cambiado\n");
    let error = lleva(copia, None).unwrap_err();
    assert!(matches!(&error, NoSePuede::Porque(pega) if pega.contains("es un enlace a otra carpeta")), "{error:?}");
    // Ni a medias.
    assert_eq!((lee(&base, "pan.txt"), lee(&fuera, "fotos.txt")), ("uno\n".into(), "de fuera\n".into()));
}

// ---------------------------------------------------------------------------------------------
// Lo que hace la IA con git

/// Lo que hay en la carpeta de verdad es del disco, no de git: que ahora lo ignore no quiere decir que no esté.
#[test]
fn se_deshace_aunque_la_ia_lo_haya_puesto_en_gitignore() {
    let (base, sitio) = (repo_de_usar_y_tirar("tropiezo-ignora"), otro_sitio("tropiezo-ignora"));
    pon(&base, "pan.txt", "uno\n");
    guarda_todo(&base, "primero");
    pon(&base, "salida/web.js", "v1\n");
    let mut dos = copias(&sitio, &base, &["Claude", "Pi"]);
    pon(&dos[0].raiz, ".gitignore", "salida/\n");
    pon(&dos[0].raiz, "salida/web.js", "v2\n");
    pon(&dos[1].raiz, "salida/web.js", "v3\n");
    dos[0].llevada = lleva(&dos[0], None).unwrap().llevada;
    dos[1].llevada = lleva(&dos[1], Some(&dos[0])).unwrap().llevada;
    assert_eq!((lee(&base, "salida/web.js").as_str(), base.join(".gitignore").exists()), ("v3\n", false));
    devuelve(&dos[1]).unwrap();
    dos[0].llevada = lleva(&dos[0], None).unwrap().llevada;
    assert_eq!(lee(&base, "salida/web.js"), "v2\n");
    devuelve(&dos[0]).unwrap();
    assert_eq!(lee(&base, "salida/web.js"), "v1\n");
    assert_eq!(pendiente(&base), ["?? salida/web.js"]);
}

/// Sacar un archivo de git sin borrarlo del disco no es borrarlo.
#[test]
fn si_la_ia_lo_saca_de_git_no_se_borra_de_la_carpeta() {
    let (base, _sitio, copia) = sencilla("tropiezo-saca");
    git(&copia.raiz, &["rm", "-q", "--cached", "notas.txt"]);
    pon(&copia.raiz, ".gitignore", "notas.txt\n");
    assert_eq!(mira(&copia).unwrap().foto.tocados.len(), 1);
    lleva(&copia, None).unwrap();
    assert_eq!(lee(&base, "notas.txt"), "mías\n");
}

/// Git supone que un archivo nuevo en una carpeta que ha cambiado de nombre quería ir a la nueva, y lo da por choque.
#[test]
fn cambiar_el_nombre_a_una_carpeta_no_choca_con_lo_nuevo_de_dentro() {
    let (base, sitio) = (repo_de_usar_y_tirar("tropiezo-renombra"), otro_sitio("tropiezo-renombra"));
    (1..=4).for_each(|n| pon(&base, &format!("src/{n}.txt"), &format!("parte {n}\nigual\nigual\n")));
    guarda_todo(&base, "primero");
    let mut copia = copias(&sitio, &base, &["Claude"]).remove(0);
    fs::rename(copia.raiz.join("src"), copia.raiz.join("lib")).unwrap();
    pon(&base, "src/mío.txt", "hecho mientras\n");
    copia.llevada = lleva(&copia, None).unwrap().llevada;
    assert!(base.join("lib/1.txt").exists() && base.join("src/mío.txt").exists());
    pon(&base, "lib/también mío.txt", "hecho después\n");
    devuelve(&copia).unwrap();
    assert!(base.join("src/1.txt").exists() && base.join("lib/también mío.txt").exists());
}

/// Lo que haya guardado en su rama y no esté en la carpeta también se pierde.
#[test]
fn lo_guardado_en_su_rama_cuenta() {
    let (base, _sitio, copia) = sencilla("tropiezo-rama");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    guarda_todo(&copia.raiz, "La IA lo guarda");
    git(&copia.raiz, &["switch", "-q", "--detach", &copia.base]);
    let visto = que_lleva(&copia).unwrap();
    assert_eq!((visto.sin_llevar, visto.guardados), (0, 1));
    // Si sigue en otra rama, no se pierde.
    git(&base, &["branch", "la-guardo", &copia.rama]);
    assert_eq!(que_lleva(&copia).unwrap().guardados, 0);
}

/// Lo que está guardado y a la vista ya se cuenta como cambio, y no dos veces.
#[test]
fn lo_guardado_que_se_ve_en_su_carpeta_no_cuenta_dos_veces() {
    let (_base, _sitio, mut copia) = sencilla("tropiezo-rama-vista");
    pon(&copia.raiz, "pan.txt", "de la IA\n");
    guarda_todo(&copia.raiz, "La IA lo guarda");
    let visto = que_lleva(&copia).unwrap();
    assert_eq!((visto.sin_llevar, visto.guardados), (1, 0));
    copia.llevada = lleva(&copia, None).unwrap().llevada;
    let visto = que_lleva(&copia).unwrap();
    assert_eq!((visto.sin_llevar, visto.guardados), (0, 0));
}
