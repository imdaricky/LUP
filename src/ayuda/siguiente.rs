// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El mensaje siguiente, sugerido por Claude, en «El lobo te ayuda»: qué es, lo que gasta y cómo se apaga.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::*;

use crate::idioma::t;
use super::{Ayuda, PanelAyuda};

impl PanelAyuda {
    pub(super) fn lo_siguiente(&self, ayuda: &Ayuda, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let elige = Switch::new("con-propuestas")
            .small()
            .checked(ayuda.propone)
            .on_click(|si: &bool, _, cx| Ayuda::cambia(cx, |ayuda| (ayuda.propone, ayuda.propone_visto) = (*si, true)));
        let explica = t!("Al acabar, Claude deja en gris lo que cree que le vas a pedir. Tab lo pone, Esc lo quita, y nunca se manda solo. \
                       Gasta un poco de tu plan en cada mensaje. Con una clave de pago por uso no sale.");
        self.una(t!("El mensaje siguiente"), elige, explica.into(), cx)
    }
}
