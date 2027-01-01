// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El tamaño de la letra, por el lado del taller: ponerla, guardarla y la hoja en la que se elige.

use gpui_kit::*;

use super::{Taller, Vivo};
use crate::letra::{AvisoLetra, Letras, PanelLetra};

actions!(lup, [LetraDeSiempre]);

impl Taller {
    pub(super) fn las_letras(&self) -> Letras {
        Letras { texto: self.memoria.letra, codigo: self.memoria.letra_codigo }
    }

    pub(super) fn cambia_letra(&mut self, paso: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.pon_las_letras(self.las_letras().con(paso), window, cx);
    }

    pub(super) fn a_la_letra_de_siempre(&mut self, _: &LetraDeSiempre, window: &mut Window, cx: &mut Context<Self>) {
        self.pon_las_letras(Letras::de_serie(), window, cx);
    }

    fn pon_las_letras(&mut self, letras: Letras, window: &mut Window, cx: &mut Context<Self>) {
        (self.memoria.letra, self.memoria.letra_codigo) = (letras.texto, letras.codigo);
        self.pon_tema(window, cx);
        // Lo que no se ve se queda con lo que medía: al subir por el chat, daría saltos.
        for vivo in self.vivos.values() {
            if let Vivo::Charla(charla) = vivo {
                charla.update(cx, |charla, cx| charla.cambia_la_letra(cx));
            }
        }
        if let Some((panel, _)) = &self.letra {
            panel.update(cx, |panel, cx| panel.pon(letras, cx));
        }
        self.guarda(cx);
    }

    pub(super) fn abre_la_letra(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.new(|cx| PanelLetra::nuevo(self.las_letras(), window, cx));
        let oye = cx.subscribe_in(&panel, window, |este, _, aviso, window, cx| match aviso {
            AvisoLetra::Pon(letras) => este.pon_las_letras(*letras, window, cx),
            AvisoLetra::Cierra => {
                este.letra = None;
                este.vuelve(window, cx);
            }
        });
        self.letra = Some((panel, oye));
        cx.notify();
    }
}
