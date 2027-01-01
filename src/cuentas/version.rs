// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Qué versión de Claude Code hay en el ordenador, y si le llega para preguntar solo cuando hay riesgo.

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;

use gpui_kit::{App, AppContext as _, Global};

use super::{ordenes, oye_entero};
use crate::ias::{Ia, Instaladas};
use crate::idioma::t;
use crate::piezas::ahora;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

/// La que hace falta para ese modo desde el 16 de febrero de 2027: las de antes revisan de una manera que ese día se
/// apaga. Lo dice https://code.claude.com/docs/en/permission-modes, leído el 1 de enero de 2027.
const LA_DEL_RIESGO: Version = Version([2, 1, 345]);
/// Ese día a las cero, en segundos desde 1970.
const DESDE: u64 = 1_802_736_000;

impl Version {
    /// De «2.1.358 (Claude Code)».
    fn de(dicho: &str) -> Option<Self> {
        let numeros = dicho.split_whitespace().find(|palabra| palabra.starts_with(|letra: char| letra.is_ascii_digit()))?;
        let numeros: Vec<u32> = numeros.split(['.', '-']).take(3).map_while(|numero| numero.parse().ok()).collect();
        Some(Self(numeros.try_into().ok()?))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [una, dos, tres] = self.0;
        write!(f, "{una}.{dos}.{tres}")
    }
}

/// La que dijo cada programa. Al ponerlo al día sigue en el mismo sitio: por eso se olvida.
#[derive(Default)]
pub struct Versiones(HashMap<PathBuf, Option<Version>>);

impl Global for Versiones {}

/// Se lo pregunta por detrás, una vez. No abre ninguna conversación ni gasta.
pub fn pregunta_la_de_claude(cx: &mut App) {
    let Some(programa) = Instaladas::de(Ia::Claude, cx).map(|esta| esta.programa) else { return };
    // Sin tocarlo: quien esté pendiente de esto vuelve a preguntar cada vez que se toca.
    if cx.try_global::<Versiones>().is_some_and(|sabidas| sabidas.0.contains_key(&programa)) {
        return;
    }
    cx.default_global::<Versiones>().0.insert(programa.clone(), None);
    let pregunta = cx.background_spawn({
        let programa = programa.clone();
        async move { oye_entero(&ordenes::pregunta_la_version(&programa)).and_then(|(_, dicho)| Version::de(&dicho)) }
    });
    cx.spawn(async move |cx| {
        let version = pregunta.await;
        cx.update(|cx| cx.default_global::<Versiones>().0.insert(programa, version));
    })
    .detach();
}

pub(super) fn olvida(cx: &mut App) {
    cx.default_global::<Versiones>().0.clear();
}

/// Por qué Claude no podrá preguntar solo si hay riesgo, si es que no. Nada, si le llega o aún no se sabe.
pub fn se_queda_corta(cx: &App) -> Option<String> {
    let programa = Instaladas::de(Ia::Claude, cx)?.programa;
    let version = (*cx.try_global::<Versiones>()?.0.get(&programa)?)?;
    lo_que_falta(version, ahora())
}

fn lo_que_falta(version: Version, hoy: u64) -> Option<String> {
    if version >= LA_DEL_RIESGO {
        return None;
    }
    Some(if hoy < DESDE {
        t!("Desde el 16 de febrero, para preguntar solo si hay riesgo hará falta Claude {LA_DEL_RIESGO}. Tienes el {version}.")
    } else {
        t!("Para preguntar solo si hay riesgo hace falta Claude {LA_DEL_RIESGO}, y tienes el {version}: te preguntará igual.")
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn entiende_lo_que_dice_el_programa() {
        for (dicho, son) in [("2.1.358 (Claude Code)\n", Some([2, 1, 358])), ("Claude Code 2.2.0", Some([2, 2, 0])), ("2.1.400-beta", Some([2, 1, 400]))] {
            assert_eq!(Version::de(dicho).map(|version| version.0), son, "{dicho}");
        }
        for raro in ["", "error: unknown option", "2.1"] {
            assert_eq!(Version::de(raro), None, "{raro}");
        }
    }

    #[test]
    fn se_avisa_antes_de_ese_dia_y_despues_solo_si_es_vieja() {
        let (antes, despues) = (DESDE - 1, DESDE);
        let de = |tres, hoy| lo_que_falta(Version([2, 1, tres]), hoy);
        assert_eq!((de(345, antes), de(358, despues)), (None, None));
        assert_eq!(lo_que_falta(Version([3, 0, 0]), despues), None);
        assert!(de(344, antes).unwrap().starts_with("Desde el 16 de febrero"));
        assert_eq!(
            de(99, despues).unwrap(),
            "Para preguntar solo si hay riesgo hace falta Claude 2.1.345, y tienes el 2.1.99: te preguntará igual."
        );
    }
}
