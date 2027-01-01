// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que una conversación lleva por su cuenta cuando la persona no está: el encargo de «/away», la espera a que se
//! reinicie el plan y lo que se cortó la última vez. Aquí está lo que las une; cada cosa va en su archivo.

use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::piezas::ANCHO;
use super::{Conversacion, lo_hecho, me_voy};
use crate::conversacion::espera_al_plan::Plan;
use crate::hilo::Estado;
use crate::ias::Ia;
use crate::motor::{Limite, Orden, Suceso};
use crate::sistema::Despierto;
use crate::solo::SinTi;
use crate::solo::a_medias::AMedias;
use crate::solo::encargo::{Encargo, Fin};
use crate::solo::plan;
use crate::tema::ConTintes as _;

#[derive(Default)]
pub(super) struct Sola {
    pub encargo: Option<Encargo>,
    /// El que empezará en cuanto acabe lo que está haciendo.
    pub luego: Option<String>,
    /// Ya ha acabado el encargo: lo que se cuenta al volver.
    pub acabado: Option<lo_hecho::Acabado>,
    /// Hay que dejarlo en cuanto pare, y por qué.
    pub fin: Option<Fin>,
    /// Lo que lee ella con el mensaje que va a salir, si no es lo mismo que se ve.
    pub lee: Option<String>,
    /// Entre un turno y el siguiente, y hasta qué hora se queda.
    pub respiro: Option<Task<()>>,
    pub reloj: Option<Task<()>>,
    pub plan: Plan,
    pub limites: Vec<Limite>,
    /// Claude tiene puesto un objetivo: hasta que no se le quite, lo sigue persiguiendo.
    pub con_objetivo: bool,
    /// Se le ha quitado, y lo que conteste a eso no le importa a nadie.
    pub calla: bool,
    /// Está abierta con los límites del encargo: para lo siguiente hay que abrirla otra vez.
    pub con_limites: bool,
    /// La última vez que ha pasado algo aquí.
    pub movido: Option<Instant>,
    pub despierto: Option<Despierto>,
}

impl Sola {
    /// Aunque entre turno y turno no haya nada en marcha, cerrarla cortaría algo.
    pub fn ocupada(&self) -> bool {
        self.encargo.is_some() || self.luego.is_some() || self.plan.espera()
    }
}

impl Conversacion {
    /// Mira lo que llega antes que nadie. Devuelve si no tiene que llegar más lejos.
    pub(super) fn se_lo_queda(&mut self, suceso: &Suceso, cx: &mut Context<Self>) -> bool {
        self.sola.movido = Some(Instant::now());
        if self.sola.calla {
            match suceso {
                Suceso::Texto(dicho) if dicho.starts_with("Goal cleared") || dicho.starts_with("No goal") => return true,
                Suceso::FinTexto | Suceso::Numero(_) => return true,
                Suceso::FinTurno { .. } => {
                    self.sola.calla = false;
                    return true;
                }
                // Si no dice nada de lo que se le ha quitado, esto ya es de lo que se le ha pedido después.
                Suceso::Texto(_) | Suceso::Pensando(_) | Suceso::Herramienta { .. } | Suceso::Permiso(_) => self.sola.calla = false,
                _ => {}
            }
        }
        match suceso {
            Suceso::Limites(limites) => self.sola.limites = limites.clone(),
            Suceso::EsperaAlPlan(hora) => self.la_espera_ella(*hora, cx),
            // Ha empezado otro turno por su cuenta: no hay que empujarla.
            Suceso::Empieza => self.sola.respiro = None,
            Suceso::Texto(_) | Suceso::Pensando(_) | Suceso::Herramienta { .. } | Suceso::FinTurno { .. } => self.ya_no_espera_ella(cx),
            _ => {}
        }
        false
    }

    /// Con el turno acabado. Devuelve si sigue sola: entonces no ha terminado, ni hay que llamar a nadie.
    pub(super) fn sigue_sola(&mut self, error: Option<&str>, cerrado: bool, cx: &mut Context<Self>) -> bool {
        if self.sola.encargo.is_some() {
            return self.sigue_con_el_encargo(error, cerrado, cx);
        }
        if let Some(objetivo) = self.sola.luego.take() {
            if error.is_none() && !cerrado {
                self.empieza_el_encargo(objetivo, vec![], cx);
                return true;
            }
            self.no_empieza(&objetivo, cx);
        }
        match error {
            Some(error) if plan::se_ha_acabado(error) => self.se_ha_quedado_sin_plan(cx),
            _ => false,
        }
    }

