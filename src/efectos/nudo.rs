// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que le pasa al haz delante del lobo: se hace un nudo cuando la IA te espera, y su hebra se parte
//! cuando algo falla.

use gpui_kit::*;

use super::haz::Sitio;
use super::{Curva, Fibra, suave};

/// El lazo de `hilo.rs` visto de cerca, en su misma rejilla: cuatro curvas seguidas.
const LAZO: [(f32, f32); 13] = [
    (1., 10.), (8., 10.), (14.6, 9.6), (14.6, 5.2), (14.6, 3.2), (13., 2.), (11., 2.), (9., 2.), (7.4, 3.2),
    (7.4, 5.2), (7.4, 9.6), (14., 10.), (21., 10.),
];
/// En cuántos trozos se dibuja, y dónde está su mitad en la rejilla.
const TROZOS: usize = 28;
const MEDIO: (f32, f32) = (11., 10.);

/// Un sitio del lazo, desde su mitad de abajo. `parte` va de 0, el cabo de la izquierda, a 1.
fn del_lazo(parte: f32) -> Point<f32> {
    let va = parte.clamp(0., 1.) * 4.;
    let cual = (va as usize).min(3);
    let (u, curva) = (va - cual as f32, &LAZO[cual * 3..cual * 3 + 4]);
    let v = 1. - u;
    let pesos = [v * v * v, 3. * v * v * u, 3. * v * u * u, u * u * u];
    let (mut x, mut y) = (-MEDIO.0, -MEDIO.1);
    for (peso, punto) in pesos.iter().zip(curva) {
        (x, y) = (x + peso * punto.0, y + peso * punto.1);
    }
    point(x, y)
}

pub(super) struct Nudo {
    x: f32,
    y: f32,
    /// Lo que mide cada cuadro de la rejilla, y lo que abulta el haz recogido.
    talla: f32,
    bulto: f32,
    /// Primero se recogen las fibras y luego se hace el lazo.
    recoge: f32,
    lazo: f32,
}

impl Nudo {
    /// `cuanto` va de 0, sin nudo, a 1.
    pub fn de(s: &Sitio, x: f32, cuanto: f32) -> Option<Self> {
        (cuanto > 0.).then(|| Self {
            x,
            y: s.centro + s.media * 0.6,
            talla: s.media * 0.185,
            bulto: s.media * 0.2,
            recoge: suave(cuanto * 1.7),
            lazo: suave((cuanto - 0.3) / 0.7),
        })
    }

    /// Entre dónde y dónde está el lazo.
    pub fn lados(&self) -> (f32, f32) {
        (self.x - 10. * self.talla, self.x + 10. * self.talla)
    }

    /// La altura de una fibra al recogerse. `lado` es su sitio en el haz, de -1 a 1.
    pub fn junta(&self, lado: f32, x: f32, y: f32) -> f32 {
        let lejos = suave(((x - self.x).abs() - 14. * self.talla) / 260.);
        y + (self.y + lado * self.bulto - y) * self.recoge * (1. - 0.6 * lejos)
    }

    /// El trozo de una fibra que hace el lazo. Sus cabos casan con lo que viene por los lados.
    pub fn vuelta(&self, lado: f32, fibra: &Fibra) -> Curva {
        let puntos: Vec<Point<f32>> = (0..=TROZOS)
            .map(|ix| {
                let parte = ix as f32 / TROZOS as f32;
                let (este, recta) = (del_lazo(parte), 20. * parte - 10.);
                let (antes, despues) = (del_lazo(parte - 0.01), del_lazo(parte + 0.01));
                let (vx, vy) = (despues.x - antes.x, despues.y - antes.y);
                let largo = vx.hypot(vy).max(1e-3);
                // Cada fibra va a su distancia de la mitad, también al dar la vuelta.
                let aparta = lado * self.bulto * self.lazo;
                let x = self.x + (recta + (este.x - recta) * self.lazo) * self.talla - vy / largo * aparta;
                let y = fibra.en(self.x + recta * self.talla) + (vx / largo - 1.) * aparta;
                point(x, y + este.y * self.lazo * self.talla)
            })
            .collect();
        Curva::junto_a(&puntos)
    }

    /// El trozo de esa vuelta que pasa por delante al cerrarla.
    pub fn por_delante(&self, lado: f32, fibra: &Fibra) -> Curva {
        // Tiene un arco más que trozos.
        self.vuelta(lado, fibra).arcos(TROZOS * 3 / 4, TROZOS + 1)
    }

    /// Lo que tapa de lo que hay detrás: nada en las puntas del trozo, para que no se vea dónde empieza.
    pub fn tapa(&self, punto: Point<f32>) -> f32 {
        let (empieza, acaba) = (self.y - 5. * self.talla, self.x + 10. * self.talla);
        6. * suave((punto.y - empieza) / (2.5 * self.talla)) * suave((acaba - punto.x) / (3. * self.talla))
    }

    /// Cuánto se nota ya que un cabo pasa por delante del otro, de 0 a 1.
    pub fn cerrado(&self) -> f32 {
        suave((self.lazo - 0.4) / 0.5)
    }
}

/// Por dónde se ha partido la hebra.
pub(super) struct Corte {
    x: f32,
    y: f32,
    cuanto: f32,
    /// Lo que se separan los cabos y lo que se doblan.
    abre: f32,
    dobla: f32,
}

/// Lo que mide el cabo que se dobla.
const CABO: f32 = 54.;
/// Los tres hilos en que acaba cada uno: lo que miden y lo que se doblan.
const HILOS: [(f32, f32); 3] = [(0.78, 1.5), (1., 0.8), (0.84, 0.15)];

