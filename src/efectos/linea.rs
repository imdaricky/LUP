// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! La línea en la que se escribe (del «PromptBar» de React Bits): no hay caja, el texto se apoya en ella y el lobo
//! se asoma por detrás. Cuenta lo que pasa sin palabras: se enciende al escribir, lleva luces cuando la IA trabaja,
//! respira si te espera y se pone roja si algo falla. La parte que está encendida siempre es lo que el chat lleva
//! lleno.

use std::time::Duration;

use gpui_kit::*;

use super::lobo::Asomado;
use super::luces::{De, Luz, Pellizcos};
use super::reloj::{self, SeMueve};
use super::{EN_CALMA, Fibra, Trazo, acerca, frena, halo, suave};
use crate::hilo::Estado;
use crate::marca::Cara;
use crate::tema::{ConTintes as _, Tintes};

/// Lo que mide el lobo que se asoma, y lo que hay de él al final de la línea.
pub const LOBO: f32 = 60.;
pub const DESDE_EL_FINAL: f32 = 14.;
/// Lo que hay que dejarle libre al texto para no meterse debajo de él.
pub const SITIO_DEL_LOBO: f32 = LOBO + DESDE_EL_FINAL + 12.;

/// Lo que tarda en llegar la primera vez, en segundos.
const ENTRA: f32 = 1.1;
/// Cada cuánto pasa una luz mientras trabaja, y lo que mide.
const VUELTA: f32 = 2.6;
const HAZ: f32 = 210.;
/// Si pasa este rato sin nada que hacer, el lobo se duerme.
const SE_DUERME: f32 = 120.;
/// Entre una luz de las que llegan y la siguiente hay por lo menos esto.
const ENTRE_LUCES: f32 = 0.22;
/// Lo que levanta cada letra, en píxeles.
const ONDA: f32 = 9.;

pub struct Linea {
    lobo: Asomado,
    /// Por dónde va, desde que se coloca por primera vez.
    puesta: Option<Bounds<Pixels>>,
    estado: Estado,
    /// Es la del cuadro en el que se está. Las demás se quedan apagadas.
    delante: bool,
    /// Hay algo escrito en el cuadro.
    escribes: bool,
    /// Cuánto lleva lleno el chat, de 0 a 1.
    lleno: f32,
    /// Lo que se ve de cada cosa ahora mismo, de 0 a 1.
    entrado: f32,
    viva: f32,
    se_ve_lleno: f32,
    trabaja: f32,
    espera: f32,
    rota: f32,
    callada: f32,
    parada: f32,
    /// En el último paso no quedaba nada por mover, y desde entonces no ha pasado nada.
    quieta: bool,
    segundos: f32,
    luces: Vec<Luz>,
    pellizcos: Pellizcos,
}

impl Linea {
    /// `entra`: llega desde fuera, como al abrir Lup o al empezar un chat.
    pub fn nueva(id: u64, entra: bool) -> Self {
        Self {
            lobo: Asomado::nuevo(id),
            puesta: None,
            estado: Estado::default(),
            delante: true,
            escribes: false,
            lleno: 0.,
            entrado: if entra { 0. } else { 1. },
            viva: 0.,
            se_ve_lleno: 0.,
            trabaja: 0.,
            espera: 0.,
            rota: 0.,
            callada: 0.,
            parada: 0.,
            quieta: false,
            segundos: 0.,
            luces: vec![],
            pellizcos: Pellizcos::default(),
        }
    }

    /// El sitio de la línea. Lo que se ve se pinta aparte, encima de lo quieto.
    pub fn en_su_sitio(linea: &Entity<Self>) -> impl IntoElement + use<> {
        let linea = linea.clone();
        let coloca = move |caja, window: &mut Window, cx: &mut App| {
            linea.update(cx, |linea, _| linea.puesta = Some(caja));
            reloj::pon(&linea, Self::pinta, window, cx);
        };
        canvas(coloca, |_, _, _, _| {}).flex_none().w_full().h(px(1.))
    }

    /// Cuánto ha entrado, de 0 a 1. Lo demás de la pantalla del principio entra a su paso.
    pub fn entrado(&self) -> f32 {
        self.entrado
    }

    pub fn entra(&mut self, cx: &mut Context<Self>) {
        if !cx.reduce_motion() {
            self.entrado = 0.;
            self.ha_pasado_algo(cx);
        }
    }

    pub fn pon_lleno(&mut self, lleno: f32) {
        let lleno = lleno.clamp(0., 1.);
        self.quieta &= self.lleno == lleno;
        self.lleno = lleno;
    }

