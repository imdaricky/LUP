// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una fibra de luz: una curva suave con su grueso en cada sitio.
//!
//! Pintar un camino cuesta casi lo mismo con una fibra que con veinte: por eso las del mismo brillo van
//! todas en uno.

use gpui_kit::*;

/// Una curva hecha de arcos seguidos: donde empieza y, por cada arco, su esquina y su final.
#[derive(Clone, Debug, PartialEq)]
pub struct Curva(Vec<Point<f32>>);

impl Curva {
    /// La que va del primer punto al último pasando junto a los demás, sin picos.
    pub fn junto_a(puntos: &[Point<f32>]) -> Self {
        let (Some(primero), Some(ultimo)) = (puntos.first(), puntos.last()) else { return Self(vec![]) };
        let mut sale = Vec::with_capacity(puntos.len() * 2 + 1);
        sale.push(*primero);
        for (ix, par) in puntos.windows(2).enumerate() {
            let medio = mitad(par[0], par[1]);
            // Hasta la mitad del primer trozo va recta, y desde la del último también.
            sale.extend([if ix == 0 { mitad(par[0], medio) } else { par[0] }, medio]);
        }
        sale.extend([mitad(sale[sale.len() - 1], *ultimo), *ultimo]);
        Self(sale)
    }

    #[cfg(test)]
    pub fn puntos(&self) -> &[Point<f32>] {
        &self.0
    }

    /// Unos cuantos de sus arcos seguidos.
    pub fn arcos(&self, de: usize, a: usize) -> Self {
        Self(self.0[de * 2..=a * 2].to_vec())
    }

    /// La misma, llevada a otro sitio.
    pub fn en(&self, origen: Point<Pixels>) -> Self {
        let (x, y) = (f32::from(origen.x), f32::from(origen.y));
        Self(self.0.iter().map(|punto| point(punto.x + x, punto.y + y)).collect())
    }

    /// Por dónde pasa, a pasos iguales de una punta a la otra. El último puede quedarse corto.
    pub fn a_pasos(&self, paso: f32) -> Vec<Point<f32>> {
        const TROZOS: usize = 24;
        let Some(primero) = self.0.first() else { return vec![] };
        let (mut sale, mut antes, mut falta) = (vec![*primero], *primero, paso);
        for arco in self.0.windows(3).step_by(2) {
            for trozo in 1..=TROZOS {
                let parte = trozo as f32 / TROZOS as f32;
                let en = |a: f32, b: f32, c: f32| (1. - parte).powi(2) * a + 2. * (1. - parte) * parte * b + parte * parte * c;
                let hasta = point(en(arco[0].x, arco[1].x, arco[2].x), en(arco[0].y, arco[1].y, arco[2].y));
                let mut queda = (hasta.x - antes.x).hypot(hasta.y - antes.y);
                while queda >= falta && queda > 0. {
                    let anda = falta / queda;
                    antes = point(antes.x + (hasta.x - antes.x) * anda, antes.y + (hasta.y - antes.y) * anda);
                    sale.push(antes);
                    queda -= falta;
                    falta = paso;
                }
                falta -= queda;
                antes = hasta;
            }
        }
        if sale.last() != Some(&antes) {
            sale.push(antes);
        }
        sale
    }

    /// La dirección que lleva en uno de sus puntos.
    fn hacia(&self, ix: usize) -> Point<f32> {
        let (antes, despues) = (self.0[ix.saturating_sub(1)], self.0[(ix + 1).min(self.0.len() - 1)]);
        let (x, y) = (despues.x - antes.x, despues.y - antes.y);
        let largo = x.hypot(y).max(1e-3);
        point(x / largo, y / largo)
    }
}

fn mitad(a: Point<f32>, b: Point<f32>) -> Point<f32> {
    point((a.x + b.x) / 2., (a.y + b.y) / 2.)
}

/// Una fibra que cruza la ventana: su altura cada tantos píxeles.
#[derive(Clone, Debug, PartialEq)]
pub struct Fibra {
    desde: f32,
    paso: f32,
    alturas: Vec<f32>,
}

