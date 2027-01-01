// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La duna en colores. La forma y las sombras van hechas: son unas imágenes en gris, en `recursos/duna`, que salen
//! de una escena nuestra (cuánta luz da en cada punto, con el sol en tres sitios; lo que queda en sombra; el aire de
//! lejos y la silueta). Aquí se les pone el color de cada edición, al tamaño justo de la ventana. El cielo no es una
//! imagen: se calcula, para que no se le vean escalones.
//!
//! Los sitios se dicen en altos de la escena: el centro es (0, 0), arriba 0,5 y abajo −0,5.

use std::thread;

use image::{ImageFormat, RgbaImage};

/// Lo que mide la escena guardada.
const ANCHA: f32 = 3200.;
const ALTA: f32 = 1600.;
/// Lo que la cámara mira por encima del horizonte.
const MIRA: f32 = 0.015;
/// Lo más alto que se ve: desde ahí el cielo ya no se oscurece.
const NUBE_ALTA: f32 = 0.62;
const NUBE_BAJA: f32 = 0.06;
/// El ancho de las nubes antes de repetirse.
pub const VUELTA: f32 = 4.;

/// Las luces de una noche. Son luz, no colores de pantalla: se suman, y al final se pasan a color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Luces {
    pub luna: [f32; 3],
    /// El cielo, de arriba abajo.
    pub fondo: [f32; 3],
    pub medio: [f32; 3],
    pub cielo: [f32; 3],
    pub estrellas: f32,
    /// El aro del eclipse: dónde y cuánto mide.
    pub aro: Option<[f32; 3]>,
    /// El color de un grano con la luna dándole.
    pub grano: u32,
}

/// La de Lup: azul marino, y la luna en lavanda.
pub const NOCHE: Luces = Luces {
    luna: [0.44, 0.50, 0.90],
    fondo: [0.0016, 0.0024, 0.0062],
    medio: [0.0052, 0.0135, 0.050],
    cielo: [0.030, 0.078, 0.200],
    estrellas: 1.,
    aro: None,
    grano: 0xC8D0FF,
};

/// La de Mr. Lup: negro y brasa, con un eclipse.
pub const BRASA: Luces = Luces {
    luna: [0.86, 0.37, 0.155],
    fondo: [0.0016, 0.0013, 0.0014],
    medio: [0.0050, 0.0030, 0.0026],
    cielo: [0.0165, 0.0074, 0.0046],
    estrellas: 0.55,
    aro: Some([0.20, 0.215, 0.20]),
    grano: 0xFFC496,
};

/// La de las pantallas verdes de antes.
pub const FOSFORO: Luces = Luces {
    luna: [0.25, 0.62, 0.20],
    fondo: [0.0011, 0.0017, 0.0012],
    medio: [0.0022, 0.0046, 0.0028],
    cielo: [0.0052, 0.0135, 0.0070],
    grano: 0xC4FF9E,
    ..BRASA
};

/// La de Arch Linux.
pub const ARCH: Luces = Luces {
    luna: [0.16, 0.46, 0.86],
    fondo: [0.0011, 0.0016, 0.0024],
    medio: [0.0020, 0.0046, 0.0088],
    cielo: [0.0044, 0.0130, 0.0250],
    grano: 0xA8DCFF,
    ..BRASA
};

/// Qué trozo de la escena se ve en una ventana. Siempre la llena: si sobra, se recorta por los lados.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encaje {
    /// Los puntos de la escena que entran en uno de la ventana.
    escala: f32,
    izquierda: f32,
    arriba: f32,
}

impl Encaje {
    pub fn en(ancho: f32, alto: f32) -> Self {
        let escala = (ALTA / alto.max(1.)).min(ANCHA / ancho.max(1.));
        Self { escala, izquierda: (ANCHA - ancho * escala) / 2., arriba: (ALTA - alto * escala) * 0.45 }
    }

    fn escena(&self, x: f32, y: f32) -> (f32, f32) {
        (self.izquierda + x * self.escala, self.arriba + y * self.escala)
    }

    /// De la ventana a la escena, en altos.
    pub fn mira(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = self.escena(x, y);
        ((x - ANCHA / 2.) / ALTA, (ALTA / 2. - y) / ALTA)
    }

