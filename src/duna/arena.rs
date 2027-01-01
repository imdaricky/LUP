// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se mueve en la duna: los granos que lleva el viento y las estrellas. Aquí solo se sabe dónde está cada
//! cosa y cuánto brilla; pintarlo es cosa de `duna`.

use super::escena::{Luces, azar, suave};

/// Por dónde corre la arena: en cada casilla de la escena, hacia dónde la lleva el viento y cómo de lejos está.
const MAPA: &[u8] = include_bytes!("../../recursos/duna/mapa.bin");
const CASILLAS: (usize, usize) = (160, 80);

const DE_LADERA: usize = 420;
const DEL_FILO: usize = 150;
const ESTRELLAS: usize = 230;

/// Lo ancha que es la escena, en altos.
const ANCHA: f32 = 2.;

/// Un punto de luz: dónde, cuánto mide en puntos de pantalla y cuánto se ve, de 0 a 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Punto {
    pub x: f32,
    pub y: f32,
    pub mide: f32,
    pub luz: f32,
}

fn casilla(x: f32, y: f32) -> Option<&'static [u8]> {
    let (columna, fila) = ((x / ANCHA + 0.5) * CASILLAS.0 as f32, (0.5 - y) * CASILLAS.1 as f32);
    if columna < 0. || fila < 0. || columna >= CASILLAS.0 as f32 || fila >= CASILLAS.1 as f32 {
        return None;
    }
    let donde = (fila as usize * CASILLAS.0 + columna as usize) * 3;
    MAPA.get(donde..donde + 3).filter(|casilla| casilla[2] > 0)
}

/// Lo que corre por segundo un grano con viento de un metro, si ahí hay arena. El segundo, lo lejos que está.
pub fn viento(x: f32, y: f32) -> Option<((f32, f32), f32)> {
    let [de_lado, de_alto, lejos] = casilla(x, y)? else { return None };
    let va = |byte: u8| (f32::from(byte) - 128.) / 1200.;
    Some(((va(*de_lado), va(*de_alto) * -1.), f32::from(*lejos)))
}

/// Dónde acaba la duna por arriba, en ese sitio de lado a lado.
pub fn filo(x: f32) -> Option<f32> {
    let columna = ((x / ANCHA + 0.5) * CASILLAS.0 as f32).clamp(0., CASILLAS.0 as f32 - 1.) as usize;
    let fila = (0..CASILLAS.1).find(|fila| MAPA.get((fila * CASILLAS.0 + columna) * 3 + 2).is_some_and(|lejos| *lejos > 0))?;
    Some(0.5 - fila as f32 / CASILLAS.1 as f32)
}

/// Números al azar, siempre los mismos: así las pruebas no cambian.
pub struct Suerte(u64);

impl Suerte {
    pub fn nueva(semilla: u64) -> Self {
        Self(semilla)
    }

