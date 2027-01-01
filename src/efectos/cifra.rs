// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! Lo de la portada de Mr. Lup: el fondo de letras que cambian (de «LetterGlitch») y el nombre que se descifra
//! (de «DecryptedText»).
//!
//! Las letras dejan libre lo que hay en medio y se apagan al acercarse a ello. Cambian más cuando se escribe, y se
//! encienden alrededor del ratón.

use std::time::Duration;

use gpui_kit::*;

use super::reloj::{self, SeMueve};
use super::{EN_CALMA, acerca, frena, suave};
use crate::tema::{ConTintes as _, FIJA, Tintes};

const LETRAS: &str = "01<>[]{}/\\|=+*#$%&@ABCDEFLMRUXZ";
const MIDE: f32 = 14.;
/// Lo que ocupa cada letra con su hueco.
const COLUMNA: f32 = 15.;
const FILA: f32 = 23.;
/// Lo que tardan en encenderse la primera vez, en segundos.
const ENTRA: f32 = 1.1;
/// Qué parte de ellas cambia en cada pasada, en calma y al escribir.
const CALMA: f32 = 0.010;
const DEPRISA: f32 = 0.055;
/// Lo que va de lo de en medio a donde ya se ven del todo.
const ORLA: f32 = 190.;
/// Hasta dónde llega la luz del ratón.
const ALCANCE: f32 = 120.;
/// Menos que esto ni se ve: no se pinta.
const MENOS: f32 = 0.035;

/// Números al azar, siempre los mismos para la misma semilla.
#[derive(Clone, Debug)]
struct Azar(u64);

impl Azar {
    fn sale(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// De 0 a 1.
    fn parte(&mut self) -> f32 {
        (self.sale() >> 40) as f32 / (1u32 << 24) as f32
    }

    fn entre(&mut self, cuantos: usize) -> usize {
        (self.sale() % cuantos.max(1) as u64) as usize
    }
}

#[derive(Clone, Copy, Debug)]
struct Celda {
    letra: u8,
    luz: f32,
}

/// Cada letra, como la conoce quien las dibuja. Se busca una sola vez.
struct Formas {
    de: FontId,
    letras: Vec<GlyphId>,
}

impl Formas {
    fn busca(window: &Window) -> Option<Self> {
        let tira = TextRun {
            len: LETRAS.len(),
            font: Font { weight: FontWeight::SEMIBOLD, ..font(FIJA) },
            color: white(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let linea = window.text_system().layout_line(LETRAS, px(MIDE), &[tira], None);
        let trozo = linea.runs.first()?;
        let letras: Vec<_> = trozo.glyphs.iter().map(|letra| letra.id).collect();
        // Si alguna saliera junta con otra no casarían: mejor sin fondo que con letras cambiadas.
        (linea.runs.len() == 1 && letras.len() == LETRAS.len()).then_some(Self { de: trozo.font_id, letras })
    }
}

pub struct Cifra {
    /// Lo que se ve, y lo de en medio, que se deja libre.
    sitio: Option<(Bounds<f32>, Bounds<f32>)>,
    columnas: usize,
    celdas: Vec<Celda>,
    azar: Azar,
    formas: Option<Formas>,
    /// Cuánto se han encendido, de 0 a 1.
    entrado: f32,
    brio: f32,
    raton: Option<Point<f32>>,
    nota: Point<f32>,
    cuanto: f32,
}

impl Cifra {
    pub fn nueva() -> Self {
        Self {
            sitio: None,
            columnas: 0,
            celdas: vec![],
            azar: Azar(0x1F0A_7E15),
            formas: None,
            entrado: 0.,
            brio: CALMA,
            raton: None,
            nota: point(0., 0.),
            cuanto: 0.,
        }
    }

    /// Se pone dentro de lo de en medio, llenándolo: así sabe qué tiene que dejar libre.
    pub fn alrededor(cifra: &Entity<Self>) -> impl IntoElement + use<> {
        let cifra = cifra.clone();
        let coloca = move |medio: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            let visto = window.content_mask().bounds;
            cifra.update(cx, |cifra, _| cifra.coloca(visto.map(f32::from), medio.map(f32::from)));
            reloj::pon(&cifra, Self::pinta, window, cx);
        };
        canvas(coloca, |_, _, _, _| {}).absolute().inset_0()
    }

    /// Se encienden otra vez desde el principio, como al abrir.
    pub fn entra(&mut self, cx: &mut Context<Self>) {
        self.entrado = 0.;
        reloj::mueve(cx);
    }

    /// Han escrito algo: cambian más deprisa un momento.
    pub fn corre(&mut self, cx: &mut Context<Self>) {
        self.brio = DEPRISA;
        reloj::mueve(cx);
    }

    fn coloca(&mut self, visto: Bounds<f32>, medio: Bounds<f32>) {
        let cabe = |largo: f32, cada: f32| (largo / cada).ceil().max(0.) as usize;
        let (columnas, filas) = (cabe(visto.size.width, COLUMNA), cabe(visto.size.height, FILA));
        self.sitio = Some((visto, medio));
        if (columnas, columnas * filas) != (self.columnas, self.celdas.len()) {
            self.columnas = columnas;
            self.celdas = (0..columnas * filas).map(|_| self.azar.celda(3)).collect();
        }
    }

    /// Cuánto se ve una letra que está ahí, sin contar la suya.
    fn se_ve(&self, medio: &Bounds<f32>, en: Point<f32>) -> f32 {
        let fuera = |x: f32, desde: f32, mide: f32| (desde - x).max(x - desde - mide).max(0.);
        let lejos = fuera(en.x, medio.origin.x, medio.size.width).hypot(fuera(en.y, medio.origin.y, medio.size.height));
        // Se encienden de dentro hacia fuera.
        let llega = frena(self.entrado) * 1.4 - lejos / 900.;
        suave((lejos - 14.) / ORLA) * suave(llega / 0.4)
    }

    fn luz(&self, celda: &Celda, medio: &Bounds<f32>, en: Point<f32>) -> f32 {
        let cerca = if self.cuanto > 0. {
            let lejos = (en.x - self.nota.x).hypot(en.y - self.nota.y);
            self.cuanto * (1. - suave(lejos / ALCANCE)) * 0.55
        } else {
            0.
        };
        self.se_ve(medio, en) * (0.06 + 0.46 * celda.luz + cerca).min(0.9)
    }

    fn pinta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.entrado = 1.;
        }
        let Some((visto, medio)) = self.sitio else { return };
        if self.formas.is_none() {
            self.formas = Formas::busca(window);
        }
        let color = cx.t().azul();
        if let Some(formas) = &self.formas {
            for (ix, celda) in self.celdas.iter().enumerate() {
                let (columna, fila) = (ix % self.columnas, ix / self.columnas);
                let en = visto.origin + point(columna as f32 * COLUMNA, fila as f32 * FILA);
                let luz = self.luz(celda, &medio, en + point(COLUMNA / 2., FILA / 2.));
                let forma = formas.letras[usize::from(celda.letra)];
                if luz > MENOS {
                    let pie = point(px(en.x + 3.), px(en.y + 16.));
                    window.paint_glyph(pie, formas.de, forma, px(MIDE), color.opacity(luz)).ok();
                }
            }
        }
        let (este, zona) = (cx.entity(), visto);
        window.on_mouse_event(move |raton: &MouseMoveEvent, fase, _, cx| {
            if fase == DispatchPhase::Bubble {
                let donde = Some(raton.position.map(f32::from)).filter(|donde| zona.contains(donde));
                este.update(cx, |este, cx| este.pasa_el_raton(donde, cx));
            }
        });
    }

