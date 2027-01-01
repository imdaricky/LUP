// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los archivos que nombra una respuesta: `src/tema.rs:42` se puede pulsar, aunque la IA no lo haya puesto como enlace.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::archivo::{Punto, separa_punto};
use crate::red;

/// Los signos que pueden ir pegados a un nombre sin ser suyos.
const ALREDEDOR: &[char] =
    &['(', ')', '[', ']', '{', '}', '«', '»', '“', '”', '"', '\'', '*', ',', '.', ';', ':', '!', '?', '¿', '¡'];

/// Un enlace de una respuesta a un archivo que está, y la línea si la dice. Los de internet, no.
pub(super) fn abre_enlace(enlace: &str, proyecto: &Path) -> Option<(PathBuf, Option<Punto>)> {
    if enlace.contains("://") || enlace.starts_with("mailto:") {
        return None;
    }
    let enlace = sin_codigo(enlace);
    let (ruta, punto) = separa_punto(&enlace);
    let esta = |ruta: &str| red::desde(proyecto, ruta).filter(|ruta| ruta.is_file());
    // «LEEME.md#las-teclas» también abre el archivo.
    let entera = esta(ruta).or_else(|| esta(ruta.split('#').next()?))?;
    Some((entera, punto))
}

/// La respuesta con los sitios que nombra puestos como enlaces, o nada si no nombra ninguno. `esta`: si ese archivo
/// existe. Solo los que llevan línea: con todos los demás, una respuesta larga se llenaría de azul.
pub(super) fn enlaza(texto: &str, esta: impl Fn(&str) -> bool) -> Option<String> {
    let mut nuevo = String::with_capacity(texto.len());
    let mut bloque: Option<&str> = None;
    let mut alguno = false;
    for linea in texto.split_inclusive('\n') {
        let dentro = linea.trim_start();
        let sangria = linea.len() - dentro.len();
        let valla = ["```", "~~~"].into_iter().find(|valla| dentro.starts_with(valla));
        if valla.is_some() && (bloque.is_none() || bloque == valla) {
            bloque = if bloque.is_some() { None } else { valla };
            nuevo += linea;
        } else if bloque.is_some() || (sangria >= 4 && !es_de_lista(dentro)) {
            // Es código: ahí un enlace se vería escrito.
            nuevo += linea;
        } else {
            alguno |= en_la_linea(linea, &esta, &mut nuevo);
        }
    }
    alguno.then_some(nuevo)
}

fn es_de_lista(linea: &str) -> bool {
    let sin_numero = linea.trim_start_matches(|letra: char| letra.is_ascii_digit());
    sin_numero.starts_with(['-', '*', '+', '.', ')'])
}

fn en_la_linea(linea: &str, esta: &impl Fn(&str) -> bool, nuevo: &mut String) -> bool {
    let mut alguno = false;
    let mut resto = linea;
    while let Some(letra) = resto.chars().next() {
        let largo = match letra {
            '`' => {
                let comillas = resto.len() - resto.trim_start_matches('`').len();
                let codigo = resto[comillas..].find(&resto[..comillas]).map(|fin| &resto[comillas..comillas + fin]);
                let largo = codigo.map_or(comillas, |codigo| codigo.len() + comillas * 2);
                alguno |= pon(&resto[..largo], codigo.unwrap_or_default(), esta, nuevo);
                largo
            }
            // Lo que ya es un enlace se queda como está.
            '[' | '<' => {
                let largo = ya_es_enlace(resto).unwrap_or(1);
                nuevo.push_str(&resto[..largo]);
                largo
            }
            _ if letra.is_whitespace() || letra == '|' || ALREDEDOR.contains(&letra) => {
                nuevo.push(letra);
                letra.len_utf8()
            }
            _ => {
                let palabra = resto.find(|letra: char| letra.is_whitespace() || matches!(letra, '|' | '`' | '[' | '<'));
                let palabra = &resto[..palabra.unwrap_or(resto.len())];
                let nombre = palabra.trim_end_matches(ALREDEDOR);
                alguno |= pon(nombre, nombre, esta, nuevo);
                nombre.len()
            }
        };
        resto = &resto[largo..];
    }
    alguno
}

