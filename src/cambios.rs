// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que ha cambiado en el proyecto, para repasarlo, comentarlo, quitarlo y guardarlo en git. O en una copia, para
//! compararla con las otras.
//!
//! Aquí está lo que sabe la vista y cómo se entera. Cómo se ve cada parte y lo que se puede hacer con ella, en su archivo.

mod arreglalo;
mod cabecera;
mod colores;
mod comentarios;
mod comprobaciones;
mod escribir;
mod filas;
mod guardar;
mod hoja;
mod indice;
mod leer;
mod lista;
mod mandar;
mod parche;
mod pie;
mod quitar;
mod rama;
mod subir;
mod tocar;
mod turno;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;

use crate::copias::{self, Comparada, Copia};
use crate::ias::Ia;
use crate::idioma::{di, t};
use crate::marcar::Marcado;
use crate::repo::{self, Foto, Tocado};
pub use comentarios::Revision;
use comentarios::Comentario;
use escribir::{Eligiendo, Escribe};
use filas::{Fila, Uno};
use leer::Parche;
use mandar::Manda;
use rama::Subida;
use tocar::Dicho;
pub use turno::{Cuenta, Turno, Turnos};

pub enum AvisoCambios {
    Archivo(PathBuf),
    /// Se ha guardado, quitado o traído algo: fuera de aquí también cambia lo que se ve.
    Guardado,
    /// Se ha abierto o cerrado este en la lista de una copia: al comparar se hace lo mismo en las demás.
    Abierto(String, bool),
    /// Hace falta saber qué chats hay en esta carpeta: se contesta con `pon_chats`.
    QueChats,
    /// Mandar esto a ese chat, o a uno nuevo. Si llega, se contesta con `se_han_mandado`.
    Manda { hilo: Option<u64>, recado: String, numeros: Vec<u64> },
    /// Dejar esto escrito en el chat que toque, sin mandarlo.
    Arregla(String),
}

/// Un chat que trabaja en esta carpeta.
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub hilo: u64,
    pub ia: Ia,
    pub titulo: String,
    pub trabaja: bool,
}

/// Lo que se está mirando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mira {
    /// Lo que hay sin guardar en git.
    Todo,
    /// Lo que ha cambiado desde que se le escribió por última vez a ese chat. `None`: aún no se le ha escrito a ninguno.
    LoUltimo(Option<u64>),
}

enum Mirado {
    Mirando,
    Foto,
    SinGit(String),
}

/// Lo que se abre encima de la vista.
enum Hoja {
    Manda(Manda),
    /// La rama: subirla, traer lo de fuera, crear otra.
    Rama,
    /// Quitar todo lo que cambia un archivo.
    Quita(Tocado),
}

pub struct Cambios {
    pub proyecto: PathBuf,
    /// La copia de la que son. Se cuentan desde que se hizo, y aquí solo se miran: no se guardan en git.
    copia: Option<Copia>,
    mira: Mira,
    /// Por dónde iba el turno que se mira la última vez que se supo.
    iba: Option<(u64, bool, usize, Option<u64>)>,
    /// Los chats de esta carpeta, el último con el que se ha hablado delante.
    chats: Vec<Chat>,
    /// Con la que se abriría uno nuevo.
    nuevo: Ia,
    mirado: Mirado,
    /// Lo que dice git, se mire lo que se mire.
    foto: Foto,
    /// Con qué se compara, si no es con lo último guardado.
    comparada: Option<Comparada>,
    /// Los que salen en la lista. En lo último de una IA, primero los que consta que son suyos, que son estos.
    tocados: Vec<Tocado>,
    suyos: usize,
    cuentas: HashMap<String, (usize, usize)>,
    /// Los que se han dado por vistos y siguen como estaban.
    vistos: HashSet<String>,
    /// Los que no se guardan. Se apunta lo quitado, para que lo nuevo venga elegido.
    fuera: HashSet<String>,
    parches: HashMap<String, Rc<Parche>>,
    /// La última lectura pedida de cada uno: si otra llega más tarde, no vale.
    pedidos: HashMap<String, usize>,
    abiertos: HashSet<String>,
    /// Aún no se ha abierto ninguno por su cuenta.
    por_abrir: bool,
    mirando: bool,
    mirar_luego: bool,