    pub fn pon_delante(&mut self, delante: bool) {
        self.quieta &= self.delante == delante;
        self.delante = delante;
    }

    pub fn pasa_a(&mut self, estado: Estado, cx: &mut Context<Self>) {
        // Si se estaba mirando, «ha terminado» dura un instante: lo que cuenta es que ya no trabaja.
        if self.estado == Estado::Trabaja && matches!(estado, Estado::Lista | Estado::Quieta) {
            self.enciende(De::Todas);
        }
        if estado == Estado::Fallo {
            self.luces.clear();
        }
        self.estado = estado;
        self.ha_pasado_algo(cx);
    }

    /// Se ha escrito una letra. `cursor` es dónde, y `algo`, si queda algo escrito.
    pub fn escribe(&mut self, cursor: Option<f32>, algo: bool, cx: &mut Context<Self>) {
        self.escribes = algo;
        if let Some(x) = cursor {
            self.pellizcos.da(x);
        }
        self.ha_pasado_algo(cx);
    }

    /// Hay algo que mandar, aunque no se haya escrito: un archivo.
    pub fn hay_algo(&mut self, algo: bool) {
        self.quieta &= self.escribes == algo;
        self.escribes = algo;
    }

    /// Lo escrito se va con la IA.
    pub fn manda(&mut self, cx: &mut Context<Self>) {
        self.enciende(De::Ti);
        self.ha_pasado_algo(cx);
    }

    /// Ha llegado algo de la IA: un trozo de texto, una herramienta.
    pub fn llega(&mut self, cx: &mut Context<Self>) {
        if self.callada > ENTRE_LUCES {
            self.enciende(De::Ella);
        }
        self.callada = 0.;
        self.ha_pasado_algo(cx);
    }

    fn enciende(&mut self, de: De) {
        let Some(caja) = self.puesta else { return };
        let (izq, der) = (f32::from(caja.left()), f32::from(caja.right()));
        let (sale, llega) = match de {
            De::Ti | De::Todas => (izq, der + HAZ),
            De::Ella => (der, izq - HAZ),
        };
        self.luces.retain(|luz| de == De::Ella || luz.de != de);
        self.luces.push(Luz::nueva(de, sale, llega));
    }

    fn ha_pasado_algo(&mut self, cx: &mut Context<Self>) {
        (self.parada, self.quieta) = (0., false);
        reloj::mueve(cx);
    }

    /// A dónde va cada cosa: encendida, trabajando, esperando y rota.
    fn quiere(&self) -> [f32; 4] {
        let viva = match (self.delante, self.escribes) {
            (true, true) => 1.,
            (true, false) => 0.35,
            (false, _) => 0.,
        };
        let si = |estado| f32::from(self.estado == estado);
        [viva, si(Estado::Trabaja), si(Estado::Espera), si(Estado::Fallo)]
    }

    fn mira(&mut self, atiende: bool) {
        let atento = self.delante && (self.escribes || self.estado == Estado::Espera);
        self.lobo.pon(if atento { Cara::Atenta } else { Cara::Tranquila }, !atiende);
    }

    /// Sin movimiento: cada cosa donde tenga que acabar.
    fn de_golpe(&mut self) {
        [self.viva, self.trabaja, self.espera, self.rota] = self.quiere();
        (self.entrado, self.se_ve_lleno) = (1., self.lleno);
        self.luces.clear();
        self.pellizcos = Pellizcos::default();
        self.mira(self.delante);
        self.lobo.de_golpe();
    }

    /// Un paso más. Dice si ya está todo quieto.
    fn paso(&mut self, pasa: f32) -> bool {
        self.segundos += pasa;
        self.callada += pasa;
        let atenta = self.escribes || matches!(self.estado, Estado::Trabaja | Estado::Espera);
        self.parada = if atenta { 0. } else { self.parada + pasa };
        self.mira(self.delante && self.parada < SE_DUERME);

        let [viva, trabaja, espera, rota] = self.quiere();
        self.entrado = (self.entrado + pasa / ENTRA).min(1.);
        let mut quieta = self.entrado == 1.;
        quieta &= acerca(&mut self.viva, viva, pasa, 0.14);
        quieta &= acerca(&mut self.se_ve_lleno, self.lleno, pasa, 0.5);
        quieta &= acerca(&mut self.trabaja, trabaja, pasa, 0.3) && trabaja == 0.;
        quieta &= acerca(&mut self.espera, espera, pasa, 0.3) && espera == 0.;
        quieta &= acerca(&mut self.rota, rota, pasa, 0.2);
        self.pellizcos.pasa(pasa);
        self.luces.retain_mut(|luz| luz.pasa(pasa));
        quieta &= !self.lobo.pasa(pasa);
        self.quieta = quieta && self.luces.is_empty() && self.pellizcos.quietos();
        self.quieta
    }

