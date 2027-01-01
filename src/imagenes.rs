// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las imágenes de un chat: las que se mandan, las que lee, crea o nombra una IA y las que devuelven sus herramientas.
//! Vienen de fuera: se abren aparte, con un tope de tamaño, y de un dibujo (svg) solo se pinta lo que lleva dentro. Si
//! pide algo de otro sitio se queda como código.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};
use image::{DynamicImage, ImageDecoder as _};

use crate::historial;

/// Lo que ocupa como mucho en el chat. Se guarda a algo más, para que salga fina.
pub const ANCHA: f32 = 420.;
pub const ALTA: f32 = 280.;
/// Cuánto más.
const FINA: f32 = 2.;

const PESA: u64 = 40 << 20;
const PESA_UN_DIBUJO: usize = 256 << 10;
const LADO: u32 = 16_000;
/// Los puntos de una foto de las más grandes de un móvil. Se miran antes de abrirla: un archivo de nada puede decir que
/// mide lo que no cabe en la memoria.
const PUNTOS: u64 = 64_000_000;
const EN_MEMORIA: u64 = 300 << 20;

/// Una de las del chat.
#[derive(Clone)]
pub struct Una {
    /// Por lo que se la reconoce entre las demás.
    pub clave: String,
    pub nombre: String,
    pub de: DeDonde,
    /// El suyo, si lo tiene. De un dibujo que se acaba de escribir se enseña lo escrito, pero archivo también hay.
    pub archivo: Option<PathBuf>,
}

/// Una imagen lista para enseñarse, con lo que ocupa en la pantalla y lo que mide la de verdad.
#[derive(Clone)]
pub struct Miniatura {
    pub imagen: Arc<Image>,
    pub ancho: f32,
    pub alto: f32,
    pub mide: (u32, u32),
}

/// De dónde sale.
#[derive(Clone)]
pub enum DeDonde {
    Archivo(PathBuf),
    /// Un dibujo que la IA acaba de escribir.
    Escrito(String),
    /// La ha mandado la persona desde aquí, o la ha devuelto una herramienta.
    Suelta(Arc<Image>),
    /// Está en lo que Claude guardó de la conversación: en qué archivos puede estar, de qué mensaje o de qué paso es, y
    /// cuál de las suyas.
    Apuntada { donde: Arc<[PathBuf]>, de: String, cual: usize },
}

/// Lo que hay dentro, aún sin abrir.
pub enum Dentro {
    Foto(Vec<u8>),
    Dibujo(String),
}

impl DeDonde {
    /// Tarda: va fuera del hilo de la pantalla.
    pub fn lee(&self) -> Option<Dentro> {
        match self {
            Self::Escrito(dibujo) => Some(Dentro::Dibujo(dibujo.clone())),
            Self::Suelta(imagen) => dentro_de(&imagen.bytes, imagen.format == ImageFormat::Svg),
            Self::Apuntada { donde, de, cual } => {
                let (tipo, bytes) = donde.iter().find_map(|archivo| historial::imagen_de(archivo, de, *cual))?;
                dentro_de(&bytes, tipo == ImageFormat::Svg.mime_type())
            }
            Self::Archivo(ruta) => {
                if std::fs::metadata(ruta).ok().filter(|datos| datos.is_file())?.len() > PESA {
                    return None;
                }
                dentro_de(&std::fs::read(ruta).ok()?, es_dibujo(&ruta.to_string_lossy()))
            }
        }
    }
}

fn dentro_de(bytes: &[u8], es_dibujo: bool) -> Option<Dentro> {
    Some(if es_dibujo { Dentro::Dibujo(std::str::from_utf8(bytes).ok()?.into()) } else { Dentro::Foto(bytes.to_vec()) })
}

fn acaba_en(ruta: &str) -> Option<String> {
    ruta.rsplit_once('.').map(|(_, acaba)| acaba.to_lowercase())
}

