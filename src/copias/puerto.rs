// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un puerto para cada copia: si dos IA prueban su web a la vez, cada una la abre en el suyo y no se pisan.
//!
//! Se elige una vez y se queda apuntado con la copia, para que sea siempre el mismo. La IA y el terminal de la copia lo
//! encuentran en `LUP_PORT` y en `PORT`, que es donde lo buscan casi todos los programas de hacer webs.

use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
use std::path::Path;

use gpui_kit::App;

use super::{Copia, Copias};
use crate::idioma::t;
use crate::tu_sistema::json::{self, Nodo};

/// Donde el proyecto dice cómo se pone en marcha.
const COMO_SE_LANZA: &str = ".claude/launch.json";
/// Si el proyecto no dice nada, desde aquí: lejos de los que usa casi todo por su cuenta.
const DESDE: u16 = 4101;
/// Los que se miran antes de darse por vencido.
const SE_PRUEBAN: u16 = 400;

/// Lo que dice el proyecto del suyo.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Suyo {
    NoDice,
    /// Lo normal es ese, y vale otro.
    ValeOtro(u16),
    /// Solo funciona en ese.
    SoloEse(u16),
}

impl Suyo {
    fn de(proyecto: &Path) -> Self {
        let ruta = proyecto.join(COMO_SE_LANZA);
        if !ruta.metadata().is_ok_and(|datos| datos.is_file() && datos.len() < 1 << 20) {
            return Self::NoDice;
        }
        std::fs::read_to_string(ruta).map_or(Self::NoDice, |texto| Self::leido(&texto))
    }

    fn leido(texto: &str) -> Self {
        let Ok(todo) = json::lee(texto) else { return Self::NoDice };
        let maneras = todo.en(&["configurations"]).map(Nodo::lista).unwrap_or_default();
        let puerto = |una: &Nodo| match &una.en(&["port"])?.que {
            json::Que::Suelto(numero) => numero.parse::<u16>().ok().filter(|numero| *numero >= 1024),
            _ => None,
        };
        let dicho = maneras.iter().find_map(|una| Some((puerto(una)?, una.en(&["autoPort"]).is_some_and(|si| si.es("false")))));
        match dicho {
            None => Self::NoDice,
            Some((puerto, true)) => Self::SoloEse(puerto),
            Some((puerto, false)) => Self::ValeOtro(puerto),
        }
    }
}

/// El que le toca a una copia, sin contar los `cogidos` por otras.
fn elige(suyo: Suyo, cogidos: &[u16], libre: impl Fn(u16) -> bool) -> Option<u16> {
    let desde = match suyo {
        Suyo::SoloEse(puerto) => return Some(puerto),
        // El suyo es para la carpeta de verdad.
        Suyo::ValeOtro(puerto) => puerto.saturating_add(1),
        Suyo::NoDice => DESDE,
    };
    let prueba = |desde: u16| (desde..=desde.saturating_add(SE_PRUEBAN)).find(|uno| !cogidos.contains(uno) && libre(*uno));
    prueba(desde).or_else(|| prueba(DESDE))
}

/// Si ahora mismo no lo usa nadie. Algunos programas escuchan solo por una de las dos maneras.
fn esta_libre(puerto: u16) -> bool {
    let por_la_nueva = TcpListener::bind((Ipv6Addr::LOCALHOST, puerto));
    // Un ordenador sin la manera nueva no tiene por qué quedarse sin puertos.
    let cogido = por_la_nueva.is_err_and(|error| matches!(error.kind(), std::io::ErrorKind::AddrInUse | std::io::ErrorKind::PermissionDenied));
    !cogido && TcpListener::bind((Ipv4Addr::LOCALHOST, puerto)).is_ok() && TcpListener::bind((Ipv4Addr::UNSPECIFIED, puerto)).is_ok()
}

/// Les pone uno a las que no lo tengan.
pub(super) fn reparte(nuevas: &mut [Copia], las_demas: &[Copia]) {
    let mut cogidos: Vec<u16> = las_demas.iter().filter_map(|copia| copia.puerto).collect();
    for copia in nuevas.iter_mut().filter(|copia| copia.puerto.is_none()) {
        copia.puerto = elige(Suyo::de(&copia.proyecto), &cogidos, esta_libre);
        cogidos.extend(copia.puerto);
    }
}

