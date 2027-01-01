// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El globo del medidor: cuánto lleva lleno el chat, qué se puede hacer con eso y desde cuándo avisa.

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::{
    Enter, Escape, IndentInline, MoveDown, MoveLeft, MoveRight, MoveUp, OutdentInline,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::efectos::tendida;
use crate::flotante::{Junto, Renglon, hoja};
use crate::idioma::t;
use crate::lleno::{Lleno, Nivel, Tope};
use crate::piezas::{Pulsable as _, nota};
use crate::selector::Percha;
use crate::tema::ConTintes as _;

/// Lo que tiene que saber del chat.
#[derive(Debug, Clone, Copy)]
pub struct Datos {
    pub lleno: Lleno,
    pub momento: Momento,
    /// Si sabe resumir lo anterior cuando se le pide.
    pub resume: bool,
    /// Si sigue con algo de fondo.
    pub de_fondo: bool,
    /// De lo que leyó la última vez, qué parte tenía ya, si lo dice.
    pub cache: Option<u64>,
    /// Si puede seguir con el contexto limpio. Si no, por qué, cuando sirve de algo saberlo.
    pub limpia: Result<(), &'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Momento {
    /// Desde que empezó no se le ha dicho nada.
    SinHablar,
    /// Está en ello, o te espera.
    Ocupada,
    Quieta,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AvisoGlobo {
    DeNuevo,
    Resume,
    Limpia,
    Cierra,
}

/// Lo que se explica, en una frase o dos.
fn explica(datos: &Datos) -> &'static str {
    match datos.momento {
        Momento::SinHablar if datos.lleno.lleva == 0 => t!("Está vacío: aún no habéis hablado."),
        Momento::SinHablar => t!("Aún no habéis hablado: lo que lleva son sus instrucciones y sus herramientas."),
        Momento::Ocupada => t!("Cuando acabe lo que está haciendo, aquí podrás empezar de nuevo."),
        Momento::Quieta => {
            t!("Una ficha es un trozo de palabra. Con cada mensaje lo vuelve a leer todo: cuanto más lleva, más gasta.")
        }
    }
}

fn que_se_puede(datos: &Datos) -> Vec<(Renglon, AvisoGlobo)> {
    let renglon = |icono, nombre: &'static str, detalle: &'static str| Renglon {
        icono,
        nombre: nombre.into(),
        letras: vec![],
        detalle: detalle.into(),
        valor: "".into(),
        marcado: None,
    };
    let limpia = |detalle| (renglon(IconName::Sparkles, t!("Seguir con el contexto limpio"), detalle), AvisoGlobo::Limpia);
    if datos.momento != Momento::Quieta {
        let a_mitad = (datos.momento == Momento::Ocupada && datos.limpia.is_ok())
            .then(|| limpia(t!("Para en un buen sitio, escribe una nota y sigue con lo que hacía.")));
        return a_mitad.into_iter().collect();
    }
    let olvida = if datos.de_fondo {
        t!("Se olvida de lo hablado y para lo que sigue de fondo. Lo de arriba lo sigues viendo.")
    } else {
        t!("Se olvida de lo hablado. Lo de arriba lo sigues viendo.")
    };
    let mut hay = vec![(renglon(IconName::RotateCcw, t!("Empezar de nuevo aquí"), olvida), AvisoGlobo::DeNuevo)];
    if datos.resume {
        let detalle = t!("Cambia lo hablado por un resumen. Tarda un poco.");
        hay.push((renglon(IconName::FoldVertical, t!("Resumir y seguir"), detalle), AvisoGlobo::Resume));
    }
    if datos.limpia.is_ok() {
        hay.push(limpia(t!("Escribe una nota de lo hablado y sigue solo con ella. Luego puedes volver.")));
    }
    hay
}

pub struct Globo {
    datos: Datos,
    foco: FocusHandle,
    /// Por qué renglón se va.
    en: usize,
    percha: Percha,
    _al_irse: Subscription,
}

impl EventEmitter<AvisoGlobo> for Globo {}

impl Focusable for Globo {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Globo {
    pub fn nuevo(datos: Datos, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        // El teclado se ha ido a otra parte.
        let _al_irse = cx.on_blur(&foco, window, |_, _, cx| cx.emit(AvisoGlobo::Cierra));
        Self { datos, foco, en: 0, percha: Percha::default(), _al_irse }
    }

    pub fn percha(&self) -> Percha {
        self.percha.clone()
    }

    /// Con lo que lleve ahora mismo. En el primer fotograma no sale: aún no se sabe dónde está su botón.
    pub fn flota(este: &Entity<Self>, datos: Datos, cx: &mut App) -> Option<Deferred> {
        este.update(cx, |este, _| este.datos = datos);
        let boton = este.read(cx).percha.sitio()?;
        Some(deferred(Junto::a(boton).por_encima().con(este.clone())))
    }

    fn mueve(&mut self, atras: bool, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let ultimo = que_se_puede(&self.datos).len().saturating_sub(1);
        self.en = if atras { self.en.saturating_sub(1) } else { (self.en + 1).min(ultimo) };
        cx.notify();
    }

    fn elige(&mut self, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if let Some((_, pide)) = que_se_puede(&self.datos).get(self.en) {
            cx.emit(*pide);
        }
    }

    fn pinta_renglon(&self, en: usize, renglon: &Renglon, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        renglon
            .pinta_explicado(en == self.en, cx)
            .id(("que-hacer", en))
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

/// Vale para todos los chats: el taller lo apunta, y se nota en los que haya abiertos.
fn avisa_al(tope: Tope, cx: &mut App) {
    if tope != Tope::puesto(cx) {
        cx.set_global(tope);
        cx.refresh_windows();
    }
}

fn mueve_el_tope(atras: bool, cx: &mut App) {
    cx.stop_propagation();
    avisa_al(Tope::puesto(cx).siguiente(atras), cx);
}

fn cierra(cx: &mut Context<Globo>) {
    cx.stop_propagation();
    cx.emit(AvisoGlobo::Cierra);
}

/// Lo que mete la hoja por cada lado: la raya de abajo llega hasta el borde.
const MARGEN: Pixels = px(6.);
/// De la hoja a lo que se lee: las letras caen donde el icono de cada renglón.
const SANGRIA: Pixels = px(10.);

/// La hebra tendida, con un nudo donde avisa.
fn hebra(lleno: Lleno, tope: Tope, luz: Hsla, cx: &App) -> impl IntoElement + use<> {
    let floja = cx.t().hebra_fuerte();
    let avisa = tope.0.map(|tope| (f32::from(tope) / 100., if lleno.tanto() >= tope { luz } else { floja }));
    tendida(lleno.parte(), avisa, 10., luz, floja)
}

impl Render for Globo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (t, tope, lleno) = (cx.t(), Tope::puesto(cx), self.datos.lleno);
        let nivel = lleno.nivel(tope);
        let bien = nivel == Nivel::Bien;
        let (luz, letra) = if bien { (t.lana_media(), t.lana()) } else { (t.azul(), t.azul_letra()) };
        let hay = que_se_puede(&self.datos);
        let renglones: Vec<_> =
            hay.iter().enumerate().map(|(en, (renglon, _))| self.pinta_renglon(en, renglon, cx)).collect();
        let cifras = div()
            .h_flex()
            .justify_between()
            .gap(px(12.))
            .child(div().min_w_0().truncate().child(lleno.en_fichas()))
            .child(div().flex_none().text_color(letra).child(format!("{} %", lleno.tanto())));
        let cuenta = div()
            .v_flex()
            .flex_none()
            .gap(px(7.))
            .px(SANGRIA)
            .pt(px(6.))
            .pb(px(8.))
            .children(lleno.aviso(nivel).map(|dicho| div().text_color(letra).child(dicho)))
            .child(cifras)
            .child(hebra(lleno, tope, luz, cx))
            .child(nota(explica(&self.datos), cx).text_sm().line_height(rems(1.3)))
            .children(self.datos.cache.map(|tanto| {
                let dicho = t!("Caché {tanto} %: esa parte ya la tenía leída, y le cuesta mucho menos.");
                nota(dicho, cx).text_sm().line_height(rems(1.3))
            }))
            .children(self.datos.limpia.err().filter(|porque| !porque.is_empty()).map(|porque| {
                nota(porque, cx).text_sm().line_height(rems(1.3))
            }));
        let puesto = |(en, uno): (usize, &Tope)| {
            let (uno, aqui) = (*uno, *uno == tope);
            div()
                .id(("avisa", en))
                .pulsable(uno.nombre())
                .px(px(8.))
                .py(px(2.))
                .rounded(crate::tema::esquina(7.))
                .cursor_pointer()
                .whitespace_nowrap()
                .text_color(if aqui { t.lana() } else { t.lana_tenue() })
                .map(|uno| if aqui { uno.bg(t.pulsado()) } else { uno.hover(|uno| uno.text_color(t.lana())) })
                .child(uno.nombre())
                .on_click(move |_, _, cx| avisa_al(uno, cx))
        };
        let pie = div()
            .h_flex()
            .flex_none()
            .flex_wrap()
            .justify_between()
            .gap_x(px(12.))
            .mx(-MARGEN)
            .mb(-MARGEN)
            .mt(px(3.))
            .pl(SANGRIA + MARGEN)
            .pr(px(9.))
            .py(px(7.))
            .border_t_1()
            .border_color(t.hebra())
            .text_sm()
            .child(t!("Cuándo avisa"))
            .child(div().h_flex().children(Tope::TODOS.iter().enumerate().map(puesto)));
        hoja(cx)
            .id("globo")
            .max_w(px(460.))
            // Las teclas las recibe la hoja, que se hace pasar por un cuadro de escribir: son las mismas.
            .track_focus(&self.foco)
            .key_context("Input")
            .capture_action(cx.listener(|este, _: &MoveUp, _, cx| este.mueve(true, cx)))
            .capture_action(cx.listener(|este, _: &MoveDown, _, cx| este.mueve(false, cx)))
            .capture_action(cx.listener(|_, _: &MoveLeft, _, cx| mueve_el_tope(true, cx)))
            .capture_action(cx.listener(|_, _: &MoveRight, _, cx| mueve_el_tope(false, cx)))
            .capture_action(cx.listener(|este, _: &Enter, _, cx| este.elige(cx)))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| cierra(cx)))
            .capture_action(cx.listener(|_, _: &IndentInline, _, cx| cierra(cx)))
            .capture_action(cx.listener(|_, _: &OutdentInline, _, cx| cierra(cx)))
            .on_mouse_down_out(cx.listener(|este, raton: &MouseDownEvent, _, cx| {
                // Su botón lo cierra él: si no, el mismo toque lo cerraría y lo volvería a abrir.
                if !este.percha.sitio().is_some_and(|sitio| sitio.contains(&raton.position)) {
                    cx.emit(AvisoGlobo::Cierra);
                }
            }))
            .child(cuenta)
            .children(renglones)
            .child(pie)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{AvisoGlobo, Datos, Momento, explica, que_se_puede};
    use crate::lleno::Lleno;

    fn datos(momento: Momento) -> Datos {
        let lleno = Lleno::nuevo(76_000, 200_000, true).unwrap();
        Datos { lleno, momento, resume: true, de_fondo: false, cache: None, limpia: Err("") }
    }

    fn se_puede(datos: Datos) -> Vec<AvisoGlobo> {
        que_se_puede(&datos).into_iter().map(|(_, pide)| pide).collect()
    }

    #[test]
    fn solo_se_ofrece_lo_que_esa_ia_sabe_hacer() {
        assert_eq!(se_puede(datos(Momento::Quieta)), [AvisoGlobo::DeNuevo, AvisoGlobo::Resume]);
        assert_eq!(se_puede(Datos { resume: false, ..datos(Momento::Quieta) }), [AvisoGlobo::DeNuevo]);
    }

    #[test]
    fn limpiar_va_lo_ultimo_y_tambien_a_mitad_de_un_encargo() {
        let limpia = |momento| se_puede(Datos { limpia: Ok(()), ..datos(momento) });
        assert_eq!(limpia(Momento::Quieta), [AvisoGlobo::DeNuevo, AvisoGlobo::Resume, AvisoGlobo::Limpia]);
        assert_eq!(limpia(Momento::Ocupada), [AvisoGlobo::Limpia]);
        assert_eq!(limpia(Momento::SinHablar), []);
    }

    #[test]
    fn a_medias_o_sin_haber_hablado_no_hay_nada_que_vaciar_y_se_dice() {
        for momento in [Momento::Ocupada, Momento::SinHablar] {
            assert_eq!(se_puede(datos(momento)), []);
            assert_ne!(explica(&datos(momento)), explica(&datos(Momento::Quieta)));
        }
        let vacio = Datos { lleno: Lleno::nuevo(0, 200_000, true).unwrap(), ..datos(Momento::SinHablar) };
        assert_ne!(explica(&vacio), explica(&datos(Momento::SinHablar)));
    }

    #[test]
    fn si_deja_algo_de_fondo_se_avisa_de_que_se_para() {
        let detalle = |datos: Datos| que_se_puede(&datos)[0].0.detalle.clone();
        assert!(detalle(Datos { de_fondo: true, ..datos(Momento::Quieta) }).contains("de fondo"));
        assert!(!detalle(datos(Momento::Quieta)).contains("de fondo"));
    }
}
