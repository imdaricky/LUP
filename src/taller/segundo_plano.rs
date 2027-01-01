// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cerrar la ventana y que las IA sigan: se pregunta una vez, y entonces Lup se queda junto al reloj de Windows. De ahí
//! se vuelve a abrir o se sale del todo.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;

use super::{Taller, pregunta};
use crate::edicion;
use crate::hilo::Estado;
use crate::idioma::t;
use crate::sistema;
use crate::solo::bandeja::{Bandeja, Cuantas, Pide};
use crate::solo::{AlCerrar, SinTi};

/// Lo que hay junto al reloj, y si la ventana está escondida.
#[derive(Default)]
pub(super) struct SegundoPlano {
    bandeja: Option<(Bandeja, Task<()>)>,
    escondida: bool,
}

/// En las pruebas de la ventana no se le pone nada a la persona junto al reloj, salvo que la prueba sea de eso.
fn se_puede() -> bool {
    !cfg!(feature = "manejo") || std::env::var_os("LUP_BANDEJA").is_some()
}

impl Taller {
    fn cuantas(&self, cx: &App) -> Cuantas {
        let en = |estado: Estado| self.memoria.hilos.iter().filter(|hilo| self.estado(hilo.id, cx) == estado).count();
        Cuantas { trabajan: en(Estado::Trabaja), esperan: en(Estado::Espera) }
    }

    /// Pone o quita el lobo de junto al reloj, según lo elegido. Con la ventana cerrada está siempre.
    pub(super) fn pon_la_bandeja(&mut self, cx: &mut Context<Self>) {
        let quiere = se_puede() && (SinTi::puesto(cx).icono || self.segundo_plano.escondida);
        if quiere == self.segundo_plano.bandeja.is_some() {
            return;
        }
        self.segundo_plano.bandeja = quiere.then(|| Bandeja::pon(edicion::nombre(), self.cuantas(cx))).flatten().map(|(bandeja, tocan)| {
            let oye = cx.spawn(async move |este, cx| {
                while let Ok(pide) = tocan.recv().await {
                    let hecho = este.update(cx, |_, cx| {
                        let este = cx.entity();
                        cx.defer(move |cx| {
                            cx.with_window(este.entity_id(), |window, cx| {
                                este.update(cx, |este, cx| este.desde_el_reloj(pide, window, cx));
                            });
                        });
                    });
                    if hecho.is_err() {
                        return;
                    }
                }
            });
            (bandeja, oye)
        });
    }

    pub(super) fn cuenta_junto_al_reloj(&self, cx: &App) {
        if let Some((bandeja, _)) = &self.segundo_plano.bandeja {
            bandeja.di(self.cuantas(cx));
        }
    }

    fn desde_el_reloj(&mut self, pide: Pide, window: &mut Window, cx: &mut Context<Self>) {
        self.ensena_la_ventana(window, cx);
        if pide == Pide::Sale {
            match self.lo_que_se_corta(true, cx) {
                None => self.cierra_del_todo(window, cx),
                Some(detalle) => {
                    let este = cx.entity().downgrade();
                    pregunta(t!("¿Salir de {}?", edicion::nombre()), detalle, t!("Salir de todas formas"), window, cx, move |window, cx| {
                        este.update(cx, |este, cx| este.cierra_del_todo(window, cx)).ok();
                    });
                }
            }
        }
    }

