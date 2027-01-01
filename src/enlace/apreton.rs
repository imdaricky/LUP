// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El apretón de manos: con un secreto que ya tienen los dos, y un número al azar de cada uno, salen dos claves que solo
//! valen para esa conexión.
//!
//! El móvil dice quién es a la vista (que es nuevo, o cuál de los apuntados), pero no se le cree hasta que su primer
//! mensaje cerrado se abre: quien no tiene el secreto no puede hacerlo.

use base64::Engine as _;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use super::cifrado::{CLAVE, Cerradura, azar, deriva};

/// Si cambia lo que se dicen la página y Lup, sube: una página vieja no puede hablar con un Lup nuevo a medias.
pub const VERSION: u32 = 1;

pub type Clave = [u8; CLAVE];

pub fn en_letras(datos: &[u8]) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(datos)
}

pub fn de_letras(texto: &str) -> Option<Clave> {
    BASE64_URL_SAFE_NO_PAD.decode(texto).ok()?.try_into().ok()
}

/// Lo primero que dice el móvil, a la vista.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saludo {
    pub version: u32,
    /// Cuál de los apuntados es. Nada, si viene con un código.
    pub movil: Option<String>,
    azar: String,
}

/// Lo que contesta Lup, a la vista también.
#[derive(Debug, Serialize)]
pub struct Vuelta {
    azar: String,
}

/// Las dos mitades de una conexión.
pub struct Claves {
    pub manda: Cerradura,
    pub recibe: Cerradura,
}

impl Saludo {
    /// Nada, si su número no es un número.
    pub fn responde(&self, secreto: &Clave) -> Option<(Vuelta, Claves)> {
        let suyo = de_letras(&self.azar)?;
        let nuestro = azar();
        let claves = Claves {
            manda: Cerradura::con(&una_clave(secreto, &suyo, &nuestro, self.movil.as_deref(), "hacia el móvil")),
            recibe: Cerradura::con(&una_clave(secreto, &suyo, &nuestro, self.movil.as_deref(), "hacia Lup")),
        };
        Some((Vuelta { azar: en_letras(&nuestro) }, claves))
    }
}

/// Lleva dentro quién es y hacia dónde va, para que un mensaje no se pueda devolver a quien lo mandó ni valga en otro sitio.
fn una_clave(secreto: &Clave, del_movil: &Clave, de_lup: &Clave, movil: Option<&str>, hacia: &str) -> Clave {
    let quien = movil.unwrap_or("nuevo");
    deriva(secreto, &[&del_movil[..], &de_lup[..]].concat(), format!("Lup en el móvil {VERSION} · {quien} · {hacia}").as_bytes())
}

/// El móvil, para las pruebas: hace lo mismo que `recursos/movil/cifrado.js`.
#[cfg(test)]
pub mod de_mentira {
    use super::*;

    pub struct Movil {
        secreto: Clave,
        movil: Option<String>,
        azar: Clave,
    }

    impl Movil {
        pub fn nuevo(secreto: Clave) -> Self {
            Self { secreto, movil: None, azar: azar() }
        }

        pub fn apuntado(movil: &str, clave: Clave) -> Self {
            Self { secreto: clave, movil: Some(movil.into()), azar: azar() }
        }

        pub fn saluda(&self) -> String {
            serde_json::json!({"version": VERSION, "movil": self.movil, "azar": en_letras(&self.azar)}).to_string()
        }

