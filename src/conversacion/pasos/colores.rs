// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los colores de un trozo de código a la vista: palabras de la lengua, textos, números y comentarios. El editor lo hace
//! mejor, pero necesita el archivo entero; aquí basta con unas líneas sueltas, que se repasan cada vez que se dibujan.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tono {
    /// Las que son de la lengua: «fn», «return», «true».
    Palabra,
    Numero,
    Texto,
    Comentario,
    /// El título de un texto con formato.
    Titulo,
}

/// Lo que hay que saber de una lengua para darle color.
#[derive(Debug)]
pub struct Lengua {
    palabras: &'static str,
    /// Con qué empieza un comentario que llega hasta el final de la línea.
    linea: &'static [&'static str],
    /// Los que tienen principio y fin, y pueden durar varias líneas.
    trozos: &'static [(&'static str, &'static str, Tono)],
    comillas: &'static str,
    rara: Rara,
}

/// En qué se sale de lo corriente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rara {
    Nada,
    /// Un «'» suelto es un nombre de vida, no un texto.
    Vidas,
    /// Lo que va delante de «:» es un nombre, no un texto.
    Claves,
    Etiquetas,
    Prosa,
}

const DE_C: &[(&str, &str, Tono)] = &[("/*", "*/", Tono::Comentario)];

const RUST: Lengua = Lengua {
    palabras: "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod \
        move mut pub ref return self Self static struct super trait true type unsafe use where while",
    linea: &["//"],
    trozos: DE_C,
    comillas: "\"",
    rara: Rara::Vidas,
};
const JS: Lengua = Lengua {
    palabras: "abstract as async await break case catch class const continue debugger declare default delete do else enum \
        export extends false finally for from function get if implements import in instanceof interface let new null of \
        private protected public readonly return satisfies set static super switch this throw true try type typeof \
        undefined var void while yield",
    linea: &["//"],
    trozos: &[("/*", "*/", Tono::Comentario), ("`", "`", Tono::Texto)],
    comillas: "\"'",
    rara: Rara::Nada,
};
const PYTHON: Lengua = Lengua {
    palabras: "and as assert async await break class continue def del elif else except False finally for from global if \
        import in is lambda match None nonlocal not or pass raise return self True try while with yield",
    linea: &["#"],
    trozos: &[("\"\"\"", "\"\"\"", Tono::Texto), ("'''", "'''", Tono::Texto)],
    comillas: "\"'",
    rara: Rara::Nada,
};
/// C, C++, C#, Java, Go, Swift, Kotlin, Dart, PHP: se parecen lo bastante.
const COMO_C: Lengua = Lengua {
    palabras: "abstract auto bool break byte case catch char class const continue def default defer delete do double \
        else enum explicit extends extern false final finally float for foreach func fun function go goto guard if \
        implements import in include inline int interface internal let long map namespace new nil null nullptr operator \
        override package private protected public range readonly return self short signed sizeof static string struct \
        super switch template this throw throws true try type typedef typename union unsigned use using val var virtual \
        void volatile when where while yield",
    linea: &["//"],
    trozos: DE_C,
    comillas: "\"'",
    rara: Rara::Nada,
};
const ORDENES: Lengua = Lengua {
    palabras: "case cd do done echo elif else esac exit export fi for function if in local param return set then trap \
        until while",
    linea: &["#"],
    trozos: &[("<#", "#>", Tono::Comentario)],
    comillas: "\"'",
    rara: Rara::Nada,
};
const SQL: Lengua = Lengua {
    palabras: "add all alter and as asc between by case check constraint create default delete desc distinct drop else end \
        exists false foreign from function group having if in index insert into is join key left like limit not null on \
        or order outer policy primary references right returns select set table then true union unique update using \
        values view when where with ADD ALL ALTER AND AS ASC BETWEEN BY CASE CHECK CONSTRAINT CREATE DEFAULT DELETE DESC \
        DISTINCT DROP ELSE END EXISTS FALSE FOREIGN FROM FUNCTION GROUP HAVING IF IN INDEX INSERT INTO IS JOIN KEY LEFT \
        LIKE LIMIT NOT NULL ON OR ORDER OUTER POLICY PRIMARY REFERENCES RIGHT RETURNS SELECT SET TABLE THEN TRUE UNION \
        UNIQUE UPDATE USING VALUES VIEW WHEN WHERE WITH",
    linea: &["--"],
    trozos: DE_C,
    comillas: "'\"",
    rara: Rara::Nada,
};
const CSS: Lengua = Lengua { palabras: "", linea: &[], trozos: DE_C, comillas: "\"'", rara: Rara::Nada };
const DATOS: Lengua =
    Lengua { palabras: "true false null", linea: &["//"], trozos: DE_C, comillas: "\"", rara: Rara::Claves };
