// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El taller: la ventana entera. Sabe qué hilos hay, dónde está cada cosa en la mesa y qué se
//! guarda de una vez para otra.

mod archivos;
mod arreglalo;
mod ayuda;
mod confianza;
mod barra;
mod choques;
mod clase;
mod comparar;
mod copias;
mod cuentas;
mod cual_es;
mod discord;
mod donde;
mod escritorios;
mod esquema;
mod foco;
mod huecos;
mod lateral;
mod letra;
mod lo_dicho;
mod largos;
mod movil;
mod pestanas;
mod preguntar;
mod principio;
mod rastreo;
mod repetidas;
mod revisar;
mod segundo_plano;
mod sin_ti;
mod te_necesita;
mod tu_sistema;
mod visor;

pub use clase::VeClase;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::input::InputState;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::{StyledExt as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::arbol::{Arbol, Renglon};
use crate::archivo::{Archivo, AvisoArchivo, Punto};
use crate::ayuda::{Ayuda, PanelAyuda};
use crate::cambios::{AvisoCambios, Cambios, Revision};
use crate::clase::Clase;
use crate::claves::Claves;
use crate::capas::{self, esta_delante};
use crate::conversacion::{Aparte, AvisoHilo, Conversacion, Hoja, Recado, modo_para, modos};
use crate::copias::{Copia, Copias};
use crate::cuentas::Agentes;
use crate::dicho::Leido;
use crate::discord::Discord;
use crate::esquema::Esquema;
use crate::gasto;
use crate::guardado::{self, Cuaderno, EscritorioGuardado, Gusto, HiloGuardado, HuecoGuardado, Memoria, Tema};
use crate::duna::{Ambiente, Duna};
use crate::efectos::{Crestas, Regla};
use crate::escribir::Dichos;
use crate::hilo::Estado;
use crate::historial::Vieja;
use crate::ias::{Ia, Instaladas};
use crate::idioma::{Idioma, t};
use crate::lanzador::{AvisoLanzador, Lanzador};
use crate::letra::PanelLetra;
use crate::lleno::Tope;
use crate::mesa::{self, Donde, ESCRITORIOS, Mesa, reparte};
use crate::motor::Limite;
use crate::paleta::{AvisoPaleta, Eleccion, Paleta};
use crate::pestanas::{Juntos, Pestanas};
use crate::piezas::{ahora, asa};
use crate::rastreo::Rastreo;
use crate::repo::{self, Foto};
use crate::selector::Selector;
use crate::tema::{self, ConTintes as _, Tintes};
use crate::terminal::{AvisoTerminal, Terminal};
use crate::tu_sistema::PanelSistema;
use crate::ventana::Ventana;
use crate::visor::Visor;
use archivos::Lista;
use comparar::Comparar;
use copias::EnMarcha;
use escritorios::{Agranda, AlEscritorio, Manda};
pub use foco::Foco;
use letra::LetraDeSiempre;
use pestanas::{PestanaAnterior, PestanaSiguiente, Tira};
use repetidas::Repetidas;

actions!(
    lup,
    [
        AlPrincipio,
        Escapa,
        HiloNuevo,
        TerminalNuevo,
        AbrePaleta,
        BuscaArchivo,
        BuscaEnTodos,
        CierraHueco,
        MuestraLateral,
        VeCambios,
        VeEsquema,
        VeMemoria,
        Siguiente,
        Anterior,
        AlQueEspera,
        LetraMas,
        LetraMenos,
        MueveDerecha,
        MueveIzquierda,
    ]
);

/// Ir al hueco número tal, contando desde la izquierda.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = lup, no_json)]
pub struct Hueco(pub usize);

pub fn teclas() -> Vec<KeyBinding> {
    let mut teclas = vec![
        KeyBinding::new("alt-home", AlPrincipio, None),
        KeyBinding::new("escape", Escapa, Some("Lup")),
        KeyBinding::new("ctrl-k", AbrePaleta, None),
        KeyBinding::new("ctrl-shift-p", AbrePaleta, None),
        KeyBinding::new("ctrl-p", BuscaArchivo, None),
        KeyBinding::new("ctrl-shift-f", BuscaEnTodos, None),
        KeyBinding::new("ctrl-n", HiloNuevo, None),
        KeyBinding::new("ctrl-shift-n", HiloNuevo, None),
        KeyBinding::new("ctrl-shift-t", TerminalNuevo, None),
        KeyBinding::new("ctrl-w", CierraHueco, None),
        KeyBinding::new("ctrl-shift-w", CierraHueco, None),
        KeyBinding::new("ctrl-b", MuestraLateral, None),
        KeyBinding::new("ctrl-shift-b", MuestraLateral, None),
        KeyBinding::new("ctrl-shift-g", VeCambios, None),
        KeyBinding::new("ctrl-shift-e", VeEsquema, None),
        KeyBinding::new("ctrl-tab", Siguiente, None),
        KeyBinding::new("ctrl-shift-tab", Anterior, None),
        KeyBinding::new("ctrl-j", AlQueEspera, None),
        KeyBinding::new("ctrl-shift-j", AlQueEspera, None),
        KeyBinding::new("ctrl-+", LetraMas, None),
        KeyBinding::new("ctrl-=", LetraMas, None),
        KeyBinding::new("ctrl--", LetraMenos, None),
        KeyBinding::new("ctrl-0", LetraDeSiempre, None),
        KeyBinding::new("ctrl-alt-right", MueveDerecha, None),
        KeyBinding::new("ctrl-alt-left", MueveIzquierda, None),
        KeyBinding::new("ctrl-s", crate::archivo::Guardar, Some("Archivo")),
    ];
    teclas.extend(archivos::teclas());
    teclas.extend(pestanas::teclas());
    teclas.extend(escritorios::teclas());
    teclas.extend(foco::teclas());
    teclas.extend(clase::teclas());
    const NUMEROS: [&str; 9] = ["ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8", "ctrl-9"];
    teclas.extend(NUMEROS.iter().enumerate().map(|(n, tecla)| KeyBinding::new(tecla, Hueco(n), None)));
    // Dentro de un terminal estas son del programa; con mayúsculas siguen siendo de Lup.
    teclas.extend(
        ["ctrl-p", "ctrl-n", "ctrl-w", "ctrl-b", "ctrl-j"]
            .map(|tecla| KeyBinding::new(tecla, NoAction {}, Some("Terminal"))),
    );
    teclas
}

enum Vivo {
    Charla(Entity<Conversacion>),
    Terminal { ventana: Entity<Terminal>, estado: Estado },
}

#[derive(Clone)]
enum Puesto {
    Lanzador(Entity<Lanzador>),
    Hilo(u64),
    Archivos(Pestanas<Entity<Archivo>>, Tira),
    Cambios(PathBuf, Entity<Cambios>),
    /// Los agentes de ese hilo.
    Esquema(u64, Entity<Esquema>),
    /// Explicar, apuntes, chuleta, repaso y laboratorios, en Mr. Lup.
    Clase(Entity<crate::clase::panel::PanelClase>),
}

impl Puesto {
    fn es_el_lanzador(&self) -> bool {
        matches!(self, Self::Lanzador(_))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vista {
    Hilos,
    Archivos,
    Buscar,
}

pub struct Taller {
    memoria: Memoria,
    cuaderno: Cuaderno,
    vivos: HashMap<u64, Vivo>,
    mesa: Mesa<Puesto>,
    /// Los hilos por los que se ha pasado; el último, al final.
    mirados: Vec<u64>,
    /// Es siempre el mismo, en la mesa o encima de ella: lo que se deja a medio escribir no se pierde de vista.
    lanzador: Option<Entity<Lanzador>>,
    repetidas: Repetidas<Option<WeakFocusHandle>>,
    cuerpo: Entity<ResizableState>,
    /// Los de las columnas de cada escritorio.
    anchos: [Entity<ResizableState>; ESCRITORIOS],
    /// Solo se ve el panel que se tiene delante, aunque haya más.
    agrandado: Option<usize>,
    /// La última cabecera que se ha pulsado: dos clics son suyos solo si los dos han caído en ella.
    pulsada: Option<u64>,
    /// El borde de arriba de los paneles, y las marcas de la lista.
    crestas: Entity<Crestas>,
    regla: Entity<Regla>,
    /// Si no caben todas las columnas, la mesa corre de lado; y corre sola hasta la que se acaba de elegir.
    corre: ScrollHandle,
    a_la_vista: bool,
    altos: HashMap<u64, Entity<ResizableState>>,
    vista: Vista,
    arbol: Arbol,
    archivos: Arc<Vec<String>>,
    abiertas: HashSet<String>,
    renglones: Rc<Vec<Renglon>>,
    lista: Lista,
    foto: Option<Foto>,
    /// La copia del proyecto en la que trabaja el hilo que se mira: sus archivos y sus cambios son los de ella.
    en_copia: Option<Copia>,
    /// Las copias que se comparan, encima de la mesa.
    comparando: Option<Comparar>,
    /// Lo que se está haciendo con las copias: hasta que acabe no se empieza otra cosa con ellas.
    moviendo: Option<EnMarcha>,
    /// Antes de juntar una: si otro chat ha tocado lo mismo.
    buscando_choques: Option<Task<()>>,
    plegados: HashSet<PathBuf>,
    enteros: HashSet<PathBuf>,
    renombra: Option<(u64, Entity<InputState>, Subscription)>,
    paleta: Option<(Entity<Paleta>, Subscription)>,
    /// «Agentes», por encima de todo.
    agentes: Option<(Entity<Agentes>, Subscription)>,
    /// «El lobo te ayuda», igual.
    ayuda: Option<(Entity<PanelAyuda>, Subscription)>,
    /// «Chats largos» y la memoria del proyecto, igual.
    hoja: Option<largos::LaHoja>,
    /// «Tu sistema», igual.
    tu_sistema: Option<(Entity<PanelSistema>, Subscription)>,
    /// Una imagen de un chat, a toda la ventana.
    visor: Option<(Entity<Visor>, Subscription)>,
    /// Solo se ve el chat que se tiene delante.
    a_solas: bool,
    /// La hoja del tamaño de la letra.
    letra: Option<(Entity<PanelLetra>, Subscription)>,
    /// Lup en el móvil: apagado, si no se dice otra cosa.
    movil: movil::ConElMovil,
    /// Los títulos de los chats que ya había, mientras se ponen.
    titula: Task<()>,
    rastreo: Option<(Entity<Rastreo>, Subscription)>,
    /// Lo que el buscador ya ha leído de las conversaciones.
    leido: Arc<Leido>,
    /// La lista de las carpetas, la que cuelga de la barra.
    carpetas: Option<(Entity<Selector>, Subscription)>,
    /// La hoja para cambiar de sitio, en Mr. Lup.
    sitios: Option<(Entity<crate::clase::elige::Sitios>, Subscription)>,
    limites: HashMap<Ia, Vec<Limite>>,
    /// El detalle de lo gastado, mientras está abierto.
    gasto: Option<(Entity<gasto::Detalle>, Subscription)>,
    /// Quién te necesita, mientras está abierta la lista.
    necesitan: Option<(Entity<te_necesita::Lista>, Subscription)>,
    segundo_plano: segundo_plano::SegundoPlano,
    /// Sin número de aplicación, nadie.
    discord: Option<Discord>,
    /// Hay un reloj en marcha contando los segundos.
    late: bool,
    mirando: bool,
    /// Ha cambiado algo mientras se miraba: hay que volver a mirar.
    mirar_luego: bool,
    hay_que_guardar: bool,
    activa: bool,
    se_puede_cerrar: bool,
    foco: FocusHandle,
    suscripciones: Vec<Subscription>,
}

impl Taller {
    pub fn nuevo(
        cuaderno: Cuaderno,
        mut memoria: Memoria,
        abre: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Un terminal suelto no se puede retomar: lo que tenía dentro se fue con él.
        memoria.hilos.retain(|hilo| hilo.ia != Ia::Terminal);
        // Un Lup de antes no sabe de copias, y las apunta como una carpeta más.
        memoria.proyectos.retain(|proyecto| proyecto.is_dir() && Copias::de(proyecto, cx).is_none());
        memoria.proyecto = memoria.proyecto.map(|proyecto| Copias::proyecto_de(&proyecto, cx).to_path_buf());
        Dichos::conoce(&memoria.hilos, cx);
        for carpeta in abre.into_iter().filter(|carpeta| carpeta.is_dir()) {
            if !memoria.proyectos.contains(&carpeta) {
                memoria.proyectos.push(carpeta.clone());
            }
            memoria.proyecto = Some(carpeta);
        }
        if memoria.proyecto.as_ref().is_none_or(|proyecto| !memoria.proyectos.contains(proyecto)) {
            memoria.proyecto = memoria.proyectos.first().cloned();
        }
        cx.set_global(memoria.avisa_al);
        cx.set_global(memoria.ayuda.clone());
        cx.set_global(memoria.sin_ti.clone());
        cx.set_global(memoria.largos.clone());
        cx.set_global(memoria.recuerdos.clone());
        Claves::abre(&memoria.proveedores, cx);
        let mesa = std::mem::take(&mut memoria.mesa);
        let aparte = std::mem::take(&mut memoria.aparte);
        let mut este = Self {
            memoria,
            cuaderno,
            vivos: HashMap::new(),
            mesa: Mesa::default(),
            mirados: vec![],
            lanzador: None,
            repetidas: Repetidas::default(),
            cuerpo: cx.new(|_| ResizableState::default()),
            anchos: std::array::from_fn(|_| cx.new(|_| ResizableState::default())),
            agrandado: None,
            pulsada: None,
            crestas: cx.new(|_| Crestas::default()),
            regla: cx.new(|_| Regla::default()),
            corre: ScrollHandle::new(),
            a_la_vista: true,
            altos: HashMap::new(),
            vista: Vista::Hilos,
            arbol: Arbol::default(),
            archivos: Arc::default(),
            abiertas: HashSet::new(),
            renglones: Rc::default(),
            lista: Lista::nueva(cx),
            foto: None,
            en_copia: None,
            comparando: None,
            moviendo: None,
            buscando_choques: None,
            plegados: HashSet::new(),
            enteros: HashSet::new(),
            renombra: None,
            paleta: None,
            agentes: None,
            ayuda: None,
            hoja: None,
            tu_sistema: None,
            visor: None,
            a_solas: false,
            letra: None,
            movil: movil::ConElMovil::default(),
            titula: Task::ready(()),
            rastreo: None,
            leido: Arc::new(Leido::en(&guardado::sitio())),
            carpetas: None,
            sitios: None,
            limites: HashMap::new(),
            gasto: None,
            necesitan: None,
            segundo_plano: segundo_plano::SegundoPlano::default(),
            discord: Discord::abre(),
            late: false,
            mirando: false,
            mirar_luego: false,
            hay_que_guardar: false,
            activa: esta_delante(window),
            se_puede_cerrar: false,
            foco: cx.focus_handle(),
            suscripciones: vec![],
        };
        este.pon_tema(window, cx);
        cx.observe(&este.cuerpo, |_, _, cx| cx.notify()).detach();
        for anchos in &este.anchos {
            cx.observe(anchos, |_, _, cx| cx.notify()).detach();
        }
        este.repone_los_escritorios(mesa, aparte, window, cx);
        este.suscripciones = vec![
            Self::vigila_las_repetidas(cx),
            Self::oye_la_confianza(cx),
            cx.observe_window_activation(window, Self::ventana_activa),
            cx.observe_window_bounds(window, |este, window, cx| {
                este.memoria.ventana = Some(Ventana::de(window.window_bounds()));
                este.guarda(cx);
            }),
            cx.observe_window_appearance(window, |este, window, cx| este.pon_tema(window, cx)),
            cx.observe_global::<Instaladas>(|_, cx| cx.notify()),
            cx.observe_global::<Tope>(|este, cx| {
                este.memoria.avisa_al = Tope::puesto(cx);
                este.guarda(cx);
            }),
            cx.observe_global::<Claves>(|este, cx| {
                este.memoria.proveedores = Claves::apuntados(cx);
                este.guarda(cx);
            }),
            cx.observe_global::<Ayuda>(|este, cx| {
                este.memoria.ayuda = Ayuda::puesta(cx);
                este.guarda(cx);
            }),
            Self::vigila_los_largos(cx),
            Self::vigila_los_recuerdos(cx),
            cx.on_app_quit(|este, cx| {
                este.se_despide(cx);
                este.quita_la_bandeja();
                async {}
            }),
        ];
        let taller = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            taller.update(cx, |este, cx| este.puede_cerrarse(window, cx)).unwrap_or(true)
        });
        cx.on_system_notification_response({
            let taller = cx.entity().downgrade();
            let ventana = window.window_handle();
            move |respuesta, cx| {
                let Ok(id) = respuesta.tag.parse::<u64>() else { return };
                ventana
                    .update(cx, |_, window, cx| {
                        taller
                            .update(cx, |este, cx| {
                                este.ensena_la_ventana(window, cx);
                                este.abre_hilo(id, false, window, cx);
                            })
                            .ok();
                    })
                    .ok();
            }
        });
        este.mira_las_ias(cx);
        este.mira_las_cuentas(cx);
        este.repasa_las_copias(window, cx);
        este.copia_las_conversaciones(cx);
        este.refresca(window, cx);
        este.cuenta(cx);
        este.cuenta_en_discord(cx);
        este.empieza_sin_ti(window, cx);
        if let Some(aviso) = cx.default_global::<Copias>().aviso() {
            este.avisa(Notification::error(aviso).autohide(false), cx);
        }
        if let Some(aviso) = cx.default_global::<Revision>().aviso() {
            este.avisa(Notification::error(aviso).autohide(false), cx);
        }
        este
    }

    /// Cada cosa en su escritorio, y delante el que se dejó.
    fn repone_los_escritorios(
        &mut self,
        mesa: Vec<Vec<HuecoGuardado>>,
        aparte: Vec<EscritorioGuardado>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delante = self.memoria.escritorio.min(ESCRITORIOS - 1);
        for otro in aparte.into_iter().filter(|otro| otro.cual < ESCRITORIOS && otro.cual != delante) {
            self.mesa.pasa_a(otro.cual);
            self.repone_la_mesa(otro.mesa, window, cx);
        }
        self.mesa.pasa_a(delante);
        self.repone_la_mesa(mesa, window, cx);
        if self.mesa.cuantos() == 0 {
            let lanzador = self.el_lanzador(window, cx);
            self.mesa.pone(Puesto::Lanzador(lanzador), Donde::Aqui);
        }
        let primero = self.mesa.huecos().next().map(|hueco| hueco.id);
        if let Some(id) = primero {
            self.enfoca(id, window, cx);
        }
    }

    fn repone_la_mesa(&mut self, mesa: Vec<Vec<HuecoGuardado>>, window: &mut Window, cx: &mut Context<Self>) {
        for columna in mesa {
            let mut donde = Donde::AlLado;
            for hueco in columna {
                let puesto = match hueco {
                    HuecoGuardado::Hilo(id) if self.guardado(id).is_some() => {
                        self.despierta(id, window, cx);
                        Puesto::Hilo(id)
                    }
                    HuecoGuardado::Archivo(ruta) => {
                        let juntos = Juntos::con(&ruta, &self.memoria.pestanas, Path::is_file);
                        let puesto = juntos.and_then(|juntos| self.repone_las_pestanas(juntos, window, cx));
                        let Some(puesto) = puesto else { continue };
                        puesto
                    }
                    HuecoGuardado::Cambios(proyecto) if proyecto.is_dir() => {
                        Puesto::Cambios(proyecto.clone(), self.nuevos_cambios(proyecto, window, cx))
                    }
                    _ => continue,
                };
                self.mesa.pone(puesto, donde);
                donde = Donde::Debajo;
            }
        }
    }

    /// Lo que hay en un escritorio, para la próxima vez.
    fn lo_que_hay_en(&self, escritorio: usize, cx: &App) -> Vec<Vec<HuecoGuardado>> {
        self.mesa
            .columnas_de(escritorio)
            .iter()
            .map(|columna| columna.huecos.iter().filter_map(|hueco| para_guardar(&hueco.cosa, cx)).collect::<Vec<_>>())
            .filter(|columna| !columna.is_empty())
            .collect()
    }

    // -----------------------------------------------------------------------------------------
    // Lo que se guarda

    fn guardado(&self, id: u64) -> Option<&HiloGuardado> {
        self.memoria.hilos.iter().find(|hilo| hilo.id == id)
    }

    fn guardado_mut(&mut self, id: u64) -> Option<&mut HiloGuardado> {
        self.memoria.hilos.iter_mut().find(|hilo| hilo.id == id)
    }

    /// Se escribe un momento después, para no hacerlo en cada letra.
    fn guarda(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if std::mem::replace(&mut self.hay_que_guardar, true) {
            return;
        }
        cx.spawn(async move |este, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            este.update(cx, |este, cx| este.escribe(cx)).ok();
        })
        .detach();
    }

    /// Devuelve si hay algo que contar: entonces la ventana no se puede cerrar aún, porque no se vería.
    fn escribe(&mut self, cx: &mut Context<Self>) -> bool {
        self.hay_que_guardar = false;
        self.memoria.escritorio = self.mesa.escritorio();
        self.memoria.mesa = self.lo_que_hay_en(self.mesa.escritorio(), cx);
        self.memoria.aparte = (0..ESCRITORIOS)
            .filter(|cual| *cual != self.mesa.escritorio())
            .map(|cual| EscritorioGuardado { cual, mesa: self.lo_que_hay_en(cual, cx) })
            .filter(|otro| !otro.mesa.is_empty())
            .collect();
        let pestanas = self.los_archivos().map(|(_, pestanas)| pestanas);
        self.memoria.pestanas =
            pestanas.filter_map(|suyas| Juntos::de(suyas, |archivo| archivo.read(cx).ruta.clone())).collect();
        // Lo que se deja a medio escribir está ahí al volver a abrir Lup.
        for hilo in &mut self.memoria.hilos {
            if let Some(Vivo::Charla(charla)) = self.vivos.get(&hilo.id) {
                hilo.borrador = charla.read(cx).escrito(cx);
            }
        }
        if let Some(lanzador) = &self.lanzador {
            self.memoria.borrador = lanzador.read(cx).escrito(cx);
        }
        self.cuaderno.guarda(&self.memoria);
        self.cuenta_en_discord(cx);
        self.cuenta(cx)
    }

    /// Antes de cerrarse guarda todo, también lo que esté a medias.
    fn se_despide(&mut self, cx: &mut Context<Self>) -> bool {
        for vivo in self.vivos.values() {
            if let Vivo::Charla(charla) = vivo {
                charla.read(cx).guarda_a_medias();
            }
        }
        self.escribe(cx)
    }

    /// Enseña lo que le haya pasado a la memoria: que estaba rota, que no se deja leer o escribir.
    fn cuenta(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(aviso) = self.cuaderno.aviso() else { return false };
        self.avisa(Notification::error(aviso).autohide(false), cx);
        true
    }

    /// Un momento después: mientras se abre o se cierra, la ventana no tiene dónde ponerlo.
    fn avisa(&self, aviso: Notification, cx: &mut Context<Self>) {
        let este = cx.entity_id();
        cx.defer(move |cx| {
            cx.with_window(este, |window, cx| window.push_notification(aviso, cx));
        });
    }

    // -----------------------------------------------------------------------------------------
    // Los hilos

    /// Lo pone en marcha si aún no lo está: crea su conversación o abre su terminal.
    fn despierta(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.vivos.contains_key(&id) {
            return true;
        }
        let Some(hilo) = self.guardado(id).cloned() else { return false };
        if hilo.ia.conversa() {
            let charla = cx.new(|cx| Conversacion::nueva(hilo, window, cx));
            cx.subscribe_in(&charla, window, move |este, charla, aviso, window, cx| {
                este.oye_la_charla(id, charla, aviso, window, cx);
            })
            .detach();
            self.vivos.insert(id, Vivo::Charla(charla));
            return true;
        }
        match Self::su_terminal(&hilo, cx) {
            Ok(ventana) => {
                cx.subscribe_in(&ventana, window, move |este, _, aviso: &AvisoTerminal, window, cx| {
                    este.oye_el_terminal(id, aviso, window, cx);
                })
                .detach();
                self.vivos.insert(id, Vivo::Terminal { ventana, estado: Estado::Quieta });
                true
            }
            Err(error) => {
                self.avisa(Notification::error(t!("No se ha podido abrir el terminal: {error}")), cx);
                false
            }
        }
    }

    fn oye_la_charla(
        &mut self,
        id: u64,
        charla: &Entity<Conversacion>,
        aviso: &AvisoHilo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match aviso {
            AvisoHilo::Cambia => {
                let nuevo = charla.read(cx).hilo.clone();
                if let Some(hilo) = self.guardado_mut(id) {
                    *hilo = nuevo;
                }
                self.guarda(cx);
            }
            AvisoHilo::Estado(estado) => {
                self.ha_cambiado(id, *estado, window, cx);
                if !charla.read(cx).trabaja() {
                    self.refresca(window, cx);
                }
            }
            AvisoHilo::Limites(limites) => {
                let ia = charla.read(cx).hilo.ia;
                // Cada mensaje trae solo las ventanas que ha tocado.
                let sabidos = self.limites.entry(ia).or_default();
                for nuevo in limites {
                    match sabidos.iter_mut().find(|limite| limite.nombre == nuevo.nombre) {
                        Some(limite) => *limite = nuevo.clone(),
                        None => sabidos.push(nuevo.clone()),
                    }
                }
                cx.notify();
            }
            AvisoHilo::Pide(ia, paso) => self.da_el_paso(*ia, *paso, cx),
            AvisoHilo::Conecta(ia, paso) => self.abre_tus_ias(*ia, *paso, window, cx),
            AvisoHilo::Claves => self.abre_las_claves(window, cx),
            AvisoHilo::Archivo(ruta, punto) => self.abre_archivo(ruta.clone(), *punto, window, cx),
            AvisoHilo::Imagen(unas, cual) => self.abre_el_visor(unas.clone(), *cual, window, cx),
            AvisoHilo::Esquema => self.ve_la_hoja(id, Hoja::Esquema, window, cx),
            AvisoHilo::EsquemaAlLado => self.abre_el_esquema(id, window, cx),
            AvisoHilo::SigueCon(ia, recado) => {
                self.sigue_con(Gusto::de(*ia, &self.memoria.gustos), recado, id, window, cx);
            }
            AvisoHilo::AlLado(gusto, recado) => self.sigue_con(gusto.clone(), recado, id, window, cx),
            AvisoHilo::Aparte(aparte) => self.sigue_aparte(aparte, id, window, cx),
            AvisoHilo::NoSale => {
                let aviso = t!("No se ha podido llegar a ese mensaje: ya no está donde se encontró. Búscalo otra vez.");
                self.avisa(Notification::warning(aviso), cx);
            }
            AvisoHilo::VeCambios => self.ensena_lo_ultimo(id, window, cx),
            AvisoHilo::Memoria(escrito) => self.abre_la_memoria(escrito.clone(), window, cx),
            AvisoHilo::NadaQueDejar => self.deja_el_foco(window, cx),
        }
    }

    fn oye_el_terminal(&mut self, id: u64, aviso: &AvisoTerminal, window: &mut Window, cx: &mut Context<Self>) {
        let nuevo = match aviso {
            AvisoTerminal::Llama if !self.se_mira(id) => Estado::Espera,
            AvisoTerminal::Acaba => {
                self.mira_las_ias(cx);
                Estado::Lista
            }
            AvisoTerminal::Titulo => return cx.notify(),
            _ => return,
        };
        if let Some(Vivo::Terminal { estado, .. }) = self.vivos.get_mut(&id)
            && *estado != nuevo
        {
            *estado = nuevo;
            self.ha_cambiado(id, nuevo, window, cx);
        }
    }

    /// Si se está viendo: su hueco es el que tienes delante, o el esquema de sus agentes, y la ventana también lo está.
    fn se_mira(&self, id: u64) -> bool {
        let delante = self.mesa.delante().map(|hueco| &hueco.cosa);
        self.activa && matches!(delante, Some(Puesto::Hilo(otro) | Puesto::Esquema(otro, _)) if *otro == id)
    }

    fn ha_cambiado(&mut self, id: u64, estado: Estado, window: &mut Window, cx: &mut Context<Self>) {
        self.que_lata(cx);
        self.cuenta_en_discord(cx);
        self.cuenta_junto_al_reloj(cx);
        cx.notify();
        if !estado.te_llama() {
            return;
        }
        if self.se_mira(id) {
            if estado == Estado::Lista {
                self.vista(id, cx);
            }
            return;
        }
        self.avisa_con_sonido(estado, cx);
        if !self.activa {
            window.request_attention();
            cx.show_system_notification(SystemNotification {
                tag: id.to_string().into(),
                title: self.titulo(id, cx).into(),
                body: estado.palabra().into(),
                actions: vec![],
            });
        }
    }

    /// Se pone delante de uno que no estaba mirando. Si mientras tanto ha acabado algo largo, puede pedir que se lo cuenten.
    fn vuelve_a_ver(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(Vivo::Charla(charla)) = self.vivos.get(&id) {
            charla.clone().update(cx, |charla, cx| charla.vuelven(cx));
        }
        self.vista(id, cx);
    }

    fn vista(&mut self, id: u64, cx: &mut Context<Self>) {
        match self.vivos.get_mut(&id) {
            Some(Vivo::Charla(charla)) => charla.clone().update(cx, |charla, cx| charla.vista(cx)),
            Some(Vivo::Terminal { estado, ventana }) if !ventana.read(cx).acabado => *estado = Estado::Quieta,
            _ => {}
        }
    }

    fn estado(&self, id: u64, cx: &App) -> Estado {
        match self.vivos.get(&id) {
            Some(Vivo::Charla(charla)) => charla.read(cx).por_fuera(),
            Some(Vivo::Terminal { estado, .. }) => *estado,
            None => Estado::Duerme,
        }
    }

    /// Cómo va, en una o dos palabras. Vacío si no hay nada que decir.
    fn palabra(&self, id: u64, cx: &App) -> String {
        match self.vivos.get(&id) {
            Some(Vivo::Charla(charla)) => charla.read(cx).en_corto(),
            _ => self.estado(id, cx).palabra().into(),
        }
    }

    fn titulo(&self, id: u64, cx: &App) -> String {
        let Some(hilo) = self.guardado(id) else { return String::new() };
        match self.vivos.get(&id) {
            _ if hilo.titulo_a_mano => hilo.titulo.clone(),
            Some(Vivo::Charla(charla)) => charla.read(cx).titulo(),
            Some(Vivo::Terminal { ventana, .. }) if hilo.titulo.is_empty() => {
                let suyo = ventana.read(cx).titulo.trim().to_string();
                // PowerShell se presenta con su ruta entera, que no dice nada.
                if suyo.is_empty() || suyo.to_lowercase().ends_with(".exe") { hilo.ia.nombre().into() } else { suyo }
            }
            _ if hilo.titulo.is_empty() => hilo.ia.nombre().into(),
            _ => hilo.titulo.clone(),
        }
    }

    /// Si ese hilo tiene algo a medias: de esto dependen las preguntas al quitarlo y al cerrar. El reloj de
    /// abajo mira otra cosa, si está contestando.
    fn ocupado(&self, id: u64, cx: &App) -> bool {
        matches!(self.vivos.get(&id), Some(Vivo::Charla(charla)) if charla.read(cx).ocupada())
    }

    /// El programa que sigue en marcha en ese hilo, si es una terminal.
    fn en_marcha(&self, id: u64, cx: &App) -> Option<String> {
        match self.vivos.get(&id)? {
            Vivo::Terminal { ventana, .. } => ventana.read(cx).en_marcha(),
            Vivo::Charla(_) => None,
        }
    }

    fn trabajando(&self, cx: &App) -> usize {
        self.vivos
            .values()
            .filter(|vivo| matches!(vivo, Vivo::Charla(charla) if charla.read(cx).corre_el_tiempo()))
            .count()
    }

    /// El reloj de los segundos. Solo anda mientras hay algo trabajando.
    fn que_lata(&mut self, cx: &mut Context<Self>) {
        if self.late || self.trabajando(cx) == 0 {
            return;
        }
        self.late = true;
        cx.spawn(async move |este, cx| {
            let mut segundos = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                segundos = segundos.wrapping_add(1);
                let sigue = este.update(cx, |este, cx| {
                    este.late = este.trabajando(cx) > 0;
                    // Mientras trabajan cambian archivos: se mira cada pocos segundos.
                    if segundos.is_multiple_of(5) {
                        este.mira_el_proyecto(cx);
                        este.repasa_lo_comparado(cx);
                    }
                    cx.notify();
                    este.late
                });
                if !matches!(sigue, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Uno que no tenga nadie, tampoco una charla guardada de un hilo que ya no está en la lista.
    fn numero_nuevo(&self) -> u64 {
        let ultimo = self.memoria.hilos.iter().map(|hilo| hilo.id).max().unwrap_or(0);
        ultimo.max(self.cuaderno.ultima_charla()) + 1
    }

    fn apunta(&mut self, gusto: Gusto, proyecto: PathBuf, modo: String) -> u64 {
        let id = self.numero_nuevo();
        let modo = modo_para(gusto.ia, &modo).into();
        self.memoria.hilos.push(HiloGuardado {
            id,
            ia: gusto.ia,
            proyecto,
            sesion: None,
            titulo: String::new(),
            titulo_a_mano: false,
            mensajes: 0,
            titulado: None,
            modelo: gusto.modelo,
            esfuerzo: gusto.esfuerzo,
            clave_de: gusto.clave_de,
            modo,
            encierro: None,
            cuando: ahora(),
            borrador: String::new(),
            antes: vec![],
            corte: None,
            vueltas: vec![],
            lleno: None,
            mudado: None,
        });
        id
    }

    fn quita_hilo(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let (titulo, detalle, hazlo) = if self.ocupado(id, cx) {
            (
                t!("«{}» está a medias", self.titulo(id, cx)),
                t!("Si lo quitas, se para donde esté. Lo que ya haya cambiado en los archivos se queda."),
                t!("Pararlo y quitarlo"),
            )
        } else if let Some(programa) = self.en_marcha(id, cx) {
            (t!("En la terminal sigue «{programa}»"), t!("Si la quitas de la lista, se corta."), t!("Pararlo y quitarla"))
        } else if self.guardado(id).is_some_and(|hilo| hilo.ia.conversa() && Copias::de(&hilo.proyecto, cx).is_some()) {
            (
                t!("«{}» trabaja en una copia del proyecto", self.titulo(id, cx)),
                t!("Si quitas el chat de la lista, su copia y sus cambios se quedan en el disco. Para verla o quitarla, \
                 búscala con Ctrl K."),
                t!("Quitar el chat"),
            )
        } else {
            return self.quita_de_verdad(id, window, cx);
        };
        let este = cx.entity().downgrade();
        pregunta(titulo, detalle, hazlo, window, cx, move |window, cx| {
            este.update(cx, |este, cx| este.quita_de_verdad(id, window, cx)).ok();
        });
    }

    fn quita_de_verdad(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.vivos.remove(&id);
        self.quita_su_copia(id, window, cx);
        self.memoria.hilos.retain(|hilo| hilo.id != id);
        // Con él se va también el esquema de sus agentes.
        for hueco in [self.hueco_del_esquema(id), self.hueco_de(id)].into_iter().flatten() {
            self.quita_hueco(hueco, window, cx);
        }
        self.guarda(cx);
    }

    // -----------------------------------------------------------------------------------------
    // La mesa

    fn hueco_de(&self, id: u64) -> Option<u64> {
        self.mesa.busca(|puesto| matches!(puesto, Puesto::Hilo(otro) if *otro == id))
    }

    fn pone(&mut self, puesto: Puesto, donde: Donde, window: &mut Window, cx: &mut Context<Self>) -> u64 {
        let antes = self.cuantas_columnas();
        let donde = if donde == Donde::AlLado { self.donde_al_lado(window) } else { donde };
        let (id, _) = self.mesa.pone(puesto, donde);
        self.agrandado = None;
        self.iguala(antes, cx);
        self.enfoca(id, window, cx);
        self.guarda(cx);
        id
    }

    /// En el escritorio en el que cambia el número de columnas, se reparten a partes iguales.
    fn iguala(&mut self, antes: [usize; ESCRITORIOS], cx: &mut Context<Self>) {
        let ahora = self.cuantas_columnas();
        for cual in (0..ESCRITORIOS).filter(|cual| antes[*cual] != ahora[*cual]) {
            self.anchos[cual] = cx.new(|_| ResizableState::default());
            self.a_la_vista = true;
        }
        let quedan: HashSet<u64> = self.mesa.todas_las_columnas().map(|columna| columna.id).collect();
        self.altos.retain(|id, _| quedan.contains(id));
    }

    /// Donde se escribe en cada cosa.
    fn foco_de(&self, puesto: &Puesto, cx: &App) -> FocusHandle {
        match puesto {
            Puesto::Lanzador(lanzador) => lanzador.focus_handle(cx),
            Puesto::Archivos(pestanas, _) => pestanas.activa().focus_handle(cx),
            Puesto::Cambios(_, cambios) => cambios.focus_handle(cx),
            Puesto::Esquema(_, esquema) => esquema.focus_handle(cx),
            Puesto::Clase(panel) => panel.focus_handle(cx),
            Puesto::Hilo(id) => match self.vivos.get(id) {
                Some(Vivo::Charla(charla)) => charla.focus_handle(cx),
                Some(Vivo::Terminal { ventana, .. }) => ventana.focus_handle(cx),
                None => self.foco.clone(),
            },
        }
    }

    /// Pulsar donde no hay nada no deja al teclado sin dueño: Esc sigue parando a la IA y lo que se escriba cae
    /// en el cuadro.
    fn recoge_el_teclado(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Lo que se ha pulsado ya se lo ha quedado.
        if window.default_prevented() {
            return;
        }
        let foco = match (self.foco_de_encima(cx), self.mesa.activo()) {
            (Some(foco), _) => foco,
            (_, Some(hueco)) => self.foco_de(&hueco.cosa, cx),
            _ => return,
        };
        window.prevent_default();
        window.focus(&foco, cx);
    }

    fn enfoca(&mut self, hueco: u64, window: &mut Window, cx: &mut Context<Self>) {
        // Si se va a otra cosa, la imagen no se queda delante.
        self.visor = None;
        self.mesa.activa(hueco);
        let Some(puesto) = self.mesa.delante().map(|hueco| hueco.cosa.clone()) else { return };
        let foco = self.foco_de(&puesto, cx);
        window.focus(&foco, cx);
        self.a_la_vista = true;
        self.ha_mirado(&puesto, window, cx);
        cx.notify();
    }

    /// Lo que cambia al pasar a otro hueco, sea con el ratón o con el teclado.
    fn ha_mirado(&mut self, puesto: &Puesto, window: &mut Window, cx: &mut Context<Self>) {
        let proyecto = match puesto {
            Puesto::Hilo(id) => {
                self.mirados.retain(|otro| otro != id);
                self.mirados.push(*id);
                if self.activa {
                    self.vuelve_a_ver(*id, cx);
                }
                self.guardado(*id).map(|hilo| hilo.proyecto.clone())
            }
            Puesto::Lanzador(lanzador) => lanzador.read(cx).proyecto.clone(),
            _ => None,
        };
        let cambia = proyecto.is_some_and(|proyecto| self.mira_proyecto(proyecto, window, cx));
        // Si en el lanzador ya hay algo escrito, se queda en la carpeta que se eligió para eso.
        if cambia && !self.lanzador.as_ref().is_some_and(|lanzador| lanzador.read(cx).a_medias(cx)) {
            self.dice_la_carpeta(cx);
        }
    }

    fn activa_hueco(&mut self, hueco: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.mesa.activa(hueco)
            && let Some(puesto) = self.mesa.activo().map(|hueco| hueco.cosa.clone())
        {
            self.ha_mirado(&puesto, window, cx);
            cx.notify();
        }
    }

    /// Dónde va algo que no ha dicho dónde: encima de un lanzador o de otro hilo; al lado de lo
    /// demás.
    fn sitio_para_un_hilo(&self) -> Donde {
        match self.mesa.activo().map(|hueco| &hueco.cosa) {
            Some(Puesto::Lanzador(_) | Puesto::Hilo(_)) => Donde::Aqui,
            _ => Donde::AlLado,
        }
    }

    fn abre_hilo(&mut self, id: u64, al_lado: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(hueco) = self.hueco_de(id) {
            return self.enfoca(hueco, window, cx);
        }
        if self.despierta(id, window, cx) {
            let donde = if al_lado { Donde::AlLado } else { self.sitio_para_un_hilo() };
            self.pone(Puesto::Hilo(id), donde, window, cx);
        }
    }

    fn quita_hueco(&mut self, hueco: u64, window: &mut Window, cx: &mut Context<Self>) {
        let antes = self.cuantas_columnas();
        self.mesa.quita(hueco);
        if self.mesa.cuantos() == 0 {
            let lanzador = self.el_lanzador(window, cx);
            self.mesa.pone(Puesto::Lanzador(lanzador), Donde::Aqui);
        }
        self.iguala(antes, cx);
        if self.mesa.cuantos() < 2 {
            self.agrandado = None;
        }
        if self.mesa.tapada() {
            // Se ha quitado desde la lista: aquí se sigue en el principio, si debajo queda algo más.
            let comparando = self.comparando.is_some();
            self.mesa.tapa(|puesto| !comparando && puesto.es_el_lanzador());
        }
        self.vuelve(window, cx);
        self.guarda(cx);
    }

    // -----------------------------------------------------------------------------------------
    // Empezar cosas

    fn el_lanzador(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Lanzador> {
        if let Some(lanzador) = &self.lanzador {
            return lanzador.clone();
        }
        let (preferidas, modo) = (self.memoria.preferidas.clone(), self.memoria.modo.clone());
        let (gustos, borrador) = (self.memoria.gustos.clone(), self.memoria.borrador.clone());
        let lanzador = cx.new(|cx| Lanzador::nuevo(preferidas, gustos, modo, &borrador, window, cx));
        let (proyecto, proyectos) = (self.memoria.proyecto.clone(), self.memoria.proyectos.clone());
        lanzador.update(cx, |lanzador, cx| {
            lanzador.copias.sin_ellas = self.memoria.sin_copias;
            lanzador.copias.con_claves = self.memoria.con_claves.clone();
            lanzador.pon_proyecto(proyecto, proyectos, cx);
        });
        cx.subscribe_in(&lanzador, window, Self::oye_al_lanzador).detach();
        self.lanzador = Some(lanzador.clone());
        // Con algo ya en la mesa no se acaba de llegar: es solo otro chat más.
        if self.mesa.cuantos() == 0 {
            self.dice_donde_lo_dejo(cx);
        }
        lanzador
    }

    fn oye_al_lanzador(
        &mut self,
        lanzador: &Entity<Lanzador>,
        aviso: &AvisoLanzador,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Lo que se abre desde el lanzador va en su sitio, si tiene uno en la mesa.
        let abre = matches!(aviso, AvisoLanzador::Empieza { .. } | AvisoLanzador::Sigue(_) | AvisoLanzador::Chat { .. });
        if let Some(hueco) = self.mesa.busca_aqui(Puesto::es_el_lanzador).filter(|_| abre) {
            self.mesa.activa(hueco);
        }
        match aviso {
            AvisoLanzador::Empieza { ias, recado, en_copias } => {
                let proyecto = lanzador.read(cx).proyecto.clone();
                if let Some(proyecto) = proyecto {
                    let modo = lanzador.read(cx).modo.clone();
                    if *en_copias {
                        return self.empieza_en_copias(ias.clone(), recado.clone(), proyecto, modo, window, cx);
                    }
                    let ias = ias.iter().map(|gusto| (gusto.clone(), proyecto.clone())).collect();
                    self.empieza(ias, recado, modo, self.sitio_para_un_hilo(), window, cx);
                }
            }
            AvisoLanzador::Sigue(vieja) => self.sigue(vieja, window, cx),
            AvisoLanzador::Chat { id, escribe } => self.vuelve_al_chat(*id, escribe.as_deref(), window, cx),
            AvisoLanzador::Cambios => self.al_ver_cambios(&VeCambios, window, cx),
            AvisoLanzador::Proyecto(proyecto) => self.pasa_a_proyecto(proyecto.clone(), window, cx),
            AvisoLanzador::OtraCarpeta => self.elige_carpeta(window, cx),
            AvisoLanzador::Conecta(ia, paso) => self.abre_tus_ias(*ia, *paso, window, cx),
            AvisoLanzador::Claves => self.abre_las_claves(window, cx),
            AvisoLanzador::Archivo(ruta, punto) => self.abre_junto_a_lo_escrito(ruta.clone(), *punto, window, cx),
            AvisoLanzador::Gustos => {
                let lanzador = lanzador.read(cx);
                self.memoria.preferidas = lanzador.elegidas.clone();
                self.memoria.gustos = lanzador.gustos_para_guardar();
                self.memoria.modo = lanzador.modo.clone();
                self.memoria.sin_copias = lanzador.copias.sin_ellas;
                self.memoria.con_claves = lanzador.copias.con_claves.clone();
                self.guarda(cx);
            }
        }
    }

    /// Un hilo por cada IA elegida, a la vez y uno al lado del otro. Cada una, en la carpeta que se le da.
    fn empieza(
        &mut self,
        ias: Vec<(Gusto, PathBuf)>,
        recado: &Recado,
        modo: String,
        primer_sitio: Donde,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ancho = f32::from(window.viewport_size().width) - if self.memoria.lateral { 270. } else { 0. };
        // Lo que ya hay en la mesa también ocupa, menos lo que deja su sitio.
        let ocupadas = self.mesa.columnas().len() - usize::from(primer_sitio == Donde::Aqui);
        let caben = ((ancho / ANCHO_COMODO) as usize).saturating_sub(ocupadas);
        // Si no salen iguales, la que va más holgada es la primera.
        let reparto = reparte(ias.len(), caben).into_iter().rev();
        let mut quedan = ias.into_iter();
        let mut primero = None;
        for (columna, cuantos) in reparto.enumerate() {
            for (fila, (gusto, carpeta)) in quedan.by_ref().take(cuantos).enumerate() {
                let id = self.apunta(gusto, carpeta, modo.clone());
                if !self.despierta(id, window, cx) {
                    self.memoria.hilos.retain(|hilo| hilo.id != id);
                    continue;
                }
                let donde = match (columna, fila) {
                    _ if primero.is_none() => primer_sitio,
                    (_, 0) => Donde::AlLado,
                    _ => Donde::Debajo,
                };
                let hueco = self.pone(Puesto::Hilo(id), donde, window, cx);
                primero.get_or_insert(hueco);
                if let Some(Vivo::Charla(charla)) = self.vivos.get(&id) {
                    charla.clone().update(cx, |charla, cx| charla.encarga(recado.clone(), cx));
                }
            }
        }
        if let Some(hueco) = primero {
            self.enfoca(hueco, window, cx);
        }
    }

    /// Otro hilo al lado, con otra IA, en la misma carpeta y con lo que se estaba escribiendo, sin mandarlo.
    fn sigue_con(&mut self, gusto: Gusto, recado: &Recado, desde: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hilo) = self.guardado(desde) else { return };
        let modo = if modos(hilo.ia).is_empty() { &self.memoria.modo } else { &hilo.modo };
        let (proyecto, modo) = (hilo.proyecto.clone(), modo.clone());
        let id = self.apunta(gusto, proyecto, modo);
        self.pone_al_lado(id, desde, recado, window, cx);
    }

    fn pone_al_lado(&mut self, id: u64, desde: u64, recado: &Recado, window: &mut Window, cx: &mut Context<Self>) {
        if !self.despierta(id, window, cx) {
            return self.memoria.hilos.retain(|hilo| hilo.id != id);
        }
        if let Some(hueco) = self.hueco_de(desde) {
            self.mesa.activa(hueco);
        }
        self.pone(Puesto::Hilo(id), Donde::AlLado, window, cx);
        if let Some(Vivo::Charla(charla)) = self.vivos.get(&id) {
            charla.clone().update(cx, |charla, cx| charla.deja_escrito(recado.clone(), window, cx));
        }
    }

    /// Otro hilo al lado que sigue desde un mensaje de ese, con el mensaje en el cuadro y sin mandarlo.
    fn sigue_aparte(&mut self, aparte: &Aparte, desde: u64, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.numero_nuevo();
        if let Some(hablado) = &aparte.hablado
            && let Err(error) = crate::guardado::guarda_charla(&crate::guardado::sitio(), id, hablado)
        {
            return self.avisa(Notification::error(t!("No se ha podido abrir otro hilo. {error}")), cx);
        }
        self.memoria.hilos.push(HiloGuardado { id, ..aparte.hilo.clone() });
        self.pone_al_lado(id, desde, &aparte.recado, window, cx);
    }

    /// Retoma una conversación que Claude ya tenía guardada.
    fn sigue(&mut self, vieja: &Vieja, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(proyecto) = self.memoria.proyecto.clone() {
            self.sigue_en(proyecto, vieja, window, cx);
        }
    }

    /// Lo mismo, si es de esa carpeta. Devuelve el hilo que es.
    fn sigue_en(&mut self, proyecto: PathBuf, vieja: &Vieja, window: &mut Window, cx: &mut Context<Self>) -> u64 {
        let ya = self.memoria.hilos.iter().find(|hilo| hilo.sesion.as_deref() == Some(&vieja.id)).map(|hilo| hilo.id);
        if let Some(id) = ya {
            self.abre_hilo(id, false, window, cx);
            return id;
        }
        let id = self.apunta(Gusto::de_serie(Ia::Claude), proyecto, self.memoria.modo.clone());
        if let Some(hilo) = self.guardado_mut(id) {
            hilo.sesion = Some(vieja.id.clone());
            hilo.titulo = vieja.titulo.clone();
            hilo.cuando = vieja.cuando.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        }
        self.abre_hilo(id, false, window, cx);
        id
    }

    fn abre_terminal(&mut self, carpeta: PathBuf, donde: Donde, window: &mut Window, cx: &mut Context<Self>) {
        if self.antes_del_terminal(&carpeta, donde, window, cx) {
            return;
        }
        let id = self.apunta(Gusto::de_serie(Ia::Terminal), carpeta, self.memoria.modo.clone());
        if self.despierta(id, window, cx) {
            self.pone(Puesto::Hilo(id), donde, window, cx);
        } else {
            self.memoria.hilos.retain(|hilo| hilo.id != id);
        }
    }

    fn mira_las_ias(&mut self, cx: &mut Context<Self>) {
        let mira = cx.background_spawn(async { Instaladas::mira() });
        cx.spawn(async move |este, cx| {
            let hay = mira.await;
            este.update(cx, |_, cx| cx.set_global(hay)).ok();
        })
        .detach();
    }

    // -----------------------------------------------------------------------------------------
    // El proyecto y sus archivos

    /// La persona ha elegido esa carpeta: también es la de lo que vaya a empezar.
    fn pasa_a_proyecto(&mut self, proyecto: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.mira_proyecto(proyecto, window, cx);
        self.dice_la_carpeta(cx);
        self.dice_donde_lo_dejo(cx);
    }

    /// Enseña esa carpeta y sus archivos. Si es una copia, el proyecto sigue siendo el suyo. Devuelve si era otro.
    fn mira_proyecto(&mut self, carpeta: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let copia = Copias::de(&carpeta, cx).cloned();
        let proyecto = copia.as_ref().map_or(carpeta, |copia| copia.proyecto.clone());
        let otra_copia = self.en_copia.as_ref().map(|copia| &copia.raiz) != copia.as_ref().map(|copia| &copia.raiz);
        self.en_copia = copia;
        if self.memoria.proyecto.as_ref() == Some(&proyecto) {
            if otra_copia {
                // Son casi los mismos archivos: el árbol se queda abierto por donde estaba.
                self.foto = None;
                self.arbol = Arbol::default();
                self.lista.olvida();
                self.refresca(window, cx);
            }
            return false;
        }
        if !self.memoria.proyectos.contains(&proyecto) {
            self.memoria.proyectos.push(proyecto.clone());
        }
        self.memoria.proyecto = Some(proyecto);
        self.foto = None;
        self.archivos = Arc::default();
        self.arbol = Arbol::default();
        self.abiertas.clear();
        self.lista.olvida();
        self.pinta_el_arbol();
        self.refresca(window, cx);
        self.guarda(cx);
        true
    }

    /// El lanzador trabaja en la misma carpeta que se ve arriba.
    fn dice_la_carpeta(&self, cx: &mut Context<Self>) {
        if let Some(lanzador) = &self.lanzador {
            let (proyecto, proyectos) = (self.memoria.proyecto.clone(), self.memoria.proyectos.clone());
            lanzador.update(cx, |lanzador, cx| lanzador.pon_proyecto(proyecto, proyectos, cx));
        }
    }

    fn elige_carpeta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // En las pruebas nadie puede manejar esa ventana de Windows, y saldría en la pantalla de quien esté trabajando.
        if cfg!(feature = "manejo") {
            return;
        }
        let pide = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t!("Trabajar aquí").into()),
        });
        cx.spawn_in(window, async move |este, cx| {
            if let Ok(Ok(Some(rutas))) = pide.await
                && let Some(ruta) = rutas.into_iter().next()
            {
                este.update_in(cx, |este, window, cx| este.pasa_a_proyecto(ruta, window, cx)).ok();
            }
        })
        .detach();
    }

    /// Quita una carpeta de la lista. Sus archivos ni se tocan.
    fn olvida_proyecto(&mut self, proyecto: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let suyo = |hilo: &&HiloGuardado| Copias::proyecto_de(&hilo.proyecto, cx) == proyecto;
        let suyos: Vec<u64> = self.memoria.hilos.iter().filter(suyo).map(|h| h.id).collect();
        for id in suyos {
            self.quita_de_verdad(id, window, cx);
        }
        self.memoria.proyectos.retain(|otro| otro != proyecto);
        if self.memoria.proyecto.as_deref() == Some(proyecto) {
            self.memoria.proyecto = None;
            self.en_copia = None;
            self.foto = None;
            self.archivos = Arc::default();
            self.arbol = Arbol::default();
            self.lista.olvida();
            self.pinta_el_arbol();
            if let Some(otro) = self.memoria.proyectos.first().cloned() {
                self.pasa_a_proyecto(otro, window, cx);
            }
        }
        self.dice_la_carpeta(cx);
        self.guarda(cx);
    }

    /// Vuelve a mirar el disco: lo que ha cambiado, los archivos abiertos y las conversaciones.
    fn refresca(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Si ya se estaba mirando, eso puede haber salido antes del último cambio.
        self.mirar_luego |= self.mirando;
        self.mira_el_proyecto(cx);
        self.repasa_lo_comparado(cx);
        let puestos: Vec<Puesto> = self.mesa.todos().map(|hueco| hueco.cosa.clone()).collect();
        for puesto in puestos {
            match puesto {
                Puesto::Archivos(pestanas, _) => pestanas
                    .cosas()
                    .for_each(|archivo| archivo.update(cx, |archivo, cx| archivo.repasa(window, cx))),
                Puesto::Cambios(_, cambios) => {
                    self.dice_los_chats(&cambios, cx);
                    cambios.update(cx, |cambios, cx| cambios.repasa(cx));
                }
                Puesto::Lanzador(_) | Puesto::Hilo(_) | Puesto::Esquema(..) | Puesto::Clase(_) => {}
            }
        }
        if let Some(lanzador) = &self.lanzador {
            lanzador.update(cx, |lanzador, cx| lanzador.lee_viejas(cx));
        }
    }

    fn mira_el_proyecto(&mut self, cx: &mut Context<Self>) {
        let Some(carpeta) = self.donde_se_mira() else { return };
        if !self.arbol.leido() {
            self.lee_el_arbol(cx);
        }
        if std::mem::replace(&mut self.mirando, true) {
            return;
        }
        let mira = cx.background_spawn({
            let (carpeta, copia) = (carpeta.clone(), self.en_copia.clone());
            async move {
                let foto = match copia {
                    Some(copia) => crate::copias::mira(&copia).map(|comparada| comparada.foto),
                    None => repo::mira(&carpeta),
                };
                (foto.ok(), repo::archivos(&carpeta))
            }
        });
        cx.spawn(async move |este, cx| {
            let (foto, archivos) = mira.await;
            este.update(cx, |este, cx| {
                este.mirando = false;
                if este.donde_se_mira() != Some(carpeta) {
                    // Se ha cambiado de carpeta mientras tanto.
                    return este.mira_el_proyecto(cx);
                }
                if std::mem::take(&mut este.mirar_luego) {
                    este.mira_el_proyecto(cx);
                }
                if *este.archivos != archivos {
                    este.archivos = Arc::new(archivos);
                    if let Some((paleta, _)) = &este.paleta {
                        let archivos = este.archivos.clone();
                        paleta.update(cx, |paleta, cx| paleta.pon_archivos(archivos, cx));
                    }
                }
                este.dice_donde_buscar(cx);
                este.foto = foto;
                este.lee_el_arbol(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pinta_el_arbol(&mut self) {
        self.renglones = Rc::new(self.arbol.visibles(&self.abiertas, self.lista.donde_se_crea()));
    }

    fn nuevo_archivo(&mut self, ruta: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Entity<Archivo> {
        let archivo = cx.new(|cx| Archivo::nuevo(ruta, window, cx));
        cx.subscribe_in(&archivo, window, |este, archivo, aviso, window, cx| match aviso {
            AvisoArchivo::Cambia => {
                este.se_queda(archivo);
                cx.notify();
            }
            AvisoArchivo::Pregunta { guardado } => este.pregunta_por(archivo, *guardado, window, cx),
            AvisoArchivo::Guardado => {
                este.mira_el_proyecto(cx);
                for puesto in este.mesa.todos().map(|hueco| hueco.cosa.clone()).collect::<Vec<_>>() {
                    if let Puesto::Cambios(_, cambios) = puesto {
                        cambios.update(cx, |cambios, cx| cambios.repasa(cx));
                    }
                }
            }
        })
        .detach();
        archivo
    }

    /// De paso, en el panel de los archivos: el siguiente que se abra así ocupa su sitio.
    fn abre_archivo(&mut self, ruta: PathBuf, punto: Option<Punto>, window: &mut Window, cx: &mut Context<Self>) {
        self.abre_archivo_en(ruta, punto, false, true, window, cx);
    }

    /// Con `punto`, además va hasta ahí.
    fn abre_archivo_en(
        &mut self,
        ruta: PathBuf,
        punto: Option<Punto>,
        al_lado: bool,
        de_paso: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.se_ve_en_la_lista(&ruta, cx);
        let archivo = if let Some(archivo) = self.abierto(&ruta, cx) {
            if !de_paso {
                self.se_queda(&archivo);
            }
            self.ve_al_archivo(&archivo, al_lado, window, cx);
            archivo
        } else {
            let archivo = self.nuevo_archivo(ruta, window, cx);
            match self.panel_de_archivos().filter(|_| !al_lado) {
                Some(hueco) => self.abre_en_pestana(hueco, archivo.clone(), de_paso, window, cx),
                None => {
                    let en_el_principio = matches!(self.mesa.activo().map(|h| &h.cosa), Some(Puesto::Lanzador(_)));
                    let donde = if en_el_principio { Donde::Aqui } else { Donde::AlLado };
                    let pestanas = Pestanas::con(archivo.clone(), de_paso);
                    self.pone(Puesto::Archivos(pestanas, Tira::default()), donde, window, cx);
                }
            }
            archivo
        };
        if let Some(punto) = punto {
            archivo.update(cx, |archivo, cx| archivo.ve_a(punto, window, cx));
        }
    }

    /// Un archivo nombrado en el cuadro del principio: al lado, para no quitar de delante lo que se está escribiendo.
    fn abre_junto_a_lo_escrito(&mut self, ruta: PathBuf, punto: Option<Punto>, window: &mut Window, cx: &mut Context<Self>) {
        if self.abierto(&ruta, cx).is_none() && self.panel_de_archivos().is_none() {
            let archivo = self.nuevo_archivo(ruta.clone(), window, cx);
            self.pone(Puesto::Archivos(Pestanas::con(archivo, true), Tira::default()), Donde::AlLado, window, cx);
        }
        self.abre_archivo(ruta, punto, window, cx);
    }

    /// La ventana de cambios de esa carpeta, puesta delante. Si no está, se abre al lado.
    fn los_cambios_de(&mut self, proyecto: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Entity<Cambios> {
        let ya = self.mesa.todos().find_map(|hueco| match &hueco.cosa {
            Puesto::Cambios(otro, cambios) if *otro == proyecto => Some((hueco.id, cambios.clone())),
            _ => None,
        });
        if let Some((hueco, cambios)) = ya {
            self.enfoca(hueco, window, cx);
            return cambios;
        }
        let cambios = self.nuevos_cambios(proyecto.clone(), window, cx);
        self.pone(Puesto::Cambios(proyecto, cambios.clone()), Donde::AlLado, window, cx);
        cambios
    }

    fn nuevos_cambios(&mut self, proyecto: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Entity<Cambios> {
        let cambios = cx.new(|cx| Cambios::nuevo(proyecto, window, cx));
        cx.subscribe_in(&cambios, window, |este, cambios, aviso, window, cx| match aviso {
            AvisoCambios::Archivo(ruta) => este.abre_archivo(ruta.clone(), None, window, cx),
            // También los abiertos: sus marcas del margen son contra lo último guardado.
            AvisoCambios::Guardado => este.refresca(window, cx),
            // Eso es para comparar, y aquí solo hay una lista.
            AvisoCambios::Abierto(..) => {}
            AvisoCambios::QueChats => este.dice_los_chats(cambios, cx),
            AvisoCambios::Manda { hilo, recado, numeros } => este.manda_lo_comentado(cambios, *hilo, recado, numeros, window, cx),
            AvisoCambios::Arregla(recado) => este.deja_el_arreglo(cambios, recado, window, cx),
        })
        .detach();
        self.dice_los_chats(&cambios, cx);
        cambios
    }

    // -----------------------------------------------------------------------------------------
    // La ventana

    fn ventana_activa(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.activa = esta_delante(window);
        if !self.activa {
            return;
        }
        // Se ha vuelto a abrir Lup con una carpeta, desde una consola: se va a ella como si se hubiera elegido aquí.
        if let Some(carpeta) = guardado::la_que_piden(&guardado::sitio()) {
            self.pasa_a_proyecto(carpeta, window, cx);
            self.al_principio(&AlPrincipio, window, cx);
        }
        self.ya_se_ve(cx);
        if let Some(Puesto::Hilo(id)) = self.mesa.delante().map(|hueco| hueco.cosa.clone()) {
            self.vuelve_a_ver(id, cx);
            cx.dismiss_system_notification(&id.to_string()).detach();
        }
        self.mira_las_ias(cx);
        self.refresca(window, cx);
    }

    fn pon_tema(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let oscuro = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        tema::pon(Tintes::de(self.memoria.tema, oscuro), self.las_letras(), cx);
    }

    fn cambia_tema(&mut self, tema: Tema, window: &mut Window, cx: &mut Context<Self>) {
        self.memoria.tema = tema;
        self.pon_tema(window, cx);
        self.guarda(cx);
    }

    fn cambia_idioma(&mut self, idioma: Idioma, cx: &mut Context<Self>) {
        self.memoria.idioma = idioma;
        idioma.pon();
        cx.refresh_windows();
        self.guarda(cx);
    }

    fn puede_cerrarse(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(cierra) = self.al_cerrar_trabajando(window, cx) {
            return cierra;
        }
        let Some(detalle) = self.lo_que_se_corta(true, cx).filter(|_| !self.se_puede_cerrar) else {
            // Si no se ha podido guardar y aún no lo sabe, se queda abierta para que lo vea.
            return !self.se_despide(cx);
        };
        let este = cx.entity().downgrade();
        pregunta(t!("¿Cerrar {}?", crate::edicion::nombre()), detalle, t!("Cerrar de todas formas"), window, cx, move |window, cx| {
            let cierra = este.update(cx, |este, cx| {
                este.se_puede_cerrar = !este.se_despide(cx);
                este.se_puede_cerrar
            });
            if cierra.unwrap_or(true) {
                window.remove_window();
            }
        });
        false
    }

    fn lo_que_se_corta(&self, con_las_ias: bool, cx: &App) -> Option<String> {
        let (mut hilos, terminales) = self.a_medias(|_| true, cx);
        if !con_las_ias {
            hilos.clear();
        }
        let archivos = self.sin_guardar_donde(|_| true, cx);
        let en_los_hilos = self.vivos.values().map(|vivo| match vivo {
            Vivo::Charla(charla) => charla.read(cx).imagenes(),
            Vivo::Terminal { .. } => 0,
        });
        let al_empezar = self.lanzador.as_ref().map_or(0, |lanzador| lanzador.read(cx).imagenes());
        let lo_demas = que_se_corta(&hilos, &archivos, en_los_hilos.sum::<usize>() + al_empezar, &terminales);
        let las_copias = self.moviendo.as_ref().map(|algo| algo.si_se_cierra.clone());
        las_copias.into_iter().chain(lo_demas).reduce(|una, otra| format!("{una}\n{otra}"))
    }

    /// Los hilos con algo a medias y los programas que siguen en las terminales.
    fn a_medias(&self, cuales: impl Fn(&HiloGuardado) -> bool, cx: &App) -> (Vec<String>, Vec<String>) {
        let ids: Vec<u64> = self.memoria.hilos.iter().filter(|hilo| cuales(hilo)).map(|hilo| hilo.id).collect();
        let hilos = ids.iter().filter(|id| self.ocupado(**id, cx)).map(|id| self.titulo(*id, cx)).collect();
        (hilos, ids.iter().filter_map(|id| self.en_marcha(*id, cx)).collect())
    }

    // -----------------------------------------------------------------------------------------
    // Las órdenes

    fn al_hilo_nuevo(&mut self, _: &HiloNuevo, window: &mut Window, cx: &mut Context<Self>) {
        self.hilo_nuevo(window, cx);
    }

    fn hilo_nuevo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mesa.tapada() {
            // En el principio ya se está donde se empieza uno; comparando, se va a él.
            return self.al_principio(&AlPrincipio, window, cx);
        }
        if let Some(hueco) = self.mesa.busca_aqui(Puesto::es_el_lanzador) {
            self.agrandado = None;
            return self.enfoca(hueco, window, cx);
        }
        let lanzador = self.el_lanzador(window, cx);
        self.pone(Puesto::Lanzador(lanzador), Donde::AlLado, window, cx);
    }

    fn al_terminal_nuevo(&mut self, _: &TerminalNuevo, window: &mut Window, cx: &mut Context<Self>) {
        let carpeta = self.donde_se_mira().or_else(crate::ias::casa).unwrap_or_default();
        self.abre_terminal(carpeta, Donde::Debajo, window, cx);
    }

    fn al_ver_cambios(&mut self, _: &VeCambios, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Copia { encargo, raiz, .. }) = self.en_copia.clone() {
            return self.compara(encargo, Some(&raiz), window, cx);
        }
        if let Some(proyecto) = self.memoria.proyecto.clone() {
            self.los_cambios_de(proyecto, window, cx);
        }
    }

    fn al_cerrar_hueco(&mut self, _: &CierraHueco, window: &mut Window, cx: &mut Context<Self>) {
        if self.mesa.tapada() {
            // Lo que se tiene delante es el principio: lo de debajo no se ve, y no se toca.
            self.deja_el_principio(window, cx);
        } else if let Some(id) = self.mesa.activo().map(|hueco| hueco.id) {
            self.cierra_lo_que_se_ve(id, window, cx);
        }
    }

    fn al_lateral(&mut self, _: &MuestraLateral, window: &mut Window, cx: &mut Context<Self>) {
        self.memoria.lateral = !self.memoria.lateral;
        self.suelta_la_lista(window, cx);
        self.guarda(cx);
    }

    fn al_siguiente(&mut self, _: &Siguiente, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(hueco) = self.mesa.vecino(1) {
            self.enfoca(hueco, window, cx);
        }
    }

    fn al_anterior(&mut self, _: &Anterior, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(hueco) = self.mesa.vecino(-1) {
            self.enfoca(hueco, window, cx);
        }
    }

    fn al_hueco(&mut self, Hueco(cual): &Hueco, window: &mut Window, cx: &mut Context<Self>) {
        let hueco = self.mesa.huecos().nth(*cual).map(|hueco| hueco.id);
        if let Some(hueco) = hueco {
            self.enfoca(hueco, window, cx);
        }
    }

    fn al_que_espera(&mut self, _: &AlQueEspera, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.a_quien_toca(cx) {
            self.abre_hilo(id, false, window, cx);
        }
    }

    fn al_mover(&mut self, a_la_derecha: bool, cx: &mut Context<Self>) {
        let antes = self.cuantas_columnas();
        if let Some(id) = self.mesa.activo().map(|hueco| hueco.id)
            && self.mesa.mueve(id, a_la_derecha)
        {
            self.iguala(antes, cx);
            self.a_la_vista = true;
            self.guarda(cx);
        }
    }

    fn abre_paleta(&mut self, solo_archivos: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.paleta.take().is_some() {
            return self.vuelve(window, cx);
        }
        let grupos = self.grupos_de_la_paleta(cx);
        let archivos = self.archivos.clone();
        let dicho = self.donde_buscar(cx);
        let paleta = cx.new(|cx| Paleta::nueva(grupos, archivos, solo_archivos, dicho, window, cx));
        let oye = cx.subscribe_in(&paleta, window, |este, _, aviso, window, cx| {
            este.paleta = None;
            if !matches!(aviso, AvisoPaleta::Cierra) {
                // Lo elegido se hace en el taller: con la ventana delante no se vería.
                este.tu_sistema = None;
            }
            este.vuelve(window, cx);
            match aviso {
                AvisoPaleta::Elige(eleccion) => este.elegido(eleccion.clone(), window, cx),
                AvisoPaleta::VeA(hallado) => este.abre_lo_dicho(hallado, window, cx),
                AvisoPaleta::Cierra => {}
            }
        });
        self.paleta = Some((paleta, oye));
        cx.notify();
    }

    /// Devuelve el foco a lo que se tiene delante.
    fn vuelve(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((panel, _)) = &self.tu_sistema {
            window.focus(&panel.focus_handle(cx), cx);
        } else if let Some(foco) = self.foco_de_encima(cx) {
            window.focus(&foco, cx);
        } else if let Some(id) = self.mesa.activo().map(|hueco| hueco.id) {
            self.enfoca(id, window, cx);
        }
        cx.notify();
    }

    fn elegido(&mut self, eleccion: Eleccion, window: &mut Window, cx: &mut Context<Self>) {
        use crate::paleta::Mando;
        match eleccion {
            Eleccion::Hilo(id) => self.abre_hilo(id, false, window, cx),
            Eleccion::Proyecto(proyecto) => self.pasa_a_proyecto(proyecto, window, cx),
            Eleccion::Archivo(ruta, punto) => {
                if let Some(carpeta) = self.donde_se_mira() {
                    self.abre_archivo(carpeta.join(ruta), punto, window, cx);
                }
            }
            Eleccion::Comparar(encargo) => self.compara(encargo, None, window, cx),
            Eleccion::Mando(mando) => match mando {
                Mando::Principio => self.al_principio(&AlPrincipio, window, cx),
                Mando::HiloNuevo => self.hilo_nuevo(window, cx),
                Mando::TerminalNuevo => self.al_terminal_nuevo(&TerminalNuevo, window, cx),
                Mando::Buscar => self.al_buscar_en_todos(&BuscaEnTodos, window, cx),
                Mando::Cambios => self.al_ver_cambios(&VeCambios, window, cx),
                Mando::Esquema => self.al_ver_esquema(&VeEsquema, window, cx),
                Mando::OtraCarpeta => self.elige_carpeta(window, cx),
                Mando::TusIas => self.abre_tus_ias(None, None, window, cx),
                Mando::Claves => self.abre_las_claves(window, cx),
                Mando::Ayuda => self.abre_la_ayuda(window, cx),
                Mando::Largos => self.abre_los_largos(window, cx),
                Mando::Memoria => self.al_ver_la_memoria(&VeMemoria, window, cx),
                Mando::TuSistema => self.abre_tu_sistema(window, cx),
                Mando::Movil => self.abre_el_movil(window, cx),
                Mando::Lateral => self.al_lateral(&MuestraLateral, window, cx),
                Mando::Tema(tema) => self.cambia_tema(tema, window, cx),
                Mando::Idioma(idioma) => self.cambia_idioma(idioma, cx),
                Mando::LetraMas => self.cambia_letra(1., window, cx),
                Mando::LetraMenos => self.cambia_letra(-1., window, cx),
                Mando::Letra => self.abre_la_letra(window, cx),
                Mando::CierraHueco => self.al_cerrar_hueco(&CierraHueco, window, cx),
                Mando::Agranda => self.al_agrandar(&Agranda, window, cx),
                Mando::Foco => self.al_foco(&Foco, window, cx),
                Mando::Escritorio(cual) => self.al_escritorio(&AlEscritorio(cual), window, cx),
                Mando::Manda(cual) => self.al_mandar(&Manda(cual), window, cx),
                Mando::Clase(hoja) => self.ve_la_clase(hoja, window, cx),
                Mando::Sitio => self.abre_o_cierra_los_sitios(window, cx),
                Mando::SinRed => Clase::sin_red(cx),
            },
        }
    }

}

fn para_guardar(puesto: &Puesto, cx: &App) -> Option<HuecoGuardado> {
    match puesto {
            Puesto::Hilo(id) => Some(HuecoGuardado::Hilo(*id)),
            Puesto::Archivos(pestanas, _) => Some(HuecoGuardado::Archivo(pestanas.activa().read(cx).ruta.clone())),
            Puesto::Cambios(proyecto, _) => Some(HuecoGuardado::Cambios(proyecto.clone())),
            // Lo que enseña no sigue ahí al volver a abrir Lup.
            Puesto::Lanzador(_) | Puesto::Esquema(..) | Puesto::Clase(_) => None,
    }
}

/// Lo estrecha que puede quedar una columna sin que moleste leer en ella.
const ANCHO_COMODO: f32 = 440.;

/// Lo que se corta si se cierra Lup, con su nombre y cada cosa en su línea. `None`: no se corta nada.
fn que_se_corta(hilos: &[String], archivos: &[String], imagenes: usize, terminales: &[String]) -> Option<String> {
    let mut frases = vec![];
    match hilos {
        [] => {}
        [uno] => frases.push(t!("«{uno}» está a medias: se para donde esté.")),
        varios => {
            frases.push(t!("{} hilos están a medias ({}): se paran donde estén.", varios.len(), enumera(varios)));
        }
    }
    match archivos {
        [] => {}
        [uno] => frases.push(t!("«{uno}» tiene cambios sin guardar: se pierden.")),
        varios => {
            frases.push(t!("{} archivos tienen cambios sin guardar ({}): se pierden.", varios.len(), enumera(varios)));
        }
    }
    match imagenes {
        0 => {}
        1 => frases.push(t!("Hay una imagen sin mandar: se pierde.").into()),
        varias => frases.push(t!("Hay {varias} imágenes sin mandar: se pierden.")),
    }
    match terminales {
        [] => {}
        [uno] => frases.push(t!("En la terminal sigue «{uno}»: se corta.")),
        varios => {
            frases.push(t!("En {} terminales sigue algo en marcha ({}): se corta.", varios.len(), enumera(varios)));
        }
    }
    (!frases.is_empty()).then(|| frases.join("\n"))
}

/// «uno», «dos» y «tres». Cada nombre una vez, y de una lista larga solo los primeros.
pub fn enumera(nombres: &[String]) -> String {
    let mut distintos: Vec<String> = vec![];
    for nombre in nombres.iter().map(|nombre| format!("«{nombre}»")) {
        if !distintos.contains(&nombre) {
            distintos.push(nombre);
        }
    }
    if distintos.len() > 4 {
        let sobran = distintos.split_off(3).len();
        distintos.push(t!("{sobran} más"));
    }
    let ultimo = distintos.pop().unwrap_or_default();
    if distintos.is_empty() { ultimo } else { t!("{} y {ultimo}", distintos.join(", ")) }
}

/// Una pregunta antes de algo que no tiene vuelta atrás.
fn pregunta(
    titulo: String,
    detalle: impl Into<SharedString>,
    hazlo: &'static str,
    window: &mut Window,
    cx: &mut App,
    al_aceptar: impl Fn(&mut Window, &mut App) + 'static,
) {
    let (detalle, al_aceptar) = (detalle.into(), Rc::new(al_aceptar));
    window.open_alert_dialog(cx, move |dialogo, _, _| {
        let al_aceptar = al_aceptar.clone();
        dialogo
            .title(titulo.clone())
            .description(detalle.clone())
            .button_props(DialogButtonProps::default().ok_text(hazlo).cancel_text(t!("Seguir como estaba")).show_cancel(true))
            .on_ok(move |_, window, cx| {
                al_aceptar(window, cx);
                true
            })
    });
}

impl Taller {
    /// La lista de la izquierda y lo que se tiene delante.
    fn el_cuerpo(&self, lateral: Option<AnyElement>, delante: AnyElement) -> Div {
        div().flex_1().min_h_0().child(
            h_resizable("cuerpo")
                .with_state(&self.cuerpo)
                .with_handle_appearance(asa())
                .when_some(lateral, |cuerpo, lateral| {
                    cuerpo.child(resizable_panel().size(px(270.)).size_range(px(210.)..px(460.)).fixed().child(lateral))
                })
                .child(resizable_panel().child(delante)),
        )
    }

    /// Cómo está la noche: entera al empezar, y con más viento cuanto más se trabaja.
    fn ambiente(&self, cx: &App) -> Ambiente {
        let solo_el_lanzador = self.mesa.cuantos() == 1 && self.mesa.activo().is_some_and(|hueco| hueco.cosa.es_el_lanzador());
        let trabaja = |hueco: &mesa::Hueco<Puesto>| matches!(hueco.cosa, Puesto::Hilo(id) if self.estado(id, cx) == Estado::Trabaja);
        if solo_el_lanzador || (self.mesa.tapada() && self.comparando.is_none()) {
            Ambiente::Principio
        } else if self.mesa.huecos().any(trabaja) {
            Ambiente::Trabaja
        } else {
            Ambiente::Espera
        }
    }
}

impl Render for Taller {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        capas::empieza(cx);
        self.regla.update(cx, |regla, _| regla.empieza());
        self.crestas.update(cx, |crestas, _| crestas.empieza());
        Duna::pon(self.ambiente(cx), cx);
        let t = cx.t();
        let visor = self.visor.as_ref().map(|(visor, _)| visor.clone());
        let a_solas = self.el_que_va_a_solas().filter(|_| visor.is_none());
        let delante = match (&self.comparando, self.lanzador.clone()) {
            // A toda la ventana: lo de debajo ni se pinta, y así tampoco se le da con el ratón ni con el teclado.
            _ if visor.is_some() || a_solas.is_some() => Empty.into_any_element(),
            (Some(comparar), _) if self.mesa.tapada() => self.pinta_lo_comparado(comparar, window, cx),
            (_, Some(lanzador)) if self.mesa.tapada() => self.pinta_el_principio(lanzador, cx),
            _ => self.pinta_la_mesa(window, cx),
        };
        let lateral = (self.memoria.lateral && visor.is_none() && a_solas.is_none()).then(|| self.lateral(cx).into_any_element());
        div()
            .v_flex()
            .relative()
            .size_full()
            .text_color(t.lana())
            .key_context("Lup")
            .track_focus(&self.foco)
            .on_mouse_down(MouseButton::Left, cx.listener(|este, _, window, cx| este.recoge_el_teclado(window, cx)))
            .capture_key_up(cx.listener(|este, suceso: &KeyUpEvent, _, _| este.repetidas.suelta(&suceso.keystroke)))
            .on_action(cx.listener(Self::al_principio))
            .on_action(cx.listener(Self::al_escapar))
            .on_action(cx.listener(Self::al_hilo_nuevo))
            .on_action(cx.listener(Self::al_terminal_nuevo))
            .on_action(cx.listener(Self::al_ver_cambios))
            .on_action(cx.listener(Self::al_ver_la_memoria))
            .on_action(cx.listener(Self::al_ver_esquema))
            .on_action(cx.listener(Self::al_ver_la_clase))
            .on_action(cx.listener(Self::al_cerrar_hueco))
            .on_action(cx.listener(Self::al_lateral))
            .on_action(cx.listener(Self::al_buscar_en_todos))
            .on_action(cx.listener(Self::al_siguiente))
            .on_action(cx.listener(Self::al_anterior))
            .on_action(cx.listener(Self::al_hueco))
            .on_action(cx.listener(Self::al_que_espera))
            .on_action(cx.listener(|este, _: &PestanaSiguiente, window, cx| este.a_la_vecina(1, window, cx)))
            .on_action(cx.listener(|este, _: &PestanaAnterior, window, cx| este.a_la_vecina(-1, window, cx)))
            .on_action(cx.listener(|este, _: &AbrePaleta, window, cx| este.abre_paleta(false, window, cx)))
            .on_action(cx.listener(|este, _: &BuscaArchivo, window, cx| este.abre_paleta(true, window, cx)))
            .on_action(cx.listener(|este, _: &LetraMas, window, cx| este.cambia_letra(1., window, cx)))
            .on_action(cx.listener(|este, _: &LetraMenos, window, cx| este.cambia_letra(-1., window, cx)))
            .on_action(cx.listener(Self::a_la_letra_de_siempre))
            .on_action(cx.listener(Self::al_foco))
            .on_action(cx.listener(Self::al_escritorio))
            .on_action(cx.listener(Self::al_mandar))
            .on_action(cx.listener(Self::al_ir_hacia))
            .on_action(cx.listener(Self::al_agrandar))
            .on_action(cx.listener(|este, _: &MueveDerecha, _, cx| este.al_mover(true, cx)))
            .on_action(cx.listener(|este, _: &MueveIzquierda, _, cx| este.al_mover(false, cx)))
            .map(|todo| match (visor, a_solas) {
                (Some(visor), _) => todo.child(visor),
                (_, Some(charla)) => todo.child(self.pinta_el_foco(charla, cx)),
                _ => todo.child(self.barra(window, cx)).child(self.el_cuerpo(lateral, delante)),
            })
            .children(self.las_carpetas_abiertas(cx))
            .children(self.los_sitios_abiertos(cx))
            .children(self.el_gasto_abierto(cx))
            .children(self.quien_te_necesita(cx))
            // Por delante también de lo que se mueve. El buscador, delante de «Tu sistema».
            .children(self.tu_sistema.as_ref().map(|(panel, _)| deferred(panel.clone()).with_priority(1)))
            .children(self.paleta.as_ref().map(|(paleta, _)| deferred(paleta.clone()).with_priority(1)))
            .children(self.ayuda.as_ref().map(|(panel, _)| deferred(panel.clone()).with_priority(1)))
            .children(self.hoja.as_ref().map(|(panel, _)| deferred(panel.clone()).with_priority(1)))
            .children(self.el_panel_del_movil())
            .children(self.letra.as_ref().map(|(panel, _)| deferred(panel.clone()).with_priority(1)))
            .children(self.agentes.as_ref().map(|(hoja, _)| deferred(hoja.clone()).with_priority(1)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::que_se_corta;

    fn corta(hilos: &[&str], archivos: &[&str], terminales: &[&str]) -> Option<String> {
        let [hilos, archivos, terminales] =
            [hilos, archivos, terminales].map(|unos| unos.iter().map(ToString::to_string).collect::<Vec<_>>());
        que_se_corta(&hilos, &archivos, 0, &terminales)
    }

    #[test]
    fn las_imagenes_sin_mandar_no_se_guardan_y_se_dice() {
        let corta = |imagenes| que_se_corta(&[], &[], imagenes, &[]);
        assert_eq!(corta(0), None);
        assert_eq!(corta(1).as_deref(), Some("Hay una imagen sin mandar: se pierde."));
        assert_eq!(corta(3).as_deref(), Some("Hay 3 imágenes sin mandar: se pierden."));
    }

    #[test]
    fn sin_nada_a_medias_se_cierra_sin_preguntar() {
        assert_eq!(corta(&[], &[], &[]), None);
    }

    #[test]
    fn la_pregunta_nombra_lo_que_se_corta() {
        for (que, frase) in [
            (corta(&["Menú"], &[], &[]), "«Menú» está a medias: se para donde esté."),
            (corta(&["Menú", "Pie"], &[], &[]), "2 hilos están a medias («Menú» y «Pie»): se paran donde estén."),
            (corta(&[], &["a.md"], &[]), "«a.md» tiene cambios sin guardar: se pierden."),
            (
                corta(&[], &["a.md", "b.md", "c.md"], &[]),
                "3 archivos tienen cambios sin guardar («a.md», «b.md» y «c.md»): se pierden.",
            ),
            (corta(&[], &[], &["npm"]), "En la terminal sigue «npm»: se corta."),
            (corta(&[], &[], &["npm", "node"]), "En 2 terminales sigue algo en marcha («npm» y «node»): se corta."),
        ] {
            assert_eq!(que.as_deref(), Some(frase));
        }
    }

    #[test]
    fn cada_cosa_va_en_su_linea() {
        assert_eq!(
            corta(&["Menú"], &["a.md"], &["npm"]).unwrap().lines().collect::<Vec<_>>(),
            [
                "«Menú» está a medias: se para donde esté.",
                "«a.md» tiene cambios sin guardar: se pierden.",
                "En la terminal sigue «npm»: se corta.",
            ]
        );
    }

    #[test]
    fn no_se_repite_un_nombre_ni_se_hace_una_lista_larguisima() {
        // Lo mismo encargado a dos IA a la vez: dos hilos con el mismo nombre.
        assert_eq!(
            corta(&["Menú", "Menú"], &[], &[]).as_deref(),
            Some("2 hilos están a medias («Menú»): se paran donde estén.")
        );
        let muchos = corta(&[], &["a", "b", "c", "d", "e", "f"], &[]).unwrap();
        assert_eq!(muchos, "6 archivos tienen cambios sin guardar («a», «b», «c» y 3 más): se pierden.");
        let justos = corta(&[], &["a", "b", "c", "d"], &[]).unwrap();
        assert_eq!(justos, "4 archivos tienen cambios sin guardar («a», «b», «c» y «d»): se pierden.");
    }
}
