// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La página que ve el móvil, entera dentro del programa: ni se lee del disco ni se pide a internet.

use crate::idioma::en_ingles;

macro_rules! texto {
    ($tipo:literal, $ruta:literal) => {
        (concat!($tipo, "; charset=utf-8"), include_str!(concat!("../../recursos/", $ruta)).as_bytes())
    };
}

const JS: &str = "text/javascript; charset=utf-8";
const SVG: &str = "image/svg+xml";
const LETRA: &str = "font/ttf";

/// El tipo y lo que hay. Solo lo que está en esta lista: una ruta no lleva nunca al disco.
pub fn de(ruta: &str) -> Option<(&'static str, &'static [u8])> {
    macro_rules! js {
        ($ruta:literal) => {
            (JS, include_str!(concat!("../../recursos/movil/", $ruta)).as_bytes())
        };
    }
    Some(match ruta {
        "/" => texto!("text/html", "movil/lup.html"),
        "/lup.css" => texto!("text/css", "movil/lup.css"),
        "/lup.js" => js!("lup.js"),
        "/canal.js" => js!("canal.js"),
        "/cifrado.js" => js!("cifrado.js"),
        "/escrito.js" => js!("escrito.js"),
        "/pinta.js" => js!("pinta.js"),
        "/idioma.js" if en_ingles() => js!("idioma-en.js"),
        "/idioma.js" => js!("idioma-es.js"),
        "/noble-ciphers/aes.js" => js!("noble-ciphers/aes.js"),
        "/noble-ciphers/_polyval.js" => js!("noble-ciphers/_polyval.js"),
        "/noble-ciphers/_assert.js" => js!("noble-ciphers/_assert.js"),
        "/noble-ciphers/utils.js" => js!("noble-ciphers/utils.js"),
        "/noble-hashes/sha2.js" => js!("noble-hashes/sha2.js"),
        "/noble-hashes/_md.js" => js!("noble-hashes/_md.js"),
        "/noble-hashes/_u64.js" => js!("noble-hashes/_u64.js"),
        "/noble-hashes/hmac.js" => js!("noble-hashes/hmac.js"),
        "/noble-hashes/hkdf.js" => js!("noble-hashes/hkdf.js"),
        "/noble-hashes/utils.js" => js!("noble-hashes/utils.js"),
        "/lobo-noche.svg" => (SVG, include_bytes!("../../recursos/marca/noche-pequeno.svg")),
        "/lobo-dia.svg" => (SVG, include_bytes!("../../recursos/marca/dia-pequeno.svg")),
        "/letra.ttf" => (LETRA, include_bytes!("../../recursos/letras/MonaSans-Regular.ttf")),
        "/letra-fuerte.ttf" => (LETRA, include_bytes!("../../recursos/letras/MonaSans-SemiBold.ttf")),
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn todas() -> Vec<String> {
        let mut vistas = vec!["/".to_string()];
        let mut i = 0;
        while let Some(ruta) = vistas.get(i).cloned() {
            let (_, datos) = de(&ruta).unwrap_or_else(|| panic!("falta {ruta}"));
            let base = ruta.rsplit_once('/').unwrap().0.to_string();
            if let Ok(texto) = std::str::from_utf8(datos).map(str::to_string)
                && !ruta.ends_with(".svg")
            {
                for (marca, cierra) in [("src=\"", '"'), ("href=\"", '"'), ("srcset=\"", '"'), ("url(\"", '"'), ("from '", '\''), ("from \"", '"')] {
                    for trozo in texto.split(marca).skip(1) {
                        let cual = trozo.split(cierra).next().unwrap();
                        let entera = match cual.strip_prefix("./") {
                            Some(de_al_lado) => format!("{base}/{de_al_lado}"),
                            None if cual.starts_with('/') => cual.to_string(),
                            None => continue,
                        };
                        if !vistas.contains(&entera) {
                            vistas.push(entera);
                        }
                    }
                }
            }
            i += 1;
        }
        vistas
    }

    #[test]
    fn todo_lo_que_dice_esta_tambien_en_ingles() {
        let ingles = include_str!("../../recursos/movil/idioma-en.js");
        // Las que llevan un espacio o un signo van entre comillas; las de una palabra, no.
        let esta = |frase: &str| ingles.contains(&format!("  '{frase}': '")) || ingles.contains(&format!("  {frase}: '"));
        for codigo in [include_str!("../../recursos/movil/lup.js"), include_str!("../../recursos/movil/pinta.js"), include_str!("../../recursos/movil/canal.js")] {
            for trozo in codigo.split(concat!("t", "('")).skip(1).filter(|trozo| trozo.contains("')")) {
                let frase = trozo.split('\'').next().unwrap();
                let es_otra_cosa = !frase.contains(|letra: char| letra.is_uppercase() || letra == ' ') && !esta(frase);
                assert!(es_otra_cosa || esta(frase), "falta en inglés: {frase}");
            }
        }
        let pagina = include_str!("../../recursos/movil/lup.html");
        for trozo in pagina.split("aria-label=\"").skip(1) {
            let frase = trozo.split('"').next().unwrap();
            assert!(esta(frase), "falta en inglés: {frase}");
        }
    }

    #[test]
    fn no_le_falta_nada_de_lo_que_usa() {
        let todas = todas();
        for una in ["/lup.js", "/lup.css", "/canal.js", "/noble-ciphers/aes.js", "/noble-hashes/hkdf.js", "/letra.ttf", "/lobo-dia.svg"] {
            assert!(todas.iter().any(|ruta| ruta == una), "{una} no se usa");
        }
    }

    #[test]
    fn no_pide_nada_a_internet_ni_escribe_html_a_mano() {
        for nuestra in ["/", "/lup.css", "/lup.js", "/canal.js", "/cifrado.js", "/escrito.js", "/pinta.js"] {
            let texto = std::str::from_utf8(de(nuestra).unwrap().1).unwrap();
            for no in ["https://", "innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "eval(", "new Function", "onclick=", "style=\""] {
                assert!(!texto.contains(no), "{nuestra} lleva {no}");
            }
        }
    }

    #[test]
    fn una_ruta_no_lleva_a_ningun_otro_sitio() {
        for ruta in ["", "/..", "/../Cargo.toml", "/noble-ciphers/../lup.js", "/lup.js?x", "//lup.js", "/%2e%2e/", "/moviles.json", "C:/"] {
            assert!(de(ruta).is_none(), "{ruta}");
        }
    }

    #[test]
    fn lleva_el_cifrado_tal_y_como_salio_con_su_licencia() {
        // Las huellas de lo que hay en `@noble/ciphers` 1.0.0 y `@noble/hashes` 2.5.1. Si alguien los toca, se nota.
        for (ruta, huella) in HUELLAS {
            let (_, datos) = de(ruta).unwrap();
            assert_eq!(super::super::cifrado::sha256_en_hex(datos), huella, "{ruta}");
        }
        for licencia in [include_str!("../../recursos/movil/noble-ciphers/LICENSE"), include_str!("../../recursos/movil/noble-hashes/LICENSE")] {
            assert!(licencia.starts_with("The MIT License") && licencia.contains("Paul Miller"));
        }
    }

    const HUELLAS: [(&str, &str); 10] = [
        ("/noble-ciphers/aes.js", "84e14d0ec4fcd8860f1da83a5961bccdf276e14efbc1033a29968cc680de79f9"),
        ("/noble-ciphers/_polyval.js", "b3e08bb1644aa2c8da0ce4b5cd402fc11e1bf1a11e1b28508a4c36e77eb5639d"),
        ("/noble-ciphers/_assert.js", "a6e384d18b8c9529a3794b9bcc708f3377c818b05ea333f2788d488b55cc8ed9"),
        ("/noble-ciphers/utils.js", "cb062ce2246db60f035dd72d05b3c42e326c224ad4dd3ea6ae27c21281a3762d"),
        ("/noble-hashes/sha2.js", "795faf0867cf58ba80587d2b0e717228c75522b45fed04859745e0e5dec69ee6"),
        ("/noble-hashes/_md.js", "42e514786ef8c7f68c07c9c421a3163541106fd1bec17b97ca3237335cce1807"),
        ("/noble-hashes/_u64.js", "7d77cd3ac53dff972d8b1287c179a704c073f1699c9b9ecb701bec6d37d29c04"),
        ("/noble-hashes/hmac.js", "45426a78e9df007643354b42d3b5be317751816e08123c096f90d91f703013b4"),
        ("/noble-hashes/hkdf.js", "de2273ee2b59094eaf00e25b6c24dcb31de1c52b9e1ccf089ef454f1953c397a"),
        ("/noble-hashes/utils.js", "5b3845842f4fb7c85cf33eb1071ed1d8db73a7405a72e17223c1d74b6e78f212"),
    ];
}