/// Pone `visto`, como enlace si `nombre` es un archivo con su línea.
fn pon(visto: &str, nombre: &str, esta: &impl Fn(&str) -> bool, nuevo: &mut String) -> bool {
    let (ruta, punto) = separa_punto(nombre);
    let Some(punto) = punto.filter(|_| !nombre.contains("://") && !visto.contains(['[', ']']) && esta(ruta)) else {
        nuevo.push_str(visto);
        return false;
    };
    let _ = write!(nuevo, "[{visto}]({}#L{}", con_codigo(ruta), punto.linea);
    if punto.hasta > punto.linea {
        let _ = write!(nuevo, "-L{}", punto.hasta);
    }
    nuevo.push(')');
    true
}

/// Lo que ocupa el enlace que empieza ahí, si lo es: «[esto](aquí)» o «<https://…>».
fn ya_es_enlace(texto: &str) -> Option<usize> {
    if texto.starts_with('<') {
        let fin = texto.find('>')?;
        return texto[..fin].contains("://").then_some(fin + 1);
    }
    let mut hondo = 0;
    let cierra = texto.char_indices().find_map(|(ix, letra)| {
        hondo += match letra {
            '[' => 1,
            ']' => -1,
            _ => 0,
        };
        (hondo == 0).then_some(ix)
    })?;
    let detras = texto[cierra + 1..].strip_prefix('(')?;
    Some(cierra + 2 + detras.find(')')? + 1)
}

/// Lo que en un enlace querría decir otra cosa, con su código: «%20».
fn con_codigo(ruta: &str) -> String {
    let mut escrito = String::with_capacity(ruta.len());
    for letra in ruta.chars() {
        match letra {
            '\\' => escrito.push('/'),
            ' ' | '(' | ')' | '<' | '>' | '%' | '#' | '*' | '_' => {
                let _ = write!(escrito, "%{:02X}", letra as u32);
            }
            otra => escrito.push(otra),
        }
    }
    escrito
}