        pub fn oye(&self, vuelta: &str) -> Option<Claves> {
            let vuelta: serde_json::Value = serde_json::from_str(vuelta).unwrap();
            let de_lup = de_letras(vuelta["azar"].as_str()?)?;
            let clave = |hacia| Cerradura::con(&una_clave(&self.secreto, &self.azar, &de_lup, self.movil.as_deref(), hacia));
            Some(Claves { manda: clave("hacia Lup"), recibe: clave("hacia el móvil") })
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::de_mentira::Movil;
    use super::*;

    fn saludan(movil: &Movil, secreto: &Clave) -> (Claves, Claves) {
        let saludo: Saludo = serde_json::from_str(&movil.saluda()).unwrap();
        let (vuelta, lup) = saludo.responde(secreto).unwrap();
        (movil.oye(&serde_json::to_string(&vuelta).unwrap()).unwrap(), lup)
    }

    #[test]
    fn con_el_mismo_secreto_se_entienden() {
        let secreto = azar();
        let (mut movil, mut lup) = saludan(&Movil::nuevo(secreto), &secreto);
        let va = movil.manda.cierra(b"hola");
        assert_eq!(lup.recibe.abre(&va).unwrap(), b"hola");
        let vuelve = lup.manda.cierra(b"hola, movil");
        assert_eq!(movil.recibe.abre(&vuelve).unwrap(), b"hola, movil");
    }

    #[test]
    fn sin_el_secreto_no_se_abre_nada() {
        let (mut movil, mut lup) = saludan(&Movil::nuevo(azar()), &azar());
        assert!(lup.recibe.abre(&movil.manda.cierra(b"hola")).is_none());
        assert!(movil.recibe.abre(&lup.manda.cierra(b"hola")).is_none());
    }

    #[test]
    fn lo_grabado_en_una_conexion_no_vale_en_otra_ni_de_vuelta() {
        let secreto = azar();
        let movil = Movil::nuevo(secreto);
        let (mut antes, _) = saludan(&movil, &secreto);
        let grabado = antes.manda.cierra(b"borra todo");
        // El mismo saludo, repetido por quien lo grabó: el número de Lup es otro.
        let (_, mut despues) = saludan(&movil, &secreto);
        assert!(despues.recibe.abre(&grabado).is_none());
        // Y devolvérselo al móvil como si lo dijera Lup.
        assert!(antes.recibe.abre(&grabado).is_none());
    }

    #[test]
    fn uno_apuntado_no_puede_hacerse_pasar_por_nuevo_ni_por_otro() {
        let clave = azar();
        let dice = |movil: &Movil, como: Option<&str>| {
            let mut saludo: Saludo = serde_json::from_str(&movil.saluda()).unwrap();
            saludo.movil = como.map(Into::into);
            let (vuelta, mut lup) = saludo.responde(&clave).unwrap();
            let mut suyas = movil.oye(&serde_json::to_string(&vuelta).unwrap()).unwrap();
            lup.recibe.abre(&suyas.manda.cierra(b"hola")).is_some()
        };
        assert!(dice(&Movil::apuntado("a", clave), Some("a")));
        assert!(!dice(&Movil::apuntado("a", clave), Some("b")));
        assert!(!dice(&Movil::apuntado("a", clave), None));
    }

    #[test]
    fn un_saludo_raro_no_se_contesta() {
        for raro in ["", "[]", "{}", r#"{"version":1,"azar":7}"#, r#"{"version":1,"azar":"AA","de_mas":1}"#] {
            assert!(serde_json::from_str::<Saludo>(raro).is_err(), "{raro}");
        }
        let corto: Saludo = serde_json::from_str(r#"{"version":1,"azar":"AAAA"}"#).unwrap();
        assert!(corto.responde(&azar()).is_none());
    }

    /// Los mismos números que comprueba la página (`pruebas/movil/cifrado.mjs`): si uno de los dos lados cambia, se nota.
    #[test]
    fn la_pagina_y_lup_sacan_la_misma_clave() {
        let clave = una_clave(&[1; 32], &[2; 32], &[3; 32], Some("abc"), "hacia Lup");
        assert_eq!(en_letras(&clave), "_y_BMDRjUjDYenL8j6yocVerOtzItSdq59Th29PiAQ0");
        assert_eq!(en_letras(&Cerradura::con(&clave).cierra("¿Qué tal?".as_bytes())), "GJqNGYTDal2i1CoqyQoY86xryyu-OHYsO8BB");
    }
}
