// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que la persona ha ido pidiendo en cada proyecto, para volver a ello y para acabar lo que empieza igual. Solo
//! está en memoria: sale de donde ya se guarda cada conversación, y aquí no se guarda nada más.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gpui_kit::{App, AppContext as _, BorrowAppContext as _, Global, SharedString};

use crate::ayuda::lo_dicho;
use crate::copias::Copias;
use crate::guardado::{self, HiloGuardado};
use crate::historial;
use crate::ias::Ia;

/// De cuántas conversaciones de Claude se leen, y cuántos mensajes se recuerdan de un proyecto.
const CONVERSACIONES: usize = 12;
const MENSAJES: usize = 400;
/// Uno más largo es un archivo pegado, no algo que se vuelva a pedir.
const LARGUISIMO: usize = 8_000;

#[derive(Default)]
pub struct Dichos {
    /// Del más reciente al más viejo.
    de: HashMap<PathBuf, Vec<SharedString>>,
    /// Los chats de las demás IA, que los guarda Lup: de qué proyecto son.
    chats: Vec<(PathBuf, u64)>,
}

impl Global for Dichos {}

fn vale(texto: &str) -> bool {
    !texto.trim().is_empty() && texto.len() <= LARGUISIMO
}

/// Lo nuevo va delante, y si ya estaba, no está dos veces.
fn junta(tuyos: &mut Vec<SharedString>, texto: &str) {
    if vale(texto) {
        let texto = SharedString::from(texto.trim().to_string());
        tuyos.retain(|otro| *otro != texto);
        tuyos.insert(0, texto);
        tuyos.truncate(MENSAJES);
    }
}

impl Dichos {
    /// Al abrir Lup: qué chats hay, para saber dónde mirar cuando haga falta.
    pub fn conoce(hilos: &[HiloGuardado], cx: &mut App) {
        let suyos = hilos.iter().filter(|hilo| hilo.ia != Ia::Claude && hilo.ia.conversa());
        let chats = suyos.map(|hilo| (Copias::proyecto_de(&hilo.proyecto, cx).to_path_buf(), hilo.id)).collect();
        cx.default_global::<Self>().chats = chats;
    }

    /// Los lee la primera vez que se escribe en ese proyecto, sin parar la ventana.
    pub fn pide(carpeta: &Path, cx: &mut App) {
        let proyecto = Copias::proyecto_de(carpeta, cx).to_path_buf();
        let este = cx.default_global::<Self>();
        if este.de.contains_key(&proyecto) {
            return;
        }
        este.de.insert(proyecto.clone(), vec![]);
        let chats: Vec<u64> = este.chats.iter().filter(|(suyo, _)| *suyo == proyecto).map(|(_, id)| *id).collect();
        let lee = cx.background_spawn({
            let proyecto = proyecto.clone();
            async move { los_de(&proyecto, &chats) }
        });
        cx.spawn(async move |cx| {
            let leidos = lee.await;
            cx.update(|cx| {
                cx.update_global(|este: &mut Self, _| {
                    let tuyos = este.de.entry(proyecto).or_default();
                    // Lo que se haya mandado mientras tanto es más nuevo.
                    let nuevos = std::mem::replace(tuyos, leidos);
                    nuevos.iter().rev().for_each(|nuevo| junta(tuyos, nuevo));
                });
            });
        })
        .detach();
    }

    pub fn apunta(carpeta: &Path, texto: &str, cx: &mut App) {
        let proyecto = Copias::proyecto_de(carpeta, cx).to_path_buf();
        junta(cx.default_global::<Self>().de.entry(proyecto).or_default(), texto);
    }

    pub fn de<'a>(carpeta: &Path, cx: &'a App) -> &'a [SharedString] {
        let proyecto = Copias::proyecto_de(carpeta, cx);
        cx.try_global::<Self>().and_then(|este| este.de.get(proyecto)).map_or(&[], Vec::as_slice)
    }
}

fn los_de(proyecto: &Path, chats: &[u64]) -> Vec<SharedString> {
    let mut tuyos = vec![];
    let de_lup = chats.iter().flat_map(|id| lo_dicho(&guardado::lee_charla(&guardado::sitio(), *id)));
    let viejas = historial::lista(proyecto, CONVERSACIONES);
    let de_claude = viejas.iter().rev().flat_map(|vieja| historial::lo_dicho(proyecto, &vieja.id));
    // De viejo a nuevo: el último que se junta queda delante.
    de_lup.chain(de_claude).filter(|dicho| dicho.es_tuyo).for_each(|dicho| junta(&mut tuyos, &dicho.texto));
    tuyos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_ultimo_va_delante_y_no_se_repite() {
        let mut tuyos = vec![];
        for texto in ["uno", "dos", " uno ", "", "tres"] {
            junta(&mut tuyos, texto);
        }
        assert_eq!(tuyos, ["tres", "uno", "dos"]);
        junta(&mut tuyos, &"largo ".repeat(2_000));
        assert_eq!(tuyos.len(), 3);
        (0..MENSAJES * 2).for_each(|n| junta(&mut tuyos, &n.to_string()));
        assert_eq!((tuyos.len(), tuyos[0].as_ref()), (MENSAJES, "799"));
    }
}
