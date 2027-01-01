// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuánto lleva con lo que hace ahora mismo. Se dice cuando ya se hace esperar: antes, una cifra que corre solo
//! distrae. Lo que tarda la persona en dar permiso no es del paso.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::juntos::{Tanda, los_pasos};
use crate::charla::{Paso, Pieza};
use crate::conversacion::Conversacion;
use crate::hilo::Estado;
use crate::motor::{Aparte, Suceso};

const SE_DICE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(in crate::conversacion) struct DeAhora {
    /// Cuándo empezó cada paso que aún no ha acabado.
    empezaron: HashMap<String, Instant>,
    /// Desde cuándo espera un permiso.
    espera: Option<Instant>,
    /// El tramo en el que solo piensa, con los pasos que llevaba, y desde cuándo.
    piensa: Option<((usize, usize), Instant)>,
}

impl DeAhora {
    pub fn oye(&mut self, suceso: &Suceso, ahora: Instant) {
        match suceso {
            Suceso::Aparte { que: Aparte::Hace(suceso), .. } => self.oye(suceso, ahora),
            Suceso::Herramienta { id, .. } => {
                self.empezaron.entry(id.clone()).or_insert(ahora);
            }
            Suceso::Resultado { id, .. } => {
                self.empezaron.remove(id);
            }
            Suceso::Permiso(_) => {
                self.espera.get_or_insert(ahora);
            }
            Suceso::Cerrado(_) => *self = Self::default(),
            _ => {}
        }
    }

    /// Ya no hay permisos que dar: la espera se descuenta.
    pub fn ya_no_espera(&mut self, ahora: Instant) {
        let Some(desde) = self.espera.take() else { return };
        for empezo in self.empezaron.values_mut() {
            *empezo = (*empezo + ahora.duration_since(desde)).min(ahora);
        }
    }

    fn lleva(&self, paso: &str, ahora: Instant) -> Option<u64> {
        let lleva = ahora.duration_since(*self.empezaron.get(paso)?);
        (lleva >= SE_DICE && self.espera.is_none()).then_some(lleva.as_secs())
    }

    fn piensa(&mut self, cual: (usize, usize), ahora: Instant) -> Option<u64> {
        let (_, desde) = match self.piensa {
            Some(sabido) if sabido.0 == cual => sabido,
            _ => *self.piensa.insert((cual, ahora)),
        };
        let lleva = ahora.duration_since(desde);
        (lleva >= SE_DICE).then_some(lleva.as_secs())
    }
}

impl Conversacion {
    /// Lo que lleva ese paso de los que se ven, si sigue en él.
    pub(super) fn lleva_el_paso(&self, paso: &Paso) -> Option<u64> {
        let sigue = paso.resultado.is_none() && self.sigue_lo_que_se_ve() && !self.marcado.leyendo();
        self.de_ahora.lleva(&paso.id, Instant::now()).filter(|_| sigue)
    }

    /// Lo mismo, para el renglón de un tramo: el último de los suyos o, entre uno y otro, lo que lleva pensando.
    pub(super) fn lleva_en_ello(&mut self, tanda: Tanda) -> Option<u64> {
        let sin_acabar = |paso: &&Paso| paso.resultado.is_none();
        let suyo = los_pasos(tanda, &self.la_charla().piezas).rfind(sin_acabar).map(|paso| paso.id.clone());
        match suyo {
            Some(id) => self.de_ahora.lleva(&id, Instant::now()),
            None => self.de_ahora.piensa((tanda.primero, tanda.pasos), Instant::now()),
        }
    }

    /// El paso en el que está la conversación, aunque se esté mirando a un agente.
    pub(in crate::conversacion) fn lleva_este_paso(&self) -> Option<u64> {
        let suyo = self.charla.piezas.iter().rev().take_while(|pieza| !matches!(pieza, Pieza::DeNuevo)).find_map(|pieza| match pieza {
            Pieza::Paso(paso) if paso.resultado.is_none() => Some(&paso.id),
            _ => None,
        })?;
        self.de_ahora.lleva(suyo, Instant::now()).filter(|_| self.estado == Estado::Trabaja)
    }
}

#[cfg(test)]
mod pruebas {
    use std::time::{Duration, Instant};

    use serde_json::Value;

    use super::DeAhora;
    use crate::motor::{Aparte, Suceso};

    fn empieza(id: &str) -> Suceso {
        Suceso::Herramienta { id: id.into(), nombre: "Bash".into(), entrada: Value::Null }
    }

    #[test]
    fn solo_se_dice_si_ya_se_hace_esperar() {
        let (mut van, cero) = (DeAhora::default(), Instant::now());
        let a_los = |segundos| cero + Duration::from_secs(segundos);
        van.oye(&empieza("a"), cero);
        // Lo que va añadiendo a lo que pide no lo vuelve a empezar.
        van.oye(&empieza("a"), a_los(3));
        assert_eq!((van.lleva("a", a_los(4)), van.lleva("a", a_los(7)), van.lleva("b", a_los(7))), (None, Some(7), None));
        van.oye(&Suceso::Resultado { id: "a".into(), texto: String::new(), error: false }, a_los(8));
        assert_eq!(van.lleva("a", a_los(20)), None);
        // Los de un agente, igual.
        van.oye(&Suceso::Aparte { id: "x".into(), que: Aparte::Hace(Box::new(empieza("c"))) }, a_los(10));
        assert_eq!(van.lleva("c", a_los(16)), Some(6));
    }

    #[test]
    fn lo_que_tarda_la_persona_en_dar_permiso_no_cuenta() {
        let (mut van, cero) = (DeAhora::default(), Instant::now());
        let a_los = |segundos| cero + Duration::from_secs(segundos);
        van.oye(&empieza("a"), cero);
        van.espera = Some(a_los(1));
        assert_eq!(van.lleva("a", a_los(60)), None);
        van.ya_no_espera(a_los(61));
        assert_eq!((van.lleva("a", a_los(62)), van.lleva("a", a_los(68))), (None, Some(8)));
    }

    #[test]
    fn lo_que_lleva_pensando_empieza_con_cada_rato() {
        let (mut van, cero) = (DeAhora::default(), Instant::now());
        let a_los = |segundos| cero + Duration::from_secs(segundos);
        assert_eq!((van.piensa((4, 1), cero), van.piensa((4, 1), a_los(9))), (None, Some(9)));
        assert_eq!(van.piensa((4, 2), a_los(10)), None);
    }
}
