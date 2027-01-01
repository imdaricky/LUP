// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que ayuda a escribir, igual en un chat que al empezar uno: lo que sale en gris detrás del cursor, las flechas
//! para volver a lo de antes y los archivos nombrados como una pieza. La lleva quien tiene el cuadro: le pasa las teclas,
//! y cada una dice si la ha usado.

use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui_kit::component::input::TextareaState;
use gpui_kit::*;

use super::dichos::Dichos;
use super::etiquetas::Etiquetas;
use super::paseo::{Paseo, Paso, seguidos};
use super::sigue::{detras_de, palabra, sigue};
use crate::sugerencias::{Gris, nombra_algo};

pub struct Pluma {
    entrada: Entity<TextareaState>,
    /// Dónde se trabaja, preguntado en el momento: un chat puede cambiar de carpeta.
    carpeta: Box<dyn Fn(&App) -> Option<PathBuf>>,
    /// El texto y lo marcado que ya se ha mirado.
    visto: (SharedString, Range<usize>),
    /// Lo que va en gris detrás del cursor.
    gris: Option<SharedString>,
    /// Lo que la IA cree que va a ser el mensaje siguiente.
    propuesta: Option<SharedString>,
    paseo: Paseo,
    etiquetas: Etiquetas,
    _mira: Subscription,
}

