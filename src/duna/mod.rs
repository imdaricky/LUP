// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La duna que se ve siempre al fondo, debajo de todo lo demás. Está viva: la luz va y viene, pasan nubes, las
//! estrellas laten y el viento se lleva la arena. Cuanto más trabaja Lup, más viento hace; si te espera, se calma.
//!
//! El motor gráfico no deja calcular cada punto en la tarjeta. Por eso la escena se pinta una vez, aparte y al tamaño
//! de la ventana, y lo que se mueve son capas enteras y puntos sueltos: no cuesta casi nada y se ve nítida.

mod arena;
pub mod escena;
mod viento;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use image::{Frame, RgbaImage};

use crate::capas::esta_delante;
use crate::efectos::{self, SeMueve};
use crate::tema::ConTintes as _;
use arena::{Arena, Punto};
use escena::{Encaje, Escena, Flota, Luces};
use viento::{Jiron, Raya, TANTOS, Viento};

/// Cada cuánto se mueve.
const PASO: Duration = Duration::from_millis(41);
/// Mientras se agranda la ventana no se pinta otra vez la escena: se estira la que hay.
const SOSIEGO: Duration = Duration::from_millis(140);
/// Lo que tarda en salir al abrirse.
const ENTRA: f32 = 1.4;
/// De aquí no se pasa: más no se nota y ocupa mucho.
const TOPE: (f32, f32) = (2560., 1440.);

struct Pintada {
    clave: Clave,
    cielo: Arc<RenderImage>,
    dunas: [Arc<RenderImage>; 3],
}

/// Lo que se lleva el aire, para unas luces.
struct Dibujos {
    luces: Luces,
    nubes: Arc<RenderImage>,
    sombras: Arc<RenderImage>,
    rizos: Vec<Arc<RenderImage>>,
    hebras: Vec<Arc<RenderImage>>,
}

/// Para qué ventana y con qué luces.
#[derive(Clone, Copy, PartialEq)]
struct Clave {
    mide: (u32, u32),
    luces: Luces,
}

pub struct Duna {
    pintada: Option<Pintada>,
    haciendo: Option<(Clave, Task<()>)>,
    dibujos: Option<Dibujos>,
    dibujando: Option<(Luces, Task<()>)>,
    /// Las que ya no valen: se sueltan al pintar, que es cuando se puede.
    sobran: Vec<Arc<RenderImage>>,
    arena: Arena,
    viento: Viento,
    /// Cuándo se miró el ratón por última vez.
    miro: Instant,
    lleva: f32,
    entra: f32,
    aire: f32,
    aire_va: f32,
    /// La racha al mandar algo.
    racha: f32,
    /// Cuánto se oscurece para que se lea lo de encima.
    sombra: f32,
    sombra_va: f32,
    /// Los que se han soltado de un titular, y cuánto hace.
    sueltos: Vec<Suelto>,
    vuelan: f32,
}

struct LaDuna(Entity<Duna>);

impl Global for LaDuna {}

/// Un grano que se ha llevado el viento de donde estaba, en píxeles de la ventana.
#[derive(Debug, Clone, Copy)]
pub struct Suelto {
    pub desde: (f32, f32),
    /// Cuánto se aleja hasta que se apaga.
    pub hacia: (f32, f32),
    /// Los segundos que espera para salir y los que dura.
    pub espera: f32,
    pub dura: f32,
    pub mide: f32,
    pub brilla: f32,
    pub vaiven: f32,
}

impl Suelto {
    /// Dónde está y cuánto se ve. `None` cuando ya se ha ido.
    fn a_los(&self, segundos: f32) -> Option<((f32, f32), f32)> {
        let parte = ((segundos - self.espera) / self.dura).max(0.);
        let (va, ondea) = (parte * parte, (parte * 5. + self.vaiven).sin() * 14. * parte * parte);
        let sitio = (self.desde.0 + self.hacia.0 * va, self.desde.1 + self.hacia.1 * va + ondea);
        (parte < 1.).then_some((sitio, (1. - parte) * self.brilla))
    }
}

/// Cómo está lo de encima. Lo dice el taller cada vez que se pinta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ambiente {
    /// La pantalla del principio: la duna se ve entera.
    Principio,
    /// Hay hilos delante, y trabajan.
    Trabaja,
    /// Hay hilos delante, y todos están quietos o te esperan.
    Espera,
}

