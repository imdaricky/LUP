// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuando se acaba el plan a mitad de algo: se dice a qué hora vuelve y, si la persona quiere, sigue sola entonces. Una
//! espera y un intento, nunca con lo que se paga por uso. Claude sabe esperar por su cuenta, y se le deja a ella.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::*;

use super::sola::{boton_de_linea, linea};
use super::{Conversacion, Recado};
use crate::hilo::Estado;
use crate::ias::Ia;
use crate::idioma::{di, en_los_dos, t};
use crate::piezas::ahora;
use crate::sistema::Despierto;
use crate::solo::plan::{self, DE_MAS, a_las};
use crate::solo::se_ve::{ESPERA_AL_PLAN, YA_HAY_PLAN};
use crate::solo::{SinTi, tarda};

/// Cada cuánto se mira el reloj: un temporizador largo se queda atrás si el ordenador ha dormido.
const MIRA: u64 = 20;

#[derive(Default)]
pub(super) enum Plan {
    #[default]
    Nada,
    /// Se ha acabado, y vuelve a esa hora.
    Ofrece(u64),
    /// Lup le escribirá a esa hora.
    Espera { hasta: u64, _tarea: Task<()>, _despierto: Despierto },
    /// Espera ella, con el turno en marcha.
    EsperaElla { hasta: u64, _despierto: Despierto },
    /// Se le ha pedido a Claude que siga, y hay que abrirla de manera que sepa esperar.
    QueEspereElla,
}

impl Plan {
    /// Si Lup tiene algo pendiente con ella aunque no haya ningún turno en marcha.
    pub fn espera(&self) -> bool {
        matches!(self, Self::Espera { .. })
    }

    pub fn que_espere_ella(&self) -> bool {
        matches!(self, Self::QueEspereElla)
    }

    pub fn olvida(&mut self) {
        // Con `QueEspereElla` el mensaje que lo estrena aún está saliendo.
        if !self.que_espere_ella() {
            *self = Self::Nada;
        }
    }

    pub fn dicho(&self) -> Option<String> {
        match self {
            Self::Espera { hasta, .. } | Self::EsperaElla { hasta, .. } => Some(t!("Sigue sola a las {}", a_las(*hasta))),
            _ => None,
        }
    }
}

impl Conversacion {
    /// Con una clave se paga lo que se gasta: ahí no hay plan que esperar, y seguir solo sería gastar sin permiso.
    pub(super) fn va_con_plan(&self, cx: &App) -> bool {
        self.hilo.clave_de.is_none() && self.sabe(cx).cobra != Some(true)
    }

    pub(super) fn hora_del_plan(&self, cx: &App) -> Option<u64> {
        plan::cuando(&self.sola.limites, ahora()).filter(|_| self.va_con_plan(cx))
    }

    /// Lo que se le ha pedido se ha quedado a medias por el plan. Devuelve si ya se ha quedado esperando.
    pub(super) fn se_ha_quedado_sin_plan(&mut self, cx: &mut Context<Self>) -> bool {
        // Si ya se ha esperado una vez y sigue sin haber, no se insiste.
        let es_la_segunda = en_los_dos(YA_HAY_PLAN.1).contains(&self.enviado.texto.as_str());
        let Some(hora) = self.hora_del_plan(cx).filter(|_| !es_la_segunda) else { return false };
        if SinTi::puesto(cx).con_el_plan {
            self.espera_hasta(hora, cx);
            return true;
        }
        self.sola.plan = Plan::Ofrece(hora);
        false
    }

    pub(super) fn espera_hasta(&mut self, hora: u64, cx: &mut Context<Self>) {
        let cada = Duration::from_secs(tarda("LUP_MIRA_EL_PLAN", MIRA));
        let de_mas = tarda("LUP_DE_MAS", DE_MAS);
        let tarea = cx.spawn(async move |este, cx| {
            while ahora() < hora + de_mas {
                cx.background_executor().timer(cada).await;
            }
            este.update(cx, |este, cx| este.ya_hay_plan(cx)).ok();
        });
        self.sola.plan = Plan::Espera { hasta: hora, _tarea: tarea, _despierto: Despierto::nuevo() };
        // No trabaja ni ha fallado, y no hay que llamar a nadie.
        self.pasa_a(Estado::Quieta, cx);
        self.apunta_si_esta_a_medias(cx);
        cx.notify();
    }