impl Fibra {
    pub fn nueva(desde: f32, hasta: f32, paso: f32, altura: impl Fn(f32) -> f32) -> Self {
        let trozos = ((hasta - desde) / paso).ceil().max(1.) as usize;
        let pide: Vec<f32> = (0..=trozos).map(|ix| altura(desde + paso * ix as f32)).collect();
        // La curva pasa junto a los puntos y no por ellos: se exageran un poco y queda donde se pedía.
        let mut alturas = pide.clone();
        for (ix, trio) in pide.windows(3).enumerate() {
            alturas[ix + 1] -= (trio[0] - 2. * trio[1] + trio[2]) / 8.;
        }
        Self { desde, paso, alturas }
    }

    /// La misma, con cada punto llevado a otra altura.
    pub fn cambia(mut self, altura: impl Fn(f32, f32) -> f32) -> Self {
        let (desde, paso) = (self.desde, self.paso);
        self.alturas.iter_mut().enumerate().for_each(|(ix, y)| *y = altura(desde + paso * ix as f32, *y));
        self
    }

    /// La que va justo por en medio de dos.
    pub fn entre(una: &Self, otra: &Self) -> Self {
        let alturas = una.alturas.iter().zip(&otra.alturas).map(|(a, b)| (a + b) / 2.).collect();
        Self { alturas, ..*una }
    }

    /// El arco que pasa por `x`: cuál es y por qué parte de él va.
    fn arco(&self, x: f32) -> (usize, f32) {
        let va = ((x - self.desde) / self.paso + 0.5).clamp(0., self.alturas.len() as f32 - 1e-3);
        (va as usize, va.fract())
    }

    /// Las tres alturas que hacen un arco.
    fn hecho_de(&self, ix: usize) -> [f32; 3] {
        let y = self.alturas[ix];
        let antes = self.alturas[ix.saturating_sub(1)];
        let despues = self.alturas[(ix + 1).min(self.alturas.len() - 1)];
        [(antes + y) / 2., y, (y + despues) / 2.]
    }

    /// La altura a la que se dibuja en `x`.
    pub fn en(&self, x: f32) -> f32 {
        let (ix, parte) = self.arco(x);
        entre_los_dos(self.hecho_de(ix), parte, parte)
    }

    /// El trozo que va de `a` a `b`. Dos trozos seguidos casan justo donde se cortan.
    pub fn trozo(&self, a: f32, b: f32) -> Curva {
        let ((primero, desde), (ultimo, hasta)) = (self.arco(a), self.arco(b));
        let mut sale = Vec::with_capacity((ultimo - primero) * 2 + 3);
        sale.push(point(a, self.en(a)));
        let mut x = a;
        for ix in primero..=ultimo {
            let hecho = self.hecho_de(ix);
            let (de, fin) = (if ix == primero { desde } else { 0. }, if ix == ultimo { hasta } else { 1. });
            let acaba = if ix == ultimo { b } else { self.desde + self.paso * (ix as f32 + 0.5) };
            sale.push(point((x + acaba) / 2., entre_los_dos(hecho, de, fin)));
            sale.push(point(acaba, entre_los_dos(hecho, fin, fin)));
            x = acaba;
        }
        Curva(sale)
    }
}

/// La esquina del trozo de arco que va de `a` a `b`; si son el mismo sitio, la propia curva.
fn entre_los_dos([empieza, esquina, acaba]: [f32; 3], a: f32, b: f32) -> f32 {
    (1. - a) * (1. - b) * empieza + ((1. - a) * b + a * (1. - b)) * esquina + a * b * acaba
}

/// Varias fibras que se pintan de una vez, del mismo color.
pub struct Trazo(PathBuilder);

impl Trazo {
    pub fn nuevo() -> Self {
        // Donde se cruzan dos fibras no se agujerean.
        let relleno = PathStyle::Fill(FillOptions { fill_rule: FillRule::NonZero });
        Self(PathBuilder::fill().with_style(relleno))
    }

