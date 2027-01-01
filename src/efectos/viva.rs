// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! El hilo de la conversación, dibujado: el haz de cada chat, que pasa por encima del cuadro de escribir y por
//! detrás del lobo, y cuenta lo que va pasando. La hebra azul es la voz de la IA.

use std::f32::consts::TAU;
use std::time::Duration;

use gpui_kit::*;

use super::haz::{CALMA, Haz, Sitio};
use super::lobo::Asomado;
use super::luces::{De, Luz, Pellizcos};
use super::nudo::{Corte, Nudo};
use super::reloj::{self, SeMueve};
use super::{Curva, EN_CALMA, Fibra, Trazo, acerca, frena, suave};
use crate::hilo::Estado;
use crate::marca::Cara;
use crate::tema::{ConTintes as _, Tintes};

/// Lo que mide la franja por la que pasa, encima del cuadro, y lo que mide si el hueco es muy bajo.
pub const FRANJA: Pixels = px(48.);
pub const FRANJA_BAJA: Pixels = px(28.);

const LOBO: f32 = 66.;
/// Lo que hay del lobo al lado derecho del cuadro, y del nudo al lobo.
const DESDE_EL_BORDE: f32 = 22.;
const HASTA_EL_NUDO: f32 = 56.;

/// Lo deprisa que corre cuando la IA trabaja, en radianes por segundo.
const CORRE: f32 = 2.3;
/// Lo que tarda en entrar un chat nuevo, en segundos.
const ENTRA: f32 = 0.85;
/// Si pasa este rato sin nada que hacer, el lobo se duerme.
const SE_DUERME: f32 = 120.;
/// Si la IA lleva este rato callada, su hebra late.
const CALLADA: f32 = 1.2;
/// Entre una luz de las que llegan y la siguiente hay por lo menos esto.
const ENTRE_LUCES: f32 = 0.22;

pub struct Viva {
    haz: Haz,
    lobo: Asomado,
    /// La franja que le deja el pie y el hueco entero, desde que se coloca por primera vez.
    puesta: Option<(Bounds<Pixels>, Bounds<Pixels>)>,
    estado: Estado,
    /// Hay algo escrito en el cuadro.
    escribes: bool,
    /// Lo que lleva corrido y lo deprisa que va ahora.
    corrido: f32,
    brio: f32,
    /// Cuánto ha entrado, y cuánto hay de nudo y de rotura, de 0 a 1.
    entrado: f32,
    nudo: f32,
    rota: f32,
    /// Los segundos que lleva sin llegar nada, y cuánto se nota que late.
    callada: f32,
    late: f32,
    luces: Vec<Luz>,
    pellizcos: Pellizcos,
    /// Los segundos que lleva todo parado, y los que lleva a la vista.
    parada: f32,
    segundos: f32,
}

/// Cada cuánto hay que pintar según lo deprisa que se mueva lo que se mueve.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ritmo {
    Calma,
    Corre,
    Deprisa,
}

impl Viva {
    /// `entra` es para los chats que se acaban de empezar: llega desde fuera, como en el principio.
    pub fn nueva(id: u64, entra: bool) -> Self {
        Self {
            haz: Haz::de(id),
            lobo: Asomado::nuevo(id),
            puesta: None,
            estado: Estado::default(),
            escribes: false,
            corrido: 0.,
            brio: CALMA,
            entrado: if entra { 0. } else { 1. },
            nudo: 0.,
            rota: 0.,
            callada: 0.,
            late: 0.,
            luces: vec![],
            pellizcos: Pellizcos::default(),
            parada: 0.,
            segundos: 0.,
        }
    }

