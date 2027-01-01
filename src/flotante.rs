// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las piezas de cualquier lista que flota: la hoja, sus renglones, dónde sale y cómo se busca en ella.

use std::ops::Range;
use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::TextareaState;
use gpui_kit::component::{Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::efectos;
use crate::tema::ConTintes as _;

/// Lo que mide de alto un renglón, y el nombre de un grupo.
pub const RENGLON: Pixels = px(32.);
pub const CABECERA: Pixels = px(26.);

/// Lo que deja la hoja por dentro, con su raya, y un renglón antes de su icono.
const MARGEN: f32 = 6.;
const RAYA: f32 = 1.;
const DENTRO: f32 = 10.;

/// Lo que se ve de un renglón.
#[derive(Debug, Clone, PartialEq)]
pub struct Renglon {
    pub icono: IconName,
    /// Vacío si no nombra nada, como «Ver las 18»: entonces solo se lee el detalle.
    pub nombre: SharedString,
    /// Qué trozos del nombre son los que se han escrito: van más gruesos, sin cambiar de color.
    pub letras: Vec<Range<usize>>,
    /// En gris, y es lo único que se recorta.
    pub detalle: SharedString,
    /// A la derecha: una tecla, «Instalar», una cifra.
    pub valor: SharedString,
    /// En las listas de elegir varias. `None` si no se marca.
    pub marcado: Option<bool>,
}

/// La letra de lo que acompaña al nombre, y la de lo que va a la derecha.
const DETALLE: f32 = 0.875;
const VALOR: f32 = 0.75;

/// Lo que mide un icono, y la línea del nombre.
const ICONO: Rems = rems(1.);
const LINEA: Rems = rems(1.6);

/// Una letra más pequeña que la del nombre, bajada lo justo para que pise en su misma línea. Los dos textos
/// van centrados y miden lo mismo de alto: lo que los separa es lo que sube la letra del centro.
fn al_pie(letra: f32) -> Div {
    const SUBE: f32 = 0.378;
    div().relative().top(rems((1. - letra) * SUBE)).text_size(rems(letra))
}

impl Renglon {
    /// En una línea. Si el detalle no cabe se recorta por el final: con `text_ellipsis_start`, por el principio.
    pub fn pinta(&self, elegido: bool, cx: &App) -> Div {
        let detalle = al_pie(DETALLE).flex_auto().min_w_0().overflow_x_hidden().whitespace_nowrap();
        let detalle = detalle.text_color(cx.t().lana_tenue()).child(self.detalle.clone());
        let texto = div()
            .h_flex()
            .gap(px(10.))
            .overflow_x_hidden()
            .when(!self.nombre.is_empty(), |hueco| {
                hueco.child(div().flex_none().max_w_full().truncate().child(self.con_sus_letras()))
            })
            .when(!self.detalle.is_empty(), |hueco| hueco.child(detalle));
        self.fila(texto, elegido, cx).h(RENGLON).text_ellipsis()
    }

    /// Con el detalle debajo y entero, para cuando hay que leerlo antes de elegir.
    pub fn pinta_explicado(&self, elegido: bool, cx: &App) -> Div {
        let detalle = div().text_size(rems(DETALLE)).line_height(rems(1.3)).text_color(cx.t().lana_tenue());
        let texto = div().v_flex().child(self.con_sus_letras()).child(detalle.child(self.detalle.clone()));
        self.fila(texto, elegido, cx).items_start().pt(px(4.)).pb(px(6.))
    }

    fn con_sus_letras(&self) -> StyledText {
        let grueso = HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() };
        StyledText::new(self.nombre.clone())
            .with_highlights(self.letras.iter().map(|letras| (letras.clone(), grueso)))
    }

    /// Lo que se lee, entre el icono y lo que va a la derecha, que se quedan a la altura del nombre.
    fn fila(&self, texto: Div, elegido: bool, cx: &App) -> Div {
        let t = cx.t();
        let tinta = if elegido { t.lana() } else { t.lana_tenue() };
        let a_la_altura = || div().h_flex().flex_none().h(LINEA);
        div()
            .h_flex()
            .flex_none()
            .gap(px(10.))
            .px(px(DENTRO))
            .rounded(crate::tema::esquina(7.))
            .line_height(LINEA)
            .when(elegido, |fila| fila.bg(t.pulsado()))
            .child(a_la_altura().child(Icon::new(self.icono).size(ICONO).flex_none().text_color(tinta)))
            .child(texto.flex_auto().min_w_0())
            .when(!self.valor.is_empty(), |fila| {
                fila.child(al_pie(VALOR).flex_none().text_color(t.lana_tenue()).child(self.valor.clone()))
            })
            .children(self.marcado.map(|si| {
                let marca = || Icon::new(IconName::Check).size(ICONO).text_color(t.azul_letra());
                a_la_altura().w(ICONO).children(si.then(marca))
            }))
    }
}

