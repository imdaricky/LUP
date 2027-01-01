// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La imagen de verdad, lista para verse a toda la ventana y para llevársela. Todo esto tarda: va fuera del hilo de la
//! pantalla.

use std::io::Cursor;
use std::sync::Arc;

use gpui_kit::{App, RenderImage, SvgRenderer, Window};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::imageops::{self, FilterType as Como};
use image::{DynamicImage, ExtendedColorType, Frame, ImageEncoder as _, RgbaImage};

use super::mira::Punto;
use crate::imagenes::{DeDonde, Dentro, dibujo_en_grande, la_foto};

/// Los puntos que se tienen en la memoria de una foto. Las de un móvil caben de sobra; una más grande se ve encogida.
const PUNTOS: f64 = 24_000_000.;
/// De lado, lo que admite la tarjeta gráfica.
const LADO: f64 = 12_000.;
/// El lado de un dibujo. Sale al doble de fino.
const DIBUJO: f32 = 1600.;
/// Hasta qué tamaño se guardan copias más pequeñas.
const LA_MENOR: u32 = 900;

/// La misma a varios tamaños, de mayor a menor, cada una la mitad que la anterior: encogida de golpe, le bailan las
/// líneas finas.
pub struct Grande {
    pub mide: Punto,
    tamanos: Vec<Arc<RenderImage>>,
}

impl Grande {
    pub fn abre(de: &DeDonde, pinta: &SvgRenderer) -> Option<Self> {
        match de.lee()? {
            Dentro::Dibujo(dibujo) => {
                let (dibujo, mide) = dibujo_en_grande(&dibujo, DIBUJO)?;
                let pintado = pinta.render_single_frame(dibujo.bytes(), 1.).ok()?;
                let ((ancho, alto), colores) = (lo_que_mide(&pintado), pintado.as_bytes(0)?.to_vec());
                Some(Self { mide, tamanos: a_varios_tamanos(RgbaImage::from_raw(ancho, alto, colores)?) })
            }
            Dentro::Foto(bytes) => {
                let foto = la_foto(&bytes)?;
                let mide = (foto.width() as f32, foto.height() as f32);
                let mut foto = que_quepa(foto).into_rgba8();
                azul_primero(&mut foto);
                Some(Self { mide, tamanos: a_varios_tamanos(foto) })
            }
        }
    }

    /// La más pequeña que no haya que estirar para llenar ese ancho.
    pub fn para(&self, ancho: f32) -> Option<Arc<RenderImage>> {
        self.tamanos.iter().rfind(|una| lo_que_mide(una).0 as f32 >= ancho).or(self.tamanos.first()).cloned()
    }

    /// Ocupan también en la tarjeta gráfica, y de ahí no se van solas.
    pub fn suelta(self, mut window: Option<&mut Window>, cx: &mut App) {
        for una in self.tamanos {
            cx.drop_image(una, window.as_deref_mut());
        }
    }
}

fn lo_que_mide(imagen: &RenderImage) -> (u32, u32) {
    let mide = imagen.size(0);
    (mide.width.0.max(0) as u32, mide.height.0.max(0) as u32)
}

fn que_quepa(foto: DynamicImage) -> DynamicImage {
    let (ancho, alto) = (f64::from(foto.width()), f64::from(foto.height()));
    let encoge = (PUNTOS / (ancho * alto)).sqrt().min(LADO / ancho.max(alto));
    if encoge >= 1. {
        return foto;
    }
    foto.thumbnail_exact(((ancho * encoge) as u32).max(1), ((alto * encoge) as u32).max(1))
}

/// El motor gráfico quiere el azul delante. Cambia uno por otro: vale también para volver.
fn azul_primero(foto: &mut RgbaImage) {
    foto.as_chunks_mut::<4>().0.iter_mut().for_each(|punto| punto.swap(0, 2));
}

fn a_varios_tamanos(primera: RgbaImage) -> Vec<Arc<RenderImage>> {
    let mut todas = vec![primera];
    while let Some(ultima) = todas.last()
        && ultima.width().max(ultima.height()) >= LA_MENOR * 2
        && ultima.width().min(ultima.height()) >= 2
    {
        todas.push(imageops::resize(ultima, ultima.width() / 2, ultima.height() / 2, Como::Triangle));
    }
    todas.into_iter().map(|una| Arc::new(RenderImage::new(vec![Frame::new(una)]))).collect()
}

fn a_png(foto: &RgbaImage) -> Option<Vec<u8>> {
    let mut png = vec![];
    PngEncoder::new_with_quality(Cursor::new(&mut png), CompressionType::Fast, FilterType::Adaptive)
        .write_image(foto.as_raw(), foto.width(), foto.height(), ExtendedColorType::Rgba8)
        .ok()?;
    Some(png)
}