impl Duna {
    pub fn de(cx: &mut App) -> Entity<Self> {
        if let Some(LaDuna(duna)) = cx.try_global::<LaDuna>() {
            return duna.clone();
        }
        let duna = cx.new(|_| Self {
            pintada: None,
            haciendo: None,
            dibujos: None,
            dibujando: None,
            sobran: vec![],
            arena: Arena::nueva(),
            viento: Viento::nuevo(),
            miro: Instant::now(),
            lleva: 0.,
            entra: 0.,
            aire: 0.62,
            aire_va: 0.62,
            racha: 0.,
            sombra: 0.,
            sombra_va: 0.,
            sueltos: vec![],
            vuelan: 0.,
        });
        cx.set_global(LaDuna(duna.clone()));
        duna
    }

    pub fn pon(ambiente: Ambiente, cx: &mut App) {
        Self::de(cx).update(cx, |duna, _| {
            (duna.aire_va, duna.sombra_va) = match ambiente {
                Ambiente::Principio => (0.62, 0.),
                Ambiente::Trabaja => (1., 0.10),
                Ambiente::Espera => (0.22, 0.12),
            };
        });
    }

    /// Se acaba de mandar algo: una racha de viento.
    pub fn sopla(cx: &mut App) {
        Self::de(cx).update(cx, |duna, cx| {
            duna.racha = 1.;
            efectos::mueve(cx);
        });
    }

    /// El viento se lleva esos granos, con una racha.
    pub fn suelta(granos: Vec<Suelto>, cx: &mut App) {
        Self::de(cx).update(cx, |duna, _| (duna.sueltos, duna.vuelan) = (granos, 0.));
        Self::sopla(cx);
    }

    /// Por delante de todo, y solo mientras vuela algo.
    pub fn delante(luces: Luces, cx: &mut App) -> Option<impl IntoElement + use<>> {
        let duna = Self::de(cx);
        let pinta = move |caja: Bounds<Pixels>, _, window: &mut Window, cx: &mut App| {
            let duna = duna.read(cx);
            let color: Hsla = rgb(luces.grano).into();
            for (suelto, ((x, y), luz)) in duna.sueltos.iter().filter_map(|suelto| Some((suelto, suelto.a_los(duna.vuelan)?))) {
                let sitio = Bounds::new(caja.origin + point(px(x), px(y)), size(px(suelto.mide), px(suelto.mide)));
                window.paint_quad(fill(sitio, color.opacity(luz)));
            }
        };
        let vuelan = !Self::de(cx).read(cx).sueltos.is_empty();
        vuelan.then(|| canvas(|_, _, _| {}, pinta).absolute().inset_0())
    }

    /// Por debajo de lo quieto: se pone otra vez a cada paso, con lo que se ve de cada capa.
    pub fn fondo(luces: Luces, window: &Window, cx: &mut App) -> impl IntoElement + use<> {
        let duna = Self::de(cx);
        // Detrás de otra ventana nadie la mira: se queda quieta.
        if (esta_delante(window) || duna.read(cx).entra < ENTRA) && !cx.reduce_motion() {
            efectos::apunta(&duna, cx);
        }
        let este = duna.read(cx);
        let entra = if cx.reduce_motion() { 1. } else { escena::suave(0., 1., este.entra / ENTRA) };
        let vaiven = (este.lleva * 0.07).sin();
        let sombra = black().opacity(este.sombra);
        let capa = |se_ve: f32, pinta: fn(&mut Self, Cuadro, &mut Window, &mut Context<Self>)| {
            let duna = duna.clone();
            let pinta = move |caja: Bounds<Pixels>, _, window: &mut Window, cx: &mut App| {
                let encaje = Encaje::en(caja.size.width.into(), caja.size.height.into());
                duna.update(cx, |duna, cx| pinta(duna, Cuadro { caja, encaje, luces }, window, cx));
            };
            div().absolute().inset_0().opacity(se_ve).child(canvas(|_, _, _| {}, pinta).size_full())
        };
        // Una imagen no se puede pintar a medias por su cuenta: van juntas las que se ven igual.
        let jirones = |vuela: bool| {
            let duna = duna.clone();
            (0..TANTOS).map(move |tanto| {
                let duna = duna.clone();
                let pinta = move |caja: Bounds<Pixels>, _, window: &mut Window, cx: &mut App| {
                    let encaje = Encaje::en(caja.size.width.into(), caja.size.height.into());
                    duna.read(cx).pinta_los_jirones(vuela, tanto, Cuadro { caja, encaje, luces }, window);
                };
                div().absolute().inset_0().opacity((tanto as f32 + 0.6) / TANTOS as f32).child(canvas(|_, _, _| {}, pinta).size_full())
            })
        };
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(capa(1., Self::pinta_la_noche))
            // Lo que sale del filo va por detrás: la duna lo tapa, y parece que viene del otro lado.
            .children(jirones(true))
            .child(capa(1., Self::pinta_la_duna))
            // La luz va y viene: por encima de una, la otra a medias.
            .child(capa(vaiven.abs(), if vaiven < 0. { Self::pinta_a_un_lado } else { Self::pinta_al_otro }))
            .child(capa(1., Self::pinta_las_sombras))
            .children(jirones(false))
            .child(capa(1., Self::pinta_la_arena))
            .child(div().absolute().inset_0().bg(sombra))
            // Entra toda junta, desde detrás de un velo: cada capa por su lado dejaría ver la luna a través de la duna.
            .when(entra < 1., |noche| noche.child(div().absolute().inset_0().bg(cx.t().pano().opacity(1. - entra))))
    }