impl Pluma {
    pub fn nueva(
        entrada: &Entity<TextareaState>,
        carpeta: impl Fn(&App) -> Option<PathBuf> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let _mira = cx.observe(entrada, |este, _, cx| este.mira(cx));
        // Lo que se dejó a medio escribir también puede nombrar archivos. Un momento después: quien la lleva se está
        // haciendo, y aún no se le puede preguntar nada.
        cx.spawn(async move |este, cx| este.update(cx, |este, cx| este.etiqueta(cx)).ok()).detach();
        Self {
            entrada: entrada.clone(),
            carpeta: Box::new(carpeta),
            visto: Default::default(),
            gris: None,
            propuesta: None,
            paseo: Paseo::default(),
            etiquetas: Etiquetas::default(),
            _mira,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Qué sale en gris

    /// Ha cambiado algo en el cuadro: puede ser el texto, el cursor o solo que parpadea.
    fn mira(&mut self, cx: &mut Context<Self>) {
        let entrada = self.entrada.read(cx);
        let ahora = (entrada.value(), entrada.selected_range());
        if ahora == self.visto {
            return;
        }
        let ha_escrito = ahora.0 != self.visto.0;
        self.visto = ahora;
        if ha_escrito {
            if self.visto.0.is_empty() {
                self.etiquetas.olvida();
            }
            self.gris = self.como_sigue(cx);
            cx.notify();
        }
        self.etiqueta(cx);
    }

    fn como_sigue(&self, cx: &mut Context<Self>) -> Option<SharedString> {
        let texto = self.visto.0.clone();
        // Con «/» y con «@» ya sale su lista.
        if texto.trim().is_empty() || texto.starts_with('/') || nombra_algo(&texto) {
            return None;
        }
        if let Some(resto) = self.propuesta.as_ref().and_then(|propuesta| detras_de(&texto, propuesta)) {
            return (!resto.is_empty()).then(|| resto.to_string().into());
        }
        let carpeta = (self.carpeta)(cx)?;
        sigue(&texto, Dichos::de(&carpeta, cx).iter().map(AsRef::as_ref)).map(Into::into)
    }

    /// Se ve con el cursor al final y nada marcado: en medio taparía lo escrito.
    fn se_ve(&self, window: &Window, cx: &App) -> Option<SharedString> {
        let entrada = self.entrada.read(cx);
        let al_final = self.visto.1 == (self.visto.0.len()..self.visto.0.len());
        let aqui = entrada.focus_handle(cx).is_focused(window) && !entrada.is_composing();
        self.gris.clone().filter(|_| al_final && aqui)
    }

    /// Lo que se acaba de poner no lo ha escrito la persona letra a letra: nada más que decir sobre ello.
    fn ya_esta_visto(&mut self, cx: &mut Context<Self>) {
        let entrada = self.entrada.read(cx);
        self.visto = (entrada.value(), entrada.selected_range());
        self.gris = None;
        // Quien la lleva está en medio de pasarle la tecla, y ahora no se le puede preguntar: vale la de hace un momento.
        let carpeta = self.etiquetas.carpeta().map(Path::to_path_buf);
        self.etiquetas.pon(&self.entrada.clone(), carpeta, cx);
        cx.notify();
    }

    // -----------------------------------------------------------------------------------------
    // El mensaje siguiente

    /// Lo que la IA cree que va a ser el mensaje siguiente, o nada.
    pub fn propone(&mut self, propuesta: Option<SharedString>, cx: &mut Context<Self>) {
        if self.propuesta != propuesta {
            self.propuesta = propuesta;
            cx.notify();
        }
    }

    /// La propuesta, si es lo que se lee en el cuadro.
    pub fn propuesta(&self, cx: &App) -> Option<SharedString> {
        self.propuesta.clone().filter(|_| self.entrada.read(cx).value().is_empty())
    }

    // -----------------------------------------------------------------------------------------
    // Las teclas

    /// Tab: pone todo lo gris. Nunca lo manda.
    pub fn tabulador(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.entrada.focus_handle(cx).is_focused(window) {
            return false;
        }
        let Some(pone) = self.propuesta(cx).or_else(|| self.se_ve(window, cx)) else { return false };
        self.entrada.update(cx, |entrada, cx| entrada.insert(pone, window, cx));
        self.ya_esta_visto(cx);
        true
    }

    /// Ctrl →: pone solo la palabra siguiente.
    pub fn palabra(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(gris) = self.se_ve(window, cx) else { return false };
        let pone = palabra(&gris).to_string();
        let queda = gris[pone.len()..].to_string();
        self.entrada.update(cx, |entrada, cx| entrada.insert(pone, window, cx));
        self.ya_esta_visto(cx);
        self.gris = (!queda.trim().is_empty()).then(|| queda.into());
        true
    }

    /// Esc: lo gris se va, y no vuelve hasta que se escriba otra cosa.
    pub fn escapa(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.propuesta(cx).is_some() {
            self.propuesta = None;
        } else if self.se_ve(window, cx).is_some() {
            self.gris = None;
        } else {
            return false;
        }
        cx.notify();
        true
    }

    /// Con el cuadro vacío, las flechas traen lo que ya se había escrito: primero lo `de_aqui`, lo último delante.
    pub fn flecha(
        &mut self,
        arriba: bool,
        de_aqui: impl FnOnce() -> Vec<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let entrada = self.entrada.read(cx);
        if !entrada.focus_handle(cx).is_focused(window) || entrada.is_composing() {
            return false;
        }
        let (texto, marcado) = (entrada.value(), entrada.selected_range());
        let al_final = marcado == (texto.len()..texto.len());
        let del_proyecto = self.etiquetas.carpeta().map_or(&[][..], |carpeta| Dichos::de(carpeta, cx));
        match self.paseo.da(arriba, &texto, al_final, || seguidos(de_aqui(), del_proyecto)) {
            Paso::NoEsMio => return false,
            Paso::Quieto => {}
            Paso::Pon(puesto) => self.cambia_todo(&puesto, window, cx),
        }
        true
    }

    /// Pone eso en lugar de lo que haya, con el cursor detrás. Con Ctrl Z vuelve lo de antes.
    pub fn cambia_todo(&mut self, puesto: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.entrada.update(cx, |entrada, cx| {
            entrada.replace_all(puesto.to_string(), window, cx);
            entrada.set_selected_range(puesto.len()..puesto.len(), cx);
            entrada.focus(window, cx);
        });
        self.ya_esta_visto(cx);
    }

    // -----------------------------------------------------------------------------------------
    // Los archivos nombrados

    fn etiqueta(&mut self, cx: &mut Context<Self>) {
        let carpeta = (self.carpeta)(cx);
        if let Some(carpeta) = &carpeta {
            Dichos::pide(carpeta, cx);
        }
        self.etiquetas.pon(&self.entrada.clone(), carpeta, cx);
    }

    pub(super) fn sabe_que_son(&mut self, apunta: impl FnOnce(&mut Etiquetas), cx: &mut Context<Self>) {
        apunta(&mut self.etiquetas);
        self.etiqueta(cx);
    }
}

impl Render for Pluma {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gris = self.se_ve(window, cx).map(|gris| deferred(Gris::nuevo(&self.entrada, gris)));
        div().absolute().inset_0().children(gris)
    }
}
