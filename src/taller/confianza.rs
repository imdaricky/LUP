// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo de fiarse de una carpeta que no cabe en el principio ni en un chat: el terminal, y volver a mirar cuando se ha
//! contestado.

use std::path::Path;

use gpui_kit::*;

use super::{Donde, Taller, pregunta};
use crate::confianza::{self, Confianza};
use crate::idioma::t;

impl Taller {
    /// Abrir un terminal no lanza nada de la carpeta, pero lo que tenga puesto la persona en él puede preguntarle a git
    /// nada más empezar. Si falta contestar, se pregunta y se abre después. Devuelve si hay que esperar.
    pub(super) fn antes_del_terminal(&mut self, carpeta: &Path, donde: Donde, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(falta) = confianza::pregunta(carpeta) else { return false };
        let (este, carpeta) = (cx.entity().downgrade(), carpeta.to_path_buf());
        let (titulo, detalle) = falta.dicha();
        pregunta(titulo, detalle, t!("Me fío"), window, cx, move |window, cx| {
            confianza::fia(&falta, cx);
            este.update(cx, |este, cx| este.abre_terminal(carpeta.clone(), donde, window, cx)).ok();
        });
        true
    }

    /// Lo que no se le podía preguntar a git, ya se puede.
    pub(super) fn oye_la_confianza(cx: &mut Context<Self>) -> Subscription {
        cx.observe_global::<Confianza>(|este, cx| este.mira_el_proyecto(cx))
    }
}
