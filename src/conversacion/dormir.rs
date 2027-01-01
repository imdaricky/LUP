// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cerrar por dentro la IA de un chat que lleva rato sin usarse. Lo hablado se queda, y al volver a escribir se abre otra
//! vez con la misma conversación: lo único que se nota es que deja de ocupar memoria.

use std::time::{Duration, Instant};

use gpui_kit::{App, Context};

use super::Conversacion;
use crate::solo::tarda;

/// Media hora: volver a abrirla cuesta unos segundos, y antes la persona aún puede estar con ello.
const RATO: u64 = 30 * 60;
/// Una IA puede pensar un buen rato sin decir nada: antes de esto no es que se haya quedado parada.
const CALLADA: u64 = 10 * 60;

impl Conversacion {
    /// La cierra si no se pierde nada y ya lleva un rato así. Devuelve si lo ha hecho.
    pub fn duerme_si_puede(&mut self, cx: &mut Context<Self>) -> bool {
        let lleva = self.sola.movido.map_or(Duration::ZERO, |cuando| cuando.elapsed());
        if lleva < Duration::from_secs(tarda("LUP_RATO", RATO)) || !self.se_puede_dormir(cx) {
            return false;
        }
        self.suelta_el_motor();
        cx.notify();
        true
    }

    fn se_puede_dormir(&self, cx: &App) -> bool {
        let Some(motor) = &self.motor else { return false };
        let sin_nada = !self.ocupada() && self.agentes.trabajando() == 0 && self.cola.is_empty() && self.de_camino.vacio();
        // Con algo escrito, está a punto de usarla: se le abrió justo para eso.
        let sin_escribir = self.entrada.read(cx).value().is_empty() && self.adjuntos.is_empty();
        // Sin conversación, o si no sabe abrir una de antes, al volver no se acordaría de nada.
        let vuelve = self.hilo.sesion.is_some() && motor.sabe_volver() && motor.abierta();
        sin_nada && sin_escribir && vuelve && !self.sigue_en_el_movil() && !self.de_mudanza && !self.sola.calla
    }

    /// Está con algo y hace mucho que no dice nada. Cuántos segundos.
    pub fn callada(&self) -> Option<u64> {
        let desde = self.sola.movido.or(self.desde).map(|cuando: Instant| cuando.elapsed().as_secs())?;
        let espera = !self.permisos.is_empty() || self.sola.plan.dicho().is_some();
        (self.trabaja() && !espera && desde >= tarda("LUP_CALLADA", CALLADA)).then_some(desde)
    }

    /// El proceso de su IA, si está abierta.
    pub fn proceso(&self) -> Option<u32> {
        self.motor.as_ref()?.pid()
    }
}