fn es_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG")
}

/// Para pegarla en otro programa. En PNG, que es lo que entienden todos.
pub fn para_copiar(de: &DeDonde, pinta: &SvgRenderer) -> Option<Vec<u8>> {
    match de.lee()? {
        Dentro::Foto(bytes) if es_png(&bytes) => la_foto(&bytes).map(|_| bytes),
        Dentro::Foto(bytes) => a_png(&la_foto(&bytes)?.into_rgba8()),
        Dentro::Dibujo(dibujo) => {
            let pintado = pinta.render_single_frame(dibujo_en_grande(&dibujo, DIBUJO)?.0.bytes(), 1.).ok()?;
            let (ancho, alto) = lo_que_mide(&pintado);
            let mut foto = RgbaImage::from_raw(ancho, alto, pintado.as_bytes(0)?.to_vec())?;
            azul_primero(&mut foto);
            a_png(&foto)
        }
    }
}

/// Tal como es, sin volver a hacerla, y cómo acaba su nombre.
pub fn para_guardar(de: &DeDonde) -> Option<(Vec<u8>, &'static str)> {
    Some(match de.lee()? {
        Dentro::Dibujo(dibujo) => (dibujo.into_bytes(), "svg"),
        Dentro::Foto(bytes) => {
            let acaba = image::guess_format(&bytes).ok().and_then(|formato| formato.extensions_str().first().copied());
            (bytes, acaba.unwrap_or("png"))
        }
    })
}

#[cfg(test)]
mod pruebas {
    use std::io::Cursor;
    use std::sync::Arc;

    use gpui_kit::{Image, ImageFormat, SvgRenderer};
    use image::{DynamicImage, Rgb, RgbImage};

    use super::{Grande, lo_que_mide, para_copiar, para_guardar, que_quepa};
    use crate::imagenes::DeDonde;

    fn foto(ancho: u32, alto: u32, como: image::ImageFormat) -> DeDonde {
        let mut bytes = vec![];
        let roja = DynamicImage::ImageRgb8(RgbImage::from_pixel(ancho, alto, Rgb([255, 0, 0])));
        roja.write_to(&mut Cursor::new(&mut bytes), como).unwrap();
        DeDonde::Suelta(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
    }

    fn pinta() -> SvgRenderer {
        SvgRenderer::new(Arc::new(()))
    }

    #[test]
    fn se_guarda_a_varios_tamanos_y_se_coge_el_justo() {
        let grande = Grande::abre(&foto(4000, 1000, image::ImageFormat::Png), &pinta()).unwrap();
        assert_eq!(grande.mide, (4000., 1000.));
        let anchos = [5000., 4000., 2100., 1900., 30.].map(|ancho| lo_que_mide(&grande.para(ancho).unwrap()).0);
        assert_eq!(anchos, [4000, 4000, 4000, 2000, 1000]);
        // El rojo, donde lo busca el motor gráfico.
        assert_eq!(grande.para(4000.).unwrap().as_bytes(0).unwrap()[..4], [0, 0, 255, 255]);
    }

    #[test]
    fn una_enorme_se_encoge_sin_cambiar_de_forma() {
        let chica = que_quepa(DynamicImage::new_luma8(10_000, 5_000));
        assert!(chica.width() * chica.height() <= 24_000_000 && chica.width().abs_diff(chica.height() * 2) <= 2);
        let larga = que_quepa(DynamicImage::new_luma8(15_000, 100));
        assert_eq!((larga.width(), larga.height()), (12_000, 80));
    }

    #[test]
    fn se_copia_en_png_y_se_guarda_tal_cual() {
        let suya = foto(30, 20, image::ImageFormat::Jpeg);
        let copia = para_copiar(&suya, &pinta()).unwrap();
        assert_eq!(image::guess_format(&copia).unwrap(), image::ImageFormat::Png);
        let (bytes, acaba) = para_guardar(&suya).unwrap();
        assert_eq!((image::guess_format(&bytes).unwrap(), acaba), (image::ImageFormat::Jpeg, "jpg"));
        let dibujo = DeDonde::Escrito("<svg viewBox=\"0 0 20 10\"><rect width=\"20\" height=\"10\" fill=\"#f00\"/></svg>".into());
        let copia = image::load_from_memory(&para_copiar(&dibujo, &pinta()).unwrap()).unwrap().into_rgba8();
        assert_eq!((copia.dimensions(), copia[(50, 50)].0), ((3200, 1600), [255, 0, 0, 255]));
        assert_eq!(para_guardar(&dibujo).unwrap().1, "svg");
    }
}
