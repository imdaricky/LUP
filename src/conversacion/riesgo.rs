// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Claude pregunta solo si ve riesgo. Es una ayuda y no una garantía, y no siempre puede: con modelos viejos, o si se lo
//! han apagado, arranca preguntándolo todo sin decir nada. Entonces se cuenta.

use gpui_kit::*;

use super::{Conversacion, modo_con};
use crate::charla::Pieza;
use crate::ias::Ia;
use crate::idioma::{di, t};
use crate::motor::SI_HAY_RIESGO;

/// Lo que se dice si se le ha pedido eso y ha empezado de otra manera.
fn no_ha_podido(pedido: &str, va: &str) -> Option<String> {
    if pedido != SI_HAY_RIESGO || va != "default" {
        return None;
    }
    let (este, queda) = (di(modo_con(SI_HAY_RIESGO).1), di(modo_con(va).1));
    Some(t!("Claude no puede ir ahora con «{este}»: el modelo es de los de antes, o está apagado en sus ajustes. Sigue con «{queda}»."))
}

impl Conversacion {
    /// Antes de hacerle caso: aquí aún está puesto lo que se le pidió.
    pub(super) fn si_no_mide_el_riesgo(&mut self, va: &str, cx: &mut Context<Self>) {
        if self.hilo.ia == Ia::Claude
            && let Some(dicho) = no_ha_podido(&self.hilo.modo, va)
        {
            self.nueva_pieza(Pieza::Aviso(dicho), cx);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::no_ha_podido;

    #[test]
    fn solo_se_dice_si_se_pidio_y_no_ha_podido() {
        assert!(no_ha_podido("auto", "default").unwrap().contains("Sigue con «Pregunta antes»"));
        // Ponerse a planear, o ir como se le pidió, no es un fallo.
        for (pedido, va) in [("auto", "auto"), ("auto", "plan"), ("default", "default"), ("plan", "default")] {
            assert_eq!(no_ha_podido(pedido, va), None, "{pedido} {va}");
        }
    }
}
