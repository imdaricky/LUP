// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Agentes» en la ventana: se abre por encima de todo, y desde ahí o desde un chat se instala una IA, se entra con su
//! cuenta, se pone al día o se le pone una clave.

use std::time::Duration;

use gpui_kit::*;

use super::{Taller, Vivo};
use crate::cuentas::{Agentes, AvisoAgentes, Cuentas, Paso, Pestana};
use crate::ias::{Ia, Instaladas};
use crate::idioma::t;

/// Lo que tarda en cerrarse del todo el programa de una IA al soltarla: en uso, Windows no deja cambiarlo.
const SE_CIERRA: Duration = Duration::from_millis(2_500);
/// Al abrir Lup hay cosas más urgentes que mirar si se ha entrado.
const SIN_PRISA: Duration = Duration::from_secs(3);

impl Taller {
    /// Con `ia`, ya desplegada; y con `paso`, empezándolo.
    pub(super) fn abre_tus_ias(&mut self, ia: Option<Ia>, paso: Option<Paso>, window: &mut Window, cx: &mut Context<Self>) {
        self.abre_los_agentes(Pestana::Conectar, ia, window, cx);
        // Si hace falta instalar algo más, antes se cuenta.
        let sin_preguntar = |ia: Ia| !(ia.pide_node() && Instaladas::npm(cx).is_none());
        if let (Some(ia), Some(paso)) = (ia, paso)
            && (paso != Paso::Instala || sin_preguntar(ia))
        {
            self.da_el_paso(ia, paso, cx);
        }
        cx.notify();
    }

    pub(super) fn abre_las_claves(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.abre_los_agentes(Pestana::Claves, None, window, cx);
    }

    fn abre_los_agentes(&mut self, en: Pestana, ia: Option<Ia>, window: &mut Window, cx: &mut Context<Self>) {
        let hoja = cx.new(|cx| Agentes::nueva(en, ia, window, cx));
        let oye = cx.subscribe_in(&hoja, window, |este, _, aviso, window, cx| match aviso {
            AvisoAgentes::Pide(ia, paso) => este.da_el_paso(*ia, *paso, cx),
            AvisoAgentes::Usa(ia) => {
                (este.agentes, este.ayuda) = (None, None);
                este.hilo_nuevo(window, cx);
                este.el_lanzador(window, cx).update(cx, |lanzador, cx| lanzador.solo_con(*ia, cx));
            }
            AvisoAgentes::Cierra => {
                este.agentes = None;
                cx.notify();
                // Se puede haber venido desde «El lobo te ayuda».
                match &este.ayuda {
                    Some((panel, _)) => panel.focus_handle(cx).focus(window, cx),
                    None => este.vuelve(window, cx),
                }
            }
        });
        self.agentes = Some((hoja, oye));
        cx.notify();
    }

    pub(super) fn da_el_paso(&mut self, ia: Ia, paso: Paso, cx: &mut Context<Self>) {
        // Lo que ha fallado se quita de en medio para volver a probar.
        if Cuentas::gestion(ia, cx).is_some_and(|gestion| gestion.fallo.is_some()) {
            Cuentas::cancela(ia, cx);
        }
        match paso {
            Paso::PonAlDia => self.pon_al_dia(ia, cx),
            paso => Cuentas::empieza(ia, paso, cx),
        }
    }

    /// Antes hay que cerrarla en todos los chats, y a la que está trabajando no se la corta.
    fn pon_al_dia(&mut self, ia: Ia, cx: &mut Context<Self>) {
        let charlas = self.vivos.values().filter_map(|vivo| if let Vivo::Charla(charla) = vivo { Some(charla.clone()) } else { None });
        let suyas: Vec<_> = charlas.filter(|charla| charla.read(cx).hilo.ia == ia).collect();
        if suyas.iter().any(|charla| charla.read(cx).ocupada()) {
            let porque = t!("Está trabajando en un chat: prueba cuando acabe.");
            return Cuentas::no_puede(ia, Paso::PonAlDia, porque.into(), cx);
        }
        let abiertas = suyas.iter().filter(|charla| charla.update(cx, |charla, _| charla.descansa())).count();
        Cuentas::pon_al_dia(ia, if abiertas > 0 { SE_CIERRA } else { Duration::ZERO }, cx);
    }

    /// Al abrir Lup, y sin prisa: en cuáles se ha entrado y de cuáles hay una más nueva.
    pub(super) fn mira_las_cuentas(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |este, cx| {
            while !cx.update(|cx| Instaladas::se_sabe(cx)) {
                cx.background_executor().timer(Duration::from_millis(500)).await;
            }
            cx.background_executor().timer(SIN_PRISA).await;
            este.update(cx, |_, cx| {
                Cuentas::pregunta_quien_esta(cx);
                Cuentas::mira_si_hay_nuevas(cx);
            })
            .ok();
        })
        .detach();
    }
}
