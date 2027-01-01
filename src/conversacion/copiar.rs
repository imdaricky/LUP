// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Copiar de una conversación: lo marcado, un mensaje o todo lo hablado.

use std::ops::RangeInclusive;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::*;

use super::Conversacion;
use crate::charla::Pieza;
use crate::idioma::t;

/// La tarjeta de un permiso va detrás de todo lo hablado.
pub(super) const TARJETA: usize = usize::MAX;

impl Conversacion {
    /// Vuelve a dibujar unas piezas para leer sus textos.
    pub(super) fn dibuja(&mut self, piezas: RangeInclusive<usize>, window: &mut Window, cx: &mut Context<Self>) {
        // Quien copia un solo paso lo quiere entero, aunque esté plegado.
        let abre = (piezas.start() == piezas.end()).then_some(*piezas.start()).filter(|ix| self.las_abiertas_mut().insert(*ix));
        for ix in (0..self.la_charla().piezas.len()).skip(*piezas.start()).take_while(|ix| piezas.contains(ix)) {
            self.fila(ix, window, cx);
        }
        if piezas.contains(&TARJETA) {
            self.tarjeta(cx);
            self.tarjeta_de_volver(cx);
        }
        if let Some(ix) = abre {
            self.las_abiertas_mut().remove(&ix);
        }
    }

    /// El menú del botón derecho, con lo que se puede copiar desde ahí.
    pub(super) fn se_copia(&self, zona: Div, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (este, marcado) = (cx.weak_entity(), self.marcado.clone());
        zona.context_menu(move |mut menu, window, cx| {
            let elegido = marcado.marcado(window, cx);
            if let Some(texto) = elegido.clone() {
                menu = menu.item(marcado.opcion(t!("Copiar"), texto));
            }
            if let Some(pieza) = marcado.pieza_pulsada(cx) {
                let (nombre, tal_cual) = este.read_with(cx, |este, _| este.de_un_mensaje(pieza)).unwrap_or_default();
                let texto = tal_cual.unwrap_or_else(|| marcado.de_la_pieza(pieza, window, cx));
                menu = menu.item(marcado.opcion(nombre, texto));
            }
            if let Some(pieza) = marcado.pieza_pulsada(cx) {
                menu = Self::al_menu(&este, menu, pieza, cx);
            }
            menu = Self::recordar_al_menu(&este, menu, elegido, marcado.pieza_pulsada(cx), cx);
            let (este, marcado) = (este.clone(), marcado.clone());
            menu.item(PopupMenuItem::new(t!("Copiar toda la conversación")).icon(Icon::new(IconName::Copy)).on_click(
                move |_, window, cx| {
                    let todo = este.read_with(cx, |este, _| hablado(&este.la_charla().piezas, &este.quien_se_ve()));
                    marcado.copia(todo.unwrap_or_default(), window, cx);
                },
            ))
        })
    }

    /// Cómo se llama en el menú y, si es un mensaje, su texto tal como se escribió.
    fn de_un_mensaje(&self, pieza: usize) -> (&'static str, Option<String>) {
        match self.la_charla().piezas.get(pieza) {
            Some(Pieza::Persona { texto, .. } | Pieza::Respuesta { texto, .. }) => {
                (t!("Copiar este mensaje"), Some(texto.clone()))
            }
            Some(Pieza::Aviso(_) | Pieza::Error(_)) => (t!("Copiar este aviso"), None),
            Some(Pieza::Lista(_)) => (t!("Copiar esta lista"), None),
            Some(Pieza::Resumido(resumen)) if !resumen.is_empty() => (t!("Copiar el resumen"), Some(resumen.clone())),
            Some(Pieza::Limpio(como)) => (t!("Copiar la nota"), Some(como.nota.clone())),
            Some(_) => (t!("Copiar este paso"), None),
            None => (t!("Copiar lo que pide"), None),
        }
    }
}

/// Lo que ha dicho cada uno, sin los pasos de en medio.
pub(super) fn hablado(piezas: &[Pieza], ia: &str) -> String {
    let mut todo = String::new();
    let mut hablaba = "";
    for pieza in piezas {
        let (quien, texto) = match pieza {
            Pieza::Persona { texto, .. } => (t!("Tú"), texto.trim()),
            Pieza::Respuesta { texto, .. } => (ia, texto.trim()),
            _ => continue,
        };
        if texto.is_empty() {
            continue;
        }
        if !todo.is_empty() {
            todo.push_str("\n\n");
        }
        if quien != hablaba {
            todo.push_str(&format!("{quien}:\n"));
            hablaba = quien;
        }
        todo.push_str(texto);
    }
    todo
}

#[cfg(test)]
mod pruebas {
    use super::hablado;
    use crate::charla::{Charla, Pieza};

    #[test]
    fn toda_la_conversacion_dice_quien_habla_y_no_lleva_los_pasos() {
        let persona = |texto: &str| {
            let mut charla = Charla::default();
            charla.persona(texto.into(), 0);
            charla.piezas.remove(0)
        };
        let respuesta = |texto: &str| Pieza::Respuesta { texto: texto.into(), acabada: true, cuando: None };
        let piezas = [
            persona("Arregla el pan"),
            respuesta("Voy a mirarlo.\n"),
            Pieza::Pensado { texto: "El horno".into(), acabado: true },
            respuesta("Hecho: **más sal**."),
            persona(""),
            persona("Gracias"),
        ];
        let dicho = "Tú:\nArregla el pan\n\nClaude:\nVoy a mirarlo.\n\nHecho: **más sal**.\n\nTú:\nGracias";
        assert_eq!(hablado(&piezas, "Claude"), dicho);
        assert_eq!(hablado(&[], "Claude"), "");
    }
}