impl Corte {
    pub fn de(s: &Sitio, x: f32, cuanto: f32) -> Option<Self> {
        let cuanto = suave(cuanto);
        (cuanto > 0.).then(|| Self { x, y: s.centro, cuanto, abre: 14. * cuanto, dobla: s.media * 0.46 * cuanto })
    }

    /// Lo que queda entero a cada lado, sin los cabos.
    pub fn lados(&self) -> (f32, f32) {
        (self.x - self.abre - CABO, self.x + self.abre + CABO)
    }

    /// Por donde se parte pasa por el medio de la franja: así los cabos caben.
    pub fn junta(&self, x: f32, y: f32) -> f32 {
        let lejos = suave(((x - self.x).abs() - CABO) / 200.);
        y + (self.y - y) * 0.8 * self.cuanto * (1. - lejos)
    }

    /// Los cabos: el de la izquierda se levanta y el de la derecha cae, cada uno deshilachado en tres.
    pub fn cabos(&self, fibra: &Fibra) -> Vec<Curva> {
        let hilo = |hacia: f32, (largo, dobla): (f32, f32)| {
            let puntos: Vec<Point<f32>> = (0..=10)
                .map(|ix| {
                    let parte = ix as f32 / 10.;
                    let x = self.x + hacia * (self.abre + CABO * (1. - parte * largo));
                    point(x, fibra.en(x) + hacia * self.dobla * dobla * parte.powf(2.3))
                })
                .collect();
            Curva::junto_a(&puntos)
        };
        [-1., 1.].iter().flat_map(|hacia| HILOS.map(|cual| hilo(*hacia, cual))).collect()
    }

    /// Lo que queda de grueso en un sitio: los cabos se afinan hacia la punta.
    pub fn queda(&self, x: f32) -> f32 {
        let parte = 1. - ((x - self.x).abs() - self.abre) / CABO;
        1. - 0.6 * parte.clamp(0., 1.) * self.cuanto
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, point, px, size};

    use super::{Corte, Nudo, TROZOS, del_lazo};
    use crate::efectos::haz::{Haz, Sitio};
    use crate::efectos::Fibra;

    fn sitio(alto: f32) -> Sitio {
        Sitio::de(
            Bounds { origin: point(px(16.), px(500.)), size: size(px(448.), px(alto)) },
            Bounds { origin: point(px(0.), px(0.)), size: size(px(480.), px(680.)) },
        )
    }

    fn recogida(haz: &Haz, s: &Sitio, nudo: &Nudo, ix: usize) -> Fibra {
        haz.fibra(s, ix, 3., None).cambia(|x, y| nudo.junta(haz.lado(ix), x, y))
    }

    #[test]
    fn el_lazo_empieza_y_acaba_abajo_y_da_la_vuelta_por_arriba() {
        assert_eq!((del_lazo(0.), del_lazo(1.)), (point(-10., 0.), point(10., 0.)));
        assert_eq!(del_lazo(0.5), point(0., -8.));
    }

    #[test]
    fn mientras_se_hace_no_se_corta_ni_se_sale() {
        for (id, alto) in (1..=8).flat_map(|id| [(id, 48.), (id, 28.)]) {
            let (haz, s) = (Haz::de(id), sitio(alto));
            for cuanto in (1..=20).map(|n| n as f32 / 20.) {
                let nudo = Nudo::de(&s, 330., cuanto).unwrap();
                let (izq, der) = nudo.lados();
                for ix in 0..haz.cuantas {
                    let fibra = recogida(&haz, &s, &nudo, ix);
                    let puntos = nudo.vuelta(haz.lado(ix), &fibra).puntos().to_vec();
                    let (primero, ultimo) = (puntos[0], puntos[puntos.len() - 1]);
                    assert!((primero.x - izq).abs() < 0.1 && (primero.y - fibra.en(izq)).abs() < 0.1);
                    assert!((ultimo.x - der).abs() < 0.1 && (ultimo.y - fibra.en(der)).abs() < 0.1);
                    for par in puntos.windows(2) {
                        assert!((par[0].x - par[1].x).hypot(par[0].y - par[1].y) < 7., "{id} {ix} {cuanto}: {par:?}");
                    }
                    for punto in &puntos {
                        assert!((punto.y - s.centro).abs() < s.media + 5., "{id} {ix} {cuanto}: {punto:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn sin_nada_que_esperar_no_hay_nudo() {
        assert!(Nudo::de(&sitio(48.), 300., 0.).is_none() && Corte::de(&sitio(48.), 300., 0.).is_none());
        assert!(TROZOS % 4 == 0);
    }

    #[test]
    fn los_cabos_se_separan_y_salen_de_la_hebra() {
        let s = sitio(48.);
        let (haz, corte) = (Haz::de(1), Corte::de(&s, 330., 1.).unwrap());
        let fibra = haz.fibra(&s, haz.azul, 0., None);
        let (izq, der) = corte.lados();
        for (ix, cabo) in corte.cabos(&fibra).iter().enumerate() {
            let (primero, ultimo) = (cabo.puntos()[0], cabo.puntos()[cabo.puntos().len() - 1]);
            let sale = if ix < 3 { izq } else { der };
            assert!((primero.x - sale).abs() < 0.1 && (primero.y - fibra.en(sale)).abs() < 0.1);
            // Uno acaba antes del corte y el otro empieza después: entre medias no hay nada.
            assert!(if ix < 3 { ultimo.x < 316.1 } else { ultimo.x > 343.9 });
        }
    }
}
