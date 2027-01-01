// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La copia de un archivo que solo crece. Va apretada y por trozos, uno detrás de otro: para ponerla al día se añade lo
//! nuevo al final, sin volver a leer ni a escribir lo de antes, que los hay de más de un giga.
//!
//! Cada trozo lleva delante cuánto mide y su huella. Así se sabe si el original sigue siendo el mismo, y uno que se quedó
//! a medias al apagarse el ordenador se reconoce y se quita.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use sha2::{Digest as _, Sha256};
use crate::idioma::t;

const MARCA: [u8; 4] = *b"LUP1";
/// La marca, lo que medía, lo que mide apretado y su huella.
const CABECERA: usize = 4 + 8 + 8 + 32;
/// Lo más que se tiene en la memoria de una vez.
const TROZO: u64 = 4 * 1024 * 1024;

type Huella = [u8; 32];

#[derive(Debug, PartialEq)]
struct Trozo {
    /// En qué byte del original empieza, y cuánto mide.
    desde: u64,
    largo: u64,
    /// Lo mismo, en la copia.
    sitio: u64,
    apretado: u64,
    huella: Huella,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hecho {
    Igual,
    Anadido,
    /// El original ya no era el mismo: la copia se ha hecho entera otra vez, y la de antes está al lado.
    DeNuevo,
}

fn huella(datos: &[u8]) -> Huella {
    Sha256::digest(datos).into()
}

fn mal(que: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, que)
}

/// Los trozos que están enteros, y en qué byte acaba el último.
fn indice(copia: &mut File) -> io::Result<(Vec<Trozo>, u64)> {
    let fin = copia.metadata()?.len();
    let (mut trozos, mut sitio, mut desde) = (vec![], 0, 0);
    while sitio + CABECERA as u64 <= fin {
        let mut cabecera = [0; CABECERA];
        copia.seek(SeekFrom::Start(sitio))?;
        copia.read_exact(&mut cabecera)?;
        let numero = |en: usize| u64::from_le_bytes(std::array::from_fn(|ix| cabecera[en + ix]));
        let (largo, apretado) = (numero(4), numero(12));
        let cuerpo = sitio + CABECERA as u64;
        if cabecera[..4] != MARCA || largo > TROZO || apretado > fin - cuerpo {
            break;
        }
        trozos.push(Trozo { desde, largo, sitio: cuerpo, apretado, huella: std::array::from_fn(|ix| cabecera[20 + ix]) });
        (sitio, desde) = (cuerpo + apretado, desde + largo);
    }
    Ok((trozos, sitio))
}

fn lee(archivo: &mut File, desde: u64, largo: u64) -> io::Result<Vec<u8>> {
    let mut datos = vec![0; largo as usize];
    archivo.seek(SeekFrom::Start(desde))?;
    archivo.read_exact(&mut datos)?;
    Ok(datos)
}

fn mete(copia: &mut File, datos: &[u8]) -> io::Result<()> {
    let mut trozo = Vec::with_capacity(CABECERA + datos.len() / 3);
    trozo.extend(MARCA);
    trozo.extend((datos.len() as u64).to_le_bytes());
    trozo.extend([0; 8]);
    trozo.extend(huella(datos));
    let mut aprieta = DeflateEncoder::new(trozo, Compression::fast());
    aprieta.write_all(datos)?;
    let mut trozo = aprieta.finish()?;
    let apretado = (trozo.len() - CABECERA) as u64;
    trozo[12..20].copy_from_slice(&apretado.to_le_bytes());
    copia.write_all(&trozo)
}

/// Donde queda la de antes si el original ha dejado de ser el mismo.
pub fn la_de_antes(copia: &Path) -> PathBuf {
    copia.with_extension("antes")
}