    comentarios: Vec<Comentario>,
    filas: Vec<Fila>,
    llaves: Vec<u64>,
    lista: ListState,
    /// La columna es estrecha. Se apunta antes de dibujar: mientras se dibuja la lista no se le puede preguntar.
    estrecha: bool,
    /// El trozo en el que se está, con el teclado o con el ratón.
    aqui: Option<(String, usize)>,
    /// El archivo que se está abriendo para ir a su primer trozo, o al último.
    va_a: Option<(String, bool)>,
    eligiendo: Option<Eligiendo>,
    escribe: Option<Escribe>,
    hoja: Option<Hoja>,
    foco_hoja: FocusHandle,
    subida: Subida,

    mensaje: Entity<TextareaState>,
    guardando: bool,
    /// Se está quitando o preparando algo: de uno en uno.
    tocando: bool,
    /// Lo último que se ha hecho o que no ha salido.
    dicho: Option<Dicho>,
    /// La comprobación de la que se está trayendo el fallo.
    arreglando: Option<(String, Task<()>)>,
    marcado: Marcado,
    /// Al bajar el botón había algo marcado: ese clic es para desmarcarlo.
    habia_marcado: bool,
    foco: FocusHandle,
    _oyen: Vec<Subscription>,
}

impl EventEmitter<AvisoCambios> for Cambios {}

impl Focusable for Cambios {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

/// Lo que se averigua fuera de la pantalla.
struct Hay {
    foto: Foto,
    comparada: Option<Comparada>,
    vistos: HashSet<String>,
}

impl Cambios {
    pub fn nuevo(proyecto: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::con(proyecto, None, window, cx)
    }

    pub fn de_una_copia(copia: Copia, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::con(copia.carpeta(), Some(copia), window, cx)
    }

    /// Cuántos archivos han cambiado en la copia, y las líneas que pone y quita. `None`: aún no se sabe, o no se puede.
    pub fn resumen(&self) -> Option<(usize, (usize, usize))> {
        self.comparada.as_ref().map(|comparada| (comparada.foto.tocados.len(), comparada.total()))
    }

    /// Los de la copia que no se dejan leer.
    pub fn sin_leer(&self) -> &[String] {
        self.comparada.as_ref().map_or(&[], |comparada| &comparada.sin_leer)
    }

    /// Aún no ha contestado git la primera vez.
    pub fn mirando(&self) -> bool {
        matches!(self.mirado, Mirado::Mirando)
    }

    fn con(proyecto: PathBuf, copia: Option<Copia>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mensaje = cx.new(|cx| {
            TextareaState::new(window, cx).auto_grow(1, 5).placeholder(t!("Qué has cambiado, en una frase"))
        });
        let oye = cx.subscribe_in(&mensaje, window, |este, _, suceso: &InputEvent, window, cx| match suceso {
            InputEvent::PressEnter { secondary: true, .. } => este.guarda(window, cx),
            _ => cx.notify(),
        });
        let mira_los_comentarios = cx.observe_global::<Revision>(|este, cx| este.rehaz(cx));
        let mira_los_turnos = cx.observe_global::<Turnos>(Self::ha_seguido);
        let se_cierra = cx.on_release(|este, cx| este.apunta_lo_escrito(cx));
        let mut este = Self {
            proyecto,
            por_abrir: copia.is_some(),
            copia,
            mira: Mira::Todo,
            iba: None,
            chats: vec![],
            nuevo: Ia::Claude,
            mirado: Mirado::Mirando,
            foto: Foto::default(),
            comparada: None,
            tocados: vec![],
            suyos: 0,
            cuentas: HashMap::new(),
            vistos: HashSet::new(),
            fuera: HashSet::new(),
            parches: HashMap::new(),
            pedidos: HashMap::new(),
            abiertos: HashSet::new(),
            mirando: false,
            mirar_luego: false,
            comentarios: vec![],
            filas: vec![],
            llaves: vec![],
            lista: ListState::new(0, ListAlignment::Top, px(500.)),
            estrecha: false,
            aqui: None,
            va_a: None,
            eligiendo: None,
            escribe: None,
            hoja: None,
            foco_hoja: cx.focus_handle(),
            subida: Subida::nueva(window, cx),
            mensaje,
            guardando: false,
            tocando: false,
            dicho: None,
            arreglando: None,
            marcado: Marcado::nuevo(cx, |este: &mut Self, piezas, _, cx| este.dice_sus_textos(piezas, cx)),
            habia_marcado: false,
            foco: cx.focus_handle(),
            _oyen: vec![oye, mira_los_comentarios, mira_los_turnos, se_cierra],
        };
        este.repasa(cx);
        este
    }