/// El nombre de un grupo, callado.
pub fn cabecera(nombre: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .h_flex()
        .flex_none()
        .h(CABECERA)
        .pt(px(3.))
        .px(px(DENTRO))
        .text_xs()
        .text_color(cx.t().lana_tenue())
        .child(div().min_w_0().truncate().child(nombre.into()))
}

/// Donde van los renglones. De 420 a 680 px de ancho según lo que lleve, y menos si no hay sitio.
pub fn hoja(cx: &App) -> Div {
    const ESTRECHA: f32 = 420.;
    const ANCHA: f32 = 680.;
    let t = cx.t();
    div()
        .v_flex()
        .occlude()
        .min_h_0()
        .max_w(px(ANCHA))
        .p(px(MARGEN))
        .rounded(crate::tema::esquina(12.))
        .border_1()
        .border_color(t.hebra_fuerte())
        .bg(t.realce())
        .shadow_lg()
        // Un puntal que no se ve: la abre hasta lo menos que mide y, si no cabe, cede.
        .child(div().flex_none().h_0().w(px(ESTRECHA - 2. * (MARGEN + RAYA))))
}

/// Junto al cursor de un cuadro o a un botón, por encima o por debajo según quepa, y nunca fuera de la
/// ventana, del cuadro en el que se escribe ni de lo que lo contiene: va dentro de `deferred()`, puesto como
/// hijo directo del hueco entero (la conversación, el lanzador). Entra subiendo un poco, una sola vez.
pub struct Junto {
    a: Ancla,
    /// Lo que ya se lleva escrito, que acaba en el cursor: se sale de donde empieza.
    escrito: SharedString,
    /// De qué lados no se pasa, si no son los de su hueco.
    entre: Option<Bounds<Pixels>>,
    por_encima: bool,
    dentro: Option<AnyElement>,
}

enum Ancla {
    Cursor(Entity<TextareaState>),
    Sitio(Bounds<Pixels>),
}

/// Lo que deja entre lo que flota y aquello junto a lo que sale, y hasta los bordes.
const AIRE: Pixels = px(4.);
const BORDE: Pixels = px(8.);

impl Junto {
    pub fn al_cursor(entrada: &Entity<TextareaState>) -> Self {
        Self::junto(Ancla::Cursor(entrada.clone()))
    }

    pub fn a(sitio: Bounds<Pixels>) -> Self {
        Self::junto(Ancla::Sitio(sitio))
    }

    /// Un botón del cuadro de escribir, o de justo encima. Sale del borde que tenga debajo y no se pasa de los lados:
    /// así no tapa los demás botones ni al lobo, que se asoma por detrás.
    pub fn al_cuadro(boton: Bounds<Pixels>, cuadro: Bounds<Pixels>) -> Self {
        Self { entre: Some(cuadro), ..Self::a(hasta_el_borde(boton, cuadro)) }
    }

    fn junto(a: Ancla) -> Self {
        Self { a, escrito: "".into(), entre: None, por_encima: false, dentro: None }
    }

    /// No donde está el cursor, sino donde empieza lo que se está escribiendo.
    pub fn desde(self, escrito: impl Into<SharedString>) -> Self {
        Self { escrito: escrito.into(), ..self }
    }

    /// Lo prefiere arriba; si no cabe, abajo.
    pub fn por_encima(self) -> Self {
        Self { por_encima: true, ..self }
    }

