// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se cortó al cerrarse Lup o reiniciarse Windows: al volver se ofrece seguir. Solo sigue sin preguntar si la
//! persona lo ha elegido.

use gpui_kit::assets::IconName;
use gpui_kit::*;

use super::sola::{boton_de_linea, linea};
use super::{Conversacion, Recado};
use crate::charla::Pieza;
use crate::idioma::{di, t};
use crate::piezas::ahora;
use crate::solo::a_medias::AMedias;
use crate::solo::encargo::sigue_por_su_cuenta;
use crate::solo::se_ve::SE_CORTO;

impl Conversacion {
    fn se_corto(&self, cx: &App) -> bool {
        AMedias::de(self.hilo.id, cx).is_some_and(|cortado| cortado.fin.is_none())
    }

    /// Lo que queda de la última vez, al abrir el chat: un encargo que acabó sin que nadie lo viera.
    pub(super) fn recoge_lo_de_antes(&mut self, cx: &mut Context<Self>) {
        let Some(cortado) = AMedias::de(self.hilo.id, cx).cloned() else { return };
        let Some(encargo) = cortado.encargo else { return };
        // Aunque no siga, Claude y Codex se acuerdan del objetivo que se les puso.
        self.sola.con_objetivo = cortado.fin.is_none() && sigue_por_su_cuenta(self.hilo.ia);
        if let Some(fin) = cortado.fin {
            self.repone_lo_hecho(encargo, fin, cx);
        }
    }

    /// Sigue con lo que se cortó. Si era un encargo, con sus mismos límites y las vueltas que le quedaban.
    pub fn continua(&mut self, cx: &mut Context<Self>) {
        if self.trabaja() || !self.se_corto(cx) {
            return;
        }
        let Some(cortado) = AMedias::olvida(self.hilo.id, cx) else { return };
        // Si lo que se le pidió no llegó ni a empezar, se le pide otra vez.
        let sin_llegar = self.hilo.sesion.is_none();
        let ultimo = self.charla.piezas.iter().rev().find_map(|pieza| match pieza {
            Pieza::Persona { texto, .. } => Some(texto.clone()),
            _ => None,
        });
        let sale = Recado { texto: di(SE_CORTO.1).into(), adjuntos: vec![] };
        if let Some(mut encargo) = cortado.encargo {
            // El rato que ha estado cerrado no cuenta.
            let quedaba = encargo.hasta.saturating_sub(encargo.empezo);
            encargo.hasta = ahora() + quedaba;
            let normas = encargo.normas();
            let lee = t!("{} Mira cómo ha quedado y sigue por donde ibas.\n\n{normas}\n\nEl objetivo:\n{}", di(SE_CORTO.0), encargo.objetivo);
            return self.va_con(encargo, sale, lee, cx);
        }
        if let Some(texto) = ultimo.filter(|_| sin_llegar) {
            return self.manda(Recado { texto, adjuntos: vec![] }, cx);
        }
        self.sola.lee = Some(self.recado_de_seguir(di(SE_CORTO.0)));
        self.manda(sale, cx);
    }

    /// La persona no quiere seguir con ello, o ya ha escrito otra cosa.
    pub(super) fn deja_lo_cortado(&mut self, cx: &mut Context<Self>) {
        let Some(cortado) = AMedias::olvida(self.hilo.id, cx) else { return };
        // El modo de un encargo es solo para mientras dura.
        if let (Some(encargo), None) = (cortado.encargo, cortado.fin) {
            self.pon_modo(&encargo.modo, cx);
        }
        cx.notify();
    }

    pub(super) fn linea_de_lo_cortado(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.trabaja() || !self.se_corto(cx) {
            return None;
        }
        let es_encargo = AMedias::de(self.hilo.id, cx).is_some_and(|cortado| cortado.encargo.is_some());
        let dicho = if es_encargo { t!("Se cerró Lup y el encargo se quedó a medias.") } else { t!("Se cerró Lup y esto se quedó a medias.") };
        let sigue = boton_de_linea("continua", t!("Continuar")).on_click(cx.listener(|este, _, _, cx| este.continua(cx)));
        let deja = boton_de_linea("dejalo", t!("Dejarlo")).on_click(cx.listener(|este, _, _, cx| este.deja_lo_cortado(cx)));
        Some(linea(IconName::Play, dicho, [sigue, deja], cx).into_any_element())
    }
}
