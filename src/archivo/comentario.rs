// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Comentar y quitar el comentario, según el lenguaje.

use std::ops::Range;
use std::path::Path;

use super::lineas::{Marca, Retoque, bloques, fin, principio, tras};
use crate::piezas::nombre_de;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Comentario {
    /// Delante de cada línea.
    Linea(&'static str),
    /// Alrededor de todo.
    Entre(&'static str, &'static str),
}

/// Cómo se comenta en ese archivo, si es que se puede: en un JSON, por ejemplo, no.
pub fn de_archivo(ruta: &Path) -> Option<Comentario> {
    use Comentario::{Entre, Linea};
    let nombre = nombre_de(ruta).to_lowercase();
    let acaba = ruta.extension().map(|fin| fin.to_string_lossy().to_lowercase()).unwrap_or_default();
    Some(match acaba.as_str() {
        "rs" | "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" | "c" | "h" | "cc" | "cpp" | "cxx" | "hpp"
        | "cs" | "java" | "kt" | "kts" | "swift" | "go" | "dart" | "scala" | "php" | "scss" | "less" | "jsonc"
        | "json5" | "proto" | "zig" | "groovy" | "gradle" | "sol" | "fs" | "glsl" | "hlsl" | "wgsl" => Linea("//"),
        "py" | "pyi" | "rb" | "sh" | "bash" | "zsh" | "fish" | "toml" | "yaml" | "yml" | "ps1" | "psm1" | "psd1"
        | "pl" | "r" | "jl" | "nix" | "tf" | "hcl" | "conf" | "cfg" | "properties" | "env" | "mk" | "cmake" | "ex"
        | "exs" | "graphql" | "gql" => Linea("#"),
        "sql" | "lua" | "hs" | "elm" => Linea("--"),
        "ini" | "asm" | "lisp" | "clj" | "el" | "scm" | "ahk" | "reg" => Linea(";"),
        "tex" | "erl" => Linea("%"),
        "bat" | "cmd" => Linea("REM"),
        "vb" | "vbs" | "bas" => Linea("'"),
        "html" | "htm" | "xhtml" | "xml" | "svg" | "vue" | "svelte" | "astro" | "md" | "markdown" | "xaml" => {
            Entre("<!--", "-->")
        }
        "css" => Entre("/*", "*/"),
        _ => match nombre.as_str() {
            "dockerfile" | "containerfile" | "makefile" | "gemfile" | "rakefile" | "codeowners" | ".gitignore"
            | ".gitattributes" | ".dockerignore" | ".npmrc" | ".editorconfig" => Linea("#"),
            // «.env.local» y las demás.
            otro if otro.starts_with(".env") => Linea("#"),
            _ => return None,
        },
    })
}

/// Comenta las líneas marcadas o, si ya lo están todas, les quita el comentario.
pub fn comenta(texto: &str, marcas: &[Marca], como: Comentario) -> Option<Retoque> {
    let bloques = bloques(texto, marcas);
    let cambios = match como {
        Comentario::Linea(signo) => por_lineas(texto, &bloques, signo),
        Comentario::Entre(abre, cierra) => {
            bloques.iter().filter_map(|bloque| alrededor(texto, bloque, abre, cierra)).flatten().collect()
        }
    };
    if cambios.is_empty() {
        return None;
    }
    let corre = |(marca, delante): &Marca| {
        // Lo marcado se queda con el signo dentro; un cursor a secas, detrás de él.
        let desde = tras(&cambios, marca.start, marca.is_empty());
        (desde..tras(&cambios, marca.end, true).max(desde), *delante)
    };
    Some(Retoque { marcas: marcas.iter().map(corre).collect(), cambios })
}

fn por_lineas(texto: &str, bloques: &[Range<usize>], signo: &str) -> Vec<(Range<usize>, String)> {
    let mut lineas = vec![];
    for bloque in bloques {
        let mut desde = bloque.start;
        while desde <= bloque.end {
            let hasta = fin(texto, desde);
            lineas.push(desde..hasta);
            desde = hasta + 1;
        }
    }
    let blancos = |linea: &Range<usize>| {
        let suya = &texto[linea.clone()];
        suya.len() - suya.trim_start().len()
    };
    // Las vacías no se tocan, salvo que no haya otra cosa.
    if lineas.iter().any(|linea| blancos(linea) < linea.len()) {
        lineas.retain(|linea| blancos(linea) < linea.len());
    }
    let comentada = |linea: &Range<usize>| {
        let resto = texto[linea.start + blancos(linea)..linea.end].strip_prefix(signo);
        // «///» y «//!» son la explicación de lo de debajo, no una línea apartada: sin las barras no quiere decir nada.
        resto.is_some_and(|resto| signo != "//" || !resto.starts_with(['/', '!']))
    };
    if lineas.iter().all(comentada) {
        let quita = |linea: &Range<usize>| {
            let desde = linea.start + blancos(linea);
            let hasta = desde + signo.len();
            // Con el espacio que se puso detrás.
            (desde..hasta + usize::from(texto[hasta..linea.end].starts_with(' ')), String::new())
        };
        return lineas.iter().map(quita).collect();
    }
    // Todos a la misma altura, la de la que menos sangría tiene.
    let altura = lineas.iter().map(blancos).min().unwrap_or(0);
    lineas.iter().map(|linea| (linea.start + altura..linea.start + altura, format!("{signo} "))).collect()
}

fn alrededor(texto: &str, bloque: &Range<usize>, abre: &str, cierra: &str) -> Option<Vec<(Range<usize>, String)>> {
    let dentro = texto[bloque.clone()].trim();
    if dentro.is_empty() {
        return None;
    }
    let desde = bloque.start + (bloque.len() - texto[bloque.clone()].trim_start().len());
    let hasta = desde + dentro.len();
    let nudo = dentro.strip_prefix(abre).and_then(|resto| resto.strip_suffix(cierra));
    // Un comentario no puede llevar otro dentro: se cerraría antes de tiempo y lo de detrás quedaría suelto.
    if nudo.unwrap_or(dentro).contains(cierra) {
        return None;
    }
    Some(match nudo {
        Some(nudo) => {
            let delante = abre.len() + usize::from(nudo.starts_with(' '));
            let detras = cierra.len() + usize::from(nudo.len() > 1 && nudo.ends_with(' '));
            vec![(desde..desde + delante, String::new()), (hasta - detras..hasta, String::new())]
        }
        None => vec![(desde..desde, format!("{abre} ")), (hasta..hasta, format!(" {cierra}"))],
    })
}

/// Lo que sangra ese texto: cuántos espacios, o un tabulador. `None`: no se ve en ninguna línea.
pub fn sangria(texto: &str) -> Option<(usize, bool)> {
    let (mut veces, mut tabuladores, mut antes) = ([0usize; 9], 0usize, 0usize);
    for linea in texto.lines().take(2_000).filter(|linea| !linea.trim().is_empty()) {
        if linea.starts_with('\t') {
            tabuladores += 1;
            continue;
        }
        let espacios = linea.len() - linea.trim_start_matches(' ').len();
        // Cuenta lo que se entra de una línea a la siguiente, y no lo que lleva: así lo muy hondo no engaña.
        if let Some(entra @ 2..=8) = espacios.checked_sub(antes) {
            veces[entra] += 1;
        }
        antes = espacios;
    }
    let (cuanto, visto) = veces.iter().enumerate().rev().max_by_key(|(_, veces)| **veces)?;
    match (tabuladores, *visto) {
        (0, 0) => None,
        (tabuladores, visto) if tabuladores > visto => Some((4, true)),
        _ => Some((cuanto, false)),
    }
}

/// La línea, contando desde cero, en la que cae ese byte.
pub fn fila(texto: &str, byte: usize) -> usize {
    texto.as_bytes()[..principio(texto, byte)].iter().filter(|letra| **letra == b'\n').count()
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::super::lineas::pruebas::{aplica, lee, pinta};
    use super::{Comentario, comenta, de_archivo, fila, sangria};

    fn con(archivo: &str, dibujo: &str) -> Option<String> {
        let (texto, marcas) = lee(dibujo);
        let retoque = comenta(&texto, &marcas, de_archivo(Path::new(archivo))?)?;
        Some(pinta(&aplica(&texto, &retoque), &retoque.marcas))
    }

    #[test]
    fn cada_lenguaje_comenta_a_su_manera() {
        for (archivo, antes, despues) in [
            ("a.rs", "let pan|;", "// let pan|;"),
            ("a.TSX", "|pan()", "// |pan()"),
            ("a.py", "    pan|", "    # pan|"),
            ("a.sql", "select|", "-- select|"),
            ("a.html", "  <b>pan</b>|", "  <!-- <b>pan</b> -->|"),
            ("a.css", ".pan| {}", "/* .pan| {} */"),
            ("Dockerfile", "RUN| x", "# RUN| x"),
            (".env.local", "|A=1", "# |A=1"),
        ] {
            assert_eq!(con(archivo, antes).as_deref(), Some(despues), "{archivo}");
            // Y otra vez lo deja como estaba.
            assert_eq!(con(archivo, despues).as_deref(), Some(antes), "{archivo}");
        }
        for sin in ["a.json", "a.txt", "LICENSE", "a.csv"] {
            assert_eq!(con(sin, "pan|"), None, "{sin}");
        }
    }

    #[test]
    fn varias_lineas_van_a_la_altura_de_la_menos_metida() {
        let suelto = "[fn pan() {\n    amasa();\n\n    // ya\n}]\n";
        let comentado = "[// fn pan() {\n//     amasa();\n\n//     // ya\n// }]\n";
        assert_eq!(con("a.rs", suelto).unwrap(), comentado);
        assert_eq!(con("a.rs", comentado).unwrap(), suelto);
        // Dentro de una función, a la altura de lo de dentro. Con tabuladores, igual.
        assert_eq!(con("a.rs", "{\n    [a\n        b]\n}").unwrap(), "{\n    [// a\n    //     b]\n}");
        assert_eq!(con("a.go", "[\ta\n\t\tb]").unwrap(), "[\t// a\n\t// \tb]");
        // Con una sin comentar, se comentan todas.
        assert_eq!(con("a.rs", "[// a\nb]").unwrap(), "[// // a\n// b]");
    }

    #[test]
    fn lo_comentado_sin_espacio_tambien_se_quita() {
        assert_eq!(con("a.rs", "//pan|").unwrap(), "pan|");
        assert_eq!(con("a.html", "<!--pan-->|").unwrap(), "pan|");
        assert_eq!(con("a.css", "/**/|"), Some("|".into()));
    }

    #[test]
    fn una_explicacion_se_aparta_entera() {
        assert_eq!(con("a.rs", "/// Pan.|\n").unwrap(), "// /// Pan.|\n");
        assert_eq!(con("a.rs", "// /// Pan.|\n").unwrap(), "/// Pan.|\n");
        assert_eq!(con("a.rs", "[//! Pan.\nlet a;]").unwrap(), "[// //! Pan.\n// let a;]");
    }

    #[test]
    fn varios_cursores_tildes_y_lineas_vacias() {
        assert_eq!(con("a.rs", "ñu|\nb\n🥖|\n").unwrap(), "// ñu|\nb\n// 🥖|\n");
        // En una vacía se empieza un comentario. En las que van alrededor, no hay alrededor de qué.
        assert_eq!(con("a.rs", "a\n|\nb").unwrap(), "a\n// |\nb");
        assert_eq!(con("a.css", "|\nb"), None);
    }

    #[test]
    fn un_comentario_no_se_mete_dentro_de_otro() {
        assert_eq!(con("a.css", "[a {}\n/* ya */\nb {}]"), None);
        assert_eq!(con("a.css", "[/* a */\nb {}\n/* c */]"), None);
        assert_eq!(con("a.html", "[<b>\n  pan\n</b>]\n").unwrap(), "[<!-- <b>\n  pan\n</b> -->]\n");
    }

    #[test]
    fn la_sangria_se_saca_de_lo_escrito() {
        assert_eq!(sangria("fn a() {\n    b();\n    if c {\n        d();\n    }\n}\n"), Some((4, false)));
        assert_eq!(sangria("a:\n  b:\n    c: 1\n  d: 2\n"), Some((2, false)));
        assert_eq!(sangria("a {\n\tb\n\t\tc\n}\n"), Some((4, true)));
        assert_eq!(sangria("uno\ndos\n"), None);
        assert_eq!(sangria(""), None);
    }

    #[test]
    fn la_fila_de_un_byte() {
        assert_eq!([0, 3, 4, 5].map(|byte| fila("año\nb", byte)), [0, 0, 0, 1]);
        assert_eq!(de_archivo(Path::new("C:\\ñu\\Makefile")), Some(Comentario::Linea("#")));
    }
}
