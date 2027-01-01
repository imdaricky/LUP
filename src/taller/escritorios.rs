// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los escritorios y moverse por la mesa con Alt, como en un gestor de ventanas de Linux: Alt con un número pasa a
//! otro escritorio, con las flechas va al panel de ese lado, con Intro abre otro, con F lo agranda y con Q lo cierra.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{CierraHueco, HiloNuevo, MueveDerecha, MueveIzquierda, Puesto, Taller};
use crate::hilo::Estado;
use crate::idioma::t;
use crate::mesa::{self, Donde, ESCRITORIOS};
use crate::tema::ConTintes as _;

actions!(lup, [Agranda]);

/// Pasar a ese escritorio, contando desde cero.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = lup, no_json)]
pub struct AlEscritorio(pub usize);

/// Llevarse el panel que se tiene delante a ese escritorio.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = lup, no_json)]
pub struct Manda(pub usize);

/// Ir al panel de ese lado: columnas y filas.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = lup, no_json)]
pub struct Hacia(pub isize, pub isize);

pub(super) fn teclas() -> Vec<KeyBinding> {
    const NUMEROS: [(&str, &str); ESCRITORIOS] = [("alt-1", "alt-shift-1"), ("alt-2", "alt-shift-2"), ("alt-3", "alt-shift-3")];
    let mut teclas = vec![
        KeyBinding::new("alt-left", Hacia(-1, 0), None),
        KeyBinding::new("alt-right", Hacia(1, 0), None),
        KeyBinding::new("alt-up", Hacia(0, -1), None),
        KeyBinding::new("alt-down", Hacia(0, 1), None),
        KeyBinding::new("alt-shift-left", MueveIzquierda, None),
        KeyBinding::new("alt-shift-right", MueveDerecha, None),
        KeyBinding::new("alt-enter", HiloNuevo, None),
        KeyBinding::new("alt-f", Agranda, None),
        KeyBinding::new("f11", Agranda, None),
        KeyBinding::new("alt-q", CierraHueco, None),
        // En la línea de órdenes, Alt F salta una palabra.
        KeyBinding::new("alt-f", NoAction {}, Some("Terminal")),
    ];
    for (n, (ve, manda)) in NUMEROS.into_iter().enumerate() {
        teclas.push(KeyBinding::new(ve, AlEscritorio(n), None));
        teclas.push(KeyBinding::new(manda, Manda(n), None));
    }
    teclas
}

impl Taller {
    pub(super) fn al_escritorio(&mut self, AlEscritorio(cual): &AlEscritorio, window: &mut Window, cx: &mut Context<Self>) {
        self.pasa_a_escritorio(*cual, window, cx);
    }

    /// Al que ya se ve, quita de delante lo que lo tape.
    fn pasa_a_escritorio(&mut self, cual: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Un escritorio en el que solo se iba a empezar algo se deja vacío.
        let solo_el_lanzador = self.mesa.cuantos() == 1 && !self.mesa.tapada();
        if solo_el_lanzador && cual != self.mesa.escritorio()
            && let Some(hueco) = self.mesa.busca_aqui(Puesto::es_el_lanzador)
        {
            self.mesa.quita(hueco);
        }
        if !self.mesa.pasa_a(cual) {
            return self.deja_el_principio(window, cx);
        }
        self.agrandado = None;
        if self.mesa.cuantos() == 0 {
            let lanzador = self.el_lanzador(window, cx);
            self.mesa.pone(Puesto::Lanzador(lanzador.clone()), Donde::Aqui);
            lanzador.update(cx, |lanzador, cx| lanzador.entra(cx));
        }
        self.vuelve(window, cx);
        self.guarda(cx);
    }

