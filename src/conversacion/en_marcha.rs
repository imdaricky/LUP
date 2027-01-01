// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que la IA tiene en marcha aparte, justo encima del cuadro: una fila por agente, con su tarea y lo que hace ahora.
//! Al pulsar una, lo hablado deja su sitio a todo lo que va haciendo ese agente, y se vuelve igual de fácil.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::message_scroller::MessageScrollerState;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::piezas::{ANCHO, Escrito};
use super::{AvisoHilo, Conversacion, Hoja, estrecha};
use crate::agentes::{Agente, ComoVa, lo_ultimo};
use crate::charla::{Charla, Pieza, Toque};
use crate::efectos::tendida;
use crate::hilo::{Estado, glifo};
use crate::modelos;
use crate::motor::{Orden, en_llano};
use crate::piezas::{Pulsable as _, boton, con_puntos, duracion};
use crate::tema::ConTintes as _;

const FILA: Pixels = px(32.);
/// Con más filas, la barra se mueve por dentro: lo hablado no puede quedarse sin sitio.
const FILAS: usize = 6;
/// Lo que se ve cuando no caben: media fila asoma por abajo para que se note que hay más.
const ASOMAN: f32 = 5.5;

#[derive(Default)]
pub(super) struct EnMarcha {
    /// Si la persona la ha plegado o desplegado. Mientras no diga nada, se pliega sola cuando ya no queda nada que mirar.
    plegada: Option<bool>,
    /// El esquema está abierto al lado: allí están todos, y aquí hace más falta el sitio.
    con_esquema: bool,
    /// Enseña también los que han acabado, aunque sean muchos.
    todos: bool,
    mirada: Option<Mirada>,
}

/// Lo que hace uno de ellos, puesto en el sitio de lo hablado.
struct Mirada {
    id: String,
    textos: HashMap<usize, Escrito>,
    abiertas: HashSet<usize>,
    lista: Entity<MessageScrollerState>,
    /// Lo que va escribiendo una orden solo está en su archivo.
    _lee: Task<()>,
}

impl EnMarcha {
    /// Que se pliegue o se despliegue sola, como si la persona no hubiera dicho nada.
    pub fn como_estaba(&mut self) {
        self.plegada = None;
    }

    /// Se le pide otra cosa: la barra empieza de nuevo.
    pub fn otra_cosa(&mut self) {
        *self = Self { con_esquema: self.con_esquema, ..Self::default() };
    }
}

pub(super) fn como_se_dibuja(va: ComoVa) -> Estado {
    match va {
        ComoVa::EnMarcha => Estado::Trabaja,
        ComoVa::Bien => Estado::Lista,
        ComoVa::Mal => Estado::Fallo,
        ComoVa::Parado => Estado::Quieta,
    }
}

// ---------------------------------------------------------------------------------------------
// Qué hoja se está viendo: la de lo hablado o la de un agente

impl Conversacion {
    pub(super) fn la_charla(&self) -> &Charla {
        let suya = self.en_marcha.mirada.as_ref().and_then(|mirada| self.agentes.el(&mirada.id));
        suya.map_or(&self.charla, |agente| &agente.charla)
    }

    pub(super) fn los_textos(&mut self) -> &mut HashMap<usize, Escrito> {
        self.en_marcha.mirada.as_mut().map_or(&mut self.textos, |mirada| &mut mirada.textos)
    }

    pub(super) fn las_abiertas(&self) -> &HashSet<usize> {
        self.en_marcha.mirada.as_ref().map_or(&self.abiertas, |mirada| &mirada.abiertas)
    }

    pub(super) fn las_abiertas_mut(&mut self) -> &mut HashSet<usize> {
        self.en_marcha.mirada.as_mut().map_or(&mut self.abiertas, |mirada| &mut mirada.abiertas)
    }

    pub(super) fn la_lista(&self) -> &Entity<MessageScrollerState> {
        self.en_marcha.mirada.as_ref().map_or(&self.lista, |mirada| &mirada.lista)
    }

    /// Si es lo hablado lo que se ve, y no lo de un agente.
    pub(super) fn se_ve_lo_hablado(&self) -> bool {
        self.en_marcha.mirada.is_none()
    }

    /// El agente que se mira, si es lo de uno lo que se ve.
    pub fn a_quien_se_mira(&self) -> Option<&str> {
        self.en_marcha.mirada.as_ref().map(|mirada| mirada.id.as_str())
    }

