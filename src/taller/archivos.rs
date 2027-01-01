// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La lista de archivos de la barra lateral: pasearse por la carpeta, y crear, cambiar de nombre y borrar sin salir de
//! ella. Lo que se hace en el disco está en `disco` y en `papelera`; aquí, lo que se ve y lo que se pregunta.

use std::path::Path;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Taller, pregunta, que_se_corta};
use crate::arbol::{self, Arbol, Flecha, Paso, Que, Renglon, carpeta_de, hasta};
use crate::disco::{self, Clase, Cuenta, entera};
use crate::idioma::t;
use crate::marcar::al_portapapeles;
use crate::piezas::{Pulsable as _, nombre_de};
use crate::tema::ConTintes as _;
use crate::{otro_lado, papelera, repo, sistema};

actions!(archivos, [Abre, CambiaNombre, Borra]);

#[derive(Clone, PartialEq, Action)]
#[action(namespace = archivos, no_json)]
struct Mueve(Flecha);

const LISTA: &str = "ListaDeArchivos";
const ALTO: Pixels = px(28.);

pub(super) fn teclas() -> [KeyBinding; 7] {
    [
        KeyBinding::new("up", Mueve(Flecha::Arriba), Some(LISTA)),
        KeyBinding::new("down", Mueve(Flecha::Abajo), Some(LISTA)),
        KeyBinding::new("left", Mueve(Flecha::Izquierda), Some(LISTA)),
        KeyBinding::new("right", Mueve(Flecha::Derecha), Some(LISTA)),
        KeyBinding::new("enter", Abre, Some(LISTA)),
        KeyBinding::new("f2", CambiaNombre, Some(LISTA)),
        KeyBinding::new("delete", Borra, Some(LISTA)),
    ]
}

pub(super) struct Lista {
    foco: FocusHandle,
    corre: UniformListScrollHandle,
    elegido: Option<String>,
    /// Lo elegido aún no tiene renglón: se corre hasta él cuando se lea su carpeta.
    por_ver: bool,
    nombra: Option<Nombra>,
    /// La última vez que se ha ido a leer la carpeta. Las de antes se dejan: ya no dirían lo de ahora.
    lee: Task<()>,
    /// Lo mismo con lo que se cuenta antes de preguntar si se borra.
    cuenta: Task<()>,
}

/// El nombre que se está escribiendo, en su mismo renglón.
struct Nombra {
    que: Nombrado,
    clase: Clase,
    entrada: Entity<InputState>,
    /// Por qué no vale lo escrito.
    pega: Option<String>,
    /// Ya está en el disco: se queda a la vista hasta que salga su renglón.
    hecho: bool,
    _oye: Subscription,
}

#[derive(Clone, PartialEq)]
enum Nombrado {
    /// Algo que se está creando en esa carpeta.
    Nuevo(String),
    /// Lo que ya se llama así.
    Otro(String),
}

impl Nombra {
    fn es_de(&self, renglon: &Renglon) -> bool {
        match &self.que {
            Nombrado::Nuevo(_) => renglon.que == Que::PorNombrar,
            Nombrado::Otro(ruta) => renglon.que != Que::PorNombrar && renglon.ruta == *ruta,
        }
    }
}

impl Lista {
    pub(super) fn nueva(cx: &mut App) -> Self {
        Self {
            foco: cx.focus_handle().tab_stop(true),
            corre: UniformListScrollHandle::new(),
            elegido: None,
            por_ver: false,
            nombra: None,
            lee: Task::ready(()),
            cuenta: Task::ready(()),
        }
    }

    /// La carpeta ya es otra: lo elegido y el nombre a medio escribir eran de la de antes.
    pub(super) fn olvida(&mut self) {
        (self.elegido, self.nombra, self.por_ver) = (None, None, false);
    }

    pub(super) fn donde_se_crea(&self) -> Option<&str> {
        match &self.nombra.as_ref()?.que {
            Nombrado::Nuevo(carpeta) => Some(carpeta),
            Nombrado::Otro(_) => None,
        }
    }
}

impl Taller {
    // -----------------------------------------------------------------------------------------
    // Lo que hay

