// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Al elegir una carpeta que trae cosas que se ponen en marcha solas, lo primero es decir si uno se fía de ella.

use gpui_kit::*;

use super::{AvisoLanzador, Lanzador};
use crate::confianza::{AvisoDuda, Confianza, Duda};

/// La pregunta, mientras no se conteste.
#[derive(Default)]
pub(super) struct ConDudas {
    duda: Option<Entity<Duda>>,
    _oye: Option<Subscription>,
    _contestan: Option<Subscription>,
}

impl ConDudas {
    pub fn hay(&self) -> bool {
        self.duda.is_some()
    }

    pub fn duda(&self) -> Option<Entity<Duda>> {
        self.duda.clone()
    }
}

impl Lanzador {
    /// Mira la carpeta elegida. Mientras haya algo que contestar no se abre ninguna IA, ni para saber sus modelos.
    pub(super) fn mira_si_se_fia(&mut self, cx: &mut Context<Self>) {
        let antes = self.dudas.duda.take();
        let suya = antes.as_ref().map(Entity::entity_id);
        self.dudas.duda = self.proyecto.as_deref().and_then(|proyecto| Duda::de(proyecto, antes, true, cx));
        if let Some(duda) = self.dudas.duda.as_ref().filter(|duda| Some(duda.entity_id()) != suya) {
            self.dudas._oye = Some(cx.subscribe(duda, |_, _, aviso, cx| {
                cx.emit(match aviso {
                    AvisoDuda::Archivo(ruta) => AvisoLanzador::Archivo(ruta.clone(), None),
                    AvisoDuda::Otra => AvisoLanzador::OtraCarpeta,
                });
            }));
        }
        self.dudas._contestan.get_or_insert_with(|| {
            cx.observe_global::<Confianza>(|este, cx| {
                if este.dudas.hay() {
                    este.pon_proyecto(este.proyecto.clone(), este.proyectos.clone(), cx);
                }
            })
        });
    }
}
