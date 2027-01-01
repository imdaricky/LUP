// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Ordenar lo escrito antes de empezar un hilo. Con una sola IA elegida, también se propone con qué modelo.

use std::sync::Arc;

use gpui_kit::*;

use super::Lanzador;
use crate::ayuda::{AvisoPreparador, Borrador, Preparador};
use crate::conversacion::recupera;
use crate::guardado::Gusto;
use crate::ias::Ia;

impl Lanzador {
    pub(super) fn boton_de_ordenar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        Some(Preparador::boton(cx)?.on_click(cx.listener(|este, _, _, cx| este.que_lo_ordene(cx))))
    }

    pub(super) fn tarjeta_de_ordenar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let letras = self.entrada.read(cx).value().chars().count();
        Preparador::tarjeta(&self.preparador, letras, cx)
    }

    /// La única con la que se va a empezar. Con varias, cada una sigue con el suyo.
    fn con_una_sola(&self, cx: &App) -> Option<Ia> {
        <[Ia; 1]>::try_from(self.quienes(cx)).ok().map(|[ia]| ia)
    }

    fn que_lo_ordene(&mut self, cx: &mut Context<Self>) {
        let una = self.con_una_sola(cx);
        let sabe = una.map_or_else(Arc::default, |ia| self.sabe(ia, cx));
        let borrador = Borrador {
            escrito: self.entrada.read(cx).value().to_string(),
            antes: vec![],
            ya_va_con: una.and_then(|ia| self.uso(ia).va(&sabe)),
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
                let gusto = modelo.as_ref().zip(self.con_una_sola(cx)).map(|((modelo, piensa), ia)| {
                    let antes = Gusto::de(ia, &self.gustos);
                    let nuevo = self.uso(ia).con_los_dos(modelo, piensa.as_deref(), &self.sabe(ia, cx));
                    self.pon_gusto(&nuevo, cx);
                    self.antes_del_lobo.get_or_insert_with(|| antes.clone());
                    antes
                });
                self.pon_en_el_cuadro(texto, window, cx);
                self.preparador.update(cx, |preparador, cx| preparador.ha_puesto(suyo, gusto, cx));
            }
            AvisoPreparador::Vuelve { texto, gusto } => {
                if let Some(gusto) = gusto {
                    self.elige_gusto(gusto, cx);
                }
                self.pon_en_el_cuadro(texto, window, cx);
            }
        }
    }

    /// El hilo ya ha empezado con el modelo del lobo: el siguiente, con el que tenía la persona.
    pub(super) fn vuelve_del_lobo(&mut self, cx: &mut Context<Self>) {
        if let Some(gusto) = self.antes_del_lobo.take() {
            self.pon_gusto(&gusto, cx);
        }
    }

    fn pon_en_el_cuadro(&mut self, texto: &str, window: &mut Window, cx: &mut Context<Self>) {
        recupera(texto, &self.entrada, window, cx);
        self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
    }
}
