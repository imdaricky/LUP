// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! La regla de la izquierda: una marca por renglón, pegada al borde de la ventana, que se alarga al acercarle el
//! ratón (de «LineSidebar»).

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::*;

use super::reloj::{self, SeMueve};
use super::suave;
use crate::hilo::Estado;
use crate::tema::ConTintes as _;

/// Hasta dónde se nota el ratón, arriba y abajo.
const ALCANCE: f32 = 96.;
/// Lo que mide una marca quieta, y la pequeña que va entre dos.
const LARGA: f32 = 30.;
const CORTA: f32 = 11.;
/// Si no pasa nada, no hay prisa.
const QUIETA: Duration = Duration::from_secs(5);

/// Cómo es la marca de un renglón cuando no está cerca el ratón.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marca {
    /// De 0 a 1: 1 es la de lo que se tiene delante.
    pub sale: f32,
    pub estado: Estado,
}

#[derive(Default)]
pub struct Regla {
    raton: Option<f32>,
    marcas: HashMap<u64, Puesta>,
    /// Los segundos que lleva en marcha.
    t: f32,
}

struct Puesta {
    marca: Marca,
    /// A qué altura de la ventana está.
    y: f32,
    /// Cuánto ha salido.
    va: f32,
    /// Se ha puesto en la última pasada.
    se_ve: bool,
}

/// Cuánto se nota el ratón a esa distancia.
fn cerca(lejos: f32) -> f32 {
    suave(1. - lejos / ALCANCE)
}

