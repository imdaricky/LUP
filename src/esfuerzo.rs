// Adapta a Rust un componente de React Bits (https://github.com/DavidHDev/react-bits), Copyright (c) 2026 David Haz,
// bajo MIT + Commons Clause. No va bajo la licencia del resto: ver `src/efectos/LICENCIA-REACT-BITS.md`.

//! Cuánto piensa: una hebra que se lleva con el ratón. Cuanto más piensa, más hebras se le juntan y más se agitan; en los
//! extremos cede como una goma. La idea del tacto es de «Elastic Slider», de React Bits (`LICENCIAS.md`).

use std::cell::Cell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::efectos::{Fibra, Trazo, frena};
use crate::idioma::{di, t};
use crate::modelos::Regla;
use crate::piezas::Pulsable as _;
use crate::tema::ConTintes as _;

/// La persona quiere que piense eso.
pub struct Pide(pub &'static str);

/// Algo que va a su sitio con inercia, y al que se le puede cambiar el sitio a mitad de camino.
#[derive(Debug, Clone, Copy, Default)]
struct Muelle {
    x: f32,
    v: f32,
}

impl Muelle {
    /// `tarda` es lo que dura una ida y vuelta; con `freno` a 1 no se pasa de largo.
    fn va(&mut self, fin: f32, tarda: f32, freno: f32, pasa: f32) {
        let (fuerza, trozos) = (TAU / tarda, (pasa / 0.003).ceil().max(1.));
        let trozo = pasa / trozos;
        for _ in 0..trozos as usize {
            self.v += (fuerza * fuerza * (fin - self.x) - 2. * freno * fuerza * self.v) * trozo;
            self.x += self.v * trozo;
        }
    }

    fn llega(&mut self, fin: f32, poco: f32) -> bool {
        let llega = (self.x - fin).abs() < poco && self.v.abs() < poco * 12.;
        if llega {
            *self = Self { x: fin, v: 0. };
        }
        llega
    }
}

/// Lo más que cede por un extremo, en píxeles.
const CEDE: f32 = 26.;

/// Tirando más allá del final cede cada vez menos, y nunca más de `tope`.
fn goma(sobra: f32, tope: f32) -> f32 {
    2. * (1. / (1. + (-sobra / tope).exp()) - 0.5) * tope
}

/// Cómo se mueve, sin nada de cómo se ve.
#[derive(Debug, Default)]
struct Marcha {
    pasos: usize,
    /// Dónde está el nudo, de 0 a 1.
    en: Muelle,
    /// Lo que se ha estirado por un lado o por el otro, en píxeles.
    estira: Muelle,
    /// Cuánto se la tiene cogida, de 0 a 1.
    cogida: Muelle,
    /// Dónde está el dedo, mientras aprieta: puede ser más allá de los extremos.
    dedo: Option<f32>,
    /// El respingo de cada paso cuando se pasa por él.
    golpes: Vec<f32>,
}

impl Marcha {
    fn parte(&self, paso: usize) -> f32 {
        paso as f32 / (self.pasos.max(2) - 1) as f32
    }

    /// El paso que queda más cerca.
    fn cual(&self, parte: f32) -> usize {
        (parte.clamp(0., 1.) * (self.pasos.max(2) - 1) as f32).round() as usize
    }

    /// Da un salto en el tiempo. `fin` es el paso en el que se tiene que quedar. Dice si ya no se mueve nada.
    fn anda(&mut self, fin: usize, largo: f32, encima: bool, pasa: f32) -> bool {
        let antes = self.cual(self.en.x);
        let quieta = if let Some(dedo) = self.dedo {
            let dentro = dedo.clamp(0., 1.);
            self.en.va(dentro, 0.09, 1., pasa);
            self.estira = Muelle { x: goma((dedo - dentro) * largo, CEDE), v: 0. };
            false
        } else {
            let fin = self.parte(fin);
            self.en.va(fin, 0.34, 0.8, pasa);
            self.estira.va(0., 0.42, 0.42, pasa);
            self.en.llega(fin, 0.0008) & self.estira.llega(0., 0.08)
        };
        let coge = if self.dedo.is_some() { 1. } else if encima { 0.4 } else { 0. };
        self.cogida.va(coge, 0.3, 0.9, pasa);
        self.golpes.resize(self.pasos, 0.);
        self.golpes.iter_mut().for_each(|golpe| *golpe *= (-pasa / 0.16).exp());
        let ahora = self.cual(self.en.x);
        if ahora != antes {
            self.golpes[ahora] = 1.;
        }
        quieta & self.cogida.llega(coge, 0.004) & self.golpes.iter().all(|golpe| *golpe < 0.02)
    }

    /// Se le pide más de lo que hay: da contra el final y vuelve.
    fn topa(&mut self, hacia: isize) {
        self.estira.v = CEDE * 9. * hacia.signum() as f32;
    }
}

/// Cuántas hebras acompañan a la primera cuando piensa todo lo que puede.
const MAS: usize = 8;

/// Lo que se ve de la hebra número tal, de 0 a 1: van entrando de una en una.
fn se_ve(cual: usize, piensa: f32) -> f32 {
    if cual == 0 { 1. } else { (piensa * MAS as f32 - (cual - 1) as f32).clamp(0., 1.) }
}

/// Cuánto se abren a lo largo: nada donde salen ni en el nudo.
fn panza(u: f32) -> f32 {
    // Al final el seno queda una pizca por debajo de cero, y eso no se puede elevar.
    (u.clamp(0., 1.) * PI).sin().max(0.).powf(0.8)
}

pub struct Esfuerzo {
    regla: Regla,
    estrecha: bool,
    marcha: Marcha,
    /// Lo que se ha pedido y aún no sale en la regla.
    pedido: Option<usize>,
    /// Dónde está pintada la zona de arrastrar.
    zona: Rc<Cell<Bounds<Pixels>>>,
    encima: bool,
    /// El nombre que se va, el que llega y desde cuándo.
    dice: (Option<usize>, Option<usize>, Instant),
    ultima: Instant,
    /// Por dónde van las ondas: su velocidad cambia, y así no dan saltos.
    onda: f32,
    late: bool,
}

impl EventEmitter<Pide> for Esfuerzo {}

impl Esfuerzo {
    pub fn nuevo() -> Self {
        let regla = Regla { modelo: String::new(), pasos: vec![], en: None, a_mano: false };
        Self {
            regla,
            estrecha: false,
            marcha: Marcha::default(),
            pedido: None,
            zona: Rc::default(),
            encima: false,
            dice: (None, None, Instant::now()),
            ultima: Instant::now(),
            onda: 0.,
            late: false,
        }
    }

    /// Lo que hay ahora mismo. Se dice cada vez que se pinta la lista en la que está.
    pub fn pon(&mut self, regla: Regla, estrecha: bool) {
        self.estrecha = estrecha;
        if self.regla == regla {
            return;
        }
        self.pedido = None;
        if self.regla.pasos != regla.pasos {
            // Es la de otro modelo: sale ya en su sitio.
            self.marcha = Marcha { pasos: regla.pasos.len(), ..Default::default() };
            self.marcha.en.x = regla.en.map_or(0., |en| self.marcha.parte(en));
            self.dice = (None, regla.en, Instant::now() - Duration::from_secs(1));
        }
        self.regla = regla;
    }

    /// Se le ha pedido más, o menos, y ya está al final.
    pub fn topa(&mut self, hacia: isize, cx: &mut Context<Self>) {
        self.marcha.topa(hacia);
        cx.notify();
    }

    fn se_queda(&self) -> Option<usize> {
        self.pedido.or(self.regla.en)
    }

    /// El que se lee: arrastrando, el que quedaría si se soltara ahora.
    fn se_lee(&self) -> Option<usize> {
        self.marcha.dedo.map(|dedo| self.marcha.cual(dedo)).or_else(|| self.se_queda())
    }

    fn pide(&mut self, paso: usize, cx: &mut Context<Self>) {
        if self.se_queda() != Some(paso) || (self.pedido.is_none() && !self.regla.a_mano) {
            self.pedido = Some(paso);
            cx.emit(Pide(self.regla.pasos[paso].valor));
        }
        cx.notify();
    }

    /// Dónde cae el ratón, de 0 a 1 entre el primer paso y el último.
    fn parte_en(&self, x: Pixels) -> f32 {
        let zona = self.zona.get();
        let casilla = f32::from(zona.size.width) / self.regla.pasos.len() as f32;
        (f32::from(x - zona.left()) - casilla / 2.) / self.largo()
    }

    fn largo(&self) -> f32 {
        let (ancho, pasos) = (f32::from(self.zona.get().size.width), self.regla.pasos.len() as f32);
        (ancho * (1. - 1. / pasos)).max(1.)
    }

    fn lleva(&mut self, x: Pixels, cx: &mut Context<Self>) {
        self.marcha.dedo = Some(self.parte_en(x));
        cx.notify();
    }

    fn suelta(&mut self, cx: &mut Context<Self>) {
        if let Some(dedo) = self.marcha.dedo.take() {
            // Lo estirado vuelve con el impulso que llevara.
            self.pide(self.marcha.cual(dedo), cx);
        }
    }

    /// Pasa el tiempo y pide el fotograma siguiente, si hace falta: seguido mientras se mueve, y con calma si solo ondea.
    fn anda(&mut self, window: &Window, cx: &mut Context<Self>) {
        let pasa = self.ultima.elapsed().as_secs_f32().min(0.05);
        self.ultima = Instant::now();
        let fin = self.se_queda().unwrap_or(0);
        if cx.reduce_motion() {
            // Sin movimiento: cada cosa, en su sitio.
            self.marcha.en = Muelle { x: self.marcha.dedo.map_or(self.marcha.parte(fin), |dedo| dedo.clamp(0., 1.)), v: 0. };
            self.dice.2 = Instant::now() - Duration::from_secs(1);
            return;
        }
        self.onda += pasa * (1.1 + 4.6 * self.marcha.en.x.clamp(0., 1.));
        let quieta = self.marcha.anda(fin, self.largo(), self.encima, pasa);
        if !quieta || self.dice.2.elapsed() < CAMBIA {
            window.request_animation_frame();
        } else if !std::mem::replace(&mut self.late, true) {
            cx.spawn(async move |este, cx| {
                cx.background_executor().timer(Duration::from_millis(33)).await;
                este.update(cx, |este, cx| {
                    este.late = false;
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }
}

/// Lo que tarda un nombre en irse y el otro en llegar.
const CAMBIA: Duration = Duration::from_millis(240);
/// Lo alta que es la hebra, y la línea del nombre.
const ALTO: f32 = 46.;
const LINEA: f32 = 30.;

impl Render for Esfuerzo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let se_lee = self.se_lee();
        if se_lee != self.dice.1 {
            self.dice = (self.dice.1, se_lee, Instant::now());
        }
        self.anda(window, cx);
        div().v_flex().w_full().child(self.nombre(cx)).child(self.arrastra(window, cx))
    }
}

impl Esfuerzo {
    /// El nombre en grande, que entra por donde se mueve la hebra, y qué quiere decir.
    fn nombre(&self, cx: &App) -> impl IntoElement + use<> {
        let t = cx.t();
        let (antes, ahora, desde) = self.dice;
        let parte = frena(desde.elapsed().as_secs_f32() / CAMBIA.as_secs_f32());
        // Hacia más, el que llega sube; hacia menos, baja.
        let sentido = if ahora > antes { 1. } else { -1. };
        let en_grande = |paso: Option<usize>, baja: f32, se_ve: f32| {
            let nombre = paso.map_or(t!("Sin elegir"), |paso| self.regla.pasos[paso].nombre);
            let sitio = div().absolute().left_0().top(px(baja * LINEA)).opacity(se_ve).whitespace_nowrap();
            sitio.text_size(rems(1.45)).line_height(px(LINEA)).font_weight(FontWeight::SEMIBOLD).child(nombre)
        };
        let a_mano = self.pedido.is_some() || self.regla.a_mano || self.marcha.dedo.is_some();
        let color = if a_mano { t.azul_letra() } else { t.lana() };
        let grande = div().relative().flex_1().min_w_0().h(px(LINEA)).overflow_hidden().text_color(color);
        let grande = grande
            .when(parte < 1., |sitio| sitio.child(en_grande(antes, -sentido * parte * 0.7, 1. - parte)))
            .child(en_grande(ahora, sentido * (1. - parte) * 0.7, parte));
        let de_siempre = (!a_mano && ahora.is_some()).then(|| {
            div().flex_none().text_sm().text_color(t.lana_tenue()).child(t!("Lo suyo de siempre"))
        });
        let explica = ahora.map_or(t!("Elige cuánto quieres que piense"), |paso| di(self.regla.pasos[paso].explica));
        div()
            .v_flex()
            .child(div().h_flex().gap(px(12.)).child(grande).children(de_siempre))
            .child(div().truncate().text_sm().text_color(t.lana_tenue()).child(explica))
    }

    /// La hebra y los nombres de los pasos: se puede coger por cualquier sitio.
    fn arrastra(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let este = cx.entity().downgrade();
        let coge = cx.listener(|este, raton: &MouseDownEvent, window: &mut Window, cx| {
            // El teclado se queda donde estaba: si se fuera, la lista se cerraría.
            window.prevent_default();
            cx.stop_propagation();
            este.lleva(raton.position.x, cx);
        });
        let aqui = self.se_lee();
        let pasos: Vec<_> = (0..self.regla.pasos.len())
            .map(|paso| {
                let nivel = self.regla.pasos[paso];
                let es = aqui == Some(paso);
                div()
                    .id(("paso", paso))
                    .pulsable(nivel.nombre)
                    .flex_1()
                    .min_w_0()
                    .text_center()
                    .whitespace_nowrap()
                    .text_xs()
                    .line_height(rems(1.2))
                    .text_color(if es { t.lana() } else { t.lana_tenue() })
                    .when(!es, |paso| paso.hover(|paso| paso.text_color(t.lana_media())))
                    .child(nivel.corto)
                    .on_click(cx.listener(move |este, _, _, cx| este.pide(paso, cx)))
            })
            .collect();
        div()
            .id("arrastra")
            .v_flex()
            .when(self.estrecha, |zona| zona.mx(px(-8.)))
            .cursor(if self.marcha.dedo.is_some() { CursorStyle::ClosedHand } else { CursorStyle::OpenHand })
            .on_hover(cx.listener(|este, encima, _, cx| {
                este.encima = *encima;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, coge)
            .child(canvas(|_, _, _| {}, self.pinta(este, window, cx)).h(px(ALTO)).w_full())
            .child(div().flex().children(pasos))
    }

    /// Todo lo que se dibuja, y quién oye al ratón mientras la tiene cogida: puede salirse de aquí, y hasta de Lup.
    fn pinta(
        &self,
        este: WeakEntity<Self>,
        window: &Window,
        cx: &App,
    ) -> impl FnOnce(Bounds<Pixels>, (), &mut Window, &mut App) + 'static + use<> {
        let t = cx.t();
        let (zona, cogida, onda) = (self.zona.clone(), self.marcha.dedo.is_some(), self.onda);
        let a_mano = self.pedido.is_some() || self.regla.a_mano || cogida;
        // En azul, lo que se ha elegido; en blanco, lo suyo de siempre.
        let (luz, floja, fondo) = (if a_mano { t.azul() } else { t.lana() }, t.hebra_fuerte(), t.realce());
        let (pasos, se_sabe) = (self.regla.pasos.len(), self.se_lee().is_some());
        let (en, estira, coge) = (self.marcha.en, self.marcha.estira.x, self.marcha.cogida.x);
        let golpes = self.marcha.golpes.clone();
        let (quieto, escala) = (cx.reduce_motion(), window.scale_factor());
        move |sitio, (), window, _| {
            if zona.replace(sitio).size.width != sitio.size.width {
                window.request_animation_frame();
            }
            if cogida {
                let suelta = este.clone();
                window.on_mouse_event(move |raton: &MouseMoveEvent, fase, _, cx| {
                    if fase == DispatchPhase::Capture {
                        este.update(cx, |este, cx| {
                            // Se soltó fuera de la ventana, y nadie lo dijo.
                            if raton.pressed_button.is_none() { este.suelta(cx) } else { este.lleva(raton.position.x, cx) }
                        })
                        .ok();
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, fase, _, cx| {
                    if fase == DispatchPhase::Capture {
                        suelta.update(cx, |este, cx| este.suelta(cx)).ok();
                    }
                });
            }
            let ancho = f32::from(sitio.size.width);
            let casilla = ancho / pasos as f32;
            let (izq, y) = (f32::from(sitio.left()), f32::from(sitio.center().y));
            // Al ceder se alarga por ese lado y adelgaza, como una goma.
            let (primero, ultimo) = (izq + casilla / 2. + estira.min(0.), izq + ancho - casilla / 2. + estira.max(0.));
            let en_x = |parte: f32| primero + (ultimo - primero) * parte;
            let flaca = 1. - 0.22 * (estira.abs() / CEDE).min(1.);
            let piensa = en.x.clamp(0., 1.);
            let nudo = en_x(en.x);
            let empieza = izq + 2.;

            let mut trazo = Trazo::nuevo();
            let recta = Fibra::nueva(empieza, izq + ancho - 2., 24., |_| y);
            trazo.tira(&recta.trozo(if se_sabe { nudo } else { empieza }, izq + ancho - 2.), |_| 1.5);
            trazo.pinta(floja, window);
            for paso in 0..pasos {
                let parte = paso as f32 / (pasos.max(2) - 1) as f32;
                let mide = 6. + 5. * golpes.get(paso).copied().unwrap_or(0.);
                let punto = Bounds::centered_at(point(px(en_x(parte)), px(y)), size(px(mide), px(mide)));
                let color = if se_sabe && parte < en.x { luz } else { floja };
                window.paint_quad(fill(punto, color).corner_radii(px(mide / 2.)));
            }
            if !se_sabe {
                return;
            }

            // Las hebras salen juntas, se abren y se vuelven a juntar en el nudo.
            let largo = (nudo - empieza).max(1.);
            let abre = (2. + 15. * piensa) * flaca * (largo / 90.).min(1.);
            let hebra = |cual: usize| {
                let k = cual as f32;
                let (vueltas, corre) = (1. + 0.35 * (k % 4.) + piensa * 1.4, 0.8 + 0.23 * k);
                let lado = if cual % 2 == 0 { 1. } else { -1. };
                Fibra::nueva(empieza, nudo.max(empieza + 1.), 7., move |x| {
                    let u = ((x - empieza) / largo).clamp(0., 1.);
                    let onda = (u * vueltas * TAU - onda * corre * lado + k * 1.9).sin();
                    y + abre * (0.35 + 0.65 * (k / MAS as f32)) * panza(u) * onda
                })
            };
            for cual in (0..=MAS).rev() {
                let presente = se_ve(cual, piensa);
                if presente <= 0.01 || largo < 3. {
                    continue;
                }
                let fibra = hebra(cual);
                let mut trazo = Trazo::nuevo();
                let grueso = if cual == 0 { 2.2 } else { 1.2 } * flaca;
                trazo.tira(&fibra.trozo(empieza, nudo), |_| grueso);
                let brillo = if cual == 0 { 1. } else { 0.62 - 0.045 * cual as f32 };
                trazo.pinta(luz.opacity(brillo * presente), window);
                // Por cada una corre su luz, más deprisa cuanto más piensa.
                if !quieto && largo > 24. {
                    let cola = 14. + 30. * piensa;
                    let va = (onda * (0.11 + 0.017 * cual as f32) + cual as f32 * 0.37).fract();
                    let punta = empieza + (largo + cola) * va;
                    let (sale, acaba) = ((punta - cola).max(empieza), punta.min(nudo));
                    if acaba - sale > 2. {
                        let mut luces = Trazo::nuevo();
                        luces.tira(&fibra.trozo(sale, acaba), |p| 0.4 + (grueso + 1.2) * ((p.x - sale) / cola).clamp(0., 1.));
                        luces.pinta(luz.opacity(presente), window);
                    }
                }
            }

            // El nudo: se alarga hacia donde va y crece al cogerlo.
            let deprisa = (en.v.abs() * (ultimo - primero) / 900.).min(1.);
            let mide = 14. + 5. * coge;
            let (largo, alto) = (mide * (1. + 0.45 * deprisa), mide * (1. - 0.2 * deprisa) * flaca);
            let centro = point(px(nudo), px(y));
            let redondo = |crece: f32| Bounds::centered_at(centro, size(px(largo + crece), px(alto + crece)));
            for (crece, se_nota) in [(16. + 8. * piensa, 0.10), (8., 0.16)] {
                let halo = se_nota * (0.35 + 0.65 * coge.max(piensa));
                window.paint_quad(fill(redondo(crece), luz.opacity(halo)).corner_radii(px((alto + crece) / 2.)));
            }
            window.paint_quad(fill(redondo(0.), luz).corner_radii(px(alto / 2.)));
            // Un punto dentro: se ve que es algo que se coge.
            let dentro = (4. * escala).round() / escala;
            let punto = Bounds::centered_at(centro, size(px(dentro), px(dentro)));
            window.paint_quad(fill(punto, fondo).corner_radii(px(dentro / 2.)));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::{CEDE, MAS, Marcha, Muelle, goma, panza, se_ve};

    fn marcha() -> Marcha {
        Marcha { pasos: 5, ..Default::default() }
    }

    /// Un rato, a sesenta por segundo. Dice si ha acabado quieta.
    fn un_rato(marcha: &mut Marcha, fin: usize, segundos: f32) -> bool {
        (0..(segundos * 60.) as usize).map(|_| marcha.anda(fin, 400., false, 1. / 60.)).last().unwrap()
    }

    #[test]
    fn el_nudo_llega_a_su_paso_y_se_queda_quieto() {
        let mut marcha = marcha();
        assert!(un_rato(&mut marcha, 3, 2.));
        assert_eq!((marcha.en.x, marcha.estira.x), (0.75, 0.));
        // Y aunque la ventana se atasque, no se dispara.
        assert!((0..60).map(|_| marcha.anda(0, 400., false, 0.05)).last().unwrap());
        assert_eq!(marcha.en.x, 0.);
    }

    #[test]
    fn cogida_va_con_el_dedo_y_al_soltarla_se_va_al_paso_mas_cercano() {
        let mut marcha = marcha();
        marcha.dedo = Some(0.6);
        assert!(!un_rato(&mut marcha, 0, 0.3), "cogida no se da por quieta");
        assert!((marcha.en.x - 0.6).abs() < 0.01, "{}", marcha.en.x);
        assert_eq!([0., 0.12, 0.13, 0.6, 0.9, 7.].map(|parte| marcha.cual(parte)), [0, 0, 1, 2, 4, 4]);
    }

    #[test]
    fn mas_alla_del_final_cede_cada_vez_menos_y_vuelve() {
        assert!(goma(10., CEDE) > goma(5., CEDE) && goma(20., CEDE) - goma(10., CEDE) < goma(10., CEDE));
        assert!(goma(9_000., CEDE) <= CEDE && goma(-9_000., CEDE) >= -CEDE);
        let mut marcha = marcha();
        marcha.dedo = Some(1.3);
        un_rato(&mut marcha, 4, 0.3);
        assert!(marcha.en.x < 1.001 && marcha.estira.x > 15., "{marcha:?}");
        marcha.dedo = None;
        assert!(un_rato(&mut marcha, 4, 3.));
        // Con las flechas, da contra el final.
        marcha.topa(1);
        marcha.anda(4, 400., false, 0.03);
        assert!(marcha.estira.x > 3. && un_rato(&mut marcha, 4, 3.));
    }

    #[test]
    fn un_muelle_se_puede_cambiar_de_sitio_a_mitad() {
        let mut muelle = Muelle::default();
        muelle.va(1., 0.34, 0.8, 0.08);
        let (x, v) = (muelle.x, muelle.v);
        muelle.va(0., 0.34, 0.8, 0.001);
        assert!((muelle.x - x).abs() < 0.02 && muelle.v > v * 0.7, "sin tirones");
    }

    #[test]
    fn las_hebras_salen_juntas_y_acaban_juntas() {
        assert!(panza(0.5) > 0.99);
        for punta in [0., 1., 1.2, -0.1] {
            assert!(panza(punta).is_finite() && panza(punta) < 0.01, "{punta}: {}", panza(punta));
        }
    }

    #[test]
    fn cuanto_mas_piensa_mas_hebras_se_juntan() {
        let cuantas = |piensa: f32| (0..=MAS).filter(|cual| se_ve(*cual, piensa) > 0.5).count();
        let por_paso = [0., 0.25, 0.5, 0.75, 1.].map(cuantas);
        assert_eq!(por_paso[0], 1);
        assert!(por_paso.windows(2).all(|par| par[0] < par[1]), "{por_paso:?}");
    }
}
