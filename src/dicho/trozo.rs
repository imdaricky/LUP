// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El trozo de un mensaje en el que sale lo que se busca, para enseñarlo en una línea.

use std::cmp::Reverse;
use std::ops::Range;

use crate::flotante::llano;

/// Las letras que se ven de un vistazo, las que se dejan delante de lo hallado y las que se enseñan como mucho.
const DE_UN_VISTAZO: usize = 90;
const DELANTE: usize = 24;
const LARGO: usize = 180;

#[derive(Debug, Clone, PartialEq)]
pub struct Trozo {
    pub texto: String,
    /// Lo que se buscaba, dentro de ese texto.
    pub resaltes: Vec<Range<usize>>,
    /// Por qué parte del mensaje va, de 0 a 1.
    pub parte: f32,
}

/// Un mensaje en una sola línea y sin los signos de dar formato, que en una línea estorban.
pub fn limpio(texto: &str) -> String {
    let mut limpio = String::with_capacity(texto.len());
    for linea in texto.lines().map(str::trim_start) {
        let sin_marca = linea.trim_start_matches('#');
        let linea = if sin_marca.starts_with(' ') { sin_marca } else { linea };
        for palabra in linea.split_whitespace() {
            let antes = limpio.len();
            if antes > 0 {
                limpio.push(' ');
            }
            let empieza = limpio.len();
            limpio.extend(palabra.chars().filter(|letra| !matches!(letra, '*' | '`')));
            if limpio.len() == empieza {
                limpio.truncate(antes);
            }
        }
    }
    limpio
}

/// Lo que hay que buscar. Con una letra sola no se busca: sale en todas partes.
pub fn palabras(pide: &str) -> Vec<String> {
    let pide = llano(&limpio(pide));
    if pide.chars().count() < 2 {
        return vec![];
    }
    let mut palabras: Vec<String> = pide.split_whitespace().map(String::from).collect();
    // Primero la más larga, que es la que menos sale.
    palabras.sort_by_key(|palabra| (Reverse(palabra.len()), palabra.clone()));
    palabras.dedup();
    palabras
}

/// Cada vez que sale una palabra: en qué letra empieza, cuántas tiene y cuál de ellas es.
fn halladas(llano: &str, palabras: &[String]) -> Vec<(usize, usize, usize)> {
    let mut halladas = vec![];
    for (cual, palabra) in palabras.iter().enumerate() {
        let (mut byte, mut letra) = (0, 0);
        for (en, _) in llano.match_indices(palabra.as_str()) {
            letra += llano[byte..en].chars().count();
            byte = en;
            halladas.push((letra, palabra.chars().count(), cual));
        }
    }
    halladas.sort_unstable();
    halladas
}

