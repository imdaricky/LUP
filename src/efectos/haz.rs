// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! El haz de cada chat: cuántas fibras lleva, cómo van y por cuál habla la IA. Sale del número del hilo: un
//! chat tiene siempre el suyo, y no hay dos iguales.

use std::f32::consts::TAU;

use gpui_kit::{Bounds, Pixels};

use super::{Fibra, suave};

/// Lo que corre en calma, en radianes por segundo: ninguna fibra se mueve más de medio píxel por pasada.
pub(super) const CALMA: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Manera {
    /// Una al lado de otra, como la crin al viento.
    Sueltas,
    /// Tres cabos que se cruzan.
    Trenza,
    /// Se juntan en un punto, se dan la vuelta y se vuelven a abrir.
    Cinta,
    /// Van tranquilas, con ondas grandes que pasan de una en una.
    Ondas,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Haz {
    manera: Manera,
    pub cuantas: usize,
    /// Lo que tarda en repetirse, en píxeles, y por dónde empieza.
    largo: f32,
    fase: f32,
    /// Por cuál se empieza a contar para que brillen unas u otras.
    salto: usize,
    /// La que es la voz de la IA.
    pub azul: usize,
}

/// Un número de 0 a 1, siempre el mismo para lo mismo.
pub(super) fn azar(id: u64, cual: u64) -> f32 {
    let mut z = id.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add((cual + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u32 << 24) as f32
}

/// Por dónde puede ir: la franja de encima del cuadro y los márgenes que haya a los lados.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sitio {
    pub izq: f32,
    pub der: f32,
    /// Los lados del cuadro.
    pub entra: f32,
    pub sale: f32,
    /// La mitad de la franja, y lo que hay de ahí a donde puede llegar.
    pub centro: f32,
    pub media: f32,
    /// Desde cuánto más abajo viene, y cuánto se abre al irse.
    hunde: f32,
    sube: f32,
    baja: f32,
}

impl Sitio {
    pub fn de(franja: Bounds<Pixels>, hueco: Bounds<Pixels>) -> Self {
        let v = f32::from;
        let (izq, der, entra, sale) = (v(hueco.left()), v(hueco.right()), v(franja.left()), v(franja.right()));
        let centro = v(franja.center().y);
        // Si al lado casi no hay sitio no se abre: saldría de punta.
        let cabe = (der - sale - 60.).max(0.) * 0.62;
        Self {
            izq,
            der,
            entra,
            sale,
            centro,
            media: v(franja.size.height) / 2. - 3.,
            hunde: ((entra - izq - 16.).max(0.) * 0.32).min(64.),
            sube: ((centro - v(hueco.top())) * 0.82).clamp(0., 620.).min(cabe),
            baja: (cabe * 0.2).min(46.),
        }
    }

    /// Si hay margen para que se vea de dónde viene y a dónde va.
    pub fn holgado(&self) -> bool {
        self.sube > 24.
    }
}

impl Haz {
    pub fn de(id: u64) -> Self {
        let entre = |cual, desde: f32, hasta: f32| desde + (hasta - desde) * azar(id, cual);
        // Uno detrás de otro, para que los hilos seguidos no se parezcan nunca.
        let (manera, largo, cuantas) = match id % 4 {
            1 => (Manera::Sueltas, entre(0, 300., 520.), entre(1, 15., 22.) as usize),
            2 => (Manera::Trenza, entre(0, 170., 290.), 3 * entre(1, 5., 7.99) as usize),
            3 => (Manera::Cinta, entre(0, 230., 400.), entre(1, 13., 19.) as usize),
            _ => (Manera::Ondas, entre(0, 320., 520.), entre(1, 12., 17.) as usize),
        };
        Self {
            manera,
            cuantas,
            largo,
            fase: azar(id, 2) * TAU,
            salto: (azar(id, 3) * 5.) as usize,
            azul: ((azar(id, 4) * cuantas as f32) as usize).min(cuantas - 1),
        }
    }

    /// Cuánto brilla una fibra: unas pocas se ven más y las otras hacen fondo.
    pub fn brillo(&self, ix: usize) -> usize {
        [0, 1, 0, 2, 1][(ix * 2 + self.salto) % 5]
    }

    /// Tres fibras repartidas por el haz; en la trenza, una de cada cabo.
    pub fn repartidas(&self) -> [usize; 3] {
        [0, 1, 2].map(|cual| 3 * (cual * self.cuantas / 9) + cual)
    }

    /// El sitio de una fibra entre las demás, de -1, la de arriba, a 1.
    pub fn lado(&self, ix: usize) -> f32 {
        ix as f32 / (self.cuantas - 1) as f32 * 2. - 1.
    }

    /// Cada cuántos píxeles hace falta un punto para que la curva salga bien.
    fn paso(&self, s: &Sitio) -> f32 {
        let paso = match self.manera {
            Manera::Sueltas => self.largo / 8.,
            Manera::Trenza => self.largo / 6.,
            Manera::Cinta => self.largo / 5.,
            Manera::Ondas => self.largo * ONDA / 5.,
        };
        // Con poco margen se abre en menos sitio.
        if s.holgado() { paso.min((s.der - s.sale) / 8.) } else { paso }
    }

    /// Por dónde va una fibra dentro de la franja, de -1 a 1, cuando el haz ha corrido `t`.
    fn va(&self, ix: usize, x: f32, t: f32) -> f32 {
        let (lado, w) = (self.lado(ix), TAU * x / self.largo - t + self.fase);
        match self.manera {
            Manera::Sueltas => {
                let abre = 0.52 + 0.24 * (w * 0.5 + 1.).sin();
                lado * abre + 0.18 * (w + lado * 2.2).sin() + 0.06 * (w * 2.3 - t * 0.2 + lado * 9.).sin()
            }
            Manera::Trenza => {
                let cabo = w + (ix % 3) as f32 * TAU / 3.;
                let dentro = (ix / 3) as f32 / (self.cuantas / 3 - 1) as f32 * 2. - 1.;
                0.74 * cabo.sin() + dentro * (0.22 - 0.08 * cabo.sin().powi(2))
            }
            Manera::Cinta => 0.88 * lado * (w * 0.5).cos() + 0.12 * (w * 0.5 + 1.3).sin(),
            Manera::Ondas => {
                // Entre una y otra no se queda recta: le queda un vaivén pequeño.
                let onda = 0.2 + 0.8 * self.onda(w);
                let dentro = (TAU * x / (self.largo * ONDA) - t * 0.6 + lado * 0.7).sin();
                lado * (0.38 - 0.2 * onda) + 0.1 * (w * 0.6 + 1.).sin() * (1. - onda) + 0.74 * onda * dentro
            }
        }
    }

    /// Cuánto hay en este sitio de una de las ondas que pasan, de 0 a 1.
    fn onda(&self, w: f32) -> f32 {
        let lejos = (w / TAU).rem_euclid(1.) - 0.5;
        (-lejos * lejos / (2. * 0.12 * 0.12)).exp()
    }

    /// El grueso de una fibra. En la trenza, el cabo que pasa por delante se ve más que el de detrás.
    pub fn grueso(&self, ix: usize, x: f32, t: f32) -> f32 {
        if self.manera != Manera::Trenza {
            return 1.;
        }
        let cabo = TAU * x / self.largo - t + self.fase + (ix % 3) as f32 * TAU / 3.;
        0.7 + 0.8 * suave(((cabo * 2.).sin() + 1.) / 2.)
    }

    /// La altura de una fibra en un sitio de la ventana. `pulsa` es lo que la mueve una letra al escribir.
    fn altura(&self, s: &Sitio, ix: usize, x: f32, t: f32, pulsa: f32) -> f32 {
        let va = self.va(ix, x - s.entra, t);
        // Las de los bordes se mueven menos: ninguna se sale.
        let va = va + pulsa * (1. - va * va);
        if x < s.entra {
            let lejos = 1. - suave((x - s.izq) / (s.entra - s.izq));
            let recogida = 1. - 0.58 * lejos * f32::from(s.hunde > 0.);
            return s.centro + s.media * va * recogida + lejos * s.hunde * (1. + 0.2 * (t * 0.35 + self.fase).sin());
        }
        if x <= s.sale || s.sube == 0. {
            return s.centro + s.media * va;
        }
        let (parte, cual) = ((x - s.sale) / (s.der - s.sale), (self.lado(ix) + 1.) / 2.);
        let abre = suave((parte - cual * 0.22) / 0.82);
        let ondea = 30. * (parte * 4.4 - t * 0.28 + cual * 5.3 + self.fase).sin()
            + 13. * (parte * 9.7 - t * 0.45 + cual * 12.1).sin();
        let ondea = ondea * (s.sube + s.baja) / 740.;
        s.centro + s.media * va * (1. - 0.8 * abre) + abre * (s.baja * cual - s.sube * (1. - cual) + ondea)
    }

    /// `pulsa` dice cuánto la mueven las letras en cada sitio, si se está escribiendo.
    pub fn fibra(&self, s: &Sitio, ix: usize, t: f32, pulsa: Option<&dyn Fn(f32) -> f32>) -> Fibra {
        // Un pellizco es estrecho: con los puntos de siempre no se vería.
        let paso = if pulsa.is_some() { self.paso(s).min(20.) } else { self.paso(s) };
        // Un paso más por cada lado: en las puntas la curva sale peor.
        Fibra::nueva(s.izq - paso, s.der + paso, paso, |x| self.altura(s, ix, x, t, pulsa.map_or(0., |pulsa| pulsa(x))))
    }
}

/// Lo que mide cada vaivén de las ondas que pasan, frente a lo que hay de una a otra.
const ONDA: f32 = 0.2;

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, point, px, size};

    use super::{CALMA, Haz, Sitio};
    use crate::efectos::EN_CALMA;
    use crate::efectos::luces::TOPE;

    /// Un chat de ese ancho, con el cuadro de escribir abajo.
    fn sitio(ancho: f32, alto: f32) -> Sitio {
        let cuadro = (ancho - 32.).min(800.);
        Sitio::de(
            Bounds { origin: point(px((ancho - cuadro) / 2.), px(alto - 144.)), size: size(px(cuadro), px(48.)) },
            Bounds { origin: point(px(0.), px(0.)), size: size(px(ancho), px(alto)) },
        )
    }

    fn sitios() -> [Sitio; 4] {
        [sitio(440., 700.), sitio(800., 900.), sitio(1_230., 900.), sitio(3_170., 1_300.)]
    }

    #[test]
    fn el_mismo_hilo_lleva_siempre_el_mismo_haz() {
        for id in 0..60 {
            assert_eq!(Haz::de(id), Haz::de(id));
        }
        // Y seguirá siendo el mismo mañana: si esto cambia, a todos los chats les cambia el dibujo.
        let haz = Haz::de(7);
        assert_eq!((haz.cuantas, haz.azul, haz.largo.round()), (16, 10, 370.));
    }

    #[test]
    fn dos_hilos_seguidos_no_van_de_la_misma_manera() {
        for id in 0..200 {
            assert_ne!(Haz::de(id).manera, Haz::de(id + 1).manera, "{id}");
        }
    }

    #[test]
    fn los_que_van_de_la_misma_manera_se_distinguen_en_algo_mas() {
        for id in 0..200 {
            let (uno, otro) = (Haz::de(id), Haz::de(id + 4));
            let largo = (uno.largo - otro.largo).abs() / uno.largo;
            let azul = (uno.lado(uno.azul) - otro.lado(otro.azul)).abs();
            let fase = (uno.fase - otro.fase).abs();
            assert!(largo > 0.04 || azul > 0.2 || fase > 0.4 || uno.cuantas != otro.cuantas, "{id}: {uno:?} {otro:?}");
        }
    }

    #[test]
    fn ninguna_fibra_se_sale_de_su_sitio() {
        for (id, s) in (0..48).flat_map(|id| sitios().map(|s| (id, s))) {
            let haz = Haz::de(id);
            for (ix, vez) in (0..haz.cuantas).flat_map(|ix| (0..40).map(move |vez| (ix, vez as f32 * 0.7))) {
                for pulsa in [None, Some(-TOPE), Some(TOPE)] {
                    let mueve = |_| pulsa.unwrap_or_default();
                    let fibra = haz.fibra(&s, ix, vez, pulsa.is_some().then_some(&mueve as &dyn Fn(f32) -> f32));
                    // Encima del cuadro, dentro de la franja, que tiene tres píxeles más por cada lado. En la
                    // esquina de la derecha, donde ya empieza a abrirse, uno más.
                    for x in (0..=20).map(|n| s.entra + (s.sale - s.entra) * n as f32 / 20.) {
                        assert!((fibra.en(x) - s.centro).abs() <= s.media + 4., "{id} {ix} {x}: {}", fibra.en(x));
                    }
                    // En los márgenes, sin tocar ni el techo ni el suelo.
                    for x in (0..=20).map(|n| s.izq + (s.der - s.izq) * n as f32 / 20.) {
                        let y = fibra.en(x);
                        assert!(y > 4. && y < s.centro + 116., "{id} {ix} {x}: {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn en_calma_nada_se_mueve_mas_de_medio_pixel_por_pasada() {
        let pasa = CALMA * EN_CALMA.as_secs_f32();
        let mut mas = (0., 0, 0.);
        for (id, s) in (0..48).flat_map(|id| sitios().map(|s| (id, s))) {
            let haz = Haz::de(id);
            for (ix, vez) in (0..haz.cuantas).flat_map(|ix| (0..24).map(move |vez| (ix, vez as f32 * 1.3))) {
                let (antes, despues) = (haz.fibra(&s, ix, vez, None), haz.fibra(&s, ix, vez + pasa, None));
                for x in (0..=60).map(|n| s.izq + (s.der - s.izq) * n as f32 / 60.) {
                    let mueve = (antes.en(x) - despues.en(x)).abs();
                    if mueve > mas.0 {
                        mas = (mueve, id, x);
                    }
                }
            }
        }
        assert!(mas.0 <= 0.5, "{mas:?}");
    }

    #[test]
    fn la_primera_letra_no_da_un_salto() {
        // Con más puntos, la fibra es la misma.
        for (id, s) in (0..24).flat_map(|id| sitios().map(|s| (id, s))) {
            let haz = Haz::de(id);
            for ix in 0..haz.cuantas {
                let (antes, despues) = (haz.fibra(&s, ix, 2., None), haz.fibra(&s, ix, 2., Some(&|_| 0.)));
                for x in (1..60).map(|n| s.izq + (s.der - s.izq) * n as f32 / 60.) {
                    let salta = (antes.en(x) - despues.en(x)).abs();
                    assert!(salta < 1.5, "{id} {ix} {x}: {salta}");
                }
            }
        }
    }

    #[test]
    fn no_hay_escalones_al_entrar_ni_al_salir_del_cuadro() {
        for (id, s) in (0..24).flat_map(|id| sitios().map(|s| (id, s))) {
            let haz = Haz::de(id);
            for (ix, borde) in (0..haz.cuantas).flat_map(|ix| [s.entra, s.sale].map(|borde| (ix, borde))) {
                let [antes, despues] = [borde - 0.1, borde + 0.1].map(|x| haz.altura(&s, ix, x, 2., 0.));
                assert!((antes - despues).abs() < 0.3, "{id} {ix}: {antes} {despues}");
            }
        }
    }

    #[test]
    fn solo_se_abre_si_hay_margen() {
        let abierto = |s: &Sitio| {
            let haz = Haz::de(1);
            haz.fibra(s, haz.cuantas - 1, 0., None).en(s.der) - haz.fibra(s, 0, 0., None).en(s.der)
        };
        assert!(abierto(&sitio(3_170., 1_300.)) > 500.);
        assert!(abierto(&sitio(1_230., 900.)) > 80.);
        assert!(abierto(&sitio(480., 700.)) < 48.);
        assert!(sitio(3_170., 1_300.).holgado() && !sitio(480., 700.).holgado());
    }
}