    /// Y al revés.
    pub fn pone(&self, x: f32, y: f32) -> (f32, f32) {
        ((x * ALTA + ANCHA / 2. - self.izquierda) / self.escala, (ALTA / 2. - y * ALTA - self.arriba) / self.escala)
    }

    /// Lo que mide en la ventana un alto de la escena.
    pub fn alto(&self) -> f32 {
        ALTA / self.escala
    }
}

/// Todo pintado. Los colores van como los quiere el motor gráfico: azul, verde, rojo y lo que tapa.
pub struct Escena {
    pub cielo: RgbaImage,
    /// Con la luna a la izquierda, en su sitio y a la derecha.
    pub dunas: [RgbaImage; 3],
}

/// Lo que se lleva el aire. No depende de lo que mida la ventana: se hace una vez para cada luz.
pub struct Flota {
    pub nubes: RgbaImage,
    /// Lo que oscurecen la arena al pasar.
    pub sombras: RgbaImage,
    /// Los jirones de polvo: `RIZOS` dibujos, cada uno en `GIROS` posturas.
    pub rizos: Vec<RgbaImage>,
    /// Las hebras de arena, cada una en `CUESTAS` posturas: primero las largas y luego las cortas.
    pub hebras: Vec<RgbaImage>,
}

pub fn suave(desde: f32, hasta: f32, x: f32) -> f32 {
    let k = ((x - desde) / (hasta - desde)).clamp(0., 1.);
    k * k * (3. - 2. * k)
}

fn mezcla(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * k)
}

/// Un número de 0 a 1 que parece al azar, y que para el mismo sitio es siempre el mismo.
pub fn azar(x: f32, y: f32) -> f32 {
    let parte = |v: f32| v - v.floor();
    let mut q = [parte(x * 0.1031), parte(y * 0.1031), parte(x * 0.1031)];
    let suma = q[0] * (q[1] + 33.33) + q[1] * (q[2] + 33.33) + q[2] * (q[0] + 33.33);
    q = q.map(|v| v + suma);
    parte((q[0] + q[1]) * q[2])
}

/// Ruido blando, de −1 a 1. De lado se repite cada `vuelta` casillas.
pub fn ruido(x: f32, y: f32, vuelta: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let curva = |f: f32| f * f * f * (f * (f * 6. - 15.) + 10.);
    let en = |dx: f32, dy: f32| {
        let giro = std::f32::consts::TAU * azar((ix + dx).rem_euclid(vuelta), iy + dy);
        giro.cos() * (fx - dx) + giro.sin() * (fy - dy)
    };
    let (ux, uy) = (curva(fx), curva(fy));
    let fila = |dy: f32| en(0., dy) + (en(1., dy) - en(0., dy)) * ux;
    fila(0.) + (fila(1.) - fila(0.)) * uy
}

/// De luz a color de pantalla, de 0 a 255. Está echado de antemano: se hace varios millones de veces.
struct Tono(Vec<f32>);

impl Tono {
    const PASOS: usize = 4096;
    const TOPE: f32 = 6.;

    fn nuevo() -> Self {
        let uno = |n: usize| {
            let raiz = n as f32 / (Self::PASOS - 1) as f32;
            let luz = raiz * raiz * Self::TOPE;
            (luz / (1. + luz * 0.55)).powf(1. / 2.2) * 255.
        };
        Self((0..Self::PASOS).map(uno).collect())
    }

    fn de(&self, luz: f32) -> f32 {
        let donde = (luz.clamp(0., Self::TOPE) / Self::TOPE).sqrt() * (Self::PASOS - 1) as f32;
        let n = (donde as usize).min(Self::PASOS - 2);
        self.0[n] + (self.0[n + 1] - self.0[n]) * (donde - n as f32)
    }
}

/// Las esquinas, un poco más oscuras.
fn orla(x: f32, y: f32, ancho: f32, alto: f32) -> f32 {
    let (x, y) = (x / ancho - 0.5, y / alto - 0.5);
    1. - (x * x + y * y) * 0.5
}

/// Reparte las filas de una imagen entre varios, sin dejar sin sitio a lo demás.
fn por_filas(imagen: &mut RgbaImage, pinta: impl Fn(u32, &mut [u8]) + Sync) {
    let fila = imagen.width() as usize * 4;
    let cuantos = thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 8);
    let trozo = (imagen.height() as usize).div_ceil(cuantos).max(1);
    thread::scope(|sitio| {
        for (n, filas) in imagen.chunks_mut(trozo * fila.max(1)).enumerate() {
            let pinta = &pinta;
            sitio.spawn(move || {
                for (y, fila) in filas.chunks_mut(fila).enumerate() {
                    pinta((n * trozo + y) as u32, fila);
                }
            });
        }
    });
}

