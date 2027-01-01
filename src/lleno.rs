// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuánto lleva lleno un chat: lo que la IA vuelve a leer con cada mensaje, y cuánto le cabe.
//!
//! Se cuenta en fichas, que son trozos de palabra. Cuanto más lleva, más gasta cada mensaje y peor atiende: por eso
//! llega un momento en que conviene empezar de nuevo. Lo dice cada IA; si no lo dice, no se enseña nada.

use std::num::NonZeroU64;

use gpui_kit::{App, Global};
use serde::{Deserialize, Serialize};

use crate::idioma::t;
use crate::piezas::con_puntos;

/// Desde aquí queda muy poco sitio, se avise cuando se avise.
const CASI: u8 = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lleno {
    pub lleva: u64,
    cabe: NonZeroU64,
    /// Al llenarse resume ella sola lo anterior. De algunas no se sabe.
    pub se_resume: bool,
}

impl Lleno {
    /// Sin saber cuánto cabe no hay nada que enseñar.
    pub fn nuevo(lleva: u64, cabe: u64, se_resume: bool) -> Option<Self> {
        Some(Self { lleva, cabe: NonZeroU64::new(cabe)?, se_resume })
    }

    /// Lo mismo dentro, en otro sitio.
    pub fn donde_caben(self, cabe: u64) -> Option<Self> {
        Some(Self { cabe: NonZeroU64::new(cabe)?, ..self })
    }

    /// El mismo sitio, con otra cosa dentro.
    pub fn con(self, lleva: u64) -> Self {
        Self { lleva, ..self }
    }

    pub fn tanto(&self) -> u8 {
        (self.lleva.saturating_mul(100).saturating_add(self.cabe.get() / 2) / self.cabe).min(100) as u8
    }

    /// De 0 a 1, para dibujarlo.
    pub fn parte(&self) -> f32 {
        (self.lleva as f32 / self.cabe.get() as f32).min(1.)
    }

    pub fn nivel(&self, tope: Tope) -> Nivel {
        match (self.tanto(), tope.0) {
            (_, None) => Nivel::Bien,
            (tanto, Some(_)) if tanto >= CASI => Nivel::Casi,
            (tanto, Some(tope)) if tanto >= tope => Nivel::Toca,
            _ => Nivel::Bien,
        }
    }

    /// Lo que se dice con palabras al llegar a ese nivel.
    pub fn aviso(&self, nivel: Nivel) -> Option<&'static str> {
        match nivel {
            Nivel::Bien => None,
            Nivel::Toca => Some(t!("Conviene empezar de nuevo")),
            Nivel::Casi if self.se_resume => Some(t!("Pronto resumirá sola lo anterior")),
            Nivel::Casi => Some(t!("Se está quedando sin sitio")),
        }
    }

    pub fn en_fichas(&self) -> String {
        t!("Lleva {} de {} fichas", en_miles(self.lleva), en_miles(self.cabe.get()))
    }
}

/// De menos a más lleno.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nivel {
    #[default]
    Bien,
    Toca,
    Casi,
}

/// Desde qué tanto por ciento avisa, en todos los chats. `None` es que no avise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tope(pub Option<u8>);

impl Default for Tope {
    fn default() -> Self {
        Self(Some(40))
    }
}

impl Global for Tope {}

impl Tope {
    pub const TODOS: [Self; 4] = [Self(Some(30)), Self(Some(40)), Self(Some(50)), Self(None)];

    pub fn puesto(cx: &App) -> Self {
        cx.try_global().copied().unwrap_or_default()
    }

    pub fn nombre(&self) -> String {
        self.0.map_or(t!("No avisar").into(), |tanto| format!("{tanto} %"))
    }

    /// El de al lado en la fila. En las puntas se queda donde está.
    pub fn siguiente(self, atras: bool) -> Self {
        let ahora = Self::TODOS.iter().position(|uno| *uno == self).unwrap_or(1);
        Self::TODOS[if atras { ahora.saturating_sub(1) } else { (ahora + 1).min(Self::TODOS.len() - 1) }]
    }
}

/// Hasta qué nivel se ha enterado ya la persona. Las palabras salen una sola vez por subida.
#[derive(Debug, Default)]
pub struct Enterada(Nivel);

impl Enterada {
    pub fn de(&mut self, nivel: Nivel) {
        self.0 = nivel;
    }

    /// Si se ha vaciado, la próxima vez que suba se vuelve a decir.
    pub fn ha_cambiado(&mut self, nivel: Nivel) {
        self.0 = self.0.min(nivel);
    }

