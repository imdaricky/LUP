// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que pregunta Mr. Lup antes de empezar: dónde se está. De eso sale qué puede hacer la IA.

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use super::Lanzador;
use crate::clase::{self, Clase, Sitio};
use crate::conversacion::{Modo, modos_de, modos_de_clase};
use crate::edicion;
use crate::escribir::ajuste;
use crate::ias::{Ia, Instaladas};
use crate::idioma::t;
use crate::tema::ConTintes as _;

impl Lanzador {
    /// Se va a empezar un chat que solo explica.
    pub(super) fn solo_explica(&self) -> bool {
        self.modo == clase::MODO
    }

    /// Con quién se va a empezar, esté instalada o no. Para que solo explique, solo Claude.
    pub(super) fn esta_elegida(&self, ia: Ia) -> bool {
        if self.solo_explica() { ia == Ia::Claude } else { self.elegidas.contains(&ia) }
    }

    /// Las que se ofrecen en la fila.
    pub(super) fn las_que_se_ofrecen(&self, cx: &App) -> Vec<(usize, Ia)> {
        let todas = Instaladas::cuales(cx).into_iter().enumerate();
        todas.filter(|(_, ia)| !self.solo_explica() || *ia == Ia::Claude).collect()
    }

    pub(super) fn sus_modos(&self, cx: &App) -> &'static [Modo] {
        if edicion::es_mr() {
            return modos_de_clase(Clase::puesta(cx).deja().is_some_and(|deja| deja.con_manos));
        }
        modos_de(&self.quienes(cx))
    }

    /// Lo que se deja escrito es para el profe.
    pub fn que_solo_explique(&mut self, cx: &mut Context<Self>) {
        if !self.solo_explica() {
            self.pon_modo(clase::MODO, cx);
        }
    }

    pub(super) fn deja_el_sitio(&self) -> bool {
        clase::no_deja(clase::pide(&self.modo)).is_none()
    }

    /// La primera vez, y donde la IA no puede tocar nada, se pasa solo a «Solo explica».
    pub(super) fn cambia_el_sitio(&mut self, cx: &mut Context<Self>) {
        let puesto = Clase::puesta(cx);
        let Some(deja) = puesto.deja() else { return cx.notify() };
        if (std::mem::take(&mut self.estrena) || !deja.con_manos) && !self.solo_explica() {
            self.pon_modo(clase::MODO, cx);
        }
        self.pide_listas(cx);
        cx.notify();
    }

    /// Lo primero que se dice: dónde se está y, si eso apaga la IA, por qué.
    pub(super) fn pregunta_el_sitio(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !edicion::es_mr() {
            return None;
        }
        let t = cx.t();
        let puesto = Clase::puesta(cx);
        let fila = || div().h_flex().flex_wrap().gap_x_1().ml(px(-8.));
        let dice = |dicho: String| div().text_sm().text_color(t.lana_tenue()).child(dicho);
        if puesto.sitio.is_none() {
            let sitios = Sitio::TODOS.into_iter().enumerate().map(|(ix, sitio)| {
                ajuste(("sitio", ix), true, cx)
                    .label(sitio.nombre())
                    .tooltip(sitio.explicado())
                    .on_click(cx.listener(move |_, _, _, cx| Clase::va_a(sitio, cx)))
            });
            let pregunta = div()
                .v_flex()
                .gap_1()
                .child(div().text_color(t.lana()).child(t!("¿Dónde estás hoy?")))
                .child(fila().children(sitios.collect::<Vec<_>>()))
                .child(dice(t!("De eso depende lo que puede hacer la IA. Arriba se cambia cuando quieras.").into()));
            return Some(pregunta.into_any_element());
        }
        let porque = clase::no_deja(clase::pide(&self.modo))?;
        if puesto.sitio == Some(Sitio::Ctf) && puesto.quedan().is_none() {
            let bases = fila()
                .child(ajuste("dejan-explicar", true, cx).label(t!("Dejan que una IA me explique")).on_click(cx.listener(
                    |_, _, _, cx| Clase::cambia(cx, |puesto| puesto.bases.explica = true),
                )))
                .child(ajuste("dejan-manos", true, cx).label(t!("Dejan que una IA haga cosas")).on_click(cx.listener(
                    |_, _, _, cx| Clase::cambia(cx, |puesto| puesto.bases.con_manos = true),
                )));
            let pregunta = div()
                .v_flex()
                .gap_1()
                .child(div().text_color(t.lana()).child(t!("¿Qué dicen las bases de este CTF?")))
                .child(bases)
                .child(dice(t!("Si no lo ponen, es que no. Hasta que lo marques, la IA está apagada.").into()));
            return Some(pregunta.into_any_element());
        }
        Some(dice(porque).into_any_element())
    }
}
