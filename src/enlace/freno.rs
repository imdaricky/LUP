// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Quien falla mucho, espera cada vez más. Un secreto de 256 bits no se adivina probando: esto es para que nadie tenga
//! entretenido a Lup.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// Los que se perdonan seguidos: un código que caduca justo al enfocarlo, una página vieja.
const PERDONA: u32 = 5;
const LO_MENOS: Duration = Duration::from_secs(60);
const LO_MAS: Duration = Duration::from_secs(60 * 60);
/// Pasado esto sin fallar, borrón y cuenta nueva.
const SE_OLVIDA: Duration = Duration::from_secs(2 * 60 * 60);
const CABEN: usize = 256;

#[derive(Default)]
pub struct Freno(HashMap<IpAddr, Va>);

struct Va {
    fallos: u32,
    ultimo: Instant,
    hasta: Instant,
}

impl Freno {
    /// Lo que tiene que esperar todavía.
    pub fn espera(&self, quien: IpAddr, ahora: Instant) -> Option<Duration> {
        self.0.get(&quien).map(|va| va.hasta.saturating_duration_since(ahora)).filter(|queda| !queda.is_zero())
    }

    pub fn falla(&mut self, quien: IpAddr, ahora: Instant) {
        self.0.retain(|_, va| ahora.saturating_duration_since(va.ultimo) < SE_OLVIDA);
        if self.0.len() >= CABEN && !self.0.contains_key(&quien) {
            // Fuera el que lleva más tiempo sin dar guerra.
            let viejo = self.0.iter().min_by_key(|(_, va)| va.ultimo).map(|(quien, _)| *quien);
            viejo.and_then(|viejo| self.0.remove(&viejo));
        }
        let va = self.0.entry(quien).or_insert(Va { fallos: 0, ultimo: ahora, hasta: ahora });
        va.fallos += 1;
        va.ultimo = ahora;
        if let Some(de_mas) = va.fallos.checked_sub(PERDONA) {
            va.hasta = ahora + LO_MENOS.saturating_mul(1 << de_mas.min(6)).min(LO_MAS);
        }
    }

    pub fn entra(&mut self, quien: IpAddr) {
        self.0.remove(&quien);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MALO: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 66));
    const OTRO: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 7));

    #[test]
    fn a_la_quinta_espera_un_minuto_y_luego_el_doble() {
        let (mut freno, ahora) = (Freno::default(), Instant::now());
        (0..4).for_each(|_| freno.falla(MALO, ahora));
        assert_eq!(freno.espera(MALO, ahora), None);
        freno.falla(MALO, ahora);
        assert_eq!(freno.espera(MALO, ahora), Some(LO_MENOS));
        assert_eq!(freno.espera(OTRO, ahora), None, "los demás no pagan por él");
        let luego = ahora + LO_MENOS;
        assert_eq!(freno.espera(MALO, luego), None);
        freno.falla(MALO, luego);
        assert_eq!(freno.espera(MALO, luego), Some(2 * LO_MENOS));
        (0..50).for_each(|_| freno.falla(MALO, luego));
        assert_eq!(freno.espera(MALO, luego), Some(LO_MAS));
    }

    #[test]
    fn al_entrar_bien_o_al_cabo_de_un_rato_se_olvida() {
        let (mut freno, ahora) = (Freno::default(), Instant::now());
        (0..9).for_each(|_| freno.falla(MALO, ahora));
        freno.entra(MALO);
        assert_eq!(freno.espera(MALO, ahora), None);
        (0..4).for_each(|_| freno.falla(MALO, ahora));
        freno.falla(MALO, ahora + SE_OLVIDA);
        assert_eq!(freno.espera(MALO, ahora + SE_OLVIDA), None);
    }

    #[test]
    fn con_muchos_a_la_vez_no_crece_sin_fin() {
        let (mut freno, ahora) = (Freno::default(), Instant::now());
        for i in 0..2_000_u32 {
            freno.falla(IpAddr::V4(i.into()), ahora + Duration::from_millis(i.into()));
        }
        assert_eq!(freno.0.len(), CABEN);
    }
}
