// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo se ve cada cosa que pasa en una conversación.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::text::TextViewState;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::antes::{con_su_tono, raya};
use super::enlaces::{abre_enlace, enlaza};
use super::volver::grupo_de;
use super::{AvisoHilo, Conversacion};
use crate::charla::{Hecho, Pieza};
use crate::cuentas::Paso as Gestion;
use crate::idioma::{al_ensenar, di, t};
use crate::marcar::Texto;
use crate::red;
use crate::tema::{ConTintes as _, LETRA, de_codigo, titular};

const DE_NUEVO: &str = "Desde aquí empieza de nuevo: de lo de arriba ya no se acuerda";

/// El ancho a partir del cual una línea se hace larga de leer.
pub const ANCHO: Pixels = px(860.);
/// Lo que se deja a los dos lados de la conversación y de lo que se escribe.
pub const LADO: Pixels = px(28.);

/// Mensajes de la persona más largos que esto se enseñan plegados.
const LINEAS_PERSONA: usize = 14;

/// Una respuesta, lista para dibujarse.
pub(super) struct Escrito {
    pub estado: Entity<TextViewState>,
    /// Ya acabada: si nombra algún sitio del código, como queda con ellos enlazados.
    enlazado: Option<Option<String>>,
}

impl Escrito {
    pub fn cambia(&mut self, texto: &str, cx: &mut App) {
        self.enlazado = None;
        self.estado.update(cx, |estado, cx| estado.set_text(texto, cx));
    }
}

/// Cuánto aire lleva encima cada pieza, según lo que hay antes: los pasos van más juntos y lo que
/// dice la persona abre un trozo nuevo.
fn aire(antes: Option<&Pieza>, esta: &Pieza) -> Pixels {
    use Pieza::*;
    match (antes, esta) {
        (None, _) => px(12.),
        (_, Persona { .. } | DeNuevo | Resumido(_) | Limpio(_)) => px(28.),
        (Some(Persona { .. }), _) => px(14.),
        (Some(Paso(_) | Pensado { .. }), Paso(_) | Pensado { .. }) => px(4.),
        _ => px(12.),
    }
}

impl Conversacion {
    pub(super) fn fila(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(pieza) = self.la_charla().piezas.get(ix).cloned() else {
            return Empty.into_any_element();
        };
        self.marcado.pieza(ix);
        let es_ultima = ix + 1 == self.la_charla().piezas.len();
        // Lo que se ha juntado con otros pasos solo ocupa si es él quien lleva la línea o si se ha abierto.
        let (tanda, se_ve) = self.en_su_tanda(ix);
        let se_ve = se_ve && pieza.se_ve();
        let recibo = self.el_recibo(ix);
        if tanda.is_none() && !se_ve && recibo.is_none() {
            return if es_ultima { div().pb_5().into_any_element() } else { Empty.into_any_element() };
        }
        // De las dos rayas seguidas se ve la que tiene la nota.
        if pieza == Pieza::DeNuevo && matches!(self.la_charla().piezas.get(ix + 1), Some(Pieza::Limpio(_))) {
            return Empty.into_any_element();
        }
        let encima = aire(self.la_charla().piezas[..ix].iter().rfind(|antes| antes.se_ve()), &pieza);
        let linea = tanda.map(|tanda| self.linea_de_la_tanda(tanda, cx));
        // El de una respuesta va en la línea de copiarla.
        let recibo = recibo.filter(|_| !matches!(pieza, Pieza::Respuesta { .. })).map(|recibo| {
            let linea = self.linea_del_recibo(ix, &recibo, cx).ml(px(-8.));
            div().v_flex().child(linea).children(self.dentro_del_recibo(ix, &recibo, cx))
        });
        let dibujada = match pieza {
            _ if !se_ve => Empty.into_any_element(),
            Pieza::Persona { texto, imagenes, .. } => self.persona(ix, self.sin_marcas(texto), imagenes, cx),
            Pieza::Respuesta { texto, acabada, .. } => self.respuesta(ix, texto, acabada, cx),
            Pieza::Pensado { texto, acabado } => self.pensado(ix, texto, acabado, cx),
            Pieza::Paso(paso) => self.paso(ix, &paso, cx),
            Pieza::Lista(cosas) => self.lista_de_cosas(&cosas, cx),
            Pieza::Aviso(aviso) => self.aviso(aviso, cx),
            Pieza::Error(error) => self.error(ix, error, es_ultima, cx),
            Pieza::DeNuevo => raya(di(DE_NUEVO), cx).into_any_element(),
            Pieza::Resumido(resumen) => self.resumido(ix, resumen, cx),
            Pieza::Limpio(como) => self.contexto_limpio(ix, como, cx),
        };
        let dentro = con_su_tono(div().relative().w_full().max_w(ANCHO), self.ya_no_lo_recuerda(ix));
        div()
            .w_full()
            .pt(encima)
            .when(es_ultima, |fila| fila.pb_5())
            .group(grupo_de(ix))
            .children(self.mas_arriba(ix, cx))
            .child(
                dentro
                    .children(linea)
                    .child(dibujada)
                    .children(recibo)
                    .children(self.luz_de(ix, window, cx))
                    .children(self.la_hora_encima(ix, cx))
                    .children(self.que_hacer_con(ix, window, cx)),
            )
            .into_any_element()
    }

