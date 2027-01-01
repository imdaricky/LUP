// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las dos hojas de un chat, en el mismo sitio: lo hablado y el esquema de sus agentes. Abajo todo sigue igual: se le habla a
//! quien reparte sin dejar de mirar el esquema.
//!
//! Solo cambia de hoja la persona. Lo de un agente se pone encima de la que haya, y al volver se vuelve a ella.

use std::time::Instant;

use gpui_kit::*;

use super::{AvisoHilo, Conversacion};
use crate::esquema::{AvisoEsquema, Esquema};
use crate::idioma::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hoja {
    #[default]
    Chat,
    Esquema,
}

impl Hoja {
    /// Lo que pone en el botón para volver de lo de un agente.
    pub(super) fn vuelve(self) -> &'static str {
        match self {
            Hoja::Chat => t!("Volver al chat"),
            Hoja::Esquema => t!("Volver al esquema"),
        }
    }
}

/// La hoja en la que se está, y el esquema, que se queda hecho: al volver está como se dejó.
#[derive(Default)]
pub(super) struct Hojas {
    cual: Hoja,
    esquema: Option<Entity<Esquema>>,
}

/// En qué orden están, de izquierda a derecha. Lo nuevo entra por su lado.
fn puesto(hoja: Hoja, mira_a_uno: bool) -> f32 {
    match (mira_a_uno, hoja) {
        (true, _) => 2.,
        (_, Hoja::Esquema) => 1.,
        (_, Hoja::Chat) => 0.,
    }
}

/// Lo que se aparta y lo que se ve lo que entra, si aún no ha llegado a su puesto.
fn entrando(puesto: f32, va_por: f32) -> (f32, f32) {
    let falta = (puesto - va_por).clamp(-1., 1.);
    (14. * falta, 1. - 0.85 * falta.abs())
}

impl Conversacion {
    pub fn hoja(&self) -> Hoja {
        self.hojas.cual
    }

    pub fn se_ve_el_esquema(&self) -> bool {
        self.hojas.cual == Hoja::Esquema && self.se_ve_lo_hablado()
    }

    /// Cambia de hoja. Si se miraba lo de un agente, en el esquema se le ve señalado.
    pub fn pon(&mut self, hoja: Hoja, window: &mut Window, cx: &mut Context<Self>) {
        if hoja == Hoja::Esquema && self.hojas.esquema.is_none() {
            self.hojas.esquema = Some(self.su_esquema(window, cx));
        }
        if self.hojas.cual != hoja {
            self.hojas.cual = hoja;
            self.en_marcha.como_estaba();
        }
        self.vuelve_a_la_hoja(window, cx);
        cx.notify();
    }

    /// Lo hablado, porque se va a algo que está en ello.
    pub(super) fn a_lo_hablado(&mut self, cx: &mut Context<Self>) {
        self.deja_de_mirar(cx);
        self.hojas.cual = Hoja::Chat;
        cx.notify();
    }

    /// De lo de un agente, a la hoja en la que se estaba. El teclado se va con ella.
    pub(super) fn vuelve_a_la_hoja(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.deja_de_mirar(cx);
        let foco = match &self.hojas.esquema {
            Some(esquema) if self.hojas.cual == Hoja::Esquema => esquema.focus_handle(cx),
            _ => self.focus_handle(cx),
        };
        window.focus(&foco, cx);
    }

    pub(super) fn senala_en_el_esquema(&self, id: String, cx: &mut Context<Self>) {
        if let Some(esquema) = &self.hojas.esquema {
            esquema.update(cx, |esquema, cx| esquema.senala(id, cx));
        }
    }

    /// La tecla que ha traído el teclado aquí sigue apretada: que al repetirse no mande ni pare nada.
    pub fn sigue_apretada(&mut self) {
        self.tecla.nueva(Instant::now());
    }

    fn su_esquema(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Esquema> {
        let esta = cx.entity();
        let esquema = cx.new(|cx| Esquema::nuevo(&esta, true, cx));
        cx.subscribe_in(&esquema, window, |este, _, aviso, window, cx| match aviso {
            AvisoEsquema::Ensena => {}
            AvisoEsquema::AlChat if este.se_ve_lo_hablado() => este.pon(Hoja::Chat, window, cx),
            AvisoEsquema::AlChat => window.focus(&este.focus_handle(cx), cx),
            AvisoEsquema::Cierra => este.pon(Hoja::Chat, window, cx),
            AvisoEsquema::AlLado => cx.emit(AvisoHilo::EsquemaAlLado),
        })
        .detach();
        esquema
    }

    /// Lo que va encima de la barra y del cuadro. Al cambiar, entra por su lado; si se cambia otra vez a mitad, da la vuelta
    /// desde donde iba. Sin animaciones en Windows, sale en su sitio.
    pub(super) fn la_hoja(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let esquema = self.hojas.esquema.clone().filter(|_| self.se_ve_el_esquema());
        let dentro = match esquema {
            Some(esquema) => esquema.into_any_element(),
            None => self.lo_hablado(cx),
        };
        let puesto = puesto(self.hojas.cual, !self.se_ve_lo_hablado());
        let anda = SpringAnimation::new(SpringConfig::new(520., 45., 1.)).to(puesto);
        let hoja = div().relative().size_full().child(dentro).with_spring("hoja", anda, move |hoja, va_por| {
            let (lejos, se_ve) = entrando(puesto, va_por);
            hoja.left(px(lejos)).opacity(se_ve)
        });
        div().flex_1().min_h_0().overflow_hidden().child(hoja).into_any_element()
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Hoja, entrando, puesto};

    #[test]
    fn se_empieza_en_el_chat_y_de_un_agente_se_vuelve_a_donde_se_estaba() {
        assert_eq!(Hoja::default(), Hoja::Chat);
        assert_eq!((Hoja::Chat.vuelve(), Hoja::Esquema.vuelve()), ("Volver al chat", "Volver al esquema"));
    }

    #[test]
    fn lo_nuevo_entra_por_su_lado_y_acaba_quieto_y_a_la_vista() {
        let (chat, esquema, agente) = (puesto(Hoja::Chat, false), puesto(Hoja::Esquema, false), puesto(Hoja::Esquema, true));
        assert!(chat < esquema && esquema < agente);
        assert_eq!(puesto(Hoja::Chat, true), agente);
        assert_eq!(entrando(esquema, esquema), (0., 1.));
        let ((viene_de, a_medias), (de_vuelta, _)) = (entrando(esquema, chat + 0.5), entrando(chat, esquema));
        assert!(viene_de > 0. && de_vuelta < 0., "del chat al esquema entra por la derecha, y al revés por la izquierda");
        assert!(a_medias > 0.5 && a_medias < 1.);
        // De una punta a la otra no se aparta más que de una a la de al lado.
        assert_eq!(entrando(agente, chat), entrando(esquema, chat));
    }
}
