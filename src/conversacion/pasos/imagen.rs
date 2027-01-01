// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las imágenes que lee o crea una IA, en pequeño. Vienen de fuera: se abren aparte, con un tope de tamaño, y de un
//! dibujo (svg) solo se pinta lo que lleva dentro. Si pide algo de otro sitio se queda como código.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};

/// Lo que ocupa como mucho en la pantalla: todo el ancho de lo hablado. Se guarda a algo más, para que salga fina.
pub const ANCHA: f32 = 800.;
pub const ALTA: f32 = 520.;
/// Cuánto más.
const FINA: f32 = 1.5;

const PESA: u64 = 40 << 20;
const PESA_UN_DIBUJO: usize = 256 << 10;
const LADO: u32 = 16_000;
const EN_MEMORIA: u64 = 300 << 20;

/// Una imagen lista para enseñarse, con lo que ocupa en la pantalla y lo que mide la de verdad.
#[derive(Clone)]
pub struct Miniatura {
    pub imagen: Arc<Image>,
    pub ancho: f32,
    pub alto: f32,
    pub mide: (u32, u32),
}

/// Las de una conversación, por el paso en el que salen. `None`: se está abriendo o no se puede enseñar.
#[derive(Default)]
pub struct Miniaturas(pub HashMap<String, Option<Miniatura>>);

/// De dónde sale: de un archivo del ordenador, o de lo que la IA acaba de escribir.
pub enum DeDonde {
    Archivo(PathBuf),
    Escrito(String),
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
    let ruta = match que {
        DeDonde::Escrito(dibujo) => return de_un_dibujo(&dibujo),
        // Una ruta de red haría que Windows se presentara a otro ordenador solo por enseñarla.
        DeDonde::Archivo(ruta) if de_la_red(&ruta) => return None,
        DeDonde::Archivo(ruta) => ruta,
    };
    if std::fs::metadata(&ruta).ok().filter(|datos| datos.is_file())?.len() > PESA {
        return None;
    }
    let bytes = std::fs::read(&ruta).ok()?;
    if es_dibujo(&ruta.to_string_lossy()) { de_un_dibujo(std::str::from_utf8(&bytes).ok()?) } else { de_una_foto(&bytes) }
}

fn de_la_red(ruta: &Path) -> bool {
    let ruta = ruta.to_string_lossy().replace('/', "\\");
    ruta.starts_with("\\\\") && !ruta.starts_with("\\\\?\\") || ruta.to_uppercase().starts_with("\\\\?\\UNC")
}

fn de_una_foto(bytes: &[u8]) -> Option<Miniatura> {
    let mut lector = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut tope = image::Limits::default();
    (tope.max_image_width, tope.max_image_height, tope.max_alloc) = (Some(LADO), Some(LADO), Some(EN_MEMORIA));
    lector.limits(tope);
    let foto = lector.decode().ok()?;
    let mide = (foto.width(), foto.height());
    let (ancho, alto) = cabe(mide.0 as f32, mide.1 as f32)?;
    // Encogida, para no tener la de verdad en la memoria mientras el chat esté abierto.
    let chica = if mide.0 as f32 > ancho * FINA { foto.thumbnail((ancho * FINA) as u32, (alto * FINA).ceil() as u32) } else { foto };
    let mut png = vec![];
    chica.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(Miniatura { imagen: Arc::new(Image::from_bytes(ImageFormat::Png, png)), ancho, alto, mide })
}

fn de_un_dibujo(dibujo: &str) -> Option<Miniatura> {
    let (dentro, ancho_suyo, alto_suyo) = solo_lo_de_dentro(dibujo)?;
    let (ancho, alto) = cabe(ancho_suyo, alto_suyo)?;
    // Va dentro de otro del tamaño justo: el suyo podría pedir una imagen enorme.
    let marco = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {ancho_suyo} {alto_suyo}\">{dentro}</svg>",
        ancho * FINA,
        alto * FINA
    );
    let imagen = Arc::new(Image::from_bytes(ImageFormat::Svg, marco.into_bytes()));
    Some(Miniatura { imagen, ancho, alto, mide: (ancho_suyo.round() as u32, alto_suyo.round() as u32) })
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
    use std::path::Path;

    use super::*;

    const PAN: &str = "<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" stroke-width=\"3\" viewBox=\"0 0 1600 400\"><rect fill='url(#a)' width=\"9\"/></svg>";

    #[test]
    fn un_dibujo_se_encoge_hasta_que_cabe() {
        let mini = de_un_dibujo(PAN).unwrap();
        assert_eq!((mini.ancho, mini.alto, mini.mide), (800., 200., (1600, 400)));
        let marco = std::str::from_utf8(mini.imagen.bytes()).unwrap();
        assert!(marco.starts_with("<svg ") && marco.contains("width=\"1200\"") && !marco.contains("<?xml"));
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
        assert_eq!((mini.ancho, mini.alto, mini.mide), (800., 200., (1200, 300)));
        assert!(de_una_foto(&png[..40]).is_none() && de_una_foto(b"pan").is_none());
    }

    #[test]
    fn no_se_va_a_otro_ordenador_a_por_una_imagen() {
        assert!(de_la_red(Path::new(r"\\malo\pan.png")) && de_la_red(Path::new("//malo/pan.png")));
        assert!(de_la_red(Path::new(r"\\?\UNC\malo\pan.png")));
        assert!(!de_la_red(Path::new(r"C:\pan.png")) && !de_la_red(Path::new(r"\\?\C:\pan.png")));
        assert!(es_imagen("a/Pan.PNG") && es_imagen("pan.svg") && !es_imagen("pan.rs") && !es_imagen("png"));
    }
}
