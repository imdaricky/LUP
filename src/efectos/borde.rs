// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! Luz en el borde de una caja: donde está el ratón (de «BorderGlow») o dando una vuelta (de
//! «StarBorder»).

use std::f32::consts::{FRAC_PI_2, PI};
use std::time::Instant;

use gpui_kit::*;

use super::suave;

/// Lo que tarda la luz en dar la vuelta, en segundos, y cuánto borde ocupa.
const TARDA: f32 = 1.7;
const COLA: f32 = 0.34;
/// Hasta dónde llega la luz del ratón.
const ALCANCE: f32 = 150.;

/// El borde de una caja redondeada en puntos seguidos, en el sentido del reloj y cerrado. Cada uno
/// lleva lo andado hasta él, de 0 a 1.
fn contorno(zona: Bounds<f32>, radio: f32) -> Vec<(Point<f32>, f32)> {
    let (izq, arriba) = (zona.origin.x, zona.origin.y);
    let (der, abajo) = (izq + zona.size.width, arriba + zona.size.height);
    let r = radio.min(zona.size.width / 2.).min(zona.size.height / 2.).max(0.);
    let mut puntos: Vec<Point<f32>> = vec![];
    let mut lado = |de: Point<f32>, a: Point<f32>, gira: f32| {
        let largo = (a.x - de.x).hypot(a.y - de.y);
        let trozos = (largo / 7.).ceil().max(1.) as usize;
        puntos.extend((0..trozos).map(|ix| {
            let parte = ix as f32 / trozos as f32;
            point(de.x + (a.x - de.x) * parte, de.y + (a.y - de.y) * parte)
        }));
        // La esquina que hay al final: su centro está a un radio, hacia dentro.
        let centro = point(a.x - r * gira.cos(), a.y - r * gira.sin());
        let trozos = (r * FRAC_PI_2 / 3.).ceil().max(1.) as usize;
        puntos.extend((0..trozos).map(|ix| {
            let angulo = gira + FRAC_PI_2 * ix as f32 / trozos as f32;
            point(centro.x + r * angulo.cos(), centro.y + r * angulo.sin())
        }));
    };
    lado(point(izq + r, arriba), point(der - r, arriba), -FRAC_PI_2);
    lado(point(der, arriba + r), point(der, abajo - r), 0.);
    lado(point(der - r, abajo), point(izq + r, abajo), FRAC_PI_2);
    lado(point(izq, abajo - r), point(izq, arriba + r), PI);
    puntos.push(puntos[0]);

    let mut andado = 0.;
    let mut con_andado = vec![(puntos[0], 0.)];
    con_andado.extend(puntos.windows(2).map(|par| {
        andado += (par[1].x - par[0].x).hypot(par[1].y - par[0].y);
        (par[1], andado)
    }));
    let total = andado.max(1.);
    con_andado.iter_mut().for_each(|(_, andado)| *andado /= total);
    con_andado
}

/// Pinta el borde con más o menos luz en cada sitio. `luz` recibe el sitio y lo andado hasta él.
fn alumbra(
    zona: Bounds<Pixels>,
    radio: f32,
    grosor: f32,
    color: Hsla,
    luz: impl Fn(Point<f32>, f32) -> f32,
    window: &mut Window,
) {
    // Justo encima del borde de la caja, que Windows pinta en píxeles enteros.
    let escala = window.scale_factor();
    let encaja = |valor: Pixels| (f32::from(valor) * escala).round() / escala;
    let (izq, arriba) = (encaja(zona.left()), encaja(zona.top()));
    let (ancho, alto) = (encaja(zona.right()) - izq, encaja(zona.bottom()) - arriba);
    let medio = grosor / 2.;
    let puntos = contorno(
        Bounds { origin: point(izq + medio, arriba + medio), size: size(ancho - grosor, alto - grosor) },
        radio - medio,
    );
    // En escalones: los trozos seguidos que tienen la misma luz van en un solo trazo.
    const ESCALONES: f32 = 32.;
    let escalon = |ix: usize| {
        let ((a, antes), (b, despues)) = (puntos[ix], puntos[ix + 1]);
        let en = point((a.x + b.x) / 2., (a.y + b.y) / 2.);
        (luz(en, (antes + despues) / 2.).clamp(0., 1.) * ESCALONES).round()
    };
    let escalones: Vec<f32> = (0..puntos.len() - 1).map(escalon).collect();
    let mut desde = 0;
    while desde < escalones.len() {
        let este = escalones[desde];
        let hasta = escalones[desde..].iter().position(|otro| *otro != este).map_or(escalones.len(), |n| desde + n);
        if este > 0. {
            let mut camino = PathBuilder::stroke(px(grosor));
            camino.move_to(puntos[desde].0.map(px));
            puntos[desde + 1..=hasta].iter().for_each(|(punto, _)| camino.line_to(punto.map(px)));
            if let Ok(camino) = camino.build() {
                window.paint_path(camino, color.opacity(este / ESCALONES));
            }
        }
        desde = hasta;
    }
}