fn pon(punto: &mut [u8], color: [f32; 3], tapa: f32) {
    let byte = |v: f32| (v + 0.5).clamp(0., 255.) as u8;
    punto.copy_from_slice(&[byte(color[2]), byte(color[1]), byte(color[0]), byte(tapa * 255.)]);
}

fn cielo(ancho: u32, alto: u32, encaje: Encaje, luces: &Luces, tono: &Tono) -> RgbaImage {
    let mut imagen = RgbaImage::new(ancho, alto);
    por_filas(&mut imagen, |fila, puntos| {
        let y = fila as f32 + 0.5;
        let alta = encaje.mira(0., y).1 + MIRA;
        let base = mezcla(luces.cielo, luces.medio, suave(0.02, 0.30, alta));
        let base = mezcla(base, luces.fondo.map(|c| c * 0.35), suave(0.20, 0.62, alta));
        for (columna, punto) in puntos.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = columna as f32 + 0.5;
            let mut luz = base;
            if let Some([cx, cy, mide]) = luces.aro {
                let (px, py) = encaje.mira(x, y);
                let (dx, dy) = (px - cx, py - cy);
                let r = (dx * dx + dy * dy).sqrt() - mide;
                // Arriba a la derecha asoma más luz: la luna no tapa el sol por el centro.
                let giro = (0.5 + 0.5 * (dy.atan2(dx) - 1.15).cos()).powi(2);
                let fuera = suave(-0.0007, 0.0007, r);
                let r = r.max(0.);
                let brilla = 1.7 * (-r / 0.0011).exp() + 0.16 * (-r / 0.012).exp() + 0.050 * (-r / 0.075).exp();
                let brilla = brilla * (0.25 + 0.75 * giro) * fuera;
                luz = [0, 1, 2].map(|c| luz[c] * (0.35 + 0.65 * fuera) + luces.luna[c] * brilla);
            }
            let sombra = orla(x, y, ancho as f32, alto as f32);
            // Una pizca de grano, o en un cielo tan oscuro se verían los escalones.
            let grano = (azar(x, y) + azar(x + 71., y + 29.) - 1.) * 1.5;
            pon(punto, luz.map(|c| tono.de(c) * sombra + grano), 1.);
        }
    });
    imagen
}

/// Solo oscurecen. Son tan blandas que basta con hacerlas pequeñas y estirarlas.
fn nubes() -> RgbaImage {
    const POR_ALTO: f32 = 320.;
    let (ancho, alto) = ((VUELTA * POR_ALTO) as u32, ((NUBE_ALTA - NUBE_BAJA) * POR_ALTO) as u32);
    let mut imagen = RgbaImage::new(ancho, alto);
    por_filas(&mut imagen, |fila, puntos| {
        let y = NUBE_ALTA - (fila as f32 + 0.5) / POR_ALTO;
        for (columna, punto) in puntos.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (columna as f32 + 0.5) / POR_ALTO;
            let capa = |de_lado: f32, de_alto: f32| ruido(x * de_lado, y * de_alto, VUELTA * de_lado);
            let nube = capa(1.5, 3.4) + 0.5 * capa(3.25, 8.) + 0.25 * capa(7., 17.);
            let tapa = 0.5 * suave(-0.05, 0.55, nube) * suave(NUBE_BAJA, 0.24, y);
            pon(punto, [0.; 3], 1. - (1. - tapa).powf(1. / 2.2));
        }
    });
    imagen
}

/// De qué alto a qué alto van las sombras de las nubes.
pub const SOMBRAS: (f32, f32) = (0.10, -0.52);