    pub fn con(self, dentro: impl IntoElement) -> Self {
        Self { dentro: Some(dentro.into_any_element()), ..self }
    }

    /// Dónde está ahora mismo aquello junto a lo que sale, y lo que puede ocupar.
    fn sitio(&self, hueco: Bounds<Pixels>, window: &Window, cx: &App) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
        let ventana = window.viewport_size();
        match &self.a {
            Ancla::Sitio(sitio) => {
                let cabe = self.entre.map(|lados| donde_cabe(lados.left(), lados.right(), ventana));
                Some((*sitio, cabe.unwrap_or_else(|| en_su_hueco(hueco, ventana))))
            }
            Ancla::Cursor(entrada) => {
                /// El icono de cada renglón cae debajo de la primera letra, y los bordes, en los del cuadro.
                const SANGRIA: Pixels = px(RAYA + MARGEN + DENTRO);
                let cursor = entrada.read(cx).prepaint_caret_geometry()?;
                let cuadro = cursor.input_bounds();
                let linea = cursor.cursor_bounds().origin.y + cursor.scroll_offset().y;
                // Una palabra partida en dos líneas empieza en la de arriba.
                let empieza = cursor.cursor_bounds().origin.x - ancho_en_un_cuadro(&self.escrito, window);
                let izquierda = empieza.max(cuadro.left()) - SANGRIA;
                let (arriba, abajo) = (desde_donde_sube(linea, cuadro.top()), linea + cursor.line_height());
                let junto = Bounds::from_corners(point(izquierda, arriba), point(izquierda, abajo));
                Some((junto, donde_cabe(cuadro.left() - SANGRIA, cuadro.right() + SANGRIA, ventana)))
            }
        }
    }
}

/// Lo que sale por encima se apoya en el borde del cuadro si está cerca: así no tapa lo que ya se ha escrito. En un
/// texto largo eso ya quedaría lejos del cursor, y sale justo encima de su línea.
fn desde_donde_sube(linea: Pixels, cuadro: Pixels) -> Pixels {
    const CERCA: Pixels = px(60.);
    /// De la primera línea al borde.
    const LABIO: Pixels = px(15.);
    if linea - cuadro < CERCA { linea.min(cuadro) - LABIO } else { linea }
}

/// El botón, alargado hasta donde empieza lo que cuelga de él. Si está por encima del cuadro, lo que sale ocupa el
/// sitio del cuadro desde su mismo borde; si está dentro, sale por debajo.
fn hasta_el_borde(boton: Bounds<Pixels>, cuadro: Bounds<Pixels>) -> Bounds<Pixels> {
    let borde = if boton.top() < cuadro.top() { cuadro.top() - AIRE } else { cuadro.bottom() };
    Bounds::from_corners(boton.origin, point(boton.right(), borde))
}

/// El tamaño de la letra de los cuadros de escribir, que es el del `Textarea`.
pub const LETRA_DEL_CUADRO: Rems = rems(1.2);
/// Y lo que hay de un renglón al siguiente.
pub const LINEA_DEL_CUADRO: Rems = rems(1.65);

pub fn ancho_en_un_cuadro(texto: &SharedString, window: &Window) -> Pixels {
    let letra = LETRA_DEL_CUADRO.to_pixels(window.rem_size());
    window.text_system().shape_line(texto.clone(), letra, &[window.text_style().to_run(texto.len())], None).width
}

/// Lo que se recuerda mientras está abierto.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Abierto {
    desde: Instant,
    hueco: Bounds<Pixels>,
    junto: Bounds<Pixels>,
    /// Lo más grande que ha sido: por acortarse mientras se escribe no cambia de lado, y no se estrecha.
    mide: Size<Pixels>,
}

impl Abierto {
    /// Mientras se escribe en la misma línea no se mueve de donde salió.
    fn sigue(self, ahora: Self) -> Self {
        let misma_linea = self.junto.top() == ahora.junto.top() && self.junto.bottom() == ahora.junto.bottom();
        let quieto = self.hueco == ahora.hueco && misma_linea && self.junto.left() <= ahora.junto.left();
        Self { junto: if quieto { self.junto } else { ahora.junto }, mide: self.mide.max(&ahora.mide), ..ahora }
    }
}