    fn pinta_la_noche(&mut self, en: Cuadro, window: &mut Window, cx: &mut Context<Self>) {
        for sobra in self.sobran.drain(..) {
            window.drop_image(sobra).ok();
        }
        self.pide(en.caja, en.luces, window.scale_factor(), cx);
        self.pide_los_dibujos(en.luces, cx);
        let Some(pintada) = &self.pintada else { return };
        en.imagen(&pintada.cielo, en.caja, window);
        en.puntos(self.arena.estrellas(&en.luces), 0xE6ECFF, window);
        if let Some(dibujos) = &self.dibujos {
            for donde in tiras(self.viento.sombras * 0.45, escena::sitio_de_las_nubes(), en.caja, en.encaje) {
                en.imagen(&dibujos.nubes, donde, window);
            }
        }
        if let Some(fugaz) = self.viento.fugaz() {
            en.raya(&fugaz, 0xF2F4FF, window);
        }
        let ahora = Instant::now();
        let raton = window.mouse_position() - en.caja.origin;
        let dentro = (window.is_window_hovered() || cfg!(feature = "manejo")).then(|| en.encaje.mira(raton.x.into(), raton.y.into()));
        self.viento.aire.mueve_el_raton(dentro, (ahora - self.miro).as_secs_f32());
        self.miro = ahora;
    }

    fn pinta_la_duna(&mut self, en: Cuadro, window: &mut Window, _: &mut Context<Self>) {
        self.pintada.iter().for_each(|pintada| en.imagen(&pintada.dunas[1], en.caja, window));
    }

    fn pinta_las_sombras(&mut self, en: Cuadro, window: &mut Window, _: &mut Context<Self>) {
        let Some(dibujos) = self.dibujos.as_ref().filter(|_| self.pintada.is_some()) else { return };
        for donde in tiras(self.viento.sombras, escena::SOMBRAS, en.caja, en.encaje) {
            en.imagen(&dibujos.sombras, donde, window);
        }
    }

    fn pinta_los_jirones(&self, vuela: bool, tanto: usize, en: Cuadro, window: &mut Window) {
        let Some(dibujos) = self.dibujos.as_ref().filter(|_| self.pintada.is_some()) else { return };
        let polvo = if vuela { &self.viento.detras } else { &self.viento.delante };
        for uno in polvo.los(tanto) {
            en.imagen(&dibujos.rizos[dibujo(uno)], en.cuadrado(uno.x, uno.y, uno.mide), window);
        }
        if vuela {
            return;
        }
        for una in self.viento.hebritas.los(tanto) {
            let sitio = en.cuadrado(una.x, una.y, una.mide);
            let corta = f32::from(sitio.size.width) * window.scale_factor() < escena::HEBRA as f32 * 0.45;
            en.imagen(&dibujos.hebras[escena::cuesta(una.giro) + if corta { escena::CUESTAS } else { 0 }], sitio, window);
        }
    }

    fn pinta_a_un_lado(&mut self, en: Cuadro, window: &mut Window, _: &mut Context<Self>) {
        self.pintada.iter().for_each(|pintada| en.imagen(&pintada.dunas[0], en.caja, window));
    }

    fn pinta_al_otro(&mut self, en: Cuadro, window: &mut Window, _: &mut Context<Self>) {
        self.pintada.iter().for_each(|pintada| en.imagen(&pintada.dunas[2], en.caja, window));
    }

