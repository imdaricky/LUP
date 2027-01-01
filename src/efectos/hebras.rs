// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! Las hebras de detrás del cuadro de empezar (del «Threads» de React Bits): entra una, la tuya, y
//! al otro lado salen tantas azules como IA has elegido.
//!
//! Corren cuando escribes o pasa el ratón, y se apartan de él. Después se calman, pero no se paran. En el
//! cuadro, además, se asoma el lobo, y el borde se enciende por donde pasa el ratón.

use std::time::Duration;

use gpui_kit::*;

use super::borde::junto_al_raton;
use super::lobo::Asomado;
use super::reloj::{self, SeMueve};
use super::{EN_CALMA, Fibra, Trazo, acerca, frena, suave};
use crate::marca::Cara;
use crate::tema::{ConTintes as _, Tintes};

/// De cuántas fibras está hecha.
const FIBRAS: usize = 34;
/// Lo que tarda en entrar la primera vez, en segundos.
const ENTRA: f32 = 1.4;
/// Las ganas con las que corren si no pasa nada: ninguna se mueve más de medio píxel por pasada.
const CALMA: f32 = 0.085;
/// Se dibuja un punto cada tantos píxeles, y se une con curvas. Donde las aparta el ratón hacen falta más.
const PUNTO: f32 = 48.;
const PUNTO_CON_RATON: f32 = 20.;
/// Lo que mide el lobo, y lo que hay de él al lado derecho del cuadro.
const LOBO: f32 = 100.;
const DESDE_EL_BORDE: f32 = 26.;
/// Lo que tienen de redondo las esquinas del cuadro.
const ESQUINA: f32 = 11.;

pub struct Hebras {
    /// El cuadro y lo que se ve alrededor, desde que se coloca por primera vez.
    puestas: Option<(Bounds<Pixels>, Bounds<Pixels>)>,
    postura: Postura,
    /// En la última pasada aún llegaban de fuera.
    entrando: bool,
    /// Con cuántas ganas corren, de 0 a 1.
    brio: f32,
    raton: Option<Point<f32>>,
    elegidas: Vec<bool>,
    lobo: Asomado,
}

/// Lo que hace falta para dibujarlas.
#[derive(Clone, Debug, PartialEq)]
struct Postura {
    /// Lo que llevan corrido.
    corrido: f32,
    /// Cuánto han entrado, de 0 a 1.
    entrado: f32,
    /// Dónde notan el ratón, que va un poco por detrás de él, y cuánto.
    nota: Point<f32>,
    cuanto: f32,
    /// Cuánta luz tiene ya cada IA.
    luces: Vec<f32>,
}

/// Lo que se ve a los lados del cuadro.
#[derive(Clone, Copy, Debug)]
struct Sitio {
    izq: f32,
    der: f32,
    /// Los lados del cuadro y la altura de su mitad.
    entra: f32,
    sale: f32,
    centro: f32,
    /// Cuánto se pueden abrir hacia arriba y hacia abajo.
    sube: f32,
    baja: f32,
}

impl Sitio {
    fn de(cuadro: Bounds<Pixels>, visto: Bounds<Pixels>) -> Self {
        let v = f32::from;
        let (sale, der, centro) = (v(cuadro.right()), v(visto.right()), v(cuadro.center().y));
        // Si al lado casi no hay sitio, tampoco se abren: saldrían de punta.
        let cabe = ((der - sale) * 0.8).max(0.);
        Self {
            izq: v(visto.left()),
            der,
            entra: v(cuadro.left()),
            sale,
            centro,
            sube: ((centro - v(visto.top())) * 0.86).clamp(0., 300.).min(cabe),
            baja: ((v(visto.bottom()) - centro) * 0.86).clamp(0., 440.).min(cabe),
        }
    }
}

impl Postura {
    /// Lo que ocupa la fibra dentro de la hebra cuando van juntas. `cual` va de 0, la de arriba, a 1.
    fn junta(cual: f32) -> f32 {
        (cual - 0.5) * 10.
    }

    /// Por dónde pasa a la izquierda del cuadro: juntas, subiendo hasta él.
    fn al_entrar(&self, s: &Sitio, cual: f32, x: f32) -> f32 {
        let parte = (x - s.izq) / (s.entra - s.izq).max(1.);
        let (t, ancho) = (self.corrido, (s.entra - s.izq).min(400.) / 400.);
        let lejos = 1. - suave(parte);
        let sube = lejos * (96. + 34. * (t * 0.7).sin()) * ancho;
        let ondea = 13. * ancho * (parte * 6.3 - t * 1.9).sin() * (0.35 + lejos);
        let suelta = 3.4 * (x * 0.021 - t * 2.3 + cual * 19.).sin();
        self.aparta(x, s.centro + Self::junta(cual) + sube + ondea + suelta)
    }