    fn pasa_el_raton(&mut self, donde: Option<Point<f32>>, cx: &mut Context<Self>) {
        if self.raton == donde || cx.reduce_motion() {
            return;
        }
        if let Some(donde) = donde.filter(|_| self.cuanto == 0.) {
            self.nota = donde;
        }
        self.raton = donde;
        reloj::mueve(cx);
    }

    /// Un paso más. Dice si ya solo queda la calma.
    fn paso(&mut self, pasa: f32) -> bool {
        self.entrado = (self.entrado + pasa / ENTRA).min(1.);
        let mut quieto = self.entrado == 1.;
        // El brío se cuenta por pasada en calma; si se pinta más a menudo, cambian menos en cada una.
        let cambian = self.celdas.len() as f32 * self.brio * (pasa / EN_CALMA.as_secs_f32()).min(2.);
        for _ in 0..(cambian + self.azar.parte()) as usize {
            let cual = self.azar.entre(self.celdas.len());
            self.celdas[cual] = self.azar.celda(2);
        }
        let apaga = (-pasa * 0.1).exp();
        self.celdas.iter_mut().for_each(|celda| celda.luz *= apaga);
        // `acerca` da por llegado lo que está a menos de una centésima, que aquí es todo el brío.
        self.brio += (CALMA - self.brio) * (1. - (-pasa / 0.5).exp());
        quieto &= self.brio < CALMA * 1.5;
        if let Some(raton) = self.raton {
            quieto &= acerca(&mut self.nota.x, raton.x, pasa, 0.09);
            quieto &= acerca(&mut self.nota.y, raton.y, pasa, 0.09);
        }
        quieto & acerca(&mut self.cuanto, f32::from(self.raton.is_some()), pasa, 0.16)
    }
}

impl Azar {
    /// Una letra cualquiera. Cuanto mayor es `pocas`, menos salen encendidas.
    fn celda(&mut self, pocas: i32) -> Celda {
        Celda { letra: self.entre(LETRAS.len()) as u8, luz: self.parte().powi(pocas) }
    }
}

