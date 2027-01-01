// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que parece una clave no sale de este ordenador: se tapa antes de mandarlo y, si lo que vuelve es para usarlo, se
//! pone otra vez en su sitio.

/// Lo que se ha apartado de un texto, por orden.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Apartadas(Vec<String>);

fn marca(n: usize) -> String {
    format!("[clave-{}]", n + 1)
}

/// El texto, igual hasta el último espacio, con una marca donde había una clave.
pub fn aparta(texto: &str) -> (String, Apartadas) {
    let mut claves = vec![];
    let sale = texto
        .split_inclusive(char::is_whitespace)
        .map(|trozo| {
            let palabra = trozo.trim_end();
            if !parece_clave(palabra) {
                return trozo.to_string();
            }
            claves.push(palabra.to_string());
            marca(claves.len() - 1) + &trozo[palabra.len()..]
        })
        .collect();
    (sale, Apartadas(claves))
}

/// Sin lo que parece una clave, para lo que no va a volver.
pub fn tapa(texto: &str) -> String {
    aparta(texto).0
}

impl Apartadas {
    /// Si cada marca está, y una sola vez.
    pub fn estan_todas(&self, texto: &str) -> bool {
        (0..self.0.len()).all(|n| texto.matches(&marca(n)).count() == 1)
    }

    /// Cada una, donde ha quedado su marca.
    pub fn devuelve(&self, texto: &str) -> String {
        // De la última a la primera, por si alguna llevara dentro la marca de otra.
        self.0.iter().enumerate().rev().fold(texto.to_string(), |texto, (n, clave)| texto.replace(&marca(n), clave))
    }
}

fn parece_clave(palabra: &str) -> bool {
    let con_nombre = palabra.split_once('=').is_some_and(|(nombre, valor)| {
        let nombre = nombre.to_lowercase();
        !valor.is_empty() && ["key", "token", "secret", "pass", "clave"].iter().any(|una| nombre.contains(una))
    });
    // Un sitio con el usuario y la contraseña delante.
    let en_un_sitio = palabra.split_once("://").is_some_and(|(_, resto)| resto.split('/').next().is_some_and(|casa| casa.contains('@')));
    let (cifras, letras) = (palabra.chars().any(|c| c.is_ascii_digit()), palabra.chars().any(|c| c.is_ascii_alphabetic()));
    let larguisima = palabra.chars().count() >= 24 && cifras && letras && !palabra.contains(['/', '\\']);
    con_nombre || en_un_sitio || larguisima
}

/// Si ahí se dice una clave, aunque sea con palabras: «la contraseña es perrito». Es para lo que Lup vuelve a enseñar
/// por su cuenta, así que ante la duda, sí.
pub fn lleva_una_clave(texto: &str) -> bool {
    const LAS_DICEN: [&str; 21] = [
        "sk-", "sk_", "pk_", "rk_", "ghp_", "gho_", "ghs_", "github_pat_", "glpat-", "xox", "akia", "aiza", "eyj", "contraseña",
        "contrasena", "password", "passwd", "clave", "token", "secret", "credencial",
    ];
    texto.split_whitespace().any(|palabra| {
        let sola = palabra.trim_matches(|letra: char| !letra.is_alphanumeric()).to_lowercase();
        parece_clave(palabra) || sola == "pin" || LAS_DICEN.iter().any(|una| sola.starts_with(una))
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_nota_que_ahi_se_dice_una_clave() {
        for dicho in ["la contraseña es perrito", "usa «sk-inventada»", "Password: uno", "el PIN, 4567", "pon TOKEN=uno", "ghp_inventada"] {
            assert!(lleva_una_clave(dicho), "{dicho}");
        }
        for dicho in ["Arregla el lateral", "mira src/tema.rs y https://ejemplo.es/a?b=c", "ponle un pino"] {
            assert!(!lleva_una_clave(dicho), "{dicho}");
        }
    }

    #[test]
    fn las_claves_no_se_mandan() {
        assert_eq!(tapa("usa 0a1b2c3d-11aa-22bb-33cc-abcdefabcdef:99887766554433aa y ya"), "usa [clave-1] y ya");
        assert_eq!(tapa("API_KEY=sk-ant-api03-AbCdEf123456789012345"), "[clave-1]");
        assert_eq!(tapa("postgres://ana:secreto@casa.es/panes"), "[clave-1]");
        let normal = "Mira src/conversacion/en_marcha_del_todo_2.rs y https://code.claude.com/docs/en/tools-reference2.md";
        assert_eq!(tapa(normal), normal);
    }

    #[test]
    fn al_volver_cada_una_esta_en_su_sitio() {
        let suyo = "Pon TOKEN=uno\n\n  y   PASS=dos\ten el .env";
        let (sale, claves) = aparta(suyo);
        assert_eq!(sale, "Pon [clave-1]\n\n  y   [clave-2]\ten el .env");
        assert_eq!(claves.devuelve(&sale), suyo);
        assert_eq!(claves.devuelve("En el .env: [clave-2] y [clave-1]"), "En el .env: PASS=dos y TOKEN=uno");
        assert_eq!(aparta("sin nada").1, Apartadas::default());
    }
}
