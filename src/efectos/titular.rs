// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! El titular del principio, hecho de arena (de «GradientASCII» y «SplitText» de React Bits): los granos llegan con
//! el viento, se posan en la forma de las letras y siempre se está escapando alguno. Al mandar, el viento se lleva
//! la frase entera.

use std::time::Duration;

use gpui_kit::*;

use super::lobo::azar;
use super::reloj::{self, SeMueve};
use super::{EN_CALMA, suave};
use crate::duna::{Duna, Suelto};
use crate::edicion;
use crate::tema::{ConTintes as _, titular};

/// Las mismas letras que usa la ventana: de aquí sale su forma.
const DE_LUP: &[u8] = include_bytes!("../../recursos/letras/MonaSansDisplaySemiExpanded-Light.ttf");
const DE_MR: &[u8] = include_bytes!("../../recursos/letras/HubotSansExpanded-Light.ttf");

/// Lo más grande y lo más pequeño que puede ser.
const GRANDE: f32 = 96.;
const PEQUENO: f32 = 18.;
/// Las letras grandes van más juntas, en partes de su tamaño.
const JUNTAS: f32 = -0.045;
/// Lo que ocupa de alto, en partes de su tamaño.
const RENGLON: f32 = 1.12;
/// Lo que tarda cada grano en llegar y en irse, en segundos.
const LLEGA: f32 = 1.05;
const SE_VA: f32 = 1.2;
/// Cuántos se escapan por segundo cuando ya está puesto.
const ESCAPAN: f32 = 22.;

pub struct Titular {
    dice: SharedString,
    /// Lo ancho que es el sitio, de la última vez que se colocó.
    cabe: Pixels,
    puesta: Option<Puesta>,
    lleva: f32,
    llegando: bool,
    escapan: Vec<(usize, f32)>,
    /// Los que faltan por soltar, que no siempre es un número entero por paso.
    debe: f32,
    sueltos: u64,
}

/// La frase ya medida, letra a letra.
struct Puesta {
    origen: Point<Pixels>,
    tamano: Pixels,
    letras: Vec<(FontId, GlyphId, Point<Pixels>)>,
    granos: Vec<Grano>,
    /// Lo que mide cada grano.
    mide: f32,
}

#[derive(Clone, Copy)]
struct Grano {
    x: f32,
    y: f32,
    /// Cuánto espera para salir: el viento entra por la izquierda.
    espera: f32,
    /// De dónde viene, en píxeles.
    desde: (f32, f32),
    brilla: f32,
    vaiven: f32,
}

impl Titular {
    pub fn nuevo(dice: &'static str) -> Self {
        Self {
            dice: dice.into(),
            cabe: px(0.),
            puesta: None,
            lleva: 0.,
            llegando: true,
            escapan: vec![],
            debe: 0.,
            sueltos: 0,
        }
    }

    /// Que vuelva a llegar, como la primera vez.
    pub fn entra(&mut self, cx: &mut Context<Self>) {
        (self.lleva, self.llegando) = (0., !cx.reduce_motion());
        self.escapan.clear();
        reloj::mueve(cx);
    }

    /// Lo alto que es, según lo que quepa. Hasta que se coloca una vez, lo que le tocaría.
    fn alto(&self) -> f32 {
        self.puesta.as_ref().map_or(GRANDE, |puesta| f32::from(puesta.tamano)) * RENGLON
    }