    pub(super) fn cambia_abierta(&mut self, ix: usize, cx: &mut Context<Self>) {
        if !self.las_abiertas_mut().remove(&ix) {
            self.las_abiertas_mut().insert(ix);
        }
        self.la_lista().clone().update(cx, |lista, cx| {
            lista.remeasure_items(ix..ix + 1, cx);
        });
        cx.notify();
    }

    /// Lo que pide la persona es el titular de lo que viene debajo: cuanto más corto, más grande.
    fn persona(&mut self, ix: usize, texto: String, imagenes: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let mandadas = self.imagenes_del_mensaje(ix, cx);
        let mandadas = mandadas.or_else(|| Some(self.imagenes_dichas(imagenes, cx)?.into_any_element()));
        let (largo, letras) = (texto.lines().count(), texto.chars().count());
        let plegado = largo > LINEAS_PERSONA && !self.las_abiertas().contains(&ix);
        // Aunque esté plegado, se marca y se copia entero.
        let trozo = self.marcado.trozo(texto.clone());
        let visible = if plegado {
            texto.lines().take(LINEAS_PERSONA - 4).collect::<Vec<_>>().join("\n")
        } else {
            texto
        };
        let ancho = self.hueco.map_or(ANCHO, |hueco| hueco.size.width);
        let (estrecho, mediano) = (ancho < px(620.), ancho < px(820.));
        let titular = |tamano: f32, renglon: f32| {
            div().font_family(titular()).text_size(rems(tamano)).line_height(rems(tamano * renglon))
        };
        let escrito = match (largo, letras) {
            (..=3, ..=110) if estrecho => titular(1.3, 1.3),
            (..=3, ..=110) if mediano => titular(1.5, 1.28),
            (..=3, ..=110) => titular(1.85, 1.24),
            (..=6, ..=320) => titular(1.25, 1.38),
            _ => div().font_weight(FontWeight::MEDIUM).line_height(relative(1.55)),
        };
        div()
            .v_flex()
            .gap_2()
            .when(!visible.is_empty(), |caja| caja.child(escrito.text_color(t.lana()).child(trozo.pinta(0, visible, cx))))
            .when(largo > LINEAS_PERSONA, |caja| {
                let texto = if plegado { t!("Ver las {largo} líneas") } else { t!("Plegar").into() };
                caja.child(
                    div()
                        .id(("plegar", ix))
                        .text_sm()
                        .text_color(t.lana_tenue())
                        .cursor_pointer()
                        .hover(|s| s.text_color(t.lana()))
                        .child(texto)
                        .on_click(cx.listener(move |este, _, _, cx| este.cambia_abierta(ix, cx))),
                )
            })
            .children(mandadas)
            .into_any_element()
    }

