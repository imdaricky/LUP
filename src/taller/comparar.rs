// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las copias de un encargo, juntas: qué ha hecho cada IA y con cuál se queda la persona. Va encima de la mesa, como
//! la pantalla del principio: debajo sigue todo como estaba.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Disableable as _, Icon, Selectable as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::copias::{Dicho, EnMarcha, no_se_lee};
use super::{Anterior, Hueco, Siguiente, Taller, VeCambios, enumera};
use crate::cambios::{AvisoCambios, Cambios, archivos};
use crate::copias::{Copia, Copias};
use crate::hilo::{Estado, glifo};
use crate::idioma::t;
use crate::piezas::{cuantas, nombre_de};
use crate::tema::ConTintes as _;

pub(super) struct Comparar {
    encargo: u64,
    /// Lo que ha cambiado en cada una, en el orden en que se empezaron.
    columnas: Vec<(PathBuf, Entity<Cambios>)>,
    /// Si no caben todas se ve solo una: esta.
    mira: usize,
    dicho: HashMap<PathBuf, Dicho>,
    foco: FocusHandle,
}

/// Con menos ancho no se lee bien un cambio.
const COLUMNA: f32 = 370.;

impl Taller {
    /// Enseña las copias que empezaron a la vez, con esa delante.
    pub(super) fn compara(
        &mut self,
        encargo: u64,
        delante: Option<&Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let copias = Copias::del_encargo(encargo, cx);
        if copias.is_empty() {
            return;
        }
        let estaba = self.comparando.take().filter(|comparar| comparar.encargo == encargo);
        let mut comparar = estaba.unwrap_or_else(|| Comparar {
            encargo,
            columnas: copias.into_iter().map(|copia| self.columna_de(copia, window, cx)).collect(),
            mira: 0,
            dicho: HashMap::new(),
            foco: cx.focus_handle(),
        });
        if let Some(cual) = comparar.columnas.iter().position(|(raiz, _)| Some(raiz.as_path()) == delante) {
            comparar.mira = cual;
        }
        self.comparando = Some(comparar);
        self.paleta = None;
        self.mesa.tapa(|_| false);
        self.repasa_lo_comparado(cx);
        self.vuelve(window, cx);
    }

    fn columna_de(&self, copia: Copia, window: &mut Window, cx: &mut Context<Self>) -> (PathBuf, Entity<Cambios>) {
        let (raiz, carpeta) = (copia.raiz.clone(), copia.carpeta());
        let cambios = cx.new(|cx| Cambios::de_una_copia(copia, window, cx));
        // Encima van sus cuentas.
        cx.observe(&cambios, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&cambios, window, move |este, _, aviso, window, cx| match aviso {
            AvisoCambios::Archivo(ruta) => {
                este.mira_proyecto(carpeta.clone(), window, cx);
                este.abre_archivo(ruta.clone(), None, window, cx);
            }
            AvisoCambios::Abierto(ruta, abierto) => {
                let columnas = este.comparando.iter().flat_map(|comparar| &comparar.columnas);
                for otra in columnas.map(|(_, cambios)| cambios.clone()).collect::<Vec<_>>() {
                    otra.update(cx, |otra, cx| otra.deja(ruta, *abierto, cx));
                }
            }
            // En una copia solo se mira.
            AvisoCambios::Guardado | AvisoCambios::QueChats | AvisoCambios::Manda { .. } | AvisoCambios::Arregla(_) => {}
        })
        .detach();
        (raiz, cambios)
    }

    pub(super) fn repasa_lo_comparado(&self, cx: &mut Context<Self>) {
        let a_la_vista = self.comparando.iter().filter(|_| self.mesa.tapada());
        for (_, cambios) in a_la_vista.flat_map(|comparar| &comparar.columnas) {
            cambios.update(cx, |cambios, cx| cambios.repasa(cx));
        }
    }

    /// El teclado de lo que hay encima de la mesa, si hay algo.
    pub(super) fn foco_de_encima(&self, cx: &App) -> Option<FocusHandle> {
        if let Some((visor, _)) = &self.visor {
            return Some(visor.focus_handle(cx));
        }
        if let Some((panel, _)) = &self.letra {
            return Some(panel.focus_handle(cx));
        }
        if !self.mesa.tapada() {
            return None;
        }
        let comparar = self.comparando.as_ref().map(|comparar| comparar.foco.clone());
        comparar.or_else(|| self.lanzador.as_ref().map(|lanzador| lanzador.focus_handle(cx)))
    }