    /// Por dónde pasa a la derecha: se van soltando y se abren.
    fn al_salir(&self, s: &Sitio, cual: f32, x: f32) -> f32 {
        let parte = (x - s.sale) / (s.der - s.sale).max(1.);
        let t = self.corrido;
        let abre = suave((parte - cual * 0.24) / 0.8);
        let va = -s.sube + (s.sube + s.baja) * cual;
        let ondea =
            30. * (parte * 4.4 - t * 1.3 + cual * 5.3).sin() + 13. * (parte * 9.7 - t * 2.1 + cual * 12.1).sin();
        let suelta = 3.4 * (x * 0.021 - t * 2.3 + cual * 19.).sin();
        let ondea = ondea * (s.sube + s.baja) / 740.;
        self.aparta(x, s.centro + Self::junta(cual) * (1. - abre) + suelta + abre * (va + ondea))
    }

    /// Se hacen a un lado cuando pasa el ratón, como si las abriera con el dedo.
    fn aparta(&self, x: f32, y: f32) -> f32 {
        if self.cuanto == 0. {
            return y;
        }
        let (dx, dy) = (x - self.nota.x, y - self.nota.y);
        let tira = self.cuanto * (-(dx * dx + dy * dy) / (2. * 70. * 70.)).exp();
        y + 30. * tira * (dy / 14.).tanh()
    }

    fn pinta(&self, s: &Sitio, t: &Tintes, window: &mut Window) {
        // Por dentro del cuadro no se ven: acaban justo en su borde.
        let entran = suave(self.entrado / 0.4);
        let hasta = s.izq + (s.entra + 1. - s.izq) * entran;
        let sale = s.sale - 1.;
        let llega = |parte: f32| sale + (s.der - sale) * parte;
        let abren = frena((self.entrado - 0.35) / 0.65);
        // Unas pocas se ven más y las otras hacen fondo. Las que brillan igual se pintan de una vez.
        for brillo in 0..5 {
            let peso = brillo as f32 / 4.;
            let color = t.lana().opacity(0.07 + 0.25 * peso * peso);
            let (mut dentro, mut fuera) = (Trazo::nuevo(), Trazo::nuevo());
            for ix in (0..FIBRAS).filter(|ix| (ix * 7) % 5 == brillo) {
                let cual = ix as f32 / (FIBRAS - 1) as f32;
                // Mientras llegan, la punta va deshilachada.
                let detras = 90. * ((ix * 13) % 7) as f32 / 6.;
                self.traza(&mut dentro, s.izq, hasta - detras * (1. - entran), 1., |x| self.al_entrar(s, cual, x));
                self.traza(&mut fuera, sale, llega(abren) - detras * (1. - abren), 1., |x| self.al_salir(s, cual, x));
            }
            let hacia_dentro = linear_gradient(
                90.,
                linear_color_stop(color.opacity(0.1), 0.),
                linear_color_stop(color, 1.),
            );
            dentro.pinta(hacia_dentro, window);
            fuera.pinta(se_pierde(color), window);
        }
        let cuantas = self.luces.len() as f32;
        for (ix, luz) in self.luces.iter().enumerate() {
            let cual = (ix as f32 + 0.5) / cuantas;
            let mut azul = Trazo::nuevo();
            self.traza(&mut azul, sale, llega(suave(*luz).min(abren)), 2., |x| self.al_salir(s, cual, x));
            azul.pinta(se_pierde(t.azul()), window);
        }
    }

    fn traza(&self, trazo: &mut Trazo, desde: f32, hasta: f32, grueso: f32, altura: impl Fn(f32) -> f32) {
        if hasta - desde >= 1. {
            let punto = if self.cuanto > 0. { PUNTO_CON_RATON } else { PUNTO };
            trazo.tira(&Fibra::nueva(desde, hasta, punto, altura).trozo(desde, hasta), |_| grueso);
        }
    }
}

/// Hacia fuera se van apagando.
fn se_pierde(color: Hsla) -> Background {
    linear_gradient(90., linear_color_stop(color, 0.), linear_color_stop(color.opacity(0.25), 1.))
}

impl Hebras {
    pub fn nuevas() -> Self {
        let postura = Postura { corrido: 0., entrado: 1., nota: point(0., 0.), cuanto: 0., luces: vec![] };
        Self {
            puestas: None,
            postura,
            entrando: false,
            brio: CALMA,
            raton: None,
            elegidas: vec![],
            lobo: Asomado::nuevo(0),
        }
    }

