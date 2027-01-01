// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Crear, cambiar de nombre y contar lo que hay en la carpeta. Nunca escribe encima de nada: una IA puede estar tocando
//! lo mismo a la vez, así que quien dice si ya existe es Windows en el momento de hacerlo.

use std::fs::{self, File};
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

use crate::arbol::{carpeta_de, une};
use crate::archivo::en_llano;
use crate::guardado::insiste;
use crate::idioma::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Archivo,
    Carpeta,
}

impl Clase {
    pub fn de(ruta: &Path) -> Self {
        if ruta.is_dir() { Self::Carpeta } else { Self::Archivo }
    }
}

/// La ruta en el disco de algo que se cuenta desde el proyecto y con «/».
pub fn entera(raiz: &Path, ruta: &str) -> PathBuf {
    if ruta.is_empty() { raiz.to_path_buf() } else { raiz.join(ruta.replace('/', "\\")) }
}

/// Dónde va a parar lo que se ha escrito, desde el proyecto y con «/». Se escribe en `carpeta`, y vale una ruta. `antes`
/// es lo que está cambiando de nombre. Si no puede ser, por qué; `Err(None)` es que aún no hay nombre.
pub fn destino(
    raiz: &Path,
    carpeta: &str,
    escrito: &str,
    clase: Clase,
    antes: Option<&str>,
) -> Result<String, Option<String>> {
    let escrito = escrito.trim();
    let acabado = !escrito.ends_with(['/', '\\']) || clase == Clase::Carpeta;
    if escrito.starts_with(['/', '\\']) {
        return Err(Some(t!("Quita la barra del principio.").into()));
    }
    let mut partes: Vec<&str> = carpeta.split('/').filter(|parte| !parte.is_empty()).collect();
    let mut hay_nombre = false;
    for parte in escrito.split(['/', '\\']).filter(|parte| !parte.is_empty() && *parte != ".") {
        hay_nombre = parte != "..";
        if !hay_nombre {
            partes.pop().ok_or(t!("Se sale de la carpeta del proyecto.").to_string())?;
            continue;
        }
        if let Some(pega) = pega_del_nombre(parte) {
            return Err(Some(pega));
        }
        partes.push(parte);
    }
    if !hay_nombre || !acabado {
        return Err(None);
    }
    let ruta = partes.join("/");
    match pega_del_sitio(raiz, &ruta, clase, antes) {
        Some(pega) => Err(Some(pega)),
        None => Ok(ruta),
    }
}

/// Lo que Windows no admite en un nombre, esté donde esté.
fn pega_del_nombre(nombre: &str) -> Option<String> {
    const SUYOS: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
    if let Some(letra) = nombre.chars().find(|letra| r#"<>:"|?*"#.contains(*letra)) {
        return Some(t!("Windows no admite «{letra}» en un nombre."));
    }
    if nombre.chars().any(char::is_control) {
        return Some(t!("Hay una letra que no se ve y que Windows no admite.").into());
    }
    if nombre.ends_with('.') || nombre.ends_with(' ') {
        let como = if nombre.ends_with('.') { t!("un punto") } else { t!("un espacio") };
        return Some(t!("Windows no admite un nombre que acabe en {como}."));
    }
    // «con.txt» también es suyo: solo mira lo de antes del primer punto.
    let principio = nombre.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let puerto = principio.strip_prefix("COM").or_else(|| principio.strip_prefix("LPT"));
    if SUYOS.contains(&principio.as_str()) || puerto.is_some_and(|n| n.chars().count() == 1 && "123456789¹²³".contains(n)) {
        return Some(t!("«{nombre}» es un nombre que Windows se guarda para él."));
    }
    if nombre.eq_ignore_ascii_case(".git") {
        return Some(t!("Lo de «.git» lo lleva git: desde aquí no se toca.").into());
    }
    (nombre.encode_utf16().count() > 255).then(|| t!("El nombre es demasiado largo.").into())
}