impl Regla {
    /// La marca de un renglón. Se pone dentro de él, que tiene que empezar en el borde de la ventana.
    pub fn marca(regla: &Entity<Self>, id: u64, marca: Marca, cx: &mut App) -> impl IntoElement + use<> {
        let quieta = cx.reduce_motion();
        regla.update(cx, |regla, cx| {
            let nueva = !regla.marcas.contains_key(&id);
            let puesta = regla.marcas.entry(id).or_insert(Puesta { marca, y: -1e6, va: marca.sale, se_ve: true });
            puesta.se_ve = true;
            if puesta.marca != marca || nueva {
                puesta.marca = marca;
                reloj::mueve(cx);
            }
            if quieta {
                puesta.va = marca.sale;
            }
        });
        let regla = regla.clone();
        canvas(
            move |zona, window, cx| {
                reloj::pon(&regla, move |regla, window, cx| regla.pinta(id, zona, window, cx), window, cx);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .left_0()
        .top_0()
        .h_full()
        .w(px(56.))
    }

    /// Por dónde va el ratón, si está encima.
    pub fn raton(&mut self, y: Option<f32>, cx: &mut Context<Self>) {
        if self.raton != y && !cx.reduce_motion() {
            self.raton = y;
            reloj::mueve(cx);
        }
    }

    fn paso(&mut self, segundos: f32) -> bool {
        self.t += segundos;
        let raton = self.raton;
        let mut quieta = true;
        for puesta in self.marcas.values_mut() {
            let fin = raton.map_or(0., |raton| cerca((raton - puesta.y).abs())).max(puesta.marca.sale);
            quieta &= super::acerca(&mut puesta.va, fin, segundos, 0.09);
            quieta &= !matches!(puesta.marca.estado, Estado::Trabaja | Estado::Espera);
        }
        quieta
    }

    fn pinta(&mut self, id: u64, zona: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let t = cx.t();
        let Some(puesta) = self.marcas.get_mut(&id) else { return };
        puesta.y = f32::from(zona.center().y);
        let (va, estado, y) = (puesta.va, puesta.marca.estado, zona.center().y);
        let apagada = t.lana_media().opacity(0.34);
        let viva = match estado {
            Estado::Fallo => t.grana(),
            _ => t.azul_letra(),
        };
        // Lo que te espera respira: se ve sin buscarlo.
        let late = if estado == Estado::Espera { 0.72 + 0.28 * (self.t * 2.6).sin() } else { 1. };
        let sale = if matches!(estado, Estado::Espera | Estado::Fallo | Estado::Lista) { va.max(0.8) } else { va };
        let raya = |y: Pixels, ancho: f32, color: Hsla, window: &mut Window| {
            window.paint_quad(fill(Bounds::new(point(zona.left(), y), size(px(ancho), px(1.))), color));
        };
        let larga = LARGA * (0.6 + sale * 0.75);
        raya(y, larga, mezcla(apagada, viva, sale).opacity(late), window);
        raya(zona.bottom() - px(0.5), CORTA * (0.7 + va * 0.9), t.lana_media().opacity(0.18), window);
        if estado == Estado::Trabaja && !cx.reduce_motion() {
            // Una luz la recorre, del borde hacia fuera.
            let k = (self.t * 0.8).fract();
            let (de, mide) = (k * (larga + 14.) - 14., 14f32);
            let (x0, x1) = (de.max(0.), (de + mide).min(larga));
            if x1 > x0 {
                let caja = Bounds::new(point(zona.left() + px(x0), y - px(0.5)), size(px(x1 - x0), px(2.)));
                window.paint_quad(fill(caja, t.lana()));
            }
        }
    }

    /// Se va a colocar otra vez la lista: las que no vuelvan a ponerse ya no están.
    pub fn empieza(&mut self) {
        self.marcas.retain(|_, puesta| std::mem::take(&mut puesta.se_ve));
    }
}

/// De un color a otro, y de lo que tapa uno a lo que tapa el otro.
fn mezcla(de: Hsla, a: Hsla, cuanto: f32) -> Hsla {
    let (x, y, k) = (Rgba::from(de), Rgba::from(a), cuanto.clamp(0., 1.));
    let va = |x: f32, y: f32| x + (y - x) * k;
    Rgba { r: va(x.r, y.r), g: va(x.g, y.g), b: va(x.b, y.b), a: va(x.a, y.a) }.into()
}

impl SeMueve for Regla {
    fn pasa(&mut self, segundos: f32) -> Duration {
        let trabaja = self.marcas.values().any(|puesta| puesta.marca.estado == Estado::Trabaja);
        match self.paso(segundos) {
            true => QUIETA,
            _ if self.raton.is_some() => Duration::from_millis(16),
            _ if trabaja => Duration::from_millis(33),
            _ => Duration::from_millis(41),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Estado, Marca, Puesta, Regla};

    fn con(marca: Marca) -> Regla {
        let mut regla = Regla::default();
        for (id, y) in [(1, 100.), (2, 142.), (3, 400.)] {
            regla.marcas.insert(id, Puesta { marca, y, va: marca.sale, se_ve: true });
        }
        regla
    }

    fn pasan(regla: &mut Regla, segundos: f32) -> bool {
        (0..(segundos / 0.016) as usize).map(|_| regla.paso(0.016)).last().unwrap()
    }

    #[test]
    fn salen_las_que_estan_cerca_del_raton_y_luego_se_paran() {
        let mut regla = con(Marca { sale: 0., estado: Estado::Quieta });
        regla.raton = Some(100.);
        assert!(pasan(&mut regla, 1.5));
        let va = |regla: &Regla, id| regla.marcas[&id].va;
        assert!(va(&regla, 1) > 0.99 && va(&regla, 3) == 0.);
        assert!((0.3..0.9).contains(&va(&regla, 2)), "{}", va(&regla, 2));
        regla.raton = None;
        assert!(pasan(&mut regla, 1.5));
        assert_eq!(va(&regla, 1), 0.);
    }

    #[test]
    fn la_de_lo_que_se_tiene_delante_no_se_esconde() {
        let mut regla = con(Marca { sale: 1., estado: Estado::Quieta });
        assert!(pasan(&mut regla, 1.));
        assert_eq!(regla.marcas[&3].va, 1.);
    }

    #[test]
    fn la_que_no_se_vuelve_a_poner_se_olvida() {
        let mut regla = con(Marca { sale: 0., estado: Estado::Trabaja });
        regla.empieza();
        regla.marcas.get_mut(&2).unwrap().se_ve = true;
        regla.empieza();
        assert_eq!(regla.marcas.keys().collect::<Vec<_>>(), [&2]);
    }

    #[test]
    fn mientras_alguien_trabaja_o_espera_no_para() {
        for estado in [Estado::Trabaja, Estado::Espera] {
            assert!(!pasan(&mut con(Marca { sale: 0., estado }), 2.), "{estado:?}");
        }
    }
}
