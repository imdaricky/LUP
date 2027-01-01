// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Donde se guarda lo de dentro de los archivos: cada cosa una sola vez, con el nombre de su huella. Está en lo de Lup,
//! nunca en la carpeta de la persona, y no hace falta git.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use sha2::{Digest as _, Sha256};

use crate::enlace::cifrado;
use crate::idioma::t;

/// Cómo va guardado: lo dice la primera letra.
const TAL_CUAL: u8 = b'0';
const APRETADO: u8 = b'1';
/// Solo lo abre este usuario de Windows en este ordenador.
const CIFRADO: u8 = b'2';

#[derive(Debug, Clone, PartialEq)]
pub struct Almacen {
    sitio: PathBuf,
}

pub fn huella(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut dicha = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(dicha, "{byte:02x}");
    }
    dicha
}

fn roto(porque: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, porque.to_string())
}

impl Almacen {
    /// El de una carpeta, dentro de lo de Lup.
    pub fn de(datos: &Path, raiz: &Path) -> Self {
        let suya = raiz.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
        Self { sitio: todos(datos).join(&huella(suya.as_bytes())[..20]) }
    }

    pub fn sitio(&self) -> &Path {
        &self.sitio
    }

    fn cosas(&self) -> PathBuf {
        self.sitio.join("cosas")
    }

    fn de_esa(&self, huella: &str) -> io::Result<PathBuf> {
        // Lo que se lee del disco puede estar roto: que nunca acabe siendo una ruta.
        let vale = huella.len() == 64 && huella.bytes().all(|letra| letra.is_ascii_hexdigit());
        if vale { Ok(self.cosas().join(&huella[..2]).join(&huella[2..])) } else { Err(roto(t!("Una huella rota"))) }
    }

    #[cfg(test)]
    pub fn esta(&self, huella: &str) -> bool {
        self.de_esa(huella).is_ok_and(|ruta| ruta.is_file())
    }

    /// Lo guarda y devuelve con qué nombre. `secreto`: cifrado, que son claves.
    pub fn guarda(&self, bytes: &[u8], secreto: bool) -> io::Result<String> {
        static OTRO: AtomicU64 = AtomicU64::new(0);
        let huella = huella(bytes);
        let ruta = self.de_esa(&huella)?;
        if ruta.is_file() {
            return Ok(huella);
        }
        let mut va = vec![if secreto { CIFRADO } else { APRETADO }];
        if secreto {
            va.extend(cifrado::guarda(bytes).ok_or_else(|| roto(t!("Windows no ha podido cifrarlo")))?);
        } else {
            let mut aprieta = DeflateEncoder::new(va, Compression::fast());
            aprieta.write_all(bytes)?;
            va = aprieta.finish()?;
            if va.len() > bytes.len() {
                va.clear();
                va.push(TAL_CUAL);
                va.extend_from_slice(bytes);
            }
        }
        // Entero en otro sitio y luego en el suyo: a medias no lo ve nadie.
        let carpeta = ruta.parent().unwrap_or(&self.sitio);
        fs::create_dir_all(carpeta)?;
        let aparte = carpeta.join(format!("nuevo-{}-{}", std::process::id(), OTRO.fetch_add(1, Ordering::Relaxed)));
        fs::write(&aparte, va)?;
        match fs::rename(&aparte, &ruta) {
            Ok(()) => Ok(huella),
            Err(error) => {
                fs::remove_file(&aparte).ok();
                if ruta.is_file() { Ok(huella) } else { Err(error) }
            }
        }
    }

    /// Lo que se guardó, comprobado: nunca se le devuelve a la persona un archivo que no sea el suyo.
    pub fn saca(&self, cual: &str) -> io::Result<Vec<u8>> {
        let bruto = fs::read(self.de_esa(cual)?)?;
        let (como, resto) = bruto.split_first().ok_or_else(|| roto(t!("Está vacío")))?;
        let bytes = match *como {
            TAL_CUAL => resto.to_vec(),
            APRETADO => {
                let mut fuera = vec![];
                DeflateDecoder::new(resto).read_to_end(&mut fuera)?;
                fuera
            }
            CIFRADO => cifrado::saca(resto).ok_or_else(|| roto(t!("Windows no ha podido descifrarlo")))?,
            _ => return Err(roto(t!("No se entiende"))),
        };
        if huella(&bytes) == cual { Ok(bytes) } else { Err(roto(t!("Lo guardado no es lo que era"))) }
    }

    /// Quita lo que ya no nombra nadie. Devuelve cuánto ocupa lo que queda.
    pub fn limpia(&self, hacen_falta: &HashSet<String>) -> u64 {
        let mut queda = 0;
        for carpeta in fs::read_dir(self.cosas()).into_iter().flatten().flatten() {
            let delante = carpeta.file_name().to_string_lossy().into_owned();
            for una in fs::read_dir(carpeta.path()).into_iter().flatten().flatten() {
                let huella = format!("{delante}{}", una.file_name().to_string_lossy());
                if hacen_falta.contains(&huella) {
                    queda += una.metadata().map_or(0, |datos| datos.len());
                } else {
                    fs::remove_file(una.path()).ok();
                }
            }
        }
        queda
    }
}

pub fn todos(datos: &Path) -> PathBuf {
    datos.join("puntos")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::Carpeta;

    #[test]
    fn lo_guardado_vuelve_igual_y_una_sola_vez() {
        let casa = Carpeta::nueva("almacen");
        let este = Almacen::de(&casa, Path::new(r"C:\Obra\"));
        assert_eq!(este, Almacen::de(&casa, Path::new("c:/obra")), "es la misma carpeta");
        let largo = "una línea que se repite\r\n".repeat(500);
        for dice in [&b""[..], b"\0\xff\xfe", largo.as_bytes()] {
            let huella = este.guarda(dice, false).unwrap();
            assert_eq!((este.guarda(dice, false).unwrap(), este.saca(&huella).unwrap()), (huella, dice.to_vec()));
        }
        let ocupa = fs::metadata(este.de_esa(&huella(largo.as_bytes())).unwrap()).unwrap().len();
        assert!(ocupa < 500, "{ocupa}");
        // Una huella no puede llevar a otro sitio.
        assert!(este.saca(r"..\..\..\windows\win.ini").is_err() && !este.esta(&"z".repeat(64)));
    }

    #[test]
    fn una_clave_va_cifrada() {
        let casa = Carpeta::nueva("almacen-claves");
        let este = Almacen::de(&casa, &casa);
        let huella = este.guarda(b"CLAVE=inventada-0000", true).unwrap();
        let en_el_disco = fs::read(este.de_esa(&huella).unwrap()).unwrap();
        assert!(!en_el_disco.windows(9).any(|trozo| trozo == b"inventada"));
        assert_eq!(este.saca(&huella).unwrap(), b"CLAVE=inventada-0000");
    }

    #[test]
    fn lo_roto_no_se_devuelve_y_lo_que_sobra_se_quita() {
        let casa = Carpeta::nueva("almacen-roto");
        let este = Almacen::de(&casa, &casa);
        let (una, otra) = (este.guarda(b"una", false).unwrap(), este.guarda(b"otra", false).unwrap());
        fs::write(este.de_esa(&una).unwrap(), b"0otra cosa").unwrap();
        assert!(este.saca(&una).is_err());
        let queda = este.limpia(&HashSet::from([otra.clone()]));
        assert!(queda > 0 && !este.esta(&una) && este.esta(&otra));
    }
}
