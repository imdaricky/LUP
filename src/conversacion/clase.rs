// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El chat de «Solo explica», y lo que deja hacer a cualquier chat el sitio en el que se está. Que no toque nada no se
//! le pide a la IA: se abre sin con qué (`clase::profe`), y aquí se cuida de que no lo recupere.

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use super::piezas::ANCHO;
use super::profe::Profe;
use super::redactar::modo_con;
use super::{Conversacion, Recado};
use crate::charla::Pieza;
use crate::clase::{self, Bases, Clase, Sitio, profe};
use crate::escribir::ajuste;
use crate::hilo::Estado;
use crate::ias::Ia;
use crate::idioma::{di, t};
use crate::motor::{Retoma, Suceso};
use crate::tema::ConTintes as _;

const SE_HA_SALTADO: &str =
    "Claude ha intentado usar una herramienta, y en este chat no tiene ninguna. Lo he cerrado. Puedes seguir escribiendo.";

#[derive(Default)]
pub(super) struct EnClase {
    /// Dónde se estaba al abrir la IA: en otro sitio, lo que se le ha pedido es otra cosa.
    abierta_en: Option<(Option<Sitio>, Bases)>,
    pub(super) profe: Profe,
}

impl Conversacion {
    /// Solo explica. Se decide al empezar y es para siempre: lo que ya se ha abierto sin herramientas no las gana, y
    /// lo que se ha abierto con ellas no se vuelve de fiar.
    pub(super) fn solo_explica(&self) -> bool {
        self.hilo.modo == clase::MODO
    }

    /// Por qué no contesta aquí ninguna IA, si no contesta.
    pub(super) fn la_apaga_el_sitio(&self) -> Option<String> {
        if self.solo_explica() && self.hilo.ia != Ia::Claude {
            return Some(t!("Este chat solo explica, y a esta IA no sabemos quitarle las herramientas.").into());
        }
        clase::no_deja(clase::pide(&self.hilo.modo))
    }

    /// Con qué se abre Claude para que solo explique.
    pub(super) fn sin_manos(&self, retoma: Option<Retoma<'_>>, modelo: Option<&str>, esfuerzo: Option<&str>, cx: &App) -> Vec<String> {
        let puesto = Clase::puesta(cx);
        profe::argumentos(retoma, modelo, esfuerzo, puesto.sitio, puesto.bases)
    }

    pub(super) fn apunta_el_sitio(&mut self, cx: &App) {
        let puesto = Clase::puesta(cx);
        self.clase.abierta_en = Some((puesto.sitio, puesto.bases));
    }

    /// Lo que no se puede mandar todavía espera su turno, sin perderse.
    pub(super) fn si_deja_el_sitio(&mut self, recado: Recado, cx: &mut Context<Self>) -> Option<Recado> {
        if self.la_apaga_el_sitio().is_none() {
            return Some(recado);
        }
        self.cola.push_front(recado);
        self.pasa_a(Estado::Quieta, cx);
        cx.notify();
        None
    }

    pub(super) fn mira_el_sitio(&mut self, cx: &mut Context<Self>) {
        cx.observe_global::<Clase>(|este, cx| {
            este.cambia_el_sitio(cx);
            cx.notify();
        })
        .detach();
    }

    /// Una IA ya abierta no se queda abierta donde no toca, ni con las normas de otro sitio.
    fn cambia_el_sitio(&mut self, cx: &mut Context<Self>) {
        if self.motor.is_none() {
            return;
        }
        let puesto = Clase::puesta(cx);
        let otras_normas = self.solo_explica() && self.clase.abierta_en != Some((puesto.sitio, puesto.bases));
        let apagada = self.la_apaga_el_sitio();
        if apagada.is_none() && !otras_normas {
            return;
        }
        let a_medias = self.trabaja();
        self.suelta_el_motor();
        if a_medias {
            let porque = if apagada.is_some() { t!("Se ha parado: aquí no puede seguir.") } else { t!("Se ha parado: has cambiado de sitio.") };
            self.nueva_pieza(Pieza::Aviso(porque.into()), cx);
            self.acaba(None, true, cx);
        }
    }

    /// El último cerrojo: si aun así llegara a usar algo, se cierra.
    pub(super) fn se_salta_la_clase(&mut self, suceso: &Suceso, cx: &mut Context<Self>) -> bool {
        if !self.solo_explica() || !matches!(suceso, Suceso::Herramienta { .. }) {
            return false;
        }
        self.suelta_el_motor();
        self.nueva_pieza(Pieza::Error(SE_HA_SALTADO.into()), cx);
        self.acaba(Some(SE_HA_SALTADO.into()), true, cx);
        true
    }

    /// Donde los demás chats dejan elegir cuánta mano se les da.
    pub(super) fn dice_que_solo_explica(&self, cx: &App) -> impl IntoElement + use<> {
        ajuste("solo-explica", false, cx)
            .label(di(modo_con(clase::MODO).1))
            .tooltip(t!("No puede tocar nada de este ordenador, y en este chat no se cambia. Para que trabaje, abre otro"))
    }

    /// Sobre la línea de escribir: por qué no se puede mandar nada.
    pub(super) fn dice_la_clase(&self, cx: &App) -> Option<AnyElement> {
        let porque = self.la_apaga_el_sitio()?;
        let fila = div().h_flex().w_full().max_w(ANCHO).min_h(px(28.)).text_sm().text_color(cx.t().lana());
        Some(fila.child(porque).into_any_element())
    }
}
