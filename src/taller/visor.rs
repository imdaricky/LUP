// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una imagen de un chat a toda la ventana. Debajo sigue todo como estaba.

use gpui_kit::*;

use super::Taller;
use crate::imagenes::Una;
use crate::visor::{AvisoVisor, Visor};

impl Taller {
    pub(super) fn abre_el_visor(&mut self, unas: Vec<Una>, cual: usize, window: &mut Window, cx: &mut Context<Self>) {
        let visor = cx.new(|cx| Visor::nuevo(unas, cual, cx));
        let oye = cx.subscribe_in(&visor, window, |este, _, aviso, window, cx| match aviso {
            AvisoVisor::Cierra => {
                este.visor = None;
                este.vuelve(window, cx);
            }
        });
        window.focus(&visor.focus_handle(cx), cx);
        self.visor = Some((visor, oye));
        cx.notify();
    }
}