/// Deja la copia igual que el original. Si no hay original no toca nada: es justo para eso.
pub fn pon_al_dia(de: &Path, a: &Path) -> io::Result<Hecho> {
    let mut original = match File::open(de) {
        Ok(original) => original,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Hecho::Igual),
        Err(error) => return Err(error),
    };
    // Puede estar creciendo: se copia hasta donde llega ahora.
    let hasta = original.metadata()?.len();
    fs::create_dir_all(a.parent().unwrap_or(a))?;
    let mut copia = File::options().read(true).write(true).create(true).truncate(false).open(a)?;
    let (trozos, fin) = indice(&mut copia)?;
    let mut lleva = trozos.last().map_or(0, |ultimo| ultimo.desde + ultimo.largo);
    let es_el_mismo = match trozos.last() {
        _ if hasta < lleva => false,
        Some(ultimo) => huella(&lee(&mut original, ultimo.desde, ultimo.largo)?) == ultimo.huella,
        // Ahí hay algo, pero no es una copia.
        None => fin == copia.metadata()?.len(),
    };
    let mut hecho = Hecho::Anadido;
    if es_el_mismo {
        if hasta == lleva {
            return Ok(Hecho::Igual);
        }
        copia.set_len(fin)?;
        copia.seek(SeekFrom::Start(fin))?;
    } else {
        drop(copia);
        fs::rename(a, la_de_antes(a))?;
        copia = File::create(a)?;
        (lleva, hecho) = (0, Hecho::DeNuevo);
    }
    while lleva < hasta {
        let datos = lee(&mut original, lleva, TROZO.min(hasta - lleva))?;
        mete(&mut copia, &datos)?;
        lleva += datos.len() as u64;
    }
    copia.sync_data()?;
    Ok(hecho)
}

