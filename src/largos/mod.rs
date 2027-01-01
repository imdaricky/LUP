// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los chats largos: cuándo conviene seguir con el contexto limpio, con qué nota, y lo que se elige de todo esto.

pub mod cache;
pub mod cuando;
pub mod hoja;
pub mod marcas;
pub mod nota;
pub mod panel;

use gpui_kit::{App, BorrowAppContext as _, Global};
use serde::{Deserialize, Serialize};

use crate::guardado;
use crate::idioma::t;
use crate::lleno::Lleno;

/// Dónde siguió un chat con el contexto limpio, y lo que hace falta para volver a como estaba.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Limpieza {
    pub nota: String,
    /// La hizo Lup, porque la IA no la escribió.
    #[serde(default)]
    pub de_lup: bool,
    /// La conversación de antes, que sigue entera, y lo que llevaba.
    pub sesion: Option<String>,
    #[serde(default, deserialize_with = "guardado::si_se_conoce")]
    pub lleno: Option<Lleno>,
}

/// Quién decide que un chat siga con el contexto limpio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Manera {
    Solo,
    #[default]
    Pregunta,
    Nunca,
}

impl Manera {
    pub const TODAS: [Self; 3] = [Self::Solo, Self::Pregunta, Self::Nunca];

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Solo => t!("Solo"),
            Self::Pregunta => t!("Preguntando"),
            Self::Nunca => t!("Nunca"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Largos {
    #[serde(deserialize_with = "guardado::si_se_conoce")]
    pub limpia: Manera,
    /// Que Lup se quede una copia de lo que guarda Claude.
    pub copia: bool,
}

impl Default for Largos {
    fn default() -> Self {
        Self { limpia: Manera::default(), copia: true }
    }
}

impl Global for Largos {}

impl Largos {
    pub fn puesto(cx: &App) -> Self {
        cx.try_global().cloned().unwrap_or_default()
    }

    pub fn cambia(cx: &mut App, como: impl FnOnce(&mut Self)) {
        cx.default_global::<Self>();
        cx.update_global(|largos: &mut Self, _| como(largos));
    }
}