    pub(super) fn lee_el_arbol(&mut self, cx: &mut Context<Self>) {
        let Some(carpeta) = self.donde_se_mira() else { return };
        let lee = cx.background_spawn({
            let (carpeta, abiertas, sabidos) = (carpeta.clone(), self.abiertas.clone(), self.archivos.clone());
            async move { Arbol::lee(&carpeta, &abiertas, &sabidos) }
        });
        self.lista.lee = cx.spawn(async move |este, cx| {
            let arbol = lee.await;
            este.update(cx, |este, cx| este.ya_leido(&carpeta, arbol, cx)).ok();
        });
    }

    fn ya_leido(&mut self, carpeta: &Path, arbol: Arbol, cx: &mut Context<Self>) {
        if self.donde_se_mira().as_deref() != Some(carpeta) {
            return;
        }
        let hecho = self.lista.nombra.take_if(|nombra| nombra.hecho).is_some();
        if self.arbol == arbol && !hecho {
            return;
        }
        self.arbol = arbol;
        self.pinta_el_arbol();
        // Una IA ha quitado lo que se estaba nombrando, o la carpeta en la que iba.
        self.lista.nombra.take_if(|nombra| !self.renglones.iter().any(|renglon| nombra.es_de(renglon)));
        if self.lista.por_ver {
            self.corre_hasta_lo_elegido();
        }
        cx.notify();
    }