    fn pinta_la_arena(&mut self, en: Cuadro, window: &mut Window, _: &mut Context<Self>) {
        if self.pintada.is_some() {
            en.puntos(self.arena.granos(self.aire + self.racha), en.luces.grano, window);
        }
    }

    /// Si la escena no es para esta ventana o estas luces, se pone a hacerla. Mientras, vale la que haya.
    fn pide(&mut self, caja: Bounds<Pixels>, luces: Luces, escala: f32, cx: &mut Context<Self>) {
        let (ancho, alto) = (f32::from(caja.size.width) * escala, f32::from(caja.size.height) * escala);
        if ancho < 8. || alto < 8. {
            return;
        }
        let cabe = (TOPE.0 / ancho).min(TOPE.1 / alto).min(1.);
        let clave = Clave { mide: ((ancho * cabe).round() as u32, (alto * cabe).round() as u32), luces };
        let hecha = self.pintada.as_ref().is_some_and(|pintada| pintada.clave == clave);
        if hecha || self.haciendo.as_ref().is_some_and(|(otra, _)| *otra == clave) {
            return;
        }
        let espera = if self.pintada.is_some() { SOSIEGO } else { Duration::ZERO };
        let hace = cx.spawn(async move |este, cx| {
            cx.background_executor().timer(espera).await;
            let (ancho, alto) = clave.mide;
            let escena = cx.background_spawn(async move { escena::compone(ancho, alto, &clave.luces).map(Pintada::de(clave)) });
            let Some(pintada) = escena.await else { return };
            este.update(cx, |este, cx| {
                if let Some(vieja) = este.pintada.replace(pintada) {
                    este.sobran.extend([vieja.cielo].into_iter().chain(vieja.dunas));
                }
                este.haciendo = None;
                cx.notify();
            })
            .ok();
        });
        self.haciendo = Some((clave, hace));
    }

    fn pide_los_dibujos(&mut self, luces: Luces, cx: &mut Context<Self>) {
        let hechos = self.dibujos.as_ref().is_some_and(|dibujos| dibujos.luces == luces);
        if hechos || self.dibujando.as_ref().is_some_and(|(otras, _)| *otras == luces) {
            return;
        }
        let hace = cx.background_spawn(async move { Dibujos::de(luces, escena::lo_que_flota(&luces)) });
        let espera = cx.spawn(async move |este, cx| {
            let dibujos = hace.await;
            este.update(cx, |este, cx| {
                if let Some(viejos) = este.dibujos.replace(dibujos) {
                    este.sobran.extend([viejos.nubes, viejos.sombras].into_iter().chain(viejos.rizos).chain(viejos.hebras));
                }
                este.dibujando = None;
                cx.notify();
            })
            .ok();
        });
        self.dibujando = Some((luces, espera));
    }
}

fn lista(imagen: RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![Frame::new(imagen)]))
}

impl Pintada {
    fn de(clave: Clave) -> impl FnOnce(Escena) -> Self {
        move |escena| Self { clave, cielo: lista(escena.cielo), dunas: escena.dunas.map(lista) }
    }
}

impl Dibujos {
    fn de(luces: Luces, flota: Flota) -> Self {
        let listas = |imagenes: Vec<RgbaImage>| imagenes.into_iter().map(lista).collect();
        let (nubes, sombras) = (lista(flota.nubes), lista(flota.sombras));
        Self { luces, nubes, sombras, rizos: listas(flota.rizos), hebras: listas(flota.hebras) }
    }
}

/// Qué dibujo le toca a un jirón, según hacia dónde va.
fn dibujo(uno: &Jiron) -> usize {
    uno.cual % escena::RIZOS * escena::GIROS + escena::postura(uno.giro)
}

/// Los sitios donde se pone una imagen que se repite de lado, una tira detrás de otra, cuando ha corrido eso (en altos).
fn tiras(corre: f32, (arriba, abajo): (f32, f32), caja: Bounds<Pixels>, encaje: Encaje) -> Vec<Bounds<Pixels>> {
    let (_, y) = encaje.pone(0., arriba);
    let (ancha, alta) = (escena::VUELTA * encaje.alto(), (arriba - abajo) * encaje.alto());
    let corrido = (corre * encaje.alto()).rem_euclid(ancha);
    let fin = f32::from(caja.size.width);
    let desde = |n: usize| corrido - ancha + n as f32 * ancha;
    (0..).map(desde).take_while(|x| *x < fin).filter(|x| x + ancha > 0.)
        .map(|x| Bounds::new(caja.origin + point(px(x), px(y)), size(px(ancha), px(alta))))
        .collect()
}