    /// Añade una curva con cuerpo. `grueso` dice cuánto tiene en cada sitio.
    pub fn tira(&mut self, curva: &Curva, grueso: impl Fn(Point<f32>) -> f32) {
        let Curva(puntos) = curva;
        if puntos.len() < 3 {
            return;
        }
        let bordes: Vec<(Point<Pixels>, Point<Pixels>)> = puntos
            .iter()
            .enumerate()
            .map(|(ix, punto)| {
                let (va, medio) = (curva.hacia(ix), grueso(*punto) / 2.);
                let (x, y) = (-va.y * medio, va.x * medio);
                (point(px(punto.x + x), px(punto.y + y)), point(px(punto.x - x), px(punto.y - y)))
            })
            .collect();
        // Se va por un borde y se vuelve por el otro.
        self.0.move_to(bordes[0].0);
        bordes[1..].chunks_exact(2).for_each(|arco| self.0.curve_to(arco[1].0, arco[0].0));
        self.0.line_to(bordes[bordes.len() - 1].1);
        bordes[..bordes.len() - 1].rchunks_exact(2).for_each(|arco| self.0.curve_to(arco[0].1, arco[1].1));
        self.0.close();
    }

    pub fn pinta(self, color: impl Into<Background>, window: &mut Window) {
        if let Ok(camino) = self.0.build() {
            window.paint_path(camino, color);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::point;

    use super::{Curva, Fibra};

    fn onda() -> Fibra {
        Fibra::nueva(-40., 500., 30., |x| 100. + 15. * (x * 0.035).sin())
    }

    #[test]
    fn se_dibuja_por_donde_se_le_dice() {
        let fibra = onda();
        // En las puntas, donde no hay más puntos, se nota algo.
        for x in (10..470).step_by(7) {
            let pide = 100. + 15. * (x as f32 * 0.035).sin();
            assert!((fibra.en(x as f32) - pide).abs() < 0.4, "{x}: {} {pide}", fibra.en(x as f32));
        }
    }

    #[test]
    fn dos_trozos_seguidos_casan_justo_donde_se_cortan() {
        let fibra = onda();
        for corte in [3., 20., 111., 240.] {
            let (Curva(uno), Curva(otro)) = (fibra.trozo(-40., corte), fibra.trozo(corte, 500.));
            let (acaba, empieza) = (uno[uno.len() - 1], otro[0]);
            assert_eq!((acaba.x, empieza.x), (corte, corte));
            assert!((acaba.y - empieza.y).abs() < 1e-3);
            // Y llevan la misma dirección: no hay pico.
            let baja = |a: gpui_kit::Point<f32>, b: gpui_kit::Point<f32>| (b.y - a.y) / (b.x - a.x);
            let (antes, despues) = (baja(uno[uno.len() - 2], acaba), baja(empieza, otro[1]));
            assert!((antes - despues).abs() < 0.03, "{corte}: {antes} {despues}");
        }
    }

    #[test]
    fn un_trozo_pasa_por_la_misma_curva_que_la_fibra() {
        let fibra = onda();
        let Curva(puntos) = fibra.trozo(17., 333.);
        assert_eq!((puntos[0].x, puntos[puntos.len() - 1].x), (17., 333.));
        for final_de_arco in puntos.iter().step_by(2) {
            assert!((fibra.en(final_de_arco.x) - final_de_arco.y).abs() < 1e-3);
        }
    }

    #[test]
    fn una_curva_empieza_y_acaba_en_sus_puntas() {
        let puntas = [point(0., 0.), point(10., 8.), point(20., 0.), point(30., 5.)];
        let Curva(sale) = Curva::junto_a(&puntas);
        assert_eq!((sale[0], sale[sale.len() - 1], sale.len() % 2), (puntas[0], puntas[3], 1));
        assert_eq!(Curva::junto_a(&[]), Curva(vec![]));
    }
}
