// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Donde empieza un hilo: con quién, en qué carpeta y qué hay que hacer.

mod comparar;
mod confianza;
mod copias;
mod donde_lo_dejaste;
mod ordenar;
mod pago;
mod sitio;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{
    Enter, Escape, IndentInline, InputEvent, MoveDown, MoveToNextWord, MoveUp, TextareaState,
};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::archivo::Punto;
use crate::ayuda::{Ayuda, Preparador};
use crate::clase::Clase;
use crate::claves::Claves;
use crate::conversacion::{
    Adjunto, Recado, Tecla, boton_de_modo, invita, modo_con, modo_para, pregunta_si_cabe, recupera,
};
use crate::cuentas::{Cuentas, Paso, Situacion};
use crate::edicion;
use crate::efectos::{self, Linea, SITIO_DEL_LOBO, Titular};
use crate::escribir::{self, Manda, Ordena, Pluma, ajuste};
use crate::flotante::{Junto, ancho_en_un_cuadro};
use crate::guardado::Gusto;
use crate::historial::{self, Vieja};
use crate::ias::{Ia, Instaladas};
use crate::idioma::{di, t};
use crate::listas::Listas;
use crate::modelos::{EL_DE_SIEMPRE, Uso};
use crate::motor::Capacidades;
use crate::piezas::{Pulsable as _, hace, nombre_de};
use crate::selector::{AvisoSelector, Cual, Para, Percha, Selector, colgador};
use crate::sugerencias::{Contexto, Elegido, Sugerencias, nombra, nombrado, pon_aparte};
use crate::tema::ConTintes as _;
use copias::AlEmpezar;
pub use donde_lo_dejaste::Chat;

/// Pone o quita la IA número tal de la fila, contando desde la izquierda.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = lup, no_json)]
pub struct PonIa(pub usize);

pub fn teclas() -> Vec<KeyBinding> {
    const NUMEROS: [&str; 9] = ["ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8", "ctrl-9"];
    NUMEROS.iter().enumerate().map(|(n, tecla)| KeyBinding::new(tecla, PonIa(n), Some("Lanzador"))).collect()
}

pub enum AvisoLanzador {
    /// Con cada una va el modelo y cuánto piensa. En copias, lo escrito sigue en el cuadro hasta que estén hechas.
    Empieza { ias: Vec<Gusto>, recado: Recado, en_copias: bool },
    Sigue(Vieja),
    /// Volver a ese chat y, si lo dice, dejarle escrito eso.
    Chat { id: u64, escribe: Option<String> },
    /// Ver lo que está sin guardar en esta carpeta.
    Cambios,
    Proyecto(PathBuf),
    OtraCarpeta,
    /// Abrir «Agentes»: por una, y empezando ya algo con ella.
    Conecta(Option<Ia>, Option<Paso>),
    /// Abrir «Agentes» por las claves.
    Claves,
    /// Que se abra ese archivo, nombrado en el cuadro, sin quitar el cuadro de delante.
    Archivo(PathBuf, Option<Punto>),
    /// Ha cambiado a quién o cómo se le manda, para recordarlo.
    Gustos,
}

pub struct Lanzador {
    pub proyecto: Option<PathBuf>,
    pub elegidas: Vec<Ia>,
    /// Con qué modelo se usa cada una y cuánto piensa, también las que ahora no están elegidas.
    pub gustos: Vec<Gusto>,
    /// Los que se han añadido para comparar, de las IA elegidas: valen para un encargo y no se guardan.
    ademas: Vec<Gusto>,
    pub modo: String,
    pub copias: AlEmpezar,
    /// Nunca se ha dicho en qué sitio se está, en Mr. Lup.
    estrena: bool,
    proyectos: Vec<PathBuf>,
    entrada: Entity<TextareaState>,
    /// Lo que dice el cuadro cuando está vacío.
    dice: SharedString,
    adjuntos: Vec<Adjunto>,
    /// La lista que sale al escribir «/» o «@».
    sugerencias: Entity<Sugerencias>,
    /// Lo que sale en gris, las flechas y los archivos nombrados.
    pluma: Entity<Pluma>,
    /// Lo escrito, ordenado antes de mandarlo.
    preparador: Entity<Preparador>,
    /// Lo que había elegido antes de usar el modelo que propone el lobo, que vale para un hilo y no más.
    antes_del_lobo: Option<Gusto>,
    /// Lo que había elegido en cada una antes de pagar con una clave, que también vale para un hilo y no más.
    antes_de_la_clave: Vec<Gusto>,
    /// La lista de uno de los botones, mientras está abierta.
    selector: Option<(Entity<Selector>, Subscription)>,
    /// Dónde está el cuadro de escribir: esa lista sale de su borde y no se pasa de sus lados, y según lo ancho que
    /// sea cabe más o menos en él.
    borde: Percha,
    tecla: Tecla,
    viejas: Vec<Vieja>,
    /// Se han pedido las conversaciones de Claude de otros días.
    viejas_abiertas: bool,
    linea: Entity<Linea>,
    titular: Entity<Titular>,
    /// Tiene que entrar con todo su movimiento: es lo primero que se ve de Lup, o se acaba de volver al principio.
    estreno: bool,
    /// Cuándo han llegado las conversaciones de otros días.
    llegaron: Option<Instant>,
    dudas: confianza::ConDudas,
    donde_quedo: donde_lo_dejaste::DondeQuedo,
    _oye: Subscription,
    _oye_sugerencias: Subscription,
    _oye_preparador: Subscription,
    _miran: [Subscription; 5],
}