    fn pinta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.de_golpe();
        }
        self.lobo.prepara(LOBO, window, cx);
        let (Some(caja), t) = (self.puesta, cx.t()) else { return };
        let (izq, der, y) = (f32::from(caja.left()), f32::from(caja.right()), f32::from(caja.top()));
        // El lobo va detrás: la línea pasa por encima de él.
        let sube = frena((self.entrado - 0.5) / 0.5);
        self.lobo.pinta(der - DESDE_EL_FINAL, y, LOBO, sube, &t, window);
        let raya = Raya { izq, der: izq + (der - izq) * suave(self.entrado / 0.7), y, pellizcos: &self.pellizcos };
        self.la_linea(&raya, &t, window);
    }

    fn la_linea(&self, raya: &Raya, t: &Tintes, window: &mut Window) {
        let respira = 0.72 + 0.28 * (self.segundos * 2.4).sin();
        let base = t.lana().opacity(0.20 + 0.10 * self.viva);
        raya.pinta(raya.izq, raya.der, 1., base.into(), window);
        // Lo que lleva lleno, con la punta más encendida.
        let punta = raya.izq + (raya.der - raya.izq) * self.se_ve_lleno;
        if punta - raya.izq > 1. {
            let color = t.azul();
            let va = linear_gradient(
                90.,
                linear_color_stop(color.opacity(0.30), 0.),
                linear_color_stop(color.opacity(0.55 + 0.45 * self.viva), 1.),
            );
            raya.pinta(raya.izq, punta, 1.5, va, window);
        }
        // Al escribir se enciende desde donde se escribe; si te espera, entera.
        let encendida = (self.viva - 0.35).max(0.) / 0.65;
        if encendida > 0.01 {
            let medio = raya.izq + (raya.der - raya.izq) * 0.55;
            let va = |a: f32, b: f32| {
                let color = t.lana();
                linear_gradient(
                    90.,
                    linear_color_stop(color.opacity(a * encendida), 0.),
                    linear_color_stop(color.opacity(b * encendida), 1.),
                )
            };
            raya.pinta(raya.izq, medio, 1., va(0.9, 0.6), window);
            raya.pinta(medio, raya.der, 1., va(0.6, 0.15), window);
        }
        for (cuanto, color) in [(self.espera * respira, t.azul()), (self.rota, t.grana())] {
            if cuanto > 0.01 {
                raya.pinta(raya.izq, raya.der, 1.5, color.opacity(cuanto).into(), window);
                raya.resplandor(raya.izq, raya.der, color.opacity(0.5 * cuanto), window);
            }
        }
        if self.trabaja > 0.01 {
            let parte = (self.segundos / VUELTA).fract();
            let cabeza = raya.izq + (raya.der - raya.izq + HAZ) * parte;
            raya.haz(cabeza, 1., HAZ, t.azul(), self.trabaja, window);
        }
        for luz in &self.luces {
            let (cabeza, brilla) = luz.va();
            let color = if luz.de == De::Ella { t.azul() } else { t.lana() };
            raya.haz(cabeza, luz.hacia(), HAZ * 0.8, color, brilla, window);
        }
    }
}

/// Por dónde va la línea. Es recta menos por donde la ha levantado una letra.
struct Raya<'a> {
    izq: f32,
    der: f32,
    y: f32,
    pellizcos: &'a Pellizcos,
}