fn pega_del_sitio(raiz: &Path, ruta: &str, clase: Clase, antes: Option<&str>) -> Option<String> {
    // Con más, muchos programas no lo abren y no cabe en la papelera.
    const LO_MAS_LARGO: usize = 259;
    let se_lee_igual = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    let destino = entera(raiz, ruta);
    if destino.as_os_str().encode_wide().count() > LO_MAS_LARGO {
        return Some(t!("Es demasiado largo, contando las carpetas en las que está.").into());
    }
    if let Some(antes) = antes {
        // Es él mismo, con otras mayúsculas o sin cambiar nada.
        if se_lee_igual(antes, ruta) {
            return None;
        }
        if clase == Clase::Carpeta && ruta.to_lowercase().starts_with(&format!("{}/", antes.to_lowercase())) {
            return Some(t!("Una carpeta no se puede meter dentro de sí misma.").into());
        }
    }
    let estorba = crate::arbol::hasta(ruta).into_iter().find(|carpeta| entera(raiz, carpeta).is_file());
    if let Some(archivo) = estorba {
        return Some(t!("«{archivo}» es un archivo, no una carpeta."));
    }
    let que = match destino.symlink_metadata() {
        Ok(datos) if datos.is_dir() => t!("una carpeta que se llama"),
        Ok(_) => t!("un archivo que se llama"),
        Err(_) => return None,
    };
    Some(t!("Ya hay {que} así."))
}

/// Lo crea vacío, con las carpetas que falten. Devuelve cómo ha quedado escrito.
pub fn crea(raiz: &Path, ruta: &str, clase: Clase) -> io::Result<String> {
    let ruta = prepara_el_sitio(raiz, ruta)?;
    match clase {
        Clase::Archivo => drop(File::create_new(entera(raiz, &ruta))?),
        Clase::Carpeta => fs::create_dir(entera(raiz, &ruta))?,
    }
    Ok(ruta)
}

/// Le cambia el nombre, o lo lleva a otra carpeta. Devuelve cómo ha quedado escrito.
pub fn renombra(raiz: &Path, de: &str, a: &str) -> io::Result<String> {
    let a = prepara_el_sitio(raiz, a)?;
    let [desde, hasta] = [de, &a].map(|ruta| con_todo_su_largo(&entera(raiz, ruta)));
    // `fs::rename` borra lo que ya se llame así. Esto no: si alguien lo acaba de crear, falla.
    insiste(4, || {
        // SAFETY: las dos rutas acaban en cero y viven toda la llamada.
        let bien = unsafe { MoveFileExW(desde.as_ptr(), hasta.as_ptr(), 0) };
        if bien == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    })?;
    Ok(a)
}

/// Crea las carpetas que falten, y las que ya están las deja escritas como están: «WEB/a.css» va a «web».
fn prepara_el_sitio(raiz: &Path, ruta: &str) -> io::Result<String> {
    let carpeta = carpeta_de(ruta);
    fs::create_dir_all(entera(raiz, carpeta))?;
    let mut escrita = String::new();
    for parte in carpeta.split('/').filter(|parte| !parte.is_empty()) {
        let entradas = fs::read_dir(entera(raiz, &escrita))?.flatten();
        let mut nombres = entradas.map(|entrada| entrada.file_name().to_string_lossy().into_owned());
        let suyo = nombres.find(|nombre| nombre.to_lowercase() == parte.to_lowercase());
        escrita = une(&escrita, suyo.as_deref().unwrap_or(parte));
    }
    Ok(une(&escrita, ruta.rsplit('/').next().unwrap_or(ruta)))
}