/// La sombra que dejan las nubes en la arena: anchas, sin borde, y nada donde empieza el cielo.
fn sombras() -> RgbaImage {
    const POR_ALTO: f32 = 130.;
    let (ancho, alto) = ((VUELTA * POR_ALTO) as u32, ((SOMBRAS.0 - SOMBRAS.1) * POR_ALTO) as u32);
    let mut imagen = RgbaImage::new(ancho, alto);
    por_filas(&mut imagen, |fila, puntos| {
        let y = SOMBRAS.0 - (fila as f32 + 0.5) / POR_ALTO;
        for (columna, punto) in puntos.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (columna as f32 + 0.5) / POR_ALTO;
            let nube = ruido(x * 1.25 + y * 0.6, y * 2.1 + 3.7, VUELTA * 1.25) + 0.4 * ruido(x * 2.5, y * 4.4 + 9.1, VUELTA * 2.5);
            pon(punto, [0.; 3], 0.42 * suave(-0.02, 0.50, nube) * suave(SOMBRAS.0, SOMBRAS.0 - 0.20, y));
        }
    });
    imagen
}

pub const RIZOS: usize = 3;
pub const GIROS: usize = 9;
/// Lo que se inclina el dibujo de una postura a la siguiente, en radianes.
const CADA_GIRO: f32 = 0.16;

fn giro_de(postura: usize) -> f32 {
    (postura as f32 - (GIROS / 2) as f32) * CADA_GIRO
}

/// La postura que más se parece a ese giro.
pub fn postura(giro: f32) -> usize {
    ((giro / CADA_GIRO).round() + (GIROS / 2) as f32).clamp(0., GIROS as f32 - 1.) as usize
}

/// Lo que mide de lado el dibujo de una hebra larga.
pub const HEBRA: u32 = 132;
pub const CUESTAS: usize = 41;
const CADA_CUESTA: f32 = 0.05;

/// El dibujo de la hebra que más se parece a ese giro.
pub fn cuesta(giro: f32) -> usize {
    ((giro / CADA_CUESTA).round() + (CUESTAS / 2) as f32).clamp(0., CUESTAS as f32 - 1.) as usize
}

/// Una hebra de arena de esquina a esquina: por delante se ve, y por detrás se deshace.
fn hebra(lado: u32, cuesta: usize, luces: &Luces) -> RgbaImage {
    let [_, r, g, b] = luces.grano.to_be_bytes().map(f32::from);
    let (sen, cos) = ((cuesta as f32 - (CUESTAS / 2) as f32) * CADA_CUESTA).sin_cos();
    let mitad = lado as f32 / 2.;
    RgbaImage::from_fn(lado, lado, |columna, fila| {
        let (x, y) = (columna as f32 + 0.5 - mitad, mitad - fila as f32 - 0.5);
        let (largo, fuera) = ((x * cos + y * sen) / (mitad - 2.), (y * cos - x * sen).abs());
        let parte = (largo + 1.) / 2.;
        let gorda = 0.25 + 0.95 * parte.clamp(0., 1.).powf(0.8);
        let tapa = (gorda + 0.5 - fuera).clamp(0., 1.) * suave(0., 0.85, parte) * suave(1., 0.93, parte);
        let mut punto = image::Rgba([0; 4]);
        pon(&mut punto.0, [r, g, b], tapa);
        punto
    })
}

/// Un jirón de polvo: unas hilachas largas que se retuercen un poco, más densas por delante.
fn rizo(cual: usize, giro: f32, luces: &Luces) -> RgbaImage {
    const LADO: u32 = 224;
    let [_, r, g, b] = luces.grano.to_be_bytes().map(f32::from);
    let (sen, cos) = giro.sin_cos();
    let otro = cual as f32 * 17.3;
    RgbaImage::from_fn(LADO, LADO, |columna, fila| {
        let (x, y) = ((columna as f32 + 0.5) / LADO as f32 * 2. - 1., 1. - (fila as f32 + 0.5) / LADO as f32 * 2.);
        // A lo largo y a lo ancho del jirón, que va inclinado.
        let (largo, ancho) = (x * cos + y * sen, y * cos - x * sen);
        let tuerce = 0.10 * (largo * 2.7 + otro).sin() + 0.10 * ruido(largo * 1.8 + otro, 0.5, 4096.);
        let ancho = ancho - tuerce;
        let hilacha = |fina: f32, pasa: f32| (1. - 2. * ruido(largo * pasa + otro, ancho * fina + otro, 4096.).abs()).max(0.).powi(3);
        let hilachas = 0.65 * hilacha(9., 1.3) + 0.35 * hilacha(21., 2.6);
        let bulto = suave(-1., -0.05, largo) * suave(0.95, 0.45, largo);
        let fuera = (-(ancho / (0.13 + 0.07 * (1. - largo))).powi(2)).exp();
        let grano = 0.72 + 0.56 * azar(columna as f32 + otro, fila as f32 + 0.5);
        let tapa = 0.42 * bulto * fuera * (0.16 + 0.84 * hilachas) * grano;
        let mut punto = image::Rgba([0; 4]);
        pon(&mut punto.0, [r, g, b], tapa.min(1.));
        punto
    })
}