pub fn es_imagen(ruta: &str) -> bool {
    acaba_en(ruta).is_some_and(|acaba| matches!(acaba.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg"))
}

pub fn es_dibujo(ruta: &str) -> bool {
    acaba_en(ruta).as_deref() == Some("svg")
}

/// Tarda: va fuera del hilo de la pantalla.
pub fn abre(que: DeDonde) -> Option<Miniatura> {
    match que.lee()? {
        Dentro::Foto(bytes) => de_una_foto(&bytes),
        Dentro::Dibujo(dibujo) => de_un_dibujo(&dibujo),
    }
}

/// La foto entera, derecha aunque el móvil la guardara tumbada. Nada si mide más de lo que cabe.
pub fn la_foto(bytes: &[u8]) -> Option<DynamicImage> {
    let mut lector = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut tope = image::Limits::default();
    (tope.max_image_width, tope.max_image_height, tope.max_alloc) = (Some(LADO), Some(LADO), Some(EN_MEMORIA));
    lector.limits(tope);
    let mut dentro = lector.into_decoder().ok()?;
    let (ancho, alto) = dentro.dimensions();
    if u64::from(ancho) * u64::from(alto) > PUNTOS {
        return None;
    }
    let derecha = dentro.orientation().ok();
    let mut foto = DynamicImage::from_decoder(dentro).ok()?;
    if let Some(derecha) = derecha {
        foto.apply_orientation(derecha);
    }
    Some(foto)
}

fn de_una_foto(bytes: &[u8]) -> Option<Miniatura> {
    let foto = la_foto(bytes)?;
    let mide = (foto.width(), foto.height());
    let (ancho, alto) = cabe(mide.0 as f32, mide.1 as f32)?;
    // Encogida, para no tener la de verdad en la memoria mientras el chat esté abierto.
    let chica = if mide.0 as f32 > ancho * FINA { foto.thumbnail((ancho * FINA) as u32, (alto * FINA).ceil() as u32) } else { foto };
    let mut png = vec![];
    chica.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(Miniatura { imagen: Arc::new(Image::from_bytes(ImageFormat::Png, png)), ancho, alto, mide })
}

fn de_un_dibujo(dibujo: &str) -> Option<Miniatura> {
    let suyo = solo_lo_de_dentro(dibujo)?;
    let (ancho, alto) = cabe(suyo.1, suyo.2)?;
    let imagen = enmarca(suyo, (ancho * FINA, alto * FINA));
    Some(Miniatura { imagen, ancho, alto, mide: (suyo.1.round() as u32, suyo.2.round() as u32) })
}

/// El dibujo para verlo a toda la ventana, y lo que dice que mide. Se pinta con ese lado más largo, para que al
/// acercarse siga saliendo fino.
pub fn dibujo_en_grande(dibujo: &str, lado: f32) -> Option<(Arc<Image>, (f32, f32))> {
    let suyo = solo_lo_de_dentro(dibujo)?;
    let (ancho, alto) = (suyo.1, suyo.2);
    cabe(ancho, alto)?;
    let crece = lado / ancho.max(alto);
    let mide = ((ancho * crece).round().max(1.), (alto * crece).round().max(1.));
    Some((enmarca(suyo, mide), (ancho, alto)))
}

/// Va dentro de otro del tamaño justo: el suyo podría pedir una imagen enorme.
fn enmarca((dentro, ancho_suyo, alto_suyo): (&str, f32, f32), (ancho, alto): (f32, f32)) -> Arc<Image> {
    let marco = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{ancho}\" height=\"{alto}\" viewBox=\"0 0 {ancho_suyo} {alto_suyo}\">{dentro}</svg>"
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, marco.into_bytes()))
}

/// Lo que ocupa al encogerla para que quepa. Una más pequeña se queda como es.
fn cabe(ancho: f32, alto: f32) -> Option<(f32, f32)> {
    let bien = |lado: f32| lado.is_finite() && lado >= 1.;
    (bien(ancho) && bien(alto)).then(|| {
        let encoge = (ANCHA / ancho).min(ALTA / alto).min(1.);
        ((ancho * encoge).round().max(1.), (alto * encoge).round().max(1.))
    })
}

/// El dibujo desde su primera etiqueta, y lo que mide. `None` si pide algo de fuera o no dice su tamaño.
fn solo_lo_de_dentro(dibujo: &str) -> Option<(&str, f32, f32)> {
    let empieza = dibujo.find("<svg")?;
    let dentro = &dibujo[empieza..];
    if dentro.len() > PESA_UN_DIBUJO || pide_de_fuera(dentro) {
        return None;
    }
    let raiz = &dentro[..dentro.find('>')?];
    let lado = |nombre: &str| atributo(raiz, nombre)?.trim_end_matches("px").trim().parse::<f32>().ok();
    let caja: Vec<f32> = atributo(raiz, "viewBox")
        .map(|caja| caja.split([' ', ',']).filter_map(|numero| numero.parse().ok()).collect())
        .unwrap_or_default();
    let de_la_caja = |ix: usize| (caja.len() == 4).then(|| caja[ix]);
    Some((dentro, lado("width").or(de_la_caja(2))?, lado("height").or(de_la_caja(3))?))
}

/// Solo valen los enlaces a algo suyo («#sombra»). Un archivo o una página, ni se buscan.
fn pide_de_fuera(dibujo: &str) -> bool {
    let junto: String = dibujo.to_lowercase().chars().filter(|letra| !letra.is_whitespace() && !"\"'".contains(*letra)).collect();
    let fuera = |marca: &str| junto.match_indices(marca).any(|(ix, _)| !junto[ix + marca.len()..].starts_with('#'));
    ["<image", "<feimage", "<foreignobject", "<script", "@import", "<!doctype", "<!entity"].iter().any(|una| junto.contains(una))
        || fuera("href=")
        || fuera("url(")
}