    /// Antes de mandar algo: lo que quede de la última vez que fue sola ya no vale.
    pub(super) fn se_prepara(&mut self, cx: &mut Context<Self>) {
        self.sola.movido = Some(Instant::now());
        self.sola.respiro = None;
        if self.sola.encargo.is_none() {
            self.deja_lo_cortado(cx);
            self.sola.acabado = None;
            self.sola.plan.olvida();
            if std::mem::take(&mut self.sola.con_limites) {
                self.suelta_el_motor();
                self.de_fondo.clear();
                self.permisos.clear();
            }
        }
    }

    /// Cómo se abre Claude si va a ir sola: sin lo que no puede hacer, y sabiendo esperar al plan.
    pub(super) fn para_ir_sola(
        &mut self,
        argumentos: &mut Vec<String>,
        entorno: &mut Vec<(&'static str, &'static str)>,
        cx: &App,
    ) {
        // El que solo explica se abre sin manos, y aquí no se le dan.
        if self.hilo.ia != Ia::Claude || self.solo_explica() {
            return;
        }
        if let Some(encargo) = &self.sola.encargo {
            argumentos.extend(me_voy::argumentos(encargo));
        }
        let quiere = self.sola.encargo.is_some() || self.sola.plan.que_espere_ella() || SinTi::puesto(cx).con_el_plan;
        if quiere && self.va_con_plan(cx) {
            entorno.extend(plan::ESPERA_EL);
        }
    }

    /// Recién abierta. Si se cerró con un objetivo puesto, al volver sigue con él: se le quita antes de nada.
    pub(super) fn sin_el_objetivo_de_antes(&mut self) {
        self.sola.con_limites = self.sola.encargo.is_some();
        if self.sola.encargo.is_none() && std::mem::take(&mut self.sola.con_objetivo) {
            self.sola.calla = self.hilo.ia == Ia::Claude;
            if let Some(motor) = &self.motor {
                motor.dice(Orden::Objetivo(None));
            }
        }
    }

    /// La persona pulsa «Parar». Devuelve si con eso ya está, porque no había ningún turno en marcha.
    pub(super) fn para_lo_suyo(&mut self, cx: &mut Context<Self>) -> bool {
        self.sola.luego = None;
        if self.sola.encargo.is_none() {
            return !self.trabaja() && self.no_espera(cx);
        }
        self.sola.fin.get_or_insert(Fin::Vuelta);
        if self.trabaja() {
            return false;
        }
        self.acaba_el_encargo(cx);
        self.pasa_a(Estado::Quieta, cx);
        true
    }

    /// Para saberlo si Lup se cierra de golpe.
    pub(super) fn apunta_si_esta_a_medias(&mut self, cx: &mut Context<Self>) {
        let a_medias = self.trabaja() || self.estado == Estado::Fallo || self.sola.ocupada();
        let acabado = self.sola.acabado.as_ref().map(lo_hecho::Acabado::para_guardar);
        let (encargo, fin) = match acabado {
            Some((encargo, fin)) => (Some(encargo), Some(fin)),
            None => (self.sola.encargo.clone(), None),
        };
        if a_medias || fin.is_some() {
            AMedias::empieza(self.hilo.id, encargo, fin, cx);
        } else if self.estado != Estado::Duerme {
            AMedias::acaba(self.hilo.id, cx);
        }
    }

    /// Lo que se dice en la lista mientras no hay ningún turno en marcha.
    pub(super) fn dicho_de_sola(&self) -> Option<String> {
        self.sola.plan.dicho()
    }

    /// La línea de encima del cuadro: una cosa cada vez, la que más importe.
    pub(super) fn lo_que_hace_sola(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(linea) = self.linea_del_plan(cx) {
            return Some(linea);
        }
        if self.sola.encargo.is_some() || self.sola.luego.is_some() {
            return Some(self.linea_del_encargo(cx));
        }
        if self.sola.acabado.is_some() {
            return Some(self.linea_de_lo_hecho(cx));
        }
        self.linea_de_lo_cortado(cx)
    }
}

/// Un dibujo, lo que pasa y lo que se puede hacer. Sin caja: es una línea más encima del cuadro.
pub(super) fn linea(
    icono: IconName,
    dicho: impl IntoElement,
    botones: impl IntoIterator<Item = Button>,
    cx: &App,
) -> Div {
    let t = cx.t();
    div()
        .h_flex()
        .flex_wrap()
        .w_full()
        .max_w(ANCHO)
        .min_h(px(28.))
        .gap_2()
        .pb_1()
        .text_sm()
        .text_color(t.lana_tenue())
        .child(Icon::new(icono).small().flex_none().text_color(t.azul_letra()))
        .child(div().flex_1().min_w(px(180.)).text_color(t.lana()).child(dicho))
        .child(div().h_flex().flex_none().gap_1().children(botones))
}

pub(super) fn boton_de_linea(id: &'static str, dice: impl Into<SharedString>) -> Button {
    Button::new(id).ghost().small().label(dice)
}
