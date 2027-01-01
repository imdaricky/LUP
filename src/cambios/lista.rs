// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo se ve cada fila de la lista: el archivo, sus trozos y sus líneas.

use std::ops::RangeInclusive;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::filas::{self, Fila};
use super::{AvisoCambios, Cambios, Hoja, Mira};
use crate::idioma::t;
use crate::marcar::{Resalte, Zona, funde};
use crate::motor::herramienta::Signo;
use crate::piezas::{Pulsable as _, boton, cuantas};
use crate::repo::{Estado, Preparado, Tocado};
use crate::tema::{ConTintes as _, FIJA, Tintes, alto_de_codigo, letra_de_codigo};

/// La carpeta y el nombre de una ruta. La de una carpeta con su propio git llega acabada en «/».
fn partida(ruta: &str) -> (Option<&str>, &str) {
    match ruta.trim_end_matches('/').rsplit_once('/') {
        Some((carpeta, nombre)) => (Some(carpeta), nombre),
        None => (None, ruta.trim_end_matches('/')),
    }
}

/// Lo que ocupa el número de una línea.
const NUMEROS: Pixels = px(46.);

impl Cambios {
    /// Las piezas de lo que se marca: la cero es lo de encima de la lista, y cada archivo tiene dos.
    fn pieza_de(archivo: usize) -> usize {
        archivo * 2 + 1
    }

    /// Todos los textos de unas piezas, se vean o no, en el mismo orden en que se dibujan.
    pub(super) fn dice_sus_textos(&self, piezas: RangeInclusive<usize>, cx: &mut Context<Self>) {
        if piezas.contains(&0) {
            drop(self.encima(cx));
        }
        if piezas.contains(&1) {
            drop(self.vacio(cx));
        }
        for (archivo, tocado) in self.tocados.iter().enumerate() {
            if piezas.contains(&Self::pieza_de(archivo)) {
                self.marcado.pieza(Self::pieza_de(archivo));
                self.marcado.trozo(tocado.ruta.trim_end_matches('/').to_string());
                tocado.antes_en_corto().into_iter().for_each(|antes| drop(self.marcado.trozo(t!("antes {antes}"))));
            }
            let pieza = Self::pieza_de(archivo) + 1;
            if let Some(parche) = self.parches.get(&tocado.ruta).filter(|_| self.abiertos.contains(&tocado.ruta))
                && piezas.contains(&pieza)
            {
                self.marcado.pieza(pieza);
                self.marcado.trozo(parche.sin_lineas.clone().map_or(parche.texto.clone(), SharedString::from));
            }
        }
        if piezas.contains(&super::pie::PIEZA) {
            drop(self.lo_dicho(cx));
        }
    }

    pub(super) fn la_lista(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let filas = list(self.lista.clone(), cx.processor(|este, ix, window, cx| este.fila(ix, window, cx)));
        let zona = self.marcado.zona(Zona::Lista).size_full().child(filas.size_full());
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(self.marcado.con_menu(zona))
            .children(self.el_de_arriba(cx))
            .vertical_scrollbar(&self.lista)
    }

