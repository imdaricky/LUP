// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Partir una línea como la parte la consola: por espacios, respetando las comillas y los signos que juntan órdenes.

#[derive(Debug, Clone, PartialEq)]
pub enum Pieza {
    /// Una palabra, tal cual se ha escrito, con sus comillas.
    Palabra(String),
    /// `|`, `&&`, `;`, `>`, `2>`…
    Signo(String),
}

/// De más largo a más corto: el primero que case es el bueno.
const SIGNOS: [&str; 18] =
    ["2>&1", ">&2", "1>&2", "&>>", "2>>", "<<<", "&>", "2>", "1>", "||", "&&", ";;", ">>", "<<", "|", ";", ">", "<"];

/// Los colores y los demás adornos que manda un programa no se leen.
pub fn sin_dibujos(texto: &str) -> String {
    let mut limpio = String::with_capacity(texto.len());
    let mut letras = texto.chars().peekable();
    while let Some(letra) = letras.next() {
        match letra {
            '\u{1b}' if letras.next_if_eq(&'[').is_some() => {
                while letras.next().is_some_and(|sigue| !('@'..='~').contains(&sigue)) {}
            }
            '\u{1b}' => {
                letras.next();
            }
            '\r' => {}
            '\n' | '\t' => limpio.push(letra),
            otra if otra.is_control() => {}
            otra => limpio.push(otra),
        }
    }
    limpio
}

pub fn parte(linea: &str) -> Vec<Pieza> {
    let mut piezas = vec![];
    let mut palabra = String::new();
    let mut resto = linea;
    let suelta = |palabra: &mut String, piezas: &mut Vec<Pieza>| {
        if !palabra.is_empty() {
            piezas.push(Pieza::Palabra(std::mem::take(palabra)));
        }
    };
    while let Some(letra) = resto.chars().next() {
        // Un número solo es parte del signo si empieza palabra: en «nota2>x» el 2 es del nombre.
        let signo = SIGNOS.iter().find(|signo| {
            resto.starts_with(**signo) && (palabra.is_empty() || !signo.starts_with(|letra: char| letra.is_ascii_digit()))
        });
        let ocupa = if let Some(signo) = signo {
            suelta(&mut palabra, &mut piezas);
            piezas.push(Pieza::Signo(signo.to_string()));
            signo.len()
        } else if letra.is_whitespace() {
            suelta(&mut palabra, &mut piezas);
            letra.len_utf8()
        } else if letra == '#' && palabra.is_empty() {
            piezas.push(Pieza::Palabra(resto.trim_end().into()));
            resto.len()
        } else if letra == '&' {
            suelta(&mut palabra, &mut piezas);
            piezas.push(Pieza::Signo("&".into()));
            1
        } else {
            let hasta = lo_que_va_junto(resto);
            palabra.push_str(&resto[..hasta]);
            hasta
        };
        resto = &resto[ocupa..];
    }
    suelta(&mut palabra, &mut piezas);
    piezas
}

/// Lo que ocupa lo que no se puede partir y empieza aquí: unas comillas, un `$(…)`, una letra con su barra delante.
fn lo_que_va_junto(resto: &str) -> usize {
    let mut letras = resto.char_indices();
    let Some((_, primera)) = letras.next() else { return 0 };
    let hasta_la = |cierra: char| {
        let mut saltada = false;
        for (sitio, letra) in resto.char_indices().skip(1) {
            match letra {
                _ if saltada => saltada = false,
                '\\' if cierra != '\'' => saltada = true,
                otra if otra == cierra => return sitio + otra.len_utf8(),
                _ => {}
            }
        }
        resto.len()
    };
    match primera {
        '\'' | '"' | '`' => hasta_la(primera),
        '\\' => primera.len_utf8() + letras.next().map_or(0, |(_, letra)| letra.len_utf8()),
        '$' if resto.starts_with("$(") => {
            let mut abiertos = 0;
            for (sitio, letra) in resto.char_indices() {
                match letra {
                    '(' => abiertos += 1,
                    ')' if abiertos == 1 => return sitio + 1,
                    ')' => abiertos -= 1,
                    _ => {}
                }
            }
            resto.len()
        }
        otra => otra.len_utf8(),
    }
}

/// Sin las comillas de fuera.
pub fn sin_comillas(palabra: &str) -> &str {
    ['"', '\''].iter().find_map(|comilla| palabra.strip_prefix(*comilla)?.strip_suffix(*comilla)).unwrap_or(palabra)
}