fn atributo<'a>(etiqueta: &'a str, nombre: &str) -> Option<&'a str> {
    for (ix, _) in etiqueta.match_indices(nombre) {
        // Que no sea el final de otro, como «stroke-width».
        let suelto = etiqueta[..ix].ends_with(char::is_whitespace);
        let Some(resto) = etiqueta[ix + nombre.len()..].trim_start().strip_prefix('=').filter(|_| suelto) else { continue };
        let resto = resto.trim_start();
        let comilla = resto.chars().next().filter(|letra| matches!(letra, '"' | '\''))?;
        return resto[1..].split(comilla).next();
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const PAN: &str = "<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" stroke-width=\"3\" viewBox=\"0 0 1600 400\"><rect fill='url(#a)' width=\"9\"/></svg>";

    #[test]
    fn un_dibujo_se_encoge_hasta_que_cabe() {
        let mini = de_un_dibujo(PAN).unwrap();
        assert_eq!((mini.ancho, mini.alto, mini.mide), (420., 105., (1600, 400)));
        let marco = std::str::from_utf8(mini.imagen.bytes()).unwrap();
        assert!(marco.starts_with("<svg ") && marco.contains("width=\"840\"") && !marco.contains("<?xml"));
        let chico = de_un_dibujo("<svg width=\"24px\" height='24'></svg>").unwrap();
        assert_eq!((chico.ancho, chico.alto), (24., 24.));
    }

    #[test]
    fn un_dibujo_que_pide_algo_de_fuera_no_se_pinta() {
        let con = |dentro: &str| de_un_dibujo(&format!("<svg viewBox=\"0 0 9 9\">{dentro}</svg>")).is_some();
        assert!(con("<use href=\"#pan\"/>") && con("<path d=\"M0 0\"/>"));
        for malo in [
            "<image href=\"\\\\malo.es\\x.png\"/>",
            "<use xlink:href = 'https://malo.es/a.svg#b'/>",
            "<rect fill=\"url( 'file:///c:/x' )\"/>",
            "<style>@import 'https://malo.es'</style>",
            "<FOREIGNOBJECT/>",
        ] {
            assert!(!con(malo), "{malo}");
        }
        assert!(de_un_dibujo("<svg><path/></svg>").is_none() && de_un_dibujo("no es un dibujo").is_none());
        assert!(de_un_dibujo("<svg width=\"0\" height=\"NaN\"></svg>").is_none());
    }

    #[test]
    fn una_foto_se_encoge_y_una_rota_no_se_ensena() {
        let mut png = vec![];
        image::DynamicImage::new_rgb8(1200, 300).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let mini = de_una_foto(&png).unwrap();
        assert_eq!((mini.ancho, mini.alto, mini.mide), (420., 105., (1200, 300)));
        assert!(de_una_foto(&png[..40]).is_none() && de_una_foto(b"pan").is_none());
    }

    #[test]
    fn una_foto_que_dice_medir_demasiado_no_se_abre() {
        // En un mapa de bits, lo que mide va escrito al principio, aunque detrás no haya casi nada.
        let con = |ancho: u32, alto: u32| {
            let mut bmp = vec![b'B', b'M', 0, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0];
            bmp.extend(ancho.to_le_bytes());
            bmp.extend(alto.to_le_bytes());
            bmp.extend([1, 0, 24, 0]);
            bmp.extend([0; 24]);
            bmp.extend([9; 64]);
            bmp
        };
        assert!(la_foto(&con(4, 4)).is_some());
        for (ancho, alto) in [(15_000, 15_000), (40_000, 2), (2, 40_000)] {
            assert!(la_foto(&con(ancho, alto)).is_none(), "{ancho} x {alto}");
        }
    }

    #[test]
    fn un_dibujo_en_grande_tampoco_pide_nada_de_fuera() {
        let (imagen, mide) = dibujo_en_grande(PAN, 3200.).unwrap();
        assert_eq!(mide, (1600., 400.));
        assert!(std::str::from_utf8(imagen.bytes()).unwrap().contains("width=\"3200\" height=\"800\""));
        assert!(dibujo_en_grande("<svg viewBox=\"0 0 9 9\"><image href=\"//malo/x.png\"/></svg>", 3200.).is_none());
    }

    #[test]
    fn la_que_se_manda_se_ve_sin_estar_en_ningun_archivo() {
        let mut png = vec![];
        image::DynamicImage::new_rgb8(30, 20).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let suelta = |formato, bytes| abre(DeDonde::Suelta(Arc::new(Image::from_bytes(formato, bytes))));
        assert_eq!(suelta(ImageFormat::Png, png).unwrap().mide, (30, 20));
        assert_eq!(suelta(ImageFormat::Svg, PAN.as_bytes().to_vec()).unwrap().mide, (1600, 400));
        assert!(suelta(ImageFormat::Png, PAN.as_bytes().to_vec()).is_none());
    }

    #[test]
    fn sabe_que_es_una_imagen() {
        assert!(es_imagen("a/Pan.PNG") && es_imagen("pan.svg") && !es_imagen("pan.rs") && !es_imagen("png"));
    }
}