    /// Les guarda el sitio en el cuadro que las lleva.
    pub fn en_su_sitio(hebras: &Entity<Self>) -> impl IntoElement + use<> {
        let hebras = hebras.clone();
        let coloca = move |cuadro, window: &mut Window, cx: &mut App| {
            let visto = window.content_mask().bounds;
            hebras.update(cx, |hebras, _| hebras.puestas = Some((cuadro, visto)));
            reloj::pon(&hebras, Self::pinta, window, cx);
        };
        canvas(coloca, |_, _, _, _| {}).absolute().inset_0()
    }

    /// Cuánto han entrado, de 0 a 1. Lo demás de la pantalla entra a su paso.
    pub fn entrado(&self) -> f32 {
        self.postura.entrado
    }

    pub fn entrando(&self) -> bool {
        self.entrando
    }

    /// Llegan desde fuera, como la primera vez.
    pub fn entran(&mut self, cx: &mut Context<Self>) {
        if !cx.reduce_motion() {
            (self.postura.entrado, self.entrando) = (0., true);
            self.corren(1., cx);
        }
    }

    /// Cuáles de las IA que hay están elegidas: cada una tiene su hebra.
    pub fn elige(&mut self, elegidas: Vec<bool>, cx: &mut Context<Self>) {
        if self.elegidas == elegidas {
            return;
        }
        // Si cambia cuántas hay, cambia por dónde va cada una: no hay luz que mover de una a otra.
        if self.elegidas.len() != elegidas.len() {
            self.postura.luces = elegidas.iter().map(|si| f32::from(*si)).collect();
        }
        self.elegidas = elegidas;
        self.corren(0.6, cx);
    }

    /// Si ya hay algo que mandar, el lobo abre el ojo y se asoma más.
    pub fn hay_algo(&mut self, algo: bool) {
        self.lobo.pon(if algo { Cara::Atenta } else { Cara::Tranquila }, false);
    }

    pub fn corren(&mut self, brio: f32, cx: &mut Context<Self>) {
        self.brio = self.brio.max(brio);
        reloj::mueve(cx);
    }

    /// Sin movimiento: cada cosa donde tenga que acabar.
    fn de_golpe(&mut self) {
        self.postura.entrado = 1.;
        self.postura.luces = self.elegidas.iter().map(|si| f32::from(*si)).collect();
        self.lobo.de_golpe();
    }

    /// Un paso más. Dice si ya solo queda la calma.
    fn paso(&mut self, pasa: f32) -> bool {
        let p = &mut self.postura;
        p.corrido += pasa * self.brio;
        p.entrado = (p.entrado + pasa / ENTRA).min(1.);
        let mut quieto = p.entrado == 1.;
        quieto &= acerca(&mut self.brio, CALMA, pasa, 0.7);
        quieto &= !self.lobo.pasa(pasa);
        for (luz, elegida) in p.luces.iter_mut().zip(&self.elegidas) {
            quieto &= acerca(luz, f32::from(*elegida), pasa, 0.22);
        }
        if let Some(raton) = self.raton {
            quieto &= acerca(&mut p.nota.x, raton.x, pasa, 0.09);
            quieto &= acerca(&mut p.nota.y, raton.y, pasa, 0.09);
        }
        quieto &= acerca(&mut p.cuanto, f32::from(self.raton.is_some()), pasa, 0.16);
        quieto
    }

    fn pinta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.de_golpe();
        }
        self.lobo.prepara(LOBO, window, cx);
        let (Some((cuadro, visto)), t) = (self.puestas, cx.t()) else { return };
        let Self { postura, lobo, .. } = self;
        postura.pinta(&Sitio::de(cuadro, visto), &t, window);
        junto_al_raton(cuadro, postura.nota, postura.cuanto, ESQUINA, t.lana(), window);
        // La primera vez sube cuando la hebra ya ha llegado al cuadro.
        let (der, borde) = (f32::from(cuadro.right()) - DESDE_EL_BORDE, f32::from(cuadro.top()));
        lobo.pinta(der, borde, LOBO, frena((postura.entrado - 0.4) / 0.35), &t, window);
        let este = cx.entity();
        window.on_mouse_event(move |raton: &MouseMoveEvent, fase, _, cx| {
            if fase == DispatchPhase::Bubble {
                let donde = visto.contains(&raton.position).then(|| raton.position.map(f32::from));
                este.update(cx, |este, cx| este.pasa_el_raton(donde, cx));
            }
        });
    }

    fn pasa_el_raton(&mut self, donde: Option<Point<f32>>, cx: &mut Context<Self>) {
        if self.raton == donde || cx.reduce_motion() {
            return;
        }
        if let Some(donde) = donde.filter(|_| self.postura.cuanto == 0.) {
            self.postura.nota = donde;
        }
        self.raton = donde;
        self.corren(0.45, cx);
    }
}

