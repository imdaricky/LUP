// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los agentes, a la derecha de lo hablado cuando hay sitio: de quien manda sale un hilo por cada uno, y se ve de un
//! vistazo quién sigue y en qué está. Donde no cabe, van en la barra de encima del cuadro.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::piezas::{ANCHO, LADO};
use super::retrato::Suyo;
use super::{AvisoHilo, Conversacion, Hoja};
use crate::edicion;
use crate::efectos::{Rama, Ramas};
use crate::hilo::Estado;
use crate::idioma::t;
use crate::marca::{Cara, lobo};
use crate::piezas::{Pulsable as _, duracion};
use crate::tema::{ConTintes as _, titular};

/// Lo que ocupa cada uno, de alto, y a qué altura va su duna.
const CADA: f32 = 124.;
const BASE: f32 = 62.;
/// Lo que ocupa quien manda.
const ARRIBA: f32 = 46.;
/// Lo menos que necesita, y lo más que se ensancha.
const JUSTO: f32 = 290.;
const ANCHURA: f32 = 400.;

/// Lo que queda a la derecha de lo hablado. Nada, si no da para enseñarlos.
fn sitio(ancho: f32) -> Option<f32> {
    let queda = ancho - f32::from(ANCHO) - 2. * f32::from(LADO) - 36.;
    (queda >= JUSTO).then_some(queda.min(ANCHURA))
}

/// Los que se enseñan si no caben todos: antes, los que siguen; y en el orden en que llegaron.
fn los_que_caben(siguen: &[bool], caben: usize) -> Vec<usize> {
    let mut cuales: Vec<usize> = (0..siguen.len()).collect();
    cuales.sort_by_key(|ix| !siguen[*ix]);
    cuales.truncate(caben);
    cuales.sort_unstable();
    cuales
}

impl Conversacion {
    fn sitio_al_lado(&self) -> Option<Size<Pixels>> {
        let hueco = self.hueco?;
        let ancho = sitio(hueco.size.width.into())?;
        (self.hoja() == Hoja::Chat && !self.en_marcha.con_el_esquema()).then_some(size(px(ancho), hueco.size.height))
    }

    /// Si se ven ahí: entonces la barra no los repite.
    pub(super) fn van_al_lado(&self) -> bool {
        self.tiene_agentes() && self.sitio_al_lado().is_some()
    }