    /// Algo se ha creado, movido o borrado desde aquí.
    fn ha_tocado_la_carpeta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lee_el_arbol(cx);
        self.refresca(window, cx);
    }

    fn elige(&mut self, ruta: String, cx: &mut Context<Self>) {
        self.lista.elegido = Some(ruta);
        self.corre_hasta_lo_elegido();
        cx.notify();
    }

    fn corre_hasta_lo_elegido(&mut self) {
        let sitio = self.renglones.iter().position(|renglon| Some(&renglon.ruta) == self.lista.elegido.as_ref());
        self.lista.por_ver = sitio.is_none();
        if let Some(ix) = sitio {
            self.lista.corre.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
    }

    /// Abre el camino hasta un archivo que se ha abierto desde cualquier sitio, y lo señala.
    pub(super) fn se_ve_en_la_lista(&mut self, ruta: &Path, cx: &mut Context<Self>) {
        let suya = self.donde_se_mira().and_then(|carpeta| disco::dentro(ruta, &carpeta));
        let Some(corta) = suya.map(|corta| corta.to_string_lossy().replace('\\', "/")) else { return };
        self.abre_el_camino(hasta(&corta), cx);
        self.elige(corta, cx);
    }

    fn abre_el_camino(&mut self, carpetas: Vec<String>, cx: &mut Context<Self>) {
        let antes = self.abiertas.len();
        self.abiertas.extend(carpetas);
        if self.abiertas.len() != antes {
            self.pinta_el_arbol();
            self.lee_el_arbol(cx);
        }
    }

    fn abre_o_cierra(&mut self, carpeta: String, cx: &mut Context<Self>) {
        if self.abiertas.remove(&carpeta) {
            self.pinta_el_arbol();
        } else {
            self.abre_el_camino(vec![carpeta], cx);
        }
        cx.notify();
    }

    /// La lista se esconde: lo que se estuviera nombrando se deja como al irse a otro sitio y, si tenía el teclado, se lo
    /// devuelve a lo que se tiene delante.
    pub(super) fn suelta_la_lista(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.deja_el_nombre(false, window, cx);
        if self.lista.foco.contains_focused(window, cx) {
            self.vuelve(window, cx);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Con el teclado

    fn con_la_flecha(&mut self, Mueve(flecha): &Mueve, _: &mut Window, cx: &mut Context<Self>) {
        match arbol::con_la_flecha(&self.renglones, self.lista.elegido.as_deref(), *flecha) {
            Some(Paso::Elige(ruta)) => self.elige(ruta, cx),
            Some(Paso::Abre(carpeta) | Paso::Cierra(carpeta)) => self.abre_o_cierra(carpeta, cx),
            None => {}
        }
    }

    fn abre_lo_elegido(&mut self, _: &Abre, window: &mut Window, cx: &mut Context<Self>) {
        let elegido = self.renglones.iter().find(|renglon| Some(&renglon.ruta) == self.lista.elegido.as_ref());
        let Some((ruta, que)) = elegido.map(|renglon| (renglon.ruta.clone(), renglon.que)) else { return };
        match (que, self.donde_se_mira()) {
            (Que::Carpeta { .. }, _) => self.abre_o_cierra(ruta, cx),
            (_, Some(raiz)) => self.abre_archivo_en(entera(&raiz, &ruta), None, false, false, window, cx),
            _ => {}
        }
    }

    // -----------------------------------------------------------------------------------------
    // Poner un nombre

    /// En la carpeta elegida, o al lado del archivo elegido. Sin nada elegido, en la del proyecto.
    pub(super) fn crea_aqui(&mut self, clase: Clase, window: &mut Window, cx: &mut Context<Self>) {
        let elegido = self.lista.elegido.clone().unwrap_or_default();
        self.empieza_a_crear(clase, &elegido, window, cx);
    }

    fn empieza_a_crear(&mut self, clase: Clase, junto_a: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(raiz) = self.donde_se_mira() else { return };
        let carpeta = match Clase::de(&entera(&raiz, junto_a)) {
            Clase::Carpeta => junto_a,
            Clase::Archivo => carpeta_de(junto_a),
        };
        if !carpeta.is_empty() {
            self.abre_el_camino(hasta(&format!("{carpeta}/")), cx);
        }
        self.pide_el_nombre(Nombrado::Nuevo(carpeta.to_string()), clase, window, cx);
    }

    fn empieza_a_cambiar_el_nombre(&mut self, ruta: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(raiz) = self.donde_se_mira() else { return };
        let suya = entera(&raiz, ruta);
        if let Some(pega) = self.no_se_puede_tocar(&suya, cx) {
            return self.avisa(Notification::warning(pega), cx);
        }
        self.pide_el_nombre(Nombrado::Otro(ruta.to_string()), Clase::de(&suya), window, cx);
    }

    fn pide_el_nombre(&mut self, que: Nombrado, clase: Clase, window: &mut Window, cx: &mut Context<Self>) {
        let antes = match &que {
            Nombrado::Nuevo(_) => String::new(),
            Nombrado::Otro(ruta) => ruta.rsplit('/').next().unwrap_or(ruta).to_string(),
        };
        let pista = if clase == Clase::Carpeta { t!("Nombre de la carpeta") } else { t!("Nombre del archivo") };
        let marcado = 0..lo_que_se_cambia(&antes, clase);
        let entrada = cx.new(|cx| InputState::new(window, cx).placeholder(pista).default_value(antes));
        entrada.update(cx, |entrada, cx| {
            entrada.set_selected_range(marcado, cx);
            entrada.focus(window, cx);
        });
        let _oye = cx.subscribe_in(&entrada, window, |este, entrada, suceso: &InputEvent, window, cx| match suceso {
            InputEvent::Change => este.mira_el_nombre(cx),
            InputEvent::PressEnter { .. } => este.deja_el_nombre(true, window, cx),
            // Si el teclado sigue en él es que se ha pasado a otro programa, o que la lista ha corrido y no se ve.
            InputEvent::Blur if !entrada.focus_handle(cx).is_focused(window) => este.deja_el_nombre(false, window, cx),
            _ => {}
        });
        self.lista.nombra = Some(Nombra { que, clase, entrada, pega: None, hecho: false, _oye });
        self.pinta_el_arbol();
        let suyo = self.renglones.iter().position(|renglon| self.lista.nombra.as_ref().is_some_and(|n| n.es_de(renglon)));
        if let Some(ix) = suyo {
            self.lista.corre.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Adónde va lo escrito, o por qué no puede ser.
    fn lo_escrito(&self, cx: &App) -> Option<Result<String, Option<String>>> {
        let nombra = self.lista.nombra.as_ref().filter(|nombra| !nombra.hecho)?;
        let raiz = self.donde_se_mira()?;
        let (carpeta, antes) = match &nombra.que {
            Nombrado::Nuevo(carpeta) => (carpeta.as_str(), None),
            Nombrado::Otro(ruta) => (carpeta_de(ruta), Some(ruta.as_str())),
        };
        Some(disco::destino(&raiz, carpeta, &nombra.entrada.read(cx).value(), nombra.clase, antes))
    }

    fn mira_el_nombre(&mut self, cx: &mut Context<Self>) {
        let pega = self.lo_escrito(cx).and_then(Result::err).flatten();
        if let Some(nombra) = &mut self.lista.nombra {
            nombra.pega = pega;
        }
        cx.notify();
    }

    /// Con Intro, o al irse a otro sitio con un nombre que vale. Si no se puede, el nombre se queda y se dice por qué.
    fn deja_el_nombre(&mut self, con_intro: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(escrito) = self.lo_escrito(cx) else { return };
        let vacio = self.lista.nombra.as_ref().is_some_and(|nombra| nombra.entrada.read(cx).value().trim().is_empty());
        let pega = match escrito {
            Ok(ruta) => self.pon_el_nombre(&ruta, con_intro, window, cx).err(),
            Err(pega) if con_intro && !vacio => Some(pega.unwrap_or(t!("Falta el nombre, detrás de la barra.").into())),
            Err(_) => {
                self.lista.nombra = None;
                self.pinta_el_arbol();
                if con_intro {
                    window.focus(&self.lista.foco, cx);
                }
                None
            }
        };
        if let (Some(nombra), true) = (&mut self.lista.nombra, pega.is_some()) {
            nombra.pega = pega;
        }
        cx.notify();
    }

    fn pon_el_nombre(
        &mut self,
        ruta: &str,
        con_intro: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (Some(raiz), Some(nombra)) = (self.donde_se_mira(), &self.lista.nombra) else { return Ok(()) };
        let clase = nombra.clase;
        let ruta = match nombra.que.clone() {
            Nombrado::Nuevo(_) => disco::crea(&raiz, ruta, clase).map_err(|error| disco::porque(error, clase))?,
            Nombrado::Otro(antes) => self.cambia_el_nombre(&raiz, &antes, ruta, clase, window, cx)?,
        };
        let es_nuevo = self.lista.donde_se_crea().is_some();
        if let Some(nombra) = &mut self.lista.nombra {
            (nombra.hecho, nombra.pega) = (true, None);
        }
        self.abiertas.extend(hasta(&ruta));
        self.lista.elegido = Some(ruta.clone());
        self.lista.por_ver = true;
        // Si se ha ido a otra cosa, no se le quita de delante.
        match (con_intro, es_nuevo && clase == Clase::Archivo) {
            (true, true) => self.abre_archivo_en(entera(&raiz, &ruta), None, false, false, window, cx),
            (true, false) => window.focus(&self.lista.foco, cx),
            (false, _) => {}
        }
        self.ha_tocado_la_carpeta(window, cx);
        Ok(())
    }

    /// Lo que esté abierto sigue abierto, con lo que tenga sin guardar.
    fn cambia_el_nombre(
        &mut self,
        raiz: &Path,
        de: &str,
        a: &str,
        clase: Clase,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        if de == a {
            return Ok(a.to_string());
        }
        if let Some(pega) = self.no_se_puede_tocar(&entera(raiz, de), cx) {
            return Err(pega);
        }
        let a = disco::renombra(raiz, de, a).map_err(|error| disco::porque(error, clase))?;
        let (antes, ahora) = (entera(raiz, de), entera(raiz, &a));
        for archivo in self.todos_los_archivos() {
            if let Some(ruta) = disco::mudada(&archivo.read(cx).ruta, &antes, &ahora) {
                archivo.update(cx, |archivo, cx| archivo.se_muda(ruta, window, cx));
            }
        }
        if let Some((rastreo, _)) = &self.rastreo {
            rastreo.update(cx, |rastreo, cx| rastreo.se_muda(&antes, &ahora, cx));
        }
        let abiertas = std::mem::take(&mut self.abiertas).into_iter();
        self.abiertas = abiertas.map(|carpeta| arbol::mudada(&carpeta, de, &a).unwrap_or(carpeta)).collect();
        self.guarda(cx);
        Ok(a)
    }

    /// Lo que no se puede mover ni borrar ahora mismo, y por qué.
    fn no_se_puede_tocar(&self, ruta: &Path, cx: &App) -> Option<String> {
        if let Some(suya) = self.memoria.proyectos.iter().find(|proyecto| disco::dentro(proyecto, ruta).is_some()) {
            let nombre = nombre_de(suya);
            return Some(t!("«{nombre}» es una de tus carpetas de Lup, con sus hilos. Antes, quítala de esa lista."));
        }
        let a_medias = |archivo: &Entity<_>| {
            let archivo: &crate::archivo::Archivo = archivo.read(cx);
            archivo.se_esta_guardando() && disco::dentro(&archivo.ruta, ruta).is_some()
        };
        let en_todos = self.rastreo.as_ref().is_some_and(|(rastreo, _)| rastreo.read(cx).esta_escribiendo());
        (en_todos || self.todos_los_archivos().iter().any(a_medias)).then(|| t!("Se está guardando. Prueba otra vez.").into())
    }

    /// Esc: lo que se estaba nombrando se queda como estaba.
    pub(super) fn deja_de_nombrar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let nombraba = self.lista.nombra.take().is_some();
        if nombraba {
            self.pinta_el_arbol();
            window.focus(&self.lista.foco, cx);
            cx.notify();
        }
        nombraba
    }

    // -----------------------------------------------------------------------------------------
    // Borrar

    /// Antes de preguntar se cuenta lo que hay dentro, que puede ser mucho.
    fn pide_borrar(&mut self, ruta: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(suya) = self.donde_se_mira().map(|raiz| entera(&raiz, ruta)) else { return };
        let raiz = self.donde_se_mira().unwrap_or_default();
        let en_otro_sitio = otro_lado::enlace_de_paso(&raiz, ruta).map(|carpeta| otro_lado::pega(ruta, &carpeta));
        if let Some(pega) = en_otro_sitio.or_else(|| self.no_se_puede_tocar(&suya, cx)) {
            return self.avisa(Notification::warning(pega), cx);
        }
        let cuenta = cx.background_spawn({
            let suya = suya.clone();
            async move { (Clase::de(&suya), disco::cuenta(&suya)) }
        });
        self.lista.cuenta = cx.spawn_in(window, async move |este, cx| {
            let (clase, cuenta) = cuenta.await;
            este.update_in(cx, |este, window, cx| este.pregunta_si_se_borra(&suya, clase, cuenta, window, cx)).ok();
        });
    }

    fn pregunta_si_se_borra(
        &mut self,
        ruta: &Path,
        clase: Clase,
        cuenta: Cuenta,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sin_guardar = self.sin_guardar_donde(|abierto| disco::dentro(abierto, ruta).is_some(), cx);
        let detalle = match que_se_corta(&[], &sin_guardar, 0, &[]) {
            Some(se_pierde) => t!("{se_pierde}\nLo guardado va a la papelera de Windows, y de ahí se puede recuperar."),
            None => t!("Va a la papelera de Windows, y de ahí se puede recuperar.").to_string(),
        };
        let titulo = t!("Borrar {}", disco::que_es(&nombre_de(ruta), clase, cuenta));
        let (este, ruta) = (cx.entity().downgrade(), ruta.to_path_buf());
        pregunta(titulo, detalle, t!("Mover a la papelera"), window, cx, move |window, cx| {
            este.update(cx, |este, cx| este.borra(&ruta, cuenta.ocupa, window, cx)).ok();
        });
    }

    fn borra(&mut self, ruta: &Path, ocupa: u64, window: &mut Window, cx: &mut Context<Self>) {
        let (ruta, ventana) = (ruta.to_path_buf(), sistema::asa(window));
        let raiz = self.donde_se_mira().unwrap_or_default();
        let manda = cx.background_spawn({
            let ruta = ruta.clone();
            async move { papelera::manda(&raiz, &ruta, ocupa, ventana) }
        });
        cx.spawn_in(window, async move |este, cx| {
            let hecho = manda.await;
            este.update_in(cx, |este, window, cx| match hecho {
                Ok(()) => este.ya_borrado(&ruta, window, cx),
                Err(porque) => {
                    let aviso = t!("No se ha borrado «{}», y sigue en su sitio. {porque}", nombre_de(&ruta));
                    este.avisa(Notification::error(aviso), cx);
                    este.ha_tocado_la_carpeta(window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn ya_borrado(&mut self, ruta: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let en_la_lista = self.lista.foco.contains_focused(window, cx);
        let raiz = self.donde_se_mira().unwrap_or_default();
        let se_va = |renglon: &Renglon| disco::dentro(&entera(&raiz, &renglon.ruta), ruta).is_some();
        if let Some(desde) = self.renglones.iter().position(se_va) {
            // Queda elegido el de después; si era el último, el de antes.
            let siguiente = self.renglones[desde..].iter().find(|renglon| !se_va(renglon));
            let vecino = siguiente.or_else(|| self.renglones.get(desde.checked_sub(1)?));
            self.lista.elegido = vecino.map(|renglon| renglon.ruta.clone());
        }
        self.quita_los_archivos(|abierto| disco::dentro(abierto, ruta).is_some(), window, cx);
        if let Some((rastreo, _)) = &self.rastreo {
            rastreo.update(cx, |rastreo, cx| rastreo.se_borra(ruta, cx));
        }
        if en_la_lista {
            window.focus(&self.lista.foco, cx);
        }
        self.ha_tocado_la_carpeta(window, cx);
    }

    // -----------------------------------------------------------------------------------------
    // Lo que se ve

    pub(super) fn lista_de_archivos(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let renglones = self.renglones.clone();
        let cuantos = renglones.len();
        let t = cx.t();
        let este = cx.entity().downgrade();
        let con_el_elegido = |que: fn(&mut Self, &str, &mut Window, &mut Context<Self>)| {
            move |este: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                if let Some(elegido) = este.lista.elegido.clone() {
                    que(este, &elegido, window, cx);
                }
            }
        };
        let cambia = con_el_elegido(Self::empieza_a_cambiar_el_nombre);
        let borra = con_el_elegido(Self::pide_borrar);
        div()
            .id("lista-de-archivos")
            .v_flex()
            .flex_1()
            .min_h_0()
            .track_focus(&self.lista.foco)
            // Mientras se escribe un nombre, las flechas y Supr son de lo que se escribe.
            .when(self.lista.nombra.is_none(), |caja| caja.key_context(LISTA))
            .on_action(cx.listener(Self::con_la_flecha))
            .on_action(cx.listener(Self::abre_lo_elegido))
            .on_action(cx.listener(move |este, _: &CambiaNombre, window, cx| cambia(este, window, cx)))
            .on_action(cx.listener(move |este, _: &Borra, window, cx| borra(este, window, cx)))
            // Pulsar donde no hay nada es elegir la carpeta entera. Si hay un renglón, ya lo dirá él, que va después.
            .capture_any_mouse_down(cx.listener(|este, _, _, cx| {
                este.lista.elegido = None;
                cx.notify();
            }))
            .children(self.de_que_copia(cx))
            .when(cuantos == 0 && (self.arbol.leido() || self.memoria.proyecto.is_none()), |caja| {
                caja.child(div().px_4().pt_2().text_sm().text_color(t.lana_tenue()).child(if self.memoria.proyecto.is_some() {
                    t!("En esta carpeta no hay nada.")
                } else {
                    t!("Elige una carpeta para ver lo que tiene.")
                }))
            })
            .child(
                uniform_list(
                    "archivos",
                    cuantos,
                    cx.processor(move |este, trozo: std::ops::Range<usize>, window, cx| {
                        trozo.filter_map(|ix| Some(este.renglon_de_archivo(renglones.get(ix)?, window, cx))).collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.lista.corre)
                .size_full()
                .px_2()
                .pb_2(),
            )
            .context_menu(move |menu, _, cx| Self::menu_de_la_lista(menu, &este, cx))
    }

    /// De lo que se ha pulsado con el botón derecho; donde no hay nada, de la carpeta entera.
    fn menu_de_la_lista(menu: PopupMenu, este: &WeakEntity<Self>, cx: &App) -> PopupMenu {
        let Some(taller) = este.upgrade() else { return menu };
        if taller.read(cx).donde_se_mira().is_none() {
            return menu;
        }
        let elegido = taller.read(cx).lista.elegido.clone();
        let hay_algo = elegido.is_some();
        let haz = |nombre: &'static str, icono: IconName, que: fn(&mut Self, &str, &mut Window, &mut Context<Self>)| {
            let (este, ruta) = (este.clone(), elegido.clone().unwrap_or_default());
            PopupMenuItem::new(nombre).icon(Icon::new(icono)).on_click(move |_, window, cx| {
                este.update(cx, |este, cx| que(este, &ruta, window, cx)).ok();
            })
        };
        menu.item(haz(t!("Archivo nuevo"), IconName::FilePlus, |este, ruta, window, cx| {
            este.empieza_a_crear(Clase::Archivo, ruta, window, cx);
        }))
        .item(haz(t!("Carpeta nueva"), IconName::FolderPlus, |este, ruta, window, cx| {
            este.empieza_a_crear(Clase::Carpeta, ruta, window, cx);
        }))
        .separator()
        .when(hay_algo, |menu| {
            menu.item(haz(t!("Cambiar el nombre"), IconName::PencilLine, Self::empieza_a_cambiar_el_nombre))
        })
        .item(haz(t!("Copiar la ruta"), IconName::Copy, |este, ruta, _, cx| {
            if let Some(raiz) = este.donde_se_mira() {
                al_portapapeles(entera(&raiz, ruta).display().to_string(), cx);
            }
        }))
        .item(haz(t!("Enseñar en el Explorador"), IconName::FolderOpen, |este, ruta, _, cx| {
            // En las pruebas saldría en la pantalla de quien esté trabajando.
            if let Some(raiz) = este.donde_se_mira().filter(|_| !cfg!(feature = "manejo")) {
                cx.reveal_path(&entera(&raiz, ruta));
            }
        }))
        .when(hay_algo, |menu| menu.separator().item(haz(t!("Borrar"), IconName::Trash, Self::pide_borrar).danger()))
    }

    fn renglon_de_archivo(&self, renglon: &Renglon, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        // El nombre cae donde los de las demás filas: el dibujo y su aire van por delante.
        let sangria = px(super::lateral::SANGRIA - 27. + 14. * renglon.nivel as f32);
        if let Some(nombra) = self.lista.nombra.as_ref().filter(|nombra| nombra.es_de(renglon)) {
            return renglon_por_nombrar(nombra, renglon, sangria, cx).into_any_element();
        }
        let ruta = renglon.ruta.clone();
        let abierta = if let Que::Carpeta { abierta } = renglon.que { Some(abierta) } else { None };
        let es_carpeta = abierta.is_some();
        let tocado = self.foto.as_ref().and_then(|foto| foto.marca(&ruta, es_carpeta));
        // En una carpeta solo se dice que dentro hay algo; en un archivo, qué le ha pasado.
        let color = match tocado {
            Some(repo::Estado::Nuevo) if !es_carpeta => t.azul_letra(),
            Some(repo::Estado::Choca) => t.grana(),
            Some(_) => t.lana(),
            None if renglon.aparte => t.lana_tenue(),
            None => t.lana_media(),
        };
        let elegido = self.lista.elegido.as_ref() == Some(&ruta);
        let con_el_teclado = elegido && self.lista.foco.is_focused(window) && window.last_input_was_keyboard();
        div()
            // Con su ruta y no con su número: si la lista cambia entre que se pulsa y se suelta, no se abre otro.
            .id(SharedString::from(ruta.clone()))
            .pulsable(renglon.nombre.clone())
            .h_flex()
            .w_full()
            .h(ALTO)
            .gap(px(6.))
            .pl(sangria)
            .pr_2()
            .rounded(crate::tema::esquina(7.))
            .border_1()
            .border_color(if con_el_teclado { t.azul() } else { transparent_black() })
            .cursor_pointer()
            .when(elegido, |fila| fila.bg(t.pulsado()))
            .when(!elegido, |fila| fila.hover(|fila| fila.bg(t.roce())))
            .child(Icon::new(icono_de(abierta)).xsmall().text_color(t.lana_tenue()))
            .child(div().flex_1().min_w_0().truncate().text_size(rems(0.94)).text_color(color).child(renglon.nombre.clone()))
            .when_some(tocado.filter(|_| !es_carpeta), |fila, estado| {
                fila.child(div().flex_none().text_xs().text_color(t.lana_tenue()).child(estado.nombre()))
            })
            .capture_any_mouse_down(cx.listener({
                let ruta = ruta.clone();
                move |este, _, _, _| este.lista.elegido = Some(ruta.clone())
            }))
            .on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                este.pulsa_un_renglon(&ruta, es_carpeta, clic, window, cx);
            }))
            .into_any_element()
    }

    /// Un clic enseña el archivo de paso y el teclado se queda en la lista; con dos, se pasa a escribir en él.
    fn pulsa_un_renglon(
        &mut self,
        ruta: &str,
        es_carpeta: bool,
        clic: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (primero, al_lado) = (clic.click_count() < 2, clic.modifiers().control);
        if es_carpeta {
            // El segundo de un doble clic desharía el primero.
            if primero {
                self.abre_o_cierra(ruta.to_string(), cx);
            }
            return;
        }
        let Some(raiz) = self.donde_se_mira() else { return };
        self.abre_archivo_en(entera(&raiz, ruta), None, al_lado, primero && !al_lado, window, cx);
        if primero {
            window.focus(&self.lista.foco, cx);
        }
    }
}

fn icono_de(abierta: Option<bool>) -> IconName {
    match abierta {
        Some(true) => IconName::ChevronDown,
        Some(false) => IconName::ChevronRight,
        None => IconName::File,
    }
}

fn renglon_por_nombrar(nombra: &Nombra, renglon: &Renglon, sangria: Pixels, cx: &App) -> impl IntoElement + use<> {
    let t = cx.t();
    let abierta = match renglon.que {
        Que::Carpeta { abierta } => Some(abierta),
        _ => (nombra.clase == Clase::Carpeta).then_some(false),
    };
    div()
        .relative()
        .h_flex()
        .w_full()
        .h(ALTO)
        .gap(px(6.))
        .pl(sangria + px(1.))
        .child(Icon::new(icono_de(abierta)).xsmall().text_color(t.lana_tenue()))
        .child(
            // Con la misma letra y en el mismo sitio que los demás nombres.
            div()
                .flex_1()
                .min_w_0()
                .ml(px(-5.))
                .px(px(4.))
                .rounded(crate::tema::esquina(5.))
                .border_1()
                .border_color(t.azul())
                .bg(t.hondo())
                .child(Input::new(&nombra.entrada).appearance(false).xsmall().h(px(24.)).px_0().text_size(rems(0.94))),
        )
        .children(nombra.pega.clone().map(|pega| {
            // Por encima de los de abajo, para que la lista no salte mientras se escribe.
            deferred(
                div()
                    .absolute()
                    .top(ALTO)
                    .left(sangria)
                    .right_0()
                    .px_2()
                    .py_1()
                    .rounded(crate::tema::esquina(7.))
                    .bg(t.realce())
                    .border_1()
                    .border_color(t.hebra_fuerte())
                    .text_sm()
                    .text_color(t.lana())
                    .child(pega),
            )
        }))
}

/// Hasta dónde se marca al ir a cambiar un nombre: en un archivo, lo de antes de la extensión, que casi nunca se toca.
fn lo_que_se_cambia(nombre: &str, clase: Clase) -> usize {
    let punto = nombre.rfind('.').filter(|punto| *punto > 0 && clase == Clase::Archivo);
    punto.unwrap_or(nombre.len())
}

#[cfg(test)]
mod pruebas {
    use super::lo_que_se_cambia;
    use crate::disco::Clase::{Archivo, Carpeta};

    #[test]
    fn al_cambiar_un_nombre_se_marca_lo_que_se_suele_cambiar() {
        for (nombre, clase, marcado) in [
            ("carta.css", Archivo, "carta"),
            ("copia.tar.gz", Archivo, "copia.tar"),
            (".env", Archivo, ".env"),
            ("LEEME", Archivo, "LEEME"),
            ("v1.2", Carpeta, "v1.2"),
            ("año.md", Archivo, "año"),
        ] {
            assert_eq!(&nombre[..lo_que_se_cambia(nombre, clase)], marcado);
        }
    }
}
