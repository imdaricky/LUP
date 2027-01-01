// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que falta para poder hablar con una IA: instalarla, entrar con la cuenta o ponerla al día. Se hace en el mismo
//! chat, y lo que se había escrito sale solo en cuanto está.

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AvisoHilo, Conversacion, FALTA_PROGRAMA};
use crate::charla::Pieza;
use crate::cuentas::{Cuentas, Paso, Situacion, conexion};
use crate::hilo::Estado;
use crate::ias::{Habla, Ia};
use crate::motor::FALTA_ENTRAR;
use crate::tema::ConTintes as _;

#[derive(Default)]
pub(super) struct Conexion {
    /// Cómo estaba la última vez que se miró.
    como: Option<Situacion>,
    /// Se ha pedido desde aquí: al acabar se manda lo que se quedó sin mandar.
    y_manda: bool,
    /// Se ha cerrado antes de llegar a contestar nada.
    no_se_abre: bool,
}

impl Conversacion {
    /// Mientras se instala o se pone al día no se puede abrir: lo que se mande espera.
    pub(super) fn la_estan_cambiando(&self, cx: &App) -> bool {
        matches!(Cuentas::como_esta(self.hilo.ia, cx), Situacion::EnMarcha(Paso::Instala | Paso::PonAlDia))
    }

    /// Ha contestado, así que ya se ha entrado.
    pub(super) fn ya_esta_dentro(&mut self, cx: &mut Context<Self>) {
        self.conexion.no_se_abre = false;
        // Con una clave no se ha entrado en ninguna cuenta.
        if self.abierta_con.is_none() {
            Cuentas::ha_dicho(self.hilo.ia, true, cx);
        }
    }

    pub(super) fn se_ha_cerrado(&mut self, error: Option<&str>) {
        let sin_abrirse = self.motor.as_ref().is_some_and(|motor| !motor.abierta());
        self.conexion.no_se_abre = sin_abrirse && error.is_some_and(|error| error != FALTA_ENTRAR);
    }

    /// Las que hablan el protocolo común lo aprendieron hace poco: una de antes se cierra sin entenderlo.
    pub(super) fn puede_ser_vieja(&self) -> bool {
        self.conexion.no_se_abre && matches!(self.hilo.ia.ficha().habla, Habla::Comun(_))
    }

    /// Que se haga eso con ella y, al acabar, salga solo lo que no llegó a mandarse.
    pub(super) fn pide_y_manda(&mut self, ia: Ia, paso: Paso, cx: &mut Context<Self>) {
        self.conexion.y_manda = true;
        cx.emit(AvisoHilo::Pide(ia, paso));
    }

    /// La suelta para que se pueda cambiar su programa. Dice si estaba abierta.
    pub fn descansa(&mut self) -> bool {
        let estaba = self.motor.is_some();
        self.suelta_el_motor();
        estaba
    }

    pub(super) fn mira_su_cuenta(&mut self, cx: &mut Context<Self>) {
        let como = Cuentas::como_esta(self.hilo.ia, cx);
        let antes = self.conexion.como.replace(como);
        // La tarjeta cambia de alto: ahora un código, ahora un enlace.
        if let [.., Pieza::Error(_)] = self.charla.piezas.as_slice() {
            let ultima = self.charla.piezas.len() - 1;
            self.lista.update(cx, |lista, cx| {
                lista.remeasure_items(ultima..ultima + 1, cx);
            });
        }
        cx.notify();
        if antes == Some(como) {
            return;
        }
        match como {
            // Se está arreglando: deja de verse como un fallo.
            Situacion::EnMarcha(_) if self.estado == Estado::Fallo => self.pasa_a(Estado::Quieta, cx),
            Situacion::EnMarcha(_) => {}
            Situacion::Lista => {
                self.se_resiste = false;
                if std::mem::take(&mut self.conexion.y_manda) {
                    self.repite_en_su_sitio(cx);
                }
                if self.estado == Estado::Espera && self.le_falta_algo() {
                    self.pasa_a(Estado::Quieta, cx);
                }
            }
            _ => self.conexion.y_manda = false,
        }
        // Lo que se escribió mientras se ponía al día. Aunque no haya salido, la de antes sigue valiendo.
        let acaba = antes == Some(Situacion::EnMarcha(Paso::PonAlDia)) && !matches!(como, Situacion::EnMarcha(_));
        if acaba && !self.trabaja() {
            self.conexion.no_se_abre = false;
            if let Some(recado) = self.cola.pop_front() {
                self.manda(recado, cx);
            }
        }
    }

