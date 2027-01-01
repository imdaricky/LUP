// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La chuleta: las órdenes de las primeras clases de Linux, escritas aquí. De ella sale también lo que se explica por
//! partes, así que el ejemplo de cada una tiene que poder explicarse entero (lo vigila una prueba).

mod archivos;
mod consola;
mod permisos;
mod procesos;
mod red;
mod textos;

use crate::flotante::encaja;
use crate::idioma::di;

/// Qué es lo que se le da a una orden sin guion delante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sueltos {
    Nada,
    Todos(&'static str),
    /// El primero es una cosa y los demás otra, como en `chmod`.
    Primero(&'static str, &'static str),
    /// El último es una cosa y los demás otra, como en `cp`.
    Ultimo(&'static str, &'static str),
    /// Lo que sigue es otra orden, como en `sudo`.
    Orden,
}

#[derive(Debug, Clone, Copy)]
pub struct Ficha {
    pub orden: &'static str,
    pub hace: &'static str,
    pub ejemplo: &'static str,
    /// «-n» o, si se le da algo detrás, «-n LÍNEAS»; y lo que hace.
    pub opciones: &'static [(&'static str, &'static str)],
    pub sueltos: Sueltos,
    /// Lo que conviene saber antes de darle a Intro.
    pub ojo: &'static str,
}

pub struct Grupo {
    pub nombre: &'static str,
    pub fichas: &'static [Ficha],
}

pub const GRUPOS: [Grupo; 6] = [
    Grupo { nombre: "Carpetas y archivos", fichas: archivos::FICHAS },
    Grupo { nombre: "Leer y buscar", fichas: textos::FICHAS },
    Grupo { nombre: "Usuarios y permisos", fichas: permisos::FICHAS },
    Grupo { nombre: "Programas en marcha y tareas", fichas: procesos::FICHAS },
    Grupo { nombre: "Red", fichas: red::FICHAS },
    Grupo { nombre: "La consola", fichas: consola::FICHAS },
];

pub fn todas() -> impl Iterator<Item = &'static Ficha> {
    GRUPOS.iter().flat_map(|grupo| grupo.fichas)
}

pub fn de(orden: &str) -> Option<&'static Ficha> {
    todas().find(|ficha| ficha.orden == orden)
}

impl Ficha {
    /// «-n LÍNEAS», con lo que se le da en el idioma de la persona.
    pub fn como_se_pone(como: &'static str) -> String {
        como.split_once(' ').map_or(como.into(), |(suyo, valor)| format!("{suyo} {}", di(valor)))
    }

    /// La opción que se llama así y, si se le da algo detrás, qué es.
    pub fn opcion(&self, nombre: &str) -> Option<(Option<&'static str>, &'static str)> {
        self.opciones.iter().find_map(|(como, hace)| {
            let (suyo, valor) = como.split_once(' ').map_or((*como, None), |(suyo, valor)| (suyo, Some(valor)));
            (suyo == nombre).then_some((valor.map(di), di(hace)))
        })
    }
}

/// Las que casan con lo escrito, la mejor primero. Se busca por su nombre y por lo que hace: «borrar» lleva a `rm`.
pub fn busca(pide: &str) -> Vec<&'static Ficha> {
    let pide = pide.trim();
    if pide.is_empty() {
        return todas().collect();
    }
    let llana = crate::flotante::llano(pide);
    let puntos = |ficha: &Ficha| {
        if ficha.orden == pide {
            return Some(3_000);
        }
        if let Some(encaje) = encaja(pide, ficha.orden).filter(|_| ficha.orden.starts_with(&llana)) {
            return Some(2_000 + encaje.puntos);
        }
        // En lo que explica solo vale la palabra seguida: con letras sueltas casaría con todas.
        let dicho = crate::flotante::llano(&format!("{} {}", di(ficha.hace), di(ficha.ojo)));
        let en_opciones = || ficha.opciones.iter().any(|(_, hace)| crate::flotante::llano(di(hace)).contains(&llana));
        if dicho.contains(&llana) {
            return Some(1_000);
        }
        en_opciones().then_some(500)
    };
    let mut casan: Vec<(i32, &Ficha)> = todas().filter_map(|ficha| Some((puntos(ficha)?, ficha))).collect();
    casan.sort_by_key(|(puntos, _)| std::cmp::Reverse(*puntos));
    casan.into_iter().map(|(_, ficha)| ficha).collect()
}

#[cfg(test)]
mod pruebas {
    use std::collections::HashSet;

    use super::*;
    use crate::clase::explica::{Clase, explica};

    #[test]
    fn estan_las_de_las_primeras_clases_y_ninguna_dos_veces() {
        let nombres: Vec<&str> = todas().map(|ficha| ficha.orden).collect();
        assert!((60..=100).contains(&nombres.len()), "{}", nombres.len());
        assert_eq!(nombres.iter().collect::<HashSet<_>>().len(), nombres.len(), "hay alguna repetida");
        for hace_falta in ["ls", "cd", "cat", "grep", "chmod", "chown", "find", "crontab", "ssh", "sudo", "tar", "nc"] {
            assert!(nombres.contains(&hace_falta), "{hace_falta}");
        }
    }

    /// Si un ejemplo lleva algo que no se sabe explicar, la chuleta se queda coja justo donde se mira.
    #[test]
    fn cada_ejemplo_se_explica_entero() {
        for ficha in todas() {
            let trozos = explica(ficha.ejemplo);
            assert!(trozos.iter().any(|trozo| trozo.texto == ficha.orden), "{}: {trozos:?}", ficha.orden);
            for trozo in &trozos {
                assert_ne!(trozo.clase, Clase::NoSe, "{}: {} ({})", ficha.orden, trozo.texto, trozo.dice);
            }
            assert!(!ficha.hace.ends_with('.') && ficha.ojo.is_empty() | ficha.ojo.ends_with('.'), "{}", ficha.orden);
        }
    }

    #[test]
    fn se_busca_por_el_nombre_y_por_lo_que_hace() {
        let primera = |pide| busca(pide).first().map(|ficha| ficha.orden);
        assert_eq!(primera("ls"), Some("ls"));
        assert_eq!(primera("chm"), Some("chmod"));
        assert!(busca("borra").iter().any(|ficha| ficha.orden == "rm"));
        assert!(busca("permisos").iter().any(|ficha| ficha.orden == "chmod"));
        assert!(busca("nadadenada").is_empty());
        assert_eq!(busca(" ").len(), todas().count());
    }
}
