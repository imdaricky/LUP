// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Seguir el chat en el móvil: su botón, y el globo con el código que se enfoca con la cámara. Lo lleva Claude, que lo
//! enseña en su propia app; aquí se enciende, se apaga y sale lo que se escriba allí.

use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Escape, IndentInline, MoveDown, MoveUp, OutdentInline};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AvisoHilo, Conversacion, Recado};
use crate::efectos::Codigo;
use crate::flotante::{Junto, Renglon, hoja};
use crate::ias::Ia;
use crate::idioma::{di, t};
use crate::motor::{Movil, Orden};
use crate::piezas::{Pulsable as _, ahora, nota};
use crate::selector::{Percha, colgador};
use crate::sistema::Despierto;
use crate::tema::ConTintes as _;

const NOMBRE: &str = "Seguir en el móvil";

/// Cómo va en este chat. No se guarda: cada vez que se abre Lup, está apagado.
#[derive(Default)]
pub(super) struct ConElMovil {
    como: Movil,
    /// Se ha encendido y no se ha apagado: si Claude se vuelve a abrir, se le pide otra vez.
    quiere: bool,
    /// Con el ordenador dormido, en el móvil no contesta nadie.
    despierto: Option<Despierto>,
    globo: Option<(Entity<Globo>, Subscription)>,
}

impl ConElMovil {
    pub(super) fn abierto(&self) -> bool {
        self.globo.is_some()
    }
}

impl Conversacion {
    /// Con Claude ya abierto. Si no se ha pedido, nada.
    pub(super) fn pide_el_movil(&mut self) {
        let Some(motor) = self.motor.as_ref().filter(|_| self.movil.quiere) else { return };
        motor.dice(Orden::Movil(Some(self.titulo())));
        self.movil.como = Movil::Conecta;
    }

    fn enciende_el_movil(&mut self, cx: &mut Context<Self>) {
        self.movil.quiere = true;
        if self.motor.is_some() {
            self.pide_el_movil();
        } else if !self.arranca(cx) {
            let porque = match self.abierta_en {
                Some(programa) => t!("Este chat está abierto en {programa}. Ciérralo allí primero."),
                None => t!("Claude no ha podido abrirse.").into(),
            };
            self.va_el_movil(Movil::Falla(porque), cx);
        }
        cx.notify();
    }

    fn apaga_el_movil(&mut self, cx: &mut Context<Self>) {
        if let Some(motor) = &self.motor {
            motor.dice(Orden::Movil(None));
        }
        self.va_el_movil(Movil::Apagado, cx);
    }

    pub(super) fn va_el_movil(&mut self, como: Movil, cx: &mut Context<Self>) {
        match como {
            Movil::Puesto(_) if !self.movil.quiere => return,
            Movil::Puesto(_) => _ = self.movil.despierto.get_or_insert_with(Despierto::nuevo),
            Movil::Apagado | Movil::Falla(_) => (self.movil.quiere, self.movil.despierto) = (false, None),
            Movil::Conecta | Movil::Cortado => {}
        }
        self.movil.como = como;
        cx.notify();
    }

    /// Claude se ha cerrado: en el móvil ya no hay nadie. Si se vuelve a abrir, vuelve.
    pub(super) fn sin_el_movil(&mut self) {
        (self.movil.como, self.movil.despierto) = (Movil::Apagado, None);
    }

    pub(super) fn sigue_en_el_movil(&self) -> bool {
        self.movil.quiere
    }