/// El borde de una caja, encendido cerca de donde está el ratón. `cuanto` va de 0 a 1.
pub(super) fn junto_al_raton(
    zona: Bounds<Pixels>,
    donde: Point<f32>,
    cuanto: f32,
    radio: f32,
    color: Hsla,
    window: &mut Window,
) {
    if cuanto > 0. {
        let luz = |en: Point<f32>, _| {
            let lejos = (en.x - donde.x).hypot(en.y - donde.y) / ALCANCE;
            cuanto * (-lejos * lejos * 2.).exp()
        };
        alumbra(zona, radio, 1., color, luz, window);
    }
}

/// Cuánta luz hay en un sitio cuando la cabeza ha andado `cabeza` vueltas: la cola se apaga por
/// detrás, y por donde aún no ha pasado no hay nada.
fn de_la_cola(en: f32, cabeza: f32) -> f32 {
    let detras = (cabeza - en).rem_euclid(1.);
    if detras > cabeza { 0. } else { (1. - detras / COLA).max(0.).powi(2) }
}

/// Una luz que da la vuelta al borde de algo que acaba de llegar, y se apaga.
pub fn vuelta(
    desde: Option<Instant>,
    radio: f32,
    color: Hsla,
    window: &mut Window,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let lleva = desde?.elapsed().as_secs_f32() / TARDA;
    if lleva >= 1. || cx.reduce_motion() {
        return None;
    }
    window.request_animation_frame();
    let cabeza = suave(lleva) * (1. + COLA);
    let fuerza = 1. - suave((lleva - 0.7) / 0.3);
    let pinta = move |zona, _, window: &mut Window, _: &mut App| {
        alumbra(zona, radio, 2., color, |_, en| fuerza * de_la_cola(en, cabeza), window);
    };
    Some(canvas(|_, _, _| {}, pinta).absolute().inset_0())
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, point, size};

    use super::{contorno, de_la_cola};

    #[test]
    fn el_contorno_da_la_vuelta_entera_sin_saltos_ni_salirse() {
        let puntos = contorno(Bounds { origin: point(10., 20.), size: size(300., 90.) }, 11.);
        assert_eq!((puntos[0].0, puntos[0].1), (puntos[puntos.len() - 1].0, 0.));
        assert!((puntos[puntos.len() - 1].1 - 1.).abs() < 1e-5);
        for par in puntos.windows(2) {
            let ((a, antes), (b, despues)) = (par[0], par[1]);
            assert!((a.x - b.x).hypot(a.y - b.y) < 8., "{a:?} {b:?}");
            assert!(despues >= antes);
        }
        let fuera = |v: f32, desde: f32, hasta: f32| v < desde - 0.01 || v > hasta + 0.01;
        assert!(!puntos.iter().any(|(p, _)| fuera(p.x, 10., 310.) || fuera(p.y, 20., 110.)));
        // Las esquinas van redondeadas: nadie llega al pico.
        assert!(puntos.iter().all(|(p, _)| (p.x - 10.).hypot(p.y - 20.) > 4.));
    }

    #[test]
    fn la_luz_solo_esta_por_donde_ya_ha_pasado() {
        assert_eq!(de_la_cola(0.9, 0.1), 0.);
        assert!(de_la_cola(0.09, 0.1) > 0.8);
        assert_eq!(de_la_cola(0.1, 0.8), 0.);
        // En la segunda vuelta, la cola sí cruza el principio.
        assert!(de_la_cola(0.95, 1.05) > 0.4);
    }
}
