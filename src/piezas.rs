// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Piezas pequeñas que se repiten en varias pantallas.

use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::base::{ResizeHandleRenderer, ResizeHandleState};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::*;

use crate::idioma::{en_ingles, t};
use crate::marcar::Marcado;
use crate::motor::herramienta::{Cambio, Signo};
use crate::tema::{ConTintes as _, Tintes, de_codigo};

pub fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// «ahora», «hace 5 min», «ayer», «hace 3 días».
pub fn hace(cuando: u64) -> String {
    hace_desde(cuando, ahora())
}

fn hace_desde(cuando: u64, ahora: u64) -> String {
    let segundos = ahora.saturating_sub(cuando);
    match segundos {
        0..=59 => t!("ahora").into(),
        60..=3_599 => format!("{} min", segundos / 60),
        3_600..=86_399 => format!("{} h", segundos / 3_600),
        86_400..=172_799 => t!("ayer").into(),
        _ => t!("{} días", segundos / 86_400),
    }
}

/// Lo que ha dicho `hace` no lleva «hace» delante: es de este momento.
pub fn es_ahora(rato: &str) -> bool {
    rato == t!("ahora")
}

pub fn es_ayer(rato: &str) -> bool {
    rato == t!("ayer")
}

/// «uno», «uno y otro», «uno, otro y otro más».
pub fn seguido(mut cosas: Vec<String>) -> String {
    let ultima = cosas.pop().unwrap_or_default();
    if cosas.is_empty() { ultima } else { t!("{} y {ultima}", cosas.join(", ")) }
}

pub fn con_mayuscula(frase: &str) -> String {
    let mut letras = frase.chars();
    letras.next().map_or_else(String::new, |primera| primera.to_uppercase().chain(letras).collect())
}

pub fn duracion(segundos: u64) -> String {
    match segundos {
        0..=59 => format!("{segundos} s"),
        60..=3_599 => t!("{} min {:02} s", segundos / 60, segundos % 60),
        _ => format!("{} h {:02} min", segundos / 3_600, segundos / 60 % 60),
    }
}

/// Botón de solo icono, siempre con su nombre al pasar por encima.
pub fn boton(id: impl Into<ElementId>, icono: IconName, nombre: impl Into<SharedString>) -> Button {
    let nombre = nombre.into();
    Button::new(id)
        .ghost()
        .small()
        .icon(Icon::new(icono))
        .tooltip(nombre.clone())
        .accessibility_label(nombre)
}

/// Lo que se ve al agarrar lo que hay entre dos paneles para cambiarlos de tamaño. Quieto, nada: entre ellos está la
/// duna.
pub fn asa() -> ResizeHandleRenderer {
    Rc::new(|asa, _, cx| {
        let color = match asa.state() {
            // Sin nada, el kit pinta su raya.
            ResizeHandleState::Idle => transparent_black(),
            ResizeHandleState::Hovered => cx.t().lana_media().opacity(0.5),
            ResizeHandleState::Pressed | ResizeHandleState::Dragging => cx.t().azul_letra(),
        };
        let raya = div().flex_none().bg(color);
        Some(if asa.axis() == Axis::Horizontal { raya.w(px(1.)).h_full() } else { raya.h(px(1.)).w_full() }.into_any_element())
    })
}

/// Una fila entera que se pulsa: se cuenta como botón, y con su nombre, a quien usa un lector de pantalla.
pub trait Pulsable: StatefulInteractiveElement {
    fn pulsable(self, nombre: impl Into<SharedString>) -> Self {
        self.role(Role::Button).aria_label(nombre)
    }
}

impl<T: StatefulInteractiveElement> Pulsable for T {}

/// El botón de cuando alguien te está esperando. El azul macizo solo se usa para eso: el botón
/// principal de todo lo demás es `.primary()`, blanco sobre negro o negro sobre blanco.
pub fn de_azul(boton: Button) -> Button {
    boton.info()
}

/// Un texto pequeño y tenue.
pub fn nota(texto: impl Into<SharedString>, cx: &App) -> Div {
    div().text_xs().text_color(cx.t().lana_tenue()).child(texto.into())
}

const TOPE_LINEAS: usize = 400;

/// Una línea de un cambio, con su signo delante.
pub fn linea_de_cambio(signo: Signo, linea: impl IntoElement, t: &Tintes) -> Div {
    let (marca, color_marca, letra) = match signo {
        Signo::Pone => ("+", t.azul_letra(), t.lana()),
        Signo::Quita => ("−", t.lana_tenue(), t.lana_tenue()),
        Signo::Igual => (" ", t.lana_tenue(), t.lana_tenue()),
        Signo::Salto => ("⋯", t.lana_tenue(), t.lana_tenue()),
    };
    let fila = div()
        .flex()
        .min_w_full()
        .px_3()
        .text_color(letra)
        .child(div().w(px(16.)).flex_none().text_color(color_marca).child(marca))
        .child(div().whitespace_nowrap().child(linea));
    match signo {
        Signo::Pone => fila.bg(t.azul().opacity(if t.oscuro { 0.26 } else { 0.11 })),
        Signo::Quita => fila.bg(t.realce()),
        _ => fila,
    }
}