impl EventEmitter<AvisoLanzador> for Lanzador {}

impl Focusable for Lanzador {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.entrada.focus_handle(cx)
    }
}

const VIEJAS: usize = 7;

/// Lo que tarda en aparecer lo que llega tarde, en segundos.
const FILA: f32 = 0.4;

impl Lanzador {
    pub fn nuevo(
        elegidas: Vec<Ia>,
        gustos: Vec<Gusto>,
        modo: String,
        borrador: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entrada = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 12)
                .submit_on_enter(true)
        });
        recupera(borrador, &entrada, window, cx);
        let _oye = cx.subscribe_in(&entrada, window, |este, _, suceso: &InputEvent, window, cx| match suceso {
            InputEvent::PressEnter { shift: false, .. } => este.empieza(window, cx),
            InputEvent::Change => {
                este.pellizca(cx);
                if este.a_medias(cx) {
                    este.olvida_donde_quedo(cx);
                }
                cx.notify();
            }
            _ => {}
        });
        let este = cx.weak_entity();
        let contexto = move |cx: &App| este.read_with(cx, |este, cx| este.para_la_lista(cx)).unwrap_or_default();
        let sugerencias = cx.new(|cx| Sugerencias::nueva(&entrada, contexto, cx));
        let _oye_sugerencias = cx.subscribe_in(&sugerencias, window, |este, _, elegido, window, cx| match elegido {
            Elegido::Ia(ia) => este.elige(*ia, window, cx),
            Elegido::Modo(modo) => este.pon_modo(modo, cx),
            Elegido::Modelo(valor) => {
                if let Some(ia) = este.la_que_elige_modelo(cx) {
                    let gusto = este.uso(ia).con_modelo(Some(valor.clone()), &este.sabe(ia, cx));
                    este.elige_gusto(&gusto, cx);
                }
            }
            Elegido::Ias(pide) => este.abre(None, pide, window, cx),
            // Se encierra un chat, y aquí aún no lo hay.
            Elegido::Encierra(_) => {}
            Elegido::Modelos(pide) => {
                if let Some(ia) = este.la_que_elige_modelo(cx) {
                    este.abre(Some(ia), pide, window, cx);
                }
            }
        });
        let este = cx.weak_entity();
        let carpeta = move |cx: &App| este.read_with(cx, |este, _| este.proyecto.clone()).ok().flatten();
        let pluma = cx.new(|cx| Pluma::nueva(&entrada, carpeta, cx));
        let preparador = cx.new(|_| Preparador::default());
        let _oye_preparador = cx.subscribe_in(&preparador, window, Self::oye_al_preparador);
        let linea = cx.new(|_| Linea::nueva(0, true));
        // Lo demás de la pantalla entra a su paso.
        cx.observe(&linea, |_, linea, cx| {
            if linea.read(cx).entrado() < 1. {
                cx.notify();
            }
        })
        .detach();
        cx.observe_global::<Clase>(Self::cambia_el_sitio).detach();
        Self {
            proyecto: None,
            elegidas,
            gustos,
            ademas: vec![],
            modo,
            copias: AlEmpezar::default(),
            estrena: Clase::puesta(cx).dicho.is_none(),
            proyectos: vec![],
            entrada,
            dice: "".into(),
            adjuntos: vec![],
            sugerencias,
            pluma,
            selector: None,
            borde: Percha::default(),
            tecla: Tecla::default(),
            viejas: vec![],
            viejas_abiertas: false,
            linea,
            titular: cx.new(|_| {
                Titular::nuevo(if edicion::es_mr() { t!("¿Qué máquina toca hoy?") } else { t!("¿Qué hacemos esta noche?") })
            }),
            estreno: true,
            llegaron: None,
            dudas: confianza::ConDudas::default(),
            donde_quedo: Default::default(),
            _oye,
            _oye_sugerencias,
            _oye_preparador,
            _miran: [
                cx.observe(&preparador, |_, _, cx| cx.notify()),
                cx.observe_global::<Ayuda>(|_, cx| cx.notify()),
                cx.observe_global::<Instaladas>(|este, cx| este.pide_listas(cx)),
                // Cada IA lleva en su botón el nombre de su modelo.
                cx.observe_global::<Listas>(|_, cx| cx.notify()),
                cx.observe_global::<Claves>(|_, cx| cx.notify()),
            ],
            preparador,
            antes_del_lobo: None,
            antes_de_la_clave: vec![],
        }
    }

    /// La línea nota cada letra, a la altura del cursor.
    fn pellizca(&mut self, cx: &mut Context<Self>) {
        let entrada = self.entrada.read(cx);
        let algo = !entrada.value().trim().is_empty() || !self.adjuntos.is_empty();
        let cursor = entrada.prepaint_caret_geometry().map(|sitio| f32::from(sitio.cursor_bounds().left()));
        self.linea.update(cx, |linea, cx| linea.escribe(cursor, algo, cx));
    }

    /// Que llegue todo desde fuera otra vez, como al abrir Lup.
    pub fn entra(&mut self, cx: &mut Context<Self>) {
        self.estreno = true;
        cx.notify();
    }

    /// Lo que hay en el cuadro, sin mandar.
    pub fn escrito(&self, cx: &App) -> String {
        self.entrada.read(cx).value().to_string()
    }

    /// Deja nombrado un archivo, o unas líneas suyas, junto a lo que ya hubiera escrito. No empieza nada.
    pub fn nombra(
        &mut self,
        ruta: &Path,
        lineas: Option<(usize, usize)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Lo mismo les llega a todas: si alguna no es Claude, se dice con palabras, que lo entienden todas.
        let a_claude = self.quienes(cx).iter().all(|ia| *ia == Ia::Claude);
        let dicho = nombra(ruta, lineas, self.proyecto.as_deref().unwrap_or(Path::new("")), a_claude);
        self.entrada.update(cx, |entrada, cx| pon_aparte(entrada, &dicho, window, cx));
    }

    /// Deja una petición ya escrita, sin mandarla. Si había algo a medias se queda, y la nueva va detrás.
    pub fn deja_escrito(&mut self, peticion: &str, window: &mut Window, cx: &mut Context<Self>) {
        let antes = self.escrito(cx);
        let junto = if antes.trim().is_empty() { peticion.into() } else { format!("{}\n\n{peticion}", antes.trim_end()) };
        self.entrada.update(cx, |entrada, cx| entrada.set_value(junto, window, cx));
        cx.notify();
    }

    pub fn imagenes(&self) -> usize {
        self.adjuntos.len()
    }

    /// Con algo escrito o adjunto, y sin mandar.
    pub fn a_medias(&self, cx: &App) -> bool {
        self.imagenes() > 0 || !self.escrito(cx).trim().is_empty()
    }

    /// En qué carpeta se trabaja y entre cuáles se puede elegir.
    pub fn pon_proyecto(&mut self, proyecto: Option<PathBuf>, proyectos: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.proyectos = proyectos;
        if self.proyecto != proyecto {
            self.sugerencias.update(cx, |lista, cx| lista.cierra(cx));
            self.selector = None;
        }
        self.proyecto = proyecto;
        self.mira_si_se_fia(cx);
        self.mira_si_hay_copias(cx);
        self.lee_viejas(cx);
        self.pide_listas(cx);
        cx.notify();
    }

    /// Lo que sabe hacer aquí cada una de las elegidas, para tenerlo antes de empezar.
    fn pide_listas(&self, cx: &mut Context<Self>) {
        let Some(proyecto) = &self.proyecto else { return };
        for ia in self.quienes(cx) {
            Listas::pide(ia, proyecto, false, cx);
        }
    }

    pub fn lee_viejas(&mut self, cx: &mut Context<Self>) {
        self.repasa_si_hay_copias(cx);
        let Some(proyecto) = self.proyecto.clone() else {
            self.viejas.clear();
            return;
        };
        let lee = cx.background_spawn({
            let proyecto = proyecto.clone();
            async move { historial::lista(&proyecto, VIEJAS) }
        });
        cx.spawn(async move |este, cx| {
            let viejas = lee.await;
            este.update(cx, |este, cx| {
                if este.proyecto.as_ref() == Some(&proyecto) {
                    if este.viejas.is_empty() && !viejas.is_empty() && !cx.reduce_motion() {
                        este.llegaron = Some(Instant::now());
                    }
                    este.viejas = viejas;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Lo que la lista de «/» y «@» necesita saber.
    fn para_la_lista(&self, cx: &App) -> Contexto {
        let con = self.quienes(cx);
        Contexto {
            carpeta: self.proyecto.clone(),
            ias: self.las_que_se_ofrecen(cx).into_iter().map(|(_, ia)| (ia, self.esta_elegida(ia))).collect(),
            otras: None,
            modo: self.modo.clone(),
            modos: self.sus_modos(cx),
            modelo: self.la_que_elige_modelo(cx).map(|ia| (ia, self.modelo_de(ia, cx))),
            encierro: None,
            con,
        }
    }

    fn mueve_la_eleccion(&mut self, paso: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.sugerencias.update(cx, |lista, cx| lista.mueve(paso, window, cx))
            || self.con_las_flechas(paso < 0, window, cx)
        {
            cx.stop_propagation();
        }
    }

    fn intro(&mut self, intro: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if intro.shift {
            return;
        }
        // El Intro que elige de la lista, si se queda apretado, no manda el mensaje.
        let repetida = !self.tecla.nueva(Instant::now());
        if repetida || (!intro.secondary && self.sugerencias.update(cx, |lista, cx| lista.intro(window, cx))) {
            cx.stop_propagation();
        }
    }

    fn tabulador(&mut self, _: &IndentInline, window: &mut Window, cx: &mut Context<Self>) {
        if self.selector.is_some() {
            return;
        }
        // El que elige de la lista, si se queda apretado, no se va del cuadro.
        let nueva = self.tecla.nueva(Instant::now());
        if nueva
            && !self.sugerencias.update(cx, |lista, cx| lista.tabulador(window, cx))
            && !self.pone_lo_gris(true, window, cx)
        {
            window.focus_next(cx);
        }
        cx.stop_propagation();
    }

    fn escapa(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.sugerencias.update(cx, |lista, cx| lista.escapa(window, cx))
            || self.pluma.update(cx, |pluma, cx| pluma.escapa(window, cx))
            || self.preparador.update(cx, |preparador, cx| preparador.olvida(cx))
        {
            cx.stop_propagation();
        }
    }

    /// Las elegidas que de verdad están en este ordenador, en el orden de siempre.
    fn quienes(&self, cx: &App) -> Vec<Ia> {
        Ia::TODAS
            .into_iter()
            .filter(|ia| self.esta_elegida(*ia) && *ia != Ia::Terminal && Instaladas::de(*ia, cx).is_some())
            .collect()
    }

    fn puede(&self, cx: &App) -> bool {
        let puede = self.proyecto.is_some() && !self.quienes(cx).is_empty() && self.copias.en_ello().is_none();
        puede && !self.dudas.hay() && self.deja_el_sitio()
    }

    fn empieza(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Instaladas::asegura(cx);
        if !self.puede(cx) {
            return;
        }
        let cuantas = self.cuantos(cx);
        if self.copias.hay_que_esperar(cuantas, self.proyecto.as_deref()) {
            return cx.notify();
        }
        let texto = self.entrada.read(cx).value().trim().to_string();
        let recado = Recado { texto, adjuntos: self.adjuntos.clone() };
        // La que solo explica no se compara ni necesita copia: no toca la carpeta.
        let ias = if self.solo_explica() {
            self.quienes(cx).into_iter().map(|ia| Gusto::de(ia, &self.gustos)).collect()
        } else {
            self.los_que_van(cx)
        };
        let en_copias = !self.solo_explica() && self.copias.van(cuantas, self.proyecto.as_deref());
        if en_copias {
            self.va_por(if cuantas > 1 { t!("Preparando las copias") } else { t!("Preparando la copia") }.into(), cx);
        } else {
            self.vacia(window, cx);
        }
        self.titular.update(cx, |titular, cx| titular.vuela(cx));
        cx.emit(AvisoLanzador::Empieza { ias, recado, en_copias });
    }

    fn elige(&mut self, ia: Ia, window: &mut Window, cx: &mut Context<Self>) {
        // Ahí solo vale Claude: no se quita ni se pone ninguna.
        if self.solo_explica() {
            return;
        }
        if self.elegidas.contains(&ia) {
            self.elegidas.retain(|otra| *otra != ia);
            self.ademas.retain(|gusto| gusto.ia != ia);
        } else {
            self.elegidas.push(ia);
        }
        // Puede haberse ido el botón del que colgaba la lista.
        if self.abierta(cx).is_some_and(|cual| !self.tiene_boton(cual, cx)) {
            self.cierra(window, cx);
        }
        self.pide_listas(cx);
        cx.emit(AvisoLanzador::Gustos);
        cx.notify();
    }

    /// Recién conectada, se empieza con ella.
    pub fn solo_con(&mut self, ia: Ia, cx: &mut Context<Self>) {
        self.elegidas = vec![ia];
        self.ademas.clear();
        self.pide_listas(cx);
        cx.emit(AvisoLanzador::Gustos);
        cx.notify();
    }

    fn pon_la_numero(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ia) = Instaladas::cuales(cx).get(n) {
            self.elige(*ia, window, cx);
        }
    }

    fn uso(&self, ia: Ia) -> Uso {
        Uso::sin_empezar(Gusto::de(ia, &self.gustos))
    }

    fn sabe(&self, ia: Ia, cx: &App) -> Arc<Capacidades> {
        let propias = self.proyecto.as_deref().and_then(|carpeta| Listas::de(ia, carpeta, cx)).unwrap_or_default();
        Claves::sabe(ia, Gusto::de(ia, &self.gustos).clave_de.as_deref(), propias, cx)
    }

    /// El nombre del modelo con el que va, para su botón.
    fn modelo_de(&self, ia: Ia, cx: &App) -> String {
        self.uso(ia).nombre(&self.sabe(ia, cx)).unwrap_or_else(|| di(EL_DE_SIEMPRE).into())
    }

    /// A cuál se lo cambia «/modelo»: a la primera de las elegidas que tenga ese botón.
    fn la_que_elige_modelo(&self, cx: &App) -> Option<Ia> {
        self.proyecto.as_ref()?;
        self.quienes(cx).into_iter().next()
    }

    /// Lo que enseña cada lista.
    fn para_elegir(&self, cual: Cual, cx: &App) -> Option<Para> {
        Some(match cual {
            Cual::Modelo(ia) => Para::Modelo { uso: self.uso(ia), carpeta: self.proyecto.clone()?, en_un_chat: false },
            Cual::Comparar => Para::Comparar { van: self.los_que_van(cx), carpeta: self.proyecto.clone()? },
            Cual::Quien => Para::Quien(self.elegidas.clone()),
            Cual::Modo => Para::Modo { puesto: self.modo.clone(), entre: self.sus_modos(cx) },
            Cual::Carpeta => Para::Carpeta { entre: self.proyectos.clone(), esta: self.proyecto.clone() },
            // Eso es seguir un chat, y aquí aún no hay ninguno.
            Cual::Otras => return None,
        })
    }

    fn tiene_boton(&self, cual: Cual, cx: &App) -> bool {
        match cual {
            Cual::Modelo(ia) => self.esta_elegida(ia),
            Cual::Comparar => !self.solo_explica() && !self.quienes(cx).is_empty(),
            Cual::Modo => !self.sus_modos(cx).is_empty(),
            Cual::Quien | Cual::Carpeta => true,
            Cual::Otras => false,
        }
    }

    /// Qué lista está abierta.
    fn abierta(&self, cx: &App) -> Option<Cual> {
        self.selector.as_ref().map(|(selector, _)| selector.read(cx).cual())
    }

    /// Dónde cuelga la lista abierta, si es la de ese botón.
    fn percha(&self, de: impl Into<Cual>, cx: &App) -> Option<Percha> {
        self.selector.as_ref()?.0.read(cx).percha(de.into())
    }

    /// El botón abre su lista, con `pide` ya buscado, y si ya es la suya la que está abierta, la cierra.
    fn abre(&mut self, cual: impl Into<Cual>, pide: &str, window: &mut Window, cx: &mut Context<Self>) {
        let cual = cual.into();
        let estaba = self.abierta(cx) == Some(cual);
        self.cierra(window, cx);
        let Some(para) = self.para_elegir(cual, cx).filter(|_| !estaba) else { return };
        let selector = cx.new(|cx| Selector::nuevo(para, pide, window, cx));
        let oye = cx.subscribe_in(&selector, window, Self::oye_al_selector);
        self.selector = Some((selector, oye));
        self.sugerencias.update(cx, |lista, cx| lista.cierra(cx));
        cx.notify();
    }

    fn cierra(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((selector, _)) = self.selector.take() else { return };
        // Si el teclado ya se ha ido a otra parte, allí se queda.
        if selector.focus_handle(cx).is_focused(window) {
            self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
        }
        cx.notify();
    }

    /// La lista abierta, por debajo de su botón.
    fn selector_abierto(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (selector, _) = self.selector.as_ref()?;
        let para = self.para_elegir(selector.read(cx).cual(), cx)?;
        let cuadro = self.borde.sitio()?;
        Selector::flota(selector, para, |boton| Junto::al_cuadro(boton, cuadro), cx)
    }

    fn oye_al_selector(
        &mut self,
        _: &Entity<Selector>,
        aviso: &AvisoSelector,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match aviso {
            AvisoSelector::Marca(ia) => return self.elige(*ia, window, cx),
            AvisoSelector::Piensa(gusto) => return self.elige_gusto(gusto, cx),
            AvisoSelector::Modelo(gusto) => self.elige_gusto(gusto, cx),
            AvisoSelector::Otro(gusto) => {
                if let Some(Cual::Modelo(de)) = self.abierta(cx) {
                    self.cambia_por(de, gusto, cx);
                }
            }
            AvisoSelector::Compara(gusto) => self.compara_con(gusto, cx),
            // Sigue abierta: los modelos entre los que se elige son otros.
            AvisoSelector::Paga(gusto) => return self.paga_con(gusto, cx),
            AvisoSelector::Claves => cx.emit(AvisoLanzador::Claves),
            AvisoSelector::Conecta(ia, paso) => cx.emit(AvisoLanzador::Conecta(*ia, *paso)),
            AvisoSelector::Modo(modo) => self.pon_modo(modo, cx),
            AvisoSelector::Carpeta(ruta) => cx.emit(AvisoLanzador::Proyecto(ruta.clone())),
            AvisoSelector::OtraCarpeta => cx.emit(AvisoLanzador::OtraCarpeta),
            // Seguir con otra solo se ofrece en un chat.
            AvisoSelector::SigueCon(_) | AvisoSelector::Cierra => {}
        }
        self.cierra(window, cx);
    }

    /// Lo elige la persona: se queda para la próxima vez, aunque antes hubiera puesto otro el lobo.
    fn elige_gusto(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        self.antes_del_lobo = None;
        self.pon_gusto(gusto, cx);
    }

    fn pon_gusto(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        self.gustos.retain(|otro| otro.ia != gusto.ia);
        self.gustos.push(gusto.clone());
        cx.emit(AvisoLanzador::Gustos);
        cx.notify();
    }

    fn pon_modo(&mut self, modo: &str, cx: &mut Context<Self>) {
        self.modo = modo.to_string();
        cx.emit(AvisoLanzador::Gustos);
        cx.notify();
    }

    fn suelta(&mut self, rutas: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        for ruta in rutas.paths() {
            match Adjunto::de_archivo(ruta) {
                Some(imagen) => self.adjuntos.push(imagen),
                None => {
                    let dicho = format!("{} ", nombrado(&ruta.to_string_lossy().replace('\\', "/")));
                    self.entrada.update(cx, |entrada, cx| entrada.insert(dicho, window, cx));
                }
            }
        }
        cx.notify();
    }

    /// Una IA de la fila. Las elegidas van encendidas, con su modelo detrás: su nombre la quita y su modelo lo cambia.
    fn una(&self, n: usize, ia: Ia, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let elegida = self.esta_elegida(ia);
        let que = if elegida { t!("Quitar") } else { t!("Añadir") };
        let luz = div().absolute().left(px(8.)).right(px(8.)).bottom_0().h(px(1.5)).bg(t.azul());
        let nombre = ajuste(("ia", n), elegida, cx)
            .child(ia.nombre())
            .toggled(elegida)
            .accessibility_label(ia.nombre())
            .tooltip(t!("{que} a {} (Ctrl {})", ia.nombre(), n + 1))
            .on_click(cx.listener(move |este, _, window, cx| este.elige(ia, window, cx)));
        let nombre = div().relative().flex_none().child(nombre).when(elegida, |nombre| nombre.child(luz));
        if !elegida {
            return nombre.opacity(0.75).into_any_element();
        }
        let (percha, por_uso) = (self.percha(Some(ia), cx), self.por_uso(ia, cx));
        let modelo = ajuste(("modelo-de", n), false, cx)
            .label(self.modelo_de(ia, cx))
            .children(self.uso(ia).nivel(&self.sabe(ia, cx)).map(|nivel| div().opacity(0.7).child(nivel)))
            .children(por_uso.is_some().then(|| div().text_xs().text_color(t.azul_letra()).child(t!("Por uso"))))
            .child(Icon::new(IconName::ChevronDown).size(px(13.)).text_color(t.lana_tenue()))
            .aria_expanded(percha.is_some())
            .when(percha.is_none(), |boton| boton.tooltip(por_uso.unwrap_or_else(|| t!("Cambiar el modelo y cuánto piensa").into())))
            .disabled(self.proyecto.is_none())
            .on_click(cx.listener(move |este, _, window, cx| este.abre(Some(ia), "", window, cx)));
        div().h_flex().flex_none().child(nombre).child(colgador(percha, modelo)).into_any_element()
    }

    fn quien(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let percha = self.percha(None, cx);
        let todas = ajuste("mas-ia", false, cx)
            .icon(Icon::new(IconName::Plus))
            .accessibility_label(t!("Otra IA"))
            .aria_expanded(percha.is_some())
            .when(percha.is_none(), |boton| boton.tooltip(t!("Otra IA")))
            .on_click(cx.listener(|este, _, window, cx| este.abre(None, "", window, cx)));
        div()
            .h_flex()
            .flex_wrap()
            .justify_end()
            .children(self.las_que_se_ofrecen(cx).into_iter().map(|(n, ia)| self.una(n, ia, cx)))
            .when(!self.solo_explica(), |fila| {
                let fila = fila.children(self.los_de_mas(cx));
                let fila = fila.when(Instaladas::se_sabe(cx), |fila| fila.child(colgador(percha, todas)));
                fila.children(self.boton_de_comparar(cx))
            })
    }

    fn pon_la_invitacion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cabe = self.borde.sitio().map_or(Pixels::MAX, |linea| linea.size.width - px(SITIO_DEL_LOBO));
        let con_agentes = self.quienes(cx).iter().any(|ia| !self.sabe(*ia, cx).agentes.is_empty());
        let pide = if edicion::es_mr() { t!("Pon la IP, o pega lo que te ha salido") } else { t!("Pide algo, o arrastra un archivo") };
        let dice = if self.solo_explica() {
            pregunta_si_cabe(pide, cabe, |texto| ancho_en_un_cuadro(texto, window))
        } else {
            invita(pide, con_agentes, cabe, |texto| ancho_en_un_cuadro(texto, window))
        };
        if self.dice != dice {
            self.dice = dice.clone();
            self.entrada.update(cx, |entrada, cx| entrada.set_placeholder(dice, window, cx));
        }
    }

    fn cuadro(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let cuantas = self.cuantos(cx);
        let algo = !self.entrada.read(cx).value().trim().is_empty() || !self.adjuntos.is_empty();
        let (nombre, dice) = match self.copias.en_ello() {
            Some(en_ello) => (en_ello.to_string(), Some(en_ello.to_string())),
            None if cuantas > 1 => (t!("Empezar con {cuantas}"), Some(t!("Empezar con {cuantas}"))),
            None => (t!("Empezar").into(), algo.then(|| t!("Intro").to_string())),
        };
        let este = cx.entity().downgrade();
        let pega = move |cosa: &ClipboardItem, _: &mut Window, cx: &mut App| {
            este.update(cx, |este, cx| {
                let imagenes = Adjunto::del_portapapeles(cosa);
                let hay = !imagenes.is_empty();
                este.adjuntos.extend(imagenes);
                cx.notify();
                hay
            })
            .unwrap_or(false)
        };
        let adjuntos = (!self.adjuntos.is_empty()).then(|| {
            div().h_flex().flex_wrap().gap_2().pb_2().children(self.adjuntos.iter().enumerate().map(|(ix, adjunto)| {
                adjunto.miniatura(ix).cursor_pointer().on_click(cx.listener(move |este, _, _, cx| {
                    if ix < este.adjuntos.len() {
                        este.adjuntos.remove(ix);
                        cx.notify();
                    }
                }))
            }))
        });
        let manda = Manda {
            explica: nombre.clone().into(),
            nombre: nombre.into(),
            dice: dice.map(Into::into),
            puede: self.puede(cx),
        };
        let este = cx.entity().downgrade();
        let texto = escribir::texto(&self.entrada).disabled(self.copias.en_ello().is_some()).on_paste(pega);
        let texto = texto.on_token_click(move |pulsada, _, cx| {
            este.update(cx, |este, cx| este.abre_el_nombrado(pulsada.token(), cx)).ok();
        });
        let empieza = cx.listener(|este, _, window, cx| este.empieza(window, cx));
        div().v_flex().children(adjuntos).child(manda.renglon(texto, &self.linea, empieza, cx))
    }

    /// Dónde, cuánta mano y con quién: debajo de la línea.
    fn los_ajustes(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let modo = self.tiene_boton(Cual::Modo, cx).then(|| {
            let percha = self.percha(Cual::Modo, cx);
            let boton = boton_de_modo(&self.modo, percha.is_some(), cx)
                .on_click(cx.listener(|este, _, window, cx| este.abre(Cual::Modo, "", window, cx)));
            colgador(percha, boton).flex_none()
        });
        let izquierda = div().h_flex().min_w_0().ml(px(-8.)).child(self.donde(cx)).children(modo).children(self.botones_de_ordenar(cx));
        escribir::ajustes(cx).justify_between().child(izquierda).child(self.quien(cx))
    }

    fn donde(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        const EXPLICA: &str = "En qué carpeta trabaja";
        let percha = self.percha(Cual::Carpeta, cx);
        let nombre = self.proyecto.as_deref().map_or(t!("Elige una carpeta").into(), nombre_de);
        // En una columna estrecha cede el nombre de la carpeta, y no cuánta mano se le da.
        let boton = ajuste("donde", true, cx)
            .flex_initial()
            .min_w_0()
            .child(div().max_w(px(260.)).truncate().child(nombre))
            .accessibility_label(di(EXPLICA))
            .aria_expanded(percha.is_some())
            .when(percha.is_none(), |boton| boton.tooltip(di(EXPLICA)))
            .on_click(cx.listener(|este, _, window, cx| este.abre(Cual::Carpeta, "", window, cx)));
        colgador(percha, boton).flex().min_w_0()
    }

    /// Una sola línea de aviso, la que más importe.
    fn aviso(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(pregunta) = self.pregunta_el_sitio(cx) {
            return Some(pregunta);
        }
        let t = cx.t();
        let quienes = self.quienes(cx);
        let fila = div().h_flex().flex_wrap().gap_2().text_sm().text_color(t.lana_tenue());
        // En una columna estrecha sigue en la línea de abajo en vez de salirse.
        let frase = |texto: SharedString| div().flex_1().min_w(px(240.)).child(texto);
        if !Instaladas::se_sabe(cx) {
            return None;
        }
        if self.proyecto.is_none() {
            return Some(
                fila.child(t!("Lo primero es decir en qué carpeta se trabaja."))
                    .child(
                        Button::new("primera").primary()
                            .small()
                            .label(t!("Elegir carpeta"))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoLanzador::OtraCarpeta))),
                    )
                    .into_any_element(),
            );
        }
        if quienes.is_empty() {
            if !self.elegidas.is_empty() || Instaladas::cuales(cx).is_empty() {
                let falta = t!("Conecta una IA para empezar. Vale con la cuenta que ya tengas.");
                let boton = Button::new("conecta").primary().small().label(t!("Conectar una IA"));
                let boton = boton.on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoLanzador::Conecta(None, None))));
                return Some(fila.child(boton).child(frase(falta.into())).into_any_element());
            }
            return Some(fila.child(frase(t!("Elige con quién empezar.").into())).into_any_element());
        }
        // Se sabe antes de mandar nada: mejor entrar ahora que después de haberlo escrito todo.
        let con_cuenta = |ia: &Ia| Gusto::de(*ia, &self.gustos).clave_de.is_none();
        let falta = |ia: &Ia| con_cuenta(ia) && Cuentas::como_esta(*ia, cx) == Situacion::FaltaEntrar;
        if let Some(ia) = quienes.iter().copied().find(falta) {
            let boton = Button::new("entra").small().outline().label(t!("Entrar"));
            let boton = boton.on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(AvisoLanzador::Conecta(Some(ia), Some(Paso::Entra)));
            }));
            let falta = t!("Falta entrar en {} con tu cuenta.", ia.nombre());
            let con_clave = self.o_con_la_de_windows(ia, cx);
            return Some(fila.child(frase(falta.into())).child(boton).children(con_clave).into_any_element());
        }
        if let Some(dicho) = no_lo_siguen(&self.modo, &quienes) {
            return Some(fila.child(frase(dicho.into())).into_any_element());
        }
        let prestada = quienes.contains(&Ia::Claude) && Instaladas::de(Ia::Claude, cx).is_some_and(|e| e.prestada);
        prestada.then(|| {
            fila.child(frase(t!("Claude usa ahora el programa que trae VS Code. Si quitas VS Code, se va con él.").into()))
                .child(
                    Button::new("aparte")
                        .small()
                        .outline()
                        .label(t!("Instalarlo aparte"))
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.emit(AvisoLanzador::Conecta(Some(Ia::Claude), Some(Paso::Instala)));
                        })),
                )
                .into_any_element()
        })
    }

    /// Las de Claude de otros días. Están recogidas en una frase hasta que se piden: la noche se ve entera.
    fn seguir(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.viejas.is_empty() {
            return None;
        }
        let (t, abiertas) = (cx.t(), self.viejas_abiertas);
        let se_ve = self.llegaron.map_or(1., |llegaron| efectos::frena(llegaron.elapsed().as_secs_f32() / FILA));
        let boton = ajuste("viejas", false, cx)
            .ml(px(-8.))
            .child(t!("Seguir una conversación de Claude"))
            .child(Icon::new(if abiertas { IconName::ChevronDown } else { IconName::ChevronRight }).size(px(13.)))
            .aria_expanded(abiertas)
            .on_click(cx.listener(|este, _, _, cx| {
                este.viejas_abiertas = !este.viejas_abiertas;
                cx.notify();
            }));
        let filas = abiertas.then(|| {
            self.viejas.iter().enumerate().map(|(ix, vieja)| {
                let cuando = vieja.cuando.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let vieja = vieja.clone();
                div()
                    .id(("vieja", ix))
                    .pulsable(vieja.titulo.clone())
                    .h_flex()
                    .gap_4()
                    .h(px(34.))
                    .max_w(px(720.))
                    .cursor_pointer()
                    .text_color(t.lana_media())
                    .hover(|fila| fila.text_color(t.lana()))
                    .child(div().min_w_0().truncate().child(vieja.titulo.clone()))
                    .child(div().flex_none().text_sm().text_color(t.lana_tenue()).child(hace(cuando)))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(AvisoLanzador::Sigue(vieja.clone()))))
            })
        });
        Some(div().v_flex().items_start().opacity(se_ve).child(boton).children(filas.into_iter().flatten()).into_any_element())
    }
}

