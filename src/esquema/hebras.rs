// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las hebras del esquema: bajan de quien manda a cada banda. Por las que trabajan corre la luz.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::*;

use crate::efectos::{self, Curva, SeMueve, Trazo};
use crate::tema::Tintes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Como {
    /// Ya han acabado todos los suyos.
    Quieta,
    Corre,
    /// Alguien de esa banda pide permiso.
    TeEspera,
}

pub struct Hebra {
    curva: Curva,
    /// La misma, a pasos iguales: por ellos se sabe dónde está la luz.
    camino: Vec<Point<f32>>,
    como: Como,
    /// Una hebra va en dos partes: lo que mide la de antes de esta, y las dos juntas.
    antes: f32,
    entera: f32,
}

/// Cada cuánto se apunta por dónde pasa una hebra.
const PASO: f32 = 6.;
/// Lo deprisa que va la luz, lo que mide su cola y lo que tarda en salir la siguiente, en píxeles.
const CORRE: f32 = 210.;
const COLA: f32 = 84.;
const DESCANSO: f32 = 150.;
/// Lo que se retrasa cada una respecto a la de al lado: si salieran todas a la vez sería un latido.
const SE_RETRASA: f32 = 131.;
const GRUESO: f32 = 1.4;

impl Hebra {
    fn por(puntos: &[Point<f32>], como: Como) -> Self {
        let curva = Curva::junto_a(puntos);
        let camino = curva.a_pasos(PASO);
        Self { entera: camino.len() as f32 * PASO, camino, curva, como, antes: 0. }
    }

    /// Las dos partes de una: la de arriba, que no se mueve, y la que corre con lo demás.
    pub fn en_dos(arriba: &[Point<f32>], abajo: &[Point<f32>], como: Como) -> (Self, Self) {
        let (una, otra) = (Self::por(arriba, como), Self::por(abajo, como));
        let (antes, entera) = (una.entera, una.entera + otra.entera);
        (Self { entera, ..una }, Self { antes, entera, ..otra })
    }

    /// El trozo encendido cuando la luz lleva andado eso, contando los descansos.
    fn encendido(&self, andado: f32) -> Vec<Point<f32>> {
        let cabeza = andado.rem_euclid(self.entera + COLA + DESCANSO) - self.antes;
        let largo = (self.camino.len() - 1) as f32;
        let (cola, cabeza) = (((cabeza - COLA) / PASO).clamp(0., largo), (cabeza / PASO).clamp(0., largo));
        if cabeza - cola < 0.1 {
            return vec![];
        }
        // Las dos puntas van entre paso y paso: si saltaran de uno en uno, la luz iría a tirones.
        let entre = |va: f32| {
            let (a, b) = (self.camino[va as usize], self.camino[(va.ceil() as usize).min(largo as usize)]);
            point(a.x + (b.x - a.x) * va.fract(), a.y + (b.y - a.y) * va.fract())
        };
        let enteros = cola.floor() as usize + 1..cabeza.ceil() as usize;
        std::iter::once(entre(cola)).chain(enteros.map(|ix| self.camino[ix])).chain([entre(cabeza)]).collect()
    }
}

/// Lo que ha andado la luz: es la misma en todas.
#[derive(Default)]
pub struct Luz(f32);

impl SeMueve for Luz {
    fn pasa(&mut self, segundos: f32) -> Duration {
        // Al dar la vuelta, dentro de unas horas, da un salto que no ve nadie.
        self.0 = (self.0 + segundos * CORRE).rem_euclid(1e7);
        Duration::from_millis(33)
    }
}

/// Las hebras, llenando su sitio. La punta, solo donde acaban.
pub fn hebras(suyas: Vec<Hebra>, luz: &Entity<Luz>, con_punta: bool, t: Tintes, cx: &App) -> impl IntoElement + use<> {
    let (luz, corren) = (luz.clone(), suyas.iter().any(|una| una.como == Como::Corre) && !cx.reduce_motion());
    let suyas = Rc::new(suyas);
    let encima = suyas.clone();
    let deja_sitio = move |zona: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
        if corren {
            let suyas = encima.clone();
            efectos::pon(&luz, move |luz, window, _| ilumina(&suyas, luz.0, zona.origin, t, window), window, cx);
        }
    };
    let quieto = move |zona: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
        for una in suyas.iter() {
            let color = match una.como {
                Como::Quieta => t.hebra_fuerte().opacity(0.75),
                Como::Corre => t.hebra_fuerte(),
                Como::TeEspera => t.azul(),
            };
            let mut trazo = Trazo::nuevo();
            trazo.tira(&una.curva.en(zona.origin), |_| GRUESO);
            trazo.pinta(color, window);
            if let Some(fin) = una.camino.last().filter(|_| con_punta) {
                punta(*fin, zona.origin, if una.como == Como::Corre { t.lana_media() } else { color }, window);
            }
        }
    };
    canvas(deja_sitio, quieto).absolute().size_full()
}