    /// Un mensaje escrito en el móvil, que ya está en lo hablado: Claude se pone con él.
    pub(super) fn ha_escrito_fuera(&mut self, texto: String, imagenes: usize, cx: &mut Context<Self>) {
        if !self.trabaja() {
            self.empieza_su_turno(cx);
        }
        self.cuenta_un_mensaje(&texto);
        self.hilo.cuando = ahora();
        // Las imágenes no llegan aquí: sin ellas no sería el mismo mensaje.
        self.enviado = if imagenes == 0 { Recado { texto, adjuntos: vec![] } } else { Recado::default() };
        self.se_ha_enterado(cx);
        self.lista.update(cx, |lista, cx| lista.scroll_to_end(cx));
        self.linea.update(cx, |linea, cx| linea.manda(cx));
        self.desde.get_or_insert_with(Instant::now);
        self.tardo = None;
        self.pasa_a(self.en_marcha(), cx);
        cx.emit(AvisoHilo::Cambia);
    }

    /// El botón, solo en los chats que se pueden seguir. En azul mientras se sigue.
    pub(super) fn boton_del_movil(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.hilo.ia != Ia::Claude {
            return None;
        }
        let t = cx.t();
        let (color, dice) = match self.movil.como {
            Movil::Puesto(_) => (Some(t.azul_letra()), t!("Se sigue en el móvil")),
            Movil::Conecta => (None, t!("Conectando con el móvil")),
            Movil::Cortado => (None, t!("Se ha cortado la conexión con el móvil")),
            Movil::Apagado | Movil::Falla(_) => (None, di(NOMBRE)),
        };
        let percha = self.movil.globo.as_ref().map(|(globo, _)| globo.read(cx).percha.clone());
        let icono = Icon::new(IconName::Smartphone).when_some(color, |icono, color| icono.text_color(color));
        let boton = Button::new("movil")
            .ghost()
            .small()
            .icon(icono)
            .accessibility_label(dice)
            .aria_expanded(percha.is_some())
            .when(percha.is_none(), |boton| boton.tooltip(dice))
            .on_click(cx.listener(|este, _, window, cx| este.abre_o_cierra_el_movil(window, cx)));
        Some(colgador(percha, boton).flex_none())
    }

    fn abre_o_cierra_el_movil(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.movil.globo.is_some() {
            return self.cierra_el_movil(window, cx);
        }
        let globo = cx.new(|cx| Globo::nuevo(window, cx));
        let oye = cx.subscribe_in(&globo, window, |este, globo, aviso, window, cx| {
            match aviso {
                Aviso::Enciende => return este.enciende_el_movil(cx),
                Aviso::Apaga => este.apaga_el_movil(cx),
                Aviso::Copia | Aviso::Abre => {
                    if let Movil::Puesto(enlace) = este.movil.como.clone() {
                        match aviso {
                            Aviso::Copia => este.marcado.clone().copia(enlace, window, cx),
                            _ => cx.open_url(&enlace),
                        }
                    }
                }
                Aviso::Cierra => {}
            }
            if este.movil.globo.as_ref().is_some_and(|(abierto, _)| abierto == globo) {
                este.cierra_el_movil(window, cx);
            }
        });
        self.movil.globo = Some((globo, oye));
        self.sugerencias.update(cx, |lista, cx| lista.cierra(cx));
        cx.notify();
    }

    fn cierra_el_movil(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((globo, _)) = self.movil.globo.take() else { return };
        // Si el teclado ya se ha ido a otra parte, allí se queda.
        if globo.focus_handle(cx).is_focused(window) {
            self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
        }
        cx.notify();
    }

