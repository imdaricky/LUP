// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Cuando no estás»: lo que se elige en Ajustes, y el repaso de cada minuto, que duerme los chats parados y mira si
//! alguno lleva rato callado.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;

use super::{Taller, Vivo};
use crate::gasto::ocupan::Abierto;
use crate::hilo::Estado;
use crate::idioma::{di, t};
use crate::solo::a_medias::AMedias;
use crate::solo::{AlCerrar, SinTi, campana, tarda};

const CADA: u64 = 60;

/// Uno de los de encender y apagar: cómo se llama, si está puesto y qué cambia.
type Interruptor = (&'static str, fn(&SinTi) -> bool, fn(&mut SinTi));

const INTERRUPTORES: [Interruptor; 5] = [
    ("El lobo junto al reloj de Windows", |uno| uno.icono, |uno| uno.icono = !uno.icono),
    ("Un sonido cuando alguien te necesita", |uno| uno.suena, |uno| uno.suena = !uno.suena),
    ("Seguir al reiniciarse el plan", |uno| uno.con_el_plan, |uno| uno.con_el_plan = !uno.con_el_plan),
    ("Seguir al abrir con lo que se cortó", |uno| uno.al_abrir, |uno| uno.al_abrir = !uno.al_abrir),
    ("Dormir los chats parados", |uno| uno.duerme, |uno| uno.duerme = !uno.duerme),
];

/// Lo que sale en Ajustes.
pub(super) fn en_el_menu(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    menu.submenu_with_icon(Some(Icon::new(IconName::Moon)), t!("Cuando no estás"), window, cx, |menu, _, cx| {
        let puesto = SinTi::puesto(cx);
        let al_cerrar = [
            (t!("Preguntar"), None),
            (t!("Que sigan sin la ventana"), Some(AlCerrar::Sigue)),
            (t!("Cerrar del todo"), Some(AlCerrar::Cierra)),
        ];
        let menu = al_cerrar.into_iter().fold(menu.label(t!("Al cerrar con una IA trabajando")), |menu, (nombre, cual)| {
            menu.item(PopupMenuItem::new(nombre).checked(puesto.al_cerrar == cual).on_click(move |_, _, cx| {
                SinTi::cambia(cx, |sin_ti| sin_ti.al_cerrar = cual);
            }))
        });
        INTERRUPTORES.into_iter().fold(menu.separator(), |menu, (nombre, esta, cambia)| {
            menu.item(PopupMenuItem::new(di(nombre)).checked(esta(&puesto)).on_click(move |_, _, cx| SinTi::cambia(cx, cambia)))
        })
    })
}

impl Taller {
    /// Con la ventana ya hecha.
    pub(super) fn empieza_sin_ti(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pon_la_bandeja(cx);
        let sigue = cx.observe_global::<SinTi>(|este, cx| {
            este.memoria.sin_ti = SinTi::puesto(cx);
            este.pon_la_bandeja(cx);
            este.guarda(cx);
        });
        self.suscripciones.push(sigue);
        if SinTi::puesto(cx).al_abrir {
            self.sigue_lo_cortado(window, cx);
        }
        cx.spawn(async move |este, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(tarda("LUP_REPASO", CADA))).await;
                if este.update(cx, |este, cx| este.repasa_los_parados(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Solo si la persona lo ha elegido: si no, cada chat ofrece «Continuar».
    fn sigue_lo_cortado(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for id in AMedias::los_de_antes(cx) {
            if self.despierta(id, window, cx)
                && let Some(Vivo::Charla(charla)) = self.vivos.get(&id)
            {
                charla.clone().update(cx, |charla, cx| charla.continua(cx));
            }
        }
    }

    fn repasa_los_parados(&mut self, cx: &mut Context<Self>) {
        let duerme = SinTi::puesto(cx).duerme;
        let charlas: Vec<_> = self
            .vivos
            .iter()
            .filter_map(|(id, vivo)| match vivo {
                Vivo::Charla(charla) if duerme && !self.se_mira(*id) => Some(charla.clone()),
                _ => None,
            })
            .collect();
        for charla in charlas {
            charla.update(cx, |charla, cx| charla.duerme_si_puede(cx));
        }
        self.cuenta_junto_al_reloj(cx);
        // Que alguien se quede callado no lo dice nadie: hay que volver a mirarlo.
        if self.trabajando(cx) > 0 {
            cx.notify();
        }
    }

    /// Los chats con su IA abierta.
    pub(super) fn los_abiertos(&self, cx: &App) -> Vec<Abierto> {
        let abierto = |id: u64| match self.vivos.get(&id) {
            Some(Vivo::Charla(charla)) => Some(Abierto { titulo: self.titulo(id, cx), proceso: charla.read(cx).proceso()? }),
            _ => None,
        };
        self.memoria.hilos.iter().filter_map(|hilo| abierto(hilo.id)).collect()
    }

    /// Alguien que no se está mirando necesita a la persona.
    pub(super) fn avisa_con_sonido(&self, estado: Estado, cx: &App) {
        if estado.te_llama() && SinTi::puesto(cx).suena {
            campana::suena();
        }
    }
}
