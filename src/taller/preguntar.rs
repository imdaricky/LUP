// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Preguntar a una IA por lo que se tiene marcado en un archivo: se deja nombrado en su cuadro, y lo demás lo escribe
//! la persona.

use std::path::Path;

use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use super::{AlPrincipio, Puesto, Taller, Vivo};
use crate::archivo::Archivo;
use crate::idioma::t;
use crate::piezas::nombre_de;

impl Taller {
    pub(super) fn pregunta_por(
        &mut self,
        archivo: &Entity<Archivo>,
        guardado: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ruta = archivo.read(cx).ruta.clone();
        let lineas = archivo.read(cx).lineas_marcadas(cx);
        let charla = self.chat_a_mano(&ruta).and_then(|id| match self.vivos.get(&id) {
            Some(Vivo::Charla(charla)) => Some((id, charla.clone())),
            _ => None,
        });
        if let Some((id, charla)) = charla {
            self.abre_hilo(id, false, window, cx);
            charla.update(cx, |charla, cx| charla.nombra(&ruta, lineas, window, cx));
        } else {
            match self.mesa.busca_aqui(Puesto::es_el_lanzador) {
                Some(hueco) => self.enfoca(hueco, window, cx),
                None => self.al_principio(&AlPrincipio, window, cx),
            }
            let lanzador = self.el_lanzador(window, cx);
            lanzador.update(cx, |lanzador, cx| lanzador.nombra(&ruta, lineas, window, cx));
        }
        if guardado {
            let nombre = nombre_de(&ruta);
            let dicho = t!("«{nombre}» tenía cambios sin guardar y se ha guardado: la IA lo lee del disco.");
            self.avisa(Notification::info(dicho), cx);
        }
    }

    /// El último chat que se ha mirado de los que trabajan en la carpeta de ese archivo.
    fn chat_a_mano(&self, ruta: &Path) -> Option<u64> {
        let en_la_mesa: Vec<u64> = self
            .mesa
            .huecos()
            .filter_map(|hueco| match hueco.cosa {
                Puesto::Hilo(id) => Some(id),
                _ => None,
            })
            .collect();
        el_mas_a_mano(&self.mirados, &en_la_mesa, |id| {
            matches!(self.vivos.get(&id), Some(Vivo::Charla(_)))
                && self.guardado(id).is_some_and(|hilo| ruta.starts_with(&hilo.proyecto))
        })
    }
}

/// Primero los que se ven, y de ellos el último que se ha mirado.
fn el_mas_a_mano(mirados: &[u64], en_la_mesa: &[u64], vale: impl Fn(u64) -> bool) -> Option<u64> {
    let se_ven = mirados.iter().rev().filter(|id| en_la_mesa.contains(id));
    se_ven.chain(en_la_mesa).chain(mirados.iter().rev()).copied().find(|id| vale(*id))
}

#[cfg(test)]
mod pruebas {
    use super::el_mas_a_mano;

    #[test]
    fn se_pregunta_en_el_ultimo_chat_que_se_ha_mirado() {
        let todos = |_| true;
        assert_eq!(el_mas_a_mano(&[1, 3, 2], &[1, 2, 3], todos), Some(2));
        // Uno que se ha cerrado está menos a mano que otro que se ve, aunque a ese no se le haya mirado aún.
        assert_eq!(el_mas_a_mano(&[1, 2], &[1, 3], todos), Some(1));
        assert_eq!(el_mas_a_mano(&[2], &[3], todos), Some(3));
        assert_eq!(el_mas_a_mano(&[1, 2], &[], todos), Some(2));
        // Los de otra carpeta no valen.
        assert_eq!(el_mas_a_mano(&[1, 3, 2], &[1, 2, 3], |id| id == 1), Some(1));
        assert_eq!(el_mas_a_mano(&[1], &[1], |_| false), None);
    }
}