impl SeMueve for Hebras {
    fn pasa(&mut self, segundos: f32) -> Duration {
        self.entrando = self.postura.entrado < 1.;
        let quieto = self.paso(segundos);
        match (self.entrando, quieto) {
            (true, _) => Duration::from_millis(16),
            (_, false) => Duration::from_millis(30),
            _ => EN_CALMA,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, point, px, size};

    use super::{CALMA, FIBRAS, Hebras, Sitio};
    use crate::efectos::EN_CALMA;

    fn sitio(ancho: f32) -> Sitio {
        let visto = Bounds { origin: point(px(260.), px(40.)), size: size(px(ancho), px(900.)) };
        let cuadro = Bounds {
            origin: point(px(260. + (ancho - 632.) / 2.), px(260.)),
            size: size(px(632.), px(130.)),
        };
        Sitio::de(cuadro, visto)
    }

    fn todas() -> impl Iterator<Item = f32> {
        (0..FIBRAS).map(|ix| ix as f32 / (FIBRAS - 1) as f32)
    }

    fn lo_que_ocupan(alturas: impl Iterator<Item = f32>) -> f32 {
        let (menos, mas) = alturas.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        mas - menos
    }

    #[test]
    fn entra_una_y_salen_abiertas() {
        let (s, hebras) = (sitio(1_400.), Hebras::nuevas());
        let p = &hebras.postura;
        for x in [s.izq, (s.izq + s.entra) / 2., s.entra] {
            assert!(lo_que_ocupan(todas().map(|cual| p.al_entrar(&s, cual, x))) < 20.);
        }
        assert!(lo_que_ocupan(todas().map(|cual| p.al_salir(&s, cual, s.sale))) < 20.);
        assert!(lo_que_ocupan(todas().map(|cual| p.al_salir(&s, cual, s.der))) > 500.);
        // Las que se meten por debajo del cuadro no se le salen por arriba ni por abajo.
        for (x, cual) in todas().flat_map(|cual| [(s.sale - 8., cual)]) {
            assert!((p.al_salir(&s, cual, x) - s.centro).abs() < 50.);
        }
    }

    #[test]
    fn sin_sitio_al_lado_no_se_abren() {
        let s = sitio(680.);
        assert!(s.sube < 20. && s.baja < 20., "{s:?}");
    }

    #[test]
    fn se_calman_solas_pero_no_se_paran() {
        let mut hebras = Hebras::nuevas();
        hebras.brio = 1.;
        hebras.elegidas = vec![true, false];
        hebras.postura.luces = vec![0., 1.];
        let pasos = (0..400).take_while(|_| !hebras.paso(0.03)).count();
        assert!(pasos > 20 && pasos < 200, "{pasos}");
        assert_eq!(hebras.postura.luces, vec![1., 0.]);
        let antes = hebras.postura.corrido;
        hebras.paso(0.03);
        assert!(hebras.brio == CALMA && hebras.postura.corrido > antes);
    }

    #[test]
    fn en_calma_nada_se_mueve_mas_de_medio_pixel_por_pasada() {
        let (s, mut hebras) = (sitio(3_170.), Hebras::nuevas());
        for _ in 0..200 {
            let antes = hebras.postura.clone();
            hebras.postura.corrido += CALMA * EN_CALMA.as_secs_f32();
            let ahora = &hebras.postura;
            for (cual, parte) in todas().flat_map(|cual| (0..=20).map(move |n| (cual, n as f32 / 20.))) {
                let (entra, sale) = (s.izq + (s.entra - s.izq) * parte, s.sale + (s.der - s.sale) * parte);
                assert!((antes.al_entrar(&s, cual, entra) - ahora.al_entrar(&s, cual, entra)).abs() <= 0.5);
                assert!((antes.al_salir(&s, cual, sale) - ahora.al_salir(&s, cual, sale)).abs() <= 0.5);
            }
        }
    }

    #[test]
    fn se_apartan_del_raton() {
        let (s, mut hebras) = (sitio(1_400.), Hebras::nuevas());
        let x = s.entra - 60.;
        let antes = hebras.postura.al_entrar(&s, 0.8, x);
        (hebras.postura.nota, hebras.postura.cuanto) = (point(x, antes - 6.), 1.);
        assert!(hebras.postura.al_entrar(&s, 0.8, x) > antes + 8.);
    }
}
