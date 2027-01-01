// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El lobo que se asoma por detrás de la línea en la que se escribe. De frente, y por encima solo las orejas y la
//! frente; si hay algo que mandar o te está esperando, sube y se le enciende el ojo. Si no pasa nada en un buen
//! rato, se duerme y solo deja fuera las puntas.

use std::sync::Arc;

use gpui_kit::*;

use super::{acerca, halo, suave};
use crate::marca::{self, Cara};
use crate::tema::{ConTintes as _, Tintes};

/// Qué parte de él se ve: dormido, a la espera y con algo que mandar.
const LAS_PUNTAS: f32 = 0.24;
const LA_FRENTE: f32 = 0.50;
const EL_OJO: f32 = 0.80;
/// Lo que tarda en cerrar el ojo y en volver a abrirlo, en segundos.
const CIERRA: f32 = 0.08;
const ABRE: f32 = 0.18;

pub(super) struct Asomado {
    /// De aquí sale cada cuánto parpadea: en cada chat, a su aire.
    semilla: u64,
    cara: Cara,
    duerme: bool,
    /// Qué parte de él se ve y cuánto tiene abierto el ojo, de 0 a 1.
    fuera: f32,
    ojo: f32,
    parpadeos: u64,
    /// Lo que falta para el siguiente; mientras dura, por debajo de cero.
    falta: f32,
    /// Su dibujo sin el ojo, y de qué color es. La primera vez tarda un momento en estar.
    cuerpo: Option<(u32, Arc<RenderImage>)>,
}

impl Asomado {
    pub fn nuevo(semilla: u64) -> Self {
        let mut este = Self {
            semilla,
            cara: Cara::Tranquila,
            duerme: false,
            fuera: LA_FRENTE,
            ojo: 0.5,
            parpadeos: 0,
            falta: 0.,
            cuerpo: None,
        };
        este.falta = este.hasta_el_siguiente();
        este
    }

    /// Hay que llamarlo antes de pintarlo: trae el dibujo del color que haya.
    pub fn prepara(&mut self, lado: f32, window: &mut Window, cx: &mut App) {
        let t = cx.t();
        if self.cuerpo.as_ref().is_none_or(|(era, _)| *era != t.lana) {
            self.cuerpo = marca::asomado(&t, lado).use_render_image(window, cx).map(|cuerpo| (t.lana, cuerpo));
        }
    }

    fn hasta_el_siguiente(&self) -> f32 {
        4. + 5. * azar(self.semilla, 100 + self.parpadeos)
    }

    pub fn pon(&mut self, cara: Cara, duerme: bool) {
        (self.cara, self.duerme) = (cara, duerme);
    }

    /// Qué parte de él se tiene que ver y cuánto tiene que abrir el ojo.
    fn quiere(&self) -> (f32, f32) {
        match (self.duerme, self.cara) {
            (true, _) => (LAS_PUNTAS, 0.),
            (_, Cara::Tranquila) => (LA_FRENTE, 0.5),
            (_, Cara::Atenta) => (EL_OJO, 1.),
        }
    }

    /// Sin moverse: a donde tenga que estar.
    pub fn de_golpe(&mut self) {
        (self.fuera, self.ojo) = self.quiere();
    }

    /// Devuelve si se está moviendo.
    pub fn pasa(&mut self, segundos: f32) -> bool {
        let (fuera, ojo) = self.quiere();
        let tarda = if self.duerme { 0.6 } else { 0.08 };
        let quieto = acerca(&mut self.fuera, fuera, segundos, tarda) & acerca(&mut self.ojo, ojo, segundos, tarda);
        if self.duerme {
            return !quieto;
        }
        self.falta -= segundos;
        if self.falta < -(CIERRA + ABRE) {
            self.parpadeos += 1;
            self.falta = self.hasta_el_siguiente();
        }
        !quieto || self.falta < 0.
    }

    /// Lo que queda abierto el ojo a mitad de un parpadeo.
    fn abierto(&self) -> f32 {
        let lleva = (-self.falta).max(0.);
        let cierra = if lleva < CIERRA { suave(lleva / CIERRA) } else { 1. - suave((lleva - CIERRA) / ABRE) };
        self.ojo * (1. - cierra)
    }

