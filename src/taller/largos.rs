// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo de los chats largos que es de toda la ventana: lo elegido, y las copias de las conversaciones.

use std::time::Duration;

use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use super::{Taller, VeMemoria};
use crate::guardado;
use crate::idioma::t;
use crate::largos::Largos;
use crate::largos::hoja::AvisoHoja;
use crate::largos::panel::PanelLargos;
use crate::recuerdos::panel::PanelRecuerdos;
use crate::recuerdos::{self, Recuerdos};
use crate::resguardo;
use crate::sistema;

/// «Chats largos» o la memoria de un proyecto: una cada vez, y por encima de todo.
pub(super) type LaHoja = (AnyView, Subscription);

impl Taller {
    pub(super) fn abre_los_largos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.new(|cx| PanelLargos::nuevo(window, cx));
        let oye = cx.subscribe_in(&panel, window, |este, _, aviso, window, cx| este.oye_a_la_hoja(aviso, window, cx));
        self.hoja = Some((panel.into(), oye));
        cx.notify();
    }

    /// La del proyecto en el que se está. `escrito` es algo que se quiere recordar y hay que acortar antes.
    pub(super) fn abre_la_memoria(&mut self, escrito: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(carpeta) = self.donde_se_mira() else { return };
        let proyecto = recuerdos::de_quien(&carpeta, cx);
        let panel = cx.new(|cx| PanelRecuerdos::nuevo(proyecto, escrito, window, cx));
        let oye = cx.subscribe_in(&panel, window, |este, _, aviso, window, cx| este.oye_a_la_hoja(aviso, window, cx));
        self.hoja = Some((panel.into(), oye));
        cx.notify();
    }

    pub(super) fn al_ver_la_memoria(&mut self, _: &VeMemoria, window: &mut Window, cx: &mut Context<Self>) {
        self.abre_la_memoria(String::new(), window, cx);
    }

    fn oye_a_la_hoja(&mut self, aviso: &AvisoHoja, window: &mut Window, cx: &mut Context<Self>) {
        match aviso {
            AvisoHoja::Memoria => self.abre_la_memoria(String::new(), window, cx),
            AvisoHoja::Cierra => {
                self.hoja = None;
                self.vuelve(window, cx);
                cx.notify();
            }
        }
    }

    pub(super) fn vigila_los_recuerdos(cx: &mut Context<Self>) -> Subscription {
        cx.observe_global::<Recuerdos>(|este, cx| {
            este.memoria.recuerdos = Recuerdos::puestos(cx);
            este.guarda(cx);
        })
    }

    pub(super) fn vigila_los_largos(cx: &mut Context<Self>) -> Subscription {
        cx.observe_global::<Largos>(|este, cx| {
            let nuevo = Largos::puesto(cx);
            let se_enciende = nuevo.copia && !este.memoria.largos.copia;
            este.memoria.largos = nuevo;
            este.guarda(cx);
            if se_enciende {
                este.copia_las_conversaciones(cx);
            }
        })
    }

    /// Las de todos los chats, también los que no se abran hoy: a Claude le da igual que Lup esté abierto para borrarlas.
    /// De las que no han cambiado solo se mira el final.
    pub(super) fn copia_las_conversaciones(&self, cx: &mut Context<Self>) {
        if !Largos::puesto(cx).copia {
            return;
        }
        let hilos = self.memoria.hilos.clone();
        cx.background_spawn(async move {
            let sitio = guardado::sitio();
            for hilo in &hilos {
                // Si una no se deja, las demás sí: al hablar en la suya se dirá.
                resguardo::guarda(&sitio, hilo).ok();
            }
        })
        .detach();
    }

    /// El chat se quita de la lista: su copia, a la papelera de Windows.
    pub(super) fn quita_su_copia(&self, id: u64, window: &Window, cx: &mut Context<Self>) {
        let Some(hilo) = self.guardado(id).filter(|hilo| hilo.ia.conversa()).cloned() else { return };
        let (ventana, titulo) = (sistema::asa(window), self.titulo(id, cx));
        cx.spawn(async move |este, cx| {
            // Lo último que dijo puede estar guardándose todavía.
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let Ok(los_demas) = este.read_with(cx, |este, _| este.memoria.hilos.clone()) else { return };
            let quita = async move { resguardo::quita(&guardado::sitio(), &hilo, &los_demas, ventana) };
            if let Err(porque) = cx.background_spawn(quita).await {
                let dicho = t!("«{titulo}» ya no está en la lista, pero su copia sigue en el disco. {porque}");
                este.update(cx, |este, cx| este.avisa(Notification::warning(dicho), cx)).ok();
            }
        })
        .detach();
    }
}
