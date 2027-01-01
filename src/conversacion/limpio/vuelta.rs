// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Volver a como estaba el chat antes de limpiar: la conversación de antes sigue entera, y se sigue con ella. Mientras no
//! se mande nada se puede deshacer, igual que al volver a un mensaje.

use gpui_kit::*;

use super::super::ha_cambiado::HaCambiado;
use super::{AvisoHilo, Conversacion, Recado};
use crate::charla::{Charla, Pieza};
use crate::guardado;
use crate::hilo::Estado;
use crate::ias::Ia;
use crate::idioma::t;
use crate::largos::nota;
use crate::volver::copia::{self, HABLADO};

impl Conversacion {
    /// De las de más arriba no: lo que se habló después quedaría en medio.
    pub(super) fn es_la_ultima_limpieza(&self, ix: usize) -> bool {
        let piezas = &self.charla.piezas;
        let es_suya = ix > 0 && matches!(piezas.get(ix), Some(Pieza::Limpio(como)) if como.sesion.is_some());
        es_suya && self.se_ve_lo_hablado() && piezas[ix - 1] == Pieza::DeNuevo && !piezas[ix..].contains(&Pieza::DeNuevo)
    }

    pub(super) fn vuelve_a_antes_de_limpiar(&mut self, ix: usize, cx: &mut Context<Self>) {
        if !self.es_la_ultima_limpieza(ix) || self.ocupada() || self.de_mudanza {
            return;
        }
        let Some(Pieza::Limpio(como)) = self.charla.piezas.get(ix).cloned() else { return };
        let mut vuelta = self.hilo.como_estaba(t!("como estaba antes de limpiar").into());
        vuelta.hablado = true;
        if self.hilo.ia == Ia::Claude {
            let suyo = self.hilo.antes.iter().rposition(|tramo| tramo.limpio.as_ref() == Some(&como));
            let Some(suyo) = suyo else { return };
            self.hilo.antes.truncate(suyo);
        } else {
            // De esto no hay más copia que la de Lup, y ahora se va a guardar recortado.
            let sitio = copia::sitio_para(&guardado::sitio(), self.hilo.id);
            if let Err(error) = guardado::escribe_json(&sitio.join(HABLADO), &self.charla.piezas) {
                let aviso = t!("No se ha vuelto: no se ha podido guardar lo hablado. {error}");
                return self.nueva_pieza(Pieza::Aviso(aviso), cx);
            }
            vuelta.copia = Some(sitio);
        }
        self.suelta_el_motor();
        self.cierra_lo_de_volver(cx);
        self.hilo.vueltas.push(vuelta);
        let ha_seguido = self.charla.se_ha_hablado();
        (self.hilo.sesion, self.hilo.corte, self.hilo.lleno) = (como.sesion, None, como.lleno);
        self.medidor.sin_cache();
        self.hilo.mudado = ha_seguido.then(|| nota::HA_VUELTO.into());
        self.ahora_no_limpia(cx);
        self.agentes.de_nuevo();
        self.enviado = Recado::default();
        self.ha_cambiado = HaCambiado::default();
        (self.desde, self.tardo) = (None, None);
        self.marcado.desmarca(cx);
        self.charla = Charla::con(self.charla.piezas[..ix - 1].to_vec());
        self.textos.clear();
        self.abiertas.retain(|otra| *otra + 1 < ix);
        let cuantas = self.charla.piezas.len();
        self.lista.update(cx, |lista, cx| {
            lista.reset(cuantas, cx);
            lista.scroll_to_end(cx);
        });
        if self.hilo.ia == Ia::Claude {
            // Hay que saber por dónde va en el archivo de la de antes.
            self.relee(cx);
        } else {
            self.guarda(cx);
        }
        self.pasa_a(Estado::Quieta, cx);
        cx.emit(AvisoHilo::Cambia);
        cx.notify();
    }
}
