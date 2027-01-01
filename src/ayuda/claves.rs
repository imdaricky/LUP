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

#[cfg(test)]
mod pruebas {
    use super::*;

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
