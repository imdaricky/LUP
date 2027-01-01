// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La firma de Lup: cada sesión es una hebra, y su forma dice en qué está.
//!
//! Trabajando ondula, si te espera se hace un nudo, al acabar queda el cabo cortado. Siempre va
//! con su palabra al lado: la forma sola no basta para nadie que no la conozca.

use std::time::Duration;

use gpui_kit::*;

use crate::efectos::{self, SeMueve};
use crate::idioma::t;
use crate::tema::Tintes;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Estado {
    /// De otro día: no hay nada en marcha.
    #[default]
    Duerme,
    /// Abierta y sin nada pendiente.
    Quieta,
    Trabaja,
    /// Te toca a ti: ha preguntado algo o pide permiso.
    Espera,
    /// Ha acabado y todavía no lo has visto.
    Lista,
    Fallo,
}

impl Estado {
    pub fn palabra(self) -> &'static str {
        match self {
            Estado::Duerme | Estado::Quieta => "",
            Estado::Trabaja => t!("Trabajando"),
            Estado::Espera => t!("Te espera"),
            Estado::Lista => t!("Ha terminado"),
            Estado::Fallo => t!("Ha fallado"),
        }
    }

    /// Las que hay que mirar, para el aviso de arriba.
    pub fn te_llama(self) -> bool {
        matches!(self, Estado::Espera | Estado::Lista | Estado::Fallo)
    }

    pub fn color(self, t: &Tintes) -> Hsla {
        match self {
            Estado::Espera => t.azul_letra(),
            Estado::Fallo => t.grana(),
            Estado::Trabaja | Estado::Lista => t.lana(),
            Estado::Quieta => t.lana_tenue(),
            Estado::Duerme => t.lana_tenue().opacity(0.6),
        }
    }
}

/// El compás de las que trabajan: ondulan todas a la vez. Lleva cuánto va de una onda, de 0 a 1.
#[derive(Default)]
struct Compas(f32);

/// Lo que tarda una onda, en segundos.
const ONDA: f32 = 1.1;

impl SeMueve for Compas {
    fn pasa(&mut self, segundos: f32) -> Duration {
        self.0 = (self.0 + segundos / ONDA).fract();
        Duration::from_millis(90)
    }
}

#[derive(Default)]
struct ElCompas(Option<Entity<Compas>>);

impl Global for ElCompas {}

fn el_compas(cx: &mut App) -> Entity<Compas> {
    if let Some(compas) = &cx.default_global::<ElCompas>().0 {
        return compas.clone();
    }
    let compas = cx.new(|_| Compas::default());
    cx.set_global(ElCompas(Some(compas.clone())));
    compas
}

/// La hebra de un hilo, en pequeño. Si trabaja ondula, y sale encima de lo quieto.
pub fn glifo(estado: Estado, color: Hsla, cx: &App) -> impl IntoElement + use<> {
    let ondula = estado == Estado::Trabaja && !cx.reduce_motion();
    let deja_sitio = move |zona, window: &mut Window, cx: &mut App| {
        if ondula {
            let compas = el_compas(cx);
            efectos::pon(&compas, move |compas, window, _| pinta(estado, color, compas.0, zona, window), window, cx);
        }
    };
    let quieto = move |zona, _, window: &mut Window, _: &mut App| {
        if !ondula {
            pinta(estado, color, 0., zona, window);
        }
    };
    canvas(deja_sitio, quieto).w(px(22.)).h(px(14.)).flex_none()
}

/// La misma sin moverse, para lo que se pinta por delante de todo.
pub fn glifo_quieto(estado: Estado, color: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |zona, _, window, _| pinta(estado, color, 0., zona, window))
        .w(px(22.))
        .h(px(14.))
        .flex_none()
}

const PASOS: u32 = 40;

/// Por dónde pasa la que ondula cuando lleva esa parte de una onda. Los cabos están quietos: está atada por los
/// dos lados.
fn onda(paso: u32, parte: f32) -> (f32, f32) {
    use std::f32::consts::{PI, TAU};
    let x = 1. + paso as f32 * 20. / PASOS as f32;
    let fuerza = (paso as f32 / PASOS as f32 * PI).sin().max(0.).sqrt();
    (x, 7. + 3.9 * fuerza * (x * 0.85 - parte * TAU).sin())
}

fn pinta(estado: Estado, color: Hsla, parte: f32, zona: Bounds<Pixels>, window: &mut Window) {
    let ancho = f32::from(zona.size.width);
    let alto = f32::from(zona.size.height);
    // En una rejilla de 22 × 14, para dibujar con números enteros.
    let en = |x: f32, y: f32| {
        zona.origin + point(px(x * ancho / 22.), px(y * alto / 14.))
    };
    let mut traza = |dibuja: &dyn Fn(&mut PathBuilder)| {
        let mut camino = PathBuilder::stroke(px(1.7 * alto / 14.));
        dibuja(&mut camino);
        if let Ok(camino) = camino.build() {
            window.paint_path(camino, color);
        }
    };
    match estado {
        Estado::Trabaja => traza(&|c| {
            for paso in 0..=PASOS {
                let (x, y) = onda(paso, parte);
                if paso == 0 { c.move_to(en(x, y)) } else { c.line_to(en(x, y)) }
            }
        }),
        Estado::Espera => traza(&|c| {
            c.move_to(en(1., 10.));
            c.cubic_bezier_to(en(14.6, 5.2), en(8., 10.), en(14.6, 9.6));
            c.cubic_bezier_to(en(11., 2.), en(14.6, 3.2), en(13., 2.));
            c.cubic_bezier_to(en(7.4, 5.2), en(9., 2.), en(7.4, 3.2));
            c.cubic_bezier_to(en(21., 10.), en(7.4, 9.6), en(14., 10.));
        }),
        Estado::Lista => {
            traza(&|c| {
                c.move_to(en(1., 7.));
                c.line_to(en(14., 7.));
            });
            // El cabo, abierto como una hebra recién cortada.
            for (fin, dobla) in [(3., 6.2), (7., 7.), (11., 7.8)] {
                traza(&|c| {
                    c.move_to(en(13.6, 7.));
                    c.curve_to(en(19.6, fin), en(17., dobla));
                });
            }
        }
        Estado::Fallo => {
            traza(&|c| {
                c.move_to(en(1., 7.));
                c.curve_to(en(8.6, 3.6), en(6., 7.));
            });
            traza(&|c| {
                c.move_to(en(13.4, 10.4));
                c.curve_to(en(21., 7.), en(16., 7.));
            });
        }
        Estado::Quieta | Estado::Duerme => traza(&|c| {
            c.move_to(en(1., 6.));
            c.curve_to(en(21., 6.), en(11., 10.5));
        }),
    }
}

#[cfg(test)]
mod pruebas {
    use super::{PASOS, onda};

    #[test]
    fn la_hebra_no_se_sale_ni_se_rompe() {
        for parte in (0..24).map(|n| n as f32 / 24.) {
            for paso in 0..=PASOS {
                let (x, y) = onda(paso, parte);
                assert!((1. ..=21.).contains(&x) && (3. ..=11.).contains(&y), "{paso} {parte}: {x} {y}");
            }
        }
    }
}