/// Para Windows, y valga lo larga que valga.
fn con_todo_su_largo(ruta: &Path) -> Vec<u16> {
    let ruta = ruta.as_os_str().to_string_lossy();
    let ruta = match ruta.strip_prefix(r"\\") {
        Some(_) if ruta.starts_with(r"\\?\") => ruta.to_string(),
        Some(en_red) => format!(r"\\?\UNC\{en_red}"),
        None => format!(r"\\?\{ruta}"),
    };
    ruta.encode_utf16().chain([0]).collect()
}

/// Por qué no se ha podido, en una frase.
pub fn porque(error: io::Error, clase: Clase) -> String {
    match error.raw_os_error() {
        Some(5) if clase == Clase::Carpeta => {
            t!("Windows no deja: puede que otro programa tenga abierto algo de dentro.").into()
        }
        Some(80 | 183) => t!("Ya hay algo que se llama así.").into(),
        _ => en_llano(&error.into()),
    }
}

/// Dónde queda algo abierto cuando `de` pasa a ser `a`. Sin mirar las mayúsculas, que para Windows es lo mismo.
pub fn mudada(ruta: &Path, de: &Path, a: &Path) -> Option<PathBuf> {
    let resto = dentro(ruta, de)?;
    Some(if resto.as_os_str().is_empty() { a.to_path_buf() } else { a.join(resto) })
}

/// Lo que le queda a una ruta después de esa carpeta, si está dentro. Vacío, si es ella misma.
pub fn dentro(ruta: &Path, de: &Path) -> Option<PathBuf> {
    let mut partes = ruta.components();
    for carpeta in de.components() {
        let parte = partes.next()?;
        if parte.as_os_str().to_string_lossy().to_lowercase() != carpeta.as_os_str().to_string_lossy().to_lowercase() {
            return None;
        }
    }
    Some(partes.as_path().to_path_buf())
}

pub fn es_la_misma(una: &Path, otra: &Path) -> bool {
    dentro(una, otra).is_some_and(|resto| resto.as_os_str().is_empty())
}

/// Lo que se va a llevar por delante un borrado.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cuenta {
    pub archivos: u64,
    pub ocupa: u64,
    /// Había tantos que se ha dejado de contar.
    pub hay_mas: bool,
}

const TOPE: u64 = 20_000;

/// Sin salirse de ahí: un acceso a otra carpeta cuenta como una cosa y no se entra en él.
pub fn cuenta(ruta: &Path) -> Cuenta {
    let mut cuenta = Cuenta::default();
    let mut por_ver = vec![];
    match ruta.symlink_metadata() {
        Ok(datos) if datos.is_dir() => por_ver.push(ruta.to_path_buf()),
        datos => return Cuenta { archivos: 1, ocupa: datos.map_or(0, |datos| datos.len()), hay_mas: false },
    }
    while let Some(carpeta) = por_ver.pop() {
        for entrada in fs::read_dir(carpeta).into_iter().flatten().flatten() {
            let Ok(datos) = entrada.metadata() else { continue };
            if datos.is_dir() {
                por_ver.push(entrada.path());
                continue;
            }
            if cuenta.archivos == TOPE {
                return Cuenta { hay_mas: true, ..cuenta };
            }
            cuenta.archivos += 1;
            cuenta.ocupa += datos.len();
        }
    }
    cuenta
}

/// «la carpeta «web», con 12 archivos».
pub fn que_es(nombre: &str, clase: Clase, cuenta: Cuenta) -> String {
    match (clase, cuenta) {
        (Clase::Archivo, _) => t!("el archivo «{nombre}»"),
        (_, Cuenta { hay_mas: true, .. }) => t!("la carpeta «{nombre}», con más de 20.000 archivos"),
        (_, Cuenta { archivos: 0, .. }) => t!("la carpeta «{nombre}», que no tiene archivos"),
        (_, Cuenta { archivos: 1, .. }) => t!("la carpeta «{nombre}», con un archivo"),
        (_, Cuenta { archivos, .. }) => t!("la carpeta «{nombre}», con {archivos} archivos"),
    }
}

#[cfg(test)]
mod pruebas {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt as _;

    use super::*;
    use crate::repo::pruebas::{Carpeta, pon};

    fn nombres(carpeta: &Path) -> Vec<String> {
        let entradas = fs::read_dir(carpeta).unwrap().map(|entrada| entrada.unwrap().file_name());
        let mut nombres: Vec<String> = entradas.map(|nombre| nombre.to_string_lossy().into_owned()).collect();
        nombres.sort();
        nombres
    }