const AJUSTES: Lengua =
    Lengua { palabras: "true false null yes no", linea: &["#", ";"], trozos: &[], comillas: "\"'", rara: Rara::Claves };
const PAGINA: Lengua = Lengua {
    palabras: "",
    linea: &[],
    trozos: &[("<!--", "-->", Tono::Comentario)],
    comillas: "\"'",
    rara: Rara::Etiquetas,
};
const PROSA: Lengua =
    Lengua { palabras: "", linea: &[], trozos: &[("`", "`", Tono::Texto)], comillas: "", rara: Rara::Prosa };

impl Lengua {
    /// La de ese archivo, por cómo acaba su nombre. Si no se conoce, va sin colores.
    pub fn de(ruta: &str) -> Option<&'static Self> {
        let nombre = ruta.rsplit(['/', '\\']).next().unwrap_or(ruta).to_lowercase();
        let acaba = nombre.rsplit_once('.').map_or(nombre.as_str(), |(_, acaba)| acaba);
        Some(match acaba {
            "rs" => &RUST,
            "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "mts" | "vue" | "svelte" | "astro" => &JS,
            "py" | "pyi" | "rb" => &PYTHON,
            "c" | "h" | "cpp" | "hpp" | "cc" | "cs" | "java" | "go" | "swift" | "kt" | "kts" | "dart" | "php" | "scala"
            | "zig" | "m" | "wgsl" | "glsl" | "hlsl" => &COMO_C,
            "sh" | "bash" | "zsh" | "ps1" | "psm1" | "dockerfile" | "makefile" => &ORDENES,
            "sql" => &SQL,
            "css" | "scss" | "less" => &CSS,
            "json" | "jsonc" | "json5" | "jsonl" => &DATOS,
            "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" | "env" | "gitignore" => &AJUSTES,
            "html" | "htm" | "xml" | "svg" | "xaml" | "plist" => &PAGINA,
            "md" | "mdx" | "markdown" => &PROSA,
            _ => return None,
        })
    }

    pub fn de_ordenes() -> &'static Self {
        &ORDENES
    }

    fn es_suya(&self, palabra: &str) -> bool {
        self.palabras.split_ascii_whitespace().any(|suya| suya == palabra)
    }

    /// De cada línea, qué trozos llevan color. Los que no salen van del color de siempre.
    pub fn colorea<'a>(&self, lineas: impl IntoIterator<Item = &'a str>) -> Vec<Vec<(Range<usize>, Tono)>> {
        let mut abierto = None;
        lineas.into_iter().map(|linea| self.colorea_una(linea, &mut abierto)).collect()
    }

    /// `abierto`: el comentario o el texto que viene de una línea de arriba, con lo que lo cierra.
    fn colorea_una(&self, linea: &str, abierto: &mut Option<(&'static str, Tono)>) -> Vec<(Range<usize>, Tono)> {
        let mut sale = vec![];
        let mut va = 0;
        if self.rara == Rara::Prosa && abierto.is_none() && linea.starts_with('#') {
            return vec![(0..linea.len(), Tono::Titulo)];
        }
        while va < linea.len() {
            let resto = &linea[va..];
            if let Some((cierra, tono)) = *abierto {
                let largo = resto.find(cierra).map(|fin| fin + cierra.len());
                sale.push((va..va + largo.unwrap_or(resto.len()), tono));
                if largo.is_none() {
                    // En prosa, una comilla sin pareja no tiñe lo que viene detrás.
                    if self.rara == Rara::Prosa {
                        *abierto = None;
                    }
                    return sale;
                }
                *abierto = None;
                va += largo.unwrap_or_default();
                continue;
            }
            if let Some((abre, cierra, tono)) = self.trozos.iter().find(|(abre, ..)| resto.starts_with(abre)) {
                // Lo que abre va con lo de dentro, sin que cuente como lo que cierra.
                let largo = resto[abre.len()..].find(cierra).map(|fin| abre.len() + fin + cierra.len());
                sale.push((va..va + largo.unwrap_or(resto.len()), *tono));
                let Some(largo) = largo else {
                    *abierto = (self.rara != Rara::Prosa).then_some((*cierra, *tono));
                    return sale;
                };
                va += largo;
                continue;
            }
            // Una «#» pegada a algo no abre un comentario: es un color o parte de un nombre.
            let suelta = va == 0 || linea[..va].ends_with([' ', '\t', ';', ')', '}', ',']);
            if self.linea.iter().any(|marca| resto.starts_with(marca) && (suelta || *marca == "//")) && !es_una_direccion(linea, va) {
                sale.push((va..linea.len(), Tono::Comentario));
                return sale;
            }
            let Some(letra) = resto.chars().next() else { break };
            let (largo, tono) = self.trozo(linea, va, letra);
            if let Some(tono) = tono {
                sale.push((va..va + largo, tono));
            }
            va += largo;
        }
        sale
    }

    /// Lo que ocupa lo siguiente y su color, si lo tiene.
    fn trozo(&self, linea: &str, va: usize, letra: char) -> (usize, Option<Tono>) {
        let resto = &linea[va..];
        if self.comillas.contains(letra) {
            let largo = hasta_la_comilla(resto, letra);
            let nombra = self.rara == Rara::Claves && resto[largo..].trim_start().starts_with(':');
            return (largo, (!nombra).then_some(Tono::Texto));
        }
        if letra == '\'' && self.rara == Rara::Vidas {
            // «'a'» y «'\n'» son letras; «'static», no.
            let dentro: Vec<(usize, char)> = resto.char_indices().take(4).collect();
            let cierra = match dentro.as_slice() {
                [_, (_, '\\'), _, (fin, '\'')] | [_, _, (fin, '\''), ..] => Some(fin + 1),
                _ => None,
            };
            return cierra.map_or((1, None), |largo| (largo, Some(Tono::Texto)));
        }
        if self.rara == Rara::Etiquetas && letra == '<' {
            let nombre = resto[1..].find(|c: char| !(c.is_alphanumeric() || "/-:!?".contains(c)));
            return (1 + nombre.unwrap_or(resto.len() - 1), Some(Tono::Palabra));
        }
        let de_palabra = |c: char| c.is_alphanumeric() || c == '_';
        if letra.is_ascii_digit() && self.rara != Rara::Prosa {
            let largo = resto.find(|c: char| !(de_palabra(c) || c == '.')).unwrap_or(resto.len());
            // «0..10» son dos números, no uno.
            let largo = resto[..largo].find("..").unwrap_or(largo).max(1);
            return (largo, Some(Tono::Numero));
        }
        if de_palabra(letra) {
            let largo = resto.find(|c: char| !de_palabra(c)).unwrap_or(resto.len());
            // «.type» es un nombre suyo, no la palabra de la lengua.
            let suya = !linea[..va].ends_with('.') && self.es_suya(&resto[..largo]);
            return (largo, suya.then_some(Tono::Palabra));
        }
        (letra.len_utf8(), None)
    }
}