impl Trozo {
    /// De un mensaje ya limpio, el sitio en el que más palabras salen juntas. `llano` es el mismo sin tildes ni
    /// mayúsculas, letra a letra.
    pub fn de(limpio: &str, llano: &str, palabras: &[String]) -> Self {
        let halladas = halladas(llano, palabras);
        let juntas = |ix: usize| {
            let hasta = halladas[ix].0 + DE_UN_VISTAZO;
            let mut cuales: Vec<usize> =
                halladas[ix..].iter().take_while(|una| una.0 + una.1 <= hasta).map(|una| una.2).collect();
            cuales.sort_unstable();
            cuales.dedup();
            cuales.len()
        };
        let primera = (0..halladas.len()).min_by_key(|ix| Reverse(juntas(*ix))).map_or(0, |ix| halladas[ix].0);

        let letras: Vec<(usize, char)> = limpio.char_indices().collect();
        let byte = |letra: usize| letras.get(letra).map_or(limpio.len(), |(byte, _)| *byte);
        let cerca = primera.saturating_sub(DELANTE);
        // Por una palabra entera, si la hay.
        let desde = match cerca {
            0 => 0,
            _ => (cerca..=primera).find(|letra| letras[letra - 1].1 == ' ').unwrap_or(cerca),
        };
        let hasta = (desde + LARGO).min(letras.len());
        let delante = if desde > 0 { "…" } else { "" };
        let detras = if hasta < letras.len() { "…" } else { "" };

        let mut resaltes: Vec<Range<usize>> = vec![];
        for (letra, largo, _) in halladas.into_iter().filter(|una| una.0 >= desde && una.0 + una.1 <= hasta) {
            let en_el_trozo = |letra| byte(letra) - byte(desde) + delante.len();
            let (empieza, acaba) = (en_el_trozo(letra), en_el_trozo(letra + largo));
            match resaltes.last_mut() {
                Some(antes) if empieza <= antes.end => antes.end = antes.end.max(acaba),
                _ => resaltes.push(empieza..acaba),
            }
        }
        Self {
            texto: format!("{delante}{}{detras}", &limpio[byte(desde)..byte(hasta)]),
            resaltes,
            parte: primera as f32 / letras.len().max(1) as f32,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn busca(texto: &str, pide: &str) -> (String, Vec<String>) {
        let limpio = limpio(texto);
        let trozo = Trozo::de(&limpio, &llano(&limpio), &palabras(pide));
        let resaltes = trozo.resaltes.iter().map(|donde| trozo.texto[donde.clone()].to_string()).collect();
        (trozo.texto, resaltes)
    }

    #[test]
    fn se_lee_en_una_linea_y_sin_signos() {
        assert_eq!(limpio("## La carta\n\n1. **Subir** el `pan`\n\n---"), "La carta 1. Subir el pan ---");
        assert_eq!(limpio("**\n#3 y #otra"), "#3 y #otra");
        assert_eq!(limpio("  \n "), "");
    }

    #[test]
    fn con_una_letra_no_se_busca() {
        assert!(palabras("").is_empty() && palabras(" a ").is_empty() && palabras("**").is_empty());
        assert_eq!(palabras("El  Página el"), ["pagina", "el"]);
        assert_eq!(palabras("sí"), ["si"]);
    }

    #[test]
    fn se_resalta_tal_como_se_escribio() {
        let (texto, resaltes) = busca("¿Y la **Página** de la panadería?", "PAGINA panaderia");
        assert_eq!(texto, "¿Y la Página de la panadería?");
        assert_eq!(resaltes, ["Página", "panadería"]);
    }

    #[test]
    fn de_un_mensaje_largo_sale_el_sitio_donde_estan_todas() {
        let relleno = "una cosa y otra ".repeat(40);
        let texto = format!("El horno. {relleno}Ese horno de piedra es de 1920. {relleno}");
        let (trozo, resaltes) = busca(&texto, "piedra horno");
        assert!(trozo.starts_with('…') && trozo.ends_with('…'), "{trozo}");
        assert!(trozo.contains("Ese horno de piedra es de 1920."), "{trozo}");
        assert_eq!(resaltes, ["horno", "piedra"]);
        // Empieza por una palabra entera, y con lo buscado cerca: en una ventana estrecha también se ve.
        assert!(["…una", "…cosa", "…otra", "…y"].iter().any(|una| trozo.starts_with(una)), "{trozo}");
        assert!(trozo.chars().take(DELANTE + 8).collect::<String>().contains("horno"), "{trozo}");
    }

    #[test]
    fn dos_palabras_que_se_pisan_son_un_resalte() {
        assert_eq!(busca("la panadería", "panade nader").1, ["panader"]);
        assert_eq!(busca("la panadería", "panad deria").1, ["panadería"]);
    }

    #[test]
    fn una_palabra_larguisima_no_lo_rompe() {
        let texto = format!("{}ñandú{}", "á".repeat(400), "é".repeat(400));
        assert_eq!(busca(&texto, "ñandu").1, ["ñandú"]);
    }
}
