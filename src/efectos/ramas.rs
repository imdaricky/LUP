// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! Los hilos que salen de quien manda, uno por agente: bajan, se doblan y se vuelven la cresta de una duna que avanza
//! mientras ese trabaja (de «AgentRelay» y «ActivityRibbon»). Al acabar, la duna se aplana y queda una marca.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::*;

use super::cresta::{cresta, rellena, traza};
use super::reloj::{self, SeMueve};
use super::suave;
use crate::hilo::Estado;
use crate::tema::ConTintes as _;

/// Dónde acaba el doblez y empieza la duna, desde la izquierda.
pub const DUNA: f32 = 40.;
/// Lo que se separan los hilos al bajar.
const ENTRE: f32 = 5.;
const PASO: f32 = 4.;
const QUIETA: Duration = Duration::from_secs(5);

/// Uno de los que salen.
#[derive(Clone, Debug, PartialEq)]
pub struct Rama {
    pub id: SharedString,
    pub estado: Estado,
    /// A qué altura va su duna, desde arriba del todo.
    pub base: f32,
}

#[derive(Default)]
pub struct Ramas {
    de: HashMap<SharedString, Una>,
    t: f32,
}

struct Una {
    estado: Estado,
    /// De 0 a 1: cuánto ha salido el hilo, y lo levantada que está la duna.
    sale: f32,
    alza: f32,
    /// El tiempo de su duna: al acabar se queda donde esté.
    t: f32,
    se_ve: bool,
}

fn sigue(estado: Estado) -> bool {
    matches!(estado, Estado::Trabaja | Estado::Espera)
}

