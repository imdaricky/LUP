// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! La cresta de una duna que avanza: dice que alguien está trabajando (de «ActivityRibbon» y «AgentRelay»). Es el
//! borde de arriba de cada panel cuando hay varios, y lo que va haciendo cada agente.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::*;

use super::reloj::{self, SeMueve};
use super::suave;
use crate::tema::ConTintes as _;

/// Lo que sube la más alta por encima de su base.
pub const ALTO: f32 = 20.;
/// Lo que ocupa el borde de un panel: la cresta y su base.
pub const BORDE: f32 = 22.;
const QUIETA: Duration = Duration::from_secs(5);

/// Un número de 0 a 1 que parece al azar, y para el mismo número es siempre el mismo.
fn azar(n: f32) -> f32 {
    let mut x = (n.floor() as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    (x & 0xFFFF) as f32 / 65_535.
}

/// Una duna: sube despacio y cae deprisa.
fn duna(parte: f32, cima: f32) -> f32 {
    suave(if parte < cima { parte / cima } else { (1. - parte) / (1. - cima) })
}

/// Lo alta que está a esa distancia, de 0 a poco más de 1. `cual` las hace distintas.
pub fn cresta(x: f32, t: f32, cual: f32) -> f32 {
    let (v, w) = (x / 74. + t * 0.13 + cual * 31.7, x / 31. + t * 0.31 + cual * 5.);
    let (i, j) = (v.floor(), w.floor());
    let grande = (0.25 + 0.75 * azar(i + (cual * 9.).floor())) * duna(v - i, 0.68);
    grande + 0.2 * azar(j + 40.) * duna(w - j, 0.66)
}

/// La cresta entre dos sitios, punto a punto, de izquierda a derecha. En los cabos baja a la base.
pub fn filo(de: f32, a: f32, base: f32, alto: f32, t: f32, cual: f32) -> Vec<Point<f32>> {
    const PASO: f32 = 5.;
    let ancho = (a - de).max(1.);
    let pasos = (ancho / PASO).ceil() as usize;
    (0..=pasos)
        .map(|paso| {
            let x = (de + paso as f32 * PASO).min(a);
            let cabos = suave((x - de) / 60.) * suave((a - x) / 60.);
            point(x, base - alto * cresta((x - de) * 0.62, t, cual) * cabos)
        })
        .collect()
}

/// Una línea por esos puntos.
pub fn traza(puntos: &[Point<f32>], grueso: f32, color: Hsla, window: &mut Window) {
    let mut camino = PathBuilder::stroke(px(grueso));
    for (ix, punto) in puntos.iter().enumerate() {
        let punto = point(px(punto.x), px(punto.y));
        if ix == 0 { camino.move_to(punto) } else { camino.line_to(punto) }
    }
    if let Ok(camino) = camino.build() {
        window.paint_path(camino, color);
    }
}

/// Lo que queda entre esos puntos y una altura.
pub fn rellena(puntos: &[Point<f32>], hasta: f32, color: impl Into<Background>, window: &mut Window) {
    let (Some(primero), Some(ultimo)) = (puntos.first(), puntos.last()) else { return };
    let mut camino = PathBuilder::fill();
    camino.move_to(point(px(primero.x), px(hasta)));
    for punto in puntos {
        camino.line_to(point(px(punto.x), px(punto.y)));
    }
    camino.line_to(point(px(ultimo.x), px(hasta)));
    camino.close();
    if let Ok(camino) = camino.build() {
        window.paint_path(camino, color);
    }
}

/// Las de los paneles que hay a la vista.
#[derive(Default)]
pub struct Crestas {
    t: f32,
    de: HashMap<u64, Una>,
}

#[derive(Clone, Copy)]
struct Una {
    trabaja: bool,
    activo: bool,
    /// De 0 a 1: lo levantada que está, y lo encendida.
    alza: f32,
    brilla: f32,
    /// Se ha puesto en la última pasada.
    se_ve: bool,
}

impl Crestas {
    /// El borde de arriba de un panel. El panel empieza justo debajo, con ese mismo fondo.
    pub fn borde(
        crestas: &Entity<Self>,
        id: u64,
        trabaja: bool,
        activo: bool,
        fondo: Hsla,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let quieta = cx.reduce_motion();
        crestas.update(cx, |crestas, cx| {
            let nueva = Una { trabaja, activo, alza: 0., brilla: f32::from(activo), se_ve: true };
            let una = crestas.de.entry(id).or_insert(nueva);
            una.se_ve = true;
            let cambia = una.trabaja != trabaja || una.activo != activo;
            (una.trabaja, una.activo) = (trabaja, activo);
            if quieta {
                (una.alza, una.brilla) = (f32::from(trabaja), f32::from(activo));
            } else if cambia || una.alza != f32::from(trabaja) {
                reloj::mueve(cx);
            }
        });
        let crestas = crestas.clone();
        canvas(
            move |zona, window, cx| {
                reloj::pon(&crestas, move |crestas, window, cx| crestas.pinta(id, zona, fondo, window, cx), window, cx);
            },
            |_, _, _, _| {},
        )
        .flex_none()
        .w_full()
        .h(px(BORDE))
    }

    /// Se va a colocar otra vez la mesa: las que no vuelvan a ponerse ya no se ven.
    pub fn empieza(&mut self) {
        self.de.retain(|_, una| std::mem::take(&mut una.se_ve));
    }

    fn paso(&mut self, segundos: f32) -> bool {
        let trabaja = self.de.values().any(|una| una.trabaja);
        if trabaja {
            self.t += segundos * 0.8;
        }
        let mut quieta = !trabaja;
        for una in self.de.values_mut() {
            quieta &= super::acerca(&mut una.alza, f32::from(una.trabaja), segundos, 0.45);
            quieta &= super::acerca(&mut una.brilla, f32::from(una.activo), segundos, 0.12);
        }
        quieta
    }

    fn pinta(&mut self, id: u64, zona: Bounds<Pixels>, fondo: Hsla, window: &mut Window, cx: &mut Context<Self>) {
        let Some(una) = self.de.get(&id).copied() else { return };
        let t = cx.t();
        let (de, a, base) = (f32::from(zona.left()), f32::from(zona.right()), f32::from(zona.bottom()));
        let apagada = t.lana_media().opacity(0.34);
        if una.alza <= 0.01 {
            let raya = Bounds::new(point(zona.left(), zona.bottom() - px(1.)), size(zona.size.width, px(1.)));
            window.paint_quad(fill(raya, apagada));
            return window.paint_quad(fill(raya, t.azul_letra().opacity(una.brilla)));
        }
        let puntos = filo(de, a, base - 1., ALTO * una.alza, self.t, 1. + (id % 17) as f32);
        rellena(&puntos, base, fondo, window);
        traza(&puntos, 1.2, apagada.opacity(1. - una.brilla), window);
        traza(&puntos, 1.5, t.azul_letra().opacity(una.brilla), window);
    }
}

impl SeMueve for Crestas {
    fn pasa(&mut self, segundos: f32) -> Duration {
        if self.paso(segundos) { QUIETA } else { Duration::from_millis(41) }
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Crestas, Una, cresta, filo};

    #[test]
    fn la_cresta_no_da_saltos_ni_se_sale() {
        for cual in [1., 2., 7.] {
            let altos: Vec<f32> = (0..2_000).map(|x| cresta(x as f32, 3.2, cual)).collect();
            assert!(altos.iter().all(|alto| (0. ..=1.2).contains(alto)));
            assert!(altos.iter().copied().fold(0., f32::max) > 0.5);
            let salto = altos.windows(2).map(|dos| (dos[1] - dos[0]).abs()).fold(0., f32::max);
            assert!(salto < 0.1, "{salto}");
        }
    }

    #[test]
    fn el_filo_llega_de_punta_a_punta_y_acaba_en_su_base() {
        let puntos = filo(10., 412., 50., 20., 1., 1.);
        let (primero, ultimo) = (puntos[0], puntos[puntos.len() - 1]);
        assert_eq!((primero.x, primero.y, ultimo.x, ultimo.y), (10., 50., 412., 50.));
        assert!(puntos.iter().all(|punto| punto.y <= 50.));
    }

    #[test]
    fn se_aplana_al_acabar_y_se_para() {
        let mut crestas = Crestas::default();
        crestas.de.insert(1, Una { trabaja: true, activo: true, alza: 0., brilla: 1., se_ve: true });
        assert!(!(0..100).map(|_| crestas.paso(0.041)).last().unwrap());
        assert_eq!(crestas.de[&1].alza, 1.);
        crestas.de.get_mut(&1).unwrap().trabaja = false;
        assert!((0..100).map(|_| crestas.paso(0.041)).last().unwrap());
        assert_eq!(crestas.de[&1].alza, 0.);
    }
}
