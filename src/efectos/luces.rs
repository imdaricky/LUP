// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que viaja por el haz: el pellizco de cada letra y las luces que van y vienen.

/// Lo deprisa que se aleja un pellizco, en píxeles por segundo; lo ancho que es y lo que tarda en apagarse.
const CORRE: f32 = 420.;
const ANCHO: f32 = 21.;
const SE_APAGA: f32 = 0.55;
/// Lo más que se aparta una fibra de su sitio, en partes de media franja.
pub(super) const TOPE: f32 = 0.7;

struct Pellizco {
    x: f32,
    fuerza: f32,
    lleva: f32,
}

impl Pellizco {
    fn queda(&self) -> f32 {
        self.fuerza * (-self.lleva / SE_APAGA).exp()
    }
}

/// Los pellizcos que aún se notan. Cada uno levanta las fibras y se parte en dos ondas que se alejan, como en
/// una cuerda.
#[derive(Default)]
pub(super) struct Pellizcos {
    vivos: Vec<Pellizco>,
}

impl Pellizcos {
    pub fn da(&mut self, x: f32) {
        // Cuanto más se está moviendo ya, menos añade: escribir deprisa no es un terremoto.
        let ya: f32 = self.vivos.iter().map(|uno| uno.queda().abs()).sum();
        self.vivos.push(Pellizco { x, fuerza: -TOPE / (1. + ya * 0.3), lleva: 0. });
    }

    pub fn pasa(&mut self, segundos: f32) {
        self.vivos.iter_mut().for_each(|uno| uno.lleva += segundos);
        self.vivos.retain(|uno| uno.queda().abs() > 0.02);
    }

    pub fn quietos(&self) -> bool {
        self.vivos.is_empty()
    }

    /// Lo que mueven a las fibras en ese sitio.
    pub fn en(&self, x: f32) -> f32 {
        let onda = |lejos: f32| (-lejos * lejos / (2. * ANCHO * ANCHO)).exp();
        let todos: f32 = self
            .vivos
            .iter()
            .map(|uno| {
                let (lejos, andado) = (x - uno.x, CORRE * uno.lleva);
                uno.queda() * (onda(lejos - andado) + onda(lejos + andado)) / 2.
            })
            .sum();
        TOPE * (todos / TOPE).tanh()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum De {
    /// Lo que mandas: sale del cuadro hacia la derecha.
    Ti,
    /// Lo que va llegando de la IA: viene por la azul hacia el cuadro.
    Ella,
    /// La última pasada, al acabar: por todas las fibras.
    Todas,
}

impl De {
    /// Lo que mide su cola, lo gruesa que es y lo que se adelantan unas fibras a otras.
    pub fn estela(self) -> (f32, f32, f32) {
        match self {
            De::Ti => (170., 2.2, 60.),
            De::Ella => (150., 3.2, 0.),
            De::Todas => (240., 1.5, 190.),
        }
    }
}

pub(super) struct Luz {
    pub de: De,
    sale: f32,
    llega: f32,
    lleva: f32,
}

impl Luz {
    pub fn nueva(de: De, sale: f32, llega: f32) -> Self {
        Self { de, sale, llega, lleva: 0. }
    }

    fn tarda(&self) -> f32 {
        0.55 + (self.llega - self.sale).abs() / 2_400.
    }

    /// 1 si corre hacia la derecha y -1 si viene.
    pub fn hacia(&self) -> f32 {
        (self.llega - self.sale).signum()
    }

    /// Por dónde va, y cuánto brilla: entra y sale sin encenderse de golpe.
    pub fn va(&self) -> (f32, f32) {
        let parte = self.lleva / self.tarda();
        let brilla = (parte / 0.12).min((1. - parte) / 0.18).clamp(0., 1.);
        (self.sale + (self.llega - self.sale) * parte, brilla)
    }

    /// Devuelve si le queda camino.
    pub fn pasa(&mut self, segundos: f32) -> bool {
        self.lleva += segundos;
        self.lleva < self.tarda()
    }
}

#[cfg(test)]
mod pruebas {
    use super::{CORRE, De, Luz, Pellizcos, TOPE};

    fn mueve(pellizcos: &Pellizcos) -> f32 {
        (0..=100).map(|n| pellizcos.en(n as f32 * 8.).abs()).fold(0., f32::max)
    }

    #[test]
    fn un_pellizco_se_va_hacia_los_dos_lados_y_se_apaga() {
        let mut pellizcos = Pellizcos::default();
        pellizcos.da(400.);
        assert!(pellizcos.en(400.).abs() > 0.3);
        pellizcos.pasa(0.2);
        let lejos = CORRE * 0.2;
        assert!(pellizcos.en(400.).abs() < 0.05);
        assert!(pellizcos.en(400. - lejos).abs() > 0.08 && pellizcos.en(400. + lejos).abs() > 0.08);
        (0..60).for_each(|_| pellizcos.pasa(0.033));
        assert!(pellizcos.quietos());
    }

    #[test]
    fn escribir_deprisa_no_es_un_terremoto() {
        let mut pellizcos = Pellizcos::default();
        let mut mas: f32 = 0.;
        for letra in 0..80 {
            pellizcos.da(300. + letra as f32 * 7.);
            for _ in 0..3 {
                mas = mas.max(mueve(&pellizcos));
                pellizcos.pasa(0.02);
            }
        }
        assert!(mas <= TOPE, "{mas}");
        // Y no se acumulan: siempre hay pocos vivos.
        assert!(pellizcos.vivos.len() < 40, "{}", pellizcos.vivos.len());
    }

    #[test]
    fn una_luz_sale_llega_y_se_va() {
        let mut luz = Luz::nueva(De::Ella, 900., 20.);
        assert_eq!(luz.va(), (900., 0.));
        let mut antes = 900.;
        while luz.pasa(0.033) {
            let (x, brilla) = luz.va();
            assert!(x < antes && x >= 20. && (0. ..=1.).contains(&brilla));
            antes = x;
        }
        assert!(antes < 80.);
    }
}
