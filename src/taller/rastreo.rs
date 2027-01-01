// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Buscar en todos los archivos, en la barra de la izquierda: así la lista sigue ahí al ir y volver de cada archivo.

use std::rc::Rc;

use gpui_kit::*;

use super::{BuscaEnTodos, Puesto, Taller, Vista};
use crate::rastreo::{AvisoRastreo, Rastreo};

impl Taller {
    pub(super) fn al_buscar_en_todos(&mut self, _: &BuscaEnTodos, window: &mut Window, cx: &mut Context<Self>) {
        // Si hay algo marcado en el archivo, casi siempre es lo que se quiere buscar.
        let marcado = match self.mesa.delante().map(|hueco| &hueco.cosa) {
            Some(Puesto::Archivos(pestanas, _)) => pestanas.activa().read(cx).marcado_en_una_linea(cx),
            _ => None,
        };
        self.suelta_la_lista(window, cx);
        self.vista = Vista::Buscar;
        if !std::mem::replace(&mut self.memoria.lateral, true) {
            self.guarda(cx);
        }
        let rastreo = self.el_rastreo(window, cx);
        rastreo.update(cx, |rastreo, cx| rastreo.empieza(marcado, window, cx));
        cx.notify();
    }

    /// Es siempre el mismo: lo encontrado no se pierde al pasar a los hilos o a los archivos.
    fn el_rastreo(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Rastreo> {
        if let Some((rastreo, _)) = &self.rastreo {
            return rastreo.clone();
        }
        let taller = cx.entity().downgrade();
        let abiertos = move |cx: &App| taller.upgrade().map_or(vec![], |taller| taller.read(cx).todos_los_archivos());
        let rastreo = cx.new(|cx| Rastreo::nuevo(Rc::new(abiertos), window, cx));
        let oye = cx.subscribe_in(&rastreo, window, |este, _, aviso, window, cx| match aviso {
            AvisoRastreo::Abre { ruta, punto, al_lado } => {
                este.abre_archivo_en(ruta.clone(), Some(*punto), *al_lado, !al_lado, window, cx);
            }
            AvisoRastreo::HaCambiado => este.refresca(window, cx),
            AvisoRastreo::Vuelve => este.vuelve(window, cx),
        });
        self.rastreo = Some((rastreo.clone(), oye));
        self.dice_donde_buscar(cx);
        rastreo
    }

    /// Los archivos en los que se busca son los de la carpeta que se mira.
    pub(super) fn dice_donde_buscar(&self, cx: &mut Context<Self>) {
        let (Some((rastreo, _)), Some(carpeta)) = (&self.rastreo, self.donde_se_mira()) else { return };
        let archivos = self.archivos.clone();
        rastreo.update(cx, |rastreo, cx| rastreo.mira_en(carpeta, archivos, cx));
    }
}