    /// Se queda escrito debajo de su botón. Si eso no está a la vista, se cuenta además donde sí se ve.
    pub(super) fn dice_de(&mut self, copia: &Copia, dicho: Dicho, window: &mut Window, cx: &mut Context<Self>) {
        if !self.se_ve_su_columna(copia, window, cx) {
            let archivos = dicho.archivos.iter().take(6).cloned();
            let y_mas = dicho.archivos.len().checked_sub(7).map(|mas| t!("y {} más", mas + 1));
            let texto = [dicho.texto.clone()].into_iter().chain(archivos).chain(y_mas).collect::<Vec<_>>().join("\n");
            let aviso = if dicho.ha_fallado { Notification::error(texto) } else { Notification::info(texto) };
            self.avisa(aviso.title(t!("La copia de {}", copia.de)).autohide(false), cx);
        }
        if let Some(comparar) = &mut self.comparando {
            comparar.dicho.insert(copia.raiz.clone(), dicho);
        }
        cx.notify();
    }

    fn se_ve_su_columna(&self, copia: &Copia, window: &Window, cx: &App) -> bool {
        let Some(comparar) = self.comparando.as_ref().filter(|_| self.mesa.tapada()) else { return false };
        let suya = comparar.columnas.iter().position(|(raiz, _)| *raiz == copia.raiz);
        suya.is_some_and(|ix| ix == comparar.mira || self.caben(comparar, window, cx))
    }

    /// Si no, hay que verlas de una en una.
    fn caben(&self, comparar: &Comparar, window: &Window, cx: &App) -> bool {
        let lateral = if self.memoria.lateral { self.ancho_del_lateral(cx) } else { 0. };
        (f32::from(window.viewport_size().width) - lateral) / comparar.columnas.len() as f32 >= COLUMNA
    }

    pub(super) fn olvida_lo_dicho(&mut self, raiz: &Path) {
        if let Some(comparar) = &mut self.comparando {
            comparar.dicho.remove(raiz);
        }
    }

    /// Esas ya no están. Si no queda ninguna, se vuelve a los chats.
    pub(super) fn deja_de_comparar(&mut self, quitadas: &[Copia], window: &mut Window, cx: &mut Context<Self>) {
        let Some(comparar) = &mut self.comparando else { return };
        comparar.columnas.retain(|(raiz, _)| !quitadas.iter().any(|copia| copia.raiz == *raiz));
        comparar.mira = comparar.mira.min(comparar.columnas.len().saturating_sub(1));
        if comparar.columnas.is_empty() {
            self.comparando = None;
            if self.mesa.tapada() {
                self.deja_el_principio(window, cx);
            }
        }
    }

    fn pasa_a_la(&mut self, cual: usize, cx: &mut Context<Self>) {
        if let Some(comparar) = self.comparando.as_mut().filter(|comparar| cual < comparar.columnas.len()) {
            comparar.mira = cual;
            cx.notify();
        }
    }

    // -----------------------------------------------------------------------------------------
    // Cómo se ve

