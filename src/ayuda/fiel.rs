// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Que lo ordenado diga lo mismo que lo escrito. A una IA se le puede pedir, pero no fiarse: el código ni sale de aquí, y
//! a la vuelta se mira que no falte ni sobre un archivo, un número o una pregunta. Si algo no cuadra, no se usa.

use std::collections::HashSet;

use super::claves::{Apartadas, aparta};
use crate::flotante::llano;
use crate::idioma::t;

/// Lo que no ha salido de este ordenador: el código y las claves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Apartado {
    codigo: Vec<String>,
    claves: Apartadas,
}

fn marca(n: usize) -> String {
    format!("[codigo-{}]", n + 1)
}

/// El texto con una marca en el sitio de cada trozo de código y de cada clave.
pub fn aparta_lo_intocable(texto: &str) -> (String, Apartado) {
    let (mut sale, mut codigo, mut resto) = (String::new(), vec![], texto);
    while let Some(ix) = resto.find('`') {
        let valla = if resto[ix..].starts_with("```") { "```" } else { "`" };
        let dentro = &resto[ix + valla.len()..];
        let fin = dentro.find(valla).filter(|fin| valla.len() > 1 || !dentro[..*fin].contains('\n'));
        let Some(fin) = fin else {
            // No se cierra: no es código, es un acento suelto.
            sale += &resto[..ix + valla.len()];
            resto = dentro;
            continue;
        };
        let hasta = ix + valla.len() * 2 + fin;
        sale += &resto[..ix];
        sale += &marca(codigo.len());
        codigo.push(resto[ix..hasta].to_string());
        resto = &resto[hasta..];
    }
    sale += resto;
    let (sale, claves) = aparta(&sale);
    (sale, Apartado { codigo, claves })
}

impl Apartado {
    /// Cada cosa en el sitio de su marca. `None` si falta alguna marca o sale dos veces: ya no sería lo mismo.
    pub fn devuelve(&self, texto: &str) -> Option<String> {
        let una_vez = (0..self.codigo.len()).all(|n| texto.matches(&marca(n)).count() == 1);
        if !una_vez || !self.claves.estan_todas(texto) {
            return None;
        }
        let con_claves = self.claves.devuelve(texto);
        Some(self.codigo.iter().enumerate().fold(con_claves, |texto, (n, codigo)| texto.replace(&marca(n), codigo)))
    }
}

/// En qué se nota que ya no dice lo mismo, para decírselo a la persona. Nada si cuadra.
pub fn no_cuadra(antes: &str, ahora: &str) -> Option<String> {
    let (habia, hay) = (palabras(antes), palabras(ahora));
    if let Some(falta) = habia.iter().find(|una| nombra(una) && !hay.contains(una)) {
        return Some(t!("Se perdía «{falta}»"));
    }
    if let Some(sobra) = hay.iter().find(|una| nombra(una) && !habia.contains(una)) {
        return Some(t!("Nombraba «{sobra}», que no lo has dicho tú"));
    }
    let (eran, son) = (numeros(antes), numeros(ahora));
    if let Some(otro) = eran.symmetric_difference(&son).next() {
        return Some(t!("No salían los mismos números ({otro})"));
    }
    let suyas: HashSet<String> = de_contenido(antes).collect();
    let pregunta_algo = frases_que_preguntan(ahora).any(|frase| mas_de_la_mitad_nuevo(frase, &suyas));
    if pregunta_algo || (llano(ahora).contains("preguntame") && !llano(antes).contains("preguntame")) {
        return Some(t!("Añadía preguntas").into());
    }
    let largo = |texto: &str| texto.chars().count();
    if largo(ahora) > largo(antes) * 5 / 4 + 80 || mas_de_la_mitad_nuevo(ahora, &suyas) {
        return Some(t!("Añadía cosas que no has dicho").into());
    }
    None
}

/// Sin los signos que llevan pegados, que al ordenar cambian de sitio.
fn palabras(texto: &str) -> Vec<&str> {
    let signos = |letra: char| ",.;:()[]{}«»“”\"'`¿?¡!*".contains(letra);
    texto.split_whitespace().map(|palabra| palabra.trim_matches(signos)).filter(|palabra| palabra.chars().count() > 2).collect()
}

/// Rutas, enlaces y lo que se nombra con «@» o con «/».
fn nombra(palabra: &str) -> bool {
    palabra.starts_with(['@', '/']) || palabra.contains("://") || palabra.contains('\\') || es_un_archivo(palabra)
}

/// «tema.rs», «src/tema.rs»: con una extensión corta detrás. No «etc.» ni «3.5».
fn es_un_archivo(palabra: &str) -> bool {
    let Some((nombre, extension)) = palabra.rsplit_once('.') else { return false };
    let letras = extension.chars().all(|letra| letra.is_ascii_alphanumeric()) && extension.chars().any(|letra| letra.is_ascii_alphabetic());
    !nombre.is_empty() && (1..=5).contains(&extension.len()) && letras
}