    /// Lo último que se ve es que falta instalarla o entrar.
    fn le_falta_algo(&self) -> bool {
        matches!(self.charla.piezas.last(), Some(Pieza::Error(error)) if matches!(error.as_str(), FALTA_ENTRAR | FALTA_PROGRAMA))
    }

    /// Sin poder seguir: si es porque falta conectarla, no ha fallado nada, y a quien se espera es a la persona.
    pub(super) fn como_se_queda(&self) -> Estado {
        if self.le_falta_algo() { Estado::Espera } else { Estado::Fallo }
    }

    /// Lo último, otra vez, sin que se vea dos veces: a la IA no le había llegado.
    pub(super) fn repite_en_su_sitio(&mut self, cx: &mut Context<Self>) {
        let cuantas = self.charla.piezas.len();
        let hay_que_mandar = !self.enviado.vacio() && !self.trabaja();
        if let [.., Pieza::Persona { .. }, Pieza::Error(_)] = self.charla.piezas.as_slice()
            && hay_que_mandar
        {
            let quedan = cuantas - 2;
            self.charla.piezas.truncate(quedan);
            self.textos.retain(|ix, _| *ix < quedan);
            self.abiertas.retain(|ix| *ix < quedan);
            self.lista.update(cx, |lista, cx| {
                lista.splice(quedan..cuantas, 0, cx);
            });
        }
        self.repite(cx);
    }

    /// Lo que se lee en un error de esos cuando ya no es lo último, o ya está arreglado.
    pub(super) fn dicho_ya(&self, error: String) -> String {
        let nombre = self.hilo.ia.nombre();
        match error.as_str() {
            FALTA_ENTRAR => format!("{nombre} aún no sabía quién eras."),
            FALTA_PROGRAMA => format!("{nombre} aún no estaba en este ordenador."),
            _ if self.puede_ser_vieja() => {
                format!("{nombre} se ha cerrado nada más abrirse. Puede ser una versión de antes, que no sabe hablar con Lup.\n\n{error}")
            }
            _ => error,
        }
    }

    /// La tarjeta para conectarla, en vez del error, mientras haga falta.
    pub(super) fn para_conectar(&self, ix: usize, error: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ia = self.hilo.ia;
        let falta = matches!(error, FALTA_ENTRAR | FALTA_PROGRAMA) && Cuentas::como_esta(ia, cx) != Situacion::Lista;
        if !falta && Cuentas::gestion(ia, cx).is_none() {
            return None;
        }
        let (t, este) = (cx.t(), cx.entity().downgrade());
        let al_pedir = move |paso, _: &mut Window, cx: &mut App| {
            este.update(cx, |este, cx| este.pide_y_manda(ia, paso, cx)).ok();
        };
        let tarjeta = div()
            .v_flex()
            .gap_3()
            .px_4()
            .py(px(14.))
            .rounded(crate::tema::esquina(11.))
            .border_1()
            .border_color(t.hebra_fuerte())
            .bg(t.realce())
            .child(conexion(("conecta", ix), ia, al_pedir))
            .when(falta && !self.enviado.vacio(), |tarjeta| {
                let dicho = "Lo que has escrito sale solo en cuanto esté.";
                tarjeta.child(div().text_sm().text_color(t.lana_tenue()).child(dicho))
            })
            .when(falta, |tarjeta| tarjeta.children(self.o_con_la_de_windows(cx)));
        Some(tarjeta.into_any_element())
    }
}