impl Lanzador {
    /// De abajo arriba: los ajustes, la línea, el titular y, si hay algo que decir, encima. Lo demás es la noche.
    fn portada(&mut self, cx: &mut Context<Self>) -> Div {
        let entrado = efectos::frena((self.linea.read(cx).entrado() - 0.3) / 0.6);
        div()
            .v_flex()
            .justify_end()
            .w_full()
            .min_h_full()
            .px(relative(0.03))
            .pt_8()
            .pb_3()
            .gap_4()
            .child(
                div()
                    .v_flex()
                    .gap_3()
                    .opacity(entrado)
                    .map(|encima| match self.dudas.duda() {
                        // Lo primero es contestar: lo demás puede esperar.
                        Some(duda) => encima.child(duda),
                        None => encima
                            .map(|encima| match self.donde_lo_dejaste(cx) {
                                Some(lineas) => encima.child(lineas),
                                None => encima.children(self.seguir(cx)),
                            })
                            .children(self.aviso(cx)),
                    })
                    .children(self.no_se_ha_ordenado(cx)),
            )
            .child(Titular::en_su_sitio(&self.titular, cx))
            .child(colgador(Some(self.borde.clone()), self.cuadro(cx)))
            .child(div().v_flex().gap_1().mt(px(-14.)).opacity(entrado).child(self.los_ajustes(cx)).children(self.las_copias(cx)))
    }

}

