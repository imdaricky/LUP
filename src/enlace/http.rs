// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo justo de HTTP para servir la página y pasar a WebSocket. Todo lo que no se espera, letra a letra, se corta: aquí solo
//! tiene que entrar un navegador que pide unos pocos archivos.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Instant;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;

use super::cifrado::sha1;

/// Un navegador manda menos de 2 KB.
const CABECERA: usize = 8 * 1024;

#[derive(Debug, PartialEq)]
pub enum Pide {
    Archivo(String),
    /// Con lo que hay que contestarle para que sepa que se le ha entendido.
    Canal(String),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum No {
    Malo,
    /// La dirección no es la de Lup: una web que intenta colarse con un nombre suyo apuntando aquí.
    DeOtroSitio,
    SoloSeLee,
    NoEsta,
    Ocupado,
}

impl No {
    fn linea(self) -> &'static str {
        match self {
            No::Malo => "400 Bad Request",
            No::DeOtroSitio => "403 Forbidden",
            No::SoloSeLee => "405 Method Not Allowed",
            No::NoEsta => "404 Not Found",
            No::Ocupado => "503 Service Unavailable",
        }
    }
}

/// Espera la cabecera hasta `hasta`, aunque vaya llegando letra a letra.
pub fn escucha(toma: &mut TcpStream, hasta: Instant) -> io::Result<Vec<u8>> {
    let mut todo = Vec::new();
    let mut trozo = [0; 1024];
    loop {
        let queda = hasta.saturating_duration_since(Instant::now());
        if queda.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        toma.set_read_timeout(Some(queda))?;
        let n = toma.read(&mut trozo)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        todo.extend_from_slice(&trozo[..n]);
        if todo.windows(4).any(|w| w == b"\r\n\r\n") {
            return Ok(todo);
        }
        if todo.len() > CABECERA {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
}

/// `sitio` es la dirección exacta en la que escucha Lup, con su puerto.
pub fn entiende(cabecera: &[u8], sitio: &str) -> Result<Pide, No> {
    let texto = std::str::from_utf8(cabecera).map_err(|_| No::Malo)?;
    // Lo que venga detrás de la cabecera sobra: ni los archivos llevan cuerpo ni el canal empieza antes de tiempo.
    let texto = texto.strip_suffix("\r\n\r\n").filter(|t| t.len() <= CABECERA && !t.contains("\r\n\r\n")).ok_or(No::Malo)?;
    let mut lineas = texto.split("\r\n");
    let mut primera = lineas.next().unwrap_or_default().split(' ');
    let (Some(que), Some(ruta), Some("HTTP/1.1"), None) = (primera.next(), primera.next(), primera.next(), primera.next()) else {
        return Err(No::Malo);
    };
    let campos = lineas
        .map(|linea| linea.split_once(':').filter(|(nombre, _)| !nombre.is_empty() && !nombre.contains([' ', '\t'])))
        .map(|campo| campo.map(|(nombre, valor)| (nombre.to_ascii_lowercase(), valor.trim())))
        .collect::<Option<Vec<_>>>()
        .ok_or(No::Malo)?;
    // Repetido es una trampa conocida: cada uno lee el que le conviene.
    let uno = |nombre: &str| {
        let mut son = campos.iter().filter(|(n, _)| n == nombre);
        match (son.next(), son.next()) {
            (Some((_, valor)), None) => Ok(Some(*valor)),
            (None, _) => Ok(None),
            _ => Err(No::Malo),
        }
    };
    if uno("host")? != Some(sitio) {
        return Err(No::DeOtroSitio);
    }
    let origen = uno("origin")?;
    if origen.is_some_and(|origen| origen.strip_prefix("http://") != Some(sitio)) {
        return Err(No::DeOtroSitio);
    }
    if que != "GET" {
        return Err(No::SoloSeLee);
    }
    if uno("content-length")?.is_some_and(|n| n != "0") || uno("transfer-encoding")?.is_some() {
        return Err(No::Malo);
    }
    if ruta != "/canal" {
        return Ok(Pide::Archivo(ruta.into()));
    }
    let lleva = |nombre: &str, que: &str| {
        uno(nombre).map(|valor| valor.is_some_and(|valor| valor.split(',').any(|v| v.trim().eq_ignore_ascii_case(que))))
    };
    // Un navegador siempre dice de qué página sale un canal. Sin eso, no es la página de Lup.
    if origen.is_none() {
        return Err(No::DeOtroSitio);
    }
    if !lleva("upgrade", "websocket")? || !lleva("connection", "upgrade")? || uno("sec-websocket-version")? != Some("13") {
        return Err(No::Malo);
    }
    let llave = uno("sec-websocket-key")?.filter(|llave| BASE64_STANDARD.decode(llave).is_ok_and(|l| l.len() == 16)).ok_or(No::Malo)?;
    Ok(Pide::Canal(BASE64_STANDARD.encode(sha1(format!("{llave}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()))))
}

pub fn abre_canal(toma: &mut impl Write, llave: &str) -> io::Result<()> {
    let dice = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {llave}\r\n\r\n"
    );
    toma.write_all(dice.as_bytes())
}

pub fn manda_archivo(toma: &mut impl Write, sitio: &str, tipo: &str, datos: &[u8]) -> io::Result<()> {
    manda(toma, sitio, "200 OK", tipo, datos)
}

pub fn manda_un_no(toma: &mut impl Write, sitio: &str, no: No) -> io::Result<()> {
    manda(toma, sitio, no.linea(), "text/plain; charset=utf-8", no.linea().as_bytes())
}

fn manda(toma: &mut impl Write, sitio: &str, linea: &str, tipo: &str, datos: &[u8]) -> io::Result<()> {
    // La página solo puede usar lo suyo: nada de internet, ni de dentro de otra página, ni escrito en medio.
    let cabecera = format!(
        "HTTP/1.1 {linea}\r\n\
         Content-Type: {tipo}\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         Cache-Control: no-store\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; \
         connect-src ws://{sitio}; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
         X-Content-Type-Options: nosniff\r\n\
         X-Frame-Options: DENY\r\n\
         Referrer-Policy: no-referrer\r\n\
         Cross-Origin-Resource-Policy: same-origin\r\n\r\n",
        datos.len()
    );
    toma.write_all(&[cabecera.as_bytes(), datos].concat())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const SITIO: &str = "192.168.1.20:47620";

    fn pide(linea: &str, campos: &[&str]) -> Result<Pide, No> {
        entiende(format!("{linea}\r\n{}\r\n\r\n", campos.join("\r\n")).as_bytes(), SITIO)
    }

    const CANAL: [&str; 6] = [
        "Host: 192.168.1.20:47620",
        "Origin: http://192.168.1.20:47620",
        "Upgrade: websocket",
        "Connection: keep-alive, Upgrade",
        "Sec-WebSocket-Version: 13",
        "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==",
    ];

    #[test]
    fn la_pagina_se_pide_y_se_da() {
        assert_eq!(pide("GET / HTTP/1.1", &["Host: 192.168.1.20:47620"]), Ok(Pide::Archivo("/".into())));
        assert_eq!(pide("GET /canal HTTP/1.1", &CANAL), Ok(Pide::Canal("s3pPLMBiTxaQ9kYGzzhZRbK+xOo=".into())));
    }

    #[test]
    fn quien_llega_con_otro_nombre_no_pasa() {
        for sitio in ["malo.com", "malo.com:47620", "192.168.1.20", "192.168.1.20:80", "localhost:47620", ""] {
            assert_eq!(pide("GET / HTTP/1.1", &[&format!("Host: {sitio}")]), Err(No::DeOtroSitio), "{sitio}");
        }
        assert_eq!(pide("GET / HTTP/1.1", &["Accept: */*"]), Err(No::DeOtroSitio));
        assert_eq!(pide("GET / HTTP/1.1", &["Host: 192.168.1.20:47620", "Host: malo.com"]), Err(No::Malo));
    }

    #[test]
    fn el_canal_solo_se_abre_desde_la_pagina_de_lup() {
        for origen in ["https://malo.com", "http://192.168.1.20:47620.malo.com", "https://192.168.1.20:47620", "null", ""] {
            let mut campos = CANAL.to_vec();
            let dice = format!("Origin: {origen}");
            campos[1] = &dice;
            assert_eq!(pide("GET /canal HTTP/1.1", &campos), Err(No::DeOtroSitio), "{origen}");
        }
        let sin: Vec<_> = CANAL.into_iter().filter(|c| !c.starts_with("Origin")).collect();
        assert_eq!(pide("GET /canal HTTP/1.1", &sin), Err(No::DeOtroSitio));
        for falta in ["Upgrade", "Connection", "Sec-WebSocket-Version", "Sec-WebSocket-Key"] {
            let sin: Vec<_> = CANAL.into_iter().filter(|c| !c.starts_with(falta)).collect();
            assert_eq!(pide("GET /canal HTTP/1.1", &sin), Err(No::Malo), "{falta}");
        }
    }

    #[test]
    fn solo_se_lee() {
        let host = "Host: 192.168.1.20:47620";
        assert_eq!(pide("POST / HTTP/1.1", &[host]), Err(No::SoloSeLee));
        assert_eq!(pide("OPTIONS /canal HTTP/1.1", &[host]), Err(No::SoloSeLee));
        assert_eq!(pide("GET / HTTP/1.1", &[host, "Content-Length: 5"]), Err(No::Malo));
        assert_eq!(pide("GET / HTTP/1.1", &[host, "Transfer-Encoding: chunked"]), Err(No::Malo));
    }

    #[test]
    fn lo_mal_escrito_no_rompe_nada() {
        for malo in [
            &b""[..],
            b"\r\n\r\n",
            b"GET\r\n\r\n",
            b"GET / HTTP/1.0\r\nHost: 192.168.1.20:47620\r\n\r\n",
            b"GET / HTTP/1.1\r\nHost : 192.168.1.20:47620\r\n\r\n",
            b"GET / HTTP/1.1\r\nHost: 192.168.1.20:47620\r\n\r\nGET /otra HTTP/1.1\r\n\r\n",
            b"GET / HTTP/1.1\r\nsin dos puntos\r\n\r\n",
            b"\xff\xfe\r\n\r\n",
        ] {
            assert!(entiende(malo, SITIO).is_err(), "{malo:?}");
        }
    }

    #[test]
    fn la_pagina_solo_puede_usar_lo_suyo() {
        let mut sale = Vec::new();
        manda_archivo(&mut sale, SITIO, "text/html", b"hola").unwrap();
        let sale = String::from_utf8(sale).unwrap();
        assert!(sale.contains("default-src 'none'") && sale.contains("connect-src ws://192.168.1.20:47620;"), "{sale}");
        assert!(sale.contains("frame-ancestors 'none'") && sale.contains("no-store") && sale.contains("nosniff"));
        assert!(sale.ends_with("\r\n\r\nhola"));
    }
}
