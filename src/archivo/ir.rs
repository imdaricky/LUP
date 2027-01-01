// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Ir a una línea del archivo: se queda en medio de la pantalla y encendida un momento, para dar con ella.

use std::cell::Cell;
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::{
    EditorState, Escape, Input, InputEvent, InputState, LineDecoration, LineDecorationProvider, RopeExt as _,
};
use gpui_kit::*;

use super::comentario::fila;
use super::punto::{Punto, bytes_de, suelto};
use super::{Archivo, Dentro};
use crate::efectos;
use crate::idioma::t;
use crate::piezas::con_puntos;
use crate::tema::ConTintes as _;

/// Los segundos que se nota, como los mensajes que se encuentran buscando.
const SE_NOTA: f32 = 2.6;
/// Los dibujos que se espera a que el editor ponga la línea: al abrir el archivo aún no se sabe lo que mide.
const ESPERA: u8 = 12;

#[derive(Default)]
pub(super) struct Ida {
    /// A dónde hay que ir en cuanto se haya leído.
    pendiente: Option<Punto>,
    luz: Luz,
    se_apaga: Option<Task<()>>,
    /// El cuadro en el que se escribe la línea.
    cuadro: Option<(Entity<InputState>, Subscription)>,
}

/// Las filas encendidas, y desde cuándo.
#[derive(Clone, Default)]
struct Luz(Rc<Cell<Option<(usize, usize, Instant)>>>);

impl LineDecorationProvider for Luz {
    fn line_decorations(&self, a_la_vista: Range<usize>, cx: &App) -> Vec<LineDecoration> {
        let Some((desde, hasta, cuando)) = self.0.get() else { return vec![] };
        let pasado = cuando.elapsed().as_secs_f32() / SE_NOTA;
        let queda = if cx.reduce_motion() { 1. } else { 1. - efectos::suave((pasado - 0.55) / 0.45) };
        let color = cx.t().azul().opacity(0.22 * queda);
        (desde.max(a_la_vista.start)..(hasta + 1).min(a_la_vista.end))
            .map(|fila| LineDecoration::new(fila).with_background(color))
            .collect()
    }
}

impl Archivo {
    /// Va a ese sitio. Si aún se está leyendo el archivo, cuando se haya leído.
    pub fn ve_a(&mut self, punto: Punto, window: &mut Window, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, .. } = &self.dentro else {
            self.ida.pendiente = Some(punto);
            return;
        };
        let editor = editor.clone();
        let (primera, filas) = editor.update(cx, |editor, cx| {
            let texto = editor.value();
            let marca = bytes_de(&texto, punto);
            let primera = fila(&texto, marca.start);
            editor.set_selected_range(marca, cx);
            (primera, editor.text().lines_len())
        });
        self.enciende(primera..=(punto.hasta - 1).clamp(primera, filas.max(primera + 1) - 1), &editor, cx);
        centra(editor, primera, 0, window);
    }

    /// Se acaba de leer: si había que ir a algún sitio, se va.
    pub(super) fn ya_se_ha_leido(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        let luz = Rc::new(self.ida.luz.clone());
        editor.clone().update(cx, |editor, cx| editor.create_line_decorations_collection(luz, cx));
        self.mira_git(cx);
        if let Some(punto) = self.ida.pendiente.take() {
            self.ve_a(punto, window, cx);
        }
    }

    fn enciende(&mut self, filas: RangeInclusive<usize>, editor: &Entity<EditorState>, cx: &mut Context<Self>) {
        self.ida.luz.0.set(Some((*filas.start(), *filas.end(), Instant::now())));
        let (luz, editor, quieto) = (self.ida.luz.clone(), editor.downgrade(), cx.reduce_motion());
        self.ida.se_apaga = Some(cx.spawn(async move |_, cx| {
            // La luz la pinta el editor, y hay que decirle que vuelva a pintar mientras se va.
            let desde = if quieto { SE_NOTA } else { SE_NOTA * 0.55 };
            cx.background_executor().timer(Duration::from_secs_f32(desde)).await;
            let fin = Instant::now() + Duration::from_secs_f32(SE_NOTA - desde);
            while Instant::now() < fin {
                if editor.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(33)).await;
            }
            luz.0.set(None);
            editor.update(cx, |_, cx| cx.notify()).ok();
        }));
    }

    /// Abre el cuadro en el que se escribe el número de la línea.
    pub(super) fn pide_linea(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        let cuantas = con_puntos(editor.read(cx).text().lines_len() as u64);
        let dice = t!("Ir a la línea, de la 1 a la {cuantas}");
        let cuadro = cx.new(|cx| InputState::new(window, cx).placeholder(dice));
        cuadro.update(cx, |cuadro, cx| cuadro.focus(window, cx));
        let oye = cx.subscribe_in(&cuadro, window, |este, cuadro, suceso: &InputEvent, window, cx| match suceso {
            InputEvent::PressEnter { .. } => {
                let punto = suelto(&cuadro.read(cx).value());
                este.cierra_el_cuadro(window, cx);
                if let Some(punto) = punto {
                    este.ve_a(punto, window, cx);
                }
            }
            InputEvent::Blur => {
                este.ida.cuadro = None;
                cx.notify();
            }
            _ => {}
        });
        self.ida.cuadro = Some((cuadro, oye));
        cx.notify();
    }

    fn cierra_el_cuadro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ida.cuadro = None;
        let foco = self.focus_handle(cx);
        window.focus(&foco, cx);
        cx.notify();
    }

    pub(super) fn cuadro_de_la_linea(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (cuadro, _) = self.ida.cuadro.as_ref()?;
        let t = cx.t();
        let caja = div()
            .w(px(320.))
            .max_w_full()
            .p_1()
            .rounded(crate::tema::esquina(9.))
            .border_1()
            .border_color(t.hebra_fuerte())
            .bg(t.realce())
            .shadow_md()
            .occlude()
            .capture_action(cx.listener(|este, _: &Escape, window, cx| este.cierra_el_cuadro(window, cx)))
            .child(Input::new(cuadro).appearance(false));
        Some(deferred(div().absolute().top_2().left_0().right_0().px_4().h_flex().justify_center().child(caja)))
    }
}

fn centra(editor: Entity<EditorState>, fila: usize, van: u8, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        let puesta = van > 0
            && editor.update(cx, |editor, cx| {
                let Some(renglon) = editor.row_bounds(fila) else { return false };
                let sube = editor.input_bounds().center().y - renglon.center().y;
                editor.set_scroll_y_f64((editor.scroll_y_f64() + f64::from(f32::from(sube))).min(0.), cx);
                true
            });
        if !puesta && van < ESPERA {
            editor.update(cx, |_, cx| cx.notify());
            centra(editor, fila, van + 1, window);
        }
    });
}
