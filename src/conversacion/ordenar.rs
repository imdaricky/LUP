// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Ordenar lo escrito antes de mandarlo, desde el cuadro de un chat.

use gpui_kit::*;

use super::elegir::lo_elegido;
use super::piezas::ANCHO;
use super::Conversacion;
use crate::ayuda::{self, AvisoPreparador, Borrador, Preparador};

impl Conversacion {
    pub(super) fn botones_de_ordenar(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let escrito = self.entrada.read(cx).value();
        let pide = cx.listener(|este, _: &ClickEvent, _, cx| este.que_lo_ordene(cx));
        Preparador::botones(&self.preparador, &escrito, pide, cx)
    }

    pub(super) fn no_se_ha_ordenado(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        Some(div().w_full().max_w(ANCHO).child(Preparador::no_ha_podido(&self.preparador, cx)?))
    }

    pub(super) fn que_lo_ordene(&mut self, cx: &mut Context<Self>) {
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
            AvisoPreparador::Usa { leido, texto } => {
                if self.entrada.read(cx).value() != *leido {
                    return self.preparador.update(cx, |preparador, cx| preparador.ha_cambiado(cx));
                }
                self.pon_en_el_cuadro(texto, window, cx);
            }
            AvisoPreparador::Con((modelo, piensa)) => {
                let antes = lo_elegido(&self.hilo);
                let nuevo = self.uso().con_los_dos(modelo, piensa.as_deref(), &self.sabe(cx));
                self.pon_modelo(&nuevo, cx);
                self.preparador.update(cx, |preparador, cx| preparador.ha_pasado_de(antes, cx));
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
        self.pluma.update(cx, |pluma, cx| pluma.cambia_todo(texto, window, cx));
        self.sugerencias.update(cx, |lista, cx| lista.da_por_visto(cx));
    }

    /// Lo que enseñe el lobo, sea lo que ha contado o lo que propone. Devuelve si había algo que quitar.
    pub(super) fn quita_lo_del_lobo(&mut self, cx: &mut Context<Self>) -> bool {
        self.preparador.update(cx, |preparador, cx| preparador.olvida(cx)) || self.olvida_lo_contado(cx)
    }
}
