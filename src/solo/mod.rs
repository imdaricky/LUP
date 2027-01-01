// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Trabajar sin la persona delante. Aquí está lo que no se ve: hasta dónde puede llegar una IA sola, cuándo se da por
//! cumplido un encargo, qué se quedó a medias, lo que ocupa cada una y el lobo de junto al reloj.

pub mod a_medias;
pub mod bandeja;
pub mod campana;
pub mod encargo;
pub mod limites;
pub mod memoria;
mod ordenes;
pub mod plan;
pub mod se_ve;
pub mod vuelta;

use gpui_kit::{App, Global};
use serde::{Deserialize, Serialize};

/// Qué se hace al cerrar la ventana con una IA trabajando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlCerrar {
    Sigue,
    Cierra,
}

/// Lo que la persona ha elegido para cuando no está.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SinTi {
    /// Hasta que lo dice, se le pregunta.
    pub al_cerrar: Option<AlCerrar>,
    /// Aunque esté quitado, con la ventana cerrada sale: si no, no habría por dónde volver.
    pub icono: bool,
    pub suena: bool,
    /// Seguir al reiniciarse el plan.
    pub con_el_plan: bool,
    /// Seguir al abrir con lo que se quedó a medias.
    pub al_abrir: bool,
    /// Cerrar por dentro la IA de un chat que lleva rato sin usarse.
    pub duerme: bool,
}

impl Default for SinTi {
    fn default() -> Self {
        Self { al_cerrar: None, icono: true, suena: false, con_el_plan: false, al_abrir: false, duerme: true }
    }
}

impl Global for SinTi {}

impl SinTi {
    pub fn puesto(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    /// Quien lo guarda mira si cambia.
    pub fn cambia(cx: &mut App, como: impl FnOnce(&mut Self)) {
        let mut nuevo = Self::puesto(cx);
        como(&mut nuevo);
        cx.set_global(nuevo);
    }
}

/// Para las pruebas de la ventana, que no pueden esperar media hora: los segundos que dice esa variable.
pub fn tarda(variable: &str, de_verdad: u64) -> u64 {
    if !cfg!(feature = "manejo") {
        return de_verdad;
    }
    std::env::var(variable).ok().and_then(|dicho| dicho.parse().ok()).unwrap_or(de_verdad)
}

#[cfg(test)]
mod pruebas {
    use super::{AlCerrar, SinTi};

    #[test]
    fn lo_que_gasta_o_sigue_solo_viene_apagado() {
        let de_serie = SinTi::default();
        assert!(!de_serie.con_el_plan && !de_serie.al_abrir && !de_serie.suena);
        assert_eq!(de_serie.al_cerrar, None);
        // De lo que guardó otra versión se aprovecha lo que se entiende.
        let leido: SinTi = serde_json::from_str(r#"{"al_cerrar":"Sigue","de_otra":3}"#).unwrap();
        assert_eq!(leido, SinTi { al_cerrar: Some(AlCerrar::Sigue), ..de_serie });
    }
}
