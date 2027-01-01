// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un chat en una carpeta de la que aún no se ha dicho si uno se fía: se pregunta aquí mismo, encima del cuadro, y lo
//! que se haya escrito sale en cuanto se contesta. También cuando la carpeta cambia a mitad.

use gpui_kit::*;

use super::piezas::ANCHO;
use super::{AvisoHilo, Conversacion, Recado};
use crate::confianza::{AvisoDuda, Confianza, Duda};
use crate::hilo::Estado;

#[derive(Default)]
pub(super) struct ConDudas {
    duda: Option<Entity<Duda>>,
    _oye: Option<[Subscription; 2]>,
}

impl ConDudas {
    pub fn hay(&self) -> bool {
        self.duda.is_some()
    }
}

impl Conversacion {
    /// Si hay algo que contestar antes de abrir nada. Deja puesta la pregunta, o la quita.
    pub(super) fn falta_fiarse(&mut self, cx: &mut Context<Self>) -> bool {
        let antes = self.dudas.duda.take();
        let es_nueva = antes.is_none();
        self.dudas.duda = Duda::de(&self.hilo.proyecto, antes, false, cx);
        match &self.dudas.duda {
            None => self.dudas._oye = None,
            Some(duda) if es_nueva => {
                let oye = cx.subscribe(duda, |_, _, aviso, cx| {
                    if let AvisoDuda::Archivo(ruta) = aviso {
                        cx.emit(AvisoHilo::Archivo(ruta.clone(), None));
                    }
                });
                self.dudas._oye = Some([oye, cx.observe_global::<Confianza>(Self::se_ha_contestado)]);
            }
            Some(_) => {}
        }
        cx.notify();
        self.dudas.hay()
    }

    /// Lo que se quería mandar espera el primero.
    pub(super) fn espera_a_fiarse(&mut self, recado: Recado, cx: &mut Context<Self>) {
        self.cola.push_front(recado);
        self.pasa_a(Estado::Espera, cx);
        cx.notify();
    }

    /// Puede haberse contestado desde otro chat de la misma carpeta, o desde el principio.
    fn se_ha_contestado(&mut self, cx: &mut Context<Self>) {
        if !self.dudas.hay() || self.falta_fiarse(cx) {
            return;
        }
        if self.estado == Estado::Espera && self.permisos.is_empty() {
            self.pasa_a(Estado::Quieta, cx);
        }
        if !self.trabaja()
            && let Some(primero) = self.cola.pop_front()
        {
            self.manda(primero, cx);
        }
    }

    pub(super) fn la_duda(&self) -> Option<impl IntoElement + use<>> {
        let duda = self.dudas.duda.clone()?;
        Some(div().w_full().max_w(ANCHO).pb_3().child(duda))
    }
}