/// Lo elegido no lo siguen todas: que nadie crea que sí.
fn no_lo_siguen(modo: &str, quienes: &[Ia]) -> Option<String> {
    let que = di(modo_con(modo).1);
    let preguntan: Vec<&str> =
        quienes.iter().filter(|ia| modo_para(**ia, modo) != modo).map(|ia| ia.nombre()).collect();
    let hacen = match preguntan.len() {
        0 => return None,
        1 => t!("no sabe hacer eso: pregunta antes"),
        _ => t!("no saben hacer eso: preguntan antes"),
    };
    Some(t!("Has elegido «{que}», y {} {hacen}.", preguntan.join(t!(" y "))))
}

impl Render for Lanzador {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let algo = !self.entrada.read(cx).value().trim().is_empty() || !self.adjuntos.is_empty();
        self.linea.update(cx, |linea, _| linea.hay_algo(algo));
        if std::mem::take(&mut self.estreno) {
            self.linea.update(cx, |linea, cx| linea.entra(cx));
            self.titular.update(cx, |titular, cx| titular.entra(cx));
        }
        self.llegaron = self.llegaron.filter(|llegaron| llegaron.elapsed().as_secs_f32() < FILA);
        if self.llegaron.is_some() {
            window.request_animation_frame();
        }
        let selector = self.selector_abierto(cx);
        self.pon_la_invitacion(window, cx);
        let portada = self.portada(cx);
        div()
            .id("lanzador")
            .key_context("Lanzador")
            .size_full()
            .overflow_y_scroll()
            .on_action(cx.listener(|este, PonIa(n): &PonIa, window, cx| este.pon_la_numero(*n, window, cx)))
            .on_drop(cx.listener(Self::suelta))
            .capture_action(cx.listener(|este, _: &MoveUp, window, cx| este.mueve_la_eleccion(-1, window, cx)))
            .capture_action(cx.listener(|este, _: &MoveDown, window, cx| este.mueve_la_eleccion(1, window, cx)))
            .capture_action(cx.listener(Self::intro))
            .capture_action(cx.listener(Self::tabulador))
            .capture_action(cx.listener(|este, _: &MoveToNextWord, window, cx| {
                if este.pone_lo_gris(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|este, _: &Ordena, _, cx| este.que_lo_ordene(cx)))
            .capture_action(cx.listener(|este, _: &Escape, window, cx| este.escapa(window, cx)))
            .on_key_up(cx.listener(|este, _, _, _| este.tecla.suelta()))
            .child(portada)
            .child(self.sugerencias.clone())
            .child(self.pluma.clone())
            .children(selector)
    }
}


#[cfg(test)]
mod pruebas {
    use super::no_lo_siguen;
    use crate::ias::Ia;

