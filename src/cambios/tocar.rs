// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se hace con cada cambio: prepararlo, quitarlo y deshacerlo, darlo por visto, e ir de uno a otro.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::*;

use super::filas::{self, Fila};
use super::parche::Trozo;
use super::quitar::{self, Quitado};
use super::{AvisoCambios, Cambios, Hoja, Mira, indice};
use super::comentarios::Revision;
use crate::idioma::t;
use crate::repo::{Estado, Preparado, Tocado};
use crate::{papelera, sistema};

/// Algo que ha pasado y se cuenta debajo de la lista.
pub struct Dicho {
    pub texto: String,
    pub ha_fallado: bool,
    /// Lo que se ha hecho se puede deshacer.
    pub con_vuelta: bool,
}

impl Dicho {
    pub fn bien(texto: String) -> Self {
        Self { texto, ha_fallado: false, con_vuelta: false }
    }

    pub fn mal(error: impl ToString) -> Self {
        Self { texto: error.to_string(), ha_fallado: true, con_vuelta: false }
    }
}

/// Lo que se ha ido quitando, para poder volver. Mientras Lup siga abierto, aunque se cierre la vista.
#[derive(Default)]
struct Pila(Vec<(PathBuf, Rc<Quitado>)>);

impl Global for Pila {}

/// Con muchos, los primeros ya no se van a deshacer, y cada uno guarda el archivo entero.
const CUANTOS: usize = 40;

impl Pila {
    fn mete(raiz: PathBuf, quitado: Quitado, cx: &mut App) {
        let pila = &mut cx.default_global::<Self>().0;
        pila.push((raiz, Rc::new(quitado)));
        let sobran = pila.len().saturating_sub(CUANTOS);
        pila.drain(..sobran);
    }

    fn ultimo(raiz: &Path, cx: &App) -> Option<Rc<Quitado>> {
        let pila = &cx.try_global::<Self>()?.0;
        pila.iter().rev().find(|(suya, _)| suya == raiz).map(|(_, quitado)| quitado.clone())
    }

    fn saca(cual: &Rc<Quitado>, cx: &mut App) {
        cx.default_global::<Self>().0.retain(|(_, quitado)| !Rc::ptr_eq(quitado, cual));
    }
}