    /// Con quién se habla en lo que se ve.
    pub(super) fn quien_se_ve(&self) -> String {
        let suyo = self.en_marcha.mirada.as_ref().and_then(|mirada| self.agentes.el(&mirada.id));
        suyo.map_or_else(|| self.hilo.ia.nombre().into(), |agente| agente.tarea.clone())
    }

    /// Lo que se ve, si sigue haciéndose: lo último aún no está dicho del todo.
    pub(super) fn sigue_lo_que_se_ve(&self) -> bool {
        match self.en_marcha.mirada.as_ref() {
            Some(mirada) => self.agentes.el(&mirada.id).is_some_and(Agente::en_marcha),
            None => self.trabaja(),
        }
    }

    /// Un paso con el que se encargó algo de lo que se sabe todo: al pulsarlo se va a ello.
    pub(super) fn lleva_a(&self, paso: &str) -> bool {
        self.se_ve_lo_hablado() && self.agentes.el(paso).is_some_and(|uno| uno.se_ve_por_dentro)
    }

    pub(super) fn mira_a(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.en_marcha.mirada.as_ref().is_some_and(|mirada| mirada.id == id) {
            return self.deja_de_mirar(cx);
        }
        let Some(agente) = self.agentes.el(id).filter(|uno| uno.se_ve_por_dentro) else { return };
        let (cuantas, orden) = (agente.charla.piezas.len(), agente.tipo.is_none());
        let lista = cx.new(|cx| MessageScrollerState::new(cuantas, cx));
        cx.observe(&lista, |_, _, cx| cx.notify()).detach();
        lista.update(cx, |lista, cx| lista.scroll_to_end(cx));
        self.marcado.desmarca(cx);
        self.en_marcha.mirada = Some(Mirada {
            id: id.into(),
            textos: HashMap::new(),
            // De una orden solo hay una cosa que ver.
            abiertas: orden.then_some(0).into_iter().collect(),
            lista,
            _lee: if orden { Self::lee_lo_que_dice(id.into(), cx) } else { Task::ready(()) },
        });
        cx.notify();
    }

    pub(super) fn deja_de_mirar(&mut self, cx: &mut Context<Self>) {
        if let Some(mirada) = self.en_marcha.mirada.take() {
            self.senala_en_el_esquema(mirada.id, cx);
            self.marcado.desmarca(cx);
            cx.notify();
        }
    }

