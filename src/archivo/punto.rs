// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un sitio dentro de un archivo, y las maneras que hay de nombrarlo: `tema.rs:42`, `tema.rs:42:7`, `tema.rs#L42-L50`.

/// Contado como lo cuenta la gente: la primera línea es la 1, y la primera letra también.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Punto {
    pub linea: usize,
    /// La última, si son varias.
    pub hasta: usize,
    pub letra: usize,
    /// Cuántas letras se dejan marcadas.
    pub largo: usize,
}

impl Punto {
    pub fn en(linea: usize) -> Self {
        Self { linea, hasta: linea, letra: 1, largo: 0 }
    }
}

/// La ruta sin la línea que lleve detrás, y la línea.
pub fn separa(escrito: &str) -> (&str, Option<Punto>) {
    if let Some((ruta, detras)) = escrito.rsplit_once('#') {
        let punto = detras.strip_prefix(['L', 'l']).and_then(tramo);
        if punto.is_some() {
            return (ruta, punto);
        }
    }
    // De fuera adentro, lo más largo primero: «a.rs:42:7» son la línea y la letra, y no la línea 7 de «a.rs:42».
    let dos = escrito.rsplit_once(':').and_then(|(resto, letra)| {
        let (ruta, linea) = resto.rsplit_once(':')?;
        Some((ruta, Punto { letra: numero(letra)?, ..Punto::en(numero(linea)?) }))
    });
    let una = || escrito.rsplit_once(':').and_then(|(ruta, lineas)| Some((ruta, tramo(lineas)?)));
    match dos.or_else(una) {
        Some((ruta, punto)) if !ruta.is_empty() => (ruta, Some(punto)),
        _ => (escrito, None),
    }
}

/// Lo que se escribe para ir a una línea del archivo que ya está abierto: «42», «42:7» o «42-50».
pub fn suelto(escrito: &str) -> Option<Punto> {
    let escrito = escrito.trim().trim_start_matches(':');
    match escrito.split_once([':', ',']) {
        Some((linea, letra)) if !letra.trim().is_empty() => {
            Some(Punto { letra: numero(letra.trim())?, ..Punto::en(numero(linea.trim())?) })
        }
        Some((linea, _)) => numero(linea.trim()).map(Punto::en),
        None => tramo(escrito),
    }
}

/// «42», «42-50», «42-L50» o «42C7-L50C2», que es como lo pone GitHub.
fn tramo(escrito: &str) -> Option<Punto> {
    let sin_letra = |escrito: &str| numero(escrito.split(['C', 'c']).next().unwrap_or_default());
    let (desde, hasta) = match escrito.split_once(['-', '–']) {
        Some((desde, hasta)) => (sin_letra(desde)?, sin_letra(hasta.trim_start_matches(['L', 'l']))?),
        None => (sin_letra(escrito)?, 0),
    };
    Some(Punto { hasta: hasta.max(desde), ..Punto::en(desde) })
}

fn numero(escrito: &str) -> Option<usize> {
    let solo_cifras = !escrito.is_empty() && escrito.len() < 9 && escrito.bytes().all(|letra| letra.is_ascii_digit());
    escrito.parse().ok().filter(|numero| solo_cifras && *numero > 0)
}

/// En qué bytes del texto cae: del principio al final de lo que se marca.
pub fn bytes_de(texto: &str, punto: Punto) -> std::ops::Range<usize> {
    let desde = match punto.linea {
        1 => 0,
        // Si pide más líneas de las que hay, la última.
        otra => {
            let salto = texto.match_indices('\n').nth(otra - 2).or_else(|| texto.rmatch_indices('\n').next());
            salto.map_or(0, |(ix, _)| ix + 1)
        }
    };
    let linea = texto[desde..].split('\n').next().unwrap_or_default();
    let letra = |cual: usize| linea.char_indices().nth(cual).map_or(linea.len(), |(ix, _)| ix);
    desde + letra(punto.letra - 1)..desde + letra(punto.letra - 1 + punto.largo)
}

#[cfg(test)]
mod pruebas {
    use super::{Punto, bytes_de, separa, suelto};

    #[test]
    fn la_linea_se_separa_de_la_ruta() {
        let punto = |linea, hasta, letra| Some(Punto { linea, hasta, letra, largo: 0 });
        for (escrito, ruta, donde) in [
            ("src/tema.rs:42", "src/tema.rs", punto(42, 42, 1)),
            ("src/tema.rs:42:7", "src/tema.rs", punto(42, 42, 7)),
            ("src/tema.rs:42-50", "src/tema.rs", punto(42, 50, 1)),
            ("tema.rs#L42", "tema.rs", punto(42, 42, 1)),
            ("tema.rs#L42-L50", "tema.rs", punto(42, 50, 1)),
            ("tema.rs#L42-50", "tema.rs", punto(42, 50, 1)),
            ("tema.rs#L42C3-L50C1", "tema.rs", punto(42, 50, 1)),
            ("C:\\a b\\ñu.rs:3", "C:\\a b\\ñu.rs", punto(3, 3, 1)),
            // Al revés, manda la primera.
            ("tema.rs:9-3", "tema.rs", punto(9, 9, 1)),
            ("tema.rs", "tema.rs", None),
            ("C:\\tema.rs", "C:\\tema.rs", None),
            ("LEEME.md#las-teclas", "LEEME.md#las-teclas", None),
            ("tema.rs:0", "tema.rs:0", None),
            ("tema.rs:", "tema.rs:", None),
            ("tema.rs:+4", "tema.rs:+4", None),
            (":42", ":42", None),
            ("a:99999999999999999999", "a:99999999999999999999", None),
        ] {
            assert_eq!(separa(escrito), (ruta, donde), "{escrito}");
        }
    }

    #[test]
    fn a_una_linea_se_va_escribiendo_su_numero() {
        assert_eq!(suelto(" 42 "), Some(Punto::en(42)));
        assert_eq!(suelto(":42"), Some(Punto::en(42)));
        assert_eq!(suelto("42:"), Some(Punto::en(42)));
        assert_eq!(suelto("42:7"), Some(Punto { letra: 7, ..Punto::en(42) }));
        assert_eq!(suelto("42, 7"), Some(Punto { letra: 7, ..Punto::en(42) }));
        for no in ["", "abc", "0", "-3", "4x"] {
            assert_eq!(suelto(no), None, "{no}");
        }
    }

    #[test]
    fn el_sitio_se_busca_en_letras_y_no_se_sale() {
        let texto = "uno\nñandú 🥖 y\n\nfin";
        let en = |linea, letra, largo| &texto[bytes_de(texto, Punto { letra, largo, ..Punto::en(linea) })];
        assert_eq!(en(2, 1, 5), "ñandú");
        assert_eq!(en(2, 7, 3), "🥖 y");
        // No pasa de su línea, ni del final.
        assert_eq!(en(2, 7, 90), "🥖 y");
        assert_eq!(en(3, 1, 5), "");
        assert_eq!(bytes_de(texto, Punto::en(90)), texto.len() - 3..texto.len() - 3);
        assert_eq!(bytes_de(texto, Punto { letra: 90, ..Punto::en(1) }), 3..3);
        assert_eq!(bytes_de("", Punto::en(3)), 0..0);
        assert_eq!(bytes_de("a\n", Punto::en(2)), 2..2);
    }
}