impl Cambios {
    /// Hace algo con git o con un archivo fuera de la pantalla, y al acabar vuelve a mirar cómo ha quedado todo.
    fn toca<T: Send + 'static>(
        &mut self,
        haz: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
        luego: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if std::mem::replace(&mut self.tocando, true) {
            return;
        }
        let hace = cx.background_spawn(async move { haz() });
        cx.spawn(async move |este, cx| {
            let hecho = hace.await;
            este.update(cx, |este, cx| {
                este.tocando = false;
                match hecho {
                    Ok(sale) => {
                        este.dicho = None;
                        luego(este, sale, cx);
                        cx.emit(AvisoCambios::Guardado);
                    }
                    Err(error) => este.dicho = Some(Dicho::mal(error)),
                }
                este.repasa(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // -----------------------------------------------------------------------------------------
    // Preparar

    /// Pone un trozo en el próximo guardado, o lo saca si ya estaba.
    pub(super) fn prepara_el_trozo(&mut self, archivo: usize, trozo: usize, cx: &mut Context<Self>) {
        let Some((tocado, suyo)) = self.su_trozo(archivo, trozo) else { return };
        let Some(tocado) = self.de_git(&tocado.ruta).cloned() else {
            self.dicho = Some(Dicho::mal(t!("Eso está igual que en lo último guardado: no hay nada que preparar.")));
            return cx.notify();
        };
        let ya = self.parches.get(&tocado.ruta).and_then(|parche| parche.preparados.get(trozo).copied().flatten());
        let raiz = self.foto.raiz.clone();
        if ya != Some(Preparado::Todo) {
            self.fuera.remove(&tocado.ruta);
        }
        let haz = move || match ya {
            Some(Preparado::Todo) => indice::saca(&raiz, &tocado, &suyo),
            _ => indice::prepara(&raiz, &tocado, &suyo),
        };
        self.toca(haz, |_, (), _| {}, cx);
    }

    /// Lo pone entero, o saca lo que hubiera de él.
    pub(super) fn prepara_el_archivo(&mut self, ruta: &str, pon: bool, cx: &mut Context<Self>) {
        let Some(tocado) = self.de_git(ruta).cloned() else { return };
        if pon {
            self.fuera.remove(ruta);
        } else {
            self.fuera.insert(ruta.to_string());
        }
        let raiz = self.foto.raiz.clone();
        let haz = move || if pon { indice::prepara_entero(&raiz, &tocado) } else { indice::saca_entero(&raiz, &tocado) };
        self.toca(haz, |_, (), _| {}, cx);
    }

    /// La casilla de un archivo: si va en el próximo guardado.
    pub(super) fn elige(&mut self, ruta: &str, elegido: bool, cx: &mut Context<Self>) {
        let a_medias = self.de_git(ruta).is_some_and(|tocado| self.a_medias(tocado));
        if a_medias {
            return self.prepara_el_archivo(ruta, true, cx);
        }
        if elegido {
            self.fuera.remove(ruta);
        } else {
            self.fuera.insert(ruta.to_string());
        }
        cx.notify();
    }

    // -----------------------------------------------------------------------------------------
    // Quitar

    fn su_trozo(&self, archivo: usize, trozo: usize) -> Option<(Tocado, Trozo)> {
        let tocado = self.tocados.get(archivo).filter(|_| self.copia.is_none())?;
        let parche = self.parches.get(&tocado.ruta)?;
        Some((tocado.clone(), parche.trozos.get(trozo)?.clone()))
    }

    /// Uno nuevo o uno borrado es todo un trozo: se quita el archivo, que avisa antes.
    pub(super) fn va_entero(tocado: &Tocado) -> bool {
        matches!(tocado.estado, Estado::Nuevo | Estado::Borrado)
    }

    pub(super) fn quita_el_trozo(&mut self, archivo: usize, trozo: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((tocado, suyo)) = self.su_trozo(archivo, trozo) else { return };
        if Self::va_entero(&tocado) {
            return self.abre_la_hoja(Hoja::Quita(tocado), window, cx);
        }
        let Some(vista) = self.parches.get(&tocado.ruta).map(|parche| parche.huella) else { return };
        let (raiz, de_git) = (self.foto.raiz.clone(), self.de_git(&tocado.ruta).cloned().unwrap_or(tocado));
        let haz = {
            let raiz = raiz.clone();
            move || quitar::quita_trozo(&raiz, &de_git, &suyo, vista)
        };
        self.toca(haz, |este, quitado, cx| este.se_ha_quitado(raiz, quitado, cx), cx);
    }

    pub(super) fn quita_el_archivo(&mut self, tocado: Tocado, window: &mut Window, cx: &mut Context<Self>) {
        let raiz = self.foto.raiz.clone();
        let vista = self.parches.get(&tocado.ruta).map(|parche| parche.huella);
        let desde = self.turno(cx).and_then(|turno| turno.foto().map(String::from)).filter(|_| self.comparada.is_some());
        let ventana = sistema::asa(window);
        let haz = {
            let raiz = raiz.clone();
            move || {
                // Si no se ha llegado a abrir, vale como esté: lo que se ha leído es la pregunta, con su nombre.
                let vista = vista.unwrap_or_else(|| super::leer::huella_en(&raiz, &tocado.ruta));
                let guardado = desde.as_deref().unwrap_or("HEAD");
                let tira = |ruta: &Path, ocupa| papelera::manda(&raiz, ruta, ocupa, ventana);
                quitar::quita_archivo(&raiz, &tocado, guardado, vista, tira)
            }
        };
        self.toca(haz, |este, quitado, cx| este.se_ha_quitado(raiz, quitado, cx), cx);
    }

    fn se_ha_quitado(&mut self, raiz: PathBuf, quitado: Quitado, cx: &mut Context<Self>) {
        self.dicho = Some(Dicho { con_vuelta: true, ..Dicho::bien(t!("Quitado {}.", quitado.que)) });
        Pila::mete(raiz, quitado, cx);
    }

    pub(super) fn hay_que_deshacer(&self, cx: &App) -> bool {
        Pila::ultimo(&self.foto.raiz, cx).is_some()
    }

    /// Vuelve a poner lo último que se ha quitado.
    pub(super) fn deshaz(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raiz = self.foto.raiz.clone();
        let Some(ultimo) = Pila::ultimo(&raiz, cx).filter(|_| !self.tocando) else { return };
        let (quitado, ventana) = ((*ultimo).clone(), sistema::asa(window));
        let que = quitado.que.clone();
        let haz = move || quitar::deshaz(&raiz, &quitado, |ruta, ocupa| papelera::manda(&raiz, ruta, ocupa, ventana));
        let luego = move |este: &mut Self, (), cx: &mut Context<Self>| {
            Pila::saca(&ultimo, cx);
            let con_vuelta = este.hay_que_deshacer(cx);
            este.dicho = Some(Dicho { con_vuelta, ..Dicho::bien(t!("Ha vuelto {que}.")) });
        };
        self.toca(haz, luego, cx);
    }

    // -----------------------------------------------------------------------------------------
    // Visto

    pub(super) fn da_por_visto(&mut self, ruta: &str, visto: bool, cx: &mut Context<Self>) {
        // Con la huella de lo que se ha leído, y no de lo que haya ahora: si ha cambiado entretanto, no se ha visto.
        let leida = self.parches.get(ruta).map(|parche| parche.huella);
        let huella = visto.then(|| leida.unwrap_or_else(|| super::leer::huella_en(&self.foto.raiz, ruta)));
        if visto {
            self.vistos.insert(ruta.to_string());
            self.abiertos.remove(ruta);
        } else {
            self.vistos.remove(ruta);
        }
        if let Err(error) = Revision::pon_visto(&self.foto.raiz, ruta, huella, cx) {
            self.dicho = Some(Dicho::mal(error));
        }
        self.rehaz(cx);
    }

    // -----------------------------------------------------------------------------------------
    // Ir de uno a otro

    /// En qué fila está el trozo en el que se está.
    pub(super) fn su_fila(&self) -> Option<usize> {
        let (ruta, trozo) = self.aqui.as_ref()?;
        let archivo = self.tocados.iter().position(|tocado| tocado.ruta == *ruta)?;
        self.filas.iter().position(|fila| *fila == Fila::Trozo(archivo, *trozo))
    }

    /// Si no se está en ninguno, se parte de lo que se ve arriba.
    fn salta(&mut self, abajo: bool, cx: &mut Context<Self>) {
        let arriba = self.lista.logical_scroll_top().item_ix;
        let desde = self.su_fila().or_else(|| arriba.checked_sub(1));
        let por_abrir = |ix: usize| {
            let tocado = &self.tocados[ix];
            !self.abiertos.contains(&tocado.ruta) && !self.vistos.contains(&tocado.ruta) && tocado.pega().is_none()
        };
        let Some(fila) = filas::siguiente(&self.filas, desde, abajo, por_abrir) else { return };
        match self.filas[fila] {
            Fila::Archivo(ix) => {
                let tocado = self.tocados[ix].clone();
                self.va_a = Some((tocado.ruta.clone(), abajo));
                self.abre(&tocado, cx);
            }
            Fila::Trozo(ix, trozo) => self.ve_al_trozo(ix, trozo, cx),
            _ => {}
        }
    }

    fn ve_al_trozo(&mut self, archivo: usize, trozo: usize, cx: &mut Context<Self>) {
        self.aqui = Some((self.tocados[archivo].ruta.clone(), trozo));
        if let Some(fila) = self.su_fila() {
            // Con algo de lo de antes por encima: el nombre del archivo, o el final del trozo anterior.
            self.lista.scroll_to(ListOffset { item_ix: fila.saturating_sub(1), offset_in_item: px(0.) });
        }
        cx.notify();
    }

    /// Ya se ha leído el archivo al que se iba.
    pub(super) fn sigue_yendo(&mut self, ruta: &str, cx: &mut Context<Self>) {
        let Some((_, abajo)) = self.va_a.take_if(|(suya, _)| suya == ruta) else { return };
        let Some(archivo) = self.tocados.iter().position(|tocado| tocado.ruta == ruta) else { return };
        match self.parches.get(ruta).map_or(0, |parche| parche.trozos.len()) {
            // No tiene líneas: se queda a la vista, y desde aquí se sigue.
            0 => {
                self.aqui = None;
                if let Some(fila) = self.filas.iter().position(|fila| *fila == Fila::Archivo(archivo)) {
                    self.lista.scroll_to(ListOffset { item_ix: fila, offset_in_item: px(0.) });
                }
            }
            trozos => self.ve_al_trozo(archivo, if abajo { 0 } else { trozos - 1 }, cx),
        }
    }

    // -----------------------------------------------------------------------------------------
    // El teclado

    pub(super) fn tecla(&mut self, tecla: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Keystroke { key, modifiers, .. } = &tecla.keystroke;
        if self.hoja.is_some() {
            return;
        }
        // Escribiendo, una letra es una letra.
        let escribiendo = !self.foco.is_focused(window) && !self.marcado.tiene_el_foco(window);
        let suelta = !modifiers.control && !modifiers.alt && !modifiers.platform;
        let aqui = self.aqui.clone().and_then(|(ruta, trozo)| {
            let archivo = self.tocados.iter().position(|tocado| tocado.ruta == ruta)?;
            Some((archivo, trozo)).filter(|_| self.su_fila().is_some())
        });
        let se_toca = self.copia.is_none() && !escribiendo;
        match (key.as_str(), aqui) {
            ("f7", _) if suelta => self.salta(!modifiers.shift, cx),
            ("z", _) if se_toca && modifiers.control && !modifiers.shift => self.deshaz(window, cx),
            ("c", Some((archivo, trozo))) if se_toca && suelta => self.comenta_el_trozo(archivo, trozo, window, cx),
            ("p", Some((archivo, trozo))) if se_toca && suelta => self.prepara_el_trozo(archivo, trozo, cx),
            ("delete", Some((archivo, trozo))) if se_toca && suelta => self.quita_el_trozo(archivo, trozo, window, cx),
            ("v", _) if se_toca && suelta => {
                let arriba = || filas::su_archivo(&self.filas, self.lista.logical_scroll_top().item_ix);
                let Some(archivo) = aqui.map(|(archivo, _)| archivo).or_else(arriba) else { return };
                let ruta = self.tocados[archivo].ruta.clone();
                let ya = self.vistos.contains(&ruta);
                self.da_por_visto(&ruta, !ya, cx);
                if !ya {
                    self.aqui = None;
                    self.lista.scroll_to(ListOffset {
                        item_ix: self.filas.iter().position(|fila| *fila == Fila::Archivo(archivo)).unwrap_or_default(),
                        offset_in_item: px(0.),
                    });
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn se_guarda(&self) -> bool {
        self.copia.is_none() && self.mira == Mira::Todo
    }
}
