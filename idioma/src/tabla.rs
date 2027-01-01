// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo están escritas las traducciones: una por línea, en español, un tabulador y en inglés. Los saltos de línea de
//! dentro de una frase van como «\n». Lo que empieza por «#» es un comentario. Lo usan la macro y Lup, que incluye este
//! archivo para las frases que no se saben hasta que corre.

/// Lo que dice una cadena escrita en el código.
#[allow(dead_code)]
pub fn sin_comillas(escrita: &str) -> Option<String> {
    if let Some(cruda) = escrita.strip_prefix('r') {
        let almohadillas = cruda.len() - cruda.trim_start_matches('#').len();
        let fin = format!("\"{}", "#".repeat(almohadillas));
        return Some(cruda[almohadillas..].strip_prefix('"')?.strip_suffix(&fin)?.to_string());
    }
    let dentro = escrita.strip_prefix('"')?.strip_suffix('"')?;
    let mut dice = String::with_capacity(dentro.len());
    let mut letras = dentro.chars().peekable();
    while let Some(letra) = letras.next() {
        if letra != '\\' {
            dice.push(letra);
            continue;
        }
        match letras.next()? {
            'n' => dice.push('\n'),
            't' => dice.push('\t'),
            'r' => dice.push('\r'),
            '0' => dice.push('\0'),
            'u' => {
                let numero: String = letras.by_ref().skip(1).take_while(|letra| *letra != '}').collect();
                dice.push(char::from_u32(u32::from_str_radix(&numero.replace('_', ""), 16).ok()?)?);
            }
            'x' => {
                let numero: String = letras.by_ref().take(2).collect();
                dice.push(char::from_u32(u32::from_str_radix(&numero, 16).ok()?)?);
            }
            // La línea sigue abajo: lo que la sangra no cuenta.
            '\n' | '\r' => while letras.next_if(|letra| letra.is_whitespace()).is_some() {},
            otra => dice.push(otra),
        }
    }
    Some(dice)
}

/// Lo de un archivo de traducciones.
pub fn lee(texto: &str) -> impl Iterator<Item = (String, String)> {
    let suelta = |dicho: &str| dicho.replace("\\n", "\n").replace("\\t", "\t");
    let lineas = texto.lines().filter(|linea| !linea.starts_with('#'));
    lineas.filter_map(move |linea| linea.split_once('\t')).map(move |(es, en)| (suelta(es), suelta(en)))
}

#[cfg(test)]
mod pruebas {
    use super::{lee, sin_comillas};

    #[test]
    fn se_entiende_lo_que_dice_una_cadena_del_codigo() {
        let de = |escrita: &str| sin_comillas(escrita);
        assert_eq!(de(r#""Hola \"Ana\"\n«{uno}» \u{2212}""#).unwrap(), "Hola \"Ana\"\n«{uno}» −");
        assert_eq!(de("\"uno \\\n      dos\"").unwrap(), "uno dos");
        assert_eq!((de(r##"r#"C:\casa "a""#"##).unwrap(), de("42"), de("b\"x\"")), ("C:\\casa \"a\"".into(), None, None));
    }

    #[test]
    fn las_traducciones_van_una_por_linea() {
        let suyas: Vec<_> = lee("# comentario\nHola\tHello\nuno\\ndos\tone\\ntwo\n\nsin traducir\n").collect();
        assert_eq!(suyas, [("Hola".into(), "Hello".into()), ("uno\ndos".into(), "one\ntwo".into())]);
    }
}