impl Ramas {
    /// Los hilos de todos. Se pone llenando la caja: el lobo queda arriba a la izquierda, y cada uno baja a su altura.
    pub fn todas(ramas: &Entity<Self>, cuales: Vec<Rama>, desde: f32, cx: &mut App) -> impl IntoElement + use<> {
        let quieta = cx.reduce_motion();
        ramas.update(cx, |ramas, cx| {
            let mut cambia = false;
            for rama in &cuales {
                let alza = f32::from(sigue(rama.estado));
                let una = ramas.de.entry(rama.id.clone()).or_insert_with(|| {
                    cambia = true;
                    // El que ya había acabado no entra: está.
                    Una { estado: rama.estado, sale: 1. - alza, alza: 0., t: 6.3, se_ve: true }
                });
                cambia |= una.estado != rama.estado;
                (una.estado, una.se_ve) = (rama.estado, true);
                if quieta {
                    (una.sale, una.alza) = (1., alza);
                }
            }
            ramas.de.retain(|_, una| std::mem::take(&mut una.se_ve));
            if cambia && !quieta {
                reloj::mueve(cx);
            }
        });
        let ramas = ramas.clone();
        canvas(
            move |zona, window, cx| {
                reloj::pon(&ramas, move |ramas, window, cx| ramas.pinta(&cuales, desde, zona, window, cx), window, cx);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    fn paso(&mut self, segundos: f32) -> bool {
        self.t += segundos;
        let mut quieta = true;
        for una in self.de.values_mut() {
            let va = sigue(una.estado);
            quieta &= !va;
            una.sale = (una.sale + segundos / 0.9).min(1.);
            quieta &= una.sale >= 1.;
            quieta &= super::acerca(&mut una.alza, f32::from(va), segundos, 0.6);
            if una.estado == Estado::Trabaja {
                una.t += segundos;
            }
        }
        quieta
    }

    fn pinta(&self, cuales: &[Rama], desde: f32, zona: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let t = cx.t();
        let (izq, arriba, der) = (f32::from(zona.left()), f32::from(zona.top()), f32::from(zona.right()));
        let entre = ENTRE.min(26. / cuales.len().max(1) as f32);
        // El último en empezar va detrás: los que bajan más lejos pasan por fuera, y así no se cruzan.
        for (ix, rama) in cuales.iter().enumerate().rev() {
            let Some(una) = self.de.get(&rama.id) else { continue };
            let base = arriba + rama.base;
            let x0 = izq + 8. + (cuales.len() - 1 - ix) as f32 * entre;
            let hasta = der - 14.;
            let color = if una.estado == Estado::Fallo { t.grana() } else { t.azul_letra() };
            let va = sigue(una.estado);
            let brilla = 0.4 + 0.55 * una.alza;
            let duna = la_duna(izq + DUNA, hasta, base, una, 1. + ix as f32);
            let mut camino = tronco(x0, arriba + desde, base, izq + DUNA);
            let doblez = camino.len();
            camino.extend_from_slice(&duna);
            let se_ve = ((camino.len() as f32 * suave(una.sale)) as usize).clamp(2, camino.len());
            if se_ve > doblez + 1 {
                let sombra = linear_gradient(
                    180.,
                    linear_color_stop(color.opacity(0.10 + 0.20 * una.alza), 0.),
                    linear_color_stop(color.opacity(0.), 1.),
                );
                rellena(&camino[doblez..se_ve], base + 3., sombra, window);
            }
            traza(&camino[..se_ve], 1.5, color.opacity(brilla), window);
            if una.sale < 1. {
                continue;
            }
            let fin = camino[camino.len() - 1];
            if va {
                // Lo que se le manda baja por el hilo y recorre su duna.
                let k = (self.t * 0.24 + ix as f32 * 0.37).fract();
                let largo = (camino.len() as f32 * 0.05).max(4.) as usize;
                let de = (k * (camino.len() - largo) as f32) as usize;
                let luz = (k * 9.).min(1.) * ((1. - k) * 7.).min(1.);
                traza(&camino[de..(de + largo).min(camino.len())], 2.2, t.lana().opacity(luz), window);
                let late = 7. + 3. * (self.t * if una.estado == Estado::Espera { 4. } else { 2.4 } + ix as f32).sin();
                punto(fin, late, color.opacity(0.26), window);
                punto(fin, 3.2, t.lana(), window);
            } else if una.alza <= 0.05 {
                let (x, y) = (fin.x + 2., base - 3.);
                let marca = if una.estado == Estado::Fallo {
                    vec![point(x + 1., y - 4.), point(x + 9., y + 4.)]
                } else {
                    vec![point(x, y), point(x + 4., y + 4.), point(x + 11., y - 5.)]
                };
                traza(&marca, 1.6, color, window);
                if una.estado == Estado::Fallo {
                    traza(&[point(x + 9., y - 4.), point(x + 1., y + 4.)], 1.6, color, window);
                }
            }
        }
    }
}

/// De quien manda hasta donde empieza la duna: baja recto y se dobla.
fn tronco(x0: f32, desde: f32, base: f32, hasta: f32) -> Vec<Point<f32>> {
    const DOBLEZ: f32 = 16.;
    let gira = (base - DOBLEZ).max(desde);
    let pasos = ((gira - desde) / PASO).ceil().max(1.) as usize;
    let baja = (0..pasos).map(|paso| point(x0, desde + (gira - desde) * paso as f32 / pasos as f32));
    let dobla = (0..=6).map(|paso| {
        let k = paso as f32 / 6.;
        point(x0 + DOBLEZ * k * k, gira + (base - gira) * (1. - (1. - k) * (1. - k)))
    });
    let mut puntos: Vec<Point<f32>> = baja.chain(dobla).collect();
    puntos.push(point(hasta, base));
    puntos
}

/// Su duna. La de quien ha acabado se va quedando llana hacia el final.
fn la_duna(de: f32, a: f32, base: f32, una: &Una, cual: f32) -> Vec<Point<f32>> {
    let pasos = ((a - de) / PASO).ceil().max(1.) as usize;
    (0..=pasos)
        .map(|paso| {
            let x = (de + paso as f32 * PASO).min(a);
            let parte = (x - de) / (a - de).max(1.);
            let quieta = (1. - parte * 1.45).max(0.) * 0.62;
            let alto = 44. * (quieta + (1. - quieta) * una.alza);
            point(x, base - alto * cresta(x - de, una.t, cual) * suave((x - de) / 46.))
        })
        .collect()
}

fn punto(donde: Point<f32>, radio: f32, color: Hsla, window: &mut Window) {
    let caja = Bounds::new(point(px(donde.x - radio), px(donde.y - radio)), size(px(radio * 2.), px(radio * 2.)));
    window.paint_quad(fill(caja, color).corner_radii(px(radio)));
}

impl SeMueve for Ramas {
    fn pasa(&mut self, segundos: f32) -> Duration {
        let entran = self.de.values().any(|una| una.sale < 1.);
        match self.paso(segundos) {
            true => QUIETA,
            _ if entran => Duration::from_millis(16),
            _ => Duration::from_millis(41),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Estado, Ramas, Una, la_duna, tronco};

    fn una(estado: Estado) -> Una {
        Una { estado, sale: 0., alza: 0., t: 6.3, se_ve: true }
    }

    #[test]
    fn el_hilo_baja_se_dobla_y_llega_a_la_duna_sin_saltos() {
        let camino = tronco(10., 50., 200., 40.);
        assert_eq!((camino[0].x, camino[0].y), (10., 50.));
        let fin = camino[camino.len() - 1];
        assert_eq!((fin.x, fin.y), (40., 200.));
        assert!(camino.windows(2).all(|dos| dos[1].y >= dos[0].y && dos[1].x >= dos[0].x));
        // Uno que va justo debajo tampoco se vuelve hacia arriba.
        assert!(tronco(10., 50., 55., 40.).windows(2).all(|dos| dos[1].y >= dos[0].y));
    }

    #[test]
    fn trabajando_se_mueve_y_al_acabar_se_para() {
        let mut ramas = Ramas::default();
        ramas.de.insert("a".into(), una(Estado::Trabaja));
        assert!(!(0..200).map(|_| ramas.paso(0.041)).last().unwrap());
        let ella = ramas.de.get_mut("a").unwrap();
        assert_eq!((ella.sale, ella.alza), (1., 1.));
        ella.estado = Estado::Lista;
        let t = ella.t;
        assert!((0..200).map(|_| ramas.paso(0.041)).last().unwrap());
        assert_eq!((ramas.de["a"].alza, ramas.de["a"].t), (0., t));
    }

    #[test]
    fn la_duna_de_quien_ha_acabado_acaba_llana() {
        let puntos = la_duna(40., 300., 100., &una(Estado::Lista), 1.);
        assert!(puntos.iter().any(|punto| punto.y < 96.));
        assert!(puntos.iter().filter(|punto| punto.x > 230.).all(|punto| punto.y == 100.));
    }
}
