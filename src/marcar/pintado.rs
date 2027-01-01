// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo se pinta un texto que se puede marcar, y qué letra suya hay debajo del ratón.

use std::ops::Range;

use gpui_kit::component::text::{CaretAffinity, TextViewState};
use gpui_kit::*;

use super::Marcado;
use super::texto::{Punto, Sitio, a_la_vista, escrito_en};

/// Un texto en la pantalla, tal como ha quedado en la última pasada.
pub struct Pintado {
    pub sitio: Sitio,
    /// Los bytes del texto entero, que puede no caber o no verse todo.
    pub largo: usize,
    /// La parte que se ve: la lista, o la caja en la que está, tapan lo demás.
    pub a_la_vista: Bounds<Pixels>,
    pub como: Como,
}

pub enum Como {
    /// Una parte del texto entero, desde ese byte.
    Llano { desde: usize, escrito: SharedString, dibujo: TextLayout },
    Formato(Entity<TextViewState>),
}

/// Hasta aquí por encima o por debajo de un renglón sigue siendo ese renglón.
const HOLGURA: Pixels = px(6.);

/// A qué distancia queda un punto de una caja: primero en vertical y luego en horizontal, para que gane el renglón.
pub fn distancia(caja: Bounds<Pixels>, punto: Point<Pixels>) -> (Pixels, Pixels) {
    let fuera = |donde: Pixels, desde: Pixels, hasta: Pixels| (desde - donde).max(donde - hasta).max(Pixels::ZERO);
    (fuera(punto.y, caja.top(), caja.bottom()), fuera(punto.x, caja.left(), caja.right()))
}

/// Lo que hay debajo del ratón: la separación entre letras más cercana y si la letra que se toca es la de antes.
pub struct Toque {
    pub punto: Punto,
    pub la_de_antes: bool,
}

impl Pintado {
    /// Pasar de un texto por arriba o por abajo es llegar a su principio o a su final, aunque una caja con su
    /// propia barra no lo enseñe entero. Menos lo que tapa la lista, que ya se verá al desplazarla.
    pub fn toca(&self, raton: Point<Pixels>, lista: Bounds<Pixels>, cx: &App) -> Option<Toque> {
        let vista = self.a_la_vista;
        let en = |byte| Toque { punto: Punto { sitio: self.sitio, byte }, la_de_antes: byte > 0 };
        if raton.y > vista.bottom() + HOLGURA && (vista.bottom() - lista.bottom()).abs() > px(1.) {
            return Some(en(self.largo));
        }
        if raton.y < vista.top() - HOLGURA && (vista.top() - lista.top()).abs() > px(1.) {
            return Some(en(0));
        }
        let dentro = |donde: Pixels, desde: Pixels, hasta: Pixels| donde.min(hasta - px(1.)).max(desde);
        let mut cerca = raton;
        cerca.y = dentro(raton.y, vista.top(), vista.bottom());
        let (byte, la_de_antes) = match &self.como {
            Como::Llano { desde, escrito, dibujo } => {
                let (visto, la_de_antes) = letra_en(dibujo, cerca);
                (desde + escrito_en(escrito, sin_recortar(visto, &dibujo.text(), escrito)), la_de_antes)
            }
            Como::Formato(estado) => {
                cerca.x = dentro(raton.x, vista.left(), vista.right());
                letra_con_formato(estado.read(cx), cerca)?
            }
        };
        Some(Toque { punto: Punto { sitio: self.sitio, byte }, la_de_antes })
    }
}

fn letra_en(dibujo: &TextLayout, raton: Point<Pixels>) -> (usize, bool) {
    let texto = dibujo.text();
    let byte = match dibujo.index_for_position(raton) {
        Ok(byte) => byte,
        Err(byte) => return (byte.min(texto.len()), raton.x > dibujo.bounds().left()),
    };
    let sigue = texto.ceil_char_boundary(byte + 1);
    let x = |byte| dibujo.position_for_index(byte).map(|sitio| sitio.x);
    match (x(byte), x(sigue)) {
        (Some(desde), Some(hasta)) if raton.x > desde + (hasta - desde) / 2. => (sigue, true),
        _ => (byte, false),
    }
}

/// De un texto que no cabe se ve el principio y unos puntos: pasar de ahí es llegar a su final.
fn sin_recortar(visto: usize, dibujado: &str, escrito: &str) -> usize {
    let entero = a_la_vista(escrito);
    let igual = dibujado.bytes().zip(entero.bytes()).take_while(|(uno, otro)| uno == otro).count();
    if visto > igual { entero.len() } else { visto }
}

/// La librería contesta con un sitio de lo escrito, con sus asteriscos y sus almohadillas: aquí cuenta lo que se ve.
fn letra_con_formato(estado: &TextViewState, raton: Point<Pixels>) -> Option<(usize, bool)> {
    let toca = estado.source_offset_for_point(raton)?;
    let texto = estado.rendered_text();
    let (escrito, byte) = (texto.source(), toca.offset());
    let visto = match toca.affinity() {
        CaretAffinity::Upstream => {
            texto.range_for_source(escrito.floor_char_boundary(byte.saturating_sub(1))..byte)?.end
        }
        CaretAffinity::Downstream => texto.range_for_source(byte..escrito.ceil_char_boundary(byte + 1))?.start,
    };
    let raya = estado.bounds_for_source_offset(byte, toca.affinity());
    Some((visto, raya.is_some_and(|raya| raton.x < raya.left())))
}