pub(super) fn sin_codigo(enlace: &str) -> String {
    let mut bytes = Vec::with_capacity(enlace.len());
    let mut resto = enlace.as_bytes();
    while let Some((primero, siguen)) = resto.split_first() {
        let codigo = (*primero == b'%')
            .then(|| std::str::from_utf8(siguen.get(..2)?).ok())
            .flatten()
            .filter(|cifras| cifras.bytes().all(|cifra| cifra.is_ascii_hexdigit()))
            .and_then(|cifras| u8::from_str_radix(cifras, 16).ok());
        bytes.push(codigo.unwrap_or(*primero));
        resto = &siguen[if codigo.is_some() { 2 } else { 0 }..];
    }
    String::from_utf8(bytes).unwrap_or_else(|_| enlace.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::{abre_enlace, enlaza};
    use crate::archivo::Punto;
    use crate::repo::pruebas::{Carpeta, pon};

    fn con(texto: &str) -> Option<String> {
        enlaza(texto, |ruta| ["src/tema.rs", "mi carpeta/ñu (1).rs", "a_b_c.rs", "C:\\casa\\x.rs"].contains(&ruta))
    }

    #[test]
    fn un_archivo_con_su_linea_se_puede_pulsar() {
        for (dicho, queda) in [
            ("Está en `src/tema.rs:42`.", "Está en [`src/tema.rs:42`](src/tema.rs#L42)."),
            ("Mira src/tema.rs:42, ahí.", "Mira [src/tema.rs:42](src/tema.rs#L42), ahí."),
            ("**src/tema.rs:42:7**", "**[src/tema.rs:42:7](src/tema.rs#L42)**"),
            ("(src/tema.rs:42-50)", "([src/tema.rs:42-50](src/tema.rs#L42-L50))"),
            ("- `src/tema.rs#L42`\n", "- [`src/tema.rs#L42`](src/tema.rs#L42)\n"),
            ("`mi carpeta/ñu (1).rs:3`", "[`mi carpeta/ñu (1).rs:3`](mi%20carpeta/ñu%20%281%29.rs#L3)"),
            ("a_b_c.rs:1", "[a_b_c.rs:1](a%5Fb%5Fc.rs#L1)"),
            ("`C:\\casa\\x.rs:9`", "[`C:\\casa\\x.rs:9`](C:/casa/x.rs#L9)"),
            ("|src/tema.rs:4|sí|", "|[src/tema.rs:4](src/tema.rs#L4)|sí|"),
        ] {
            assert_eq!(con(dicho).as_deref(), Some(queda), "{dicho}");
        }
    }

    #[test]
    fn lo_demas_no_se_toca() {
        for dicho in [
            "Está en `src/tema.rs`.",
            "No existe `src/otro.rs:42`.",
            "A las 12:30, en localhost:8080",
            "Ya es un enlace: [src/tema.rs:42](src/tema.rs#L42)",
            "[`src/tema.rs:42`](src/tema.rs)",
            "https://ejemplo.es/src/tema.rs:42 y <https://ejemplo.es/a:1>",
            "```\nsrc/tema.rs:42\n```",
            "~~~sh\n```\nsrc/tema.rs:42\n~~~",
            "    src/tema.rs:42",
            "`suelta y sin cerrar",
            "[ ] `` ` ``",
            "",
        ] {
            assert_eq!(con(dicho), None, "{dicho}");
        }
        assert_eq!(con("```\na\n```\nsrc/tema.rs:1").unwrap(), "```\na\n```\n[src/tema.rs:1](src/tema.rs#L1)");
    }

    #[test]
    fn el_enlace_abre_el_archivo_en_su_linea() {
        let carpeta = Carpeta::nueva("enlaces");
        pon(&carpeta, "src/tema.rs", "a");
        pon(&carpeta, "mi carpeta/ñu (1).rs", "a");
        let abre = |enlace: &str| {
            let (ruta, punto) = abre_enlace(enlace, &carpeta)?;
            Some((ruta.strip_prefix(&*carpeta).unwrap().to_string_lossy().replace('\\', "/"), punto))
        };
        let en = |linea| Some(Punto::en(linea));
        assert_eq!(abre("src/tema.rs"), Some(("src/tema.rs".into(), None)));
        assert_eq!(abre("src/tema.rs#L42"), Some(("src/tema.rs".into(), en(42))));
        assert_eq!(abre("src/tema.rs:42"), Some(("src/tema.rs".into(), en(42))));
        assert_eq!(abre("src/tema.rs#algo"), Some(("src/tema.rs".into(), None)));
        assert_eq!(abre("mi%20carpeta/%C3%B1u%20(1).rs#L3"), Some(("mi carpeta/ñu (1).rs".into(), en(3))));
        for no in ["src", "no.rs:3", "https://ejemplo.es/src/tema.rs", "mailto:a", "%", r"\\malo\x\tema.rs", "//malo/x/tema.rs"] {
            assert_eq!(abre(no), None, "{no}");
        }
        // Lo que se enlaza es lo que luego se abre.
        let texto = "Ve a `mi carpeta/ñu (1).rs:3-5`";
        let enlazado = enlaza(texto, |ruta| carpeta.join(ruta).is_file()).unwrap();
        let (_, destino) = enlazado.rsplit_once("](").unwrap();
        assert_eq!(abre(destino.trim_end_matches(')')).unwrap().1, Some(Punto { hasta: 5, ..Punto::en(3) }));
    }
}
