// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un mensaje que Lup deja hecho en el cuadro, para que la persona lo lea, lo cambie y lo mande ella.

use gpui_kit::*;

use super::{Conversacion, Recado};

impl Conversacion {
    /// Detrás de lo que ya hubiera escrito, que no se pierde.
    pub fn deja_preparado(&mut self, recado: Recado, window: &mut Window, cx: &mut Context<Self>) {
        let antes = self.entrada.read(cx).value();
        let junto = if antes.trim().is_empty() { recado.texto } else { format!("{}\n\n{}", antes.trim_end(), recado.texto) };
        self.entrada.update(cx, |entrada, cx| {
            entrada.set_value(junto, window, cx);
            entrada.focus(window, cx);
        });
        self.adjuntos.extend(recado.adjuntos);
        cx.notify();
    }
}
