// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Ordenar lo escrito antes de empezar un hilo. Con una sola IA elegida, también se propone con qué modelo.

use std::sync::Arc;

use gpui_kit::*;

use super::{AvisoLanzador, Lanzador};
use crate::ayuda::{AvisoPreparador, Borrador, Preparador};
use crate::escribir::el_suyo;
use crate::guardado::Gusto;
use crate::ias::Ia;

impl Lanzador {
    pub(super) fn botones_de_ordenar(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let escrito = self.entrada.read(cx).value();
        let pide = cx.listener(|este, _: &ClickEvent, _, cx| este.que_lo_ordene(cx));
        Preparador::botones(&self.preparador, &escrito, pide, cx)
    }

    pub(super) fn no_se_ha_ordenado(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        Preparador::no_ha_podido(&self.preparador, cx)
    }

    /// La única con la que se va a empezar. Con varias, cada una sigue con el suyo.
    fn con_una_sola(&self, cx: &App) -> Option<Ia> {
        <[Gusto; 1]>::try_from(self.los_que_van(cx)).ok().map(|[gusto]| gusto.ia)
    }

    pub(super) fn que_lo_ordene(&mut self, cx: &mut Context<Self>) {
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
            AvisoPreparador::Usa { leido, texto } => {
                if self.entrada.read(cx).value() != *leido {
                    return self.preparador.update(cx, |preparador, cx| preparador.ha_cambiado(cx));
                }
                self.pon_en_el_cuadro(texto, window, cx);
            }
            AvisoPreparador::Con((modelo, piensa)) => {
                let Some(ia) = self.con_una_sola(cx) else { return };
                let antes = Gusto::de(ia, &self.gustos);
                let nuevo = self.uso(ia).con_los_dos(modelo, piensa.as_deref(), &self.sabe(ia, cx));
                self.pon_gusto(&nuevo, cx);
                self.antes_del_lobo.get_or_insert_with(|| antes.clone());
                self.preparador.update(cx, |preparador, cx| preparador.ha_pasado_de(antes, cx));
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
        self.pluma.update(cx, |pluma, cx| pluma.cambia_todo(texto, window, cx));
        self.sugerencias.update(cx, |lista, cx| lista.da_por_visto(cx));
    }

    // -----------------------------------------------------------------------------------------
    // Lo demás que ayuda a escribir

    /// Lo que ya se ha pedido en este proyecto. Aquí aún no hay chat del que traerlo.
    pub(super) fn con_las_flechas(&mut self, arriba: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let suya = self.pluma.update(cx, |pluma, cx| pluma.flecha(arriba, Vec::new, window, cx));
        if suya {
            self.sugerencias.update(cx, |lista, cx| lista.da_por_visto(cx));
        }
        suya
    }

    pub(super) fn pone_lo_gris(&mut self, entero: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let puesto = self.pluma.update(cx, |pluma, cx| if entero { pluma.tabulador(window, cx) } else { pluma.palabra(window, cx) });
        if puesto {
            self.sugerencias.update(cx, |lista, cx| lista.da_por_visto(cx));
        }
        puesto
    }

    /// Al pulsar un archivo nombrado en el cuadro.
    pub(super) fn abre_el_nombrado(&mut self, pieza: &component::input::InlineToken, cx: &mut Context<Self>) {
        let suyo = self.proyecto.as_deref().and_then(|proyecto| el_suyo(proyecto, pieza));
        if let Some((ruta, punto)) = suyo {
            cx.emit(AvisoLanzador::Archivo(ruta, punto));
        }
    }
}