    /// Mientras se mira una orden, se lee cada segundo lo último que ha escrito.
    fn lee_lo_que_dice(id: String, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |este, cx| {
            loop {
                let mira = este.read_with(cx, |este, _| este.agentes.el(&id).map(|uno| (uno.escribe.clone(), uno.en_marcha())));
                let Ok(Some((donde, sigue))) = mira else { return };
                let dicho = cx.background_spawn(async move { donde.and_then(|donde| lo_ultimo(&donde)) }).await;
                let puesto = este.update(cx, |este, cx| {
                    let toque = dicho.zip(este.agentes.el_mut(&id)).map(|(dicho, uno)| uno.dice(dicho));
                    este.le_ha_pasado(&id, toque.unwrap_or(Toque::Nada), cx);
                });
                if puesto.is_err() || !sigue {
                    return;
                }
                cx.background_executor().timer(Duration::from_secs(1)).await;
            }
        })
    }

    /// Le ha pasado algo a uno de ellos. Si es el que se mira, se pinta.
    pub(super) fn le_ha_pasado(&mut self, id: &str, toque: Toque, cx: &mut Context<Self>) {
        cx.notify();
        let Some(mirada) = self.en_marcha.mirada.as_mut().filter(|mirada| mirada.id == id) else { return };
        match toque {
            // Puede que haya acabado, y entonces lo último se pliega.
            Toque::Nada => self.remide_las_tandas(cx),
            Toque::Nueva(_) => {
                mirada.lista.update(cx, |lista, cx| {
                    lista.append(1, cx);
                });
                self.remide_las_tandas(cx);
            }
            Toque::Cambia(ix) => {
                let dicha = self.agentes.el(id).and_then(|uno| uno.charla.piezas.get(ix));
                if let (Some(texto), Some(Pieza::Respuesta { texto: dicho, .. })) = (mirada.textos.get_mut(&ix), dicha) {
                    texto.cambia(dicho, cx);
                }
                mirada.lista.update(cx, |lista, cx| {
                    lista.remeasure_items(ix..ix + 1, cx);
                });
            }
        }
    }

    /// En su sitio o al lado: allí están todos, y la barra no hace falta entera.
    fn con_el_esquema_abierto(&self) -> bool {
        self.en_marcha.con_esquema || self.hoja() == Hoja::Esquema
    }

    /// Se abre o se cierra al lado su esquema. La barra se pliega o vuelve a como estaba.
    pub fn con_esquema(&mut self, abierto: bool, cx: &mut Context<Self>) {
        (self.en_marcha.con_esquema, self.en_marcha.plegada) = (abierto, None);
        cx.notify();
    }

    fn para_a(&mut self, para: String, cx: &mut Context<Self>) {
        if let Some(motor) = &self.motor {
            motor.dice(Orden::ParaUno(para));
            cx.notify();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// La barra

impl Conversacion {
    pub(super) fn barra_de_agentes(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.t();
        let pasos = self.fila_de_los_pasos(cx);
        let dicho = self.agentes.dicho();
        if dicho.is_none() && pasos.is_none() {
            return None;
        }
        let cuantos = self.agentes.de_la_barra().count();
        let quieta = self.agentes.trabajando() == 0 && !self.trabaja();
        let plegada = cuantos > 1 && self.en_marcha.plegada.unwrap_or(quieta || self.es_bajo() || self.con_el_esquema_abierto());
        let (ven, callan) = self.agentes.a_la_vista(self.en_marcha.todos);
        // Con uno solo, su fila ya lo dice todo.
        let cabecera = dicho.filter(|_| cuantos > 1).map(|dicho| self.cabecera_de_la_barra(dicho, plegada, cx));
        let filas = (!plegada && !ven.is_empty()).then(|| {
            let cuantas = ven.len() + usize::from(callan > 0);
            let alto = FILA * if cuantas > FILAS { ASOMAN } else { FILAS as f32 };
            div()
                .id("los-agentes")
                .v_flex()
                .max_h(alto)
                .overflow_y_scroll()
                .children(ven.iter().map(|uno| self.fila_de_un_agente(uno, cx)))
                .when(callan > 0, |filas| {
                    let dicho = if callan == 1 { "Ver el que ya ha acabado".into() } else { format!("Ver los {callan} que ya han acabado") };
                    filas.child(
                        div()
                            .id("los-acabados")
                            .pulsable(dicho.clone())
                            .h_flex()
                            .flex_none()
                            .h(FILA)
                            .pl(px(42.))
                            .cursor_pointer()
                            .text_color(t.lana_tenue())
                            .hover(|fila| fila.text_color(t.lana()))
                            .child(dicho)
                            .on_click(cx.listener(|este, _, _, cx| {
                                este.en_marcha.todos = true;
                                cx.notify();
                            })),
                    )
                })
        });
        Some(
            div()
                .w_full()
                .max_w(ANCHO)
                .mx_auto()
                .pt_1()
                .pb_2()
                .child(
                    div()
                        .v_flex()
                        .rounded(crate::tema::esquina(11.))
                        .border_1()
                        .border_color(t.hebra())
                        .bg(t.hondo())
                        .overflow_hidden()
                        .text_sm()
                        .children(cabecera)
                        .children(pasos)
                        .children(filas),
                )
                .into_any_element(),
        )
    }

    fn cabecera_de_la_barra(&self, dicho: String, plegada: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let sigue = self.agentes.trabajando() > 0;
        let para: Vec<String> =
            self.agentes.de_la_barra().filter(|uno| uno.en_marcha()).filter_map(|uno| uno.para.clone()).collect();
        let estado = if sigue { Estado::Trabaja } else { Estado::Lista };
        let nombre = if plegada { "Ver los agentes" } else { "Plegar los agentes" };
        div()
            .id("cabecera-de-los-agentes")
            .pulsable(nombre)
            .h_flex()
            .flex_none()
            .gap_2()
            .h(FILA)
            .pl_3()
            .pr_1()
            .cursor_pointer()
            .hover(|fila| fila.bg(t.roce()))
            .when(!plegada, |fila| fila.border_b_1().border_color(t.hebra()))
            .child(glifo(estado, estado.color(&t), cx))
            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(dicho))
            .when(!self.con_el_esquema_abierto(), |fila| {
                fila.child(
                    Button::new("ver-el-esquema")
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(IconName::Workflow))
                        .label("Esquema")
                        .tooltip("Ver a todos y lo que hace cada uno (Ctrl Mayús E)")
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.stop_propagation();
                            cx.emit(AvisoHilo::Esquema);
                        })),
                )
            })
            .when(para.len() > 1, |fila| {
                fila.child(Button::new("para-todos").ghost().xsmall().label("Parar todos").on_click(cx.listener(
                    move |este, _, _, cx| {
                        cx.stop_propagation();
                        para.iter().for_each(|uno| este.para_a(uno.clone(), cx));
                    },
                )))
            })
            .child(
                div().px_1p5().child(
                    Icon::new(if plegada { IconName::ChevronUp } else { IconName::ChevronDown }).small().text_color(t.lana_tenue()),
                ),
            )
            .on_click(cx.listener(move |este, _, _, cx| {
                este.en_marcha.plegada = Some(!plegada);
                cx.notify();
            }))
            .into_any_element()
    }

    /// «3 de 7», con el que tiene entre manos. Al pulsarla se va a la lista entera.
    fn fila_de_los_pasos(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let va = self.charla.por_donde_va().filter(|_| self.trabaja() || self.agentes.trabajando() > 0)?;
        let t = cx.t();
        let parte = va.hechas as f32 / va.todas as f32;
        let dicho = va.ahora.unwrap_or_else(|| "Todos los pasos, hechos".into());
        Some(
            div()
                .id("los-pasos")
                .pulsable("Ver todos los pasos")
                .h_flex()
                .flex_none()
                .gap_2()
                .h(FILA)
                .px_3()
                .cursor_pointer()
                .hover(|fila| fila.bg(t.roce()))
                .child(div().w(px(22.)).flex_none().child(Icon::new(IconName::ListChecks).small().text_color(t.lana_tenue())))
                .child(div().flex_1().min_w_0().truncate().child(dicho))
                .child(div().w(px(72.)).flex_none().child(tendida(parte, None, 6., t.lana(), t.hebra_fuerte())))
                .child(div().flex_none().text_xs().text_color(t.lana_tenue()).child(format!("{} de {}", va.hechas, va.todas)))
                .on_click(cx.listener(|este, _, window, cx| {
                    este.pon(Hoja::Chat, window, cx);
                    if let Some(ix) = este.charla.piezas.iter().rposition(|pieza| matches!(pieza, Pieza::Lista(_))) {
                        este.lista.update(cx, |lista, cx| {
                            lista.scroll_to_item(ix, cx);
                        });
                    }
                }))
                .into_any_element(),
        )
    }

    fn modelo_de(&self, agente: &Agente, cx: &App) -> Option<String> {
        agente.modelo.as_deref().map(|modelo| modelos::nombre(modelo, &self.sabe(cx)))
    }

    fn fila_de_un_agente(&self, agente: &Agente, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let (id, se_ve) = (agente.id.clone(), agente.se_ve_por_dentro);
        let se_mira = self.en_marcha.mirada.as_ref().is_some_and(|mirada| mirada.id == agente.id);
        let sigue = agente.en_marcha();
        let te_espera = self.te_espera(agente);
        let estado = if te_espera { Estado::Espera } else { como_se_dibuja(agente.va) };
        let ahora = if te_espera { "Te pide permiso".into() } else { agente.ahora() };
        let color = if agente.va == ComoVa::Bien { t.lana_tenue() } else { estado.color(&t) };
        let ancha = !estrecha(self.hueco);
        let para = agente.para.clone().filter(|_| sigue).map(|para| {
            boton(SharedString::from(format!("para-{id}")), IconName::Square, format!("Parar solo esto: {}", agente.tarea))
                .xsmall()
                .on_click(cx.listener(move |este, _, _, cx| {
                    cx.stop_propagation();
                    este.para_a(para.clone(), cx);
                }))
        });
        let dato = |dicho: String| div().flex_none().text_xs().text_color(t.lana_tenue()).child(dicho);
        div()
            .id(SharedString::from(format!("agente-{id}")))
            .h_flex()
            .flex_none()
            .gap_2()
            .h(FILA)
            .pl_3()
            .pr_1()
            .when(se_mira, |fila| fila.bg(t.realce()))
            .when(se_ve, |fila| {
                fila.pulsable(format!("Ver lo que hace: {}", agente.tarea))
                    .cursor_pointer()
                    .when(!se_mira, |fila| fila.hover(|fila| fila.bg(t.roce())))
                    .on_click(cx.listener(move |este, _, _, cx| este.mira_a(&id, cx)))
            })
            .child(glifo(estado, color, cx))
            .child(
                div()
                    .min_w_0()
                    .max_w(relative(0.55))
                    .flex_none()
                    .truncate()
                    .text_color(if sigue || se_mira { t.lana() } else { t.lana_media() })
                    .child(agente.tarea.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(if te_espera || agente.va == ComoVa::Mal { color } else { t.lana_tenue() })
                    .child(ahora),
            )
            .children(self.modelo_de(agente, cx).filter(|_| ancha).map(dato))
            .child(dato(duracion(agente.lleva().as_secs())).min_w(px(38.)).text_right())
            // Al acabar, el sitio del botón se queda: que no se mueva el tiempo.
            .child(div().w(px(24.)).flex_none().children(para))
            .into_any_element()
    }

    /// «2 de 9», y cómo se pasa al siguiente sin volver al chat.
    fn los_de_al_lado(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (todos, va) = self.por_cual_se_va().filter(|(todos, _)| todos.len() > 1)?;
        let t = cx.t();
        let pasa = |adelante: bool, cx: &mut Context<Self>| {
            let (id, icono, nombre) = match adelante {
                false => ("el-anterior", IconName::ChevronUp, "El anterior (Alt ↑)"),
                true => ("el-siguiente", IconName::ChevronDown, "El siguiente (Alt ↓)"),
            };
            boton(id, icono, nombre).xsmall().on_click(cx.listener(move |este, _, _, cx| este.mira_al_otro(adelante, cx)))
        };
        let cuenta = format!("{} de {}", va + 1, todos.len());
        Some(
            div()
                .h_flex()
                .flex_none()
                .child(pasa(false, cx))
                .child(pasa(true, cx))
                .when(!self.va_justa(), |fila| fila.child(div().pl_1().text_xs().text_color(t.lana_tenue()).child(cuenta))),
        )
    }

    /// Encima de lo que hace un agente: cómo se vuelve, quién es y con qué va.
    pub(super) fn cabecera_del_que_se_mira(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let agente = self.agentes.el(&self.en_marcha.mirada.as_ref()?.id)?;
        let t = cx.t();
        let estado = if self.te_espera(agente) { Estado::Espera } else { como_se_dibuja(agente.va) };
        // Con el esquema al lado no cabe todo: mejor menos datos que uno cortado a la mitad.
        let (ancha, justa) = (self.hueco.is_none_or(|hueco| hueco.size.width > px(760.)), self.va_justa());
        let tipo = agente.tipo.as_deref().map(en_llano::clase_de_ayudante).filter(|tipo| !tipo.is_empty());
        let tocados = agente.tocados();
        let datos: Vec<String> = [
            tipo.map(str::to_string),
            self.modelo_de(agente, cx),
            Some(duracion(agente.lleva().as_secs())),
            (ancha && agente.gastado > 0).then(|| format!("{} fichas", con_puntos(agente.gastado))),
            match tocados.as_slice() {
                _ if !ancha => None,
                [] => None,
                [uno] => Some(format!("Ha cambiado {uno}")),
                varios => Some(format!("Ha cambiado {} archivos", varios.len())),
            },
        ]
        .into_iter()
        .flatten()
        .collect();
        let para = agente.para.clone().filter(|_| agente.en_marcha());
        Some(
            div()
                .flex_none()
                .px_4()
                .border_b_1()
                .border_color(t.hebra())
                .child(
                    div()
                        .h_flex()
                        .w_full()
                        .max_w(ANCHO)
                        .mx_auto()
                        .gap_2()
                        .h(px(44.))
                        .text_sm()
                        .child(
                            Button::new("vuelve-al-chat")
                                .ghost()
                                .small()
                                .icon(Icon::new(IconName::ArrowLeft))
                                .when(!justa, |boton| boton.label(self.hoja().vuelve()))
                                .tooltip(format!("{} (Esc)", self.hoja().vuelve()))
                                .accessibility_label(self.hoja().vuelve())
                                .ml(px(-8.))
                                .on_click(cx.listener(|este, _, window, cx| este.vuelve_a_la_hoja(window, cx))),
                        )
                        .child(glifo(estado, estado.color(&t), cx))
                        .child(
                            div()
                                .map(|tarea| if justa { tarea.flex_1() } else { tarea.flex_initial().max_w(relative(0.5)) })
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(agente.tarea.clone()),
                        )
                        .when(!justa, |fila| {
                            fila.child(div().flex_1().min_w_0().truncate().text_color(t.lana_tenue()).child(datos.join(" · ")))
                        })
                        .children(self.los_de_al_lado(cx))
                        .children(para.map(|para| {
                            Button::new("para-al-que-se-mira")
                                .outline()
                                .xsmall()
                                .label("Parar")
                                .on_click(cx.listener(move |este, _, _, cx| este.para_a(para.clone(), cx)))
                        })),
                )
                .into_any_element(),
        )
    }
}