/// Lo que puede ocupar entre dos lados: a lo alto, la ventana entera.
fn donde_cabe(izquierda: Pixels, derecha: Pixels, ventana: Size<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(
        point(izquierda.max(BORDE), BORDE),
        point(derecha.min(ventana.width - BORDE), ventana.height - BORDE),
    )
}

fn en_su_hueco(hueco: Bounds<Pixels>, ventana: Size<Pixels>) -> Bounds<Pixels> {
    // Más estrecho que una columna no es un hueco: es que lo han metido en un trozo de una barra.
    const COLUMNA: Pixels = px(280.);
    if hueco.size.width < COLUMNA {
        return donde_cabe(px(0.), ventana.width, ventana);
    }
    donde_cabe(hueco.left() + BORDE, hueco.right() - BORDE, ventana)
}

/// Dónde cae y cuánto puede medir de alto. `alto` es lo más alto que llega a ser, y decide el lado.
fn coloca(
    junto: Bounds<Pixels>,
    cabe: Bounds<Pixels>,
    mide: Size<Pixels>,
    alto: Pixels,
    por_encima: bool,
) -> Bounds<Pixels> {
    let encima = junto.top() - AIRE - cabe.top();
    let debajo = cabe.bottom() - junto.bottom() - AIRE;
    let (suyo, otro) = if por_encima { (encima, debajo) } else { (debajo, encima) };
    // Solo cambia de lado si en el suyo no cabe y en el otro hay más sitio.
    let arriba = por_encima != (alto > suyo && otro > suyo);
    let alto = mide.height.min(if arriba { encima } else { debajo }).max(px(0.));
    let y = if arriba { junto.top() - AIRE - alto } else { junto.bottom() + AIRE };
    let x = junto.left().min(cabe.right() - mide.width).max(cabe.left());
    Bounds::new(point(x, y), size(mide.width, alto))
}

impl Element for Junto {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(("junto", matches!(self.a, Ancla::Cursor(_)) as usize).into())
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
        // No ocupa sitio: se extiende por su hueco solo para saber cuánto mide.
        let estilo = Style { position: Position::Absolute, inset: Edges::all(px(0.).into()), ..Default::default() };
        (window.request_layout(estilo, [], cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        hueco: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // Aquí ya se sabe dónde está el cursor en este mismo fotograma: `deferred()` va lo último.
        let (Some(id), Some(dentro)) = (id, self.dentro.take()) else { return };
        let Some((junto, cabe)) = self.sitio(hueco, window, cx) else { return };
        const ENTRA: f32 = 0.16;
        const SUBE: f32 = 4.;
        let de_alto = |alto: Pixels| size(cabe.size.width.into(), alto.into());
        let caja = window.with_element_state(id, |antes: Option<Abierto>, window| {
            let desde = antes.map_or_else(Instant::now, |antes| antes.desde);
            let llega = if cx.reduce_motion() { 1. } else { efectos::frena(desde.elapsed().as_secs_f32() / ENTRA) };
            if llega < 1. {
                window.request_animation_frame();
            }
            let ancho = antes.map_or(px(0.), |antes| antes.mide.width);
            let caja = div().v_flex().min_w(ancho.min(cabe.size.width)).max_w_full().max_h_full();
            let mut caja = caja.opacity(llega).child(dentro).into_any_element();
            let mide = caja.layout_as_root(de_alto(cabe.size.height), window, cx);
            let ahora = Abierto { desde, hueco, junto, mide };
            let ahora = antes.map_or(ahora, |antes| antes.sigue(ahora));
            let sitio = coloca(ahora.junto, cabe, mide, ahora.mide.height, self.por_encima);
            if sitio.size.height < mide.height {
                caja.layout_as_root(de_alto(sitio.size.height), window, cx);
            }
            caja.prepaint_at(sitio.origin + point(px(0.), px(SUBE * (1. - llega))), window, cx);
            (caja, ahora)
        });
        self.dentro = Some(caja);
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
        if let Some(caja) = &mut self.dentro {
            caja.paint(window, cx);
        }
    }
}

/// Lo bien que casa lo que se ha escrito con un nombre, y qué trozos del nombre son.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Encaje {
    pub puntos: i32,
    pub letras: Vec<Range<usize>>,
}

