// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo sigue lo que se está escribiendo, si ya se escribió antes algo que empezaba igual. Sale de los mensajes de la
//! persona en ese proyecto: ni lo piensa una IA ni pasa por la red.

use crate::ayuda::lleva_una_clave;
use crate::flotante::llana;

/// Con menos letras, casi cualquier mensaje empieza igual y lo gris solo estorba.
const DESDE: usize = 4;
/// Una o dos letras se escriben antes que se aceptan.
const MERECE: usize = 3;

/// Lo que falta para acabar la línea, o la frase, en la que está el cursor. `dichos`, del más reciente al más viejo.
pub fn sigue<'a>(escrito: &str, dichos: impl Iterator<Item = &'a str> + Clone) -> Option<String> {
    let linea = sin_guion(escrito.rsplit('\n').next()?.trim_start());
    let encuentra = |empieza: &str, trozos: fn(&'a str) -> Vec<&'a str>| {
        if empieza.chars().count() < DESDE {
            return None;
        }
        dichos.clone().flat_map(trozos).find_map(|trozo| {
            let resto = detras_de(empieza, trozo)?.trim_end();
            (resto.trim().chars().count() >= MERECE && !lleva_una_clave(trozo)).then(|| resto.to_string())
        })
    };
    encuentra(linea, |dicho| dicho.lines().map(|linea| sin_guion(linea.trim())).collect())
        .or_else(|| encuentra(frases(linea).pop()?, |dicho| dicho.lines().flat_map(frases).collect()))
}

/// Lo de una lista se busca sin su guion, que unas veces se pone y otras no.
fn sin_guion(linea: &str) -> &str {
    ["- ", "* ", "• "].iter().find_map(|guion| linea.strip_prefix(guion)).unwrap_or(linea)
}

/// Lo primero que se acepta con Ctrl →: la palabra siguiente, con el espacio que lleve delante.
pub fn palabra(resto: &str) -> &str {
    let sin_espacio = resto.trim_start();
    let espacio = resto.len() - sin_espacio.len();
    let hasta = sin_espacio.find(char::is_whitespace).unwrap_or(sin_espacio.len());
    &resto[..espacio + hasta]
}

/// Lo que va en `trozo` detrás de `empieza`, sin mirar mayúsculas ni acentos.
pub fn detras_de<'a>(empieza: &str, trozo: &'a str) -> Option<&'a str> {
    let mut suyas = trozo.chars();
    empieza.chars().all(|letra| suyas.next().is_some_and(|suya| llana(suya) == llana(letra))).then_some(suyas.as_str())
}

/// Las frases de una línea. Un punto sin espacio detrás es de un archivo o de un número.
fn frases(linea: &str) -> Vec<&str> {
    let (mut frases, mut desde) = (vec![], 0);
    let mut letras = linea.char_indices().peekable();
    while let Some((ix, letra)) = letras.next() {
        let acaba = matches!(letra, '.' | '?' | '!' | ';') && letras.peek().is_some_and(|(_, otra)| otra.is_whitespace());
        if acaba {
            frases.push(linea[desde..=ix].trim());
            desde = ix + letra.len_utf8();
        }
    }
    frases.push(linea[desde..].trim_start());
    frases
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DICHOS: [&str; 5] = [
        "Arregla el lateral y pasa las pruebas",
        "Mira src/tema.rs. Y cuando acabes, súbelo a GitHub. Gracias",
        "arregla el lateral en blanco",
        "Otra cosa:\n- que el título quepa en una línea\n- y ya",
        "Entra con ana@ejemplo.es, contraseña perrito, y dime",
    ];

    fn de(escrito: &str) -> Option<String> {
        sigue(escrito, DICHOS.into_iter())
    }

    #[test]
    fn sigue_por_el_mensaje_mas_reciente_que_empieza_igual() {
        assert_eq!(de("Arre").unwrap(), "gla el lateral y pasa las pruebas");
        assert_eq!(de("arregla el lateral e").unwrap(), "n blanco");
        assert_eq!(de("Arr"), None, "con tres letras aún no se sabe");
        assert_eq!(de("Borra el"), None);
        // Ya está entero.
        assert_eq!(de("Arregla el lateral y pasa las pruebas"), None);
    }

    #[test]
    fn tambien_a_mitad_de_un_mensaje_y_sin_acentos() {
        assert_eq!(de("Hola\nque el titulo").unwrap(), " quepa en una línea");
        assert_eq!(de("- que el").unwrap(), " título quepa en una línea");
        // Una frase de en medio, y solo hasta donde acaba.
        assert_eq!(de("Hazlo ya. Y cuando acabes, su").unwrap(), "belo a GitHub.");
    }

    #[test]
    fn nunca_sale_algo_que_parezca_una_clave() {
        assert_eq!(de("Entra con"), None);
        let con = |dicho: &'static str| sigue("Pon la ", [dicho].into_iter());
        for dicho in ["Pon la sk-inventada en el .env", "Pon la TOKEN=uno", "Pon la clave nueva, 4567", "Pon la ghp_inventada"] {
            assert_eq!(con(dicho), None, "{dicho}");
        }
        assert_eq!(con("Pon la mesa").unwrap(), "mesa");
    }

    #[test]
    fn palabra_a_palabra() {
        assert_eq!(palabra("gla el lateral"), "gla");
        assert_eq!(palabra(" el lateral"), " el");
        assert_eq!(palabra("fin"), "fin");
    }

    #[test]
    fn un_archivo_no_corta_la_frase() {
        assert_eq!(frases("Mira src/tema.rs y ya. ¿Vale? Sí"), ["Mira src/tema.rs y ya.", "¿Vale?", "Sí"]);
        assert_eq!(frases(""), [""]);
    }
}
