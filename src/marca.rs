// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El lobo: mira de frente, con un solo ojo encendido, del color de la luz que haya.

use std::sync::Arc;

use gpui_kit::*;

use crate::tema::{ConTintes as _, Tintes};

#[derive(Clone, Copy, PartialEq)]
pub enum Cara {
    /// A lo suyo.
    Tranquila,
    /// Con el ojo bien abierto: se ha enterado de algo.
    Atenta,
}

pub fn lobo(lado: f32, cara: Cara, cx: &App) -> Img {
    img(al_doble(lado, &de_frente(&cx.t(), cara))).size(px(lado)).flex_none()
}

const DE_FRENTE: &str = include_str!("../recursos/marca/de-frente.svg");
/// La línea en la que empieza el ojo.
const EL_OJO: &str = "  <path d=\"M88 ";

fn de_frente(t: &Tintes, cara: Cara) -> String {
    let dibujo = match cara {
        Cara::Tranquila => DE_FRENTE.to_string(),
        // Crece desde la ceja, que es de donde cuelga.
        Cara::Atenta => DE_FRENTE.replacen(EL_OJO, "  <path transform=\"translate(-14.85 -20.06) scale(1.15)\" d=\"M88 ", 1),
    };
    dibujo.replace("#fff", &color(t.lana)).replace("#2B66FF", &color(t.azul_letra))
}

fn color(color: u32) -> String {
    format!("#{color:06X}")
}

/// El de asomarse: sin ojo, que se dibuja aparte porque parpadea.
pub fn asomado(t: &Tintes, lado: f32) -> Arc<Image> {
    let sin_ojo = DE_FRENTE.split_once(EL_OJO).map_or(DE_FRENTE.to_string(), |(cabeza, _)| format!("{cabeza}</svg>\n"));
    al_doble(lado, &sin_ojo.replace("#fff", &color(t.lana)))
}

/// Al doble de grande, para encogerlo al pintar: así los bordes salen finos.
fn al_doble(lado: f32, dibujo: &str) -> Arc<Image> {
    let doble = lado * 2.;
    let dibujo = dibujo.replacen("<svg ", &format!("<svg width=\"{doble}\" height=\"{doble}\" "), 1);
    Arc::new(Image::from_bytes(ImageFormat::Svg, dibujo.into_bytes()))
}

#[cfg(test)]
mod pruebas {
    use super::{Cara, asomado, de_frente};
    use crate::tema::{BLANCO, BRASA, NEGRO};

    #[test]
    fn lleva_el_color_elegido_solo_en_el_ojo() {
        for (t, luz) in [(NEGRO, "#B4C0FF"), (BRASA, "#FFB684"), (BLANCO, "#1A4FD6")] {
            let [tranquilo, atento] = [Cara::Tranquila, Cara::Atenta].map(|cara| de_frente(&t, cara));
            assert_eq!((tranquilo.matches(luz).count(), atento.matches(luz).count()), (1, 1));
            assert!(!tranquilo.contains("#fff") && !tranquilo.contains("#2B66FF"));
            assert!(atento.contains("scale(1.15)") && !tranquilo.contains("scale"));
        }
    }

    #[test]
    fn el_que_se_asoma_no_tiene_ojo_y_es_un_dibujo_bien_cerrado() {
        let imagen = asomado(&NEGRO, 60.);
        let dibujo = std::str::from_utf8(imagen.bytes()).unwrap();
        assert!(!dibujo.contains("#B4C0FF") && !dibujo.contains("#2B66FF") && !dibujo.contains("#fff"));
        assert_eq!(dibujo.matches("<path").count(), 3);
        assert!(dibujo.starts_with("<svg ") && dibujo.trim_end().ends_with("</svg>") && dibujo.matches("</svg>").count() == 1);
    }
}