    /// De 0 a 1.
    pub fn da(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

struct Grano {
    x: f32,
    y: f32,
    lleva: f32,
    dura: f32,
    veloz: f32,
    brilla: f32,
    /// Los del filo salen volando; los demás van pegados a la ladera.
    vuela: bool,
    vaiven: f32,
}

struct Estrella {
    x: f32,
    y: f32,
    mide: f32,
    brilla: f32,
    late: f32,
}

pub struct Arena {
    granos: Vec<Grano>,
    estrellas: Vec<Estrella>,
    suerte: Suerte,
    lleva: f32,
}

impl Arena {
    pub fn nueva() -> Self {
        let mut arena = Self { granos: vec![], estrellas: vec![], suerte: Suerte::nueva(0x9E37_79B9_7F4A_7C15), lleva: 0. };
        for n in 0..DE_LADERA + DEL_FILO {
            let mut grano = arena.un_grano(n >= DE_LADERA);
            // Al empezar ya llevan un rato: si no, saldrían todos a la vez.
            grano.lleva = arena.suerte.da() * grano.dura;
            arena.granos.push(grano);
        }
        for n in 0..ESTRELLAS {
            let (x, y) = ((arena.suerte.da() - 0.5) * ANCHA, arena.suerte.da() * 0.52 - 0.02);
            let cuanto = azar(n as f32 + 0.5, 3.5).powi(4);
            let (mide, brilla) = (if cuanto > 0.5 { 2. } else { 1. }, 0.16 + 0.62 * cuanto);
            let late = 0.4 + arena.suerte.da() * 1.3;
            arena.estrellas.push(Estrella { x, y, mide, brilla, late });
        }
        arena
    }

    fn un_grano(&mut self, vuela: bool) -> Grano {
        let (mut x, mut y) = (0., -0.3);
        for _ in 0..12 {
            x = (self.suerte.da() - 0.5) * ANCHA;
            if vuela {
                // Solo de la duna grande, que es la que da al viento.
                if let Some(alto) = filo(x).filter(|_| (-0.62..0.16).contains(&x)) {
                    y = alto - 0.006 + self.suerte.da() * 0.008;
                    break;
                }
            } else {
                y = self.suerte.da() - 0.5;
                if viento(x, y).is_some() {
                    break;
                }
            }
        }
        Grano {
            x,
            y,
            lleva: 0.,
            dura: if vuela { 0.9 + self.suerte.da() * 1.8 } else { 1.6 + self.suerte.da() * 3.4 },
            veloz: if vuela { 0.05 + self.suerte.da() * 0.09 } else { 0.35 + self.suerte.da() * 1.25 },
            brilla: 0.25 + self.suerte.da().powi(3) * 0.75,
            vuela,
            vaiven: self.suerte.da() * std::f32::consts::TAU,
        }
    }

    /// `aire`, de 0 (calma) a 1 (Lup está trabajando); al mandar algo, una racha lo pasa de largo.
    pub fn pasa(&mut self, segundos: f32, aire: f32) {
        self.lleva += segundos;
        for n in 0..self.granos.len() {
            let sopla = 0.18 + 1.15 * aire;
            let grano = &mut self.granos[n];
            grano.lleva += segundos;
            let sigue = if grano.vuela {
                let edad = grano.lleva / grano.dura;
                grano.x += grano.veloz * sopla * segundos;
                grano.y += (0.012 - 0.030 * edad + 0.008 * (grano.vaiven + grano.lleva * 3.).sin()) * sopla * segundos;
                true
            } else if let Some(((de_lado, de_alto), _)) = viento(grano.x, grano.y) {
                let ondea = 0.25 * (grano.vaiven + grano.lleva * 2.).sin();
                grano.x += de_lado * grano.veloz * sopla * segundos;
                grano.y += (de_alto + de_lado * ondea * 0.2) * grano.veloz * sopla * segundos;
                true
            } else {
                false
            };
            if !sigue || grano.lleva > grano.dura {
                let vuela = grano.vuela;
                self.granos[n] = self.un_grano(vuela);
            }
        }
    }

    pub fn granos(&self, aire: f32) -> impl Iterator<Item = Punto> + '_ {
        let cuanto = (0.30 + 0.70 * aire).min(1.4);
        self.granos.iter().filter_map(move |grano| {
            let edad = (grano.lleva / grano.dura).clamp(0., 1.);
            let entra = (edad * std::f32::consts::PI).sin();
            let lejos = if grano.vuela { 40. } else { viento(grano.x, grano.y)?.1 };
            // De cerca se ven más grandes; de lejos, solo los que más brillan.
            let mide = if lejos < 26. && grano.brilla > 0.4 { 2. } else { 1. };
            let luz = grano.brilla * entra * cuanto * if grano.vuela { 0.55 } else { 0.50 };
            (luz > 0.02).then_some(Punto { x: grano.x, y: grano.y, mide, luz: luz.min(1.) })
        })
    }

    pub fn estrellas(&self, luces: &Luces) -> impl Iterator<Item = Punto> + '_ {
        let (aro, cuanto) = (luces.aro, luces.estrellas);
        self.estrellas.iter().filter_map(move |una| {
            // El eclipse tapa las que tiene detrás, y junto al horizonte las apaga el aire.
            let tapada = aro.is_some_and(|[x, y, mide]| (una.x - x).hypot(una.y - y) < mide + 0.006);
            let late = 0.72 + 0.28 * (self.lleva * una.late + una.x * 40.).sin();
            let luz = una.brilla * late * cuanto * suave(0., 0.2, una.y);
            (!tapada && luz > 0.02).then_some(Punto { x: una.x, y: una.y, mide: una.mide, luz })
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::duna::escena::{BRASA, NOCHE};

    #[test]
    fn el_mapa_esta_entero_y_el_viento_va_a_la_derecha() {
        assert_eq!(MAPA.len(), CASILLAS.0 * CASILLAS.1 * 3);
        assert!(viento(0., 0.45).is_none(), "arriba hay cielo");
        let ((de_lado, _), lejos) = viento(0., -0.4).unwrap();
        assert!(de_lado > 0. && lejos > 0., "{de_lado} {lejos}");
    }

    #[test]
    fn la_arena_no_se_acaba_ni_se_sale() {
        let mut arena = Arena::nueva();
        for _ in 0..600 {
            arena.pasa(0.04, 1.);
        }
        let cuantos = arena.granos(1.).count();
        assert!(cuantos > 200, "{cuantos}");
        assert!(arena.granos(1.).all(|grano| grano.x.abs() < 1.6 && grano.y < 0.5 && grano.luz <= 1.));
    }

    #[test]
    fn con_mas_aire_se_ve_mas_arena() {
        let arena = Arena::nueva();
        let luz = |aire| arena.granos(aire).map(|grano| grano.luz).sum::<f32>();
        assert!(luz(1.) > luz(0.) * 2.);
    }

    #[test]
    fn el_eclipse_tapa_las_estrellas() {
        let arena = Arena::nueva();
        let dentro = |luces: &Luces| arena.estrellas(luces).filter(|una| (una.x - 0.2).hypot(una.y - 0.215) < 0.19).count();
        assert!(dentro(&NOCHE) > 0 && dentro(&BRASA) == 0);
    }
}
