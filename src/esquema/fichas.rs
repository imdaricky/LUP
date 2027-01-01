// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo se ve cada pieza del esquema: quien manda, el marco de una categoría y la ficha de cada agente.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::plano::{Banda, Caja, LADO, LOGO, Que, TITULO};
use super::{AvisoEsquema, Esquema};
use crate::conversacion::{Retrato, Suyo};
use crate::hilo::{Estado, glifo};
use crate::idioma::t;
use crate::piezas::{Pulsable as _, de_azul, duracion};
use crate::tema::{ConTintes as _, Tintes};

fn en_su_sitio(caja: Caja) -> Div {
    div().absolute().left(px(caja.x)).top(px(caja.y)).w(px(caja.ancho)).h(px(caja.alto))
}

/// El fondo de un marco y el de las fichas que lleva dentro: en los dos temas, las fichas quedan por encima.
fn fondos(t: &Tintes) -> (Hsla, Hsla) {
    if t.oscuro { (t.hondo(), t.realce()) } else { (t.realce(), t.pano()) }
}

impl Esquema {
    /// Quien encarga el trabajo, siempre a la vista: con qué va, cuánto piensa y en qué anda.
    pub(super) fn quien_manda(&self, retrato: &Retrato, ancho: f32, letra: f32, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let manda = &retrato.manda;
        let se_mira = retrato.se_mira.is_none();
        let color = manda.estado.color(&t);
        // A quien le toca contestar es a la persona: por aquí se llega de un toque.
        let te_pide = retrato.suyos.iter().find(|suyo| suyo.te_espera()).map(|suyo| (Some(suyo.id.clone()), suyo.tarea.clone()));
        let te_pide = if manda.estado == Estado::Espera { Some((None, String::new())) } else { te_pide };
        let hace = match &te_pide {
            Some((Some(_), tarea)) => t!("Te pide permiso: {tarea}"),
            _ => manda.hace.clone(),
        };
        let color = if te_pide.is_some() { t.azul_letra() } else { color };
        let estado = if te_pide.is_some() { Estado::Espera } else { manda.estado };
        let llama = te_pide.is_some();
        // Si no cabe todo junto a «Contestar», se queda el modelo.
        let cabe = !llama || ancho > 26. * letra;
        let empresa = manda.casa.nombre().filter(|nombre| cabe && !manda.modelo.contains(nombre));
        div()
            .absolute()
            .size_full()
            .flex()
            .items_start()
            .gap_3()
            .pt(px(LADO * letra))
            .px(px(LADO * letra))
            .child(
                div()
                    .id("quien-manda")
                    .pulsable(t!("Ver lo hablado con quien manda"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(LOGO * letra))
                    .rounded(crate::tema::esquina(10.))
                    .border_1()
                    .border_color(if se_mira { t.lana_media() } else { t.hebra_fuerte() })
                    .bg(fondos(&t).1)
                    .cursor_pointer()
                    .hover(|caja| caja.bg(t.pulsado()))
                    .child(manda.casa.logo(LOGO * letra * 0.56, t.lana()))
                    .on_click(cx.listener(|este, _, _, cx| {
                        este.elige(None, cx);
                        if este.aqui {
                            este.entra(cx);
                        }
                    })),
            )
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .line_height(rems(1.4))
                            .child(div().min_w_0().truncate().text_lg().font_weight(FontWeight::SEMIBOLD).child(manda.modelo.clone()))
                            .children(manda.nivel.filter(|_| cabe).map(|nivel| {
                                div()
                                    .flex_none()
                                    .px_1p5()
                                    .rounded(crate::tema::esquina(5.))
                                    .border_1()
                                    .border_color(t.hebra_fuerte())
                                    .text_xs()
                                    .text_color(t.lana_media())
                                    .child(nivel)
                            }))
                            .children(empresa.map(|nombre| div().min_w_0().truncate().text_sm().text_color(t.lana_tenue()).child(nombre))),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .mt(px(1.))
                            .text_sm()
                            .child(glifo(estado, color, cx))
                            .child(div().min_w_0().truncate().text_color(if te_pide.is_some() { color } else { t.lana_media() }).child(hace)),
                    ),
            )
            // En el sitio del chat, el permiso está debajo y lo que dice la barra también.
            .when(self.aqui, |fila| {
                let ancha = ancho > 34. * letra;
                let boton = Button::new("al-lado").ghost().small().icon(Icon::new(IconName::Columns2).text_color(t.lana_tenue()));
                fila.child(
                    boton
                        .when(ancha, |boton| boton.label(t!("Verlo al lado")).text_color(t.lana_media()))
                        .tooltip(t!("Ver el esquema al lado del chat"))
                        .accessibility_label(t!("Ver el esquema al lado del chat"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoEsquema::AlLado))),
                )
            })
            .children(te_pide.filter(|_| !self.aqui).map(|(id, _)| {
                de_azul(Button::new("a-contestar")).small().label(t!("Contestar")).on_click(cx.listener(move |este, _, _, cx| {
                    este.elige(id.as_deref(), cx);
                    cx.emit(AvisoEsquema::AlChat);
                }))
            }))
            .children(retrato.dicho.clone().filter(|_| retrato.suyos.len() > 1 && !llama && !self.aqui && ancho > 38. * letra).map(|dicho| {
                div().flex_none().max_w(relative(0.55)).truncate().text_xs().line_height(rems(1.4)).text_color(t.lana_tenue()).child(dicho)
            }))
            .into_any_element()
    }

    /// Lo que rodea a los de una misma categoría. A los sueltos no los rodea nada.
    pub(super) fn marco(&self, n: usize, banda: &Banda, retrato: &Retrato, cx: &App) -> AnyElement {
        let t = cx.t();
        let nombre = match banda.que {
            Que::Suelto => return Empty.into_any_element(),
            Que::De(clase) => clase.nombre(),
            Que::LoDemas => t!("Lo demás"),
            Que::DeFondo => t!("De fondo"),
        };
        let todos = banda.quienes.len();
        let siguen = banda.quienes.iter().filter(|quien| retrato.suyos[**quien].sigue()).count();
        let cuantos = match todos - siguen {
            0 => todos.to_string(),
            acabados if acabados == todos => todos.to_string(),
            acabados => t!("{acabados} de {todos} acabados"),
        };
        en_su_sitio(self.plano.marcos[n])
            .rounded(crate::tema::esquina(12.))
            .border_1()
            .border_color(t.hebra())
            .bg(fondos(&t).0)
            .child(
                div()
                    .h_flex()
                    .h(rems(TITULO))
                    .px_3()
                    .gap_2()
                    .text_sm()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if siguen > 0 { t.lana() } else { t.lana_media() })
                            .child(nombre),
                    )
                    .when(todos > 1, |fila| fila.child(div().flex_none().text_xs().text_color(t.lana_tenue()).child(cuantos))),
            )
            .into_any_element()
    }

    /// Un agente: qué se le ha pedido, que no cambia, y debajo en qué anda ahora.
    pub(super) fn ficha(&self, ix: usize, suyo: &Suyo, suelta: bool, se_mira: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let elegida = se_mira == Some(suyo.id.as_str());
        let (sigue, te_espera) = (suyo.sigue(), suyo.te_espera());
        let color = match suyo.estado {
            Estado::Lista => t.lana_tenue(),
            otro => otro.color(&t),
        };
        let suelta = suelta && !self.plano.estrecho;
        let una_linea = suelta || self.plano.apretado;
        let id = suyo.id.clone();
        let tarea = div()
            .flex_none()
            .min_w_0()
            .font_weight(FontWeight::MEDIUM)
            .line_height(rems(1.2))
            .text_color(if sigue || elegida { t.lana() } else { t.lana_media() })
            .map(|tarea| if suelta { tarea.text_base() } else { tarea.text_size(rems(0.92)) })
            .map(|tarea| if una_linea { tarea.truncate() } else { tarea.text_ellipsis().line_clamp(2) })
            .child(suyo.tarea.clone());
        let ahora = div()
            .h_flex()
            .flex_1()
            .min_w_0()
            .gap_1p5()
            .child(glifo(suyo.estado, color, cx))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(if te_espera || suyo.estado == Estado::Fallo { color } else { t.lana_tenue() })
                    .child(suyo.ahora.clone()),
            );
        let tiempo = div().flex_none().text_color(t.lana_tenue()).child(duracion(suyo.lleva.as_secs()));
        let modelo = suyo.modelo.as_ref().map(|(casa, modelo)| {
            div()
                .h_flex()
                .min_w_0()
                .gap_1()
                .text_color(t.lana_tenue())
                .child(casa.logo(11., t.lana_tenue()))
                .child(div().min_w_0().truncate().child(modelo.clone()))
        });
        let borde = match (te_espera, elegida) {
            (true, _) => t.azul(),
            (_, true) => t.lana_media(),
            _ if sigue => t.hebra_fuerte(),
            _ => t.hebra(),
        };
        let (_, fondo) = fondos(&t);
        en_su_sitio(self.plano.fichas[ix])
            .id(SharedString::from(format!("ficha-{id}")))
            .v_flex()
            .justify_between()
            .rounded(crate::tema::esquina(9.))
            .border_1()
            .border_color(borde)
            .bg(if elegida { t.pulsado() } else { fondo })
            .px_3()
            .py(rems(if self.plano.apretado { 0.45 } else { 0.55 }))
            .overflow_hidden()
            .text_xs()
            // Con muchos, la tarea se recorta: entera, al pasar por encima.
            .when(self.plano.apretado, |ficha| {
                let tarea = suyo.tarea.clone();
                ficha.tooltip(move |window, cx| Tooltip::new(tarea.clone()).build(window, cx))
            })
            .when(suyo.se_ve, |ficha| {
                ficha
                    .pulsable(format!("{}: {}", suyo.tarea, suyo.ahora))
                    .cursor_pointer()
                    .when(!elegida, |ficha| ficha.hover(|ficha| ficha.bg(t.roce())))
                    .on_click(cx.listener(move |este, clic: &ClickEvent, _, cx| {
                        este.elige(Some(&id), cx);
                        if este.aqui || clic.click_count() > 1 {
                            este.entra(cx);
                        }
                    }))
            })
            .child(tarea)
            .map(|ficha| {
                if una_linea {
                    // Con muchos, el modelo se dice al mirarlo por dentro: aquí no cabe sin apretar lo que importa.
                    ficha.child(div().h_flex().gap_3().child(ahora).children(modelo.filter(|_| suelta)).child(tiempo))
                } else {
                    ficha.child(
                        div()
                            .v_flex()
                            .gap(rems(0.2))
                            .child(ahora)
                            .child(div().h_flex().gap_2().child(div().flex_1().min_w_0().children(modelo)).child(tiempo)),
                    )
                }
            })
            .into_any_element()
    }

    /// Aún no ha encargado nada: se dice qué saldrá aquí.
    pub(super) fn sin_nadie(&self, cx: &App) -> Div {
        let t = cx.t();
        div()
            .v_flex()
            .px(rems(LADO))
            .pt_4()
            .gap_1()
            .text_sm()
            .child(t!("Ahora trabaja sin ayuda."))
            .child(div().text_color(t.lana_tenue()).child(t!("Cuando reparta el trabajo entre varios agentes, saldrán aquí.")))
    }
}
