// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Claves y proveedores» en la ventana: se abre por encima de todo, desde Ajustes, `Ctrl K` o donde se elige el modelo.

use gpui_kit::*;

use super::Taller;
use crate::claves::{AvisoClaves, VentanaDeClaves};

impl Taller {
    pub(super) fn abre_las_claves(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ventana = cx.new(|cx| VentanaDeClaves::nueva(window, cx));
        let oye = cx.subscribe_in(&ventana, window, |este, _, aviso, window, cx| match aviso {
            AvisoClaves::Cierra => {
                este.claves = None;
                cx.notify();
                // Se puede haber venido desde «El lobo te ayuda».
                match &este.ayuda {
                    Some((panel, _)) => panel.focus_handle(cx).focus(window, cx),
                    None => este.vuelve(window, cx),
                }
            }
        });
        self.claves = Some((ventana, oye));
        cx.notify();
    }
}