    fn texto_con_formato(&mut self, ix: usize, texto: &str, acabada: bool, cx: &mut Context<Self>) -> Div {
        let proyecto = self.hilo.proyecto.clone();
        let escrito = self.los_textos().entry(ix).or_insert_with(|| Escrito {
            estado: cx.new(|cx| TextViewState::markdown(texto, cx)),
            enlazado: None,
        });
        // Mientras escribe no se busca: se haría con cada palabra, y cambiaría bajo los ojos.
        if acabada && escrito.enlazado.is_none() {
            let enlazado = enlaza(texto, |ruta| red::desde(&proyecto, ruta).is_some_and(|ruta| ruta.is_file()));
            if let Some(enlazado) = &enlazado {
                escrito.estado.update(cx, |estado, cx| estado.set_text(enlazado, cx));
            }
            escrito.enlazado = Some(enlazado);
        }
        let texto = escrito.enlazado.as_ref().and_then(Option::as_deref).unwrap_or(texto);
        let (estado, texto) = (escrito.estado.clone(), texto.to_string());
        let este = cx.entity().downgrade();
        let de_aqui = este.clone();
        let vista = red::escrito(&estado)
            .stream_fade(!acabada && !cx.reduce_motion())
            .code_block_actions(move |bloque, _, cx| {
                let id = format!("copia-codigo-{ix}-{}", bloque.span.map_or(0, |s| s.start));
                let boton = de_aqui.read_with(cx, |este, _| este.marcado.boton(id, t!("Copiar"), bloque.code()));
                div().children(boton.ok())
            })
            .on_link_click(move |enlace, _, _, cx| match abre_enlace(enlace, &proyecto) {
                _ if este.read_with(cx, |este, _| este.marcado.ha_arrastrado()).unwrap_or(true) => {}
                Some((ruta, punto)) => {
                    este.update(cx, |_, cx| cx.emit(AvisoHilo::Archivo(ruta, punto))).ok();
                }
                None => red::abre_pagina(enlace, cx),
            });
        self.marcado.con_formato(&estado, &texto, vista, cx)
    }

    fn respuesta(&mut self, ix: usize, texto: String, acabada: bool, cx: &mut Context<Self>) -> AnyElement {
        let para_la_nota = self.guarda_para_la_nota(ix, &texto, cx);
        let cierra_el_turno = acabada && self.cierra_el_turno(ix);
        let recibo = self.el_recibo(ix);
        div()
            .v_flex()
            .gap_1()
            .line_height(relative(1.6))
            // Lo que se lee seguido va en letra de leer, también en Mr. Lup.
            .child(div().font_family(LETRA).child(self.texto_con_formato(ix, &texto, acabada, cx)))
            .children(self.imagenes_del_mensaje(ix, cx).map(|suyas| div().py_2().child(suyas)))
            .when(cierra_el_turno, |caja| {
                caja.child(
                    div()
                        .h_flex()
                        .ml(px(-6.))
                        .gap_1()
                        .child(
                            self.marcado
                                .boton(format!("copia-{ix}"), t!("Copiar la respuesta"), texto)
                                .xsmall()
                                .text_color(cx.t().lana_tenue()),
                        )
                        .children(recibo.as_ref().map(|recibo| self.linea_del_recibo(ix, recibo, cx)))
                        .children(para_la_nota)
                        .children(self.la_hora(ix, cx)),
                )
                .children(recibo.as_ref().and_then(|recibo| self.dentro_del_recibo(ix, recibo, cx)))
            })
            .into_any_element()
    }

    /// Una línea que se abre: icono, qué hace, con qué y cómo ha ido.
    pub(super) fn renglon(&self, ix: usize, dibujo: AnyElement, se_abre: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.t();
        let abierto = self.las_abiertas().contains(&ix);
        div()
            .id(("renglon", ix))
            .h_flex()
            .gap_2()
            .h(px(28.))
            .mx(px(-8.))
            .px_2()
            .rounded(crate::tema::esquina(7.))
            .text_sm()
            .child(dibujo)
            .when(se_abre, |fila| {
                fila.cursor_pointer()
                    .hover(|s| s.bg(t.roce()))
                    .aria_expanded(abierto)
                    .on_click(cx.listener(move |este, _, _, cx| {
                        if este.marcado.ha_arrastrado() {
                            return;
                        }
                        let paso = match este.la_charla().piezas.get(ix) {
                            Some(Pieza::Paso(paso)) if este.lleva_a(&paso.id) => Some(paso.id.clone()),
                            _ => None,
                        };
                        match paso {
                            Some(id) => este.mira_a(&id, cx),
                            None => este.cambia_abierta(ix, cx),
                        }
                    }))
            })
    }