    /// El globo abierto, por encima de su botón. En el primer fotograma no sale: aún no se sabe dónde está.
    pub(super) fn movil_abierto(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (globo, _) = self.movil.globo.as_ref()?;
        globo.update(cx, |globo, _| globo.va(self.movil.como.clone(), self.titulo()));
        let boton = globo.read(cx).percha.sitio()?;
        Some(deferred(Junto::a(boton).por_encima().con(globo.clone())))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Aviso {
    Enciende,
    Copia,
    Abre,
    Apaga,
    Cierra,
}

fn que_se_puede(como: &Movil) -> Vec<(Renglon, Aviso)> {
    let renglon = |icono, nombre: &'static str, detalle: &'static str| Renglon {
        icono,
        nombre: nombre.into(),
        letras: vec![],
        detalle: detalle.into(),
        valor: "".into(),
        marcado: None,
    };
    match como {
        Movil::Apagado => vec![(renglon(IconName::Smartphone, t!("Encenderlo"), ""), Aviso::Enciende)],
        Movil::Falla(_) => vec![(renglon(IconName::RotateCcw, t!("Probar otra vez"), ""), Aviso::Enciende)],
        Movil::Conecta | Movil::Cortado => vec![(renglon(IconName::X, t!("Dejarlo"), ""), Aviso::Apaga)],
        Movil::Puesto(_) => vec![
            (renglon(IconName::Copy, t!("Copiar el enlace"), ""), Aviso::Copia),
            (renglon(IconName::ExternalLink, t!("Abrirlo en el navegador"), ""), Aviso::Abre),
            (renglon(IconName::X, t!("Dejar de seguirlo"), t!("El chat sigue aquí, con lo que hayáis hablado.")), Aviso::Apaga),
        ],
    }
}

/// Lo que se explica: lo que importa ahora y, en pequeño, lo que hay que saber.
fn explica(como: &Movil, titulo: &str) -> (String, &'static str) {
    match como {
        Movil::Apagado => (
            t!("Sigue este chat desde el móvil").into(),
            t!("Sale en la app de Claude, con tu misma cuenta: allí lees, escribes y das permisos. El trabajo se sigue \
             haciendo en este ordenador."),
        ),
        Movil::Conecta => (t!("Conectando…").into(), t!("Tarda unos segundos.")),
        Movil::Puesto(_) => (
            t!("Enfócalo con la cámara. O abre la app de Claude, entra en «Code» y elige «{titulo}»."),
            t!("Funciona mientras Lup siga abierto. Hasta que lo dejes, el ordenador no se duerme solo; si es un \
             portátil, no bajes la tapa."),
        ),
        Movil::Cortado => (t!("Se ha ido la conexión").into(), t!("Vuelve sola en cuanto haya internet.")),
        Movil::Falla(_) => (t!("No se ha podido encender").into(), ""),
    }
}

struct Globo {
    como: Movil,
    titulo: String,
    codigo: Option<Codigo>,
    foco: FocusHandle,
    /// Por qué renglón se va.
    en: usize,
    percha: Percha,
    _al_irse: Subscription,
}

impl EventEmitter<Aviso> for Globo {}

impl Focusable for Globo {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Globo {
    fn nuevo(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        let _al_irse = cx.on_blur(&foco, window, |_, _, cx| cx.emit(Aviso::Cierra));
        Self {
            como: Movil::Apagado,
            titulo: String::new(),
            codigo: None,
            foco,
            en: 0,
            percha: Percha::default(),
            _al_irse,
        }
    }

    /// Con lo que haya ahora mismo.
    fn va(&mut self, como: Movil, titulo: String) {
        self.titulo = titulo;
        if self.como != como {
            self.codigo = if let Movil::Puesto(enlace) = &como { Codigo::de(enlace) } else { None };
            (self.como, self.en) = (como, 0);
        }
    }

    fn mueve(&mut self, atras: bool, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let ultimo = que_se_puede(&self.como).len().saturating_sub(1);
        self.en = if atras { self.en.saturating_sub(1) } else { (self.en + 1).min(ultimo) };
        cx.notify();
    }

    fn elige(&mut self, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if let Some((_, pide)) = que_se_puede(&self.como).get(self.en) {
            cx.emit(*pide);
        }
    }

    fn pinta_renglon(&self, en: usize, renglon: &Renglon, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let elegido = en == self.en;
        let fila = if renglon.detalle.is_empty() { renglon.pinta(elegido, cx) } else { renglon.pinta_explicado(elegido, cx) };
        fila.id(("que-hacer", en))
            .pulsable(renglon.nombre.clone())
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |este, _, _, cx| {
                if este.en != en {
                    este.en = en;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |este, _, _, cx| {
                este.en = en;
                este.elige(cx);
            }))
    }
}

fn cierra(cx: &mut Context<Globo>) {
    cx.stop_propagation();
    cx.emit(Aviso::Cierra);
}

impl Render for Globo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        /// De la hoja a lo que se lee: las letras caen donde el icono de cada renglón.
        const SANGRIA: Pixels = px(10.);
        const CODIGO: Pixels = px(164.);
        let t = cx.t();
        let (dicho, letra_pequena) = explica(&self.como, &self.titulo);
        let hay = que_se_puede(&self.como);
        let renglones: Vec<_> =
            hay.iter().enumerate().map(|(en, (renglon, _))| self.pinta_renglon(en, renglon, cx)).collect();
        let porque = if let Movil::Falla(porque) = &self.como { Some(porque.clone()) } else { None };
        let cuenta = div()
            .v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(7.))
            .child(div().line_height(rems(1.4)).child(dicho))
            .children(porque.map(|porque| div().text_sm().line_height(rems(1.3)).text_color(t.grana()).child(porque)))
            .when(!letra_pequena.is_empty(), |cuenta| {
                cuenta.child(nota(letra_pequena, cx).text_sm().line_height(rems(1.3)))
            });
        hoja(cx)
            .id("globo-movil")
            .max_w(px(460.))
            // Las teclas las recibe la hoja, que se hace pasar por un cuadro de escribir: son las mismas.
            .track_focus(&self.foco)
            .key_context("Input")
            .capture_action(cx.listener(|este, _: &MoveUp, _, cx| este.mueve(true, cx)))
            .capture_action(cx.listener(|este, _: &MoveDown, _, cx| este.mueve(false, cx)))
            .capture_action(cx.listener(|este, _: &Enter, _, cx| este.elige(cx)))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| cierra(cx)))
            .capture_action(cx.listener(|_, _: &IndentInline, _, cx| cierra(cx)))
            .capture_action(cx.listener(|_, _: &OutdentInline, _, cx| cierra(cx)))
            .on_mouse_down_out(cx.listener(|este, raton: &MouseDownEvent, _, cx| {
                // Su botón lo cierra él: si no, el mismo toque lo cerraría y lo volvería a abrir.
                if !este.percha.sitio().is_some_and(|sitio| sitio.contains(&raton.position)) {
                    cx.emit(Aviso::Cierra);
                }
            }))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(14.))
                    .px(SANGRIA)
                    .pt(px(8.))
                    .pb(px(10.))
                    .children(self.codigo.as_ref().map(|codigo| codigo.pinta(CODIGO)))
                    .child(cuenta),
            )
            .children(renglones)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Aviso, explica, que_se_puede};
    use crate::motor::Movil;

    fn se_puede(como: &Movil) -> Vec<Aviso> {
        que_se_puede(como).into_iter().map(|(_, pide)| pide).collect()
    }

    #[test]
    fn siempre_hay_una_salida_y_solo_se_comparte_lo_que_hay() {
        assert_eq!(se_puede(&Movil::Apagado), [Aviso::Enciende]);
        assert_eq!(se_puede(&Movil::Falla("x".into())), [Aviso::Enciende]);
        assert_eq!(se_puede(&Movil::Conecta), [Aviso::Apaga]);
        assert_eq!(se_puede(&Movil::Cortado), [Aviso::Apaga]);
        assert_eq!(se_puede(&Movil::Puesto("https://x".into())), [Aviso::Copia, Aviso::Abre, Aviso::Apaga]);
    }

    #[test]
    fn encendido_dice_como_se_llama_en_la_lista_del_movil() {
        assert!(explica(&Movil::Puesto("https://x".into()), "La carta").0.contains("«La carta»"));
    }
}
