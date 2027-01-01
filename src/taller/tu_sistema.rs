// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La ventana de «Tu sistema» en el taller: abrirla, abrir sus archivos en el editor y dejar escritas sus peticiones.

use gpui_kit::*;

use super::{Taller, Vivo};
use crate::ias::Ia;
use crate::tu_sistema::{AvisoSistema, PanelSistema};

impl Taller {
    pub(super) fn abre_tu_sistema(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (proyecto, charla) = (self.memoria.proyecto.clone(), self.charla_que_sabe(cx));
        let panel = cx.new(|cx| PanelSistema::nuevo(proyecto, charla, window, cx));
        let oye = cx.subscribe_in(&panel, window, |este, _, aviso, window, cx| {
            este.tu_sistema = None;
            match aviso {
                AvisoSistema::Abre(ruta) => este.abre_archivo(ruta.clone(), None, window, cx),
                AvisoSistema::Encarga(peticion) => {
                    este.hilo_nuevo(window, cx);
                    let lanzador = este.el_lanzador(window, cx);
                    lanzador.update(cx, |lanzador, cx| lanzador.deja_escrito(peticion, window, cx));
                }
                AvisoSistema::Cierra => este.vuelve(window, cx),
            }
            cx.notify();
        });
        self.tu_sistema = Some((panel, oye));
        cx.notify();
    }

    /// Un chat de Claude abierto en este proyecto, para preguntarle por sus conexiones. Ninguno se abre por esto.
    fn charla_que_sabe(&self, cx: &App) -> Option<WeakEntity<crate::conversacion::Conversacion>> {
        let de_aqui = |id: &u64| {
            self.memoria.hilos.iter().any(|hilo| {
                hilo.id == *id && hilo.ia == Ia::Claude && Some(&hilo.proyecto) == self.memoria.proyecto.as_ref()
            })
        };
        self.vivos.iter().find_map(|(id, vivo)| match vivo {
            Vivo::Charla(charla) if de_aqui(id) && charla.read(cx).sabe_de_conexiones() => Some(charla.downgrade()),
            _ => None,
        })
    }
}