/// Por dónde van las nubes en la escena: de qué alto a qué alto.
pub fn sitio_de_las_nubes() -> (f32, f32) {
    (NUBE_ALTA - MIRA, NUBE_BAJA - MIRA)
}

/// Una de las imágenes en gris.
struct Gris {
    ancho: usize,
    alto: usize,
    puntos: Vec<u8>,
}

impl Gris {
    fn lee(archivo: &[u8]) -> Option<Self> {
        let imagen = image::load_from_memory_with_format(archivo, ImageFormat::WebP).ok()?.into_luma8();
        let (ancho, alto) = (imagen.width() as usize, imagen.height() as usize);
        Some(Self { ancho, alto, puntos: imagen.into_raw() })
    }

    /// De 0 a 1, entre los cuatro puntos que tiene alrededor.
    fn en(&self, x: f32, y: f32) -> f32 {
        let x = (x - 0.5).clamp(0., self.ancho as f32 - 1.001);
        let y = (y - 0.5).clamp(0., self.alto as f32 - 1.001);
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let punto = |dx: usize, dy: usize| f32::from(self.puntos[(iy + dy) * self.ancho + ix + dx]);
        let fila = |dy: usize| punto(0, dy) + (punto(1, dy) - punto(0, dy)) * fx;
        (fila(0) + (fila(1) - fila(0)) * fy) / 255.
    }
}

const LUZ: [&[u8]; 3] = [
    include_bytes!("../../recursos/duna/luz-a.webp"),
    include_bytes!("../../recursos/duna/luz-b.webp"),
    include_bytes!("../../recursos/duna/luz-c.webp"),
];
const MEDIO: &[u8] = include_bytes!("../../recursos/duna/medio.webp");
const AIRE: &[u8] = include_bytes!("../../recursos/duna/cielo.webp");
const SILUETA: &[u8] = include_bytes!("../../recursos/duna/silueta.webp");

/// Lo más que puede valer cada una: van guardadas de 0 a 1 y en raíz, que es donde el ojo distingue.
const TOPES: [f32; 3] = [2.6, 0.95, 0.45];

fn dunas(ancho: u32, alto: u32, encaje: Encaje, luces: &Luces, tono: &Tono) -> Option<[RgbaImage; 3]> {
    let leidas: Vec<Option<Gris>> = thread::scope(|sitio| {
        let lee = [LUZ[0], LUZ[1], LUZ[2], MEDIO, AIRE, SILUETA].map(|archivo| sitio.spawn(move || Gris::lee(archivo)));
        lee.into_iter().map(|una| una.join().ok().flatten()).collect()
    });
    let [a, b, c, medio, aire, silueta] = <[Option<Gris>; 6]>::try_from(leidas).ok()?;
    let (luz, medio, aire, silueta) = ([a?, b?, c?], medio?, aire?, silueta?);
    // Si la ventana es más pequeña que la escena, cada punto se saca de cuatro: así no quedan dientes.
    let cerca = if encaje.escala > 1.05 { encaje.escala / 4. } else { 0. };
    let media = |de: &Gris, x: f32, y: f32| match cerca {
        0. => de.en(x, y),
        r => (de.en(x - r, y - r) + de.en(x + r, y - r) + de.en(x - r, y + r) + de.en(x + r, y + r)) / 4.,
    };
    let valor = |de: &Gris, tope: f32, x: f32, y: f32| media(de, x, y).powi(2) * tope;
    Some([0, 1, 2].map(|cual: usize| {
        let mut imagen = RgbaImage::new(ancho, alto);
        por_filas(&mut imagen, |fila, puntos| {
            let y = fila as f32 + 0.5;
            for (columna, punto) in puntos.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = columna as f32 + 0.5;
                let (ex, ey) = encaje.escena(x, y);
                let tapa = media(&silueta, ex, ey);
                if tapa < 0.004 {
                    continue;
                }
                let (l, m, c) =
                    (valor(&luz[cual], TOPES[0], ex, ey), valor(&medio, TOPES[1], ex, ey), valor(&aire, TOPES[2], ex, ey));
                let arena = 1. + (azar((x / 1.5).floor() + 0.5, (y / 1.5).floor() + 0.5) - 0.5) * 0.12;
                let sombra = orla(x, y, ancho as f32, alto as f32);
                let grano = (azar(x + 13., y + 7.) - 0.5) * 1.8;
                let color = [0, 1, 2].map(|k| {
                    let suma = luces.luna[k] * l + luces.medio[k] * m + luces.cielo[k] * c;
                    tono.de(suma * arena) * sombra + grano
                });
                pon(punto, color, tapa);
            }
        });
        imagen
    }))
}