    /// La carpeta de arriba del repositorio.
    pub fn raiz(&self) -> &std::path::Path {
        &self.foto.raiz
    }

    pub fn pon_chats(&mut self, chats: Vec<Chat>, nuevo: Ia, cx: &mut Context<Self>) {
        if self.chats != chats || self.nuevo != nuevo {
            (self.chats, self.nuevo) = (chats, nuevo);
            self.elige_a_quien(cx);
            cx.notify();
        }
    }

    fn chat(&self, hilo: u64) -> Option<&Chat> {
        self.chats.iter().find(|chat| chat.hilo == hilo)
    }

    /// Lo último de un chat, que es lo que se pide desde él.
    pub fn mira_lo_ultimo(&mut self, hilo: u64, cx: &mut Context<Self>) {
        self.pasa_a_mirar(Mira::LoUltimo(Some(hilo)), cx);
    }

    fn pasa_a_mirar(&mut self, mira: Mira, cx: &mut Context<Self>) {
        self.por_abrir = matches!(mira, Mira::LoUltimo(_));
        if self.mira != mira {
            self.mira = mira;
            // De una manera y de otra, las líneas son otras.
            self.parches.clear();
            self.pedidos.clear();
            self.abiertos.clear();
            self.tocados.clear();
            self.cuentas.clear();
            self.comparada = None;
            self.aqui = None;
            self.dicho = None;
            self.mirado = Mirado::Mirando;
            self.rehaz(cx);
        }
        self.repasa(cx);
    }

    /// Alguna IA ha dado un paso. Si es la que se mira y ha tocado algo más, se vuelve a mirar.
    fn ha_seguido(&mut self, cx: &mut Context<Self>) {
        let va = self.turno(cx).map(|turno| turno.por_donde_va());
        if std::mem::replace(&mut self.iba, va) != va && va.is_some() {
            self.repasa(cx);
        }
        cx.notify();
    }

