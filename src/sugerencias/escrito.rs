// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Qué se está escribiendo donde está el cursor, y qué queda escrito al elegir algo de la lista.

use std::ops::Range;
use std::path::Path;

use gpui_kit::component::input::TextareaState;
use gpui_kit::{Context, Window};

use crate::idioma::t;
use crate::piezas::ruta_corta;

/// Lo que se está escribiendo justo antes del cursor, si es de lo que tiene lista.
#[derive(Debug, Clone, PartialEq)]
pub struct AMedias {
    pub que: Que,
    /// Desde su marca hasta el cursor.
    pub trozo: Range<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Que {
    /// «/rev», al principio del texto.
    Orden(String),
    /// «/modo plan»: lo que va detrás de una orden.
    Detras { orden: String, pide: String },
    /// «@src/ma», al empezar cualquier palabra. Las barras, siempre como las de git.
    Nombre(String),
}

pub fn a_medias(texto: &str, cursor: usize) -> Option<AMedias> {
    let antes = texto.get(..cursor)?;
    if let Some((desde, nombre)) = antes.rmatch_indices('@').find_map(|(ix, _)| Some((ix, nombre_en(antes, ix)?))) {
        return Some(AMedias { que: Que::Nombre(nombre.replace('\\', "/")), trozo: desde..cursor });
    }
    let orden = antes.strip_prefix('/').filter(|orden| !orden.contains('\n'))?;
    let que = match orden.split_once(' ') {
        None => Que::Orden(orden.into()),
        Some((orden, pide)) => Que::Detras { orden: orden.into(), pide: pide.into() },
    };
    Some(AMedias { que, trozo: 0..cursor })
}

/// Si acaba en algo que se está nombrando con «@».
pub fn nombra_algo(texto: &str) -> bool {
    matches!(a_medias(texto, texto.len()), Some(AMedias { que: Que::Nombre(_), .. }))
}

/// Lo que se nombra con la «@» que hay en `arroba`, si sigue sin acabar. Entre comillas caben espacios.
fn nombre_en(antes: &str, arroba: usize) -> Option<&str> {
    let pegada = antes[..arroba].chars().next_back().is_some_and(|letra| !letra.is_whitespace());
    let nombre = &antes[arroba + 1..];
    let (nombre, acabado) = match nombre.strip_prefix('"') {
        Some(entre) => (entre, entre.contains(['"', '\n'])),
        None => (nombre, nombre.contains(char::is_whitespace)),
    };
    (!pegada && !acabado).then_some(nombre)
}

/// Un archivo o una carpeta, como se nombra: entre comillas si lleva espacios.
pub fn nombrado(ruta: &str) -> String {
    if ruta.contains(char::is_whitespace) { format!("@\"{ruta}\"") } else { format!("@{ruta}") }
}

/// Unas líneas de un archivo. Claude adjunta solo esas si se le dicen así, con las comillas por fuera:
/// `@src/tema.rs#L42-58` (comprobado el 27 de diciembre de 2026). Las demás leen lo escrito tal cual, y ahí va con
/// palabras.
fn nombrado_en(ruta: &str, (desde, hasta): (usize, usize), a_claude: bool) -> String {
    match (a_claude, desde == hasta) {
        (true, true) => nombrado(&format!("{ruta}#L{desde}")),
        (true, false) => nombrado(&format!("{ruta}#L{desde}-{hasta}")),
        (false, true) => t!("{} (línea {desde})", nombrado(ruta)),
        (false, false) => t!("{} (líneas {desde} a {hasta})", nombrado(ruta)),
    }
}

/// Cómo se nombra el archivo a quien trabaja en esa carpeta, entero o solo unas líneas.
pub fn nombra(ruta: &Path, lineas: Option<(usize, usize)>, carpeta: &Path, a_claude: bool) -> String {
    let corta = ruta_corta(&ruta.to_string_lossy(), carpeta).replace('\\', "/");
    lineas.map_or_else(|| nombrado(&corta), |lineas| nombrado_en(&corta, lineas, a_claude))
}

/// Lo escribe donde esté el cursor, separado de lo que haya. Lo marcado se queda: no se borra nada.
pub fn pon_aparte(cuadro: &mut TextareaState, dicho: &str, window: &mut Window, cx: &mut Context<TextareaState>) {
    let cursor = cuadro.selected_range().end;
    cuadro.set_selected_range(cursor..cursor, cx);
    let pegado = cuadro.value()[..cursor].chars().next_back().is_some_and(|letra| !letra.is_whitespace());
    cuadro.insert(format!("{}{dicho} ", if pegado { " " } else { "" }), window, cx);
}

/// Una carpeta en la que se va a seguir buscando: las comillas ya se cerrarán.
pub fn por_dentro(carpeta: &str) -> String {
    let dicha = nombrado(carpeta);
    dicha.strip_suffix('"').unwrap_or(&dicha).to_string()
}

/// Qué trozo del texto hay que cambiar para dejar puesto lo elegido, y por qué. Lo que ya está acabado
/// lleva detrás un espacio, y uno solo.
pub fn cambio(texto: &str, trozo: &Range<usize>, puesto: &str, acabado: bool) -> (Range<usize>, String) {
    // Con el cursor a mitad de algo ya escrito, lo de detrás puede ser el final de lo mismo que se elige. Si
    // no lo es, es otra palabra, y no se toca.
    let detras = &texto[trozo.end..];
    let es_lo_mismo = |hasta: &usize| {
        let resto = puesto.strip_suffix(&texto[trozo.start + 1..*hasta]);
        resto.is_some_and(|resto| !resto.ends_with(char::is_alphanumeric))
    };
    let comilla = detras.find('"').map(|ix| trozo.end + ix + 1);
    let palabra = trozo.end + detras.find(char::is_whitespace).unwrap_or(detras.len());
    let mut hasta = [comilla, Some(palabra)].into_iter().flatten().find(es_lo_mismo).unwrap_or(trozo.end);
    let sobra = puesto.is_empty() && (trozo.start == 0 || texto[..trozo.start].ends_with(' '));
    if (acabado || sobra) && texto[hasta..].starts_with(' ') {
        hasta += 1;
    }
    (trozo.start..hasta, if acabado { format!("{puesto} ") } else { puesto.to_string() })
}

/// Si al poner lo elegido se nota. El espacio de detrás de lo que ya está acabado no cuenta.
pub fn cambia_algo(texto: &str, trozo: &Range<usize>, puesto: &str, acabado: bool) -> bool {
    let (trozo, puesto) = cambio(texto, trozo, puesto, acabado);
    let habia = &texto[trozo];
    if acabado { habia.trim_end() != puesto.trim_end() } else { habia != puesto }
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{Que, a_medias, cambia_algo, cambio, nombra, nombrado, por_dentro};

    /// Lo que se está escribiendo en «|», con el trozo del texto que es.
    fn mira(dicho: &str) -> Option<(Que, String)> {
        let cursor = dicho.find('|').expect("falta decir dónde está el cursor");
        let texto = dicho.replace('|', "");
        let a_medias = a_medias(&texto, cursor)?;
        Some((a_medias.que, texto[a_medias.trozo].to_string()))
    }

    fn orden(dicho: &str) -> Option<(Que, String)> {
        Some((Que::Orden(dicho.into()), format!("/{dicho}")))
    }

    fn nombre(dicho: &str, trozo: &str) -> Option<(Que, String)> {
        Some((Que::Nombre(dicho.into()), trozo.into()))
    }

    #[test]
    fn una_orden_va_al_principio_del_texto() {
        assert_eq!(mira("/|"), orden(""));
        assert_eq!(mira("/rev|"), orden("rev"));
        assert_eq!(mira("/re|v y más"), orden("re"));
        assert_eq!(mira("mira /rev|"), None);
        assert_eq!(mira("|/rev"), None);
        assert_eq!(mira("/rev\nmás|"), None);
        assert_eq!(mira("|"), None);
    }

    #[test]
    fn detras_de_una_orden_va_lo_suyo() {
        let detras = |pide: &str| {
            let que = Que::Detras { orden: "modo".into(), pide: pide.into() };
            Some((que, format!("/modo {pide}")))
        };
        assert_eq!(mira("/modo |"), detras(""));
        assert_eq!(mira("/modo solo pl|"), detras("solo pl"));
    }

    #[test]
    fn se_nombra_algo_al_empezar_cualquier_palabra() {
        assert_eq!(mira("@|"), nombre("", "@"));
        assert_eq!(mira("mira @src|"), nombre("src", "@src"));
        assert_eq!(mira("año @s| y más"), nombre("s", "@s"));
        assert_eq!(mira("mira\n@src/ma|"), nombre("src/ma", "@src/ma"));
        assert_eq!(mira("/compact mira @a|"), nombre("a", "@a"));
        assert_eq!(mira("@src\\ma|"), nombre("src/ma", "@src\\ma"));
        assert_eq!(mira("correo@casa|"), None);
        assert_eq!(mira("mira @src |"), None);
        assert_eq!(mira("mira @a.rs y|"), None);
    }

    #[test]
    fn entre_comillas_caben_los_espacios() {
        assert_eq!(mira("mira @\"mi carpeta/x|"), nombre("mi carpeta/x", "@\"mi carpeta/x"));
        assert_eq!(mira("mira @\"mi carpeta/x.md\" |"), None);
        assert_eq!(mira("mira @\"mi carpeta\ny otra cosa|"), None);
        assert_eq!(nombrado("mi carpeta/x.md"), "@\"mi carpeta/x.md\"");
        assert_eq!(nombrado("src/main.rs"), "@src/main.rs");
        assert_eq!(por_dentro("mi carpeta/"), "@\"mi carpeta/");
        assert_eq!(por_dentro("src/"), "@src/");
    }

    #[test]
    fn unas_lineas_se_nombran_como_las_entiende_cada_una() {
        let di = |ruta: &str, lineas, a_claude| nombra(Path::new(ruta), lineas, Path::new(r"C:\pan"), a_claude);
        assert_eq!(di(r"C:\pan\src\horno.rs", Some((26, 29)), true), "@src/horno.rs#L26-29");
        assert_eq!(di(r"C:\pan\src\horno.rs", Some((26, 26)), true), "@src/horno.rs#L26");
        assert_eq!(di(r"C:\pan\mis datos\ñu.md", Some((1, 2)), true), "@\"mis datos/ñu.md#L1-2\"");
        assert_eq!(di(r"C:\pan\src\horno.rs", Some((26, 29)), false), "@src/horno.rs (líneas 26 a 29)");
        assert_eq!(di(r"C:\pan\mis datos\ñu.md", Some((7, 7)), false), "@\"mis datos/ñu.md\" (línea 7)");
        // Sin nada marcado es el archivo entero, y de fuera de la carpeta va con toda su ruta.
        assert_eq!(di(r"C:\pan\src\horno.rs", None, true), "@src/horno.rs");
        assert_eq!(di(r"D:\otra\a.rs", Some((3, 4)), true), "@D:/otra/a.rs#L3-4");
    }

    /// Cómo queda el texto, con el cursor en «|», al elegir `puesto`.
    fn queda(dicho: &str, puesto: &str, acabado: bool) -> String {
        let cursor = dicho.find('|').expect("falta decir dónde está el cursor");
        let mut texto = dicho.replace('|', "");
        let trozo = a_medias(&texto, cursor).expect("no se está escribiendo nada").trozo;
        let (trozo, puesto) = cambio(&texto, &trozo, puesto, acabado);
        texto.replace_range(trozo.clone(), &puesto);
        texto.insert(trozo.start + puesto.len(), '|');
        texto
    }

    #[test]
    fn lo_elegido_ocupa_el_sitio_de_lo_escrito() {
        assert_eq!(queda("mira @ma|", "@src/main.rs", true), "mira @src/main.rs |");
        assert_eq!(queda("mira @sr|", "@src/", false), "mira @src/|");
        assert_eq!(queda("/com|", "/compact", true), "/compact |");
        // Sin dos espacios seguidos.
        assert_eq!(queda("mira @ma| y dime", "@src/main.rs", true), "mira @src/main.rs |y dime");
    }

    #[test]
    fn la_palabra_de_detras_no_se_toca() {
        assert_eq!(queda("mira @ma|esto", "@src/main.rs", true), "mira @src/main.rs |esto");
        assert_eq!(queda("/re|vista", "/review", true), "/review |vista");
        assert_eq!(queda("mira @|a ver", "@casa", true), "mira @casa |a ver");
        // Salvo que sea el final de lo mismo que se elige.
        assert_eq!(queda("mira @src/ma|in.rs y", "@src/main.rs", true), "mira @src/main.rs |y");
        assert_eq!(queda("@\"mi carpeta/x|.md\" y", "@\"mi carpeta/x.md\"", true), "@\"mi carpeta/x.md\" |y");
    }

    #[test]
    fn si_con_la_elegida_no_cambia_nada_el_intro_manda_el_mensaje() {
        let cambia = |dicho: &str, puesto: &str, acabado: bool| {
            let trozo = a_medias(dicho, dicho.len()).expect("no se está escribiendo nada").trozo;
            cambia_algo(dicho, &trozo, puesto, acabado)
        };
        assert!(cambia("/com", "/compact", true));
        assert!(!cambia("/compact", "/compact", true));
        assert!(!cambia("mira @src/", "@src/", true));
        assert!(cambia("mira @src", "@src/", false));
        // «/modo» no se manda: le falta decir cuál.
        assert!(cambia("/modo", "/modo ", false));
    }

    #[test]
    fn lo_que_se_hace_en_el_momento_no_deja_nada_escrito() {
        assert_eq!(queda("/terminal|", "", false), "|");
        assert_eq!(queda("/modo plan| hola", "", false), "|hola");
        assert_eq!(queda("mira @co| esto", "", false), "mira |esto");
    }
}