    pub fn falta_decirle(&self, nivel: Nivel) -> bool {
        nivel > self.0
    }
}

/// A la centena, que más no dice nada, y con los puntos de los miles.
fn en_miles(fichas: u64) -> String {
    con_puntos(fichas.saturating_add(50).div_euclid(100).saturating_mul(100))
}

#[cfg(test)]
mod pruebas {
    use super::{Enterada, Lleno, Nivel, Tope, en_miles};

    fn al(tanto: u64) -> Lleno {
        Lleno::nuevo(tanto * 2000, 200_000, true).unwrap()
    }

    #[test]
    fn dice_cuanto_lleva_como_lo_diria_una_persona() {
        let lleno = Lleno::nuevo(76_034, 200_000, true).unwrap();
        assert_eq!((lleno.tanto(), lleno.en_fichas().as_str()), (38, "Lleva 76.000 de 200.000 fichas"));
        assert_eq!([0, 49, 950, 1_000, 30_574, 1_000_000].map(en_miles), ["0", "0", "1.000", "1.000", "30.600", "1.000.000"]);
    }

    #[test]
    fn si_no_se_sabe_cuanto_cabe_no_hay_medida_y_nunca_pasa_de_lleno() {
        assert_eq!(Lleno::nuevo(5_000, 0, true), None);
        let pasado = Lleno::nuevo(250_000, 200_000, true).unwrap();
        assert_eq!((pasado.tanto(), pasado.parte()), (100, 1.));
    }

    #[test]
    fn avisa_desde_el_tope_y_otra_vez_cuando_casi_no_cabe_nada() {
        let nivel = |tanto, tope| al(tanto).nivel(Tope(tope));
        assert_eq!([39, 40, 79, 80].map(|tanto| nivel(tanto, Some(40))), [Nivel::Bien, Nivel::Toca, Nivel::Toca, Nivel::Casi]);
        assert_eq!([nivel(45, Some(50)), nivel(45, Some(30)), nivel(95, None)], [Nivel::Bien, Nivel::Toca, Nivel::Bien]);
        // Lo que se lee es lo que decide: con «40 %» a la vista ya toca.
        assert_eq!(Lleno::nuevo(79_100, 200_000, true).unwrap().nivel(Tope::default()), Nivel::Toca);
    }

    #[test]
    fn solo_dice_que_se_resumira_sola_si_se_sabe() {
        let sin_saber = Lleno { se_resume: false, ..al(85) };
        assert_eq!(al(85).aviso(Nivel::Casi), Some("Pronto resumirá sola lo anterior"));
        assert_eq!(sin_saber.aviso(Nivel::Casi), Some("Se está quedando sin sitio"));
        assert_eq!(sin_saber.aviso(Nivel::Toca), Some("Conviene empezar de nuevo"));
        assert_eq!(al(10).aviso(Nivel::Bien), None);
    }

    #[test]
    fn se_dice_una_sola_vez_por_subida() {
        let mut enterada = Enterada::default();
        assert!(!enterada.falta_decirle(Nivel::Bien) && enterada.falta_decirle(Nivel::Toca));
        enterada.de(Nivel::Toca);
        enterada.ha_cambiado(Nivel::Toca);
        assert!(!enterada.falta_decirle(Nivel::Toca));
        // Llegar arriba es otra cosa que decir.
        assert!(enterada.falta_decirle(Nivel::Casi));
        enterada.de(Nivel::Casi);
        // Se resume o se empieza de nuevo: la siguiente subida vuelve a avisar.
        enterada.ha_cambiado(Nivel::Bien);
        assert!(enterada.falta_decirle(Nivel::Toca));
    }

    #[test]
    fn el_tope_se_guarda_y_se_mueve_por_la_fila() {
        let guardado = |tope: Tope| serde_json::to_string(&tope).unwrap();
        assert_eq!(Tope::TODOS.map(guardado), ["30", "40", "50", "null"]);
        assert_eq!(serde_json::from_str::<Tope>("null").unwrap(), Tope(None));
        let cuarenta = Tope::default();
        assert_eq!(cuarenta.siguiente(true).nombre(), "30 %");
        assert_eq!(cuarenta.siguiente(true).siguiente(true).nombre(), "30 %");
        assert_eq!(cuarenta.siguiente(false).siguiente(false).nombre(), "No avisar");
        assert_eq!(Tope(None).siguiente(false), Tope(None));
    }
}