impl Raya<'_> {
    fn pinta(&self, de: f32, a: f32, grueso: f32, color: Background, window: &mut Window) {
        let (de, a) = (de.max(self.izq), a.min(self.der));
        if a - de < 0.5 {
            return;
        }
        if self.pellizcos.quietos() {
            let caja = Bounds::new(point(px(de), px(self.y - grueso / 2. + 0.5)), size(px(a - de), px(grueso)));
            return window.paint_quad(fill(caja, color));
        }
        let mut trazo = Trazo::nuevo();
        let altura = |x: f32| self.y + 0.5 + ONDA * self.pellizcos.en(x);
        trazo.tira(&Fibra::nueva(de, a, 14., altura).trozo(de, a), |_| grueso);
        trazo.pinta(color, window);
    }

    /// Una luz con la cabeza en `x` y la cola por detrás.
    fn haz(&self, x: f32, hacia: f32, mide: f32, color: Hsla, cuanto: f32, window: &mut Window) {
        let cola = x - mide * hacia;
        let (de, a) = (x.min(cola), x.max(cola));
        let (antes, luego) = if hacia > 0. { (0., cuanto) } else { (cuanto, 0.) };
        // Lo que se sale de la línea no se ve, y el color tiene que seguir en su sitio.
        let en = |x: f32| antes + (luego - antes) * ((x - de) / mide);
        let (ve_de, ve_a) = (de.max(self.izq), a.min(self.der));
        if ve_a - ve_de < 1. {
            return;
        }
        let va = linear_gradient(
            90.,
            linear_color_stop(color.opacity(en(ve_de)), 0.),
            linear_color_stop(color.opacity(en(ve_a)), 1.),
        );
        self.pinta(ve_de, ve_a, 2., va, window);
        if (self.izq..self.der).contains(&x) {
            self.resplandor(x - 20., x + 20., color.opacity(0.34 * cuanto), window);
        }
    }

    /// La luz que deja la línea alrededor: se pierde hacia todos los lados.
    fn resplandor(&self, de: f32, a: f32, color: Hsla, window: &mut Window) {
        let (de, a) = (de.max(self.izq), a.min(self.der));
        if a > de {
            let caja = Bounds::new(point(px(de), px(self.y - 0.5)), size(px(a - de), px(2.)));
            window.paint_drop_shadows(caja, Corners::all(px(1.)), &[halo(color, 16.)]);
        }
    }
}

impl SeMueve for Linea {
    fn sigue_detras(&self) -> bool {
        !self.quieta
    }

    fn pasa(&mut self, segundos: f32) -> Duration {
        let quieta = self.paso(segundos);
        match (self.entrado < 1. || !self.luces.is_empty() || !self.pellizcos.quietos(), quieta) {
            (true, _) => Duration::from_millis(16),
            (_, false) => Duration::from_millis(30),
            _ => EN_CALMA,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, point, px, size};

    use super::{De, Linea, SeMueve as _};
    use crate::hilo::Estado;

    fn puesta() -> Linea {
        let mut linea = Linea::nueva(1, false);
        linea.puesta = Some(Bounds::new(point(px(300.), px(900.)), size(px(1000.), px(1.))));
        linea
    }

    fn pasan(linea: &mut Linea, segundos: f32) -> bool {
        (0..(segundos / 0.03) as usize).map(|_| linea.paso(0.03)).last().unwrap()
    }

    #[test]
    fn se_queda_quieta_si_no_pasa_nada() {
        let mut linea = puesta();
        // Alguna vez parpadea: lo que cuenta es que la mayor parte del rato no pide nada.
        let quietas = (0..1_000).filter(|_| linea.paso(0.03)).count();
        assert!(quietas > 900, "{quietas}");
    }

    #[test]
    fn mientras_trabaja_o_te_espera_no_para() {
        for estado in [Estado::Trabaja, Estado::Espera] {
            let mut linea = puesta();
            linea.estado = estado;
            assert!(!pasan(&mut linea, 5.), "{estado:?}");
        }
    }

    #[test]
    fn detras_de_otra_ventana_solo_sigue_si_le_queda_algo() {
        let mut linea = puesta();
        linea.hay_algo(true);
        linea.pon_lleno(0.4);
        assert!(linea.sigue_detras());
        // En unos segundos llega a su sitio y se para, y lo que no cambia nada no la despierta.
        assert!((0..1_000).any(|_| linea.paso(0.03)));
        assert!(!linea.sigue_detras());
        linea.hay_algo(true);
        linea.pon_lleno(0.4);
        assert!(!linea.sigue_detras());
        linea.pon_lleno(0.5);
        assert!(linea.sigue_detras());
        linea.estado = Estado::Trabaja;
        assert!(!(0..1_000).any(|_| linea.paso(0.03)));
        assert!(linea.sigue_detras());
    }

    #[test]
    fn la_que_no_es_la_tuya_se_apaga() {
        let mut linea = puesta();
        linea.hay_algo(true);
        pasan(&mut linea, 2.);
        assert_eq!(linea.viva, 1.);
        linea.pon_delante(false);
        pasan(&mut linea, 2.);
        assert_eq!(linea.viva, 0.);
    }

    #[test]
    fn las_luces_pasan_y_se_van() {
        let mut linea = puesta();
        linea.enciende(De::Ti);
        linea.enciende(De::Ella);
        assert_eq!(linea.luces.len(), 2);
        pasan(&mut linea, 2.5);
        assert!(linea.luces.is_empty());
    }
}