    pub(super) fn al_mandar(&mut self, Manda(cual): &Manda, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hueco) = self.mesa.delante().filter(|hueco| !hueco.cosa.es_el_lanzador()).map(|hueco| hueco.id) else { return };
        let antes = self.cuantas_columnas();
        if !self.mesa.manda_a(hueco, *cual) {
            return;
        }
        self.agrandado = None;
        if self.mesa.cuantos() == 0 {
            let lanzador = self.el_lanzador(window, cx);
            self.mesa.pone(Puesto::Lanzador(lanzador), Donde::Aqui);
        }
        self.iguala(antes, cx);
        self.vuelve(window, cx);
        self.guarda(cx);
    }

    pub(super) fn al_ir_hacia(&mut self, Hacia(columnas, filas): &Hacia, window: &mut Window, cx: &mut Context<Self>) {
        match self.mesa.hacia(*columnas, *filas) {
            Some(hueco) => self.enfoca(hueco, window, cx),
            None => cx.propagate(),
        }
    }

    /// Solo el panel que se tiene delante, a todo lo que da la ventana. Y otra vez, como estaba.
    pub(super) fn al_agrandar(&mut self, _: &Agranda, _: &mut Window, cx: &mut Context<Self>) {
        if self.mesa.tapada() || self.mesa.cuantos() < 2 {
            return;
        }
        self.agrandado = (!self.esta_agrandado()).then(|| self.mesa.escritorio());
        self.a_la_vista = true;
        cx.notify();
    }

    pub(super) fn esta_agrandado(&self) -> bool {
        self.agrandado == Some(self.mesa.escritorio())
    }

    /// Dónde se pone lo que se abre al lado.
    pub(super) fn donde_al_lado(&self, window: &Window) -> Donde {
        let columnas = self.mesa.columnas();
        let en_la_ultima = columnas.last().map_or(0, |columna| columna.huecos.len());
        mesa::al_lado(columnas.len(), en_la_ultima, f32::from(window.viewport_size().height) - 60.)
    }

    /// Cuántas columnas tiene cada escritorio.
    pub(super) fn cuantas_columnas(&self) -> [usize; ESCRITORIOS] {
        std::array::from_fn(|cual| self.mesa.columnas_de(cual).len())
    }

    /// «1 2 3», arriba. El que no se ve dice si alguien trabaja o espera allí.
    pub(super) fn los_escritorios(&self, estrecha: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let uno = |cual: usize, cx: &mut Context<Self>| {
            let este = cual == self.mesa.escritorio();
            let estados = || {
                let huecos = self.mesa.columnas_de(cual).iter().flat_map(|columna| &columna.huecos);
                huecos.filter_map(|hueco| match hueco.cosa {
                    Puesto::Hilo(id) => Some(self.estado(id, cx)),
                    _ => None,
                })
            };
            let con_algo = !self.mesa.columnas_de(cual).is_empty();
            let llama = !este && estados().any(|estado| estado.te_llama());
            let trabaja = !este && estados().any(|estado| estado == Estado::Trabaja);
            let color = match (este, llama) {
                (true, _) => t.lana(),
                (_, true) => t.azul_letra(),
                _ if con_algo => t.lana_media(),
                _ => t.lana_tenue().opacity(0.75),
            };
            let nombre = t!("Escritorio {}", cual + 1);
            let como = match (este, llama, trabaja, con_algo) {
                (true, ..) => t!("Es el que ves"),
                (_, true, ..) => t!("Ahí te espera alguien"),
                (_, _, true, _) => t!("Ahí están trabajando"),
                (_, _, _, true) => t!("Tiene cosas abiertas"),
                _ => t!("Está vacío"),
            };
            let explica = t!("{nombre} (Alt {}). {como}.", cual + 1);
            Button::new(("escritorio", cual))
                .ghost()
                .small()
                .accessibility_label(explica.clone())
                .tooltip(explica)
                .child(
                    div()
                        .relative()
                        .h_flex()
                        .justify_center()
                        .w(px(16.))
                        .text_color(color)
                        .child((cual + 1).to_string())
                        .when(este || trabaja || llama, |numero| {
                            let raya = if este { t.lana() } else { t.azul_letra() };
                            let ancho = if este { 16. } else { 5. };
                            numero.child(
                                div().absolute().bottom(px(-2.)).left(px((16. - ancho) / 2.)).w(px(ancho)).h(px(1.)).bg(raya),
                            )
                        }),
                )
                .on_click(cx.listener(move |este, _, window, cx| este.pasa_a_escritorio(cual, window, cx)))
        };
        let otros = self.mesa.cuantos().saturating_sub(1);
        let agrandado = self.esta_agrandado() && otros > 0 && !self.mesa.tapada();
        let cuantos = match otros {
            _ if estrecha => format!("+{otros}"),
            1 => t!("Hay otro detrás").to_string(),
            _ => t!("Hay {otros} detrás"),
        };
        div()
            .h_flex()
            .flex_none()
            .gap_1()
            .children((0..ESCRITORIOS).map(|cual| uno(cual, cx)).collect::<Vec<_>>())
            .when(agrandado, |fila| {
                fila.child(
                    Button::new("agrandado")
                        .ghost()
                        .small()
                        .child(div().text_color(t.lana_tenue()).child(cuantos))
                        .tooltip(t!("Volver a verlos todos (Alt F)"))
                        .on_click(cx.listener(|este, _, window, cx| este.al_agrandar(&Agranda, window, cx))),
                )
            })
    }
}