    /// Lo pinta como si estuviera detrás de la línea. `der` es hasta dónde llega por la derecha y `borde`, la altura
    /// de la línea. `sube` es lo que ha subido ya la primera vez, de 0 a 1.
    pub fn pinta(&self, der: f32, borde: f32, lado: f32, sube: f32, t: &Tintes, window: &mut Window) {
        let Some((_, cuerpo)) = &self.cuerpo else { return };
        // En píxeles enteros, como lo pone Windows: si no, el ojo y la cara se separan medio píxel.
        let escala = window.scale_factor();
        let encaja = |valor: f32| (valor * escala).round() / escala;
        let esquina = point(encaja(der - lado), encaja(borde - lado * self.fuera * sube));
        let zona = Bounds { origin: esquina.map(px), size: size(px(lado), px(lado)) };
        // De ahí para abajo está detrás.
        let asoma = Bounds::from_corners(zona.origin, point(zona.right(), px(encaja(borde))));
        window.with_content_mask(Some(ContentMask { bounds: asoma }), |window| {
            self.pinta_su_luz(esquina, lado, t, window);
            window.paint_image(zona, zona, Corners::default(), cuerpo.clone(), 0, false).ok();
            self.pinta_el_ojo(esquina, lado, t, window);
        });
    }

    /// Atento, el ojo brilla: la luz le sale por detrás y se pierde alrededor, sin mancharle la cara.
    fn pinta_su_luz(&self, esquina: Point<f32>, lado: f32, t: &Tintes, window: &mut Window) {
        let brilla = ((self.abierto() - 0.5) * 2.).clamp(0., 1.);
        if brilla > 0.01 {
            let radio = px(lado * 0.10);
            let caja = Bounds::centered_at(sitio(de_frente::CENTRO, esquina, lado), size(radio * 2., radio * 2.));
            window.paint_drop_shadows(caja, Corners::all(radio), &[halo(t.azul().opacity(0.75 * brilla), lado * 0.34)]);
        }
    }

    /// Cuelga de la ceja, y al parpadear el párpado de abajo sube hasta ella.
    fn pinta_el_ojo(&self, esquina: Point<f32>, lado: f32, t: &Tintes, window: &mut Window) {
        let en = |punto: Punto| sitio(punto, esquina, lado);
        let borde = de_frente::ojo(self.abierto());
        let Some((primero, siguen)) = borde.split_first() else { return };
        let mut camino = PathBuilder::fill();
        camino.move_to(en(*primero));
        siguen.iter().for_each(|punto| camino.line_to(en(*punto)));
        camino.close();
        if let Ok(camino) = camino.build() {
            window.paint_path(camino, t.azul());
        }
    }
}

type Punto = (f32, f32);

/// Dónde cae en la ventana un punto del dibujo.
fn sitio((x, y): Punto, esquina: Point<f32>, lado: f32) -> Point<Pixels> {
    let pasa = |valor: f32, desde: f32| (valor - desde) * lado / de_frente::MIDE;
    point(px(esquina.x + pasa(x, de_frente::DESDE.0)), px(esquina.y + pasa(y, de_frente::DESDE.1)))
}

/// El ojo, con los números de `recursos/marca/de-frente.svg`.
mod de_frente {
    use std::f32::consts::PI;

    use super::{Punto, suave};

    /// Dónde empieza el dibujo y lo que mide.
    pub const DESDE: Punto = (28.5, 28.8);
    pub const MIDE: f32 = 198.;
    /// De dónde sale su luz.
    pub const CENTRO: Punto = (98., 137.);
    /// La mitad del borde de la ceja, hacia dónde va, y lo que mide la mitad de él.
    const CEJA: Punto = (99., 133.75);
    const VA: Punto = (0.9328, 0.3604);
    const MEDIA: f32 = 11.79;
    /// El ojo y su hueco, con el centro contado desde la ceja hacia abajo.
    const OJO: (f32, f32) = (12., 2.24);
    const HUECO: f32 = 5.39;

