// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Ordenar lo escrito antes de mandarlo, desde el cuadro de un chat.

use gpui_kit::*;

use super::elegir::lo_elegido;
use super::piezas::ANCHO;
use super::{Conversacion, recupera};
use crate::ayuda::{self, AvisoPreparador, Borrador, Preparador};

impl Conversacion {
    pub(super) fn boton_de_ordenar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        Some(Preparador::boton(cx)?.on_click(cx.listener(|este, _, _, cx| este.que_lo_ordene(cx))))
    }

    pub(super) fn tarjeta_de_ordenar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let letras = self.entrada.read(cx).value().chars().count();
        let tarjeta = Preparador::tarjeta(&self.preparador, letras, cx)?;
        Some(div().w_full().max_w(ANCHO).mx_auto().pt_1().pb_2().child(tarjeta).into_any_element())
    }

    fn que_lo_ordene(&mut self, cx: &mut Context<Self>) {
        let sabe = self.sabe(cx);
        let borrador = Borrador {
            escrito: self.entrada.read(cx).value().to_string(),
            antes: ayuda::lo_dicho(&self.charla.piezas),
            ya_va_con: self.uso().va(&sabe),
            sabe,
        };
        self.preparador.update(cx, |preparador, cx| preparador.pide(borrador, cx));
    }

    pub(super) fn oye_al_preparador(
        &mut self,
        _: &Entity<Preparador>,
        aviso: &AvisoPreparador,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match aviso {
            AvisoPreparador::Pide => self.que_lo_ordene(cx),
            AvisoPreparador::Usa { texto, modelo } => {
                let suyo = self.entrada.read(cx).value().to_string();
                let gusto = modelo.as_ref().map(|(modelo, piensa)| {
                    let antes = lo_elegido(&self.hilo);
                    let nuevo = self.uso().con_los_dos(modelo, piensa.as_deref(), &self.sabe(cx));
                    self.pon_modelo(&nuevo, cx);
                    antes
                });
                self.pon_en_el_cuadro(texto, window, cx);
                self.preparador.update(cx, |preparador, cx| preparador.ha_puesto(suyo, gusto, cx));
            }
            AvisoPreparador::Vuelve { texto, gusto } => {
                if let Some(gusto) = gusto {
                    self.pon_modelo(gusto, cx);
                }
                self.pon_en_el_cuadro(texto, window, cx);
            }
        }
    }

    fn pon_en_el_cuadro(&mut self, texto: &str, window: &mut Window, cx: &mut Context<Self>) {
        recupera(texto, &self.entrada, window, cx);
        self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
    }

    /// Lo que enseñe el lobo, sea lo que ha contado o lo que propone. Devuelve si había algo que quitar.
    pub(super) fn quita_lo_del_lobo(&mut self, cx: &mut Context<Self>) -> bool {
        self.preparador.update(cx, |preparador, cx| preparador.olvida(cx)) || self.olvida_lo_contado(cx)
    }
}