/// Los números que se dicen, sin los que solo numeran una lista.
fn numeros(texto: &str) -> HashSet<String> {
    let sin_lista = texto.lines().map(|linea| {
        let linea = linea.trim_start();
        let sin_cifras = linea.trim_start_matches(|letra: char| letra.is_ascii_digit());
        if sin_cifras.len() < linea.len() { sin_cifras.strip_prefix(['.', ')']).filter(|resto| resto.starts_with(' ')).unwrap_or(linea) } else { linea }
    });
    let de = |linea: &str| -> Vec<String> {
        let trozos = linea.split(|letra: char| !letra.is_ascii_digit() && !matches!(letra, '.' | ',' | ':'));
        trozos.map(|trozo| trozo.trim_matches(['.', ',', ':'])).filter(|trozo| !trozo.is_empty()).map(String::from).collect()
    };
    sin_lista.flat_map(de).collect()
}

/// Las que dicen algo: «de», «que» y «una» las cambia cualquiera al ordenar.
fn de_contenido(texto: &str) -> impl Iterator<Item = String> + '_ {
    let letras = |letra: char| !letra.is_alphanumeric();
    // Por el principio: «arregla», «arreglar» y «arréglalo» son lo mismo.
    texto.split(letras).filter(|palabra| palabra.chars().count() > 3).map(|palabra| llano(palabra).chars().take(5).collect())
}

fn mas_de_la_mitad_nuevo(texto: &str, suyas: &HashSet<String>) -> bool {
    let todas: Vec<String> = de_contenido(texto).collect();
    let nuevas = todas.iter().filter(|una| !suyas.contains(*una)).count();
    nuevas * 2 > todas.len()
}

fn frases_que_preguntan(texto: &str) -> impl Iterator<Item = &str> {
    texto.split_inclusive(['.', '?', '!', '\n']).filter(|frase| frase.ends_with('?'))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ESCRITO: &str = "vale mira a ver lo de la lista de la izquierda que con 80 chats tarda un montón en salir, y si borro uno \
        se queda el hueco, lo del hueco es en src/taller/lateral.rs creo, y no toques los colores";

    #[test]
    fn el_codigo_y_las_claves_no_salen_de_aqui() {
        let escrito = "Cambia `a == b` por\n```rust\nlet a = `b`;\n```\ncon TOKEN=uno y ya, d`accordo";
        let (sale, apartado) = aparta_lo_intocable(escrito);
        assert_eq!(sale, "Cambia [codigo-1] por\n[codigo-2]\ncon [clave-1] y ya, d`accordo");
        assert_eq!(apartado.devuelve(&sale).unwrap(), escrito);
        // Cambiado de sitio vale; perdido o repetido, no.
        assert_eq!(apartado.devuelve("[codigo-2] y [codigo-1] con [clave-1]").unwrap(), "```rust\nlet a = `b`;\n``` y `a == b` con TOKEN=uno");
        for mal in ["[codigo-2] con [clave-1]", "[codigo-1] [codigo-2]", "[codigo-1] [codigo-1] [codigo-2] [clave-1]"] {
            assert_eq!(apartado.devuelve(mal), None, "{mal}");
        }
        assert_eq!(aparta_lo_intocable("sin nada"), ("sin nada".into(), Apartado::default()));
    }

    #[test]
    fn lo_mismo_mas_claro_cuadra() {
        let ordenado = "La lista de la izquierda tarda un montón en salir con 80 chats.\n\n1. Arregla eso.\n2. Si borro uno, se queda \
            el hueco: creo que es en `src/taller/lateral.rs`.\n\nNo toques los colores.";
        assert_eq!(no_cuadra(ESCRITO, ordenado), None);
        assert_eq!(no_cuadra("me dices que hora es en la tienda de pan", "¿Me dices qué hora es en la tienda de pan?"), None);
    }

    #[test]
    fn si_falta_o_sobra_algo_no_cuadra() {
        let dice = |ahora: &str| no_cuadra(ESCRITO, ahora).unwrap_or_default();
        assert_eq!(dice("La lista con 80 chats tarda un montón en salir, y queda el hueco."), "Se perdía «src/taller/lateral.rs»");
        assert_eq!(dice("La lista con 80 chats tarda: es en taller/lateral.rs"), "Se perdía «src/taller/lateral.rs»");
        let bien = "La lista de la izquierda con 80 chats tarda un montón. El hueco es en src/taller/lateral.rs.";
        assert_eq!(dice(bien), "");
        assert_eq!(dice(&format!("{bien} Mira también src/lib.rs.")), "Nombraba «src/lib.rs», que no lo has dicho tú");
        assert_eq!(dice(&bien.replace("80", "90")).split(" (").next(), Some("No salían los mismos números"));
        assert_eq!(dice(&format!("{bien} ¿Quieres paginar o cargar mientras bajas?")), "Añadía preguntas");
        assert_eq!(dice(&format!("{bien} Antes de empezar, pregúntame qué hueco.")), "Añadía preguntas");
        let de_mas = "Usa memoria intermedia, escribe pruebas unitarias, documenta cada función nueva y publica otra versión estable. ".repeat(3);
        assert_eq!(dice(&format!("{bien} {de_mas}")), "Añadía cosas que no has dicho");
    }
}