    /// El turno que se está mirando.
    fn turno(&self, cx: &App) -> Option<Turno> {
        match self.mira {
            Mira::LoUltimo(Some(hilo)) => Turnos::del(hilo, cx).cloned(),
            _ => None,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Enterarse

    pub fn repasa(&mut self, cx: &mut Context<Self>) {
        // De uno en uno: con una IA trabajando se pide muchas veces seguidas.
        if std::mem::replace(&mut self.mirando, true) {
            self.mirar_luego = true;
            return;
        }
        let (proyecto, copia, turno, de) = (self.proyecto.clone(), self.copia.clone(), self.turno(cx), self.mira);
        let vistos = Revision::vistos(cx);
        let mira = cx.background_spawn(async move {
            if let Some(copia) = copia {
                let comparada = copias::mira(&copia)?;
                return Ok(Hay { foto: comparada.foto.clone(), comparada: Some(comparada), vistos: HashSet::new() });
            }
            let (foto, comparada) = std::thread::scope(|juntas| {
                let comparada = juntas.spawn(|| turno.and_then(|turno| turno.compara()));
                (repo::mira(&proyecto), comparada.join().unwrap_or_default())
            });
            let foto = foto?;
            let siguen = vistos.into_iter().filter(|(raiz, ruta, huella)| *raiz == foto.raiz && leer::huella_en(raiz, ruta) == *huella);
            let vistos = siguen.map(|(_, ruta, _)| ruta).collect();
            anyhow::Ok(Hay { foto, comparada, vistos })
        });
        cx.spawn(async move |este, cx| {
            let hay = mira.await;
            este.update(cx, |este, cx| {
                este.mirando = false;
                // Si entretanto se ha pasado a mirar otra cosa, esto ya no vale.
                if este.mira == de {
                    este.llega(hay, cx);
                }
                if std::mem::take(&mut este.mirar_luego) || este.mira != de {
                    este.repasa(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn llega(&mut self, hay: anyhow::Result<Hay>, cx: &mut Context<Self>) {
        match hay {
            Ok(Hay { foto, comparada, vistos }) => {
                // Sacar el último trozo que había preparado no puede acabar guardando el archivo entero.
                let sacados = self.foto.preparados.iter().filter(|(ruta, cuanto)| {
                    **cuanto == repo::Preparado::Parte && !foto.preparados.contains_key(*ruta)
                });
                self.fuera.extend(sacados.map(|(ruta, _)| ruta.clone()));
                // Si no se ha guardado por esto, ya lo dice el pie, y se quitará solo cuando se arregle.
                if self.dicho.as_ref().is_some_and(|dicho| foto.traba.as_ref() == Some(&dicho.texto)) {
                    self.dicho = None;
                }
                (self.foto, self.comparada, self.vistos) = (foto, comparada, vistos);
                self.mirado = Mirado::Foto;
                self.pon_los_tocados(cx);
            }
            Err(error) => {
                self.mirado = Mirado::SinGit(error.to_string());
                self.tocados.clear();
            }
        }
        self.abre_los_primeros();
        self.parches.retain(|ruta, _| self.tocados.iter().any(|tocado| &tocado.ruta == ruta));
        // Los que estaban abiertos se vuelven a leer: pueden haber cambiado.
        let abiertos: Vec<Tocado> = self.tocados.iter().filter(|t| self.abiertos.contains(&t.ruta)).cloned().collect();
        abiertos.into_iter().for_each(|tocado| self.lee_parche(tocado, cx));
        self.rehaz(cx);
        if self.copia.is_none() && matches!(self.mirado, Mirado::Foto) {
            self.cuenta_las_lineas(cx);
            self.mira_la_rama(cx);
        }
    }

    fn pon_los_tocados(&mut self, cx: &mut Context<Self>) {
        let de_la_comparada = |comparada: &Comparada| (comparada.foto.tocados.clone(), comparada.cuentas.clone());
        let (tocados, turno) = match (&self.comparada, self.mira) {
            (_, Mira::Todo) if self.copia.is_none() => (self.foto.tocados.clone(), None),
            (Some(comparada), _) => {
                let (tocados, cuentas) = de_la_comparada(comparada);
                self.cuentas = cuentas;
                (tocados, self.turno(cx))
            }
            // Sin el retrato solo se sabe qué archivos ha tocado: salen enteros, desde lo último guardado.
            (None, _) => match self.turno(cx) {
                Some(turno) => {
                    let suyos = self.foto.tocados.iter().filter(|tocado| turno.es_suyo(tocado));
                    (suyos.cloned().collect(), Some(turno))
                }
                None => (vec![], None),
            },
        };
        let (suyos, otros): (Vec<Tocado>, Vec<Tocado>) = match &turno {
            Some(turno) => tocados.into_iter().partition(|tocado| turno.es_suyo(tocado)),
            None => (tocados, vec![]),
        };
        self.suyos = suyos.len();
        self.tocados = suyos.into_iter().chain(otros).collect();
    }

    /// Los primeros salen ya abiertos, si no son largos: a comparar y a ver lo último se viene a leerlos.
    fn abre_los_primeros(&mut self) {
        if !self.por_abrir || self.tocados.is_empty() {
            return;
        }
        let corto = |ruta: &str| self.cuentas.get(ruta).is_none_or(|(pone, quita)| pone + quita <= 200);
        let primeros = self.tocados.iter().take(4).map(|tocado| &tocado.ruta);
        self.abiertos.extend(primeros.filter(|ruta| corto(ruta) && !self.vistos.contains(*ruta)).cloned());
        self.por_abrir = false;
    }

    /// Las de cada archivo desde lo último guardado. Aparte, porque la lista no tiene que esperar a contarlas.
    fn cuenta_las_lineas(&mut self, cx: &mut Context<Self>) {
        if self.mira != Mira::Todo {
            return;
        }
        let raiz = self.foto.raiz.clone();
        let cuenta = cx.background_spawn(async move { copias::desde(&raiz, "HEAD").map(|comparada| comparada.cuentas) });
        cx.spawn(async move |este, cx| {
            let Ok(cuentas) = cuenta.await else { return };
            este.update(cx, |este, cx| {
                if este.mira == Mira::Todo {
                    este.cuentas = cuentas;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// El mismo archivo, como lo cuenta git: lo que se mira puede no ir desde lo último guardado.
    fn de_git(&self, ruta: &str) -> Option<&Tocado> {
        self.foto.tocados.iter().find(|tocado| tocado.ruta == ruta)
    }

    fn lee_parche(&mut self, tocado: Tocado, cx: &mut Context<Self>) {
        let (raiz, ruta, comparada) = (self.foto.raiz.clone(), tocado.ruta.clone(), self.comparada.clone());
        let de_git = self.de_git(&ruta).filter(|_| self.copia.is_none() && self.foto.preparados.contains_key(&ruta)).cloned();
        let vez = self.pedidos.entry(ruta.clone()).or_default();
        *vez += 1;
        let vez = *vez;
        let lee = cx.background_spawn(async move { leer::lee(&raiz, &tocado, comparada.as_ref(), de_git.as_ref()) });
        cx.spawn(async move |este, cx| {
            let parche = lee.await;
            este.update(cx, |este, cx| {
                if este.pedidos.get(&ruta) == Some(&vez) {
                    este.parches.insert(ruta.clone(), Rc::new(parche));
                    este.rehaz(cx);
                    este.sigue_yendo(&ruta, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    // -----------------------------------------------------------------------------------------
    // La lista

    /// Saca las filas otra vez y cambia solo las que son otras, para que lo que se lee no se mueva.
    fn rehaz(&mut self, cx: &mut Context<Self>) {
        if self.recoloca(cx) {
            self.marcado.desmarca(cx);
        }
    }

    /// Devuelve si han cambiado las filas.
    fn recoloca(&mut self, cx: &mut Context<Self>) -> bool {
        let comentarios = match self.copia {
            Some(_) => vec![],
            None => Revision::de(&self.foto.raiz, cx),
        };
        let unos: Vec<Uno> = self
            .tocados
            .iter()
            .enumerate()
            .map(|(ix, tocado)| Uno {
                tocado,
                grupo: (ix == self.suyos && ix < self.tocados.len()).then_some(di(SIN_CONSTAR)),
                abierto: self.abiertos.contains(&tocado.ruta),
                parche: self.parches.get(&tocado.ruta),
            })
            .collect();
        let filas = filas::arma(&unos, &comentarios, self.escribe.as_ref().map(|escribe| &escribe.comentario));
        let llaves = filas::llaves(&filas, &unos);
        let cambian = filas::cambian(&self.llaves, &llaves);
        if let Some((quita, pone)) = cambian.clone() {
            let arriba = self.lista.logical_scroll_top();
            let sigue = filas::sigue(&self.llaves, &llaves, arriba.item_ix);
            self.lista.splice(quita, pone);
            if let Some(item_ix) = sigue.filter(|_| arriba.item_ix > 0 || arriba.offset_in_item > px(0.)) {
                self.lista.scroll_to(ListOffset { item_ix, ..arriba });
            }
        }
        (self.filas, self.llaves, self.comentarios) = (filas, llaves, comentarios);
        cx.notify();
        cambian.is_some()
    }

    fn abre(&mut self, tocado: &Tocado, cx: &mut Context<Self>) {
        if !self.abiertos.remove(&tocado.ruta) {
            self.abiertos.insert(tocado.ruta.clone());
            self.lee_parche(tocado.clone(), cx);
        }
        cx.emit(AvisoCambios::Abierto(tocado.ruta.clone(), self.abiertos.contains(&tocado.ruta)));
        self.rehaz(cx);
    }

    /// Lo deja abierto o cerrado, si aquí también ha cambiado.
    pub fn deja(&mut self, ruta: &str, abierto: bool, cx: &mut Context<Self>) {
        let tocado = self.tocados.iter().find(|tocado| tocado.ruta == ruta).cloned();
        if let Some(tocado) = tocado.filter(|_| self.abiertos.contains(ruta) != abierto) {
            self.abre(&tocado, cx);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Guardar

    fn elegido(&self, tocado: &Tocado) -> bool {
        tocado.pega().is_none() && !self.fuera.contains(&tocado.ruta)
    }

    fn a_medias(&self, tocado: &Tocado) -> bool {
        self.elegido(tocado) && self.foto.preparados.get(&tocado.ruta) == Some(&repo::Preparado::Parte)
    }

    fn guarda(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let elegidos: Vec<Tocado> = self.foto.tocados.iter().filter(|tocado| self.elegido(tocado)).cloned().collect();
        let mensaje = self.mensaje.read(cx).value().trim().to_string();
        if elegidos.is_empty() || mensaje.is_empty() || self.guardando || self.mira != Mira::Todo {
            return;
        }
        self.guardando = true;
        self.dicho = None;
        let rutas: Vec<String> = elegidos.iter().filter(|t| !self.a_medias(t)).map(|t| t.ruta.clone()).collect();
        let a_trozos: Vec<String> = elegidos.iter().filter(|t| self.a_medias(t)).map(|t| t.ruta.clone()).collect();
        let (cuantos, raiz) = (elegidos.len(), self.foto.raiz.clone());
        let guarda = cx.background_spawn(async move { guardar::guarda(&raiz, &elegidos, &a_trozos, &mensaje) });
        cx.spawn_in(window, async move |este, cx| {
            let hecho = guarda.await;
            este.update_in(cx, |este, window, cx| {
                este.guardando = false;
                match hecho {
                    Ok(()) => {
                        este.dicho = Some(Dicho::bien(t!("Guardado: {}.", archivos(cuantos))));
                        este.mensaje.update(cx, |mensaje, cx| mensaje.set_value("", window, cx));
                        este.ya_han_servido(&rutas, cx);
                        cx.emit(AvisoCambios::Guardado);
                    }
                    Err(error) => este.dicho = Some(Dicho::mal(error)),
                }
                este.repasa(cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

const SIN_CONSTAR: &str = "También ha cambiado mientras tanto, sin que conste quién";

pub fn archivos(cuantos: usize) -> String {
    if cuantos == 1 { "1 archivo".into() } else { t!("{cuantos} archivos") }
}

impl Render for Cambios {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.marcado.empieza();
        self.mira_si_es_estrecha();
        let pantalla = self.pantalla(cx);
        div()
            .relative()
            .size_full()
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            // El botón se puede soltar en cualquier parte.
            .on_mouse_up(MouseButton::Left, cx.listener(|este, _, window, cx| este.acaba_de_elegir(window, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|este, _, window, cx| este.acaba_de_elegir(window, cx)))
            .child(pantalla)
            .children(self.pinta_la_hoja(window, cx))
            .children(self.marcado.aviso(cx))
    }
}
