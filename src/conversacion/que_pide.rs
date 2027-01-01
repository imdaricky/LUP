// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! En una línea, para quien la ve desde la lista: qué pregunta, por qué ha fallado o qué ha sido lo último que ha dicho.

use super::Conversacion;
use crate::charla::Pieza;
use crate::dicho::limpio;
use crate::idioma::t;
use crate::motor::ClasePermiso;
use crate::motor::herramienta::{a_la_vista, describe, primera_linea, recorta};

impl Conversacion {
    /// Lo primero que tiene sin contestar.
    pub fn que_pide(&self) -> Option<String> {
        let permiso = self.permisos.front()?;
        let dicho = match &permiso.clase {
            ClasePermiso::Accion => {
                let que = describe(&permiso.herramienta, &permiso.entrada);
                t!("Pide permiso: {} {}", que.verbo, que.objeto)
            }
            ClasePermiso::Preguntas(preguntas) => preguntas.first()?.texto.clone(),
            ClasePermiso::Plan(_) => t!("Te enseña su plan antes de empezar").into(),
        };
        Some(recorta(&limpio(&a_la_vista(&primera_linea(&dicho))), 110))
    }

    pub fn lo_ultimo(&self) -> Option<String> {
        self.charla.ultima_frase().map(|frase| recorta(&limpio(&a_la_vista(frase)), 110))
    }

    pub fn por_que_ha_fallado(&self) -> Option<String> {
        self.charla.piezas.iter().rev().find_map(|pieza| match pieza {
            Pieza::Error(error) => Some(recorta(&a_la_vista(&primera_linea(error)), 110)),
            _ => None,
        })
    }
}