/// Una letra sin mayúscula ni acento, que buscando no se ponen.
pub fn llana(letra: char) -> char {
    match letra.to_lowercase().next().unwrap_or(letra) {
        'á' | 'à' => 'a',
        'é' | 'è' => 'e',
        'í' => 'i',
        'ó' | 'ò' => 'o',
        'ú' | 'ü' => 'u',
        otra => otra,
    }
}

pub fn llano(texto: &str) -> String {
    texto.chars().map(llana).collect()
}

/// Las letras en orden aunque no vayan seguidas, sin mayúsculas ni acentos. Más puntos si es el
/// principio, si empieza palabra y si van seguidas; a igualdad, el nombre más corto.
pub fn encaja(pide: &str, nombre: &str) -> Option<Encaje> {
    const SUELTA: i32 = 10;
    const SEGUIDA: i32 = 60;
    const EMPIEZA: i32 = 40;
    /// Peor que cualquier colocación de verdad, y lejos de desbordarse.
    const NADA: i32 = i32::MIN / 2;

    let pide: Vec<char> = pide.chars().filter(|letra| !letra.is_whitespace()).map(llana).collect();
    if pide.is_empty() {
        return Some(Encaje::default());
    }
    let letras: Vec<(usize, char)> = nombre.char_indices().collect();
    let mut quedan = pide.iter().peekable();
    for (_, letra) in &letras {
        quedan.next_if(|pedida| **pedida == llana(*letra));
    }
    if quedan.peek().is_some() {
        return None;
    }

    // De todas las formas de colocarlas, la que más puntos da. `vienen` dice, para cada letra pedida y
    // cada sitio, dónde iba la anterior.
    let cuantas = letras.len();
    let mut puntos: Vec<i32> = vec![NADA; cuantas];
    let mut vienen: Vec<usize> = vec![0; cuantas * pide.len()];
    for (fila, pedida) in pide.iter().enumerate() {
        let mut nuevos = vec![NADA; cuantas];
        // Lo mejor que se trae desde más atrás: pierde un punto por cada letra que se salta.
        let (mut lejos, mut de) = (NADA, 0);
        for (ix, (_, letra)) in letras.iter().enumerate() {
            if llana(*letra) == *pedida {
                let pegada = ix.checked_sub(1).map_or(NADA, |antes| puntos[antes] + SEGUIDA);
                let (trae, desde) = match fila {
                    0 => (SUELTA, ix),
                    _ if pegada >= lejos + SUELTA => (pegada, ix - 1),
                    _ => (lejos + SUELTA, de),
                };
                let principio = if ix == 0 { EMPIEZA } else { 0 };
                nuevos[ix] = trae + principio + if empieza_palabra(&letras, ix) { EMPIEZA } else { 0 };
                vienen[fila * cuantas + ix] = desde;
            }
            lejos -= 1;
            if puntos[ix] > lejos {
                (lejos, de) = (puntos[ix], ix);
            }
        }
        puntos = nuevos;
    }

    let mejor = (0..cuantas).max_by_key(|ix| (puntos[*ix], std::cmp::Reverse(*ix)))?;
    let mut sitios = vec![mejor];
    for fila in (1..pide.len()).rev() {
        sitios.push(vienen[fila * cuantas + sitios[sitios.len() - 1]]);
    }
    sitios.reverse();
    Some(Encaje { puntos: puntos[mejor] - (cuantas - pide.len()) as i32, letras: trozos(&letras, &sitios) })
}

fn empieza_palabra(letras: &[(usize, char)], ix: usize) -> bool {
    let Some(antes) = ix.checked_sub(1).map(|antes| letras[antes].1) else { return true };
    !antes.is_alphanumeric() || (antes.is_lowercase() && letras[ix].1.is_uppercase())
}

