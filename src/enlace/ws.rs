// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las tramas de WebSocket (RFC 6455), lo justo: mensajes enteros en los dos sentidos, con su tope antes de guardar nada.

use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
use crate::idioma::t;

/// Lo más largo que puede mandar un móvil. Un mensaje a una IA cabe de sobra.
pub const TOPE: usize = 128 * 1024;
/// Una vez que empieza a llegar un mensaje, tiene que acabar en esto.
const UN_MENSAJE: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq)]
pub enum Llega {
    Letras(Vec<u8>),
    Datos(Vec<u8>),
    /// Se va, sin más.
    Adios,
}

fn malo(que: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, que)
}

/// Lee con una hora tope, vaya como vaya llegando.
pub struct ConHora<'a> {
    pub toma: &'a TcpStream,
    pub hasta: Instant,
}

impl Read for ConHora<'_> {
    fn read(&mut self, donde: &mut [u8]) -> io::Result<usize> {
        let queda = self.hasta.saturating_duration_since(Instant::now());
        if queda.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        self.toma.set_read_timeout(Some(queda))?;
        self.toma.read(donde)
    }
}

/// Espera un mensaje entero: a que empiece, hasta `espera`; y a que acabe, lo que dura un mensaje.
pub fn escucha(toma: &TcpStream, espera: Duration) -> io::Result<Llega> {
    let mut lector = ConHora { toma, hasta: Instant::now() + espera };
    let mut primera = [0; 1];
    lector.read_exact(&mut primera)?;
    lector.hasta = Instant::now() + UN_MENSAJE;
    lee(primera[0], &mut lector)
}

fn lee(primera: u8, de: &mut impl Read) -> io::Result<Llega> {
    let mut empieza = primera;
    let mut junto: Option<(u8, Vec<u8>)> = None;
    loop {
        let (acaba, clase) = (empieza & 0x80 != 0, empieza & 0x0f);
        if empieza & 0x70 != 0 {
            return Err(malo("trama rara"));
        }
        let mut b = [0; 1];
        de.read_exact(&mut b)?;
        // Todo lo que manda un navegador va enmascarado. Lo que no, no es un navegador.
        if b[0] & 0x80 == 0 {
            return Err(malo("sin máscara"));
        }
        let largo = match b[0] & 0x7f {
            126 => {
                let mut l = [0; 2];
                de.read_exact(&mut l)?;
                u64::from(u16::from_be_bytes(l))
            }
            127 => {
                let mut l = [0; 8];
                de.read_exact(&mut l)?;
                u64::from_be_bytes(l)
            }
            corto => u64::from(corto),
        };
        let ya = junto.as_ref().map_or(0, |(_, datos)| datos.len());
        let control = clase >= 8;
        // Antes de reservar sitio: el largo lo dice el otro lado.
        let largo = usize::try_from(largo).ok().filter(|l| l.saturating_add(ya) <= TOPE && (!control || *l <= 125 && acaba));
        let largo = largo.ok_or_else(|| malo(t!("demasiado largo")))?;
        let mut mascara = [0; 4];
        de.read_exact(&mut mascara)?;
        let mut datos = vec![0; largo];
        de.read_exact(&mut datos)?;
        datos.iter_mut().enumerate().for_each(|(i, b)| *b ^= mascara[i % 4]);
        match (clase, &mut junto) {
            (8, _) => return Ok(Llega::Adios),
            // Los navegadores no preguntan «¿sigues ahí?» así, y contestar mezclaría dos manos escribiendo.
            (9 | 10, _) => {}
            (1 | 2, None) => junto = Some((clase, datos)),
            (0, Some((_, todo))) => todo.extend_from_slice(&datos),
            _ => return Err(malo("trama fuera de sitio")),
        }
        if acaba && !control {
            return Ok(match junto {
                Some((1, datos)) => Llega::Letras(datos),
                Some((_, datos)) => Llega::Datos(datos),
                None => return Err(malo("trama fuera de sitio")),
            });
        }
        let mut otra = [0; 1];
        de.read_exact(&mut otra)?;
        empieza = otra[0];
    }
}