    #[test]
    fn un_nombre_que_no_vale_dice_por_que() {
        let base = Carpeta::nueva("nombres");
        pon(&base, "web/estilos/base.css", "");
        pon(&base, "LEEME.md", "");
        let pega = |escrito: &str| destino(&base, "web", escrito, Clase::Archivo, None).unwrap_err().unwrap_or_default();
        for (escrito, dice) in [
            ("a:b", "Windows no admite «:» en un nombre."),
            ("que?.md", "Windows no admite «?» en un nombre."),
            ("nota.", "Windows no admite un nombre que acabe en un punto."),
            ("carpeta /a.md", "Windows no admite un nombre que acabe en un espacio."),
            ("con", "«con» es un nombre que Windows se guarda para él."),
            ("Lpt1.txt", "«Lpt1.txt» es un nombre que Windows se guarda para él."),
            ("dentro/nul.md", "«nul.md» es un nombre que Windows se guarda para él."),
            ("../../fuera.md", "Se sale de la carpeta del proyecto."),
            ("/web/a.css", "Quita la barra del principio."),
            ("../.git/hooks/a", "Lo de «.git» lo lleva git: desde aquí no se toca."),
            ("estilos", "Ya hay una carpeta que se llama así."),
            ("estilos/BASE.css", "Ya hay un archivo que se llama así."),
            ("../leeme.md/a.txt", "«leeme.md» es un archivo, no una carpeta."),
            (&"a".repeat(256), "El nombre es demasiado largo."),
            (&"a".repeat(240), "Es demasiado largo, contando las carpetas en las que está."),
            // A medio escribir no se dice nada.
            ("", ""),
            ("  ", ""),
            ("nueva/", ""),
            ("..", ""),
        ] {
            assert_eq!(pega(escrito), dice, "{escrito}");
        }
    }

    #[test]
    fn un_nombre_que_vale_dice_donde_va_a_parar() {
        let base = Carpeta::nueva("destinos");
        pon(&base, "web/a.css", "");
        for (carpeta, escrito, clase, va_a) in [
            ("", "web/estilos/base.css", Clase::Archivo, "web/estilos/base.css"),
            ("web", r" estilos\base.css ", Clase::Archivo, "web/estilos/base.css"),
            ("web", "../a.css", Clase::Archivo, "a.css"),
            ("web", "./.env", Clase::Archivo, "web/.env"),
            ("web", "nueva/", Clase::Carpeta, "web/nueva"),
            ("", "consola.md", Clase::Archivo, "consola.md"),
            ("", "com10", Clase::Archivo, "com10"),
        ] {
            assert_eq!(destino(&base, carpeta, escrito, clase, None).as_deref(), Ok(va_a), "{escrito}");
        }
    }

    #[test]
    fn al_cambiar_de_nombre_uno_no_se_estorba_a_si_mismo() {
        let base = Carpeta::nueva("cambia-nombres");
        pon(&base, "web/Carta.md", "");
        pon(&base, "web/otra.md", "");
        let cambia = |escrito| destino(&base, "web", escrito, Clase::Archivo, Some("web/Carta.md"));
        assert_eq!(cambia("carta.md").as_deref(), Ok("web/carta.md"));
        assert_eq!(cambia("Carta.md").as_deref(), Ok("web/Carta.md"));
        assert_eq!(cambia("OTRA.md"), Err(Some("Ya hay un archivo que se llama así.".into())));
        let dentro = destino(&base, "", "web/dentro/web", Clase::Carpeta, Some("web"));
        assert_eq!(dentro, Err(Some("Una carpeta no se puede meter dentro de sí misma.".into())));
        assert_eq!(destino(&base, "", "webs", Clase::Carpeta, Some("web")).as_deref(), Ok("webs"));
    }

    #[test]
    fn crea_las_carpetas_que_faltan_y_no_pisa_nada() {
        let base = Carpeta::nueva("crea");
        pon(&base, "Web/a.css", "mío");
        assert_eq!(crea(&base, "web/estilos/base.css", Clase::Archivo).unwrap(), "Web/estilos/base.css");
        assert_eq!(fs::read_to_string(base.join("Web/estilos/base.css")).unwrap(), "");
        assert_eq!(crea(&base, "vacia/dentro", Clase::Carpeta).unwrap(), "vacia/dentro");
        assert!(base.join("vacia/dentro").is_dir());
        // Alguien lo ha creado después de comprobar que no estaba.
        let error = crea(&base, "Web/A.css", Clase::Archivo).unwrap_err();
        assert_eq!(porque(error, Clase::Archivo), "Ya hay algo que se llama así.");
        assert!(crea(&base, "Web/a.css", Clase::Carpeta).is_err());
        assert_eq!(fs::read_to_string(base.join("Web/a.css")).unwrap(), "mío");
    }