/// Las líneas que quita y pone un cambio. Se marcan y se copian sin su signo, para poder pegarlas como código.
pub fn lineas(cambio: &Cambio, marcado: &Marcado, cx: &App) -> Div {
    let t = cx.t();
    let sobran = cambio.lineas.len().saturating_sub(TOPE_LINEAS);
    let trozo = marcado.trozo(cambio.lineas.iter().map(|(_, linea)| linea.as_str()).collect::<Vec<_>>().join("\n"));
    let mut sigue = 0;
    de_codigo(div(), cx)
        .flex()
        .flex_col()
        .min_w_full()
        .py_1()
        .children(cambio.lineas.iter().take(TOPE_LINEAS).map(|(signo, linea)| {
            let desde = sigue;
            sigue += linea.len() + 1;
            linea_de_cambio(*signo, trozo.pinta(desde, linea.clone(), cx), &t)
        }))
        .children((sobran > 0).then(|| {
            div().px_3().py_1().text_color(t.lana_tenue()).child(t!("Y {sobran} líneas más."))
        }))
}

pub fn cuenta(cambio: &Cambio, cx: &App) -> Div {
    cuantas(cambio.cuenta(), cx)
}

/// «+12 −3», cada uno de su color.
pub fn cuantas((pone, quita): (usize, usize), cx: &App) -> Div {
    let t = cx.t();
    div()
        .flex()
        .flex_none()
        .gap_1()
        .text_xs()
        .children((pone > 0).then(|| div().text_color(t.azul_letra()).child(format!("+{pone}"))))
        .children((quita > 0).then(|| div().text_color(t.lana_tenue()).child(format!("−{quita}"))))
}

/// Una ruta corta: dentro del proyecto, sin lo de fuera.
pub fn ruta_corta(ruta: &str, proyecto: &std::path::Path) -> String {
    std::path::Path::new(ruta)
        .strip_prefix(proyecto)
        .map_or_else(|_| ruta.to_string(), |corta| corta.to_string_lossy().replace('\\', "/"))
}

/// Con los puntos de los miles. En inglés son comas.
pub fn con_puntos(numero: u64) -> String {
    let cifras = numero.to_string();
    let mut dicho = String::new();
    for (ix, cifra) in cifras.chars().enumerate() {
        if ix > 0 && (cifras.len() - ix).is_multiple_of(3) {
            dicho.push(if en_ingles() { ',' } else { '.' });
        }
        dicho.push(cifra);
    }
    dicho
}

/// Los decimales, detrás de una coma. En inglés, de un punto.
pub fn con_su_coma(numero: &str) -> String {
    if en_ingles() { numero.into() } else { numero.replace('.', ",") }
}

/// «3,5 GB».
pub fn peso(ocupa: u64) -> String {
    let (cuanto, de) = match ocupa as f64 {
        muchos if muchos >= 1e9 => (muchos / 1e9, "GB"),
        otros if otros >= 1e6 => (otros / 1e6, "MB"),
        pocos => (pocos / 1e3, "KB"),
    };
    let decimales = usize::from(cuanto < 9.95);
    con_su_coma(&format!("{cuanto:.decimales$} {de}"))
}

pub fn nombre_de(proyecto: &std::path::Path) -> String {
    proyecto
        .file_name()
        .map_or_else(|| proyecto.display().to_string(), |nombre| nombre.to_string_lossy().into_owned())
}

#[cfg(test)]
mod pruebas {
    use super::{duracion, hace_desde, peso, ruta_corta};

    #[test]
    fn lo_que_ocupa_se_dice_corto() {
        let dichos = [3_500_000_000, 12_400_000_000, 48_000_000, 1_240_000, 900].map(peso);
        assert_eq!(dichos, ["3,5 GB", "12 GB", "48 MB", "1,2 MB", "0,9 KB"]);
    }

    #[test]
    fn las_rutas_se_ensenan_desde_la_carpeta_y_con_la_barra_de_siempre() {
        let casa = std::path::Path::new(r"C:\casa\obrador");
        assert_eq!(ruta_corta(r"C:\casa\obrador\src\cuentas.js", casa), "src/cuentas.js");
        assert_eq!(ruta_corta(r"D:\otra\cosa.txt", casa), r"D:\otra\cosa.txt");
    }

    #[test]
    fn el_tiempo_se_dice_como_se_habla() {
        let ahora = 1_000_000;
        for (antes, dicho) in [(5, "ahora"), (300, "5 min"), (7_200, "2 h"), (90_000, "ayer"), (300_000, "3 días")] {
            assert_eq!(hace_desde(ahora - antes, ahora), dicho);
        }
        assert_eq!(hace_desde(ahora + 50, ahora), "ahora");
        assert_eq!(duracion(75), "1 min 15 s");
    }
}
