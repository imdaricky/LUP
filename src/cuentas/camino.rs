// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El camino de una IA hasta poder usarla: una hebra con un nudo por paso. Lo hecho está encendido y, donde se está
//! trabajando, la hebra vibra y la luz corre por ella.

use std::f32::consts::PI;
use std::time::{Duration, Instant};

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use super::{Paso, Situacion};
use crate::efectos::{Fibra, Trazo, corre_hasta};
use crate::ias::{Entra, Ia};
use crate::idioma::t;
use crate::tema::ConTintes as _;

/// Los pasos de esa IA, hasta el último: ya se puede usar.
pub(super) fn pasos(ia: Ia) -> Vec<&'static str> {
    if ia.ficha().entra == Entra::SinCuenta { vec![t!("Instalar"), t!("Lista")] } else { vec![t!("Instalar"), t!("Entrar"), t!("Lista")] }
}

/// Por dónde va: lo que está hecho, de 0 a 1, y el trozo en el que se trabaja.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Marcha {
    pub hecho: f32,
    pub trabaja: Option<(f32, f32)>,
}

pub(super) fn marcha(ia: Ia, como: Situacion) -> Marcha {
    let instalada = 1. / (pasos(ia).len() - 1) as f32;
    let (hecho, trabaja) = match como {
        Situacion::NoEsta | Situacion::HaFallado(Paso::Instala) => (0., None),
        Situacion::EnMarcha(Paso::Instala) => (0., Some((0., instalada))),
        Situacion::FaltaEntrar | Situacion::NoSeSabe | Situacion::HaFallado(Paso::Entra) => (instalada, None),
        Situacion::EnMarcha(Paso::Entra) => (instalada, Some((instalada, 1.))),
        Situacion::EnMarcha(Paso::PonAlDia) => (1., Some((0., 1.))),
        Situacion::Lista | Situacion::HaFallado(Paso::PonAlDia) => (1., None),
    };
    Marcha { hecho, trabaja }
}

/// Lo que mide de alto, y un nudo.
const ALTO: f32 = 22.;
const NUDO: f32 = 9.;

pub(super) struct Camino {
    ia: Ia,
    como: Situacion,
    desde: Instant,
    /// Ya hay un reloj puesto para volver a pintarlo.
    late: bool,
}

impl Camino {
    pub fn nuevo(ia: Ia, como: Situacion) -> Self {
        Self { ia, como, desde: Instant::now(), late: false }
    }

    pub fn va(&mut self, ia: Ia, como: Situacion, cx: &mut Context<Self>) {
        if (self.ia, self.como) != (ia, como) {
            (self.ia, self.como) = (ia, como);
            cx.notify();
        }
    }

