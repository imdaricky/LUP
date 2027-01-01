// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El lobo: de perfil, con el ojo a media asta y media sonrisa.
//!
//! Sobre blanco es el mismo dibujo, en negro. Salen de `recursos/marca/dibuja.mjs`.

use std::sync::Arc;

use gpui_kit::*;

use crate::tema::ConTintes as _;

#[derive(Clone, Copy, PartialEq)]
pub enum Cara {
    /// Con el párpado a media asta.
    Tranquila,
    /// Con el ojo abierto: se ha enterado de algo.
    Atenta,
}

/// Por debajo de esto va el dibujo sencillo: menos mechones, sin ceja y con el ojo más grande.
const PEQUENO: f32 = 36.;

/// Qué parte del dibujo se ve cuando se asoma por detrás de algo: con la barbilla apoyada en el borde,
/// que deja ver la sonrisa, o con ella fuera.
pub const HASTA_LA_SONRISA: f32 = 0.625;
pub const HASTA_LA_BARBILLA: f32 = 0.71;

/// Mira a la derecha, como en el icono.
pub fn lobo(lado: f32, cara: Cara, cx: &App) -> Img {
    pinta(lado, dibujo(lado, cara, cx))
}

/// El de asomarse: mira a la izquierda y no tiene ceja ni ojo, que se dibujan aparte porque se mueven. Lleva un borde
/// del color del fondo, para que lo que pase por detrás de él no se le pegue.
pub fn asomado(oscuro: bool, lado: f32) -> Arc<Image> {
    let dibujo = if oscuro {
        include_str!("../recursos/marca/noche-asomado.svg")
    } else {
        include_str!("../recursos/marca/dia-asomado.svg")
    };
    al_doble(lado, &del_reves(dibujo))
}

fn dibujo(lado: f32, cara: Cara, cx: &App) -> &'static str {
    match (cx.t().oscuro, lado < PEQUENO, cara) {
        (true, true, Cara::Tranquila) => include_str!("../recursos/marca/noche-pequeno.svg"),
        (true, true, Cara::Atenta) => include_str!("../recursos/marca/noche-pequeno-atento.svg"),
        (false, true, Cara::Tranquila) => include_str!("../recursos/marca/dia-pequeno.svg"),
        (false, true, Cara::Atenta) => include_str!("../recursos/marca/dia-pequeno-atento.svg"),
        (true, false, Cara::Tranquila) => include_str!("../recursos/marca/noche.svg"),
        (true, false, Cara::Atenta) => include_str!("../recursos/marca/noche-atento.svg"),
        (false, false, Cara::Tranquila) => include_str!("../recursos/marca/dia.svg"),
        (false, false, Cara::Atenta) => include_str!("../recursos/marca/dia-atento.svg"),
    }
}

fn del_reves(dibujo: &str) -> String {
    dibujo
        .replacen(">\n", ">\n<g transform=\"translate(64 0) scale(-1 1)\">\n", 1)
        .replacen("</svg>", "</g>\n</svg>", 1)
}

fn pinta(lado: f32, dibujo: &str) -> Img {
    img(al_doble(lado, dibujo)).size(px(lado)).flex_none()
}

/// Al doble de grande, para encogerlo al pintar: así los bordes salen finos.
fn al_doble(lado: f32, dibujo: &str) -> Arc<Image> {
    let doble = lado * 2.;
    let dibujo = dibujo.replacen("<svg ", &format!("<svg width=\"{doble}\" height=\"{doble}\" "), 1);
    Arc::new(Image::from_bytes(ImageFormat::Svg, dibujo.into_bytes()))
}

#[cfg(test)]
mod pruebas {
    use super::{asomado, del_reves};

    #[test]
    fn del_reves_queda_un_dibujo_bien_cerrado() {
        let sale = del_reves(include_str!("../recursos/marca/noche.svg"));
        let (abre, cierra) = (sale.find("<g ").unwrap(), sale.rfind("</g>").unwrap());
        assert!(sale.starts_with("<svg ") && sale.trim_end().ends_with("</g>\n</svg>"));
        assert!(abre < sale.find("<path").unwrap() && cierra > sale.rfind("<path").unwrap());
        assert_eq!(sale.matches("<g ").count(), 1);
    }

    #[test]
    fn el_de_asomarse_no_tiene_ojo_y_lleva_el_borde_por_detras() {
        for (oscuro, fondo) in [(true, "#000"), (false, "#fff")] {
            let imagen = asomado(oscuro, 60.);
            let dibujo = std::str::from_utf8(imagen.bytes()).unwrap();
            assert!(!dibujo.contains("#2B66FF") && dibujo.trim_end().ends_with("</g>\n</svg>"));
            // El borde, y encima la cabeza, la oreja por dentro, la nariz y la boca.
            let primero = dibujo.lines().find(|linea| linea.contains("<path")).unwrap();
            assert!(primero.contains(&format!("stroke=\"{fondo}\"")));
            assert_eq!(dibujo.matches("<path").count(), 5);
        }
    }
}
