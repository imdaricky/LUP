// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Qué se busca: un texto o una expresión regular, y cómo queda lo encontrado al cambiarlo.

use std::ops::Range;

use gpui_kit::component::input::IndentationRules;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pide {
    pub texto: String,
    /// Distingue las mayúsculas.
    pub mayusculas: bool,
    /// Solo palabras enteras.
    pub palabra: bool,
    /// El texto es una expresión regular.
    pub expresion: bool,
}

/// Una parte de una línea en la que sale lo que se busca, contada desde donde empieza la línea.
#[derive(Debug, Clone, PartialEq)]
pub struct Sitio {
    pub rango: Range<usize>,
    /// Lo que ha cogido cada paréntesis de la expresión, del $1 en adelante.
    pub grupos: Vec<Option<Range<usize>>>,
}

/// Lo que se busca, listo para mirar. Las expresiones regulares son las de la librería del editor, que no tienen nombre
/// fuera de ella: este tipo suyo es la puerta para usarlas sin añadir nada a las dependencias.
pub struct Patron(IndentationRules);

impl Patron {
    /// `None`: la expresión está mal escrita.
    pub fn de(pide: &Pide) -> Option<Self> {
        let suyo = if pide.expresion { pide.texto.clone() } else { literal(&pide.texto) };
        // Sola, para que no valga una que solo se tenga en pie con lo que se le pone alrededor.
        IndentationRules::new(suyo.parse().ok()?, "".parse().ok()?);
        let suyo = if pide.palabra { format!(r"\b{{start-half}}(?:{suyo})\b{{end-half}}") } else { suyo };
        // Cada línea por separado, acabe como acabe.
        let modo = if pide.mayusculas { "(?mR)" } else { "(?mRi)" };
        Some(Self(IndentationRules::new(format!("{modo}{suyo}").parse().ok()?, "".parse().ok()?)))
    }

    /// Dónde está lo primero que se encuentra a partir de ese byte.
    pub fn primero(&self, texto: &str, desde: usize) -> Option<usize> {
        let expresion = self.0.increase_indent_pattern.as_ref()?;
        expresion.find_at(texto, desde).map(|hallado| hallado.start())
    }

    /// Todo lo que hay en una línea, menos lo que está vacío: no se vería, ni hay qué cambiar.
    pub fn en_la_linea(&self, linea: &str) -> Vec<Sitio> {
        let Some(expresion) = &self.0.increase_indent_pattern else { return vec![] };
        let sitio = |grupos: Vec<Option<Range<usize>>>| {
            let mut grupos = grupos.into_iter();
            let rango = grupos.next().flatten().filter(|rango| !rango.is_empty())?;
            Some(Sitio { rango, grupos: grupos.collect() })
        };
        expresion
            .captures_iter(linea)
            .filter_map(|hallado| sitio(hallado.iter().map(|grupo| grupo.map(|grupo| grupo.range())).collect()))
            .collect()
    }
}

/// Para buscar los signos tal cual, sin que quieran decir otra cosa.
fn literal(texto: &str) -> String {
    let mut escrito = String::with_capacity(texto.len());
    for letra in texto.chars() {
        // «\<» y «\>» sí quieren decir algo.
        if letra.is_ascii_punctuation() && !matches!(letra, '<' | '>' | '_') {
            escrito.push('\\');
        }
        escrito.push(letra);
    }
    escrito
}

/// Lo que se pone en lugar de lo encontrado.
#[derive(Debug, Clone, PartialEq)]
pub struct Plantilla(Vec<Pedazo>);

#[derive(Debug, Clone, PartialEq)]
enum Pedazo {
    Texto(String),
    /// Lo que cogió ese paréntesis. El 0 es todo lo encontrado.
    Grupo(usize),
}

impl Plantilla {
    /// Con una expresión regular, `$1` es lo del primer paréntesis, `$0` todo, `$$` un dólar, `\n` un salto de línea y
    /// `\t` un tabulador. Con un texto a secas, lo que se escribe es lo que se pone.
    pub fn de(escrito: &str, expresion: bool) -> Self {
        if !expresion {
            return Self(vec![Pedazo::Texto(escrito.to_string())]);
        }
        let mut pedazos = vec![];
        let mut texto = String::new();
        let mut letras = escrito.chars().peekable();
        while let Some(letra) = letras.next() {
            let siguiente = letras.peek().copied();
            match (letra, siguiente) {
                ('$', Some('$')) | ('\\', Some('\\')) => {
                    texto.push(letra);
                    letras.next();
                }
                ('\\', Some(otra @ ('n' | 't'))) => {
                    texto.push(if otra == 'n' { '\n' } else { '\t' });
                    letras.next();
                }
                ('$', Some(cifra)) if cifra.is_ascii_digit() => {
                    let mut numero = 0usize;
                    while let Some(cifra) = letras.peek().and_then(|cifra| cifra.to_digit(10)) {
                        numero = numero.saturating_mul(10).saturating_add(cifra as usize);
                        letras.next();
                    }
                    pedazos.extend([Pedazo::Texto(std::mem::take(&mut texto)), Pedazo::Grupo(numero)]);
                }
                _ => texto.push(letra),
            }
        }
        pedazos.push(Pedazo::Texto(texto));
        Self(pedazos)
    }

