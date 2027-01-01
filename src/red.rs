// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que nombra una IA y está fuera de este ordenador. Lo que escribe puede venir de una página que se lo ha colado,
//! así que ni una ruta ni un enlace suyos llevan a ninguna parte sin que la persona los pulse.

use std::path::{Path, PathBuf};

use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::{App, Entity};

/// Abre una página en el navegador. Solo páginas: con otro enlace, una IA abriría otros programas.
pub fn abre_pagina(enlace: &str, cx: &App) {
    if es_pagina(enlace) {
        cx.open_url(enlace);
    }
}

fn es_pagina(enlace: &str) -> bool {
    let empieza = |con: &str| enlace.get(..con.len()).is_some_and(|suyo| suyo.eq_ignore_ascii_case(con));
    (empieza("https://") || empieza("http://")) && !enlace.chars().any(char::is_control)
}

/// Lo que ha escrito una IA, con su formato. Sus imágenes de internet no se van a buscar, porque con la dirección una
/// respuesta podría llevarse fuera lo que ha leído: Lup no le da a la librería con qué, y se ve su nombre.
pub fn escrito(estado: &Entity<TextViewState>) -> TextView {
    TextView::new(estado).on_link_click(|enlace, _, _, cx| abre_pagina(enlace, cx))
}

/// La ruta que ha dicho una IA, desde el proyecto. `None` si es de otro ordenador: con solo mirar si está
/// `\\malo\pan.rs`, Windows se presenta allí con la cuenta de la persona. Si el proyecto ya vive en otro, lo de ese
/// mismo sí vale, que ahí ha entrado ella.
pub fn desde(proyecto: &Path, dicha: impl AsRef<Path>) -> Option<PathBuf> {
    let ruta = proyecto.join(dicha);
    (!es_de_otro(&ruta) || el_sitio(&ruta) == el_sitio(proyecto)).then_some(ruta)
}

/// Si para mirarla hay que salir de este ordenador.
pub fn es_de_otro(ruta: &Path) -> bool {
    let ruta = con_barras(ruta);
    let Some(resto) = ruta.strip_prefix("\\\\").or_else(|| ruta.strip_prefix("\\??\\").map(|_| "")) else { return false };
    // «\\?\C:\…» es el disco de aquí dicho a lo largo. Lo demás que empieza así puede acabar en cualquier parte.
    let de_aqui = resto.strip_prefix("?\\").is_some_and(|disco| {
        let mut letras = disco.chars();
        letras.next().is_some_and(|letra| letra.is_ascii_alphabetic()) && letras.next() == Some(':')
    });
    !de_aqui
}

fn con_barras(ruta: &Path) -> String {
    ruta.to_string_lossy().replace('/', "\\")
}

/// El ordenador y la carpeta que comparte: «\\casa\fotos».
fn el_sitio(ruta: &Path) -> Option<String> {
    let ruta = con_barras(ruta).to_lowercase();
    let resto = ruta.strip_prefix("\\\\?\\unc\\").or_else(|| ruta.strip_prefix("\\\\"))?;
    let mut trozos = resto.split('\\').filter(|trozo| !trozo.is_empty());
    Some(format!("{}\\{}", trozos.next()?, trozos.next()?))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_abren_paginas() {
        assert!(es_pagina("https://ejemplo.es") && es_pagina("HTTP://ejemplo.es"));
        for no in [r"\\malo\x", "file:///C:/x.exe", "ms-settings:", "search-ms:query=x", "C:\\x.exe", "", "https:/", "ñ", "https://a\r\nb"] {
            assert!(!es_pagina(no), "{no}");
        }
    }

    /// Con un cliente de internet puesto, la librería iría a por cualquier imagen que nombrara una respuesta; y con el
    /// texto de una IA sin pasar por aquí, sus enlaces abrirían cualquier programa.
    #[test]
    fn nadie_le_da_internet_a_las_respuestas() {
        let mut por_ver = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        let mut vistos = 0;
        while let Some(carpeta) = por_ver.pop() {
            for uno in std::fs::read_dir(carpeta).unwrap().flatten().map(|uno| uno.path()) {
                if uno.is_dir() {
                    por_ver.push(uno);
                } else if uno.file_name().is_some_and(|nombre| nombre != "red.rs") {
                    let dice = std::fs::read_to_string(&uno).unwrap_or_default();
                    vistos += 1;
                    for no in ["with_http_client", "set_http_client", "TextView::new(", "TextView::markdown("] {
                        assert!(!dice.contains(no), "{}: {no}", uno.display());
                    }
                }
            }
        }
        assert!(vistos > 100, "{vistos}");
    }

    #[test]
    fn a_otro_ordenador_no_se_va() {
        let obra = Path::new(r"C:\obra");
        for no in [r"\\malo\x\pan.rs", "//malo/x/pan.rs", r"\\?\UNC\malo\x\pan.rs", r"\\.\UNC\malo\x", r"\\?\GLOBALROOT\Device\Mup\malo\x"] {
            assert!(es_de_otro(Path::new(no)), "{no}");
            assert_eq!(desde(obra, no), None, "{no}");
        }
        assert_eq!(desde(obra, r"src\pan.rs"), Some(r"C:\obra\src\pan.rs".into()));
        assert_eq!(desde(obra, r"D:\otra\pan.rs"), Some(r"D:\otra\pan.rs".into()));
        assert!(!es_de_otro(Path::new(r"\\?\C:\obra\pan.rs")) && es_de_otro(Path::new(r"\??\UNC\malo\x")));
    }

    #[test]
    fn lo_del_mismo_sitio_que_el_proyecto_si() {
        let obra = Path::new(r"\\Casa\Fotos\obra");
        assert!(desde(obra, "pan.rs").is_some() && desde(obra, r"\\casa\fotos\otra\pan.rs").is_some());
        // Ni otro ordenador ni otra cosa que comparta el mismo.
        assert!(desde(obra, r"\\malo\fotos\pan.rs").is_none() && desde(obra, r"\\casa\privado\pan.rs").is_none());
        assert!(desde(Path::new(r"\\?\UNC\casa\fotos\obra"), r"\\casa\fotos\pan.rs").is_some());
    }
}