    fn ya_hay_plan(&mut self, cx: &mut Context<Self>) {
        if let Plan::Espera { _tarea, .. } = std::mem::take(&mut self.sola.plan) {
            _tarea.detach();
        }
        if self.trabaja() {
            return;
        }
        self.sola.lee = Some(self.recado_de_seguir(di(YA_HAY_PLAN.0)));
        self.manda(Recado { texto: di(YA_HAY_PLAN.1).into(), adjuntos: vec![] }, cx);
    }

    /// La persona ha escrito otra cosa o ha pulsado que no. Devuelve si había algo esperando.
    pub(super) fn no_espera(&mut self, cx: &mut Context<Self>) -> bool {
        let habia = self.sola.plan.espera();
        if habia {
            self.sola.plan = Plan::Nada;
            self.apunta_si_esta_a_medias(cx);
            cx.notify();
        }
        habia
    }

    /// Claude avisa de que se ha quedado sin plan y de cuándo sigue.
    pub(super) fn la_espera_ella(&mut self, hora: u64, cx: &mut Context<Self>) {
        if !matches!(self.sola.plan, Plan::EsperaElla { hasta, .. } if hasta == hora) {
            self.sola.plan = Plan::EsperaElla { hasta: hora, _despierto: Despierto::nuevo() };
            cx.notify();
        }
    }

    pub(super) fn ya_no_espera_ella(&mut self, cx: &mut Context<Self>) {
        if matches!(self.sola.plan, Plan::EsperaElla { .. } | Plan::QueEspereElla) {
            self.sola.plan = Plan::Nada;
            cx.notify();
        }
    }

    /// La persona quiere que siga sola a esa hora.
    fn que_siga_sola(&mut self, hora: u64, cx: &mut Context<Self>) {
        if self.hilo.ia != Ia::Claude {
            return self.espera_hasta(hora, cx);
        }
        // Se abre de la manera en que sabe esperar: se queda sin plan otra vez, lo dice, y sigue ella en el mismo turno.
        self.sola.plan = Plan::QueEspereElla;
        self.suelta_el_motor();
        self.sola.lee = Some(self.recado_de_seguir(di(ESPERA_AL_PLAN.0)));
        self.manda(Recado { texto: di(ESPERA_AL_PLAN.1).into(), adjuntos: vec![] }, cx);
    }

    pub(super) fn recado_de_seguir(&self, porque: &str) -> String {
        let objetivo = self.sola.encargo.as_ref().map(|encargo| t!("\n\n{}\n\nEl objetivo:\n{}", encargo.normas(), encargo.objetivo));
        t!(
            "{porque} Este mensaje lo manda Lup. Mira cómo ha quedado lo que estabas haciendo y sigue por donde ibas.{}",
            objetivo.unwrap_or_default()
        )
    }

    pub(super) fn linea_del_plan(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (dicho, boton) = match self.sola.plan {
            Plan::Nada | Plan::QueEspereElla => return None,
            Plan::Ofrece(hora) => (
                t!("Se ha acabado el plan hasta las {}.", a_las(hora)),
                boton_de_linea("sigue-con-el-plan", t!("Seguir sola a esa hora"))
                    .tooltip(t!("Una sola vez, y mientras tanto el ordenador no se duerme"))
                    .on_click(cx.listener(move |este, _, _, cx| este.que_siga_sola(hora, cx))),
            ),
            Plan::Espera { hasta, .. } => (
                t!("Se ha acabado el plan. Sigue sola a las {}.", a_las(hasta)),
                boton_de_linea("no-esperes", t!("No seguir")).on_click(cx.listener(|este, _, _, cx| este.para(cx))),
            ),
            Plan::EsperaElla { hasta, .. } => (
                t!("Se ha acabado el plan. Claude espera y sigue a las {}.", a_las(hasta)),
                boton_de_linea("no-esperes", t!("No esperar")).on_click(cx.listener(|este, _, _, cx| este.para(cx))),
            ),
        };
        Some(linea(IconName::Hourglass, dicho, [boton], cx).into_any_element())
    }
}