    /// Dónde le toca: la franja de encima del cuadro y el hueco entero del chat.
    pub fn coloca(&mut self, franja: Bounds<Pixels>, hueco: Bounds<Pixels>) {
        self.puesta = Some((franja, hueco));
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
        let Some(s) = self.sitio() else { return };
        // Cuando acaba, la cola ya está fuera.
        let (cola, _, desfase) = de.estela();
        let (izq, sobra) = (if s.holgado() { s.entra } else { s.izq }, cola + desfase);
        let (sale, llega) = match de {
            De::Ti => (s.entra, s.der + sobra),
            De::Ella => (s.der, izq - sobra),
            De::Todas => (izq, s.der + sobra),
        };
        self.luces.retain(|luz| de == De::Ella || luz.de != de);
        self.luces.push(Luz::nueva(de, sale, llega));
    }

    fn ha_pasado_algo(&mut self, cx: &mut Context<Self>) {
        self.parada = 0.;
        reloj::mueve(cx);
    }

    fn cara(&self) -> Cara {
        if self.escribes || self.estado == Estado::Espera { Cara::Atenta } else { Cara::Tranquila }
    }

    fn trabaja(&self) -> bool {
        self.estado == Estado::Trabaja
    }

    /// Sin movimiento: cada cosa donde tenga que acabar.
    fn de_golpe(&mut self) {
        (self.entrado, self.brio, self.late) = (1., CALMA, 0.);
        self.nudo = f32::from(self.estado == Estado::Espera);
        self.rota = f32::from(self.estado == Estado::Fallo);
        self.luces.clear();
        self.pellizcos = Pellizcos::default();
        self.lobo.pon(self.cara(), false);
        self.lobo.de_golpe();
    }

    fn paso(&mut self, pasa: f32) -> Ritmo {
        self.segundos += pasa;
        self.callada += pasa;
        let atenta = self.trabaja() || self.escribes || self.estado == Estado::Espera;
        self.parada = if atenta { 0. } else { self.parada + pasa };
        self.lobo.pon(self.cara(), self.parada > SE_DUERME);

        let corre = if self.trabaja() { CORRE } else { CALMA };
        let quieta = acerca(&mut self.brio, corre, pasa, 0.45);
        self.corrido += self.brio * pasa;
        self.pellizcos.pasa(pasa);
        self.luces.retain_mut(|luz| luz.pasa(pasa));
        let late = self.trabaja() && self.callada > CALLADA;
        let sin_latir = acerca(&mut self.late, f32::from(late), pasa, 0.25) && !late;

        let mut asentado = llega_a(&mut self.entrado, 1., pasa / ENTRA);
        asentado &= llega_a(&mut self.nudo, f32::from(self.estado == Estado::Espera), pasa / 0.75);
        asentado &= llega_a(&mut self.rota, f32::from(self.estado == Estado::Fallo), pasa / 0.45);
        asentado &= !self.luces.iter().any(|luz| luz.de != De::Ella);
        let lobo_quieto = !self.lobo.pasa(pasa);
        let nada_corre = quieta && !self.trabaja() && self.luces.is_empty();
        if !asentado {
            Ritmo::Deprisa
        } else if nada_corre && sin_latir && self.pellizcos.quietos() && lobo_quieto {
            Ritmo::Calma
        } else {
            Ritmo::Corre
        }
    }
}

/// Avanza hasta `fin` sin frenar. Dice si ya está.
fn llega_a(ahora: &mut f32, fin: f32, avanza: f32) -> bool {
    *ahora = if *ahora < fin { (*ahora + avanza).min(fin) } else { (*ahora - avanza).max(fin) };
    *ahora == fin
}

impl SeMueve for Viva {
    fn pasa(&mut self, segundos: f32) -> Duration {
        match self.paso(segundos) {
            Ritmo::Calma => EN_CALMA,
            Ritmo::Corre => Duration::from_millis(33),
            Ritmo::Deprisa => Duration::from_millis(16),
        }
    }
}

/// Un trozo del recorrido, con cuánta luz tiene al empezar y al acabar.
struct Zona {
    de: f32,
    a: f32,
    luz: (f32, f32),
}

