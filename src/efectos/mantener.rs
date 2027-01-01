// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! Un botón que hay que mantener apretado (de «HoldButton»).

use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::*;

use crate::piezas::Pulsable as _;
use crate::tema::ConTintes as _;

/// Se va llenando y, si se suelta antes de tiempo, no pasa nada: para lo que no se puede deshacer.
#[derive(IntoElement)]
pub struct Mantener {
    id: ElementId,
    nombre: SharedString,
    al_llenarse: Rc<dyn Fn(&mut Window, &mut App)>,
}

struct Apretado {
    foco: FocusHandle,
    desde: Option<Instant>,
    /// Por dónde iba al soltarlo, y cuándo.
    soltado: Option<(f32, Instant)>,
    /// Si la ventana estaba delante al empezar: si deja de estarlo a medias, no cuenta.
    delante: bool,
}

/// Cuánto lleva lleno, de 0 a 1: sube seguido mientras se aprieta y, al soltarlo, se vacía deprisa.
fn lleno(desde: Option<Instant>, soltado: Option<(f32, Instant)>, ahora: Instant) -> f32 {
    let parte = |desde: Instant, tarda: f32| (ahora.duration_since(desde).as_secs_f32() / tarda).min(1.);
    match (desde, soltado) {
        (Some(desde), _) => parte(desde, 0.9),
        (None, Some((iba, cuando))) => iba * (1. - parte(cuando, 0.2)).powi(3),
        _ => 0.,
    }
}

impl Apretado {
    fn lleno(&self, ahora: Instant) -> f32 {
        lleno(self.desde, self.soltado, ahora)
    }

    fn empieza(&mut self, delante: bool) {
        if self.desde.is_none() {
            (self.desde, self.soltado, self.delante) = (Some(Instant::now()), None, delante);
        }
    }

    fn suelta(&mut self) {
        let ahora = Instant::now();
        if self.desde.is_some() {
            self.soltado = Some((self.lleno(ahora), ahora));
            self.desde = None;
        }
    }
}

impl Mantener {
    pub fn nuevo(
        id: impl Into<ElementId>,
        nombre: impl Into<SharedString>,
        al_llenarse: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self { id: id.into(), nombre: nombre.into(), al_llenarse: Rc::new(al_llenarse) }
    }
}

impl RenderOnce for Mantener {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.t();
        let estado = window.use_keyed_state(self.id.clone(), cx, |_, cx| Apretado {
            foco: cx.focus_handle().tab_stop(true),
            desde: None,
            soltado: None,
            delante: false,
        });
        let foco = estado.read(cx).foco.clone();
        let se_ha_ido = !foco.is_focused(window) || (estado.read(cx).delante && !window.is_window_active());
        if estado.read(cx).desde.is_some() && se_ha_ido {
            estado.update(cx, |estado, _| estado.suelta());
        }
        let ahora = Instant::now();
        let (lleno, apretado) = (estado.read(cx).lleno(ahora), estado.read(cx).desde);
        if apretado.is_some() && lleno >= 1. {
            estado.update(cx, |estado, _| (estado.desde, estado.soltado) = (None, None));
            let al_llenarse = self.al_llenarse.clone();
            window.defer(cx, move |window, cx| al_llenarse(window, cx));
        }
        if apretado.is_some() || lleno > 0. {
            window.request_animation_frame();
        }