    /// De 0, cerrado, a 1, atento. A la mitad está como en el icono. Cerrado no queda nada.
    pub fn ojo(abierto: f32) -> Vec<Punto> {
        const LADOS: usize = 28;
        let crece = 1. + 0.15 * suave((abierto - 0.5) * 2.);
        let parpado = (abierto * 2.).clamp(0., 1.) * (OJO.0 + OJO.1);
        if parpado < 0.6 {
            return vec![];
        }
        // `a` va a lo largo de la ceja y `b`, hacia abajo.
        let en = |a: f32, b: f32| {
            let (a, b) = (a * crece, b.clamp(0., parpado) * crece);
            (CEJA.0 + a * VA.0 - b * VA.1, CEJA.1 + a * VA.1 + b * VA.0)
        };
        let corre = |ix: usize, desde: f32, hasta: f32| desde + (hasta - desde) * ix as f32 / LADOS as f32;
        // El de fuera va de una punta de la ceja a la otra por debajo; el hueco vuelve por dentro.
        let punta = (OJO.1 / OJO.0).asin();
        let fuera = (0..=LADOS).map(|ix| {
            let (alto, ancho) = corre(ix, PI + punta, -punta).sin_cos();
            en((OJO.0 * ancho).clamp(-MEDIA, MEDIA).min(OJO.0), OJO.1 + OJO.0 * alto)
        });
        let dentro = (0..=LADOS).map(|ix| {
            let (alto, ancho) = corre(ix, 0., PI).sin_cos();
            en(HUECO * ancho, HUECO * alto)
        });
        fuera.chain(dentro).collect()
    }
}

/// Un número de 0 a 1, siempre el mismo para lo mismo.
pub(super) fn azar(id: u64, cual: u64) -> f32 {
    let mut z = id.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add((cual + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod pruebas {
    use super::{Asomado, de_frente};
    use crate::marca::Cara;

    /// Los segundos a los que cierra el ojo del todo.
    fn parpadeos(lobo: &mut Asomado, segundos: f32) -> Vec<f32> {
        let mut antes = 1.;
        let mut cuando = vec![];
        for paso in 0..(segundos / 0.02) as usize {
            lobo.pasa(0.02);
            let abierto = lobo.abierto();
            if abierto < 0.05 && antes >= 0.05 {
                cuando.push(paso as f32 * 0.02);
            }
            antes = abierto;
        }
        cuando
    }

    #[test]
    fn parpadea_cada_cuatro_a_nueve_segundos_y_cada_uno_a_su_aire() {
        let [uno, otro] = [7, 8].map(|semilla| parpadeos(&mut Asomado::nuevo(semilla), 60.));
        for par in uno.windows(2).chain(otro.windows(2)) {
            assert!((4. ..=9.5).contains(&(par[1] - par[0])), "{par:?}");
        }
        assert!(uno.len() > 5 && uno != otro);
    }

    #[test]
    fn el_ojo_crece_al_atender_y_al_cerrarse_desaparece() {
        let alto = |abierto: f32| {
            let borde = de_frente::ojo(abierto);
            let (arriba, abajo) = borde.iter().fold((999_f32, 0_f32), |(a, b), punto| (a.min(punto.1), b.max(punto.1)));
            (abajo - arriba).max(0.)
        };
        // A la mitad, lo mismo que en el icono: de la ceja a 147,8.
        let abajo = de_frente::ojo(0.5).iter().fold(0_f32, |b, punto| b.max(punto.1));
        assert!((147.0..148.6).contains(&abajo), "{abajo}");
        assert!(alto(1.) > alto(0.5) && alto(0.5) > alto(0.2));
        assert!(de_frente::ojo(0.).is_empty());
    }

    #[test]
    fn se_asoma_mas_cuando_esta_atento_y_dormido_solo_ensena_las_orejas() {
        let mut lobo = Asomado::nuevo(1);
        let mut acaba = |cara, duerme| {
            lobo.pon(cara, duerme);
            (0..300).for_each(|_| _ = lobo.pasa(0.02));
            lobo.fuera
        };
        let (atento, tranquilo) = (acaba(Cara::Atenta, false), acaba(Cara::Tranquila, false));
        let duerme = acaba(Cara::Atenta, true);
        assert!(atento > tranquilo && tranquilo > duerme && duerme > 0.2, "{atento} {tranquilo} {duerme}");
    }

    #[test]
    fn dormido_no_parpadea_ni_pide_moverse() {
        let mut lobo = Asomado::nuevo(1);
        lobo.pon(Cara::Tranquila, true);
        (0..400).for_each(|_| _ = lobo.pasa(0.02));
        assert!((0..800).all(|_| !lobo.pasa(0.02)));
    }
}