impl Zona {
    fn color(&self, color: Hsla) -> Background {
        let (de, a) = self.luz;
        linear_gradient(90., linear_color_stop(color.opacity(de), 0.), linear_color_stop(color.opacity(a), 1.))
    }
}

/// Lejos del cuadro se va apagando. Si no hay márgenes, es la franja y ya está. Se cortan en píxeles enteros:
/// si no, se vería la junta.
fn zonas(s: &Sitio, escala: f32) -> Vec<Zona> {
    if !s.holgado() {
        return vec![Zona { de: s.izq, a: s.der, luz: (1., 1.) }];
    }
    let [entra, sale] = [s.entra, s.sale].map(|x| (x * escala).round() / escala);
    vec![
        Zona { de: s.izq, a: entra, luz: (0.25, 1.) },
        Zona { de: entra, a: sale, luz: (1., 1.) },
        Zona { de: sale, a: s.der, luz: (1., 0.3) },
    ]
}

/// Lo que se montan dos trozos seguidos de la misma fibra, para que no se vea la junta.
const MONTA: f32 = 1.5;

impl Viva {
    /// Por dónde va. Hasta que se coloca por primera vez no se sabe.
    fn sitio(&self) -> Option<Sitio> {
        self.puesta.map(|(franja, hueco)| Sitio::de(franja, hueco))
    }

    pub fn pinta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.de_golpe();
        }
        self.lobo.prepara(LOBO, window, cx);
        self.dibuja(&cx.t(), window);
    }

    fn dibuja(&self, t: &Tintes, window: &mut Window) {
        let (Some((franja, _)), Some(mut s)) = (self.puesta, self.sitio()) else { return };
        // Respira: se hincha y se recoge un poco, muy despacio.
        s.media *= 0.95 + 0.05 * (self.segundos * 0.6).sin();
        let con_lobo = franja.size.height > FRANJA_BAJA;
        let ahi = s.sale - if con_lobo { DESDE_EL_BORDE + LOBO + HASTA_EL_NUDO } else { 90. };
        let (nudo, corte) = (Nudo::de(&s, ahi, self.nudo), Corte::de(&s, ahi, self.rota));

        let mueve = |x| self.pellizcos.en(x);
        let pulsa = (!self.pellizcos.quietos()).then_some(&mueve as &dyn Fn(f32) -> f32);
        let fibras = (0..self.haz.cuantas)
            .map(|ix| {
                let mut fibra = self.haz.fibra(&s, ix, self.corrido, pulsa);
                if let Some(nudo) = &nudo {
                    fibra = fibra.cambia(|x, y| nudo.junta(self.haz.lado(ix), x, y));
                }
                if let Some(corte) = corte.as_ref().filter(|_| ix == self.haz.azul) {
                    fibra = fibra.cambia(|x, y| corte.junta(x, y));
                }
                fibra
            })
            .collect();
        let dibujo = Dibujo { viva: self, s, fibras, nudo, corte };
        dibujo.entre_medias(t, window);
        for zona in zonas(&dibujo.s, window.scale_factor()) {
            dibujo.blancas(&zona, |ix| dibujo.trozos(ix, &zona), t, window);
            dibujo.azul(&zona, &dibujo.de_la_azul(&zona), t, window);
        }
        dibujo.cruza(t, window);
        dibujo.luces(t, window);
        if con_lobo {
            let sube = frena((self.entrado - 0.45) / 0.55);
            let borde = f32::from(franja.bottom());
            self.lobo.pinta(dibujo.s.sale - DESDE_EL_BORDE, borde, LOBO, sube, t, window);
        }
    }

    /// Hasta dónde ha entrado una fibra. Mientras llegan, la punta va deshilachada.
    fn punta(&self, s: &Sitio, ix: usize) -> f32 {
        let entra = frena(self.entrado / 0.9);
        s.izq + (s.der - s.izq) * entra - 90. * salteada(ix) * (1. - entra)
    }
}

