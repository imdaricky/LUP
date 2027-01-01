// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Al elegir un proyecto ya empezado, lo que el principio necesita saber de sus chats, y cómo se vuelve a uno.

use gpui_kit::*;

use super::{Taller, Vivo};
use crate::conversacion::Recado;
use crate::copias::Copias;
use crate::lanzador::Chat;

impl Taller {
    /// Los chats de esta carpeta, y los de sus copias, del más nuevo al más viejo.
    pub(super) fn dice_donde_lo_dejo(&self, cx: &mut Context<Self>) {
        let (Some(lanzador), Some(proyecto)) = (&self.lanzador, &self.memoria.proyecto) else { return };
        let suyos = self.memoria.hilos.iter().filter(|hilo| {
            let empezado = hilo.mensajes > 0 || hilo.sesion.is_some() || !hilo.borrador.trim().is_empty();
            hilo.ia.conversa() && empezado && Copias::proyecto_de(&hilo.proyecto, cx) == proyecto
        });
        let mut chats: Vec<Chat> = suyos
            .map(|hilo| {
                let charla = match self.vivos.get(&hilo.id) {
                    Some(Vivo::Charla(charla)) => Some(charla.read(cx)),
                    _ => None,
                };
                Chat {
                    id: hilo.id,
                    titulo: self.titulo(hilo.id, cx),
                    con: hilo.ia.nombre(),
                    cuando: hilo.cuando,
                    sesion: hilo.sesion.clone(),
                    borrador: charla.map_or_else(|| hilo.borrador.clone(), |charla| charla.escrito(cx)),
                    trabaja: charla.is_some_and(|charla| charla.ocupada()),
                }
            })
            .collect();
        chats.sort_by_key(|chat| std::cmp::Reverse(chat.cuando));
        lanzador.update(cx, |lanzador, cx| lanzador.recuerda(chats, cx));
    }

    /// Abre ese chat y, si hace falta, le deja escrito que siga. Mandarlo es cosa de la persona.
    pub(super) fn vuelve_al_chat(&mut self, id: u64, escribe: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.abre_hilo(id, false, window, cx);
        let (Some(escribe), Some(Vivo::Charla(charla))) = (escribe, self.vivos.get(&id)) else { return };
        if charla.read(cx).escrito(cx).trim().is_empty() {
            let recado = Recado { texto: escribe.into(), adjuntos: vec![] };
            charla.clone().update(cx, |charla, cx| charla.deja_preparado(recado, window, cx));
        }
    }
}