    pub fn en_su_sitio(este: &Entity<Self>, cx: &App) -> impl IntoElement + use<> {
        let (alto, este) = (este.read(cx).alto(), este.clone());
        let coloca = move |caja: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            este.update(cx, |este, cx| este.coloca(caja, window, cx));
            reloj::pon(&este, Self::pinta, window, cx);
        };
        canvas(coloca, |_, _, _, _| {}).flex_none().w_full().h(px(alto))
    }

    fn coloca(&mut self, caja: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.cabe != caja.size.width || self.puesta.is_none() {
            let (antes, cabia) = (self.alto(), self.cabe);
            self.cabe = caja.size.width;
            self.puesta = self.mide(window);
            // Al cambiar de tamaño ya no llega de fuera: está.
            self.llegando &= cabia == px(0.);
            self.escapan.clear();
            if (self.alto() - antes).abs() > 0.5 {
                cx.defer_in(window, |_, _, cx| cx.notify());
            }
        }
        if let Some(puesta) = &mut self.puesta {
            puesta.origen = caja.origin;
        }
    }

    fn mide(&self, window: &Window) -> Option<Puesta> {
        let corre = |tamano: Pixels| {
            let mut letra = font(titular());
            letra.weight = FontWeight::LIGHT;
            let trozo = TextRun {
                len: self.dice.len(),
                font: letra,
                color: black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window.text_system().shape_line(self.dice.clone(), tamano, &[trozo], None)
        };
        let cuantas = self.dice.chars().count() as f32;
        let entera = f32::from(corre(px(GRANDE)).width) + cuantas * JUNTAS * GRANDE;
        let tamano = (GRANDE * f32::from(self.cabe) * 0.985 / entera).clamp(PEQUENO, GRANDE).round();
        let linea = corre(px(tamano));
        let base = (tamano * RENGLON - f32::from(linea.ascent + linea.descent)) / 2. + f32::from(linea.ascent);
        let letras: Vec<_> = linea
            .runs
            .iter()
            .flat_map(|trozo| trozo.glyphs.iter().map(|letra| (trozo.font_id, letra.id, letra.position)))
            .enumerate()
            .map(|(n, (de, cual, en))| (de, cual, point(en.x + px(n as f32 * JUNTAS * tamano), px(base) + en.y)))
            .collect();
        let mide = (tamano / 46.).max(1.).round();
        let granos = siembra(&letras, tamano, mide, f32::from(linea.width));
        Some(Puesta { origen: Point::default(), tamano: px(tamano), letras, granos, mide })
    }

    /// Se los lleva el viento: se los queda la duna, que sigue estando cuando esta pantalla ya no está.
    pub fn vuela(&self, cx: &mut App) {
        let Some(puesta) = self.puesta.as_ref().filter(|_| !cx.reduce_motion()) else { return };
        let (ox, oy) = (f32::from(puesta.origen.x), f32::from(puesta.origen.y));
        let granos = puesta.granos.iter().map(|grano| Suelto {
            desde: (ox + grano.x, oy + grano.y),
            hacia: (-grano.desde.0 * 1.7, -grano.desde.1.abs() * 1.3),
            espera: grano.espera * 0.42,
            dura: SE_VA,
            mide: puesta.mide,
            brilla: grano.brilla,
            vaiven: grano.vaiven,
        });
        Duna::suelta(granos.collect(), cx);
    }

    fn pinta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(puesta) = &self.puesta else { return };
        let t = cx.t();
        let arena: Hsla = t.duna.map_or(t.lana(), |luces| rgb(luces.grano).into());
        let origen = puesta.origen;
        let pon = |x: f32, y: f32, luz: f32, mide: f32, window: &mut Window| {
            let caja = Bounds::new(origen + point(px(x), px(y)), size(px(mide), px(mide)));
            window.paint_quad(fill(caja, arena.opacity(luz)));
        };
        let acaba = LLEGA + 1.3;
        // Cuando ya están casi todos, las letras salen de debajo de ellos.
        let puestas = if self.llegando { suave((self.lleva - acaba + 0.45) / 0.45) } else { 1. };
        if puestas > 0.01 {
            for (de, cual, en) in &puesta.letras {
                window.paint_glyph(origen + *en, *de, *cual, puesta.tamano, t.lana().opacity(puestas)).ok();
            }
        }
        if self.llegando {
            for grano in &puesta.granos {
                let parte = ((self.lleva - grano.espera) / LLEGA).clamp(0., 1.);
                if parte > 0. {
                    let queda = (1. - parte).powi(3);
                    let ondea = (parte * 3.1 + grano.vaiven).sin() * 16. * queda;
                    let (x, y) = (grano.x + grano.desde.0 * queda, grano.y + grano.desde.1 * queda + ondea);
                    pon(x, y, (parte * 2.2).min(1.) * grano.brilla * (1. - puestas), puesta.mide, window);
                }
            }
            return;
        }
        for (cual, parte) in &self.escapan {
            let Some(grano) = puesta.granos.get(*cual) else { continue };
            let va = parte * parte;
            let (x, y) = (grano.x - grano.desde.0 * va * 0.8, grano.y - grano.desde.1.abs() * va * 0.5);
            pon(x, y, (1. - parte) * 0.75 * (parte * 6.).min(1.), (puesta.mide * 0.8).max(1.), window);
        }
    }
}