    /// Mientras se trabaja se vuelve a pintar veinticinco veces por segundo, y solo si se está viendo: lo pide al pintarse.
    fn sigue(&mut self, cx: &mut Context<Self>) {
        const CADA: Duration = Duration::from_millis(40);
        if cx.reduce_motion() || std::mem::replace(&mut self.late, true) {
            return;
        }
        cx.spawn(async move |este, cx| {
            cx.background_executor().timer(CADA).await;
            este.update(cx, |este, cx| {
                este.late = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Camino {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (t, Marcha { hecho, trabaja }) = (cx.t(), marcha(self.ia, self.como));
        if trabaja.is_some() {
            self.sigue(cx);
        }
        // Entrando, a quien se espera es a la persona.
        let te_toca = matches!(self.como, Situacion::EnMarcha(Paso::Entra) | Situacion::FaltaEntrar);
        let (luz, corre) = (t.lana(), if te_toca { t.azul() } else { t.lana() });
        let (floja, fondo, quieto) = (t.hebra_fuerte(), t.realce(), cx.reduce_motion());
        let (nombres, lleva) = (pasos(self.ia), self.desde.elapsed().as_secs_f32());
        let cuantos = nombres.len();
        let hebra = div().h(px(ALTO)).with_spring("hecho", corre_hasta(hecho), move |hueco, hecho| {
            let pinta = move |zona: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
                let (izq, ancho) = (f32::from(zona.left()) + NUDO / 2., f32::from(zona.size.width) - NUDO);
                let (y, en) = (f32::from(zona.center().y), |parte: f32| izq + ancho * parte);
                let vibra = |x: f32| {
                    let Some((a, b)) = trabaja.filter(|_| !quieto) else { return 0. };
                    let u = ((x - en(a)) / (en(b) - en(a))).clamp(0., 1.);
                    3.2 * (u * PI).sin() * (x * 0.075 - lleva * 7.).sin()
                };
                let fibra = Fibra::nueva(izq, izq + ancho, 9., |x| y + vibra(x));
                let tira = |a: f32, b: f32, color: Hsla, grueso: &dyn Fn(f32) -> f32, window: &mut Window| {
                    if b - a > 1. {
                        let mut trazo = Trazo::nuevo();
                        trazo.tira(&fibra.trozo(a, b), |punto| grueso(punto.x));
                        trazo.pinta(color, window);
                    }
                };
                tira(izq, izq + ancho, floja, &|_| 1.5, window);
                tira(izq, en(hecho), luz, &|_| 2., window);
                if let Some((a, b)) = trabaja {
                    // La luz entra por un nudo y se va por el otro, con la cola cada vez más fina.
                    const COLA: f32 = 70.;
                    let va = if quieto { 1. } else { (lleva * 0.75).fract() * 1.35 };
                    let punta = (en(a) + (en(b) - en(a)) * va).min(en(b));
                    let sale = (en(a) + (en(b) - en(a)) * va - COLA).max(en(a));
                    tira(sale, punta, corre, &|x| 0.4 + 2.6 * ((x - sale) / COLA).clamp(0., 1.), window);
                }
                for cual in 0..cuantos {
                    let parte = cual as f32 / (cuantos - 1) as f32;
                    let encendido = parte <= hecho + 0.02 && (hecho > 0.02);
                    let centro = point(px(en(parte)), px(y));
                    let toca = te_toca && trabaja.map_or(parte, |(_, b)| b) == parte && (parte - hecho).abs() < 0.02
                        || te_toca && trabaja.is_some_and(|(_, b)| (b - parte).abs() < 0.02);
                    let color = if toca { corre } else if encendido { luz } else { floja };
                    let redondo = |mide: f32| Bounds::centered_at(centro, size(px(mide), px(mide)));
                    window.paint_quad(fill(redondo(NUDO), color).corner_radii(px(NUDO / 2.)));
                    if !encendido && !toca {
                        window.paint_quad(fill(redondo(NUDO - 3.), fondo).corner_radii(px((NUDO - 3.) / 2.)));
                    }
                }
            };
            hueco.child(canvas(|_, _, _| {}, pinta).size_full())
        });
        let ultimo = cuantos - 1;
        let nombre = |(cual, nombre): (usize, &&'static str)| {
            let parte = cual as f32 / ultimo as f32;
            let aqui = parte <= hecho + 0.02 || trabaja.is_some_and(|(_, b)| (b - parte).abs() < 0.02);
            let hueco = div().flex_1().text_color(if aqui { t.lana_media() } else { t.lana_tenue() });
            let hueco = if cual == 0 { hueco } else if cual == ultimo { hueco.text_right() } else { hueco.text_center() };
            hueco.child(*nombre)
        };
        div().v_flex().w_full().child(hebra).child(
            div().flex().text_xs().line_height(rems(1.1)).children(nombres.iter().enumerate().map(nombre)),
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Marcha, Paso, Situacion, marcha, pasos};
    use crate::ias::Ia;

    #[test]
    fn la_luz_llega_hasta_donde_se_ha_llegado() {
        let de = |ia, como| {
            let Marcha { hecho, trabaja } = marcha(ia, como);
            (hecho, trabaja)
        };
        assert_eq!(de(Ia::Claude, Situacion::NoEsta), (0., None));
        assert_eq!(de(Ia::Claude, Situacion::EnMarcha(Paso::Instala)), (0., Some((0., 0.5))));
        assert_eq!(de(Ia::Claude, Situacion::FaltaEntrar), (0.5, None));
        assert_eq!(de(Ia::Claude, Situacion::EnMarcha(Paso::Entra)), (0.5, Some((0.5, 1.))));
        assert_eq!(de(Ia::Claude, Situacion::Lista), (1., None));
        // La que no pide cuenta no tiene ese paso.
        assert_eq!(pasos(Ia::OpenCode), ["Instalar", "Lista"]);
        assert_eq!(de(Ia::OpenCode, Situacion::EnMarcha(Paso::Instala)), (0., Some((0., 1.))));
        // Al ponerla al día ya se estaba al final, y ahí se sigue si falla.
        assert_eq!(de(Ia::Claude, Situacion::HaFallado(Paso::PonAlDia)), (1., None));
    }
}