/// Los sitios de las letras, en trozos del nombre: las que van seguidas, en uno solo.
fn trozos(letras: &[(usize, char)], sitios: &[usize]) -> Vec<Range<usize>> {
    let mut trozos: Vec<Range<usize>> = vec![];
    for sitio in sitios {
        let (desde, letra) = letras[*sitio];
        let hasta = desde + letra.len_utf8();
        match trozos.last_mut() {
            Some(ultimo) if ultimo.end == desde => ultimo.end = hasta,
            _ => trozos.push(desde..hasta),
        }
    }
    trozos
}

#[cfg(test)]
mod pruebas {
    use std::time::Instant;

    use gpui_kit::{Bounds, Pixels, point, px, size};

    use super::{Abierto, coloca, desde_donde_sube, donde_cabe, en_su_hueco, encaja, hasta_el_borde, llano};

    /// Lo que casa, con las letras de otro sitio entre corchetes.
    fn marca(pide: &str, nombre: &str) -> Option<String> {
        let encaje = encaja(pide, nombre)?;
        let mut dicho = nombre.to_string();
        for letras in encaje.letras.iter().rev() {
            dicho.insert(letras.end, ']');
            dicho.insert(letras.start, '[');
        }
        Some(dicho)
    }

    fn gana(pide: &str, mejor: &str, peor: &str) {
        let puntos = |nombre| encaja(pide, nombre).unwrap_or_else(|| panic!("{pide} no casa con {nombre}")).puntos;
        assert!(puntos(mejor) > puntos(peor), "{pide}: {mejor} {} y {peor} {}", puntos(mejor), puntos(peor));
    }

    #[test]
    fn casa_sin_mayusculas_ni_acentos_y_en_orden() {
        assert_eq!(marca("navegacion", "Arreglar la navegación").as_deref(), Some("Arreglar la [navegación]"));
        assert_eq!(marca("AÑO", "mi año").as_deref(), Some("mi [año]"));
        assert_eq!(marca("opus 5", "Opus 5.6").as_deref(), Some("[Opus] [5].6"));
        assert_eq!(marca("sum", "resumen").as_deref(), Some("re[sum]en"));
        assert_eq!(marca("mus", "resumen"), None);
        assert_eq!(marca("resumenes", "resumen"), None);
        assert_eq!(llano("Árbol ÚTIL"), "arbol util");
    }

    #[test]
    fn sin_nada_escrito_casa_todo_y_no_marca_nada() {
        assert_eq!(marca("", "lo que sea").as_deref(), Some("lo que sea"));
        assert_eq!(marca(" ", "").as_deref(), Some(""));
        assert_eq!(marca("a", ""), None);
    }

    #[test]
    fn de_todas_las_formas_marca_la_que_mejor_se_lee() {
        assert_eq!(marca("abkit", "apps/ABKit").as_deref(), Some("apps/[ABKit]"));
        assert_eq!(marca("cr", "secret code-review").as_deref(), Some("secret [c]ode-[r]eview"));
        assert_eq!(marca("ap", "taparAbrePaleta").as_deref(), Some("tapar[A]bre[P]aleta"));
        assert_eq!(marca("tema", "teatro/mi_tema.rs").as_deref(), Some("teatro/mi_[tema].rs"));
    }

    #[test]
    fn primero_lo_que_empieza_asi_y_luego_lo_que_lo_lleva_seguido() {
        gana("mod", "modelo", "camodor");
        gana("cr", "cron", "code-review");
        gana("cr", "code-review", "secreto");
        gana("rev", "code-review", "recitativo");
        gana("view", "review", "code-review");
        gana("panadero", "panadero", "panaderos");
    }

