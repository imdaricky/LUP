// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que une el chat con la ventana de cambios: al acabar un turno, una línea que dice cuánto ha cambiado y lleva a
//! verlo; y los comentarios que se le mandan desde allí.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::piezas::ANCHO;
use super::{AvisoHilo, Conversacion, Recado};
use crate::cambios::{Cuenta, Turnos};
use crate::idioma::t;
use crate::puntos::Puntos;
use crate::tema::ConTintes as _;

#[derive(Default)]
pub(super) struct HaCambiado {
    cuenta: Option<Cuenta>,
    /// Mientras se cuenta. Al soltarla, se deja de contar.
    _cuenta: Option<Task<()>>,
}

/// El retrato de cómo estaba la carpeta va por su cuenta, y en un turno corto puede no haber acabado.
const ESPERA: Duration = Duration::from_millis(250);
const VECES: usize = 40;

impl Conversacion {
    pub(super) fn empieza_su_turno(&mut self, cx: &mut Context<Self>) {
        self.ha_cambiado = HaCambiado::default();
        Turnos::empieza(self.hilo.id, self.hilo.proyecto.clone(), cx);
        Puntos::empieza(self.hilo.id, &self.hilo.proyecto, cx);
    }

    pub(super) fn acaba_su_turno(&mut self, cx: &mut Context<Self>) {
        let hilo = self.hilo.id;
        Turnos::acaba(hilo, cx);
        let tocados = Turnos::del(hilo, cx).map(|turno| turno.tocados().to_vec()).unwrap_or_default();
        Puntos::acaba(hilo, &self.hilo.proyecto, &tocados, cx);
        let cuenta = cx.spawn(async move |este, cx| {
            for _ in 0..VECES {
                let Ok(turno) = este.read_with(cx, |_, cx| Turnos::del(hilo, cx).cloned()) else { return };
                let Some(turno) = turno else { return };
                if !turno.listo {
                    cx.background_executor().timer(ESPERA).await;
                    continue;
                }
                let cuenta = cx.background_spawn(async move { turno.cuenta() }).await;
                este.update(cx, |este, cx| {
                    // Si ha seguido con otra cosa, ya se contará al acabarla.
                    if !este.trabaja() && este.ha_cambiado.cuenta != cuenta {
                        este.ha_cambiado.cuenta = cuenta;
                        cx.notify();
                    }
                })
                .ok();
                return;
            }
        });
        self.ha_cambiado._cuenta = Some(cuenta);
    }

    /// Los comentarios de la persona a lo que ha cambiado. Si no se le pueden mandar ahora, devuelve por qué.
    pub fn recibe_comentarios(&mut self, recado: Recado, cx: &mut Context<Self>) -> Result<(), &'static str> {
        if self.de_mudanza {
            return Err(t!("Ese chat se está llevando sus cambios a otra carpeta. Prueba cuando acabe."));
        }
        if self.la_tiene_otro(cx) {
            return Err(t!("Ese chat está abierto en otro programa. Ciérralo allí y mándalos otra vez."));
        }
        self.entrega(recado, false, cx);
        Ok(())
    }

    pub(super) fn lo_cambiado_en_corto(&self) -> Option<String> {
        self.ha_cambiado.cuenta.as_ref().map(Cuenta::en_corto)
    }

    /// «3 archivos, +40 −12». Se queda hasta que se le escribe otra cosa.
    pub(super) fn lo_que_ha_cambiado(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let cuenta = self.ha_cambiado.cuenta.as_ref()?;
        let t = cx.t();
        let dicho = cuenta.en_corto();
        let linea = Button::new("ha-cambiado")
            .ghost()
            .small()
            .max_w_full()
            .accessibility_label(t!("Ver lo que ha cambiado: {dicho}"))
            .text_color(t.lana_tenue())
            .icon(Icon::new(IconName::FileDiff))
            .child(div().min_w_0().truncate().child(dicho))
            .child(Icon::new(IconName::ChevronRight).xsmall())
            .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoHilo::VeCambios)));
        Some(div().h_flex().w_full().max_w(ANCHO).pb_1().child(linea))
    }
}