    #[test]
    fn se_dice_quien_no_sigue_lo_que_se_ha_elegido() {
        let dice = |modo, quienes: &[Ia]| no_lo_siguen(modo, quienes).unwrap_or_default();
        let (claude, copilot, antigravity) = (Ia::Claude, Ia::Copilot, Ia::Antigravity);
        assert_eq!(dice("plan", &[claude, copilot]), "Has elegido «Solo planea», y Copilot no sabe hacer eso: pregunta antes.");
        assert_eq!(dice("plan", &[copilot]), "Has elegido «Solo planea», y Copilot no sabe hacer eso: pregunta antes.");
        assert_eq!(
            dice("acceptEdits", &[copilot, Ia::Grok, antigravity]),
            "Has elegido «Edita sin preguntar», y Copilot y Grok no saben hacer eso: preguntan antes."
        );
        // Que no pregunten nada vale para todas: contesta Lup.
        assert_eq!(dice("bypassPermissions", &[claude, copilot, antigravity]), "");
        // Antigravity sí sabe planear, y editar sin preguntar.
        assert_eq!(dice("plan", &[claude, antigravity]), "");
        // Lo de siempre no hay que explicarlo, ni un botón que no está.
        assert_eq!(dice("default", &[claude, copilot, antigravity]), "");
        assert_eq!(dice("plan", &[antigravity]), "");
    }
}
