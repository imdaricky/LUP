// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La barra de arriba: dónde estás, buscarlo todo y quién te espera.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonRounded, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, FocusableExt as _, Icon, Sizable as _, StyledExt as _, ThemeStyled as _, TitleBar,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AlPrincipio, AlQueEspera, Taller, VeCambios};
use crate::conversacion::LADO;
use crate::edicion;
use crate::flotante::Junto;
use crate::hilo::{Estado, glifo};
use crate::marca::{Cara, lobo};
use crate::piezas::nombre_de;
use crate::selector::{AvisoSelector, Cual, Para, Selector, colgador};
use crate::tema::{ConTintes as _, titular};

/// Lo que mide la barra, y lo que ocupan el lobo y su nombre.
const BARRA: f32 = 46.;
const EL_LOBO: f32 = 106.;

impl Taller {
    pub(super) fn barra(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let esperan: Vec<u64> = self.esperan(cx).into_iter().filter(|id| !self.se_mira(*id)).collect();
        let tocados = self.foto.as_ref().map_or(0, |foto| foto.tocados.len());
        // Los escritorios empiezan donde empieza lo que se lee debajo.
        let lista = self.cuerpo.read(cx).sizes().first().copied().filter(|_| self.memoria.lateral);
        let hasta_la_lista = match (self.memoria.lateral, lista) {
            (false, _) => px(EL_LOBO + 12.),
            (_, ancho) => ancho.unwrap_or(px(270.)).max(px(EL_LOBO)) + LADO - px(8.),
        };
        let (estrecha, muy_estrecha) = (window.viewport_size().width < px(1000.), window.viewport_size().width < px(800.));
        let quieto = |id: &'static str, texto: String| {
            Button::new(id).ghost().small().child(div().text_color(t.lana_media()).child(texto))
        };
        TitleBar::new().h(px(BARRA)).border_b_0().child(
            div()
                .h_flex()
                .w_full()
                // Si no cabe todo, lo que se corta es esto, nunca los botones de la ventana.
                .min_w_0()
                .overflow_hidden()
                .h_full()
                .gap_1()
                .pr_3()
                .child(crate::capas::sitio_de_la_barra())
                .child(div().flex_none().h_full().w(hasta_la_lista - px(12.)).child(Self::el_lobo(window, cx)))
                .child(self.los_escritorios(estrecha, cx))
                .child(div().flex_1())
                .when(!esperan.is_empty(), |fila| {
                    let letrero = match esperan.as_slice() {
                        [_] if muy_estrecha => "Te espera".to_string(),
                        [uno] => format!("{} te espera", crate::motor::herramienta::recorta(&self.titulo(*uno, cx), 28)),
                        varios => format!("Te esperan {}", varios.len()),
                    };
                    fila.child(
                        Button::new("espera")
                            .ghost()
                            .small()
                            .accessibility_label(letrero.clone())
                            .child(
                                div()
                                    .h_flex()
                                    .gap_2()
                                    .text_color(t.azul_letra())
                                    .child(glifo(Estado::Espera, t.azul_letra(), cx))
                                    .child(letrero),
                            )
                            .tooltip("Ir a quien lleva más tiempo esperando (Ctrl J)")
                            .on_click(cx.listener(|este, _, window, cx| este.al_que_espera(&AlQueEspera, window, cx))),
                    )
                })
                .children(self.el_movil_en_la_barra(cx))
                // En una ventana muy pequeña ya está en la lista de la izquierda.
                .children((!muy_estrecha).then(|| {
                    Button::new("busca")
                        .ghost()
                        .small()
                        .accessibility_label("Buscar o hacer algo")
                        .tooltip("Buscar o hacer algo (Ctrl K)")
                        .child(
                            div()
                                .h_flex()
                                .gap_2()
                                .text_color(t.lana_tenue())
                                .when(!estrecha, |boton| boton.child("Buscar o hacer algo"))
                                .child(div().text_xs().child("Ctrl K")),
                        )
                        .on_click(cx.listener(|este, _, window, cx| este.abre_paleta(false, window, cx)))
                }))
                .child(self.carpeta_actual(if estrecha { 110. } else { 220. }, cx))
                .when(self.foto.is_some() && !(muy_estrecha && (tocados == 0 || !esperan.is_empty())), |fila| {
                    let dice = match tocados {
                        0 => "Sin cambios".to_string(),
                        1 => "1 cambio".to_string(),
                        n => format!("{n} cambios"),
                    };
                    fila.child(
                        quieto("cambios", dice.clone())
                            .accessibility_label(dice)
                            .tooltip(if self.en_copia.is_some() {
                                "Lo que ha cambiado en su copia del proyecto (Ctrl Mayús G)"
                            } else {
                                "Lo que ha cambiado desde lo último guardado en git (Ctrl Mayús G)"
                            })
                            .on_click(cx.listener(|este, _, window, cx| este.al_ver_cambios(&VeCambios, window, cx))),
                    )
                }),
        )
    }

    /// El lobo y el nombre llevan al principio, y el lobo abre los ojos cuando se le va a dar.
    fn el_lobo(window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        const NOMBRE: &str = "Volver al principio (Alt+Inicio)";
        let t = cx.t();
        let foco = window.use_keyed_state("foco-del-lobo", cx, |_, cx| cx.focus_handle()).read(cx).clone();
        let con_teclado = foco.is_focused(window) && window.last_input_was_keyboard();
        let en_reposo = if con_teclado { Cara::Atenta } else { Cara::Tranquila };
        let boton = Button::new("lobo")
            .text()
            .rounded(ButtonRounded::None)
            .track_focus(&foco)
            .focus_ring(false)
            .size_full()
            .accessibility_label(NOMBRE)
            .tooltip(NOMBRE)
            .child(
                div()
                    .h_flex()
                    .w(px(EL_LOBO))
                    .h_full()
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .w(px(35.))
                            .child(div().group_hover("lobo", |lobo| lobo.invisible()).child(lobo(22., en_reposo, cx)))
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .invisible()
                                    .group_hover("lobo", |lobo| lobo.visible())
                                    .child(lobo(22., Cara::Atenta, cx)),
                            ),
                    )
                    .child(
                        div()
                            .font_family(titular())
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(16.))
                            .text_color(t.lana())
                            .whitespace_nowrap()
                            .child(edicion::nombre()),
                    ),
            )
            .on_click(cx.listener(|este, _, window, cx| este.al_principio(&AlPrincipio, window, cx)));
        div()
            .relative()
            .group("lobo")
            .h_full()
            .w(px(EL_LOBO + 10.))
            .pl(px(5.))
            .child(boton)
            // El aro de los demás botones va por fuera, y ahí no cabe: el del lobo va por dentro.
            .when(con_teclado, |esquina| {
                esquina.child(div().absolute().inset(px(4.)).rounded(cx.theme().radius).focus_ring_style(window, cx))
            })
    }

    fn carpeta_actual(&self, cabe: f32, cx: &mut Context<Self>) -> impl IntoElement {
        const EXPLICA: &str = "Cambiar de carpeta";
        let t = cx.t();
        let percha = self.carpetas.as_ref().and_then(|(lista, _)| lista.read(cx).percha(Cual::Carpeta));
        let nombre = self.memoria.proyecto.as_deref().map_or("Elige una carpeta".into(), nombre_de);
        let boton = Button::new("carpeta")
            .ghost()
            .small()
            .child(
                div()
                    .h_flex()
                    .gap_1()
                    .text_color(t.lana_media())
                    .child(div().max_w(px(cabe)).truncate().child(nombre))
                    .child(Icon::new(IconName::ChevronDown).xsmall().text_color(t.lana_tenue())),
            )
            .accessibility_label(EXPLICA)
            .aria_expanded(percha.is_some())
            .when(percha.is_none(), |boton| boton.tooltip(EXPLICA))
            .on_click(cx.listener(|este, _, window, cx| este.abre_las_carpetas(window, cx)));
        colgador(percha, boton).flex_none()
    }

    fn las_carpetas(&self) -> Para {
        Para::Carpeta { entre: self.memoria.proyectos.clone(), esta: self.memoria.proyecto.clone() }
    }

    /// El botón abre su lista, que es la misma que sale al empezar, y si ya está abierta la cierra.
    fn abre_las_carpetas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.carpetas.is_some() {
            return self.cierra_las_carpetas(window, cx);
        }
        let lista = cx.new(|cx| Selector::nuevo(self.las_carpetas(), "", window, cx));
        let oye = cx.subscribe_in(&lista, window, |este, _, aviso, window, cx| {
            este.cierra_las_carpetas(window, cx);
            match aviso {
                AvisoSelector::Carpeta(ruta) => este.pasa_a_proyecto(ruta.clone(), window, cx),
                AvisoSelector::OtraCarpeta => este.elige_carpeta(window, cx),
                _ => {}
            }
        });
        self.carpetas = Some((lista, oye));
        cx.notify();
    }

    fn cierra_las_carpetas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((lista, _)) = self.carpetas.take() else { return };
        // Si el teclado ya se ha ido a otra parte, allí se queda.
        if lista.focus_handle(cx).is_focused(window) {
            self.vuelve(window, cx);
        }
        cx.notify();
    }

    /// La lista abierta, por debajo de su botón.
    pub(super) fn las_carpetas_abiertas(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (lista, _) = self.carpetas.as_ref()?;
        Selector::flota(lista, self.las_carpetas(), Junto::a, cx)
    }
}