    pub(super) fn los_de_al_lado_del_chat(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sitio = self.sitio_al_lado().filter(|_| self.tiene_agentes())?;
        let retrato = self.retrato(cx);
        let t = cx.t();
        // Abajo está el cuadro, que ocupa lo suyo.
        let caben = ((f32::from(sitio.height) - 190. - ARRIBA) / CADA).floor().max(1.) as usize;
        let siguen: Vec<bool> = retrato.suyos.iter().map(Suyo::sigue).collect();
        let cuales = los_que_caben(&siguen, caben);
        let (todos, trabajan) = (retrato.suyos.len(), siguen.iter().filter(|sigue| **sigue).count());
        let faltan = todos - cuales.len();
        let ven: Vec<&Suyo> = cuales.iter().map(|ix| &retrato.suyos[*ix]).collect();
        let ramas = ven.iter().enumerate().map(|(fila, suyo)| Rama {
            id: suyo.id.clone().into(),
            estado: suyo.estado,
            base: ARRIBA + fila as f32 * CADA + BASE,
        });
        let hilos = Ramas::todas(&self.ramas, ramas.collect(), ARRIBA, cx);
        let cuantos = if todos == 1 { t!("Un agente").to_string() } else { t!("{todos} agentes") };
        let dicho = match trabajan {
            0 if todos == 1 => t!("{cuantos}, ha acabado"),
            0 => t!("{cuantos}, han acabado"),
            _ if todos == 1 => t!("{cuantos}, trabajando"),
            _ => t!("{cuantos}, {trabajan} trabajando"),
        };
        let para: Vec<String> =
            self.agentes.de_la_barra().filter(|uno| uno.en_marcha()).filter_map(|uno| uno.para.clone()).collect();
        let quien = if edicion::es_mr() { edicion::nombre() } else { self.hilo.ia.nombre() };
        let manda = div()
            .h_flex()
            .h(px(ARRIBA))
            .gap_3()
            .child(div().flex_none().w(px(32.)).child(lobo(30., Cara::Tranquila, cx)))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().font_family(titular()).text_color(t.lana()).child(quien))
                    .child(div().truncate().text_sm().line_height(rems(1.2)).text_color(t.lana_tenue()).child(dicho)),
            )
            .when(para.len() > 1, |fila| {
                fila.child(
                    Button::new("para-todos")
                        .ghost()
                        .xsmall()
                        .child(div().text_sm().text_color(t.lana_media()).child(t!("Parar todos")))
                        .accessibility_label(t!("Parar todos"))
                        .on_click(cx.listener(move |este, _, _, cx| {
                            para.iter().for_each(|uno| este.para_a(uno.clone(), cx));
                        })),
                )
            });
        let filas: Vec<AnyElement> = ven.iter().map(|suyo| self.uno_de_al_lado(suyo, retrato.se_mira.as_deref(), cx)).collect();
        Some(
            div()
                .absolute()
                .top(px(4.))
                .right(LADO)
                .w(sitio.width)
                .child(
                    div()
                        .relative()
                        .v_flex()
                        .child(hilos)
                        .child(manda)
                        .children(filas)
                        .when(faltan > 0, |caja| {
                            let dicho = if faltan == 1 { t!("Ver el que falta").to_string() } else { t!("Ver los {faltan} que faltan") };
                            caja.child(
                                Button::new("ver-el-esquema")
                                    .ghost()
                                    .small()
                                    .ml(px(30.))
                                    .child(div().text_color(t.lana_media()).child(dicho.clone()))
                                    .accessibility_label(dicho)
                                    .tooltip(t!("Ver a todos en el esquema (Ctrl Mayús E)"))
                                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoHilo::Esquema))),
                            )
                        }),
                )
                .into_any_element(),
        )
    }

    fn uno_de_al_lado(&self, suyo: &Suyo, se_mira: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let (id, se_mira, sigue) = (suyo.id.clone(), se_mira == Some(suyo.id.as_str()), suyo.sigue());
        let grupo = SharedString::from(format!("al-lado-{id}"));
        let para = self.agentes.el(&id).and_then(|uno| uno.para.clone()).filter(|_| sigue);
        let hace = match suyo.estado {
            Estado::Espera => t.azul_letra(),
            Estado::Fallo => t.grana(),
            _ => t.lana_tenue(),
        };
        let (blanco, tiempo) = (t.lana(), duracion(suyo.lleva.as_secs()));
        let datos = suyo.modelo.as_ref().map_or(tiempo.clone(), |(_, modelo)| format!("{modelo}, {tiempo}"));
        div()
            .id(grupo.clone())
            .group(grupo.clone())
            .relative()
            .v_flex()
            .flex_none()
            .h(px(CADA))
            .pl(px(40.))
            .pt(px(BASE + 8.))
            .when(suyo.se_ve, |caja| {
                caja.pulsable(t!("Ver lo que hace: {}", suyo.tarea))
                    .cursor_pointer()
                    .on_click(cx.listener(move |este, _, _, cx| este.mira_a(&id, cx)))
            })
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if sigue || se_mira { t.lana() } else { t.lana_media() })
                            .when(sigue || se_mira, |tarea| tarea.font_weight(FontWeight::MEDIUM))
                            .when(se_mira, |tarea| tarea.text_color(t.azul_letra()))
                            .group_hover(grupo.clone(), move |tarea| tarea.text_color(blanco))
                            .child(suyo.tarea.clone()),
                    )
                    .children(para.map(|para| {
                        let nombre = t!("Parar solo esto: {}", suyo.tarea);
                        Button::new(SharedString::from(format!("para-{}", suyo.id)))
                            .ghost()
                            .xsmall()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.lana_tenue())
                                    .group_hover(grupo.clone(), move |letra| letra.text_color(blanco))
                                    .child(t!("Parar")),
                            )
                            .accessibility_label(nombre.clone())
                            .tooltip(nombre)
                            .on_click(cx.listener(move |este, _, _, cx| {
                                cx.stop_propagation();
                                este.para_a(para.clone(), cx);
                            }))
                    })),
            )
            .child(
                div()
                    .h_flex()
                    .gap_3()
                    .text_sm()
                    .line_height(rems(1.25))
                    .child(div().flex_1().min_w_0().truncate().text_color(hace).child(suyo.ahora.clone()))
                    .child(div().flex_none().text_xs().text_color(t.lana_tenue()).child(datos)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod pruebas {
    use super::{los_que_caben, sitio};

    #[test]
    fn van_al_lado_solo_si_lo_hablado_no_pierde_sitio() {
        assert_eq!(sitio(1_010.), None);
        assert!(sitio(1_314.).is_some_and(|ancho| ancho > 300.));
        assert_eq!(sitio(3_000.), Some(400.));
    }

    #[test]
    fn si_no_caben_todos_se_ven_antes_los_que_siguen() {
        assert_eq!(los_que_caben(&[false, true, false, true], 9), [0, 1, 2, 3]);
        assert_eq!(los_que_caben(&[false, true, false, true], 3), [0, 1, 3]);
        assert_eq!(los_que_caben(&[false, true, false, true], 1), [1]);
    }
}
