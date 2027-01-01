// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un texto en gris por delante del cursor: cómo sigue lo elegido, o lo que pide una orden.

use gpui_kit::component::input::TextareaState;
use gpui_kit::*;

use crate::flotante::{LETRA_DEL_CUADRO, ancho_en_un_cuadro};
use crate::tema::ConTintes as _;

/// Va dentro de `deferred()`: así, al ponerlo, el cuadro ya sabe dónde tiene el cursor.
pub struct Gris {
    entrada: Entity<TextareaState>,
    texto: SharedString,
    dentro: Option<(AnyElement, ContentMask<Pixels>)>,
}

impl Gris {
    pub fn nuevo(entrada: &Entity<TextareaState>, texto: SharedString) -> Self {
        Self { entrada: entrada.clone(), texto, dentro: None }
    }
}

impl Element for Gris {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let estilo = Style { position: Position::Absolute, ..Default::default() };
        (window.request_layout(estilo, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(sitio) = self.entrada.read(cx).prepaint_caret_geometry() else { return };
        let (cuadro, cursor, alto) = (sitio.input_bounds(), sitio.cursor_bounds(), sitio.line_height());
        // Donde irá de verdad, sin dejar sitio al cursor: así, al ponerlo, no se mueve ni un punto.
        let desde = point(cursor.left(), cursor.center().y + sitio.scroll_offset().y - alto / 2.);
        let queda = cuadro.right() - desde.x;
        // Al final de la línea, o cabe entero o se ve un buen trozo: unas letras sueltas no dicen nada.
        if queda < ancho_en_un_cuadro(&self.texto, window).min(px(50.)) {
            return;
        }
        let mut texto = div()
            .w(queda)
            .truncate()
            .text_size(LETRA_DEL_CUADRO)
            .line_height(alto)
            .text_color(cx.t().lana_tenue())
            .child(self.texto.clone())
            .into_any_element();
        texto.layout_as_root(size(queda.into(), alto.into()), window, cx);
        // Si el cuadro corre por dentro, lo que se sale de él no se ve.
        let mascara = ContentMask { bounds: cuadro };
        window.with_content_mask(Some(mascara.clone()), |window| texto.prepaint_at(desde, window, cx));
        self.dentro = Some((texto, mascara));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((texto, mascara)) = &mut self.dentro {
            window.with_content_mask(Some(mascara.clone()), |window| texto.paint(window, cx));
        }
    }
}
