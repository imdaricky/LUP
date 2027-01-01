// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El mensaje siguiente, adivinado por Claude: al acabar un turno dice qué cree que se le va a pedir, y sale en gris en
//! el cuadro vacío. Tab lo pone, Esc lo quita, y nunca se manda solo.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::Conversacion;
use super::piezas::ANCHO;
use crate::ayuda::Ayuda;
use crate::escribir::{Dichos, el_suyo};
use crate::ias::Ia;
use crate::idioma::t;
use crate::motor::Orden;
use crate::tema::ConTintes as _;

/// Lo más largo que se propone: se tiene que poder leer de un vistazo.
const LARGA: usize = 240;

/// Una sola línea y corta, o nada: lo que se pone con Tab se tiene que haber visto entero.
fn limpia(dicha: &str) -> Option<SharedString> {
    let limpia = dicha.split_whitespace().collect::<Vec<_>>().join(" ");
    let vale = !limpia.is_empty() && limpia.chars().count() <= LARGA && !limpia.chars().any(char::is_control);
    vale.then(|| limpia.into())
}

/// La frase, cortada por una palabra si no cabe en una línea.
pub(super) fn que_quepa(frase: &SharedString, cabe: Pixels, mide: impl Fn(&SharedString) -> Pixels) -> SharedString {
    if mide(frase) <= cabe {
        return frase.clone();
    }
    let cortes: Vec<usize> = frase.match_indices(' ').map(|(ix, _)| ix).collect();
    let cortada = |hasta: usize| SharedString::from(format!("{}…", frase[..hasta].trim_end_matches([',', '.', ';', ':'])));
    cortes.into_iter().rev().map(cortada).find(|corta| mide(corta) <= cabe).unwrap_or_else(|| "…".into())
}

impl Conversacion {
    /// Gasta plan: con una clave, o si no se sabe cómo se paga, no se pide.
    pub(super) fn puede_proponer(&self, cx: &App) -> bool {
        let con_el_plan = self.hilo.clave_de.is_none() && self.sabe(cx).cobra == Some(false);
        self.hilo.ia == Ia::Claude && Ayuda::puesta(cx).propone && con_el_plan
    }

    /// Se ha encendido o apagado, o se ha sabido que esto se paga por uso: se le dice sin esperar a otro chat.
    pub(super) fn mira_si_propone(&mut self, cx: &mut Context<Self>) {
        let puede = self.puede_proponer(cx);
        if let (Some(va), Some(motor)) = (&mut self.propone, &self.motor)
            && *va != puede
        {
            *va = puede;
            motor.dice(Orden::Propone(puede));
        }
        if !puede {
            self.ya_no_propone(cx);
        }
        cx.notify();
    }

    pub(super) fn ha_propuesto(&mut self, dicha: &str, cx: &mut Context<Self>) {
        let quieta = !self.trabaja() && self.permisos.is_empty() && self.cola.is_empty();
        if quieta && self.puede_proponer(cx) {
            self.pluma.update(cx, |pluma, cx| pluma.propone(limpia(dicha), cx));
            cx.notify();
        }
    }

    pub(super) fn ya_no_propone(&mut self, cx: &mut Context<Self>) {
        self.pluma.update(cx, |pluma, cx| pluma.propone(None, cx));
    }

    /// La primera vez se dice qué es eso gris y que gasta. Después ya se sabe.
    pub(super) fn explica_la_propuesta(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if Ayuda::puesta(cx).propone_visto || self.pluma.read(cx).propuesta(cx).is_none() {
            return None;
        }
        let boton = |id: &'static str, nombre: &'static str, sigue: bool| {
            Button::new(id).ghost().small().label(nombre).on_click(move |_, _, cx| {
                Ayuda::cambia(cx, |ayuda| (ayuda.propone, ayuda.propone_visto) = (sigue, true));
            })
        };
        let dicho = t!("En gris, lo que Claude cree que le vas a pedir. Tab lo pone. Gasta un poco de tu plan.");
        let fila = div().h_flex().flex_wrap().w_full().max_w(ANCHO).gap_x_1().text_sm().text_color(cx.t().lana_tenue());
        // Si no caben al lado, bajan y quedan a ras de la frase.
        let botones = div().h_flex().gap_x_1().ml(px(-8.)).child(boton("propone-vale", t!("Vale"), true));
        Some(fila.child(div().max_w_full().pr_3().child(dicho)).child(botones.child(boton("propone-no", t!("Apagarlo"), false))))
    }

    // -----------------------------------------------------------------------------------------
    // Lo demás que ayuda a escribir

    /// Lo que se ha dicho aquí, lo último delante, para volver a ello con las flechas.
    pub(super) fn con_las_flechas(&mut self, arriba: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let pluma = self.pluma.clone();
        let de_aqui = || {
            let dichos = crate::ayuda::lo_dicho(&self.charla.piezas).into_iter().rev();
            dichos.filter(|dicho| dicho.es_tuyo).map(|dicho| dicho.texto.trim().to_string().into()).collect()
        };
        let suya = pluma.update(cx, |pluma, cx| pluma.flecha(arriba, de_aqui, window, cx));
        if suya {
            self.sugerencias.update(cx, |lista, cx| lista.da_por_visto(cx));
        }
        suya
    }

    pub(super) fn pone_lo_gris(&mut self, entero: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let propuesta = self.pluma.read(cx).propuesta(cx).is_some();
        let puesto = self.pluma.update(cx, |pluma, cx| if entero { pluma.tabulador(window, cx) } else { pluma.palabra(window, cx) });
        if puesto {
            self.sugerencias.update(cx, |lista, cx| lista.da_por_visto(cx));
            // Quien ya lo usa no necesita que se le explique más.
            if propuesta && !Ayuda::puesta(cx).propone_visto {
                Ayuda::cambia(cx, |ayuda| ayuda.propone_visto = true);
            }
            cx.notify();
        }
        puesto
    }

    pub(super) fn recuerda_lo_dicho(&self, texto: &str, cx: &mut Context<Self>) {
        Dichos::apunta(&self.hilo.proyecto, texto, cx);
    }

    /// Al pulsar un archivo nombrado en el cuadro.
    pub(super) fn abre_el_nombrado(&mut self, pieza: &component::input::InlineToken, cx: &mut Context<Self>) {
        if let Some((ruta, punto)) = el_suyo(&self.hilo.proyecto, pieza) {
            cx.emit(super::AvisoHilo::Archivo(ruta, punto));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{SharedString, px};

    use super::{LARGA, limpia, que_quepa};

    #[test]
    fn solo_se_propone_algo_corto_y_en_una_linea() {
        assert_eq!(limpia("  pasa las\npruebas ").unwrap(), "pasa las pruebas");
        assert!(limpia(" \n ").is_none() && limpia(&"a".repeat(LARGA + 1)).is_none() && limpia("uno\u{7}dos").is_none());
    }

    #[test]
    fn si_no_cabe_se_corta_por_una_palabra() {
        let mide = |texto: &SharedString| px(texto.chars().count() as f32);
        let de = |cabe| que_quepa(&"Sube el pan, y ponle precio".into(), px(cabe), mide);
        assert_eq!(de(40.), "Sube el pan, y ponle precio");
        assert_eq!((de(20.), de(13.)), ("Sube el pan, y…".into(), "Sube el pan…".into()));
        assert_eq!(de(2.), "…");
    }
}