/// Un cabo abierto, como el de una hebra: dice hacia dónde va sin ser una flecha de diagrama.
fn punta(fin: Point<f32>, origen: Point<Pixels>, color: Hsla, window: &mut Window) {
    const LARGA: f32 = 4.5;
    let en = |x: f32, y: f32| origen + point(px(fin.x + x), px(fin.y + y));
    let mut camino = PathBuilder::stroke(px(GRUESO + 0.1));
    camino.move_to(en(-LARGA, -LARGA));
    camino.curve_to(en(0., 0.), en(-LARGA * 0.35, -LARGA * 0.3));
    camino.curve_to(en(-LARGA, LARGA), en(-LARGA * 0.35, LARGA * 0.3));
    if let Ok(camino) = camino.build() {
        window.paint_path(camino, color);
    }
}

fn ilumina(suyas: &[Hebra], andado: f32, origen: Point<Pixels>, t: Tintes, window: &mut Window) {
    // La cola se apaga poco a poco: un trazo no puede llevar varias luces, así que son varios.
    const TROZOS: usize = 7;
    let mut trozos: [Trazo; TROZOS] = std::array::from_fn(|_| Trazo::nuevo());
    let mut halo = Trazo::nuevo();
    for (ix, una) in suyas.iter().enumerate().filter(|(_, una)| una.como == Como::Corre) {
        let encendido = una.encendido(andado - ix as f32 * SE_RETRASA);
        if encendido.len() < 3 {
            continue;
        }
        for (n, trozo) in trozos.iter_mut().enumerate() {
            let en = |n: usize| (encendido.len() - 1) * n / TROZOS;
            let puntos = &encendido[en(n)..=en(n + 1)];
            if puntos.len() > 1 {
                trozo.tira(&Curva::junto_a(puntos).en(origen), move |_| GRUESO + 0.07 * n as f32);
            }
        }
        // El resplandor nace y muere fino: con los cantos rectos parecería una barra.
        let suyo = &encendido[encendido.len() / 3..];
        let a = |otro: Point<f32>| move |punto: Point<f32>| (punto.x - otro.x).hypot(punto.y - otro.y);
        let (de_atras, de_delante) = (a(suyo[0]), a(suyo[suyo.len() - 1]));
        let corre = point(f32::from(origen.x), f32::from(origen.y));
        halo.tira(&Curva::junto_a(suyo).en(origen), move |punto| {
            let punto = punto - corre;
            5. * (de_atras(punto) / 40.).min(1.) * (de_delante(punto) / 9.).min(1.)
        });
    }
    halo.pinta(t.lana().opacity(if t.oscuro { 0.14 } else { 0.09 }), window);
    for (n, trozo) in trozos.into_iter().enumerate() {
        let parte = (n + 1) as f32 / TROZOS as f32;
        trozo.pinta(t.lana().opacity(parte.powf(1.6)), window);
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Point, point};

    use super::{COLA, Como, DESCANSO, Hebra, PASO};

    const ABAJO: [Point<f32>; 4] = [Point { x: 40., y: 0. }, Point { x: 40., y: 90. }, Point { x: 40., y: 140. }, Point { x: 80., y: 140. }];

    fn una() -> Hebra {
        Hebra::por(&ABAJO, Como::Corre)
    }

    #[test]
    fn la_luz_pasa_de_una_parte_a_la_otra_sin_saltarse_nada() {
        let (arriba, abajo) = Hebra::en_dos(&[point(20., 60.), point(30., 80.), point(40., 100.)], &ABAJO, Como::Corre);
        // Cuando la cabeza acaba de entrar en la de abajo, la cola sigue en la de arriba.
        let andado = arriba.camino.len() as f32 * PASO + 20.;
        assert_eq!(arriba.encendido(andado).last(), arriba.camino.last());
        assert_eq!(abajo.encendido(andado)[0], point(40., 0.));
        let cabeza = *abajo.encendido(andado).last().expect("ya ha entrado");
        assert!((cabeza.y - 20.).abs() < 1., "va por {cabeza:?}, entre paso y paso");
        // Y arriba no vuelve a salir otra hasta que la de abajo ha descansado.
        assert!(arriba.encendido(abajo.entera + COLA + 20.).is_empty() && abajo.encendido(20.).is_empty());
    }

    #[test]
    fn la_luz_entra_por_arriba_recorre_la_hebra_y_descansa() {
        let hebra = una();
        let largo = hebra.camino.len() as f32 * PASO;
        assert!(hebra.encendido(0.).is_empty());
        let empieza = hebra.encendido(30.);
        assert_eq!(empieza[0], point(40., 0.));
        let acaba = hebra.encendido(largo + 10.);
        assert_eq!(acaba.last(), hebra.camino.last());
        assert!(hebra.encendido(largo + COLA + 20.).is_empty(), "descansa antes de la siguiente");
        // Y vuelve a empezar igual.
        assert_eq!(hebra.encendido(largo + COLA + DESCANSO + 30.).len(), empieza.len());
    }

    #[test]
    fn el_camino_va_a_pasos_iguales_y_llega_a_la_punta() {
        let hebra = una();
        let anda = |par: &[Point<f32>]| (par[1].x - par[0].x).hypot(par[1].y - par[0].y);
        let ultimo = hebra.camino.len() - 2;
        assert!(hebra.camino.windows(2).take(ultimo).all(|par| (anda(par) - PASO).abs() < 0.6));
        assert_eq!(hebra.camino.last(), Some(&point(80., 140.)));
    }
}
