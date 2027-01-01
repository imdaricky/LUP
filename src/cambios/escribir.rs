// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Escribir un comentario en su sitio: elegir las líneas, el cuadro y cómo se ve luego.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, InputEvent, Textarea, TextareaState};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Cambios;
use super::comentarios::{Comentario, Revision};
use super::tocar::Dicho;
use crate::idioma::t;
use crate::motor::herramienta::Signo;
use crate::piezas::{Pulsable as _, boton, es_ahora, es_ayer, hace};
use crate::tema::{ConTintes as _, FIJA};

/// Unas líneas de un trozo, mientras se arrastra por sus números.
#[derive(Clone)]
pub struct Eligiendo {
    pub ruta: String,
    pub trozo: usize,
    desde: usize,
    hasta: usize,
}

impl Eligiendo {
    pub fn lleva(&self, ruta: &str, trozo: usize, linea: usize) -> bool {
        self.ruta == ruta && self.trozo == trozo && self.cuales().contains(&linea)
    }

    fn cuales(&self) -> std::ops::RangeInclusive<usize> {
        self.desde.min(self.hasta)..=self.desde.max(self.hasta)
    }
}

/// Lo que se está escribiendo.
pub struct Escribe {
    pub comentario: Comentario,
    cuadro: Entity<TextareaState>,
    /// Lo que decía, si ya estaba: para dejarlo como estaba.
    antes: Option<String>,
    /// Se apunta solo al parar de escribir, y así no se pierde si Lup se cierra.
    apunta_luego: Task<()>,
    _oye: Subscription,
}

/// Lo que se espera desde la última letra.
const PAUSA: Duration = Duration::from_millis(600);

impl Cambios {
    pub(super) fn empieza_a_elegir(&mut self, archivo: usize, trozo: usize, linea: usize, cx: &mut Context<Self>) {
        let ruta = self.tocados[archivo].ruta.clone();
        self.eligiendo = Some(Eligiendo { ruta, trozo, desde: linea, hasta: linea });
        cx.notify();
    }

    /// El ratón pasa por encima de una línea con el botón apretado.
    pub(super) fn sigue_eligiendo(&mut self, archivo: usize, trozo: usize, linea: usize, cx: &mut Context<Self>) {
        let suya = self.tocados.get(archivo).map(|tocado| tocado.ruta.as_str());
        if let Some(eligiendo) = &mut self.eligiendo
            && suya == Some(eligiendo.ruta.as_str())
            && trozo == eligiendo.trozo
            && linea != eligiendo.hasta
        {
            eligiendo.hasta = linea;
            cx.notify();
        }
    }

