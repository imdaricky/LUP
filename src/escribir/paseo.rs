// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Volver con las flechas a lo que ya se había escrito, como en una terminal.

use gpui_kit::SharedString;

/// Por dónde se va. Mientras no se toque lo puesto, las flechas siguen siendo suyas.
#[derive(Default)]
pub struct Paseo {
    entre: Vec<SharedString>,
    va: Option<usize>,
    /// Lo que había en el cuadro al empezar: es lo que queda al volver abajo del todo.
    habia: SharedString,
}

#[derive(Debug, PartialEq)]
pub enum Paso {
    /// La flecha es del cursor.
    NoEsMio,
    /// Ya no hay más por ese lado.
    Quieto,
    Pon(SharedString),
}

impl Paseo {
    /// `entre`, del más reciente al más viejo; se piden solo al empezar.
    pub fn da(&mut self, arriba: bool, texto: &str, al_final: bool, entre: impl FnOnce() -> Vec<SharedString>) -> Paso {
        let sigue = self.va.filter(|va| al_final && self.entre.get(*va).is_some_and(|puesto| puesto == texto));
        let Some(va) = sigue else {
            self.va = None;
            if !arriba || !texto.trim().is_empty() {
                return Paso::NoEsMio;
            }
            self.entre = entre();
            self.habia = texto.to_string().into();
            return self.pon(0).unwrap_or(Paso::NoEsMio);
        };
        if arriba {
            return self.pon(va + 1).unwrap_or(Paso::Quieto);
        }
        va.checked_sub(1).and_then(|va| self.pon(va)).unwrap_or_else(|| {
            self.va = None;
            Paso::Pon(self.habia.clone())
        })
    }

    fn pon(&mut self, va: usize) -> Option<Paso> {
        let puesto = self.entre.get(va)?.clone();
        self.va = Some(va);
        Some(Paso::Pon(puesto))
    }
}

/// Primero lo de este chat y después lo del proyecto, sin repetir ninguno.
pub fn seguidos(de_aqui: Vec<SharedString>, del_proyecto: &[SharedString]) -> Vec<SharedString> {
    let mut vistos = std::collections::HashSet::new();
    let todos = de_aqui.into_iter().chain(del_proyecto.iter().cloned());
    todos.filter(|dicho| !dicho.trim().is_empty() && vistos.insert(dicho.clone())).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn los_de_siempre() -> Vec<SharedString> {
        vec!["tres".into(), "dos".into(), "uno".into()]
    }

    /// Lo que queda en el cuadro tras cada flecha: «a», arriba; «b», abajo.
    fn pasea(paseo: &mut Paseo, desde: &str, flechas: &str) -> String {
        flechas.chars().fold(desde.to_string(), |texto, flecha| {
            match paseo.da(flecha == 'a', &texto, true, los_de_siempre) {
                Paso::Pon(otro) => otro.to_string(),
                _ => texto,
            }
        })
    }

    #[test]
    fn arriba_lo_mas_reciente_y_abajo_del_todo_lo_que_habia() {
        let paseo = || Paseo::default();
        assert_eq!(pasea(&mut paseo(), "", "a"), "tres");
        assert_eq!(pasea(&mut paseo(), "", "aaa"), "uno");
        assert_eq!(pasea(&mut paseo(), "", "aaaaab"), "dos", "arriba del todo se queda en el último");
        assert_eq!(pasea(&mut paseo(), " \n", "aabb"), " \n");
        assert_eq!(pasea(&mut paseo(), "", "abab"), "");
    }

    #[test]
    fn con_algo_escrito_las_flechas_mueven_el_cursor() {
        let mut paseo = Paseo::default();
        assert_eq!(paseo.da(true, "a medias", true, los_de_siempre), Paso::NoEsMio);
        assert_eq!(paseo.da(false, "", true, los_de_siempre), Paso::NoEsMio);
        // Uno de antes, cambiado: ya es lo suyo, y no se le quita.
        assert_eq!(pasea(&mut paseo, "", "a"), "tres");
        assert_eq!(paseo.da(true, "tres y medio", true, los_de_siempre), Paso::NoEsMio);
        // Con el cursor en medio es que se está mirando ese.
        assert_eq!(pasea(&mut paseo, "", "a"), "tres");
        assert_eq!(paseo.da(true, "tres", false, los_de_siempre), Paso::NoEsMio);
        assert_eq!(Paseo::default().da(true, "", true, Vec::new), Paso::NoEsMio, "sin nada de antes");
    }

    #[test]
    fn primero_lo_de_este_chat_y_ninguno_dos_veces() {
        let juntos = seguidos(vec!["dos".into(), " ".into(), "dos".into()], &los_de_siempre());
        assert_eq!(juntos, ["dos", "tres", "uno"]);
    }
}