impl SeMueve for Titular {
    fn sigue_detras(&self) -> bool {
        self.llegando
    }

    fn pasa(&mut self, segundos: f32) -> Duration {
        self.lleva += segundos;
        if self.llegando {
            self.llegando = self.lleva < LLEGA + 1.3;
            return Duration::from_millis(16);
        }
        let Some(cuantos) = self.puesta.as_ref().map(|puesta| puesta.granos.len()).filter(|n| *n > 0) else {
            return EN_CALMA;
        };
        self.escapan.iter_mut().for_each(|(_, parte)| *parte += segundos * 0.62);
        self.escapan.retain(|(_, parte)| *parte < 1.);
        self.debe += segundos * ESCAPAN;
        while self.debe >= 1. {
            self.debe -= 1.;
            self.sueltos += 1;
            self.escapan.push(((azar(7, self.sueltos) * cuantos as f32) as usize, 0.));
        }
        Duration::from_millis(41)
    }
}

/// Reparte granos por dentro de las letras.
fn siembra(letras: &[(FontId, GlyphId, Point<Pixels>)], tamano: f32, mide: f32, ancho: f32) -> Vec<Grano> {
    let archivo = if edicion::es_mr() { DE_MR } else { DE_LUP };
    let Ok(cara) = ttf_parser::Face::parse(archivo, 0) else { return vec![] };
    let escala = tamano / f32::from(cara.units_per_em());
    let mut granos = vec![];
    for (_, cual, en) in letras {
        let mut contorno = Contorno { escala, ..Contorno::default() };
        let Ok(cual) = u16::try_from(cual.0) else { continue };
        cara.outline_glyph(ttf_parser::GlyphId(cual), &mut contorno);
        for (x, y) in contorno.por_dentro(mide) {
            let (x, y, n) = (f32::from(en.x) + x, f32::from(en.y) + y, granos.len() as u64);
            granos.push(Grano {
                x,
                y,
                espera: (x / ancho.max(1.)).clamp(0., 1.) * 0.75 + azar(1, n) * 0.55,
                desde: (-(140. + azar(2, n) * 420.), (azar(3, n) - 0.25) * 130.),
                brilla: 0.55 + azar(4, n) * 0.45,
                vaiven: azar(5, n) * std::f32::consts::TAU,
            });
        }
    }
    granos
}

/// El borde de una letra, hecho rectas, con la `y` hacia abajo desde el renglón.
#[derive(Default)]
struct Contorno {
    escala: f32,
    rectas: Vec<[(f32, f32); 2]>,
    empieza: (f32, f32),
    va: (f32, f32),
}

impl Contorno {
    fn hasta(&mut self, a: (f32, f32)) {
        self.rectas.push([self.va, a]);
        self.va = a;
    }

