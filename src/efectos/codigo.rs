// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El código que se enfoca con la cámara del móvil. Siempre en negro sobre blanco, que es como lo leen todas.

use gpui_kit::*;
use qrcodegen::{QrCode, QrCodeEcc};

/// Lo que tiene que quedar en blanco alrededor para que la cámara sepa dónde empieza.
const ORLA: u32 = 4;

/// Los cuadros negros de cada fila, juntos los que van seguidos: así entre dos no se ve una raya.
#[derive(Debug, Clone, PartialEq)]
pub struct Codigo {
    lado: u32,
    /// En qué fila, desde cuál y cuántos.
    tiras: Vec<(u32, u32, u32)>,
}

impl Codigo {
    /// `None` si no cabe en ninguno.
    pub fn de(texto: &str) -> Option<Self> {
        let codigo = QrCode::encode_text(texto, QrCodeEcc::Medium).ok()?;
        let lado = codigo.size() as u32;
        let negro = |x: u32, y: u32| codigo.get_module(x as i32, y as i32);
        let mut tiras: Vec<(u32, u32, u32)> = vec![];
        for y in 0..lado {
            for x in (0..lado).filter(|x| negro(*x, y)) {
                match tiras.last_mut() {
                    Some((fila, desde, cuantos)) if *fila == y && *desde + *cuantos == x => *cuantos += 1,
                    _ => tiras.push((y, x, 1)),
                }
            }
        }
        Some(Self { lado, tiras })
    }

    /// Un cuadrado que mide eso de lado, con su orla.
    pub fn pinta(&self, mide: Pixels) -> impl IntoElement + use<> {
        let Self { lado, tiras } = self.clone();
        let pinta = move |zona: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
            let escala = window.scale_factor();
            let (cuadro, margen) = reparte(f32::from(zona.size.width) * escala, lado);
            let en = |cuantos: u32| px((margen + cuadro * cuantos as f32) / escala);
            let mide = |cuantos: u32| px(cuadro * cuantos as f32 / escala);
            for (fila, desde, cuantos) in &tiras {
                let sitio = zona.origin + point(en(*desde), en(*fila));
                window.paint_quad(fill(Bounds::new(sitio, size(mide(*cuantos), mide(1))), black()));
            }
        };
        div().flex_none().size(mide).rounded(crate::tema::esquina(8.)).bg(white()).child(canvas(|_, _, _| {}, pinta).size_full())
    }
}

/// Cuánto mide cada cuadro y dónde empieza el primero, en puntos de la pantalla y sin partir ninguno.
fn reparte(mide: f32, lado: u32) -> (f32, f32) {
    let cuadro = (mide / (lado + 2 * ORLA) as f32).floor().max(1.);
    (cuadro, ((mide - cuadro * lado as f32) / 2.).floor())
}

#[cfg(test)]
mod pruebas {
    use super::{Codigo, reparte};

    #[test]
    fn un_enlace_sale_con_sus_tres_esquinas() {
        let codigo = Codigo::de("https://claude.ai/code/session_01ABCdefGHIjklMNOpqrSTUv").unwrap();
        // La raya de arriba de la primera esquina, y la de la segunda, que acaba en el borde.
        let arriba: Vec<_> = codigo.tiras.iter().filter(|(fila, _, _)| *fila == 0).copied().collect();
        assert_eq!(arriba.first(), Some(&(0, 0, 7)));
        assert_eq!(arriba.last(), Some(&(0, codigo.lado - 7, 7)));
        assert!(codigo.tiras.contains(&(codigo.lado - 1, 0, 7)));
        assert_eq!(Codigo::de(&"a".repeat(5_000)), None);
    }

    #[test]
    fn los_cuadros_no_se_parten_y_queda_su_orla() {
        for mide in [164., 205., 246., 328.] {
            let (cuadro, margen) = reparte(mide, 33);
            assert_eq!((cuadro.fract(), margen.fract()), (0., 0.));
            assert!(margen >= 4. * cuadro - 1. && margen + cuadro * 33. <= mide, "{mide}: {cuadro} {margen}");
        }
    }
}