/// Vuelve a escribir el original, entero o nada.
pub fn saca(copia: &Path, a: &Path) -> io::Result<()> {
    let mut copia = File::open(copia)?;
    let (trozos, _) = indice(&mut copia)?;
    if trozos.is_empty() {
        return Err(mal(t!("la copia está vacía")));
    }
    fs::create_dir_all(a.parent().unwrap_or(a))?;
    let a_medias = a.with_extension("lup");
    let escrito = File::create(&a_medias).and_then(|mut sale| {
        for trozo in &trozos {
            let mut datos = Vec::with_capacity(trozo.largo as usize);
            let apretado = lee(&mut copia, trozo.sitio, trozo.apretado)?;
            DeflateDecoder::new(&apretado[..]).take(TROZO + 1).read_to_end(&mut datos)?;
            if huella(&datos) != trozo.huella {
                return Err(mal(t!("la copia está estropeada")));
            }
            sale.write_all(&datos)?;
        }
        sale.sync_data()
    });
    escrito.and_then(|()| fs::rename(&a_medias, a)).inspect_err(|_| {
        fs::remove_file(&a_medias).ok();
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Casa(PathBuf);

    impl Casa {
        fn nueva(cual: &str) -> Self {
            let sitio = std::env::temp_dir().join(format!("lup-trozos-{cual}-{}", std::process::id()));
            fs::remove_dir_all(&sitio).ok();
            fs::create_dir_all(&sitio).unwrap();
            Self(sitio)
        }

        fn rutas(&self) -> (PathBuf, PathBuf) {
            (self.0.join("charla.jsonl"), self.0.join("copias").join("charla.copia"))
        }
    }

    impl Drop for Casa {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn lineas(cuantas: usize) -> String {
        (0..cuantas).map(|n| format!("{{\"type\":\"user\",\"uuid\":\"{n}\",\"message\":\"el pan número {n}\"}}\n")).collect()
    }

    fn cuantos(copia: &Path) -> usize {
        indice(&mut File::open(copia).unwrap()).unwrap().0.len()
    }

    #[test]
    fn solo_se_anade_lo_nuevo_y_vuelve_entera() {
        let casa = Casa::nueva("crece");
        let (original, copia) = casa.rutas();
        assert_eq!(pon_al_dia(&original, &copia).unwrap(), Hecho::Igual, "no hay nada que copiar");
        assert!(!copia.exists());
        let mut todo = lineas(2_000);
        fs::write(&original, &todo).unwrap();
        assert_eq!(pon_al_dia(&original, &copia).unwrap(), Hecho::Anadido);
        let media = fs::metadata(&copia).unwrap().len();
        assert!(media * 4 < todo.len() as u64, "no se aprieta: {media} de {}", todo.len());
        assert_eq!(pon_al_dia(&original, &copia).unwrap(), Hecho::Igual);
        todo += "{\"uno\":\"más\"}\n";
        fs::write(&original, &todo).unwrap();
        assert_eq!((pon_al_dia(&original, &copia).unwrap(), cuantos(&copia)), (Hecho::Anadido, 2));
        assert!(fs::metadata(&copia).unwrap().len() < media + 200, "se ha vuelto a copiar todo");
        // Borrada la de la IA, vuelve tal cual.
        fs::remove_file(&original).unwrap();
        assert_eq!(pon_al_dia(&original, &copia).unwrap(), Hecho::Igual, "sin original, la copia no se toca");
        saca(&copia, &original).unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), todo);
        // Y se sigue desde ahí.
        fs::write(&original, todo.clone() + "sigue\n").unwrap();
        assert_eq!((pon_al_dia(&original, &copia).unwrap(), cuantos(&copia)), (Hecho::Anadido, 3));
    }

    #[test]
    fn una_enorme_va_por_trozos() {
        let casa = Casa::nueva("enorme");
        let (original, copia) = casa.rutas();
        // Sin repetirse, para que no salga todo de un golpe al apretar.
        let todo: Vec<u8> = (0..TROZO as u32 / 2).flat_map(|n| n.wrapping_mul(2_654_435_761).to_le_bytes()).collect();
        fs::write(&original, &todo).unwrap();
        pon_al_dia(&original, &copia).unwrap();
        assert_eq!(cuantos(&copia), 2);
        fs::remove_file(&original).unwrap();
        saca(&copia, &original).unwrap();
        assert!(fs::read(&original).unwrap() == todo);
    }

    #[test]
    fn lo_que_se_quedo_a_medias_se_quita_y_se_sigue() {
        let casa = Casa::nueva("a-medias");
        let (original, copia) = casa.rutas();
        let todo = lineas(50);
        fs::write(&original, &todo[..1_000]).unwrap();
        pon_al_dia(&original, &copia).unwrap();
        let bueno = fs::read(&copia).unwrap();
        fs::write(&original, &todo).unwrap();
        pon_al_dia(&original, &copia).unwrap();
        // Se fue la luz escribiendo el segundo.
        let entera = fs::read(&copia).unwrap();
        fs::write(&copia, &entera[..bueno.len() + 70]).unwrap();
        assert_eq!(pon_al_dia(&original, &copia).unwrap(), Hecho::Anadido);
        assert!(fs::read(&copia).unwrap() == entera);
        // Con el original ya borrado, al menos vuelve lo que está entero.
        fs::write(&copia, &entera[..bueno.len() + 70]).unwrap();
        fs::remove_file(&original).unwrap();
        saca(&copia, &original).unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), todo[..1_000]);
    }

    #[test]
    fn si_el_original_es_otro_la_copia_de_antes_no_se_pierde() {
        let casa = Casa::nueva("otro");
        let (original, copia) = casa.rutas();
        fs::write(&original, lineas(100)).unwrap();
        pon_al_dia(&original, &copia).unwrap();
        for otro in ["corto\n".to_string(), lineas(200).replace("pan", "pez")] {
            let antes = fs::read(&copia).unwrap();
            fs::write(&original, &otro).unwrap();
            assert_eq!(pon_al_dia(&original, &copia).unwrap(), Hecho::DeNuevo);
            assert!(fs::read(la_de_antes(&copia)).unwrap() == antes);
            saca(&copia, &original).unwrap();
            assert_eq!(fs::read_to_string(&original).unwrap(), otro);
        }
    }

    #[test]
    fn de_una_estropeada_no_sale_nada_a_medias() {
        let casa = Casa::nueva("rota");
        let (original, copia) = casa.rutas();
        fs::write(&original, lineas(100)).unwrap();
        pon_al_dia(&original, &copia).unwrap();
        fs::remove_file(&original).unwrap();
        let mut rota = fs::read(&copia).unwrap();
        let medio = rota.len() / 2;
        rota[medio] ^= 0xff;
        fs::write(&copia, rota).unwrap();
        assert!(saca(&copia, &original).is_err());
        assert_eq!(fs::read_dir(&casa.0).unwrap().count(), 1, "ha dejado algo a medias");
        fs::write(&copia, "esto no es una copia").unwrap();
        assert!(saca(&copia, &original).is_err());
    }
}