    pub(super) fn acaba_de_elegir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(eligiendo) = self.eligiendo.take() else { return };
        let Some(archivo) = self.tocados.iter().position(|tocado| tocado.ruta == eligiendo.ruta) else { return };
        self.comenta(archivo, eligiendo.trozo, eligiendo.cuales(), window, cx);
    }

    /// Lo que cambia en ese trozo, de la primera línea a la última.
    pub(super) fn comenta_el_trozo(&mut self, archivo: usize, trozo: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(parche) = self.parches.get(&self.tocados[archivo].ruta) else { return };
        let lineas = parche.trozos[trozo].lineas.iter();
        let cambian: Vec<usize> = lineas.enumerate().filter(|(_, una)| una.signo != Signo::Igual).map(|(ix, _)| ix).collect();
        if let (Some(desde), Some(hasta)) = (cambian.first(), cambian.last()) {
            self.comenta(archivo, trozo, *desde..=*hasta, window, cx);
        }
    }

    pub(super) fn comenta(
        &mut self,
        archivo: usize,
        trozo: usize,
        cuales: std::ops::RangeInclusive<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ruta = self.tocados[archivo].ruta.clone();
        let suyo = self.parches.get(&ruta).and_then(|parche| parche.trozos.get(trozo));
        let Some(suyo) = suyo.filter(|suyo| *cuales.end() < suyo.lineas.len() && self.copia.is_none()) else { return };
        let nuevo = Comentario::sobre(&self.foto.raiz, &ruta, suyo, cuales, String::new());
        self.aqui = Some((ruta, trozo));
        self.escribe_en(nuevo, window, cx);
    }

    pub(super) fn cambia_el_comentario(&mut self, numero: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(comentario) = self.comentarios.iter().find(|uno| uno.numero == numero).cloned() {
            self.escribe_en(comentario, window, cx);
        }
    }

    fn escribe_en(&mut self, comentario: Comentario, window: &mut Window, cx: &mut Context<Self>) {
        // Lo que hubiera a medias en otro sitio se queda allí, como un comentario más.
        self.deja_de_escribir(cx);
        let cuadro = cx.new(|cx| {
            let cuadro = TextareaState::new(window, cx).auto_grow(2, 10);
            cuadro.placeholder(t!("Qué quieres que cambie, o qué no entiendes")).default_value(comentario.texto.clone())
        });
        cuadro.focus_handle(cx).focus(window, cx);
        let _oye = cx.subscribe_in(&cuadro, window, |este, _, suceso: &InputEvent, window, cx| match suceso {
            InputEvent::PressEnter { secondary: true, .. } => este.acaba_el_comentario(window, cx),
            InputEvent::Change => {
                let luego = cx.spawn(async move |este, cx| {
                    cx.background_executor().timer(PAUSA).await;
                    este.update(cx, |este, cx| este.apunta_lo_escrito(cx)).ok();
                });
                if let Some(escribe) = &mut este.escribe {
                    escribe.apunta_luego = luego;
                }
                cx.notify();
            }
            _ => {}
        });
        let antes = (comentario.numero > 0).then(|| comentario.texto.clone());
        self.escribe = Some(Escribe { comentario, cuadro, antes, apunta_luego: Task::ready(()), _oye });
        self.rehaz(cx);
        if let Some(fila) = self.filas.iter().position(|fila| *fila == super::Fila::Escribe) {
            self.lista.scroll_to_reveal_item(fila);
        }
    }

    /// Guarda lo que haya en el cuadro. Vacío no se apunta: ni se crea uno ni se borra el que estaba.
    pub(super) fn apunta_lo_escrito(&mut self, cx: &mut App) {
        let Some(escribe) = &mut self.escribe else { return };
        let texto = escribe.cuadro.read(cx).value().trim().to_string();
        if texto.is_empty() || texto == escribe.comentario.texto {
            return;
        }
        // Si ya se había mandado, ahora dice otra cosa: hay que mandarlo otra vez.
        let cambiado = Comentario { texto, mandado: None, ..escribe.comentario.clone() };
        escribe.comentario = cambiado.clone();
        match Revision::pon(cambiado, cx) {
            Ok(numero) => escribe.comentario.numero = numero,
            Err(error) => self.dicho = Some(Dicho::mal(t!("Tu comentario no se ha podido guardar. {error}"))),
        }
    }

    pub(super) fn deja_de_escribir(&mut self, cx: &mut Context<Self>) {
        self.apunta_lo_escrito(cx);
        self.escribe = None;
        self.rehaz(cx);
    }

    fn acaba_el_comentario(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.deja_de_escribir(cx);
        self.foco.focus(window, cx);
    }

    /// Lo deja como estaba antes de abrir el cuadro: si era nuevo, no queda nada.
    fn no_lo_escribas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Escribe { comentario, antes, .. }) = self.escribe.take() else { return };
        let hecho = match antes {
            Some(antes) if antes != comentario.texto => Revision::pon(Comentario { texto: antes, ..comentario }, cx).map(drop),
            None if comentario.numero > 0 => Revision::quita(&[comentario.numero], cx),
            _ => Ok(()),
        };
        if let Err(error) = hecho {
            self.dicho = Some(Dicho::mal(error));
        }
        self.rehaz(cx);
        self.foco.focus(window, cx);
    }

    /// Un doble clic es para marcar una palabra: el cuadro que ha abierto el primero sobra.
    pub(super) fn era_un_doble_clic(&mut self, cx: &mut Context<Self>) {
        let vacio = |escribe: &Escribe| escribe.antes.is_none() && escribe.cuadro.read(cx).value().is_empty();
        if self.escribe.as_ref().is_some_and(vacio) {
            self.escribe = None;
            // El cuadro iba debajo de la palabra: sigue marcada, y con el teclado en ella.
            self.recoloca(cx);
        }
    }

    pub(super) fn quita_el_comentario(&mut self, numero: u64, cx: &mut Context<Self>) {
        if let Err(error) = Revision::quita(&[numero], cx) {
            self.dicho = Some(Dicho::mal(error));
        }
        self.rehaz(cx);
    }

    // -----------------------------------------------------------------------------------------
    // Cómo se ve

    pub(super) fn el_cuadro(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let Some(escribe) = &self.escribe else { return div() };
        let (nuevo, hay) = (escribe.antes.is_none(), !escribe.cuadro.read(cx).value().trim().is_empty());
        let deja = if nuevo { t!("Descartar") } else { t!("Dejarlo como estaba") };
        caja(true, cx)
            .key_context("Input")
            // Cerrar con el teclado no tira lo escrito.
            .capture_action(cx.listener(|este, _: &Escape, window, cx| {
                cx.stop_propagation();
                este.acaba_el_comentario(window, cx);
            }))
            .child(
                div()
                    .rounded(crate::tema::esquina(8.))
                    .border_1()
                    .border_color(t.hebra())
                    .bg(t.pano())
                    .px_1()
                    .py_0p5()
                    .child(Textarea::new(&escribe.cuadro).appearance(false)),
            )
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("deja-el-comentario")
                            .ghost()
                            .small()
                            .label(deja)
                            .on_click(cx.listener(|este, _, window, cx| este.no_lo_escribas(window, cx))),
                    )
                    .child(
                        Button::new("pon-el-comentario")
                            .primary()
                            .small()
                            .label(t!("Comentar"))
                            .tooltip(t!("Ctrl+Intro. Aún no se manda a nadie"))
                            .disabled(!hay)
                            .on_click(cx.listener(|este, _, window, cx| este.acaba_el_comentario(window, cx))),
                    ),
            )
    }

    pub(super) fn el_comentario(&self, numero: u64, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let Some(uno) = self.comentarios.iter().find(|uno| uno.numero == numero) else { return div() };
        let sitio = self.parches.get(&uno.ruta).and_then(|parche| uno.sitio(&parche.trozos));
        let igual = sitio.is_some_and(|sitio| sitio.igual);
        let sale = self.tocados.iter().any(|tocado| tocado.ruta == uno.ruta);
        let estado = match (uno.mandado, igual) {
            (Some(cuando), true) => Some(t!("Mandado {}", cuando_fue(cuando))),
            (Some(cuando), false) => Some(t!("Mandado {}. Desde entonces ahí ha cambiado", cuando_fue(cuando))),
            (None, true) => None,
            (None, false) if sale => Some(t!("Lo que comentaste ya no está igual").into()),
            (None, false) => Some(t!("En {}", uno.ruta)),
        };
        let id = |que: &str| SharedString::from(format!("{que}-comentario-{numero}"));
        caja(uno.mandado.is_none(), cx)
            .group("comentario")
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().pt(px(3.)).child(Icon::new(IconName::MessageSquare).xsmall().text_color(t.lana_tenue())))
                    .child(
                        div()
                            .id(id("cambia"))
                            .pulsable(t!("Cambiar el comentario"))
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .cursor_pointer()
                            .when(!igual, |dentro| {
                                let trozo = uno.trozo.iter().take(3).map(|linea| div().truncate().child(linea.clone()));
                                dentro.child(
                                    div()
                                        .v_flex()
                                        .pl_2()
                                        .border_l_2()
                                        .border_color(t.hebra_fuerte())
                                        .font_family(FIJA)
                                        .text_xs()
                                        .text_color(t.lana_tenue())
                                        .children(trozo),
                                )
                            })
                            .child(div().text_color(if uno.mandado.is_some() { t.lana_media() } else { t.lana() }).child(uno.texto.clone()))
                            .children(estado.map(|estado| div().text_xs().text_color(t.lana_tenue()).child(estado)))
                            .on_click(cx.listener(move |este, _, window, cx| este.cambia_el_comentario(numero, window, cx))),
                    )
                    .child(
                        boton(id("quita"), IconName::X, t!("Quitar el comentario"))
                            .xsmall()
                            .on_click(cx.listener(move |este, _, _, cx| este.quita_el_comentario(numero, cx))),
                    ),
            )
    }
}

fn cuando_fue(cuando: u64) -> String {
    match hace(cuando) {
        ya if es_ahora(&ya) => t!("ahora mismo").into(),
        ayer if es_ayer(&ayer) => ayer,
        rato => t!("hace {rato}"),
    }
}

/// Lo que se intercala entre las líneas.
fn caja(viva: bool, cx: &App) -> Div {
    let t = cx.t();
    div()
        .v_flex()
        .gap_2()
        .my_1()
        .mx_2()
        .max_w(px(680.))
        .p_2()
        .rounded(crate::tema::esquina(10.))
        .border_1()
        .border_color(if viva { t.hebra_fuerte() } else { t.hebra() })
        .bg(t.realce())
        .text_sm()
}
