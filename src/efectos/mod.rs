// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los efectos de Lup. Las ideas vienen de React Bits, de David Haz (la licencia, en
//! `LICENCIAS.md`): allí son piezas para páginas web, y aquí está cada una vuelta a dibujar con lo
//! que tiene esta ventana.
//!
//! Todos cuentan lo mismo: la luz corre por la hebra. Lo que se mueve siempre va al paso de un solo reloj y se
//! para si no se ve; ninguno se mueve si Windows pide menos movimiento.

mod codigo;
pub mod cresta;
mod fibra;
mod linea;
mod lobo;
mod luces;
mod mantener;
mod reloj;
mod ramas;
mod regla;
mod reluce;
mod tendida;
mod titular;

pub use codigo::Codigo;
pub use cresta::Crestas;
pub use linea::{LOBO, Linea, SITIO_DEL_LOBO};
pub use mantener::Mantener;
pub use reloj::{SeMueve, apunta, mueve, pon};
pub use ramas::{Rama, Ramas};
pub use regla::{Marca, Regla};
pub use reluce::reluce;
pub use tendida::{corre_hasta, tendida};
pub use titular::Titular;

use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, point, px};

pub use fibra::{Curva, Fibra, Trazo};

/// Cada cuánto se pinta lo que se mueve en calma: más seguido no se nota y gasta.
pub(crate) const EN_CALMA: Duration = Duration::from_millis(83);

/// Una luz sin borde: lo más claro, en medio, y se pierde en `lejos`.
fn halo(color: Hsla, lejos: f32) -> BoxShadow {
    BoxShadow { color, offset: point(px(0.), px(0.)), blur_radius: px(lejos), spread_radius: px(0.), inset: false }
}

/// De 0 a 1 sin tirones: arranca y llega despacio.
pub(crate) fn suave(parte: f32) -> f32 {
    let parte = parte.clamp(0., 1.);
    parte * parte * (3. - 2. * parte)
}

/// De 0 a 1 llegando despacio.
pub(crate) fn frena(parte: f32) -> f32 {
    1. - (1. - parte.clamp(0., 1.)).powi(3)
}

/// Se acerca a donde va, más despacio cuanto más cerca. Dice si ya ha llegado.
fn acerca(ahora: &mut f32, fin: f32, pasa: f32, tarda: f32) -> bool {
    *ahora += (fin - *ahora) * (1. - (-pasa / tarda).exp());
    let llega = (fin - *ahora).abs() < 0.01;
    if llega {
        *ahora = fin;
    }
    llega
}