fn trama(clase: u8, datos: &[u8]) -> Vec<u8> {
    let mut sale = Vec::with_capacity(datos.len() + 10);
    sale.push(0x80 | clase);
    match datos.len() {
        n @ 0..126 => sale.push(n as u8),
        n @ 126..=0xffff => {
            sale.push(126);
            sale.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            sale.push(127);
            sale.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    sale.extend_from_slice(datos);
    sale
}

pub fn manda_letras(a: &mut impl Write, texto: &str) -> io::Result<()> {
    a.write_all(&trama(1, texto.as_bytes()))
}

pub fn manda_datos(a: &mut impl Write, datos: &[u8]) -> io::Result<()> {
    a.write_all(&trama(2, datos))
}

pub fn dice_adios(a: &mut impl Write) -> io::Result<()> {
    a.write_all(&trama(8, &1000u16.to_be_bytes()))
}

/// Lo que haría el navegador, para las pruebas.
#[cfg(test)]
pub mod de_mentira {
    use super::*;

    pub fn enmascarada(empieza: u8, datos: &[u8]) -> Vec<u8> {
        let mut va = trama(0, datos);
        va[0] = empieza;
        va[1] |= 0x80;
        let cabeza = va.len() - datos.len();
        let mascara = [7, 11, 13, 17];
        va[cabeza..].iter_mut().enumerate().for_each(|(i, b)| *b ^= mascara[i % 4]);
        va.splice(cabeza..cabeza, mascara);
        va
    }

    /// Una trama de Lup, sin máscara.
    pub fn oye(de: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
        let mut dos = [0; 2];
        de.read_exact(&mut dos)?;
        assert_eq!(dos[1] & 0x80, 0, "Lup no enmascara");
        let largo = match dos[1] {
            126 => {
                let mut l = [0; 2];
                de.read_exact(&mut l)?;
                usize::from(u16::from_be_bytes(l))
            }
            127 => {
                let mut l = [0; 8];
                de.read_exact(&mut l)?;
                u64::from_be_bytes(l) as usize
            }
            n => usize::from(n),
        };
        let mut datos = vec![0; largo];
        de.read_exact(&mut datos)?;
        Ok((dos[0] & 0x0f, datos))
    }
}

#[cfg(test)]
mod pruebas {
    use super::de_mentira::{enmascarada, oye};
    use super::*;

    fn llega(bytes: &[u8]) -> io::Result<Llega> {
        lee(bytes[0], &mut &bytes[1..])
    }

    #[test]
    fn un_mensaje_va_y_vuelve_mida_lo_que_mida() {
        for largo in [0, 1, 125, 126, 127, 65_535, 65_536, TOPE] {
            let datos = vec![b'a'; largo];
            assert_eq!(llega(&enmascarada(0x82, &datos)).unwrap(), Llega::Datos(datos.clone()), "{largo}");
            assert_eq!(oye(&mut &trama(2, &datos)[..]).unwrap(), (2, datos), "{largo}");
        }
    }

    #[test]
    fn a_trozos_tambien_se_entiende_con_algo_en_medio() {
        let va = [enmascarada(0x02, b"ho"), enmascarada(0x89, b"?"), enmascarada(0x00, b"l"), enmascarada(0x80, b"a")].concat();
        assert_eq!(llega(&va).unwrap(), Llega::Datos(b"hola".to_vec()));
        assert_eq!(llega(&enmascarada(0x88, &[])).unwrap(), Llega::Adios);
    }

    #[test]
    fn lo_enorme_se_corta_antes_de_guardarlo() {
        assert!(llega(&enmascarada(0x82, &vec![0; TOPE + 1])).is_err());
        // Dice que mide 16 millones de teras y no manda nada.
        assert!(llega(&[&[0x82, 0xff][..], &[0xff; 8]].concat()).is_err());
        // A trocitos.
        let trozo = vec![0; TOPE / 2 + 1];
        assert!(llega(&[enmascarada(0x02, &trozo), enmascarada(0x80, &trozo)].concat()).is_err());
    }

    #[test]
    fn lo_que_no_manda_un_navegador_se_corta() {
        assert!(llega(&trama(2, b"sin mascara")).is_err());
        assert!(llega(&enmascarada(0xc2, b"comprimido")).is_err());
        assert!(llega(&enmascarada(0x80, b"sin empezar")).is_err());
        assert!(llega(&enmascarada(0x83, b"de otra clase")).is_err());
        assert!(llega(&[enmascarada(0x02, b"uno"), enmascarada(0x82, b"dos")].concat()).is_err());
        assert!(llega(&enmascarada(0x89, &[0; 126])).is_err());
        assert!(llega(&enmascarada(0x82, b"cortado")[..8]).is_err());
    }
}
