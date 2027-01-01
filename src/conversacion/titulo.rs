// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo se llama esta conversación: la primera frase, el nombre corto que le pone Claude o, si la persona lo ha
//! encendido, uno que diga de verdad de qué va.

use gpui_kit::*;

use super::{AvisoHilo, Conversacion};
use crate::ayuda::{self, Ayuda, DeDonde, Encargo, titulos};
use crate::historial;
use crate::ias::Ia;
use crate::motor::herramienta::{primera_linea, recorta};

impl Conversacion {
    /// Se le ha escrito algo más.
    pub(super) fn cuenta_un_mensaje(&mut self, texto: &str) {
        self.hilo.mensajes += 1;
        if self.hilo.titulo.is_empty() {
            self.hilo.titulo = recorta(&primera_linea(texto), 60);
        }
    }

    /// Claude pone un nombre corto a cada conversación: se lee mejor que la primera frase cortada.
    pub(super) fn busca_su_nombre(&self, cx: &mut Context<Self>) {
        let (Ia::Claude, false, None, Some(sesion)) =
            (self.hilo.ia, self.hilo.titulo_a_mano, self.hilo.titulado, self.hilo.sesion.clone())
        else {
            return;
        };
        let proyecto = self.hilo.proyecto.clone();
        let busca = cx.background_spawn(async move { historial::nombre_de(&proyecto, &sesion) });
        cx.spawn(async move |este, cx| {
            let Some(nombre) = busca.await else { return };
            // Mientras se buscaba, el lobo ha podido ponerle otro mejor.
            este.update(cx, |este, cx| {
                if este.hilo.titulado.is_none() {
                    este.se_llama(nombre, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Un título que diga de qué va, si la persona lo ha encendido y ya le toca otro.
    pub(super) fn pide_un_titulo(&mut self, cx: &mut Context<Self>) {
        let ayuda = Ayuda::puesta(cx);
        let le_toca = !self.hilo.titulo_a_mano && titulos::le_toca(self.hilo.mensajes, self.hilo.titulado);
        if self.titulando || !le_toca || !ayuda.titula_a(self.hilo.ia) {
            return;
        }
        let quien = match Ayuda::quien(cx) {
            Ok(quien) => quien,
            Err(porque) => return Ayuda::no_ha_podido(porque, cx),
        };
        let se_ve = ayuda::lo_dicho(&self.charla.piezas);
        let de = match (self.hilo.ia, &self.hilo.sesion) {
            (Ia::Claude, Some(sesion)) => {
                DeDonde::Claude { proyecto: self.hilo.proyecto.clone(), sesion: sesion.clone(), se_ve }
            }
            _ => DeDonde::SeVe(se_ve),
        };
        let tiene = self.hilo.titulado.map(|_| self.hilo.titulo.clone()).unwrap_or_default();
        let encargo = Encargo { quien, ayuda, de, tiene };
        self.titulando = true;
        let pide = cx.background_spawn(async move { ayuda::titula(encargo) });
        cx.spawn(async move |este, cx| {
            let dicho = pide.await;
            este.update(cx, |este, cx| {
                este.titulando = false;
                Ayuda::cambia(cx, |ayuda| ayuda.apunta(&dicho));
                if let Ok(titulado) = dicho {
                    este.lo_titula(titulado.que, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Le pone el título del lobo, si entretanto no se lo ha puesto la persona. Aunque no haya salido ninguno se da por
    /// hecho: pedirlo otra vez en cada turno sería gastar sin que nadie lo sepa.
    pub fn lo_titula(&mut self, titulo: Option<String>, cx: &mut Context<Self>) {
        if !self.hilo.titulo_a_mano {
            self.hilo.titulado = Some(self.hilo.mensajes);
            self.hilo.titulo = titulo.unwrap_or_else(|| self.hilo.titulo.clone());
            cx.emit(AvisoHilo::Cambia);
            cx.notify();
        }
    }

    fn se_llama(&mut self, titulo: String, cx: &mut Context<Self>) {
        if !self.hilo.titulo_a_mano && self.hilo.titulo != titulo {
            self.hilo.titulo = titulo;
            cx.emit(AvisoHilo::Cambia);
            cx.notify();
        }
    }
}
