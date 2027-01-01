// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! En qué carpeta trabaja este chat, y si es una copia del proyecto. Se lee junto a cuánta mano se le da, que es lo otro
//! que hay que saber antes de dejarle hacer, y al pulsarlo se abre en el Explorador.

use std::path::Path;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Conversacion;
use crate::copias::Copias;
use crate::escribir::ajuste;
use crate::idioma::t;
use crate::piezas::nombre_de;
use crate::tema::ConTintes as _;

/// Con menos no caben su nombre, el modo y el modelo en el mismo renglón.
const ESTRECHO: Pixels = px(720.);
/// Un nombre larguísimo no empuja a los demás ajustes.
const NOMBRE: Pixels = px(190.);

/// Lo que se lee, y lo que se explica al acercarse.
fn dicha(carpeta: &Path, copia_de: Option<&Path>) -> (String, String) {
    match copia_de {
        Some(proyecto) => (
            t!("copia de {}", nombre_de(proyecto)),
            t!("Trabaja en una copia de {}, en {}. Tu carpeta no se toca. Púlsalo para abrirla", nombre_de(proyecto), carpeta.display()),
        ),
        None => (nombre_de(carpeta), t!("Trabaja en {}. Púlsalo para abrirla", carpeta.display())),
    }
}

impl Conversacion {
    pub(super) fn su_carpeta(&self, cx: &mut Context<Self>) -> Button {
        let carpeta = self.hilo.proyecto.clone();
        let copia = Copias::de(&carpeta, cx).map(|copia| copia.proyecto.clone());
        let (nombre, explica) = dicha(&carpeta, copia.as_deref());
        let cabe = self.hueco.is_none_or(|hueco| hueco.size.width >= ESTRECHO);
        let icono = if copia.is_some() { IconName::FolderGit2 } else { IconName::Folder };
        ajuste("su-carpeta", false, cx)
            .accessibility_label(t!("Abrir la carpeta: {nombre}"))
            .tooltip(explica)
            .child(
                div()
                    .h_flex()
                    .gap_1p5()
                    .child(Icon::new(icono).xsmall().text_color(cx.t().lana_tenue()))
                    .when(cabe, |dentro| dentro.child(div().max_w(NOMBRE).truncate().child(nombre))),
            )
            .on_click(move |_, _, cx| {
                // En las pruebas saldría una ventana del Explorador en la pantalla de quien esté trabajando.
                if !cfg!(feature = "manejo") && carpeta.is_dir() {
                    cx.open_with_system(&carpeta);
                }
            })
    }
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::dicha;

    #[test]
    fn se_lee_el_nombre_y_de_una_copia_de_cual_es() {
        let (nombre, explica) = dicha(Path::new("C:/casa/pan"), None);
        assert_eq!(nombre, "pan");
        assert!(explica.contains("C:/casa/pan"), "{explica}");
        let (nombre, explica) = dicha(Path::new("C:/copias/claude-3"), Some(Path::new("C:/casa/pan")));
        assert_eq!(nombre, "copia de pan");
        assert!(explica.contains("C:/copias/claude-3") && explica.contains("no se toca"), "{explica}");
    }
}