impl SeMueve for Cifra {
    fn pasa(&mut self, segundos: f32) -> Duration {
        if self.paso(segundos) { EN_CALMA } else { Duration::from_millis(33) }
    }
}

/// Lo que tarda en descifrarse un nombre, en segundos.
pub const DESCIFRA: f32 = 0.9;

/// Lo que se lee a los `lleva` segundos: lo ya descifrado y, detrás, letras que cambian. Mide siempre lo mismo.
fn a_medias(texto: &str, lleva: f32) -> String {
    let cuantas = texto.chars().count() as f32;
    let hechas = lleva / DESCIFRA * (cuantas + 2.) - 2.;
    let turno = (lleva * 24.) as u64;
    let cualquiera = |ix: usize| {
        let cual = Azar((turno + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((ix as u64 + 1) << 20)).entre(LETRAS.len());
        char::from(LETRAS.as_bytes()[cual])
    };
    let va = |(ix, letra): (usize, char)| if letra == ' ' || (ix as f32) < hechas { letra } else { cualquiera(ix) };
    texto.chars().enumerate().map(va).collect()
}

/// Un nombre que se descifra de izquierda a derecha. `luz` es desde qué letra va en el color del ojo.
pub fn se_descifra(texto: &str, luz: usize, lleva: f32, t: &Tintes) -> StyledText {
    let dice = a_medias(texto, lleva);
    let desde = dice.char_indices().nth(luz).map_or(dice.len(), |(byte, _)| byte);
    let largo = dice.len();
    StyledText::new(dice).with_highlights([(0..desde, t.lana().into()), (desde..largo, t.azul_letra().into())])
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, point, size};

    use super::{CALMA, Cifra, DESCIFRA, LETRAS, a_medias};

    fn puesta() -> Cifra {
        let mut cifra = Cifra::nueva();
        let visto = Bounds { origin: point(0., 40.), size: size(1600., 900.) };
        cifra.coloca(visto, Bounds { origin: point(480., 120.), size: size(640., 500.) });
        cifra
    }

    fn pasan(cifra: &mut Cifra, segundos: f32) -> bool {
        (0..(segundos / 0.05) as usize).fold(false, |_, _| cifra.paso(0.05))
    }

    #[test]
    fn todas_las_letras_son_de_un_byte() {
        // Se cuentan como bytes al buscar su forma.
        assert!(LETRAS.is_ascii());
    }

    #[test]
    fn no_se_pone_ninguna_encima_de_lo_de_en_medio() {
        let mut cifra = puesta();
        pasan(&mut cifra, 3.);
        let (_, medio) = cifra.sitio.unwrap();
        for en in [point(480., 120.), point(800., 400.), point(1120., 620.), point(470., 300.)] {
            assert_eq!(cifra.se_ve(&medio, en), 0., "{en:?}");
        }
        assert!(cifra.se_ve(&medio, point(100., 400.)) > 0.99);
        assert!(cifra.se_ve(&medio, point(400., 400.)) < cifra.se_ve(&medio, point(330., 400.)));
    }

    #[test]
    fn se_encienden_de_dentro_hacia_fuera() {
        let mut cifra = puesta();
        let (_, medio) = cifra.sitio.unwrap();
        assert_eq!(cifra.se_ve(&medio, point(200., 400.)), 0.);
        pasan(&mut cifra, 0.25);
        assert!(cifra.se_ve(&medio, point(250., 400.)) > cifra.se_ve(&medio, point(5., 400.)));
    }

    #[test]
    fn al_escribir_cambian_mas_y_luego_se_calman() {
        let mut cifra = puesta();
        assert!(pasan(&mut cifra, 4.));
        cifra.brio = super::DEPRISA;
        assert!(!cifra.paso(0.03));
        assert!(pasan(&mut cifra, 4.) && cifra.brio < CALMA * 1.1);
    }

    #[test]
    fn sin_sitio_no_hay_letras_ni_se_rompe() {
        let mut cifra = Cifra::nueva();
        cifra.coloca(Bounds { origin: point(0., 0.), size: size(0., 0.) }, Bounds::default());
        pasan(&mut cifra, 1.);
        assert!(cifra.celdas.is_empty());
    }

    #[test]
    fn el_nombre_se_descifra_en_orden_y_mide_siempre_lo_mismo() {
        for lleva in [0., 0.2, 0.5, 0.8] {
            let dice = a_medias("Mr. Lup", lleva);
            assert_eq!((dice.chars().count(), dice.chars().nth(3)), (7, Some(' ')));
        }
        assert!(a_medias("Mr. Lup", DESCIFRA * 0.6).starts_with("Mr"));
        assert_eq!(a_medias("Mr. Lup", DESCIFRA), "Mr. Lup");
        assert_eq!(a_medias("Mr. Lup", 99.), "Mr. Lup");
    }
}
