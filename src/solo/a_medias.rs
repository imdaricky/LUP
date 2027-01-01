// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Qué chats estaban a medias, en `after-restart.json`. Se apunta al empezar cada turno y se borra al acabarlo: si Lup se
//! cierra de golpe o Windows se reinicia, lo que queda ahí es lo que se cortó.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui_kit::{App, AppContext as _, Global};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::encargo::{Encargo, Fin};
use crate::guardado::{Lectura, escribe_json, lee_json};
use crate::piezas::ahora;

pub const ARCHIVO: &str = "after-restart.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cortado {
    pub hilo: u64,
    /// Cuándo empezó, en segundos desde 1970.
    #[serde(default)]
    pub cuando: u64,
    /// Lo que la persona le dejó al irse, si se fue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encargo: Option<Encargo>,
    /// Ese encargo ya ha acabado, y la persona aún no lo ha visto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin: Option<Fin>,
}

type Todos = BTreeMap<u64, Cortado>;

#[derive(Default)]
pub struct AMedias {
    ruta: PathBuf,
    /// Los que se cortaron la última vez, hasta que la persona diga qué hacer con ellos.
    de_antes: Todos,
    de_ahora: Todos,
    /// Lo que tiene que haber en el disco. Quien escribe mira aquí, y así siempre escribe lo último.
    en_el_disco: Arc<Mutex<Vec<Cortado>>>,
}

impl Global for AMedias {}

impl AMedias {
    pub fn abre(sitio: &Path) -> Self {
        let ruta = sitio.join(ARCHIVO);
        let de_antes = match lee_json::<Value>(&ruta) {
            Lectura::Bien(dicho) => los_que_se_entienden(&dicho),
            // Roto, se aparta con otro nombre; los chats están en otro sitio y siguen ahí.
            _ => Todos::new(),
        };
        let en_el_disco = Arc::new(Mutex::new(de_antes.values().cloned().collect()));
        Self { ruta, de_antes, de_ahora: Todos::new(), en_el_disco }
    }

    /// Ese chat se pone a trabajar. Lo que tuviera cortado de antes ya no cuenta.
    pub fn empieza(hilo: u64, encargo: Option<Encargo>, fin: Option<Fin>, cx: &mut App) {
        let este = cx.default_global::<Self>();
        let cuando = este.de_ahora.get(&hilo).map_or_else(ahora, |uno| uno.cuando);
        let uno = Cortado { hilo, cuando, encargo, fin };
        if este.de_ahora.get(&hilo) != Some(&uno) || este.de_antes.contains_key(&hilo) {
            este.de_antes.remove(&hilo);
            este.de_ahora.insert(hilo, uno);
            Self::escribe(cx);
        }
    }

    pub fn acaba(hilo: u64, cx: &mut App) {
        if cx.default_global::<Self>().de_ahora.remove(&hilo).is_some() {
            Self::escribe(cx);
        }
    }

    /// Lo que se cortó de ese chat la última vez que se cerró Lup.
    pub fn de(hilo: u64, cx: &App) -> Option<&Cortado> {
        cx.try_global::<Self>()?.de_antes.get(&hilo)
    }

    pub fn los_de_antes(cx: &App) -> Vec<u64> {
        cx.try_global::<Self>().map(|este| este.de_antes.keys().copied().collect()).unwrap_or_default()
    }

    /// La persona ya ha dicho qué hacer con él.
    pub fn olvida(hilo: u64, cx: &mut App) -> Option<Cortado> {
        let uno = cx.default_global::<Self>().de_antes.remove(&hilo)?;
        Self::escribe(cx);
        Some(uno)
    }

    fn todos(&self) -> Vec<Cortado> {
        self.de_antes.values().chain(self.de_ahora.values()).cloned().collect()
    }

    fn escribe(cx: &mut App) {
        let este = cx.default_global::<Self>();
        if este.ruta.as_os_str().is_empty() {
            return;
        }
        let (ruta, en_el_disco) = (este.ruta.clone(), este.en_el_disco.clone());
        *en_el_disco.lock().unwrap() = este.todos();
        cx.background_spawn(async move {
            escribe_lo_ultimo(&ruta, &en_el_disco);
        })
        .detach();
    }
}

/// Dos a la vez podrían dejar lo viejo encima de lo nuevo: se pasa de uno en uno, y cada uno escribe lo que haya entonces.
fn escribe_lo_ultimo(ruta: &Path, en_el_disco: &Mutex<Vec<Cortado>>) {
    static TURNO: Mutex<()> = Mutex::new(());
    let _turno = TURNO.lock().unwrap();
    let hilos = en_el_disco.lock().unwrap().clone();
    escribe_json(ruta, &serde_json::json!({ "hilos": hilos })).ok();
}

/// Uno a uno: el que no se entienda no se lleva a los demás por delante.
fn los_que_se_entienden(dicho: &Value) -> Todos {
    let hilos = dicho["hilos"].as_array().into_iter().flatten();
    hilos.filter_map(|uno| Cortado::deserialize(uno).ok()).map(|uno| (uno.hilo, uno)).collect()
}

#[cfg(test)]
mod pruebas {
    use std::fs;
    use std::sync::Mutex;

    use super::{AMedias, ARCHIVO, Cortado, escribe_lo_ultimo};
    use crate::repo::pruebas::{Carpeta, pon};
    use crate::solo::encargo::Encargo;

    fn uno(hilo: u64) -> Cortado {
        Cortado { hilo, cuando: 100, encargo: None, fin: None }
    }

    #[test]
    fn al_abrir_sabe_cuales_se_cortaron() {
        let sitio = Carpeta::nueva("a-medias");
        assert!(AMedias::abre(&sitio).de_antes.is_empty());
        let con_encargo = Cortado { encargo: Some(Encargo::nuevo("Acábalo".into(), "default".into(), 90)), ..uno(7) };
        escribe_lo_ultimo(&sitio.join(ARCHIVO), &Mutex::new(vec![uno(3), con_encargo.clone()]));
        let leidos = AMedias::abre(&sitio);
        assert_eq!(leidos.todos(), [uno(3), con_encargo]);
    }

    #[test]
    fn roto_o_a_medias_no_impide_abrir_ni_se_lleva_los_buenos() {
        let sitio = Carpeta::nueva("a-medias-roto");
        pon(&sitio, ARCHIVO, r#"{"hilos":[{"hilo":3,"cuando":100},{"hilo":"no"},7,{"cuando":1},{"hilo":4,"de_otra":true},{"hilo":5,"encargo":{"objetivo":9}}]}"#);
        assert_eq!(AMedias::abre(&sitio).todos(), [uno(3), Cortado { cuando: 0, ..uno(4) }]);
        for roto in [r#"{"hilos":[{"hilo":3,"cua"#, "", "[]", "null", "\0\0\0\0"] {
            pon(&sitio, ARCHIVO, roto);
            assert!(AMedias::abre(&sitio).de_antes.is_empty(), "{roto}");
            // Y después se puede volver a escribir.
            escribe_lo_ultimo(&sitio.join(ARCHIVO), &Mutex::new(vec![uno(8)]));
            assert_eq!(AMedias::abre(&sitio).todos(), [uno(8)], "{roto}");
            fs::remove_file(sitio.join(ARCHIVO)).unwrap();
        }
    }
}
