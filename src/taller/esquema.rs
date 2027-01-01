// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El esquema de los agentes de un hilo: en el sitio de su chat, que es donde se abre, o en su propio hueco al lado. Solo hay
//! uno: al ponerlo en un sitio se va del otro.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Selectable as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Puesto, Taller, VeEsquema, Vivo};
use crate::conversacion::Hoja;
use crate::esquema::{AvisoEsquema, Esquema};
use crate::mesa::Donde;
use crate::tema::ConTintes as _;

impl Taller {
    pub(super) fn hueco_del_esquema(&self, id: u64) -> Option<u64> {
        self.mesa.busca(|puesto| matches!(puesto, Puesto::Esquema(otro, _) if *otro == id))
    }

    /// Los agentes de quién se enseñan: los del chat que se mira o, si no tiene, los del último que los tenga.
    pub(super) fn quien_tiene_agentes(&self, cx: &App) -> Option<u64> {
        let tiene = |id: &u64| matches!(self.vivos.get(id), Some(Vivo::Charla(charla)) if charla.read(cx).tiene_agentes());
        let delante = match self.mesa.activo().map(|hueco| &hueco.cosa) {
            Some(Puesto::Hilo(id) | Puesto::Esquema(id, _)) => Some(*id),
            _ => None,
        };
        delante.filter(tiene).or_else(|| self.mirados.iter().rev().copied().find(tiene))
    }

    pub(super) fn al_ver_esquema(&mut self, _: &VeEsquema, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.quien_tiene_agentes(cx) else { return };
        if let Some(hueco) = self.hueco_del_esquema(id) {
            return self.enfoca(hueco, window, cx);
        }
        // Con las mismas teclas se va y se vuelve.
        let delante = matches!(self.mesa.activo().map(|hueco| &hueco.cosa), Some(Puesto::Hilo(otro)) if *otro == id);
        match self.vivos.get(&id) {
            Some(Vivo::Charla(charla)) if delante && charla.read(cx).se_ve_el_esquema() => {
                charla.clone().update(cx, |charla, cx| charla.pon(Hoja::Chat, window, cx));
            }
            _ => self.ve_la_hoja(id, Hoja::Esquema, window, cx),
        }
    }

    /// Lo hablado o el esquema, en el hueco de ese hilo.
    pub(super) fn ve_la_hoja(&mut self, id: u64, hoja: Hoja, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(hueco) = self.hueco_del_esquema(id).filter(|_| hoja == Hoja::Esquema) {
            self.quita_hueco(hueco, window, cx);
        }
        self.abre_hilo(id, true, window, cx);
        if let Some(Vivo::Charla(charla)) = self.vivos.get(&id) {
            charla.clone().update(cx, |charla, cx| charla.pon(hoja, window, cx));
        }
        cx.notify();
    }

    /// «Chat» y «Esquema», en la cabecera de un hilo que ha puesto a trabajar a alguien. Donde no caben las dos palabras se
    /// quedan en dos iconos.
    pub(super) fn conmutador(&self, hueco: u64, id: u64, cabe: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Vivo::Charla(charla)) = self.vivos.get(&id) else { return None };
        let charla = charla.read(cx);
        let esta = charla.hoja();
        if !charla.tiene_agentes() && esta == Hoja::Chat {
            return None;
        }
        let t = cx.t();
        let uno = |hoja: Hoja, nombre: &'static str, icono: IconName, explica: &'static str, cx: &mut Context<Self>| {
            let aqui = hoja == esta;
            let color = if aqui { t.lana() } else { t.lana_tenue() };
            Button::new((nombre, hueco))
                .ghost()
                .xsmall()
                .selected(aqui)
                .rounded(crate::tema::esquina(5.))
                .map(|boton| if cabe { boton.label(nombre).px_2() } else { boton.icon(Icon::new(icono).text_color(color)) })
                .text_color(color)
                .tooltip(explica)
                .accessibility_label(explica)
                .on_click(cx.listener(move |este, _, window, cx| este.ve_la_hoja(id, hoja, window, cx)))
        };
        let chat = uno(Hoja::Chat, "Chat", IconName::MessageSquare, "Ver el chat", cx);
        let esquema = uno(Hoja::Esquema, "Esquema", IconName::Workflow, "Ver el esquema de sus agentes (Ctrl Mayús E)", cx);
        let caja = div().h_flex().flex_none().p(px(2.)).gap(px(2.)).rounded(crate::tema::esquina(8.)).border_1().border_color(t.hebra());
        Some(caja.child(chat).child(esquema).into_any_element())
    }

    /// A la derecha de su chat, que vuelve a lo hablado. Si ya está, se va a él.
    pub(super) fn abre_el_esquema(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(hueco) = self.hueco_del_esquema(id) {
            return self.enfoca(hueco, window, cx);
        }
        let Some(Vivo::Charla(charla)) = self.vivos.get(&id) else { return };
        let charla = charla.clone();
        if let Some(hueco) = self.hueco_de(id) {
            self.mesa.activa(hueco);
        }
        charla.update(cx, |charla, cx| {
            charla.pon(Hoja::Chat, window, cx);
            charla.con_esquema(true, cx);
        });
        let esquema = cx.new(|cx| Esquema::nuevo(&charla, false, cx));
        cx.observe_release(&esquema, move |_, _, cx| charla.update(cx, |charla, cx| charla.con_esquema(false, cx))).detach();
        cx.subscribe_in(&esquema, window, move |este, _, aviso, window, cx| este.oye_al_esquema(id, aviso, window, cx)).detach();
        self.pone(Puesto::Esquema(id, esquema), Donde::AlLado, window, cx);
    }

    fn oye_al_esquema(&mut self, id: u64, aviso: &AvisoEsquema, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hueco) = self.hueco_del_esquema(id) else { return };
        match aviso {
            AvisoEsquema::Ensena if self.hueco_de(id).is_some() => {}
            AvisoEsquema::Ensena => {
                self.mesa.activa(hueco);
                self.abre_hilo(id, true, window, cx);
                self.enfoca(hueco, window, cx);
            }
            AvisoEsquema::AlChat => {
                self.mesa.activa(hueco);
                self.abre_hilo(id, true, window, cx);
            }
            AvisoEsquema::AlLado => {}
            AvisoEsquema::Cierra => {
                self.quita_hueco(hueco, window, cx);
                if let Some(chat) = self.hueco_de(id) {
                    self.enfoca(chat, window, cx);
                }
            }
        }
    }
}
