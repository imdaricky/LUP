// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La puerta por la que pasa toda IA antes de abrirse, también las que se abren sin que nadie mire. Está aparte de la
//! ventana porque a quien la abre desde otro hilo no le llega lo que hay en ella.

use std::sync::Mutex;

use super::sitio::{Bases, Explica, Sitio};
use crate::idioma::t;
use crate::piezas::ahora;

/// Qué clase de IA quiere pasar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pide {
    /// Una que puede leer, escribir y ejecutar.
    Manos,
    /// Una que solo habla.
    Explica,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Puerta {
    /// Solo la vigila Mr. Lup.
    pub vigila: bool,
    pub sitio: Option<Sitio>,
    pub bases: Bases,
    /// Hasta cuándo se está sin red, en segundos desde 1970.
    pub sin_red: u64,
}

static PUERTA: Mutex<Puerta> =
    Mutex::new(Puerta { vigila: false, sitio: None, bases: Bases { explica: false, con_manos: false }, sin_red: 0 });

pub fn pon(puerta: Puerta) {
    *PUERTA.lock().unwrap() = puerta;
}

/// Por qué no pasa, si no pasa.
pub fn cierra(pide: Pide) -> Option<String> {
    PUERTA.lock().unwrap().cierra(pide, ahora())
}

impl Puerta {
    pub fn cierra(&self, pide: Pide, ahora: u64) -> Option<String> {
        if !self.vigila {
            return None;
        }
        if ahora < self.sin_red {
            let quedan = (self.sin_red - ahora).div_ceil(60);
            return Some(t!("Estás sin red: la IA está apagada {quedan} min más. Se puede acabar antes, arriba."));
        }
        let Some(sitio) = self.sitio else {
            return Some(t!("Antes de empezar, di arriba en qué sitio estás: de eso depende lo que puede hacer la IA.").into());
        };
        let deja = sitio.deja(self.bases);
        match (pide, deja.explica) {
            (_, Explica::Nada) if sitio == Sitio::Ctf => {
                Some(t!("Mira las bases de este CTF y marca arriba si dejan usar una IA. Hasta entonces está apagada.").into())
            }
            (_, Explica::Nada) => Some(t!("Estás en un examen: aquí no contesta ninguna IA.").into()),
            (Pide::Manos, _) if !deja.con_manos => Some(t!(
                "En {} la IA no puede tocar nada. Este chat es de los que tocan: para preguntar, abre uno de «Solo explica».",
                sitio.nombre()
            )),
            _ => None,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn en(sitio: Option<Sitio>) -> Puerta {
        Puerta { vigila: true, sitio, ..Puerta::default() }
    }

    #[test]
    fn en_un_examen_no_pasa_nadie() {
        for pide in [Pide::Manos, Pide::Explica] {
            assert!(en(Some(Sitio::Examen)).cierra(pide, 0).is_some_and(|porque| porque.contains("examen")));
            // Hasta que no se dice dónde se está, tampoco.
            assert!(en(None).cierra(pide, 0).is_some());
            assert!(en(Some(Sitio::Ctf)).cierra(pide, 0).is_some_and(|porque| porque.contains("bases")));
        }
    }

    #[test]
    fn donde_solo_explica_la_que_toca_no_pasa() {
        for sitio in [Sitio::TryHackMe, Sitio::HackTheBox] {
            assert!(en(Some(sitio)).cierra(Pide::Manos, 0).is_some_and(|porque| porque.contains(sitio.nombre())));
            assert_eq!(en(Some(sitio)).cierra(Pide::Explica, 0), None);
        }
        assert_eq!(en(Some(Sitio::Mia)).cierra(Pide::Manos, 0), None);
    }

    #[test]
    fn sin_red_se_apaga_en_todas_partes_y_vuelve_sola() {
        let puerta = Puerta { sin_red: 1_200, ..en(Some(Sitio::Mia)) };
        assert!(puerta.cierra(Pide::Explica, 0).is_some_and(|porque| porque.contains("20 min")));
        assert!(puerta.cierra(Pide::Manos, 1_199).is_some_and(|porque| porque.contains("1 min")));
        assert_eq!(puerta.cierra(Pide::Explica, 1_200), None);
    }

    #[test]
    fn en_lup_no_hay_puerta() {
        assert_eq!(Puerta::default().cierra(Pide::Manos, 0), None);
    }
}