    #[test]
    fn cambia_de_nombre_tambien_si_solo_cambian_las_mayusculas() {
        let base = Carpeta::nueva("renombra");
        pon(&base, "Carta.md", "uno");
        pon(&base, "Web/a.css", "dos");
        assert_eq!(renombra(&base, "Carta.md", "carta.md").unwrap(), "carta.md");
        assert_eq!(renombra(&base, "Web", "web").unwrap(), "web");
        assert_eq!(nombres(&base), ["carta.md", "web"]);
        assert_eq!(renombra(&base, "web", "sitio/nuevo/web").unwrap(), "sitio/nuevo/web");
        assert_eq!(fs::read_to_string(base.join("sitio/nuevo/web/a.css")).unwrap(), "dos");
    }

    #[test]
    fn si_no_puede_cambiar_de_nombre_todo_se_queda_como_estaba() {
        let base = Carpeta::nueva("no-renombra");
        pon(&base, "a.md", "uno");
        pon(&base, "b.md", "dos");
        pon(&base, "web/a.css", "tres");
        // Una IA lo ha creado mientras se escribía el nombre.
        let error = renombra(&base, "a.md", "b.md").unwrap_err();
        assert_eq!(porque(error, Clase::Archivo), "Ya hay algo que se llama así.");
        let cogido = OpenOptions::new().read(true).share_mode(1).open(base.join("a.md")).unwrap();
        let error = renombra(&base, "a.md", "c.md").unwrap_err();
        assert_eq!(porque(error, Clase::Archivo), "Lo está usando otro programa.");
        let de_dentro = OpenOptions::new().read(true).share_mode(1).open(base.join("web/a.css")).unwrap();
        let error = renombra(&base, "web", "sitio").unwrap_err();
        assert!(porque(error, Clase::Carpeta).contains("algo de dentro"));
        drop((cogido, de_dentro));
        assert_eq!(nombres(&base), ["a.md", "b.md", "web"]);
        assert_eq!(fs::read_to_string(base.join("b.md")).unwrap(), "dos");
        assert!(porque(renombra(&base, "z.md", "y.md").unwrap_err(), Clase::Archivo).contains("No está en su sitio"));
    }

    #[test]
    fn lo_abierto_se_muda_con_su_carpeta() {
        let muda = |ruta: &str| mudada(Path::new(ruta), Path::new(r"C:\pan\web"), Path::new(r"C:\pan\sitio"));
        assert_eq!(muda(r"C:\pan\web"), Some(r"C:\pan\sitio".into()));
        // Una IA lo ha nombrado con otras mayúsculas y con la otra barra.
        assert_eq!(muda("c:/Pan/WEB/estilos/a.css"), Some(r"C:\pan\sitio\estilos\a.css".into()));
        assert_eq!((muda(r"C:\pan\webs\a.css"), muda(r"C:\pan")), (None, None));
        assert!(es_la_misma(Path::new("C:/pan/Ñu.md"), Path::new(r"c:\pan\ñu.md")));
    }

    #[test]
    fn cuenta_lo_que_hay_y_lo_dice() {
        let base = Carpeta::nueva("cuenta");
        fs::create_dir(base.join("vacia")).unwrap();
        pon(&base, "web/a.css", "uno");
        pon(&base, "web/estilos/b.css", "dos2");
        let dice = |ruta: &str| {
            let entera = base.join(ruta);
            que_es(ruta, Clase::de(&entera), cuenta(&entera))
        };
        assert_eq!(dice("web"), "la carpeta «web», con 2 archivos");
        assert_eq!(dice("web/estilos"), "la carpeta «web/estilos», con un archivo");
        assert_eq!(dice("vacia"), "la carpeta «vacia», que no tiene archivos");
        assert_eq!(dice("web/a.css"), "el archivo «web/a.css»");
        assert_eq!(cuenta(&base.join("web")), Cuenta { archivos: 2, ocupa: 7, hay_mas: false });
    }
}