    /// Lo que va en ese sitio. `lee` da un trozo de la línea. Un paréntesis que no cogió nada no pone nada.
    pub fn para<'a>(&self, sitio: &Sitio, lee: impl Fn(Range<usize>) -> &'a str) -> String {
        self.0
            .iter()
            .map(|pedazo| match pedazo {
                Pedazo::Texto(texto) => texto.as_str(),
                Pedazo::Grupo(0) => lee(sitio.rango.clone()),
                Pedazo::Grupo(cual) => sitio.grupos.get(cual - 1).cloned().flatten().map_or("", &lee),
            })
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Patron, Pide, Plantilla};

    fn pide(texto: &str, interruptores: &str) -> Pide {
        let puesto = |cual| interruptores.contains(cual);
        Pide { texto: texto.into(), mayusculas: puesto('M'), palabra: puesto('P'), expresion: puesto('E') }
    }

    fn halla(pide: &Pide, linea: &str) -> Vec<String> {
        let patron = Patron::de(pide).unwrap();
        patron.en_la_linea(linea).into_iter().map(|sitio| linea[sitio.rango].to_string()).collect()
    }

    fn cambia(pide: &Pide, linea: &str, por: &str) -> String {
        let plantilla = Plantilla::de(por, pide.expresion);
        let mut queda = linea.to_string();
        for sitio in Patron::de(pide).unwrap().en_la_linea(linea).iter().rev() {
            queda.replace_range(sitio.rango.clone(), &plantilla.para(sitio, |rango| &linea[rango]));
        }
        queda
    }

    #[test]
    fn un_texto_a_secas_se_busca_tal_cual() {
        assert_eq!(halla(&pide("a.b(c)[$^", ""), "x a.b(c)[$^ y aXb(c)[$^"), ["a.b(c)[$^"]);
        assert_eq!(halla(&pide("<T> \\d_#&", ""), "<T> \\d_#& <T> 5_#&"), ["<T> \\d_#&"]);
        assert_eq!(halla(&pide("ñandú 🥖", ""), "Ñandú 🥖 y ÑANDÚ 🥖"), ["Ñandú 🥖", "ÑANDÚ 🥖"]);
    }

    #[test]
    fn los_tres_interruptores() {
        assert_eq!(halla(&pide("pan", "M"), "Pan pan PAN"), ["pan"]);
        assert_eq!(halla(&pide("pan", "P"), "Pan panadero pan_2 (pan) compan"), ["Pan", "pan"]);
        // También con lo que no empieza por letra, y sin cortar una con tilde.
        assert_eq!(halla(&pide("$pan", "P"), "a$pan $pan $panes"), ["$pan"]);
        assert!(halla(&pide("pan", "P"), "panó").is_empty());
        assert_eq!(halla(&pide(r"p\w+n", "E"), "pan pregón Python"), ["pan", "pregón", "Python"]);
        assert_eq!(halla(&pide("pan|barra", "EP"), "panes barra pan"), ["barra", "pan"]);
    }

    #[test]
    fn una_expresion_mal_escrita_se_sabe() {
        for mala in ["(", "a)(b", "[a", "*", "a)|(b"] {
            assert!(Patron::de(&pide(mala, "E")).is_none(), "{mala}");
            assert!(Patron::de(&pide(mala, "EP")).is_none(), "{mala}");
            assert!(Patron::de(&pide(mala, "")).is_some(), "{mala}");
        }
    }

    #[test]
    fn lo_vacio_no_cuenta() {
        assert!(halla(&pide("x*", "E"), "pan").is_empty());
        assert_eq!(halla(&pide("x*", "E"), "paxxn"), ["xx"]);
        assert!(halla(&pide("^", "E"), "pan").is_empty());
    }

    #[test]
    fn al_cambiar_con_una_expresion_valen_los_parentesis() {
        let fecha = pide(r"(\d+)/(\d+)", "E");
        assert_eq!(cambia(&fecha, "el 24/12 y el 6/1", "$2-$1"), "el 12-24 y el 1-6");
        assert_eq!(cambia(&fecha, "24/12", "[$0] $$1 $9 \\\\ \\t."), "[24/12] $1  \\ \t.");
        assert_eq!(cambia(&pide("(a)|b", "E"), "ab", "<$1>"), "<a><>");
        // A secas, un dólar es un dólar.
        assert_eq!(cambia(&pide("pan", ""), "pan", "$1\\n"), "$1\\n");
        assert_eq!(cambia(&pide("pan", ""), "un pan y otro Pan", ""), "un  y otro ");
    }
}