/// El de la copia en la que está esa carpeta. A las de antes de que los hubiera se les pone ahora.
pub fn de(carpeta: &Path, cx: &mut App) -> Option<u16> {
    let copia = Copias::de(carpeta, cx)?;
    if copia.puerto.is_some() {
        return copia.puerto;
    }
    let mut una = [copia.clone()];
    reparte(&mut una, Copias::todas(cx));
    let [Copia { raiz, puerto, .. }] = una;
    Copias::cambia(cx, |copia| {
        if copia.raiz == raiz {
            copia.puerto = puerto;
        }
    })
    .ok()?;
    puerto
}

/// Cómo se llaman las variables en las que va.
pub fn entorno(puerto: Option<u16>) -> impl Iterator<Item = (String, String)> {
    puerto.into_iter().flat_map(|puerto| ["LUP_PORT", "PORT"].map(|nombre| (nombre.to_string(), puerto.to_string())))
}

impl Copia {
    /// «, puerto 4101», para poner detrás de dónde trabaja.
    pub fn con_su_puerto(&self) -> String {
        self.puerto.map(|puerto| t!(", puerto {puerto}")).unwrap_or_default()
    }
}

#[cfg(test)]
mod pruebas {
    use std::net::TcpListener;

    use super::{DESDE, Suyo, elige, entorno, esta_libre, reparte};
    use crate::copias::Copia;
    use crate::copias::pruebas::de_mentira;
    use crate::repo::pruebas::{Carpeta, pon};

    #[test]
    fn se_hace_caso_a_lo_que_diga_el_proyecto() {
        assert_eq!(Suyo::leido("{}"), Suyo::NoDice);
        assert_eq!(Suyo::leido("{a medias"), Suyo::NoDice);
        let dice = |resto: &str| Suyo::leido(&format!(r#"{{"configurations":[{{"name":"sin"}},{{"name":"web",{resto}}}]}}"#));
        assert_eq!(dice(r#""port":3000"#), Suyo::ValeOtro(3000));
        assert_eq!(dice(r#""port":3000,"autoPort":true"#), Suyo::ValeOtro(3000));
        assert_eq!(dice(r#""port":3000,"autoPort":false"#), Suyo::SoloEse(3000));
        // Ni los de Windows ni lo que no es un puerto.
        for raro in [r#""port":80"#, r#""port":99999"#, r#""port":"3000""#] {
            assert_eq!(dice(raro), Suyo::NoDice, "{raro}");
        }
    }

    #[test]
    fn cada_una_el_suyo_y_libre() {
        let todos = |_| true;
        assert_eq!(elige(Suyo::NoDice, &[], todos), Some(DESDE));
        assert_eq!(elige(Suyo::NoDice, &[DESDE], |uno| uno != DESDE + 1), Some(DESDE + 2));
        assert_eq!(elige(Suyo::ValeOtro(3000), &[3001], todos), Some(3002));
        assert_eq!(elige(Suyo::SoloEse(3000), &[3000], |_| false), Some(3000));
        assert_eq!(elige(Suyo::ValeOtro(u16::MAX), &[u16::MAX], todos), Some(DESDE));
        assert_eq!(elige(Suyo::NoDice, &[], |_| false), None);
    }

    #[test]
    fn uno_que_ya_usa_alguien_no_vale() {
        for sitio in ["127.0.0.1:0", "0.0.0.0:0"] {
            let oye = TcpListener::bind(sitio).unwrap();
            let puerto = oye.local_addr().unwrap().port();
            assert!(!esta_libre(puerto), "{sitio}");
            drop(oye);
            assert!(esta_libre(puerto), "{sitio}");
        }
    }

    #[test]
    fn se_reparten_sin_repetir_y_el_que_ya_lo_tiene_se_lo_queda() {
        let proyecto = Carpeta::nueva("puerto-reparte");
        pon(&proyecto, ".claude/launch.json", r#"{"configurations":[{"name":"web","port":47100}]}"#);
        let una = |de: &str| Copia { proyecto: proyecto.to_path_buf(), ..de_mentira(de, 1) };
        let antes = [Copia { puerto: Some(47101), ..una("Claude") }];
        let mut nuevas = [una("Codex"), Copia { puerto: Some(5000), ..una("Pi") }, una("Grok")];
        reparte(&mut nuevas, &antes);
        let puertos = nuevas.map(|copia| copia.puerto.unwrap());
        assert_eq!(puertos[1], 5000);
        assert!(puertos[0] > 47101 && puertos[2] > puertos[0] && puertos[2] < 47600, "{puertos:?}");
    }

    #[test]
    fn va_en_las_dos_variables() {
        let va: Vec<_> = entorno(Some(4101)).collect();
        assert_eq!(va, [("LUP_PORT".into(), "4101".into()), ("PORT".into(), "4101".into())]);
        assert_eq!(entorno(None).count(), 0);
    }
}
