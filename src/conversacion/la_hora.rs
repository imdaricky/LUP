// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La hora de cada mensaje. Solo sale al pasar por encima: siempre a la vista, sería ruido.

use gpui_kit::*;

use super::Conversacion;
use super::volver::grupo_de;
use crate::charla::Pieza;
use crate::gasto::fecha;
use crate::idioma::t;
use crate::piezas::ahora;
use crate::sistema::de_aqui;
use crate::tema::ConTintes as _;

const DIA: u64 = 86_400;

/// «10:42», «ayer, 10:42», «el 3 de enero, 10:42». Los dos, con la hora de aquí.
fn dicha(cuando: u64, ahora: u64) -> String {
    let hora = format!("{}:{:02}", cuando % DIA / 3_600, cuando % 3_600 / 60);
    match (ahora / DIA).saturating_sub(cuando / DIA) {
        0 => hora,
        1 => t!("ayer, {hora}"),
        _ => format!("{}, {hora}", fecha(cuando / DIA)),
    }
}

impl Conversacion {
    pub(super) fn la_hora(&self, ix: usize, cx: &App) -> Option<Div> {
        let cuando = match self.la_charla().piezas.get(ix)? {
            Pieza::Persona { cuando, .. } | Pieza::Respuesta { cuando, .. } => (*cuando)?,
            _ => return None,
        };
        if self.marcado.leyendo() {
            return None;
        }
        let dicha = dicha(de_aqui(cuando), de_aqui(ahora()));
        let letra = div().flex_none().text_xs().text_color(cx.t().lana_tenue()).child(dicha);
        Some(letra.opacity(0.).group_hover(grupo_de(ix), |hora| hora.opacity(1.)))
    }

    /// Si no va en la línea de debajo, encima: en lo que dice la persona a la izquierda, que a la derecha están los
    /// botones, y en lo que contesta a la derecha, que a la izquierda está el paso de antes.
    pub(super) fn la_hora_encima(&self, ix: usize, cx: &App) -> Option<Div> {
        let es_de_la_persona = match self.la_charla().piezas.get(ix)? {
            Pieza::Persona { .. } => true,
            _ if self.cierra_el_turno(ix) => return None,
            _ => false,
        };
        let sitio = div().absolute().child(self.la_hora(ix, cx)?);
        Some(if es_de_la_persona { sitio.top(px(-17.)).left_0() } else { sitio.top(px(-13.)).right_0() })
    }
}

#[cfg(test)]
mod pruebas {
    use super::{DIA, dicha};

    #[test]
    fn la_hora_se_dice_como_se_habla() {
        /// Domingo 27 de diciembre de 2026, a las 21:00.
        const AHORA: u64 = 1_798_405_200;
        let hace = |cuanto: u64| dicha(AHORA - cuanto, AHORA);
        assert_eq!(hace(18 * 60), "20:42");
        assert_eq!(hace(12 * 3_600), "9:00");
        assert_eq!(hace(DIA - 60), "ayer, 21:01");
        assert_eq!(hace(3 * DIA), "el 24 de diciembre, 21:00");
        // El reloj de quien lo escribió iba adelantado.
        assert_eq!(dicha(AHORA + 2 * DIA, AHORA), "21:00");
    }
}
