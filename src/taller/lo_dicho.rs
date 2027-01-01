// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Buscar en lo que se dijo: en qué conversaciones se busca, y abrir la que se elige por el mensaje que es.

use gpui_kit::{Context, Window};

use super::{Taller, Vivo};
use crate::copias::{Copia, Copias};
use crate::dicho::{De, Hallazgo};
use crate::guardado::HiloGuardado;
use crate::paleta::LoDicho;

impl Taller {
    pub(super) fn donde_buscar(&self, cx: &Context<Self>) -> LoDicho {
        let como_se_ve = |hilo: &HiloGuardado| {
            let hilo = HiloGuardado { titulo: self.titulo(hilo.id, cx), ..hilo.clone() };
            let estado = self.estado(hilo.id, cx);
            (hilo, estado)
        };
        let hilos = self.memoria.hilos.iter().map(como_se_ve).collect();
        // En una copia queda lo que se habló antes de empezar de nuevo.
        let copias = Copias::todas(cx).iter().map(Copia::carpeta);
        LoDicho::en(self.leido.clone(), hilos, self.memoria.proyectos.iter().cloned().chain(copias).collect())
    }

    pub(super) fn abre_lo_dicho(&mut self, hallado: &Hallazgo, window: &mut Window, cx: &mut Context<Self>) {
        let id = match &hallado.fuente.de {
            De::Hilo(id) => {
                self.abre_hilo(*id, false, window, cx);
                *id
            }
            De::Suelta { proyecto, vieja } => self.sigue_en(proyecto.clone(), vieja, window, cx),
        };
        if let Some(Vivo::Charla(charla)) = self.vivos.get(&id) {
            charla.clone().update(cx, |charla, cx| charla.ve_a(hallado.sitio.clone(), cx));
        }
    }
}