/// De 0 a 1, distinto en cada fibra, para que no vayan todas a una.
fn salteada(ix: usize) -> f32 {
    ((ix * 13) % 7) as f32 / 6.
}

/// Lo que se va a pintar en esta pasada.
struct Dibujo<'a> {
    viva: &'a Viva,
    s: Sitio,
    fibras: Vec<Fibra>,
    nudo: Option<Nudo>,
    corte: Option<Corte>,
}

impl Dibujo<'_> {
    /// Lo que se ve de una fibra en una zona: entera, o en tres trozos si por medio está el nudo.
    fn trozos(&self, ix: usize, zona: &Zona) -> Vec<Curva> {
        let (fibra, hasta) = (&self.fibras[ix], zona.a.min(self.viva.punta(&self.s, ix)));
        if hasta - zona.de < 1. {
            return vec![];
        }
        match &self.nudo {
            Some(nudo) if nudo.lados().0 > zona.de && nudo.lados().1 < hasta => {
                let (izq, der) = nudo.lados();
                let lazo = nudo.vuelta(self.viva.haz.lado(ix), fibra);
                vec![fibra.trozo(zona.de, izq + MONTA), lazo, fibra.trozo(der - MONTA, hasta)]
            }
            _ => vec![fibra.trozo(zona.de, hasta)],
        }
    }

    /// Lo mismo con la azul, que además puede estar partida.
    fn de_la_azul(&self, zona: &Zona) -> Vec<Curva> {
        let ix = self.viva.haz.azul;
        match &self.corte {
            Some(corte) if corte.lados().0 > zona.de && corte.lados().1 < zona.a => {
                let ((izq, der), fibra) = (corte.lados(), &self.fibras[ix]);
                let mut curvas = corte.cabos(fibra);
                curvas.extend([fibra.trozo(zona.de, izq + MONTA), fibra.trozo(der - MONTA, zona.a)]);
                curvas
            }
            _ => self.trozos(ix, zona),
        }
    }

    /// Al abrirse hay sitio de sobra: entre cada dos fibras nace otra más tenue.
    fn entre_medias(&self, t: &Tintes, window: &mut Window) {
        let s = &self.s;
        if !s.holgado() {
            return;
        }
        let mut trazo = Trazo::nuevo();
        for (ix, dos) in self.fibras.windows(2).enumerate() {
            let hasta = s.der.min(self.viva.punta(s, ix));
            if hasta - s.sale > 1. {
                trazo.tira(&Fibra::entre(&dos[0], &dos[1]).trozo(s.sale, hasta), |_| 1.);
            }
        }
        let zona = Zona { de: s.sale, a: s.der, luz: (0., 1.) };
        trazo.pinta(zona.color(t.lana().opacity(0.09)), window);
    }

    fn blancas(&self, zona: &Zona, curvas: impl Fn(usize) -> Vec<Curva>, t: &Tintes, window: &mut Window) {
        let haz = &self.viva.haz;
        for (brillo, luz) in [0.13, 0.25, 0.46].into_iter().enumerate() {
            let mut trazo = Trazo::nuevo();
            for ix in (0..haz.cuantas).filter(|ix| *ix != haz.azul && haz.brillo(*ix) == brillo) {
                let grueso = |punto: Point<f32>| haz.grueso(ix, punto.x - self.s.entra, self.viva.corrido);
                curvas(ix).iter().for_each(|curva| trazo.tira(curva, grueso));
            }
            trazo.pinta(zona.color(t.lana().opacity(luz)), window);
        }
    }

    /// La voz de la IA. En calma está a media luz y trabajando brilla: así se sabe de un vistazo. Late cuando piensa,
    /// se enciende en el nudo y, si algo falla, se parte y se pone roja.
    fn azul(&self, zona: &Zona, curvas: &[Curva], t: &Tintes, window: &mut Window) {
        let viva = self.viva;
        let trabaja = ((viva.brio - CALMA) / (CORRE - CALMA)).clamp(0., 1.);
        let golpe = 0.5 - 0.5 * (viva.callada * TAU * 0.8).cos();
        let (sube, baja) = (viva.late * golpe, viva.late * (1. - golpe));
        let atado = suave(viva.nudo) * (0.8 + 0.2 * (viva.segundos * 2.6).sin());
        let color = t.azul().blend(t.grana().opacity(suave(viva.rota)));
        let luz = 0.52 + 0.48 * trabaja.max(viva.nudo).max(viva.rota) - 0.45 * baja;
        let grueso = 2. + 1.4 * sube + 1. * viva.nudo;
        for (mas, luz) in [(9., 0.2 * sube.max(atado)), (3.8, 0.32 * sube.max(atado)), (0., luz)] {
            if luz > 0.005 {
                let mut trazo = Trazo::nuevo();
                let queda = |x| self.corte.as_ref().map_or(1., |corte| corte.queda(x));
                curvas.iter().for_each(|curva| trazo.tira(curva, |punto| (grueso + mas) * queda(punto.x)));
                trazo.pinta(zona.color(color.opacity(luz)), window);
            }
        }
    }

    /// El cabo que cierra el nudo pasa por delante y tapa al otro: así se lee que es un nudo.
    fn cruza(&self, t: &Tintes, window: &mut Window) {
        let Some(nudo) = self.nudo.as_ref().filter(|nudo| nudo.cerrado() > 0.) else { return };
        let haz = &self.viva.haz;
        let delante = |ix: usize| nudo.por_delante(haz.lado(ix), &self.fibras[ix]);
        let mut tapa = Trazo::nuevo();
        (0..haz.cuantas).for_each(|ix| tapa.tira(&delante(ix), |punto| nudo.tapa(punto)));
        tapa.pinta(t.pano().opacity(nudo.cerrado()), window);
        let zona = Zona { de: nudo.lados().0, a: nudo.lados().1, luz: (1., 1.) };
        self.blancas(&zona, |ix| vec![delante(ix)], t, window);
        self.azul(&zona, &[delante(haz.azul)], t, window);
    }

    fn luces(&self, t: &Tintes, window: &mut Window) {
        let haz = &self.viva.haz;
        for luz in &self.viva.luces {
            let brilla = luz.va().1;
            match luz.de {
                De::Ti => self.cometa(luz, &haz.repartidas(), t.lana().opacity(brilla), window),
                De::Ella => self.cometa(luz, &[haz.azul], t.azul_letra().opacity(brilla), window),
                De::Todas => {
                    let todas: Vec<usize> = (0..haz.cuantas).collect();
                    self.cometa(luz, &todas, t.lana().opacity(0.62 * brilla), window);
                }
            }
        }
    }

    /// Una luz con su cola, que queda por detrás de hacia donde corre.
    fn cometa(&self, luz: &Luz, cuales: &[usize], color: Hsla, window: &mut Window) {
        let ((cabeza, _), (cola, grueso, desfase), hacia) = (luz.va(), luz.de.estela(), luz.hacia());
        let (izq, der) = (self.s.izq, self.s.der);
        let (mut halo, mut nucleo) = (Trazo::nuevo(), Trazo::nuevo());
        for ix in cuales {
            let punta = cabeza - hacia * desfase * salteada(*ix);
            let (de, a) = ((punta - hacia * cola).clamp(izq, der), punta.clamp(izq, der));
            if (a - de).abs() < 2. {
                continue;
            }
            // De la cola a la punta engorda, y la punta acaba redonda.
            let cuerpo = |punto: Point<f32>| {
                let parte = 1. - ((punta - punto.x) * hacia / cola).clamp(0., 1.);
                grueso * parte.powf(1.3) * (1. - ((parte - 0.95) / 0.05).clamp(0., 1.).powi(2)).sqrt()
            };
            let curva = self.fibras[*ix].trozo(de.min(a), de.max(a));
            halo.tira(&curva, |punto| 3.4 * cuerpo(punto));
            nucleo.tira(&curva, cuerpo);
        }
        for (trazo, cuanta) in [(halo, 0.2), (nucleo, 1.)] {
            let (izq, der) = if hacia > 0. { (0., cuanta) } else { (cuanta, 0.) };
            let (izq, der) = (linear_color_stop(color.opacity(izq), 0.), linear_color_stop(color.opacity(der), 1.));
            trazo.pinta(linear_gradient(90., izq, der), window);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, point, px, size};

    use super::{CALLADA, De, EN_CALMA, Luz, Ritmo, SE_DUERME, Viva};
    use crate::hilo::Estado;

    fn viva(id: u64) -> Viva {
        let mut viva = Viva::nueva(id, false);
        let franja = Bounds { origin: point(px(16.), px(500.)), size: size(px(448.), px(48.)) };
        viva.coloca(franja, Bounds { origin: point(px(0.), px(0.)), size: size(px(480.), px(700.)) });
        viva
    }

    /// Las pasadas que da en unos segundos, cada una a su ritmo.
    fn vive(viva: &mut Viva, segundos: f32) -> Vec<Ritmo> {
        let (mut quedan, mut pasadas) = (segundos, vec![]);
        while quedan > 0. {
            let espera = match pasadas.last() {
                Some(Ritmo::Deprisa) => 0.016,
                Some(Ritmo::Corre) => 0.033,
                _ => EN_CALMA.as_secs_f32(),
            };
            pasadas.push(viva.paso(espera));
            quedan -= espera;
        }
        pasadas
    }

    #[test]
    fn en_calma_se_mueve_siempre_pero_gasta_poco() {
        let mut viva = viva(3);
        let antes = viva.corrido;
        let pasadas = vive(&mut viva, 60.).len() as f32 / 60.;
        assert!(viva.corrido > antes + 10.);
        // Las de calma y alguna más, cuando el lobo parpadea.
        assert!((12. ..14.5).contains(&pasadas), "{pasadas}");
    }

    #[test]
    fn cada_cosa_que_pasa_acaba_y_vuelve_la_calma() {
        let mut viva = viva(2);
        viva.pellizcos.da(200.);
        viva.luces.push(Luz::nueva(De::Ti, 0., 480.));
        viva.estado = Estado::Fallo;
        assert_eq!(viva.paso(0.03), Ritmo::Deprisa);
        vive(&mut viva, 3.);
        assert_eq!((viva.rota, viva.luces.len()), (1., 0));
        viva.estado = Estado::Quieta;
        let pasadas = vive(&mut viva, 3.);
        assert_eq!(viva.rota, 0.);
        assert!(pasadas.iter().rev().take(5).any(|ritmo| *ritmo == Ritmo::Calma));
    }

    #[test]
    fn si_piensa_y_no_llega_nada_su_hebra_late() {
        let mut viva = viva(1);
        viva.estado = Estado::Trabaja;
        vive(&mut viva, CALLADA - 0.2);
        assert_eq!(viva.late, 0.);
        vive(&mut viva, 2.);
        assert!(viva.late > 0.9);
        viva.callada = 0.;
        vive(&mut viva, 1.);
        assert!(viva.late < 0.1);
    }

    #[test]
    fn el_lobo_se_duerme_si_no_pasa_nada_y_no_mientras_trabaja() {
        let mut viva = viva(1);
        viva.estado = Estado::Trabaja;
        vive(&mut viva, SE_DUERME + 5.);
        assert_eq!(viva.parada, 0.);
        viva.estado = Estado::Quieta;
        vive(&mut viva, SE_DUERME + 5.);
        assert!(viva.parada > SE_DUERME);
        // Dormido gasta aún menos: solo la calma del haz.
        assert!(vive(&mut viva, 20.).iter().skip(1).all(|ritmo| *ritmo == Ritmo::Calma));
    }
}
