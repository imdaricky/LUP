// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que falla en GitHub se deja escrito en el chat que trabajó aquí el último, o en uno nuevo. No se manda.

use gpui_kit::*;

use super::{Donde, Puesto, Taller, Vivo};
use crate::cambios::{Cambios, Turnos};
use crate::conversacion::Recado;
use crate::guardado::Gusto;
use crate::idioma::t;

impl Taller {
    pub(super) fn deja_el_arreglo(&mut self, cambios: &Entity<Cambios>, recado: &str, window: &mut Window, cx: &mut Context<Self>) {
        let carpeta = cambios.read(cx).proyecto.clone();
        let chats = self.chats_de(&carpeta, cx);
        let raiz = cambios.read(cx).raiz().to_path_buf();
        let ultimo = Turnos::de(&raiz, cx).into_iter().map(|turno| turno.hilo).find(|id| chats.iter().any(|chat| chat.hilo == *id));
        let hay = ultimo.or(chats.first().map(|chat| chat.hilo));
        let id = match hay {
            Some(id) => {
                self.abre_hilo(id, true, window, cx);
                id
            }
            None => {
                let gusto = Gusto::de(self.la_de_siempre(), &self.memoria.gustos);
                let id = self.apunta(gusto, carpeta, self.memoria.modo.clone());
                if !self.despierta(id, window, cx) {
                    self.memoria.hilos.retain(|hilo| hilo.id != id);
                } else {
                    self.pone(Puesto::Hilo(id), Donde::AlLado, window, cx);
                }
                id
            }
        };
        let Some(Vivo::Charla(charla)) = self.vivos.get(&id) else {
            return cambios.update(cx, |cambios, cx| cambios.no_hay_donde(t!("No se ha podido abrir ningún chat para dejárselo."), cx));
        };
        let recado = Recado { texto: recado.to_string(), adjuntos: vec![] };
        charla.clone().update(cx, |charla, cx| charla.deja_preparado(recado, window, cx));
    }
}
