// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El lobo que se asoma por detrás del cuadro de escribir, al empezar y en cada chat. Parpadea, abre el ojo y
//! se asoma más cuando pasa algo, y si no pasa nada se queda solo con la oreja fuera.

use std::f32::consts::PI;
use std::sync::Arc;

use gpui_kit::*;

use super::haz::azar;
use super::{acerca, suave};
use crate::edicion;
use crate::marca::{self, Cara, HASTA_LA_BARBILLA, HASTA_LA_SONRISA};
use crate::tema::{ConTintes as _, Tintes};

/// Qué parte de él se ve cuando duerme.
const HASTA_LA_OREJA: f32 = 0.32;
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
    /// Su dibujo sin la ceja ni el ojo, y si es el del tema oscuro. La primera vez tarda un momento en estar.
    cuerpo: Option<(bool, Arc<RenderImage>)>,
}

impl Asomado {
    pub fn nuevo(semilla: u64) -> Self {
        let mut este = Self {
            semilla,
            cara: Cara::Tranquila,
            duerme: false,
            fuera: HASTA_LA_SONRISA,
            ojo: 0.5,
            parpadeos: 0,
            falta: 0.,
            cuerpo: None,
        };
        este.falta = este.hasta_el_siguiente();
        este
    }

    /// Hay que llamarlo antes de pintarlo: trae el dibujo del tema que haya.
    pub fn prepara(&mut self, lado: f32, window: &mut Window, cx: &mut App) {
        let oscuro = cx.t().oscuro;
        if self.cuerpo.as_ref().is_none_or(|(de_noche, _)| *de_noche != oscuro) {
            let dibujo =
                if edicion::es_mr() { marca::asomado_de_frente(&cx.t(), lado) } else { marca::asomado(oscuro, lado) };
            self.cuerpo = dibujo.use_render_image(window, cx).map(|cuerpo| (oscuro, cuerpo));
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
            (true, _) => (HASTA_LA_OREJA, 0.),
            (_, Cara::Tranquila) => (HASTA_LA_SONRISA, 0.5),
            (_, Cara::Atenta) => (HASTA_LA_BARBILLA, 1.),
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

    /// Lo pinta como si estuviera detrás del cuadro, con la nariz hacia la izquierda. `der` es hasta dónde llega
    /// por la derecha y `borde`, el de arriba del cuadro. `sube` es lo que ha subido ya la primera vez, de 0 a 1.
    pub fn pinta(&self, der: f32, borde: f32, lado: f32, sube: f32, t: &Tintes, window: &mut Window) {
        let Some((_, cuerpo)) = &self.cuerpo else { return };
        // En píxeles enteros, como lo pone Windows: si no, el ojo y la cara se separan medio píxel.
        let escala = window.scale_factor();
        let encaja = |valor: f32| (valor * escala).round() / escala;
        let esquina = point(encaja(der - lado), encaja(borde - lado * self.fuera * sube));
        let zona = Bounds { origin: esquina.map(px), size: size(px(lado), px(lado)) };
        // De ahí para abajo está detrás del cuadro.
        let asoma = Bounds::from_corners(zona.origin, point(zona.right(), px(encaja(borde))));
        window.with_content_mask(Some(ContentMask { bounds: asoma }), |window| {
            window.paint_image(zona, zona, Corners::default(), cuerpo.clone(), 0, false).ok();
            if edicion::es_mr() {
                self.pinta_el_ojo_de_frente(esquina, lado, t, window);
            } else {
                self.pinta_el_ojo(esquina, lado, t, window);
            }
        });
    }

    /// El de Mr. Lup: cuelga de la ceja, y al parpadear el párpado de abajo sube hasta ella.
    fn pinta_el_ojo_de_frente(&self, esquina: Point<f32>, lado: f32, t: &Tintes, window: &mut Window) {
        let borde = de_frente::ojo(self.abierto());
        let Some((primero, siguen)) = borde.split_first() else { return };
        let en = |(x, y): Punto| {
            let (x, y) = ((x - de_frente::DESDE.0) * lado / de_frente::MIDE, (y - de_frente::DESDE.1) * lado / de_frente::MIDE);
            point(px(esquina.x + x), px(esquina.y + y))
        };
        let mut camino = PathBuilder::fill();
        camino.move_to(en(*primero));
        siguen.iter().for_each(|punto| camino.line_to(en(*punto)));
        rellena(camino, t.azul(), window);
    }

    fn pinta_el_ojo(&self, esquina: Point<f32>, lado: f32, t: &Tintes, window: &mut Window) {
        // La rejilla del dibujo es de 64, y aquí está del revés.
        let en = |(x, y): Punto| point(px(esquina.x + (64. - x) * lado / 64.), px(esquina.y + y * lado / 64.));
        let ojo = Ojo::de(self.abierto());
        // La ceja sube con el ojo de más, pero no parpadea con él.
        let sube = 1.9 * suave((self.ojo - 0.5) * 2.);
        let ceja = CEJA.map(|(x, y)| en((x, y - sube)));
        let mut camino = PathBuilder::fill();
        camino.move_to(ceja[0]);
        camino.cubic_bezier_to(ceja[3], ceja[1], ceja[2]);
        camino.line_to(ceja[4]);
        camino.cubic_bezier_to(ceja[0], ceja[5], ceja[6]);
        rellena(camino, t.pano(), window);

        let (arriba, abajo) = (ojo.arriba.map(en), ojo.abajo.map(en));
        let mut camino = PathBuilder::fill();
        camino.move_to(arriba[0]);
        camino.cubic_bezier_to(arriba[3], arriba[1], arriba[2]);
        camino.line_to(abajo[3]);
        camino.cubic_bezier_to(abajo[0], abajo[2], abajo[1]);
        rellena(camino, t.pano(), window);

        for ((x, radio), color) in [(IRIS, t.azul()), (PUPILA, black())] {
            let borde = ojo.redondo(x, radio);
            if let Some((primero, siguen)) = borde.split_first() {
                let mut camino = PathBuilder::fill();
                camino.move_to(en(*primero));
                siguen.iter().for_each(|punto| camino.line_to(en(*punto)));
                rellena(camino, color, window);
            }
        }
    }
}

fn rellena(mut camino: PathBuilder, color: Hsla, window: &mut Window) {
    camino.close();
    if let Ok(camino) = camino.build() {
        window.paint_path(camino, color);
    }
}

type Punto = (f32, f32);

/// El ojo del lobo de frente, con los números de `recursos/marca/de-frente.svg`.
mod de_frente {
    use std::f32::consts::PI;

    use super::{Punto, suave};

    /// Dónde empieza el dibujo y lo que mide.
    pub const DESDE: Punto = (28.5, 28.8);
    pub const MIDE: f32 = 198.;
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

/// Con los números de `recursos/marca/dibuja.mjs`: la ceja, y dónde caen y cuánto miden el iris y la pupila.
const CEJA: [Punto; 7] =
    [(32.12, 21.55), (35.69, 19.33), (38.89, 21.91), (42.46, 23.02), (41.35, 25.48), (38.64, 22.78), (35.81, 21.42)];
const IRIS: (f32, f32) = (37.9, 2.52);
const PUPILA: (f32, f32) = (38.27, 1.05);

/// El hueco que dejan los dos párpados, cada uno una curva, y a qué altura mira.
struct Ojo {
    arriba: [Punto; 4],
    abajo: [Punto; 4],
    altura: f32,
}

impl Ojo {
    /// De 0, cerrado, a 1, atento. A la mitad está a media asta.
    fn de(abierto: f32) -> Self {
        let (mas, baja) = (suave((abierto - 0.5) * 2.), (abierto * 2.).clamp(0., 1.));
        Self {
            arriba: [
                (31.88, 24.87),
                (35.44, 24.99 - 1.85 * mas),
                (39.63, 25.6 - 2.71 * mas),
                (42.58, 26.59 - 0.25 * mas),
            ],
            abajo: [
                (31.88, 24.87),
                (34.21, 26.22 + 0.25 * mas),
                (36.43, 26.1 + 4.79 * baja + 0.62 * mas),
                (41.84, 26.71 + 2.34 * baja),
            ],
            altura: 26.22 + 0.25 * mas,
        }
    }

    /// El borde de un disco puesto en `cx`, cortado por los párpados. Si no cabe nada de él, viene vacío.
    fn redondo(&self, cx: f32, radio: f32) -> Vec<Punto> {
        const LADOS: usize = 16;
        /// Menos que esto es una raya que ni se ve, con el ojo casi cerrado.
        const MENOS: f32 = 0.5;
        let (mut sube, mut baja, mut alto_del_todo) = (vec![], vec![], 0_f32);
        for ix in 0..=LADOS {
            let (alto, ancho) = (PI * ix as f32 / LADOS as f32).sin_cos();
            let x = cx - radio * ancho;
            let desde = (self.altura - radio * alto).max(a_que_altura(&self.arriba, x) + 0.43);
            let hasta = (self.altura + radio * alto).min(a_que_altura(&self.abajo, x) - 0.37);
            if hasta > desde {
                sube.push((x, desde));
                baja.push((x, hasta));
                alto_del_todo = alto_del_todo.max(hasta - desde);
            }
        }
        if alto_del_todo < MENOS {
            return vec![];
        }
        sube.extend(baja.into_iter().rev());
        sube
    }
}

/// Por dónde pasa una curva que va de izquierda a derecha.
fn a_que_altura(curva: &[Punto; 4], x: f32) -> f32 {
    let en = |parte: f32, de: fn(&Punto) -> f32| {
        let queda = 1. - parte;
        let [a, b, c, d] = [0, 1, 2, 3].map(|ix| de(&curva[ix]));
        a * queda.powi(3) + 3. * queda * parte * (b * queda + c * parte) + d * parte.powi(3)
    };
    let (mut antes, mut luego) = (0., 1.);
    for _ in 0..12 {
        let medio = (antes + luego) / 2.;
        if en(medio, |punto| punto.0) < x { antes = medio } else { luego = medio }
    }
    en(antes, |punto| punto.1)
}

#[cfg(test)]
mod pruebas {
    use super::{Asomado, IRIS, Ojo, PUPILA, de_frente};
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
    fn el_iris_no_se_sale_de_los_parpados_y_cerrado_no_se_ve() {
        let alto = |abierto: f32, (x, radio): (f32, f32)| {
            let borde = Ojo::de(abierto).redondo(x, radio);
            let (arriba, abajo) = borde.iter().fold((99_f32, 0_f32), |(a, b), punto| (a.min(punto.1), b.max(punto.1)));
            (arriba, abajo, borde.len())
        };
        // Atento se ve casi entero; a media asta, de la mitad para abajo, y cerrado, nada.
        let (atento, media) = (alto(1., IRIS), alto(0.5, IRIS));
        assert!(atento.1 - atento.0 > 4.4 && (2.6..3.6).contains(&(media.1 - media.0)), "{atento:?} {media:?}");
        assert!(media.0 > 25. && media.1 < 30.);
        assert_eq!((alto(0., IRIS).2, alto(0., PUPILA).2), (0, 0));
    }

    #[test]
    fn el_ojo_de_frente_crece_al_atender_y_al_cerrarse_desaparece() {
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
    fn se_asoma_mas_cuando_esta_atento_y_dormido_solo_ensena_la_oreja() {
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