    fn caja(x: f32, y: f32, ancho: f32, alto: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(ancho), px(alto)))
    }

    /// Dónde cae algo de 420 por `alto` junto a un renglón que está en `x`, `y`.
    fn cae(x: f32, y: f32, alto: f32, por_encima: bool) -> Bounds<Pixels> {
        let cabe = en_su_hueco(caja(500., 40., 700., 900.), size(px(1500.), px(950.)));
        coloca(caja(x, y, 0., 20.), cabe, size(px(420.), px(alto)), px(alto), por_encima)
    }

    #[test]
    fn sale_donde_se_prefiere_y_si_no_cabe_al_otro_lado() {
        assert_eq!(cae(600., 500., 300., true), caja(600., 196., 420., 300.));
        assert_eq!(cae(600., 500., 300., false), caja(600., 524., 420., 300.));
        assert_eq!(cae(600., 100., 300., true), caja(600., 124., 420., 300.));
        assert_eq!(cae(600., 800., 300., false), caja(600., 496., 420., 300.));
    }

    #[test]
    fn si_no_cabe_en_ninguno_se_queda_donde_hay_mas_sitio_y_se_acorta() {
        assert_eq!(cae(600., 600., 900., true), caja(600., 8., 420., 588.));
        assert_eq!(cae(600., 300., 900., true), caja(600., 324., 420., 618.));
    }

    #[test]
    fn no_se_sale_de_su_hueco_por_los_lados() {
        assert_eq!(cae(1100., 500., 300., true).right(), px(1192.));
        assert_eq!(cae(480., 500., 300., true).left(), px(508.));
        // Más ancha que el hueco no puede ser, pero un trozo de barra no es un hueco.
        let ventana = size(px(1500.), px(950.));
        assert_eq!(en_su_hueco(caja(500., 40., 300., 900.), ventana).size.width, px(284.));
        assert_eq!(en_su_hueco(caja(500., 40., 120., 30.), ventana).size.width, px(1484.));
        // Ni aunque el cuadro llegue a los bordes de la ventana.
        assert_eq!(donde_cabe(px(-3.), px(1503.), ventana), caja(8., 8., 1484., 934.));
    }

    #[test]
    fn lo_de_un_boton_del_cuadro_sale_de_su_borde_y_no_se_pasa_de_los_lados() {
        let (ventana, cuadro) = (size(px(1500.), px(950.)), caja(560., 255., 636., 112.));
        let sale = |boton, ancho| {
            let cabe = donde_cabe(cuadro.left(), cuadro.right(), ventana);
            coloca(hasta_el_borde(boton, cuadro), cabe, size(px(ancho), px(300.)), px(300.), false)
        };
        // Uno de encima, pegado a la izquierda, y otro que se pasaría por la derecha.
        assert_eq!(sale(caja(560., 210., 177., 30.), 420.), caja(560., 255., 420., 300.));
        assert_eq!(sale(caja(836., 210., 84., 30.), 542.), caja(654., 255., 542., 300.));
        // Uno de dentro.
        assert_eq!(sale(caja(646., 337., 125., 23.), 476.), caja(646., 371., 476., 300.));
    }

    #[test]
    fn por_encima_se_apoya_en_el_cuadro_si_lo_tiene_cerca() {
        let sube = |linea: f32| desde_donde_sube(px(linea), px(500.));
        assert_eq!((sube(500.), sube(519.), sube(538.)), (px(485.), px(485.), px(485.)));
        // En un texto largo se quedaría lejos de lo que se escribe.
        assert_eq!(sube(576.), px(576.));
        // Si el cuadro corre por dentro, la línea puede asomar a medias.
        assert_eq!(sube(495.), px(480.));
    }

    #[test]
    fn mientras_se_escribe_no_se_mueve_ni_cambia_de_lado() {
        let sale = Abierto {
            desde: Instant::now(),
            hueco: caja(0., 0., 700., 900.),
            junto: caja(100., 200., 0., 20.),
            mide: size(px(680.), px(280.)),
        };
        let escribe = Abierto { junto: caja(140., 200., 0., 20.), mide: size(px(420.), px(44.)), ..sale };
        assert_eq!(sale.sigue(escribe), sale);
        // En otra línea, o si la ventana cambia, va detrás del cursor.
        for baja in [caja(140., 220., 0., 20.), caja(140., 200., 0., 40.)] {
            assert_eq!(sale.sigue(Abierto { junto: baja, ..sale }).junto, baja);
        }
        let otra = Abierto { hueco: caja(0., 0., 600., 900.), ..escribe };
        assert_eq!(sale.sigue(otra).junto, escribe.junto);
    }
}
