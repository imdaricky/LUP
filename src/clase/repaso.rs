// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El repaso: las órdenes que se han marcado vuelven a los 1, 3, 7, 14 y 30 días. No hay IA de por medio.

use std::path::{Path, PathBuf};

use gpui_kit::{App, Global, UpdateGlobal as _};
use serde::{Deserialize, Serialize};

use super::dia::Dia;
use crate::edicion;
use crate::guardado::{self, Lectura};
use crate::idioma::t;

/// A los cuántos días toca otra vez, según las veces seguidas que se ha sabido.
const PASOS: [i64; 5] = [1, 3, 7, 14, 30];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tarjeta {
    pub orden: String,
    /// Por cuál de los pasos va.
    pub paso: usize,
    pub toca: Dia,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Guardado {
    tarjetas: Vec<Tarjeta>,
    /// Las que han pasado los treinta días.
    sabidas: Vec<String>,
}

pub struct Repaso {
    suyo: Guardado,
    ruta: PathBuf,
}

impl Global for Repaso {}

impl Guardado {
    /// Una orden nueva, para mañana. La que ya está no empieza de cero.
    fn apunta(&mut self, orden: &str, hoy: Dia) {
        let orden = orden.trim();
        if !orden.is_empty() && !self.tarjetas.iter().any(|una| una.orden == orden) {
            self.sabidas.retain(|una| una != orden);
            self.tarjetas.push(Tarjeta { orden: orden.into(), paso: 0, toca: Dia(hoy.0 + PASOS[0]) });
        }
    }

    fn tocan(&self, hoy: Dia) -> impl Iterator<Item = &Tarjeta> {
        self.tarjetas.iter().filter(move |una| una.toca <= hoy)
    }

    fn contesta(&mut self, orden: &str, la_sabia: bool, hoy: Dia) {
        let Some(ix) = self.tarjetas.iter().position(|una| una.orden == orden) else { return };
        let una = &mut self.tarjetas[ix];
        if !la_sabia {
            una.paso = 0;
            una.toca = Dia(hoy.0 + PASOS[0]);
        } else if una.toca > hoy {
            // Repasada antes de tiempo: no adelanta nada.
        } else if let Some(dias) = PASOS.get(una.paso + 1) {
            una.paso += 1;
            una.toca = Dia(hoy.0 + dias);
        } else {
            let sabida = self.tarjetas.remove(ix).orden;
            self.sabidas.push(sabida);
        }
    }
}

impl Repaso {
    pub fn abre(carpeta: &Path, cx: &mut App) {
        if !edicion::es_mr() {
            return;
        }
        let ruta = carpeta.join("repaso.json");
        let suyo = match guardado::lee_json(&ruta) {
            Lectura::Bien(suyo) => suyo,
            _ => Guardado::default(),
        };
        cx.set_global(Self { suyo, ruta });
    }

    fn cambia(cx: &mut App, como: impl FnOnce(&mut Guardado)) {
        if cx.has_global::<Self>() {
            Self::update_global(cx, |repaso, _| {
                como(&mut repaso.suyo);
                guardado::escribe_json(&repaso.ruta, &repaso.suyo).ok();
            });
        }
    }

    pub fn apunta(orden: &str, cx: &mut App) {
        Self::cambia(cx, |suyo| suyo.apunta(orden, Dia::hoy()));
    }

    pub fn quita(orden: &str, cx: &mut App) {
        Self::cambia(cx, |suyo| suyo.tarjetas.retain(|una| una.orden != orden));
    }

    pub fn contesta(orden: &str, la_sabia: bool, cx: &mut App) {
        Self::cambia(cx, |suyo| suyo.contesta(orden, la_sabia, Dia::hoy()));
    }

    pub fn tocan(cx: &App) -> Vec<Tarjeta> {
        cx.try_global::<Self>().map(|repaso| repaso.suyo.tocan(Dia::hoy()).cloned().collect()).unwrap_or_default()
    }

    /// Las que esperan, la que antes toca primero.
    pub fn esperan(cx: &App) -> Vec<Tarjeta> {
        let hoy = Dia::hoy();
        let todas = cx.try_global::<Self>().map(|repaso| repaso.suyo.tarjetas.as_slice()).unwrap_or_default();
        let mut esperan: Vec<Tarjeta> = todas.iter().filter(|una| una.toca > hoy).cloned().collect();
        esperan.sort_by_key(|una| una.toca);
        esperan
    }

    pub fn sabidas(cx: &App) -> usize {
        cx.try_global::<Self>().map_or(0, |repaso| repaso.suyo.sabidas.len())
    }
}

impl Tarjeta {
    /// Cuándo toca, dicho como se habla.
    pub fn cuando(&self) -> String {
        match self.toca.0 - Dia::hoy().0 {
            ..=0 => t!("hoy").into(),
            1 => t!("mañana").into(),
            dias => t!("dentro de {dias} días"),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn vuelve_a_los_1_3_7_14_y_30_dias() {
        let mut suyo = Guardado::default();
        let mut hoy = Dia(100);
        suyo.apunta(" ls -la ", hoy);
        suyo.apunta("ls -la", hoy);
        assert!(suyo.tarjetas.len() == 1 && suyo.tocan(hoy).next().is_none());
        for dias in [1, 3, 7, 14, 30] {
            assert_eq!(suyo.tarjetas[0].toca, Dia(hoy.0 + dias));
            hoy = suyo.tarjetas[0].toca;
            assert_eq!(suyo.tocan(hoy).count(), 1);
            suyo.contesta("ls -la", true, hoy);
        }
        assert!(suyo.tarjetas.is_empty());
        assert_eq!(suyo.sabidas, ["ls -la"]);
    }

    #[test]
    fn la_que_no_se_sabe_vuelve_manana() {
        let mut suyo = Guardado { tarjetas: vec![Tarjeta { orden: "pwd".into(), paso: 3, toca: Dia(50) }], sabidas: vec![] };
        suyo.contesta("pwd", false, Dia(60));
        assert_eq!(suyo.tarjetas[0], Tarjeta { orden: "pwd".into(), paso: 0, toca: Dia(61) });
        // Mirarla antes de tiempo no la da por sabida.
        suyo.contesta("pwd", true, Dia(60));
        assert_eq!(suyo.tarjetas[0].toca, Dia(61));
    }
}