        let quieto = cx.reduce_motion();
        let vaiven = apretado.map_or(0., |desde| ahora.duration_since(desde).as_secs_f32());
        let color = t.azul();
        let relleno = canvas(
            |_, _, _| {},
            move |zona, _, window, _| {
                if lleno > 0. {
                    llena(zona, lleno, if quieto { 0. } else { 3. }, vaiven, color, window);
                }
            },
        );
        let avisa = |hace: fn(&mut Apretado, bool)| {
            let estado = estado.clone();
            move |window: &mut Window, cx: &mut App| {
                let delante = window.is_window_active();
                estado.update(cx, |estado, cx| {
                    hace(estado, delante);
                    cx.notify();
                });
            }
        };
        let empieza = avisa(Apretado::empieza);
        let suelta = avisa(|estado, _| estado.suelta());
        let letra = |color: Hsla| div().px_2p5().h_full().flex().items_center().whitespace_nowrap().text_color(color);
        div()
            .id(self.id)
            .pulsable(self.nombre.clone())
            .track_focus(&foco)
            .relative()
            .flex_none()
            .h_6()
            .text_sm()
            .rounded(crate::tema::esquina(7.))
            .border_1()
            .border_color(t.azul_letra().opacity(0.45))
            .cursor_pointer()
            .hover(|s| s.bg(t.pulsado()))
            .focus_visible(|s| s.border_2())
            .child(relleno.absolute().inset_0())
            .child(letra(t.lana()).child(self.nombre.clone()))
            // Encima del azul, la letra va en blanco: es la misma, vista solo por donde ya está lleno.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(relative(lleno))
                    .overflow_hidden()
                    .child(letra(t.sobre_azul()).child(self.nombre)),
            )
            .on_mouse_down(MouseButton::Left, {
                let empieza = empieza.clone();
                move |_, window, cx| {
                    // Si alrededor se puede marcar, que no se quede él con el teclado: al perderlo, esto se suelta.
                    cx.stop_propagation();
                    window.focus(&foco, cx);
                    empieza(window, cx);
                }
            })
            .on_mouse_up(MouseButton::Left, { let suelta = suelta.clone(); move |_, window, cx| suelta(window, cx) })
            .on_mouse_up_out(MouseButton::Left, { let suelta = suelta.clone(); move |_, window, cx| suelta(window, cx) })
            .on_hover({
                let suelta = suelta.clone();
                move |dentro, window, cx| {
                    if !dentro {
                        suelta(window, cx);
                    }
                }
            })
            .on_key_down(move |tecla, window, cx| {
                if matches!(tecla.keystroke.key.as_str(), "enter" | "space") && !tecla.keystroke.modifiers.modified() {
                    if !tecla.is_held {
                        empieza(window, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .on_key_up(move |_, window, cx| suelta(window, cx))
    }
}

/// El azul que va entrando por la izquierda, con el borde ondulado como una hebra.
fn llena(zona: Bounds<Pixels>, lleno: f32, ola: f32, vaiven: f32, color: Hsla, window: &mut Window) {
    const PASOS: usize = 16;
    let (ancho, alto) = (f32::from(zona.size.width), f32::from(zona.size.height));
    let esquina = 6f32.min(alto / 2.);
    let en = |x: f32, y: f32| zona.origin + point(px(x.clamp(0., ancho)), px(y));
    let borde = |y: f32| lleno * (ancho + 2. * ola) - ola + ola * (y / alto * TAU + vaiven * 7.).sin();
    let mut camino = PathBuilder::fill();
    camino.move_to(en(esquina.min(borde(0.)), 0.));
    for paso in 0..=PASOS {
        let y = alto * paso as f32 / PASOS as f32;
        camino.line_to(en(borde(y), y));
    }
    camino.line_to(en(esquina.min(borde(alto)), alto));
    camino.curve_to(en(0., alto - esquina), en(0., alto));
    camino.line_to(en(0., esquina));
    camino.curve_to(en(esquina.min(borde(0.)), 0.), en(0., 0.));
    if let Ok(camino) = camino.build() {
        window.paint_path(camino, color);
    }
}

#[cfg(test)]
mod pruebas {
    use std::time::{Duration, Instant};

    use super::lleno;

    #[test]
    fn se_llena_mientras_se_aprieta_y_se_vacia_al_soltar() {
        let ahora = Instant::now();
        let a_los = |ms| ahora + Duration::from_millis(ms);
        assert_eq!(lleno(None, None, ahora), 0.);
        assert!((lleno(Some(ahora), None, a_los(450)) - 0.5).abs() < 0.01);
        assert_eq!(lleno(Some(ahora), None, a_los(2_000)), 1.);
        assert!(lleno(None, Some((0.5, ahora)), a_los(100)) < 0.1);
        assert_eq!(lleno(None, Some((0.5, ahora)), a_los(200)), 0.);
    }
}
