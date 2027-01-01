// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «/encierra» y «/suelta», con sus nombres en inglés, y las carpetas que salen detrás.

use super::archivos::Indice;
use super::busca::{Cosa, Elegido, Hace};
use super::escrito::{AMedias, Que};

pub const ENCIERRA: (&str, &[&str]) = ("encierra", &["freeze", "encerrar", "solo"]);
pub const SUELTA: (&str, &[&str]) = ("suelta", &["unfreeze", "soltar"]);

pub enum DeEncierro {
    En(String),
    Suelta,
}

/// Lo que dice una de estas órdenes escrita entera, y con qué nombre se ha escrito.
pub fn de_encierro(dicho: &str) -> Option<(&str, DeEncierro)> {
    let orden = dicho.strip_prefix('/').filter(|orden| !orden.contains('\n'))?;
    let (orden, detras) = orden.split_once(' ').unwrap_or((orden, ""));
    match orden {
        _ if es(orden) => Some((orden, DeEncierro::En(detras.trim().into()))),
        _ if [SUELTA.0, SUELTA.1[0]].contains(&orden) && detras.trim().is_empty() => Some((orden, DeEncierro::Suelta)),
        _ => None,
    }
}

/// Si es la que pide una carpeta. De sus otros nombres, solo el que se escribe entero.
pub fn es(orden: &str) -> bool {
    [ENCIERRA.0, ENCIERRA.1[0]].contains(&orden)
}

/// Si lo que se está escribiendo necesita saber qué carpetas hay.
pub fn pide_carpetas(escrito: Option<&AMedias>) -> Option<bool> {
    match &escrito?.que {
        Que::Detras { orden, pide } if es(orden) => Some(pide.is_empty()),
        _ => None,
    }
}

/// Las carpetas entre las que se elige: las de arriba del todo o, escribiendo, las que casan.
pub fn carpetas<'a>(indice: &'a Indice, pide: &str) -> Vec<&'a str> {
    let pide = pide.trim_start_matches('@').replace('\\', "/");
    let todas = if pide.is_empty() { indice.dentro("").collect() } else { indice.busca(pide.trim_end_matches('/'), "", 200) };
    todas.into_iter().filter(|ruta| ruta.ends_with('/')).take(50).collect()
}

pub fn elige(cosa: Cosa, ruta: &str) -> Cosa {
    Cosa { hace: Hace::Elige(Elegido::Encierra(Some(ruta.trim_end_matches('/').into()))), ..cosa }
}