/// «https://» no abre un comentario.
fn es_una_direccion(linea: &str, va: usize) -> bool {
    linea[va..].starts_with("//") && linea[..va].ends_with(':')
}

fn hasta_la_comilla(texto: &str, comilla: char) -> usize {
    let mut escapa = false;
    for (byte, letra) in texto.char_indices().skip(1) {
        match letra {
            _ if escapa => escapa = false,
            '\\' => escapa = true,
            _ if letra == comilla => return byte + letra.len_utf8(),
            _ => {}
        }
    }
    texto.len()
}

#[cfg(test)]
mod pruebas {
    use super::{Lengua, Tono};

    /// Cada trozo con color, como texto.
    fn ve<'a>(ruta: &str, lineas: &[&'a str]) -> Vec<Vec<(&'a str, Tono)>> {
        let colores = Lengua::de(ruta).unwrap().colorea(lineas.iter().copied());
        colores.iter().zip(lineas).map(|(suyos, linea)| suyos.iter().map(|(donde, tono)| (&linea[donde.clone()], *tono)).collect()).collect()
    }

    #[test]
    fn las_palabras_los_textos_y_los_numeros_llevan_su_color() {
        use Tono::{Comentario, Numero, Palabra, Texto};
        assert_eq!(
            ve("src/a.rs", &["pub fn pan(n: u32) -> &'static str { 0..12; \"ño\\\"n\" } // fin"])[0],
            [("pub", Palabra), ("fn", Palabra), ("static", Palabra), ("0", Numero), ("12", Numero), ("\"ño\\\"n\"", Texto), ("// fin", Comentario)]
        );
        assert_eq!(ve("a.rs", &["let c = 'a'; let d = '\\n';"])[0], [("let", Palabra), ("'a'", Texto), ("let", Palabra), ("'\\n'", Texto)]);
        assert_eq!(ve("a.py", &["def a(): # uno"])[0], [("def", Palabra), ("# uno", Comentario)]);
        assert_eq!(ve("a.ts", &["pan.type = `uno"])[0], [("`uno", Texto)]);
    }

    #[test]
    fn lo_que_dura_varias_lineas_sigue_hasta_que_se_cierra() {
        let ve = ve("a.js", &["/** uno", "dos */ let x", "let y"]);
        assert_eq!(ve[0], [("/** uno", Tono::Comentario)]);
        assert_eq!(ve[1], [("dos */", Tono::Comentario), ("let", Tono::Palabra)]);
        assert_eq!(ve[2], [("let", Tono::Palabra)]);
    }

    #[test]
    fn en_los_datos_los_nombres_no_se_tinen_y_en_una_pagina_si_las_etiquetas() {
        assert_eq!(ve("a.json", &[r#"{"pan": "sí", "n": 3}"#])[0], [("\"sí\"", Tono::Texto), ("3", Tono::Numero)]);
        assert_eq!(ve("a.svg", &[r#"<path d="M1"/>"#])[0], [("<path", Tono::Palabra), ("\"M1\"", Tono::Texto)]);
        assert_eq!(ve("a.md", &["# Título", "con `code` y 3"]), [vec![("# Título", Tono::Titulo)], vec![("`code`", Tono::Texto)]]);
    }

    #[test]
    fn una_direccion_y_un_color_no_son_comentarios() {
        assert_eq!(ve("a.yml", &["url: http://a.es/#b"])[0], []);
        assert_eq!(ve("a.js", &["x = http://a"])[0], []);
        assert_eq!(ve("a.css", &["color: #2B66FF"])[0], [("2B66FF", Tono::Numero)]);
    }

    #[test]
    fn con_letras_de_varios_bytes_o_sin_cerrar_no_se_rompe() {
        for ruta in ["a.rs", "a.js", "a.py", "a.json", "a.html", "a.md", "a.sh", "a.sql", "a.css"] {
            for linea in ["«ñ» 🥖 'é", "\"🥖", "<🥖", "/*", "`", "'🥖'", "\\", "#🥖", "9🥖..", "'"] {
                ve(ruta, &[linea, linea]);
            }
        }
        assert!(Lengua::de("pan.raro").is_none() && Lengua::de("LEEME").is_none());
    }
}