    /// El nombre del archivo que se está leyendo, cuando el suyo ya ha pasado de largo.
    fn el_de_arriba(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = cx.t();
        let arriba = self.lista.logical_scroll_top();
        let suyo = filas::su_archivo(&self.filas, arriba.item_ix)?;
        let ha_pasado = !matches!(self.filas[arriba.item_ix.min(self.filas.len() - 1)], Fila::Archivo(_) | Fila::Fin(_));
        let ruta = self.tocados.get(suyo)?.ruta.clone();
        if !ha_pasado || !self.abiertos.contains(&ruta) {
            return None;
        }
        let (carpeta, nombre) = partida(&ruta);
        Some(
            div()
                .id("el-de-arriba")
                .pulsable(t!("Volver al principio de {ruta}"))
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(30.))
                .h_flex()
                .gap_2()
                .px_4()
                .bg(t.pano())
                .border_b_1()
                .border_color(t.hebra())
                .cursor_pointer()
                .text_sm()
                .child(div().flex_none().max_w(relative(0.7)).truncate().child(nombre.to_string()))
                .child(div().min_w_0().truncate().text_color(t.lana_tenue()).children(carpeta.map(String::from)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |este, _, _, cx| {
                    let fila = este.filas.iter().position(|fila| *fila == Fila::Archivo(suyo)).unwrap_or_default();
                    este.lista.scroll_to(ListOffset { item_ix: fila, offset_in_item: px(0.) });
                    cx.notify();
                })),
        )
    }

    fn fila(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        match self.filas.get(ix) {
            None => div().into_any_element(),
            Some(Fila::Grupo(letrero)) => {
                div().px_4().pt_4().pb_1().text_xs().text_color(t.lana_tenue()).child(*letrero).into_any_element()
            }
            Some(Fila::Archivo(archivo)) => self.el_archivo(*archivo, cx).into_any_element(),
            Some(Fila::Dicho(archivo, dicho)) => {
                self.marcado.pieza(Self::pieza_de(*archivo) + 1);
                let dicho = self.marcado.llano(dicho.clone(), cx);
                let caja = div().min_h(px(34.)).px_3().py_2().rounded(crate::tema::esquina(8.)).bg(t.hondo());
                sangra(caja.text_sm().text_color(t.lana_tenue()).child(dicho))
            }
            Some(Fila::Trozo(archivo, trozo)) => sangra(self.el_trozo(*archivo, *trozo, cx)),
            Some(Fila::Linea(archivo, trozo, linea)) => {
                let (archivo, trozo, linea) = (*archivo, *trozo, *linea);
                sangra(self.la_linea(ix, archivo, trozo, linea, cx))
            }
            Some(Fila::Comentario(numero)) => sangra(self.el_comentario(*numero, cx)),
            Some(Fila::Escribe) => sangra(self.el_cuadro(cx)),
            Some(Fila::Fin(_)) => div().h(px(12.)).into_any_element(),
        }
    }

    // -----------------------------------------------------------------------------------------
    // El archivo

    fn la_casilla(&self, tocado: &Tocado, cx: &mut Context<Self>) -> Option<Checkbox> {
        let ruta = tocado.ruta.clone();
        let a_medias = self.a_medias(tocado);
        self.se_guarda().then(|| {
            Checkbox::new(SharedString::from(format!("elige-{ruta}")))
                .accessibility_label(t!("Guardar {ruta}"))
                .checked(self.elegido(tocado))
                .indeterminate(a_medias)
                .when_some(tocado.pega(), |casilla, pega| casilla.disabled(true).tooltip(pega))
                .when(a_medias, |casilla| casilla.tooltip(t!("Va solo lo que has preparado. Púlsala para que vaya entero")))
                .on_click(cx.listener(move |este, elegido: &bool, _, cx| {
                    cx.stop_propagation();
                    este.elige(&ruta, *elegido, cx);
                }))
        })
    }

    fn el_archivo(&self, archivo: usize, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let Some(tocado) = self.tocados.get(archivo) else { return div() };
        self.marcado.pieza(Self::pieza_de(archivo));
        let ruta = tocado.ruta.clone();
        let (abierto, visto) = (self.abiertos.contains(&ruta), self.vistos.contains(&ruta));
        let es_carpeta = ruta.ends_with('/');
        let (carpeta, nombre) = partida(&ruta);
        // Se ve antes el nombre, pero al copiarlo sale la ruta como es.
        let entera = self.marcado.trozo(ruta.trim_end_matches('/').to_string());
        let nombre = entera.pinta(carpeta.map_or(0, |carpeta| carpeta.len() + 1), nombre.to_string(), cx).con_mano(true);
        let carpeta = carpeta.map(|carpeta| entera.pinta(0, carpeta.to_string(), cx).con_mano(true));
        let color = match tocado.estado {
            Estado::Nuevo => t.azul_letra(),
            Estado::Borrado | Estado::Choca => t.grana(),
            _ => t.lana_tenue(),
        };
        let dice = match tocado.estado {
            _ if visto => Some(t!("visto")),
            // Es lo de casi todos: donde no cabe, se da por sabido.
            Estado::Cambiado if self.estrecha => None,
            estado => Some(estado.nombre()),
        };
        let leidas = self.parches.get(&ruta).map(|parche| parche.cuenta());
        let lineas = self.cuentas.get(&ruta).copied().or(leidas).map(|cuenta| cuantas(cuenta, cx));
        let comentarios = self.comentarios.iter().filter(|uno| uno.ruta == ruta && uno.mandado.is_none()).count();
        let se_toca = self.copia.is_none();
        let fila = div()
            .id(SharedString::from(ruta.clone()))
            .group("renglon")
            .h_flex()
            .gap_2()
            .h(px(34.))
            .px_4()
            .cursor_pointer()
            .hover(|fila| fila.bg(t.roce()))
            .when(visto, |fila| fila.opacity(0.6))
            .children(self.la_casilla(tocado, cx))
            .child(div().min_w_0().max_w(relative(0.7)).truncate().child(nombre))
            .child(div().flex_1().min_w_0().truncate().text_sm().text_color(t.lana_tenue()).children(carpeta))
            // Si no cabe, se corta él y no el nombre de ahora.
            .children(tocado.antes_en_corto().map(|antes| {
                let antes = self.marcado.llano(t!("antes {antes}"), cx).con_mano(true);
                div().min_w_0().truncate().text_xs().text_color(t.lana_tenue()).child(antes)
            }))
            .children((comentarios > 0).then(|| {
                let cuenta = div().h_flex().flex_none().gap_0p5().text_xs().text_color(t.lana_media());
                cuenta.child(Icon::new(IconName::MessageSquare).xsmall()).child(comentarios.to_string())
            }))
            .children(lineas)
            .child(
                boton(SharedString::from(format!("abre-{ruta}")), IconName::SquarePen, t!("Abrir el archivo"))
                    .xsmall()
                    .disabled(es_carpeta || tocado.estado == Estado::Borrado)
                    .invisible()
                    .group_hover("renglon", |b| b.visible())
                    .on_click(cx.listener({
                        let ruta = self.foto.raiz.join(&ruta);
                        move |_, _, _, cx| {
                            cx.stop_propagation();
                            cx.emit(AvisoCambios::Archivo(ruta.clone()));
                        }
                    })),
            )
            .children(se_toca.then(|| self.el_menu(tocado, visto, cx)))
            .children(dice.map(|dice| div().flex_none().text_xs().text_color(color).child(dice)))
            .child(
                Icon::new(if abierto { IconName::ChevronDown } else { IconName::ChevronRight })
                    .xsmall()
                    .text_color(t.lana_tenue()),
            )
            .on_click(cx.listener({
                let tocado = tocado.clone();
                move |este, _, _, cx| {
                    if !este.marcado.ha_arrastrado() {
                        este.abre(&tocado, cx);
                    }
                }
            }));
        div().child(fila)
    }

    /// Lo que se puede hacer con un archivo entero.
    fn el_menu(&self, tocado: &Tocado, visto: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (este, tocado, ruta) = (cx.entity().downgrade(), tocado.clone(), tocado.ruta.clone());
        let preparado = self.foto.preparados.get(&ruta).copied();
        let en_git = self.de_git(&ruta).is_some() && tocado.pega().is_none();
        let titulo = match tocado.estado {
            Estado::Nuevo => t!("Tirarlo a la papelera…"),
            Estado::Borrado => t!("Recuperarlo…"),
            _ if self.mira == Mira::Todo => t!("Quitar todo lo que cambia…"),
            _ => t!("Dejarlo como estaba antes…"),
        };
        boton(SharedString::from(format!("mas-{ruta}")), IconName::Ellipsis, t!("Más"))
            .xsmall()
            .invisible()
            .group_hover("renglon", |b| b.visible())
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let opcion = |nombre: &'static str, haz: Box<dyn Fn(&mut Cambios, &mut Window, &mut Context<Cambios>)>| {
                    let este = este.clone();
                    PopupMenuItem::new(nombre)
                        .on_click(move |_, window, cx| drop(este.update(cx, |este, cx| haz(este, window, cx))))
                };
                let (vista, prepara, saca, quita) = (ruta.clone(), ruta.clone(), ruta.clone(), tocado.clone());
                menu.item(opcion(
                    if visto { t!("Ya no está visto") } else { t!("Marcar como visto  (V)") },
                    Box::new(move |este, _, cx| este.da_por_visto(&vista, !visto, cx)),
                ))
                .when(en_git && preparado != Some(Preparado::Todo), |menu| {
                    menu.item(opcion(t!("Preparar entero"), Box::new(move |este, _, cx| este.prepara_el_archivo(&prepara, true, cx))))
                })
                .when(en_git && preparado.is_some(), |menu| {
                    menu.item(opcion(t!("Sacar lo preparado"), Box::new(move |este, _, cx| este.prepara_el_archivo(&saca, false, cx))))
                })
                .when(tocado.pega().is_none(), |menu| {
                    menu.separator().item(opcion(
                        titulo,
                        Box::new(move |este, window, cx| este.abre_la_hoja(Hoja::Quita(quita.clone()), window, cx)),
                    ))
                })
            })
    }

    // -----------------------------------------------------------------------------------------
    // Los trozos y sus líneas

    fn el_trozo(&self, archivo: usize, trozo: usize, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let tocado = &self.tocados[archivo];
        let Some(parche) = self.parches.get(&tocado.ruta) else { return div() };
        let suyo = &parche.trozos[trozo];
        let aqui = self.aqui.as_ref().is_some_and(|(ruta, cual)| *ruta == tocado.ruta && *cual == trozo);
        let preparado = parche.preparados.get(trozo).copied().flatten();
        let numero = suyo.lineas.iter().find(|linea| linea.signo != Signo::Igual).map_or(0, |linea| linea.numero());
        let donde = Some(suyo.donde.trim()).filter(|donde| !donde.is_empty());
        let id = |que: &str| SharedString::from(format!("{que}-{trozo}-{}", tocado.ruta));
        // De un archivo nuevo o borrado solo hay un trozo, y lo que se puede hacer con él está en el archivo.
        let se_toca = self.copia.is_none() && !Self::va_entero(tocado);
        let estado = preparado.map(|cuanto| if cuanto == Preparado::Todo { t!("preparado") } else { t!("preparado en parte") });
        let botones = se_toca.then(|| {
            let prepara = if preparado == Some(Preparado::Todo) { t!("Sacar") } else { t!("Preparar") };
            div()
                .h_flex()
                .flex_none()
                .gap_1()
                .child(
                    Button::new(id("prepara"))
                        .ghost()
                        .xsmall()
                        .label(prepara)
                        .accessibility_label(t!("{prepara} este trozo"))
                        .tooltip(match preparado {
                            Some(Preparado::Todo) => t!("Que no vaya en el próximo guardado (P)"),
                            _ => t!("Que vaya en el próximo guardado, sin el resto del archivo (P)"),
                        })
                        .on_click(cx.listener(move |este, _, _, cx| este.prepara_el_trozo(archivo, trozo, cx))),
                )
                .child(
                    Button::new(id("quita"))
                        .ghost()
                        .xsmall()
                        .label(t!("Quitar"))
                        .accessibility_label(t!("Quitar este trozo"))
                        .tooltip(t!("Deja estas líneas como estaban. Se puede deshacer (Supr)"))
                        .on_click(cx.listener(move |este, _, window, cx| este.quita_el_trozo(archivo, trozo, window, cx))),
                )
        });
        div()
            .h_flex()
            .gap_2()
            .h(px(30.))
            .mt(if trozo == 0 { px(0.) } else { px(6.) })
            .pl_3()
            .pr_1()
            .rounded_t(crate::tema::esquina(8.))
            .bg(if aqui { t.pulsado() } else { t.roce() })
            .text_xs()
            .text_color(if aqui { t.lana() } else { t.lana_tenue() })
            .child(div().flex_none().child(t!("Línea {numero}")))
            .child(div().flex_1().min_w_0().truncate().font_family(FIJA).children(donde.map(String::from)))
            .children(estado.map(|estado| {
                let dicho = div().h_flex().flex_none().gap_1().text_color(t.lana_media());
                dicho.child(Icon::new(IconName::Check).xsmall()).child(estado)
            }))
            .children(botones)
    }

    /// Las capas de una línea: los colores del lenguaje y, encima, lo que cambia dentro.
    fn sus_colores(&self, archivo: usize, trozo: usize, linea: usize, cx: &App) -> Vec<Resalte> {
        let t = cx.t();
        let Some(parche) = self.parches.get(&self.tocados[archivo].ruta) else { return vec![] };
        let signo = parche.trozos[trozo].lineas[linea].signo;
        let tema = &cx.theme().highlight_theme;
        let colores = parche.colores[trozo][linea].iter().filter(|_| signo != Signo::Quita);
        let colores: Vec<Resalte> =
            colores.filter_map(|(cual, nombre)| Some((cual.clone(), tema.style(nombre)?))).collect();
        let fondo = if signo == Signo::Quita { t.hebra_fuerte() } else { t.azul().opacity(if t.oscuro { 0.55 } else { 0.24 }) };
        let senala = HighlightStyle { background_color: Some(fondo), color: Some(t.lana()), ..HighlightStyle::default() };
        let dentro: Vec<Resalte> = parche.dentro[trozo][linea].iter().map(|cual| (cual.clone(), senala)).collect();
        if dentro.is_empty() { colores } else { funde(&[&colores, &dentro]) }
    }

    fn la_linea(&self, fila: usize, archivo: usize, trozo: usize, linea: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = cx.t();
        let ruta = self.tocados[archivo].ruta.clone();
        let Some(parche) = self.parches.get(&ruta) else { return div().id(("fila", fila)) };
        let suya = &parche.trozos[trozo].lineas[linea];
        self.marcado.pieza(Self::pieza_de(archivo) + 1);
        let entero = self.marcado.trozo(parche.texto.clone());
        let texto = entero.pinta_en_crudo(parche.empieza[trozo][linea], suya.se_lee(), &self.sus_colores(archivo, trozo, linea, cx), cx);
        let elegida = match (&self.eligiendo, &self.escribe) {
            (Some(eligiendo), _) => eligiendo.lleva(&ruta, trozo, linea),
            (None, Some(escribe)) if escribe.comentario.ruta == ruta => {
                let sitio = escribe.comentario.sitio(&parche.trozos).filter(|sitio| sitio.igual && sitio.trozo == trozo);
                sitio.is_some_and(|sitio| (sitio.linea + 1 - escribe.comentario.trozo.len()..=sitio.linea).contains(&linea))
            }
            _ => false,
        };
        let ultima = linea + 1 == parche.trozos[trozo].lineas.len();
        let comenta = self.copia.is_none();
        let (signo, color_del_signo, letra, fondo) = pinta(suya.signo, &t);
        let numeros = div()
            .id(("numero", fila))
            .relative()
            .flex_none()
            .w(NUMEROS.max(letra_de_codigo(cx) * 3.))
            .pr_2()
            .text_right()
            .text_color(t.lana_tenue())
            .child(suya.numero().to_string())
            .when(comenta, |numeros| {
                numeros
                    .pulsable(t!("Comentar la línea {}", suya.numero()))
                    .cursor_pointer()
                    .child(
                        div()
                            .absolute()
                            .left(px(4.))
                            .top(px(2.))
                            .size(px(16.))
                            .rounded(crate::tema::esquina(4.))
                            .bg(t.azul())
                            .text_color(t.sobre_azul())
                            .flex()
                            .items_center()
                            .justify_center()
                            .invisible()
                            .group_hover("linea", |mas| mas.visible())
                            .child(Icon::new(IconName::Plus).xsmall()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |este, _, _, cx| {
                            cx.stop_propagation();
                            este.empieza_a_elegir(archivo, trozo, linea, cx);
                        }),
                    )
            });
        let dicho = div()
            .id(("linea", fila))
            .flex()
            .flex_1()
            .min_w_0()
            .child(div().w(px(16.)).flex_none().text_color(color_del_signo).child(signo))
            // Una línea larga se parte: así se lee entera sin mover nada de lado.
            .child(div().flex_1().min_w_0().min_h(alto_de_codigo(cx)).child(texto))
            .when(comenta, |dicho| {
                dicho
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|este, _, _, _| este.habia_marcado = este.marcado.hay()),
                    )
                    .on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                        if clic.click_count() > 1 {
                            este.era_un_doble_clic(cx);
                        } else if !este.marcado.ha_arrastrado() && !este.habia_marcado {
                            este.comenta(archivo, trozo, linea..=linea, window, cx);
                        }
                    }))
            });
        div()
            .id(("fila", fila))
            .group("linea")
            .flex()
            .w_full()
            .pr_3()
            .font_family(FIJA)
            .text_size(letra_de_codigo(cx))
            .line_height(alto_de_codigo(cx))
            .text_color(letra)
            .bg(fondo)
            .border_l_2()
            .border_color(if elegida { t.azul() } else { transparent_black() })
            .when(ultima, |fila| fila.rounded_b(crate::tema::esquina(8.)))
            .on_mouse_move(cx.listener(move |este, raton: &MouseMoveEvent, _, cx| {
                if raton.pressed_button == Some(MouseButton::Left) {
                    este.sigue_eligiendo(archivo, trozo, linea, cx);
                }
            }))
            .child(numeros)
            .child(dicho)
    }
}

/// Lo de dentro de un archivo va un poco metido.
fn sangra(dentro: impl IntoElement) -> AnyElement {
    div().px(px(12.)).child(dentro).into_any_element()
}

/// El signo y su color, el de la letra y el del fondo.
fn pinta(signo: Signo, t: &Tintes) -> (&'static str, Hsla, Hsla, Hsla) {
    match signo {
        Signo::Pone => ("+", t.azul_letra(), t.lana(), t.azul().opacity(if t.oscuro { 0.2 } else { 0.09 })),
        Signo::Quita => ("−", t.lana_tenue(), t.lana_tenue(), t.realce()),
        Signo::Igual | Signo::Salto => (" ", t.lana_tenue(), t.lana_media(), t.hondo()),
    }
}