/// Pinta la noche entera. Tarda lo suyo: nunca en el hilo de la ventana. `None` si las imágenes no se pueden leer.
pub fn compone(ancho: u32, alto: u32, luces: &Luces) -> Option<Escena> {
    let (encaje, tono) = (Encaje::en(ancho as f32, alto as f32), Tono::nuevo());
    Some(Escena {
        cielo: cielo(ancho, alto, encaje, luces, &tono),
        dunas: dunas(ancho, alto, encaje, luces, &tono)?,
    })
}

/// Y lo que se mueve. También aparte: son unas décimas de segundo.
pub fn lo_que_flota(luces: &Luces) -> Flota {
    let rizos = thread::scope(|sitio| {
        let cada = |cual: usize| sitio.spawn(move || (0..GIROS).map(|n| rizo(cual, giro_de(n), luces)).collect::<Vec<_>>());
        let todos: Vec<_> = (0..RIZOS).map(cada).collect();
        todos.into_iter().flat_map(|uno| uno.join().unwrap_or_default()).collect()
    });
    let hebras = [HEBRA, HEBRA / 3].into_iter().flat_map(|lado| (0..CUESTAS).map(move |n| hebra(lado, n, luces))).collect();
    Flota { nubes: nubes(), sombras: sombras(), rizos, hebras }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_escena_llena_cualquier_ventana() {
        for (ancho, alto) in [(1600., 1000.), (1920., 1080.), (3440., 1440.), (900., 1400.), (5120., 1440.)] {
            let encaje = Encaje::en(ancho, alto);
            for (x, y) in [(0., 0.), (ancho, alto)] {
                let (ex, ey) = encaje.escena(x, y);
                assert!((-0.5..=ANCHA + 0.5).contains(&ex) && (-0.5..=ALTA + 0.5).contains(&ey), "{ancho}x{alto}: {ex} {ey}");
                let (mx, my) = encaje.mira(x, y);
                let (vx, vy) = encaje.pone(mx, my);
                assert!((vx - x).abs() < 0.1 && (vy - y).abs() < 0.1, "{ancho}x{alto}: {vx} {vy}");
            }
        }
    }

    #[test]
    fn las_nubes_se_repiten_sin_que_se_note_la_junta() {
        for y in [0.3, 2.7, 9.1] {
            assert!((ruido(0.25, y, 6.) - ruido(6.25, y, 6.)).abs() < 1e-4);
        }
    }

    #[test]
    fn se_pinta_de_noche_en_las_dos_ediciones() {
        for luces in [NOCHE, BRASA, FOSFORO, ARCH] {
            let escena = compone(320, 200, &luces).unwrap();
            let claro = |imagen: &RgbaImage, x: u32, y: u32| {
                let [b, g, r, _] = imagen.get_pixel(x, y).0;
                (u32::from(b) + u32::from(g) + u32::from(r)) / 3
            };
            // Arriba, casi negro; la ladera que mira a la luna, la que más.
            assert!(claro(&escena.cielo, 160, 3) < 30);
            let (ladera, sombra) = (claro(&escena.dunas[1], 130, 90), claro(&escena.dunas[1], 220, 150));
            assert!(ladera > sombra + 25 && ladera < 190, "{ladera} {sombra}");
            // La duna tapa el cielo por abajo y lo deja ver por arriba.
            let tapa = |x: u32, y: u32| escena.dunas[1].get_pixel(x, y).0[3];
            assert_eq!((tapa(160, 10), tapa(160, 190)), (0, 255));
        }
    }
}