/// Dónde se pinta, y con qué luces.
#[derive(Clone, Copy)]
struct Cuadro {
    caja: Bounds<Pixels>,
    encaje: Encaje,
    luces: Luces,
}

impl Cuadro {
    /// Entera: lo que se sale de la ventana ya lo recorta ella, y así al correrse no da saltos.
    fn imagen(&self, cual: &Arc<RenderImage>, donde: Bounds<Pixels>, window: &mut Window) {
        window.paint_image(donde, donde, Corners::default(), cual.clone(), 0, false).ok();
    }

    fn cuadrado(&self, x: f32, y: f32, mide: f32) -> Bounds<Pixels> {
        let ((x, y), mide) = (self.encaje.pone(x, y), mide * self.encaje.alto());
        Bounds::new(self.caja.origin + point(px(x - mide / 2.), px(y - mide / 2.)), size(px(mide), px(mide)))
    }

    /// De verdad, punto a punto: es lo más caro que hay, y vale para una que pasa un momento.
    fn raya(&self, raya: &Raya, color: u32, window: &mut Window) {
        let sitios = raya.contorno.iter().map(|(x, y)| {
            let (x, y) = self.encaje.pone(*x, *y);
            self.caja.origin + point(px(x), px(y))
        });
        let mut trazo = PathBuilder::fill();
        trazo.add_polygon(&sitios.collect::<Vec<_>>(), true);
        if let Ok(trazo) = trazo.build() {
            let color: Hsla = rgb(color).into();
            window.paint_path(trazo, color.opacity(raya.luz));
        }
    }

    fn puntos(&self, cuales: impl Iterator<Item = Punto>, color: u32, window: &mut Window) {
        let color: Hsla = rgb(color).into();
        for punto in cuales {
            let (x, y) = self.encaje.pone(punto.x, punto.y);
            let sitio = Bounds::new(self.caja.origin + point(px(x), px(y)), size(px(punto.mide), px(punto.mide)));
            if sitio.intersects(&self.caja) {
                window.paint_quad(fill(sitio, color.opacity(punto.luz)));
            }
        }
    }
}

impl SeMueve for Duna {
    fn pasa(&mut self, segundos: f32) -> Duration {
        self.lleva += segundos;
        if self.pintada.is_some() {
            self.entra += segundos;
        }
        let acerca = |ahora: &mut f32, va: f32, tarda: f32| *ahora += (va - *ahora) * (1. - (-segundos / tarda).exp());
        acerca(&mut self.aire, self.aire_va, 1.1);
        acerca(&mut self.sombra, self.sombra_va, 0.3);
        acerca(&mut self.racha, 0., 0.9);
        self.arena.pasa(segundos, self.aire + 1.6 * self.racha);
        self.viento.pasa(segundos, self.aire + 1.6 * self.racha);
        if self.sueltos.is_empty() {
            return PASO;
        }
        self.vuelan += segundos;
        self.sueltos.retain(|suelto| suelto.a_los(self.vuelan).is_some());
        Duration::from_millis(16)
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, point, px, size};

    use super::{Encaje, Suelto, escena, tiras};

    #[test]
    fn los_granos_sueltos_se_van_y_se_apagan() {
        let suelto = Suelto { desde: (10., 20.), hacia: (300., -50.), espera: 0.5, dura: 1., mide: 2., brilla: 1., vaiven: 0. };
        assert_eq!(suelto.a_los(0.2), Some(((10., 20.), 1.)));
        let ((x, y), luz) = suelto.a_los(1.2).unwrap();
        assert!(x > 100. && y < 20. && luz < 0.5, "{x} {y} {luz}");
        assert_eq!(suelto.a_los(1.6), None);
    }

    #[test]
    fn las_nubes_no_dejan_huecos() {
        let caja = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
        for lleva in [0., 37., 400., 9_000.] {
            let tiras = tiras(lleva, escena::sitio_de_las_nubes(), caja, Encaje::en(1920., 1080.));
            assert!(f32::from(tiras[0].left()) <= 0. && f32::from(tiras.last().unwrap().right()) >= 1920., "{lleva}");
            assert!(tiras.windows(2).all(|par| (par[0].right() - par[1].left()).abs() < px(0.1)));
        }
    }
}