    fn en(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.escala, -y * self.escala)
    }

    fn curva(&mut self, punto: impl Fn(f32) -> (f32, f32)) {
        const TROZOS: usize = 10;
        (1..=TROZOS).for_each(|n| self.hasta(punto(n as f32 / TROZOS as f32)));
    }

    /// Un punto cada `paso`, en filas, solo donde hay tinta.
    fn por_dentro(&self, paso: f32) -> Vec<(f32, f32)> {
        let altos = || self.rectas.iter().flatten().map(|punto| punto.1);
        let (arriba, abajo) = (altos().fold(f32::MAX, f32::min), altos().fold(f32::MIN, f32::max));
        let mut sale = vec![];
        let mut y = (arriba / paso).floor() * paso + paso / 2.;
        while y < abajo {
            // Dónde cruza el borde esa fila, y hacia dónde: dentro es donde no se compensan.
            let mut cruces: Vec<(f32, i32)> = self
                .rectas
                .iter()
                .filter(|[a, b]| (a.1 <= y) != (b.1 <= y))
                .map(|[a, b]| (a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1), if a.1 < b.1 { 1 } else { -1 }))
                .collect();
            cruces.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut vueltas = 0;
            for par in cruces.windows(2) {
                vueltas += par[0].1;
                if vueltas != 0 {
                    let mut x = (par[0].0 / paso).ceil() * paso;
                    while x < par[1].0 {
                        sale.push((x, y - paso / 2.));
                        x += paso;
                    }
                }
            }
            y += paso;
        }
        sale
    }
}

impl ttf_parser::OutlineBuilder for Contorno {
    fn move_to(&mut self, x: f32, y: f32) {
        self.empieza = self.en(x, y);
        self.va = self.empieza;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.hasta(self.en(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.va, self.en(x1, y1), self.en(x, y));
        self.curva(|k| {
            let en = |a: f32, b: f32, c: f32| (1. - k).powi(2) * a + 2. * (1. - k) * k * b + k * k * c;
            (en(a.0, b.0, c.0), en(a.1, b.1, c.1))
        });
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.va, self.en(x1, y1), self.en(x2, y2), self.en(x, y));
        self.curva(|k| {
            let q = 1. - k;
            let en = |a: f32, b: f32, c: f32, d: f32| q * q * q * a + 3. * q * q * k * b + 3. * q * k * k * c + k * k * k * d;
            (en(a.0, b.0, c.0, d.0), en(a.1, b.1, c.1, d.1))
        });
    }

    fn close(&mut self) {
        self.hasta(self.empieza);
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Contorno, DE_LUP, DE_MR};

    fn granos(archivo: &[u8], letra: char) -> Vec<(f32, f32)> {
        let cara = ttf_parser::Face::parse(archivo, 0).unwrap();
        let mut contorno = Contorno { escala: 96. / f32::from(cara.units_per_em()), ..Contorno::default() };
        cara.outline_glyph(cara.glyph_index(letra).unwrap(), &mut contorno);
        contorno.por_dentro(2.)
    }

    #[test]
    fn los_granos_caen_en_la_letra_y_no_en_su_hueco() {
        for archivo in [DE_LUP, DE_MR] {
            let o = granos(archivo, 'o');
            assert!(o.len() > 80, "{}", o.len());
            let (izq, der) = o.iter().fold((f32::MAX, 0_f32), |(a, b), (x, _)| (a.min(*x), b.max(*x)));
            let (arriba, abajo) = o.iter().fold((0_f32, f32::MIN), |(a, b), (_, y)| (a.min(*y), b.max(*y)));
            let centro = ((izq + der) / 2., (arriba + abajo) / 2.);
            assert!(!o.iter().any(|(x, y)| (x - centro.0).hypot(y - centro.1) < 10.), "la «o» está hueca");
        }
    }

    #[test]
    fn lleva_los_signos_que_usa() {
        for archivo in [DE_LUP, DE_MR] {
            "¿Quéhacmosátn?".chars().for_each(|letra| assert!(!granos(archivo, letra).is_empty(), "{letra}"));
        }
    }
}