    pub(super) fn ensena_la_ventana(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.segundo_plano.escondida) {
            sistema::ensena(sistema::asa(window));
            self.pon_la_bandeja(cx);
        }
        // En las pruebas está fuera de la pantalla: delante le quitaría el teclado a la persona.
        if !cfg!(feature = "manejo") {
            window.activate_window();
        }
    }

    /// La ha enseñado otro: al abrir Lup por segunda vez, es este el que sale.
    pub(super) fn ya_se_ve(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.segundo_plano.escondida) {
            self.pon_la_bandeja(cx);
        }
    }

    fn se_esconde(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Lo que se pierda si se va la luz mientras tanto, que sea lo menos posible.
        self.escribe(cx);
        self.segundo_plano.escondida = true;
        self.pon_la_bandeja(cx);
        if self.segundo_plano.bandeja.as_ref().is_some_and(|(bandeja, _)| bandeja.esta()) || !se_puede() {
            sistema::esconde(sistema::asa(window));
        } else {
            // Windows no ha dejado poner el lobo: escondida del todo no habría por dónde volver.
            self.segundo_plano.escondida = false;
            window.minimize_window();
        }
    }

    pub(super) fn cierra_del_todo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.se_puede_cerrar = !self.se_despide(cx);
        if self.se_puede_cerrar {
            self.segundo_plano.bandeja = None;
            window.remove_window();
        }
    }

    /// Al cerrarse el programa, el dibujo no se queda ahí.
    pub(super) fn quita_la_bandeja(&mut self) {
        self.segundo_plano.bandeja = None;
    }

    /// Se cierra la ventana con alguna IA trabajando. Devuelve si se cierra ya, o nada si no hay ninguna y todo va como
    /// siempre.
    pub(super) fn al_cerrar_trabajando(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<bool> {
        if self.se_puede_cerrar {
            return None;
        }
        let (trabajan, _) = self.a_medias(|_| true, cx);
        if trabajan.is_empty() {
            return None;
        }
        let ademas = self.lo_que_se_corta(false, cx);
        match SinTi::puesto(cx).al_cerrar {
            Some(AlCerrar::Sigue) => {
                self.se_esconde(window, cx);
                Some(false)
            }
            // Lo de las IA ya lo ha dicho. Si se pierde algo más, se pregunta como siempre.
            Some(AlCerrar::Cierra) if ademas.is_none() => Some(!self.se_despide(cx)),
            Some(AlCerrar::Cierra) => None,
            None => {
                self.pregunta_si_siguen(&trabajan, ademas, window, cx);
                Some(false)
            }
        }
    }

    fn pregunta_si_siguen(&mut self, trabajan: &[String], ademas: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let (quienes, sigue) = match trabajan {
            [uno] => (t!("«{uno}» está a medias. Puede seguir"), t!("Que siga sin la ventana")),
            varios => (t!("{} chats están a medias. Pueden seguir", varios.len()), t!("Que sigan sin la ventana")),
        };
        let pierde = ademas.map(|ademas| t!("\nSi cierras del todo: {ademas}")).unwrap_or_default();
        let detalle: SharedString = t!(
            "{quienes} sin la ventana: {} se queda junto al reloj de Windows.\nSe recuerda lo que elijas. Se cambia en \
             Ajustes, «Cuando no estás».{pierde}",
            edicion::nombre()
        )
        .into();
        let este = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |dialogo, _, _| {
            let hazlo = |al_cerrar: AlCerrar| {
                let este = este.clone();
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    window.close_dialog(cx);
                    SinTi::cambia(cx, |sin_ti| sin_ti.al_cerrar = Some(al_cerrar));
                    este.update(cx, |este, cx| match al_cerrar {
                        AlCerrar::Sigue => este.se_esconde(window, cx),
                        AlCerrar::Cierra => este.cierra_del_todo(window, cx),
                    })
                    .ok();
                }
            };
            let botones = div()
                .h_flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(Button::new("no-cierres").ghost().label(t!("No cerrar")).on_click(|_, window, cx| window.close_dialog(cx)))
                .child(Button::new("cierra-del-todo").outline().label(t!("Cerrar del todo")).on_click(hazlo(AlCerrar::Cierra)))
                .child(Button::new("sigue-sin-ventana").primary().label(sigue).on_click(hazlo(AlCerrar::Sigue)));
            dialogo.title(t!("¿Cerrar {}?", edicion::nombre())).description(detalle.clone()).footer(botones)
        });
    }
}
