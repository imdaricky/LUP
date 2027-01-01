// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que dice este chat de sus conexiones, para la ventana de «Tu sistema». Solo se le pregunta si ya está abierto:
//! por mirar no se abre ninguno.

use gpui_kit::*;

use super::Conversacion;
use crate::ias::Ia;
use crate::motor::Orden;
use crate::motor::conexiones::{EnVivo, Pide};

#[derive(Default)]
pub(super) struct Conexiones {
    hay: Option<Vec<EnVivo>>,
    /// Lo último que no ha podido hacer.
    fallo: Option<String>,
}

impl Conversacion {
    /// Si hay a quien preguntárselo.
    pub fn sabe_de_conexiones(&self) -> bool {
        self.hilo.ia == Ia::Claude && self.motor.is_some()
    }

    /// Cómo está cada una, si ya lo ha dicho y sigue abierto.
    pub fn conexiones(&self) -> Option<&[EnVivo]> {
        self.conexiones.hay.as_deref().filter(|_| self.sabe_de_conexiones())
    }

    pub fn fallo_de_conexiones(&self) -> Option<&str> {
        self.conexiones.fallo.as_deref()
    }

    pub fn pide_de_conexiones(&mut self, que: Pide, cx: &mut Context<Self>) {
        let Some(motor) = self.motor.as_ref().filter(|_| self.hilo.ia == Ia::Claude) else { return };
        if que != Pide::Como {
            self.conexiones.fallo = None;
        }
        motor.dice(Orden::Conexiones(que));
        cx.notify();
    }

    pub(super) fn dice_sus_conexiones(&mut self, dicho: Result<Vec<EnVivo>, String>, cx: &mut Context<Self>) {
        match dicho {
            Ok(hay) => self.conexiones.hay = Some(hay),
            Err(porque) => self.conexiones.fallo = Some(porque),
        }
        cx.notify();
    }
}