    pub(super) fn pinta_lo_comparado(
        &self,
        comparar: &Comparar,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.t();
        let copias = Copias::del_encargo(comparar.encargo, cx);
        let columnas: Vec<(&Copia, &Entity<Cambios>)> = comparar
            .columnas
            .iter()
            .filter_map(|(raiz, cambios)| Some((copias.iter().find(|copia| copia.raiz == *raiz)?, cambios)))
            .collect();
        let caben = self.caben(comparar, window, cx);
        let pestanas = (!caben).then(|| {
            let cada_una = columnas.iter().enumerate().map(|(ix, (copia, cambios))| {
                let (estado, _) = self.como_va(copia, cx);
                let puesta = ix == comparar.mira;
                let color = if puesta { t.lana() } else { t.lana_media() };
                Button::new(("pestana", ix))
                    .ghost()
                    .small()
                    .selected(puesta)
                    .accessibility_label(t!("La copia de {}", copia.de))
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .child(glifo(estado, estado.color(&t), cx))
                            .child(div().text_color(color).child(copia.de.clone()))
                            .children(cambios.read(cx).resumen().map(|(_, lineas)| cuantas(lineas, cx))),
                    )
                    .on_click(cx.listener(move |este, _, _, cx| este.pasa_a_la(ix, cx)))
            });
            div().h_flex().flex_none().gap_1().px_3().pb_2().children(cada_una)
        });
        let vistas: Vec<AnyElement> = columnas
            .iter()
            .enumerate()
            .filter(|(ix, _)| caben || *ix == comparar.mira)
            .map(|(ix, (copia, cambios))| {
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(caben && ix > 0, |columna| columna.border_l_1().border_color(t.hebra()))
                    .child(self.una_copia(ix, copia, cambios, &copias, cx))
                    .into_any_element()
            })
            .collect();
        div()
            .v_flex()
            .size_full()
            .bg(t.fondo(0.84))
            .key_context("Comparar")
            .track_focus(&comparar.foco)
            .on_action(cx.listener(|este, _: &Siguiente, _, cx| este.pasa_a_la_de_al_lado(1, cx)))
            .on_action(cx.listener(|este, _: &Anterior, _, cx| este.pasa_a_la_de_al_lado(-1, cx)))
            .on_action(cx.listener(|este, Hueco(cual): &Hueco, _, cx| este.pasa_a_la(*cual, cx)))
            .child(self.cabeza_de_comparar(comparar.encargo, &copias, cx))
            .children(pestanas)
            .child(div().flex().flex_1().min_h_0().w_full().border_t_1().border_color(t.hebra()).children(vistas))
            .into_any_element()
    }

    fn pasa_a_la_de_al_lado(&mut self, paso: isize, cx: &mut Context<Self>) {
        if let Some(comparar) = &self.comparando {
            let cual = (comparar.mira as isize + paso).rem_euclid(comparar.columnas.len().max(1) as isize);
            self.pasa_a_la(cual as usize, cx);
        }
    }

    fn cabeza_de_comparar(&self, encargo: u64, copias: &[Copia], cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let de_que = copias.first().map(|copia| (copia.titulo.clone(), nombre_de(&copia.proyecto)));
        let (titulo, donde) = de_que.unwrap_or_default();
        let cuales = match copias {
            [una] => t!("La copia de {} de «{donde}»", una.de),
            varias => t!("{} copias de «{donde}»", varias.len()),
        };
        let titulo = if titulo.is_empty() { cuales.clone() } else { titulo };
        let cuales = Some(cuales).filter(|cuales| *cuales != titulo);
        div()
            .h_flex()
            .flex_none()
            .gap_3()
            .h(px(48.))
            .px_2()
            .child(
                Button::new("a-los-chats")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::ArrowLeft))
                    .accessibility_label(t!("Volver a los chats"))
                    .child(
                        div()
                            .h_flex()
                            .gap_3()
                            .text_color(t.lana_media())
                            .child(t!("Volver a los chats"))
                            .child(div().text_xs().text_color(t.lana_tenue()).child("Esc")),
                    )
                    .on_click(cx.listener(|este, _, window, cx| este.deja_el_principio(window, cx))),
            )
            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(titulo))
            .children(cuales.map(|cuales| div().flex_none().text_sm().text_color(t.lana_tenue()).child(cuales)))
            .child(div().flex_1())
            .child(
                Button::new("quita-copias")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Trash))
                    .label(match (&self.moviendo, copias.len()) {
                        (Some(EnMarcha { mueve: None, .. }), _) => t!("Quitando"),
                        (_, 1) => t!("Quitar la copia"),
                        _ => t!("Quitar las copias"),
                    })
                    .tooltip(t!("Antes de quitar nada te dice qué se pierde"))
                    .disabled(self.moviendo.is_some())
                    .on_click(cx.listener(move |este, _, window, cx| {
                        este.pregunta_por_las_copias(encargo, window, cx);
                    })),
            )
    }

    /// Una sola palabra para la copia, con lo que hagan todos sus hilos.
    fn como_va(&self, copia: &Copia, cx: &App) -> (Estado, &'static str) {
        let suyos = self.hilos_de(copia);
        let que_hablan = suyos.iter().filter(|hilo| hilo.ia.conversa());
        let estados: Vec<Estado> = que_hablan.map(|hilo| self.estado(hilo.id, cx)).collect();
        for prisa in [Estado::Espera, Estado::Trabaja, Estado::Fallo] {
            if estados.contains(&prisa) {
                return (prisa, prisa.palabra());
            }
        }
        if suyos.is_empty() {
            return (Estado::Duerme, t!("Su chat ya no está"));
        }
        let ha_hablado = suyos.iter().any(|hilo| hilo.sesion.is_some() || !hilo.titulo.is_empty());
        if ha_hablado { (Estado::Lista, t!("Ha terminado")) } else { (Estado::Quieta, t!("Sin empezar")) }
    }

    fn una_copia(
        &self,
        ix: usize,
        copia: &Copia,
        cambios: &Entity<Cambios>,
        todas: &[Copia],
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = cx.t();
        let (estado, palabra) = self.como_va(copia, cx);
        let resumen = cambios.read(cx).resumen();
        let chat = self.hilos_de(copia).iter().find(|hilo| hilo.ia.conversa()).map(|hilo| hilo.id);
        let cuenta = match resumen {
            None => div().when(cambios.read(cx).mirando(), |cuenta| cuenta.child(t!("Mirando qué ha cambiado"))),
            Some((0, _)) => div().child(t!("No ha cambiado nada")),
            Some((cuantos, lineas)) => div().h_flex().gap_2().child(archivos(cuantos)).child(cuantas(lineas, cx)),
        };
        let dicho = self.comparando.as_ref().and_then(|comparar| comparar.dicho.get(&copia.raiz));
        let ha_cambiado = resumen.is_some_and(|(cuantos, _)| cuantos > 0);
        // Si ya se ha llevado, se dice junto a lo demás que se quedó.
        let ya_dicho = copia.llevada.as_ref().is_some_and(|llevada| !llevada.sin_leer.is_empty());
        let sin_leer = Some(cambios.read(cx).sin_leer()).filter(|unos| !unos.is_empty() && !ya_dicho);
        div()
            .v_flex()
            .size_full()
            .child(
                div()
                    .v_flex()
                    .flex_none()
                    .gap_2()
                    .px_4()
                    .pt_3()
                    .pb_3()
                    .border_b_1()
                    .border_color(t.hebra())
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .child(glifo(estado, estado.color(&t), cx))
                            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(copia.de.clone()))
                            .child(div().flex_none().text_sm().text_color(estado.color(&t)).child(palabra))
                            .child(div().flex_1())
                            .children(chat.map(|id| {
                                Button::new(("su-chat", ix)).ghost().xsmall().label(t!("Ver el chat")).on_click(
                                    cx.listener(move |este, _, window, cx| este.abre_hilo(id, false, window, cx)),
                                )
                            })),
                    )
                    .child(cuenta.min_h(px(20.)).text_sm().text_color(t.lana_media()))
                    .children(sin_leer.map(|unos| {
                        let dicho = no_se_lee(unos, t!("si ha cambiado, aquí no sale y no se lleva"));
                        div().text_sm().text_color(t.lana_media()).child(dicho)
                    }))
                    .child(self.que_hacer_con_ella(ix, copia, todas, ha_cambiado, cx))
                    .children(dicho.map(|dicho| {
                        div()
                            .v_flex()
                            .gap_1()
                            .text_sm()
                            .text_color(t.lana_media())
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(div().pt(px(2.)).child(Icon::new(IconName::Info).small()))
                                    .child(div().min_w_0().child(dicho.texto.clone())),
                            )
                            .children(dicho.archivos.iter().take(6).map(|ruta| {
                                div().pl(px(20.)).truncate().text_color(t.lana()).child(ruta.clone())
                            }))
                            .when(dicho.archivos.len() > 6, |caja| {
                                caja.child(div().pl(px(20.)).child(t!("y {} más", dicho.archivos.len() - 6)))
                            })
                    })),
            )
            .child(div().flex_1().min_h_0().child(cambios.clone()))
    }

    fn que_hacer_con_ella(
        &self,
        ix: usize,
        copia: &Copia,
        todas: &[Copia],
        ha_cambiado: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.t();
        let donde = nombre_de(&copia.proyecto);
        let fila = div().h_flex().flex_wrap().gap_2();
        let en_ello = self.moviendo.as_ref().is_some_and(|algo| algo.mueve.as_ref() == Some(&copia.raiz));
        let ocupada = self.hilos_de(copia).iter().any(|hilo| self.ocupado(hilo.id, cx));
        let parado = self.moviendo.is_some() || ocupada;
        let este = cx.entity();
        let pulsa = |los_quita: bool| {
            let (este, copia) = (este.clone(), copia.clone());
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                este.update(cx, |este, cx| match los_quita {
                    true => este.mueve_los_cambios(copia.clone(), true, window, cx),
                    false => este.junta_si_nadie_mas(copia.clone(), window, cx),
                });
            }
        };
        if let Some(llevada) = &copia.llevada {
            let proyecto = copia.proyecto.clone();
            let se_quedan = (!llevada.sin.is_empty()).then(|| {
                let queda = if llevada.sin.len() == 1 { t!("se queda") } else { t!("se quedan") };
                div().w_full().text_xs().text_color(t.lana_tenue()).child(t!(
                    "{} {queda} en la copia: git no sigue eso.",
                    enumera(&llevada.sin)
                ))
            });
            let sin_leer = (!llevada.sin_leer.is_empty()).then(|| {
                let dicho = no_se_lee(&llevada.sin_leer, t!("lo que tenga se queda en la copia"));
                div().w_full().text_xs().text_color(t.lana_tenue()).child(dicho)
            });
            let dicho = match todas.len() {
                1 => t!("Te has quedado con sus cambios: están en «{donde}»."),
                _ => t!("Te has quedado con esta: está en «{donde}»."),
            };
            return fila
                .child(
                    div()
                        .h_flex()
                        .w_full()
                        .gap_2()
                        .text_sm()
                        .child(Icon::new(IconName::Check).small())
                        .child(div().min_w_0().child(dicho)),
                )
                .children(se_quedan)
                .children(sin_leer)
                .child(Button::new(("ve", ix)).small().outline().label(t!("Verlo en tu carpeta")).on_click(cx.listener(
                    move |este, _, window, cx| {
                        este.pasa_a_proyecto(proyecto.clone(), window, cx);
                        este.al_ver_cambios(&VeCambios, window, cx);
                    },
                )))
                .child(
                    Button::new(("deshaz", ix))
                        .small()
                        .ghost()
                        .label(if en_ello { t!("Deshaciéndolo") } else { t!("Deshacerlo") })
                        .tooltip(t!("Saca sus cambios de tu carpeta. En la copia siguen. Lo que se hizo después se queda."))
                        .disabled(parado)
                        .on_click(pulsa(true)),
                )
                .into_any_element();
        }
        let hay_otra = todas.iter().find(|otra| otra.llevada.is_some());
        let explica = match hay_otra {
            _ if ocupada => t!("Cuando acabe").to_string(),
            Some(otra) => {
                t!("Quita de «{donde}» lo de {} y pone lo suyo. Lo que se hizo después se queda.", otra.de)
            }
            None => t!("Lleva sus cambios a «{donde}», sin guardarlos en git. Se puede deshacer."),
        };
        let nombre = match hay_otra {
            _ if en_ello => t!("Llevando sus cambios"),
            Some(_) => t!("Cambiarla por esta"),
            None if todas.len() == 1 => t!("Quedarme con sus cambios"),
            None => t!("Quedarme con esta"),
        };
        let boton = Button::new(("me-quedo", ix)).small().label(nombre).tooltip(explica);
        let boton = if hay_otra.is_some() { boton.outline() } else { boton.primary() };
        fila.child(boton.disabled(parado || !ha_cambiado).on_click(pulsa(false))).into_any_element()
    }

    fn ancho_del_lateral(&self, cx: &App) -> f32 {
        self.cuerpo.read(cx).sizes().first().map_or(270., |ancho| f32::from(*ancho))
    }
}
