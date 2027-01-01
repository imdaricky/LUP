// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La copia de Lup de lo que guarda Claude, desde cada chat: se pone al día al acabar un turno, y si Claude ha borrado lo
//! suyo, vuelve al abrirlo.

use gpui_kit::*;

use super::{Conversacion, copiar, limpio};
use crate::charla::Pieza;
use crate::guardado;
use crate::ias::Ia;
use crate::idioma::t;
use crate::largos::Largos;
use crate::resguardo::{self, Repuesto};

/// Lo que se le cuenta por escrito de una conversación que ya no está en ningún sitio.
const TOPE: usize = 60_000;

impl Conversacion {
    /// Sin parar la ventana. Si una vez no puede, se dice aquí mismo, y no en cada turno.
    pub(super) fn copia_lo_de_claude(&mut self, cx: &mut Context<Self>) {
        if !Largos::puesto(cx).copia || self.hilo.sesiones().is_empty() {
            return;
        }
        let hilo = self.hilo.clone();
        let copia = cx.background_spawn(async move { resguardo::guarda(&guardado::sitio(), &hilo) });
        cx.spawn(async move |este, cx| {
            let fallo = copia.await.err();
            este.update(cx, |este, cx| {
                let ya_dicho = std::mem::replace(&mut este.sin_guardar, fallo.is_some());
                if let (Some(fallo), false) = (fallo, ya_dicho) {
                    let aviso = t!("Lup no ha podido guardar su copia de esta conversación. Claude sí la tiene. {fallo}");
                    este.nueva_pieza(Pieza::Aviso(aviso), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Lo que ha pasado al abrirlo, si Claude ya no lo tenía.
    pub(super) fn ha_vuelto_la_copia(&mut self, repuesto: &Repuesto, cx: &mut Context<Self>) {
        if let Some(dicho) = repuesto.dicho() {
            self.nueva_pieza(Pieza::Aviso(dicho), cx);
        }
    }

    /// Puede haberla borrado con el chat ya abierto. Solo se mira si está: lo normal es que no haga falta nada.
    pub(super) fn repone_lo_de_claude(&mut self, cx: &mut Context<Self>) {
        if self.hilo.ia == Ia::Claude && self.hilo.sesion.is_some() {
            let repuesto = resguardo::repone(&guardado::sitio(), &self.hilo);
            self.ha_vuelto_la_copia(&repuesto, cx);
        }
    }

    /// Ya no está, y tampoco había copia: a la que empieza se le da por escrito lo que se ve aquí.
    pub(super) fn le_cuenta_lo_hablado(&mut self) {
        let hablado = por_escrito(&self.charla.piezas, self.hilo.ia.nombre());
        self.hilo.mudado = limpio::juntas([self.hilo.mudado.take(), hablado]);
    }
}

/// Desde la última raya, que lo de antes ya no lo recordaba. De lo larguísimo, el final.
fn por_escrito(piezas: &[Pieza], ia: &str) -> Option<String> {
    let desde = piezas.iter().rposition(|pieza| *pieza == Pieza::DeNuevo).map_or(0, |raya| raya + 1);
    let todo = copiar::hablado(&piezas[desde..], ia);
    if todo.is_empty() {
        return None;
    }
    let sobra = todo.chars().count().saturating_sub(TOPE);
    let cabe: String = todo.chars().skip(sobra).collect();
    let falta = if sobra > 0 { t!(" Es solo el final: el principio no cabe.") } else { "" };
    Some(t!(
        "La conversación que la persona tenía contigo se ha perdido, y esta la sigue. Esto es lo que os dijisteis; lo último \
         puede estar sin contestar. Los archivos pueden haber cambiado: míralos antes de tocarlos.{falta}\n\n{cabe}"
    ))
}

#[cfg(test)]
mod pruebas {
    use super::{TOPE, por_escrito};
    use crate::charla::{Charla, Pieza};

    fn persona(texto: &str) -> Pieza {
        let mut charla = Charla::default();
        charla.persona(texto.into(), 0);
        charla.piezas.remove(0)
    }

    #[test]
    fn se_cuenta_lo_de_despues_de_la_raya_y_de_lo_larguisimo_el_final() {
        let respuesta = Pieza::Respuesta { texto: "A las 14:30.".into(), acabada: true, cuando: None };
        let piezas = [persona("Lo de antes"), Pieza::DeNuevo, persona("¿A qué hora cierro?"), respuesta];
        let contado = por_escrito(&piezas, "Claude").unwrap();
        assert!(contado.ends_with("Tú:\n¿A qué hora cierro?\n\nClaude:\nA las 14:30."), "{contado}");
        assert!(!contado.contains("Lo de antes") && !contado.contains("no cabe"));

        let larga = por_escrito(&[persona(&format!("principio {}", "ñ".repeat(TOPE)))], "Claude").unwrap();
        assert!(larga.contains("no cabe") && !larga.contains("principio ñ"));
        assert_eq!(por_escrito(&[persona("Hola"), Pieza::DeNuevo], "Claude"), None);
    }
}