/// Cómo se pinta una parte de un texto.
pub type Resalte = (Range<usize>, HighlightStyle);

/// Varias capas en una: donde se pisan, manda la última en lo que diga ella. La librería las quiere por orden y sin que
/// se pisen.
pub fn funde(capas: &[&[Resalte]]) -> Vec<Resalte> {
    let mut bordes: Vec<usize> = capas.iter().copied().flatten().flat_map(|(cual, _)| [cual.start, cual.end]).collect();
    bordes.sort_unstable();
    bordes.dedup();
    let entre = bordes.windows(2).filter_map(|borde| {
        let suyos = capas.iter().copied().flatten().filter(|(cual, _)| cual.start <= borde[0] && borde[1] <= cual.end);
        let como = suyos.map(|(_, como)| *como).reduce(|debajo, encima| debajo.highlight(encima))?;
        Some((borde[0]..borde[1], como))
    });
    entre.collect()
}

/// Un texto que se marca. Ocupa y se parte igual que si se pusiera suelto.
pub struct Texto {
    pub(super) marcado: Marcado,
    pub(super) sitio: Sitio,
    pub(super) largo: usize,
    pub(super) desde: usize,
    pub(super) escrito: SharedString,
    pub(super) dibujo: StyledText,
    pub(super) con_mano: bool,
}

impl Texto {
    /// Si está en algo que se pulsa, el ratón sigue siendo una mano.
    pub fn con_mano(mut self, se_pulsa: bool) -> Self {
        self.con_mano = se_pulsa;
        self
    }
}

impl Element for Texto {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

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
        self.dibujo.request_layout(None, None, window, cx)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        caja: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        self.dibujo.prepaint(None, None, caja, &mut (), window, cx);
        let se_ve = window.content_mask().bounds.intersects(&caja);
        (se_ve && !self.con_mano).then(|| window.insert_hitbox(caja, HitboxBehavior::Normal))
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        caja: Bounds<Pixels>,
        _: &mut (),
        encima: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.dibujo.paint(None, None, caja, &mut (), &mut (), window, cx);
        if let Some(encima) = encima {
            window.set_cursor_style(CursorStyle::IBeam, encima);
        }
        let como = Como::Llano {
            desde: self.desde,
            escrito: self.escrito.clone(),
            dibujo: self.dibujo.layout().clone(),
        };
        self.marcado.se_ha_pintado(self.sitio, self.largo, caja, como, window);
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, FontWeight, HighlightStyle, black, point, px, size, white};

    use super::{distancia, funde, sin_recortar};

    #[test]
    fn lo_marcado_va_encima_de_los_colores_sin_borrar_lo_que_no_dice() {
        let color = |color| HighlightStyle { color: Some(color), ..HighlightStyle::default() };
        let gorda = HighlightStyle { font_weight: Some(FontWeight::BOLD), ..color(black()) };
        let fundido = funde(&[&[(0..4, gorda), (6..8, color(black()))], &[(2..7, color(white()))]]);
        let blanca = HighlightStyle { font_weight: Some(FontWeight::BOLD), ..color(white()) };
        let blanco = color(white());
        assert_eq!(fundido, [(0..2, gorda), (2..4, blanca), (4..6, blanco), (6..7, blanco), (7..8, color(black()))]);
        assert_eq!(funde(&[&[], &[(1..3, gorda)]]), [(1..3, gorda)]);
    }

    #[test]
    fn gana_el_renglon_mas_cercano_y_luego_lo_que_queda_al_lado() {
        let caja = |x, y| Bounds::new(point(px(x), px(y)), size(px(100.), px(20.)));
        let raton = point(px(150.), px(25.));
        assert_eq!(distancia(caja(0., 10.), raton), (px(0.), px(50.)));
        assert_eq!(distancia(caja(140., 40.), raton), (px(15.), px(0.)));
        assert!(distancia(caja(0., 10.), raton) < distancia(caja(140., 40.), raton));
        assert_eq!(distancia(caja(100., 20.), raton), (px(0.), px(0.)));
    }

    #[test]
    fn de_lo_que_no_cabe_se_marca_tambien_lo_que_tapan_los_puntos() {
        assert_eq!(sin_recortar(3, "src/mi…", "src/mi_archivo.rs"), 3);
        assert_eq!(sin_recortar(6, "src/mi…", "src/mi_archivo.rs"), 6);
        assert_eq!(sin_recortar(9, "src/mi…", "src/mi_archivo.rs"), 17);
        assert_eq!(sin_recortar(2, "año", "año"), 2);
        assert_eq!(sin_recortar(5, "    a", "\ta"), 5);
    }
}
