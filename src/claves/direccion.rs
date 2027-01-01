// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una dirección a la que se puede mandar una clave: entera, sin trampas y cifrada, salvo que no salga de casa.

use crate::idioma::t;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direccion {
    pub cifrada: bool,
    pub servidor: String,
    pub puerto: u16,
    /// Empieza por «/» y no acaba en ella, salvo que sea solo eso.
    pub ruta: String,
}

/// Por qué no vale una dirección escrita a mano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoVale {
    NoEsDireccion,
    /// Sale a internet sin cifrar: cualquiera por el camino leería la clave.
    SinCifrar,
}

impl NoVale {
    pub fn dicho(self) -> &'static str {
        match self {
            Self::NoEsDireccion => t!("Eso no es una dirección. Es la que da su página, como https://api.ejemplo.com/v1."),
            Self::SinCifrar => t!("Esa dirección va sin cifrar (http) y tu clave viajaría a la vista. Usa la que empieza por https://."),
        }
    }
}

impl Direccion {
    /// Como la escribe una persona, que casi nunca pone lo de delante: cifrada, salvo que sea de casa.
    pub fn a_mano(escrita: &str) -> Result<Self, NoVale> {
        let escrita = escrita.trim();
        if escrita.is_empty() || escrita.contains("://") {
            return Self::de(escrita);
        }
        let en_casa = Self::de(&format!("http://{escrita}"));
        en_casa.or_else(|_| Self::de(&format!("https://{escrita}")))
    }

    pub fn de(escrita: &str) -> Result<Self, NoVale> {
        let escrita = escrita.trim();
        let (cifrada, resto) = match (escrita.strip_prefix("https://"), escrita.strip_prefix("http://")) {
            (Some(resto), _) => (true, resto),
            (_, Some(resto)) => (false, resto),
            _ => return Err(NoVale::NoEsDireccion),
        };
        let (sitio, ruta) = resto.split_at(resto.find(['/', '?', '#']).unwrap_or(resto.len()));
        // Una arroba esconde a quién se llama de verdad: «https://api.openai.com@otro.sitio».
        let raro = |letra: char| letra.is_whitespace() || letra.is_control() || matches!(letra, '@' | '\\' | '"' | '<' | '>');
        if sitio.is_empty() || escrita.contains(raro) || ruta.contains('#') {
            return Err(NoVale::NoEsDireccion);
        }
        let de_serie = if cifrada { 443 } else { 80 };
        // Las de seis van entre corchetes, y llevan dos puntos dentro.
        let (servidor, puerto) = match sitio.rsplit_once(':').filter(|(servidor, _)| !servidor.starts_with('[') || servidor.ends_with(']')) {
            Some((servidor, puerto)) => (servidor, puerto.parse().map_err(|_| NoVale::NoEsDireccion)?),
            None => (sitio, de_serie),
        };
        let limpia = ruta.trim_end_matches('/');
        let ruta = if limpia.starts_with('/') { limpia.to_string() } else { format!("/{limpia}") };
        let esta = Self { cifrada, servidor: servidor.to_ascii_lowercase(), puerto, ruta };
        if esta.servidor.is_empty() {
            return Err(NoVale::NoEsDireccion);
        }
        if cifrada || esta.es_de_casa() { Ok(esta) } else { Err(NoVale::SinCifrar) }
    }

    /// En este ordenador o en la red de casa: lo que se le mande no sale a internet.
    pub fn es_de_casa(&self) -> bool {
        let servidor = self.servidor.trim_matches(['[', ']']);
        if servidor == "localhost" || servidor.ends_with(".local") || servidor.ends_with(".localhost") {
            return true;
        }
        match servidor.parse() {
            Ok(std::net::IpAddr::V4(numero)) => numero.is_loopback() || numero.is_private(),
            Ok(std::net::IpAddr::V6(numero)) => numero.is_loopback() || numero.is_unique_local(),
            Err(_) => false,
        }
    }

    /// Lo que cuelga de ella.
    pub fn con(&self, sigue: &str) -> Self {
        Self { ruta: format!("{}{sigue}", self.ruta.trim_end_matches('/')), ..self.clone() }
    }

    /// Entera, como se escribe.
    pub fn entera(&self) -> String {
        let (como, de_serie) = if self.cifrada { ("https", 443) } else { ("http", 80) };
        let puerto = if self.puerto == de_serie { String::new() } else { format!(":{}", self.puerto) };
        let ruta = if self.ruta == "/" { "" } else { &self.ruta };
        format!("{como}://{}{puerto}{ruta}", self.servidor)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Direccion, NoVale};

    #[test]
    fn se_parte_en_lo_que_hace_falta_para_llamar() {
        let una = Direccion::de(" https://API.ejemplo.com/v1/ ").unwrap();
        assert_eq!((una.cifrada, una.servidor.as_str(), una.puerto, una.ruta.as_str()), (true, "api.ejemplo.com", 443, "/v1"));
        assert_eq!(una.con("/models").entera(), "https://api.ejemplo.com/v1/models");
        assert_eq!(Direccion::de("https://api.ejemplo.com").unwrap().con("/models").ruta, "/models");
        let local = Direccion::de("http://127.0.0.1:11434/v1").unwrap();
        assert_eq!((local.puerto, local.entera().as_str()), (11434, "http://127.0.0.1:11434/v1"));
        assert_eq!(Direccion::de("http://[::1]:8080/v1").unwrap().puerto, 8080);
    }

    #[test]
    fn sin_cifrar_solo_dentro_de_casa() {
        for de_casa in ["http://localhost:1234/v1", "http://192.168.1.20:8000", "http://10.0.0.2/v1", "http://servidor.local/v1"] {
            assert!(Direccion::de(de_casa).is_ok(), "{de_casa}");
        }
        for de_fuera in ["http://api.ejemplo.com/v1", "http://8.8.8.8/v1", "http://localhost.ejemplo.com"] {
            assert_eq!(Direccion::de(de_fuera), Err(NoVale::SinCifrar), "{de_fuera}");
        }
    }

    #[test]
    fn a_mano_no_hace_falta_poner_lo_de_delante() {
        let entera = |escrita| Direccion::a_mano(escrita).map(|una| una.entera());
        assert_eq!(entera(" 192.168.1.20:8000/v1").unwrap(), "http://192.168.1.20:8000/v1");
        assert_eq!(entera("api.ejemplo.com/v1").unwrap(), "https://api.ejemplo.com/v1");
        assert_eq!(entera("http://api.ejemplo.com/v1"), Err(NoVale::SinCifrar), "si se pide sin cifrar, se dice");
        assert_eq!(entera(""), Err(NoVale::NoEsDireccion));
    }

    #[test]
    fn no_se_deja_enganar() {
        for mala in ["", "api.ejemplo.com/v1", "ftp://ejemplo.com", "https://", "https://api.openai.com@otro.sitio/v1", "https://a b.com", "https://a.com:puerto/v1", "https://a.com/v1#x"] {
            assert_eq!(Direccion::de(mala), Err(NoVale::NoEsDireccion), "{mala:?}");
        }
    }
}