    fn pensado(&mut self, ix: usize, texto: String, acabado: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let hay = !texto.trim().is_empty();
        let abierto = hay && self.las_abiertas().contains(&ix);
        let dicho = if acabado { t!("Lo ha pensado") } else { t!("Pensando") };
        // En su sitio, como el dibujo de los demás pasos.
        let icono = div().h_flex().justify_center().w(px(22.)).flex_none().child(Icon::new(IconName::Brain).small());
        let renglon = self
            .renglon(ix, icono.into_any_element(), hay, cx)
            .text_color(t.lana_tenue())
            .child(self.marcado.llano(dicho, cx).con_mano(hay));
        div()
            .v_flex()
            .child(renglon)
            .when(abierto, |caja| {
                caja.child(
                    div()
                        .ml_6()
                        .py_1()
                        .text_sm()
                        .text_color(t.lana_media())
                        .child(self.marcado.llano(texto.trim().to_string(), cx)),
                )
            })
            .into_any_element()
    }

    fn lista_de_cosas(&self, cosas: &[(String, Hecho)], cx: &App) -> AnyElement {
        let t = cx.t();
        div()
            .v_flex()
            .gap_1p5()
            .py_1()
            .children(cosas.iter().map(|(cosa, hecho)| {
                let (icono, color, letra) = match hecho {
                    Hecho::Hecho => (IconName::Check, t.lana_tenue(), t.lana_tenue()),
                    Hecho::EnMarcha => (IconName::ArrowRight, t.lana(), t.lana()),
                    Hecho::Pendiente => (IconName::Circle, t.lana_tenue(), t.lana_media()),
                };
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(div().pt(px(3.)).child(Icon::new(icono).xsmall().text_color(color)))
                    .child(div().min_w_0().text_color(letra).child(self.marcado.llano(cosa.clone(), cx)))
            }))
            .into_any_element()
    }

    fn aviso(&self, aviso: String, cx: &App) -> AnyElement {
        let t = cx.t();
        div()
            .flex()
            .gap_2()
            .text_sm()
            .text_color(t.lana_tenue())
            .child(div().pt(px(3.)).child(Icon::new(IconName::Info).small()))
            .child(div().min_w_0().child(self.marcado.llano(al_ensenar(&aviso), cx)))
            .into_any_element()
    }

    fn error(&self, ix: usize, error: String, es_ultimo: bool, cx: &mut Context<Self>) -> AnyElement {
        if es_ultimo && let Some(tarjeta) = self.para_conectar(ix, &error, cx) {
            return tarjeta;
        }
        let t = cx.t();
        let que = al_ensenar(&self.dicho_ya(error));
        let arregla = (es_ultimo && self.puede_ser_vieja()).then_some(self.hilo.ia);
        let se_repite = es_ultimo && !self.enviado.vacio();
        div()
            .v_flex()
            .gap_3()
            .py_1()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().pt(px(3.)).child(Icon::new(IconName::CircleAlert).small().text_color(t.grana())))
                    .child(div().min_w_0().child(self.marcado.llano(que, cx))),
            )
            .when(arregla.is_some() || se_repite, |caja| {
                caja.child(
                    div()
                        .h_flex()
                        .gap_2()
                        .children(arregla.map(|ia| {
                            Button::new(("al-dia", ix)).primary().small().label(t!("Ponerla al día")).on_click(
                                cx.listener(move |este, _, _, cx| este.pide_y_manda(ia, Gestion::PonAlDia, cx)),
                            )
                        }))
                        .when(se_repite, |fila| {
                            fila.child(
                                Button::new(("repite", ix))
                                    .small()
                                    .outline()
                                    .label(t!("Volver a mandarlo"))
                                    .on_click(cx.listener(|este, _, _, cx| este.repite(cx))),
                            )
                        }),
                )
            })
            .into_any_element()
    }
}

/// Texto de máquina: órdenes y lo que contestan.
pub(super) fn fijo(texto: Texto, color: Hsla, cx: &App) -> Div {
    de_codigo(div(), cx).px_3().py_2().text_color(color).child(texto)
}
