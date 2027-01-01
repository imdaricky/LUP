// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un terminal de verdad: el motor es el de Alacritty y aquí se dibuja y se le habla.

mod apunta;

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use alacritty_terminal::event::{Event as Suceso, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point as Sitio, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Config, Term, TermMode, viewport_to_point};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use gpui_kit::*;

use crate::idioma::t;
use crate::marcar::al_portapapeles;
use crate::sistema::hijos;
use crate::tema::{ConTintes as _, FIJA, Tintes};

actions!(terminal, [Copiar, Pegar]);

/// Las líneas que se guardan de las que ya han pasado.
const MEMORIA: usize = 10_000;

pub fn teclas_de_la_app() -> Vec<KeyBinding> {
    let aqui = Some(t!("Terminal"));
    let mut teclas = vec![
        KeyBinding::new("ctrl-shift-c", Copiar, aqui),
        KeyBinding::new("ctrl-shift-v", Pegar, aqui),
        KeyBinding::new("ctrl-v", Pegar, aqui),
        KeyBinding::new("shift-insert", Pegar, aqui),
    ];
    // Las que el kit usa para moverse por la ventana: dentro del terminal son del programa.
    teclas.extend(
        ["tab", "shift-tab", "escape", "enter", "ctrl-c", "ctrl-a", "ctrl-z", "ctrl-x"]
            .map(|tecla| KeyBinding::new(tecla, NoAction {}, aqui)),
    );
    teclas
}

#[derive(Debug, Clone, PartialEq)]
pub enum AvisoTerminal {
    Titulo,
    /// El programa ha llamado la atención (el pitido de siempre).
    Llama,
    /// Se ha escrito algo en él.
    Habla,
    Acaba,
}

#[derive(Clone)]
struct Oreja(smol::channel::Sender<Suceso>);

impl EventListener for Oreja {
    fn send_event(&self, suceso: Suceso) {
        self.0.try_send(suceso).ok();
    }
}

struct Medida {
    filas: usize,
    columnas: usize,
}

impl Dimensions for Medida {
    fn total_lines(&self) -> usize {
        self.filas
    }
    fn screen_lines(&self) -> usize {
        self.filas
    }
    fn columns(&self) -> usize {
        self.columnas
    }
}

pub struct Terminal {
    pub titulo: String,
    pub acabado: bool,
    term: Arc<FairMutex<Term<Oreja>>>,
    canal: EventLoopSender,
    /// El número de proceso del PowerShell de dentro.
    interprete: Option<u32>,
    foco: FocusHandle,
    ventana: WindowSize,
    zona: Bounds<Pixels>,
    celda: Size<Pixels>,
    elige: bool,
    rueda: f32,
    /// Letras a medio componer (acentos, otros alfabetos).
    a_medias: String,
    /// Lo que se va apuntando de él, en Mr. Lup.
    apunta: apunta::Apuntador,
}

impl EventEmitter<AvisoTerminal> for Terminal {}

impl Focusable for Terminal {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.canal.send(Msg::Shutdown).ok();
    }
}

impl Terminal {
    pub fn abre(carpeta: PathBuf, cx: &mut App) -> anyhow::Result<Entity<Self>> {
        Self::abre_con(carpeta, vec![], cx)
    }

    /// Y nada más abrirse hace esa orden. Cuando acabe, la consola se queda.
    pub fn abre_con(carpeta: PathBuf, orden: Vec<String>, cx: &mut App) -> anyhow::Result<Entity<Self>> {
        let (avisa, sucesos) = smol::channel::unbounded();
        let ventana = WindowSize { num_lines: 30, num_cols: 100, cell_width: 8, cell_height: 18 };
        let configuracion = Config { scrolling_history: MEMORIA, ..Default::default() };
        let medida = Medida { filas: 30, columnas: 100 };
        let term = Arc::new(FairMutex::new(Term::new(configuracion, &medida, Oreja(avisa.clone()))));
        let puerto = crate::copias::puerto::de(&carpeta, cx);
        let pty = tty::new(&opciones(carpeta, orden, puerto), ventana, 0)?;
        let interprete = pty.child_watcher().pid().map(u32::from);
        let bucle = EventLoop::new(term.clone(), Oreja(avisa), pty, true, false)?;
        let canal = bucle.channel();
        bucle.spawn();

        Ok(cx.new(|cx| {
            cx.spawn(async move |este: WeakEntity<Self>, cx| {
                while let Ok(primero) = sucesos.recv().await {
                    // Un programa que escribe mucho avisa miles de veces: se atiende todo de golpe
                    // y se pinta como mucho una vez cada pocos milisegundos.
                    let mut lote = vec![primero];
                    while let Ok(otro) = sucesos.try_recv() {
                        lote.push(otro);
                    }
                    let sigue = este.update(cx, |este, cx| {
                        for suceso in lote {
                            este.atiende(suceso, cx);
                        }
                        cx.notify();
                    });
                    if sigue.is_err() {
                        return;
                    }
                    cx.background_executor().timer(Duration::from_millis(8)).await;
                }
            })
            .detach();
            Self {
                titulo: String::new(),
                acabado: false,
                term,
                canal,
                interprete,
                foco: cx.focus_handle().tab_stop(true),
                ventana,
                zona: Bounds::default(),
                celda: size(px(8.), px(18.)),
                elige: false,
                rueda: 0.,
                a_medias: String::new(),
                apunta: apunta::Apuntador::default(),
            }
        }))
    }

    fn atiende(&mut self, suceso: Suceso, cx: &mut Context<Self>) {
        match suceso {
            Suceso::Title(titulo) => {
                self.titulo = titulo;
                cx.emit(AvisoTerminal::Titulo);
            }
            Suceso::ResetTitle => {
                self.titulo.clear();
                cx.emit(AvisoTerminal::Titulo);
            }
            Suceso::PtyWrite(texto) => self.manda(texto.into_bytes()),
            Suceso::ClipboardStore(_, texto) => {
                al_portapapeles(texto, cx);
            }
            Suceso::ColorRequest(ix, contesta) => {
                let color = color_de_la_lista(ix, &cx.t());
                self.manda(contesta(rgb_de(color)).into_bytes());
            }
            Suceso::TextAreaSizeRequest(contesta) => {
                self.manda(contesta(self.ventana).into_bytes());
            }
            Suceso::Bell => cx.emit(AvisoTerminal::Llama),
            Suceso::Wakeup => {
                self.ha_salido_algo(cx);
                cx.emit(AvisoTerminal::Habla);
            }
            Suceso::Exit | Suceso::ChildExit(_) if !self.acabado => {
                self.acabado = true;
                cx.emit(AvisoTerminal::Acaba);
            }
            // Leer el portapapeles desde un programa no se contesta: podría llevarse una clave.
            _ => {}
        }
    }

    fn manda(&self, bruto: Vec<u8>) {
        if !bruto.is_empty() {
            self.canal.send(Msg::Input(bruto.into())).ok();
        }
    }

    /// Lo que escribe la persona: vuelve abajo y quita lo que hubiera elegido.
    fn escribe(&mut self, bruto: Vec<u8>, cx: &mut Context<Self>) {
        self.mira_lo_que_se_escribe(&bruto, cx);
        {
            let mut term = self.term.lock();
            term.scroll_display(Scroll::Bottom);
            term.selection = None;
        }
        self.manda(bruto);
        cx.notify();
    }

    pub fn pega(&mut self, texto: &str, cx: &mut Context<Self>) {
        let entre_marcas = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        self.escribe(pegado(texto, entre_marcas), cx);
    }

    /// El programa que tiene en marcha, si hay alguno. Se le pregunta a Windows en ese momento: es para
    /// cuando se va a cerrar, no para mirarlo cada rato.
    pub fn en_marcha(&self) -> Option<String> {
        en_marcha_en(self.interprete.filter(|_| !self.acabado)?)
    }

    fn suelta(&mut self, rutas: &[PathBuf], cx: &mut Context<Self>) {
        let interprete = self.interprete.map_or(Interprete::PowerShell, interprete_abierto);
        let rutas: Vec<_> = rutas.iter().map(|ruta| entre_comillas(&ruta.to_string_lossy(), interprete)).collect();
        self.pega(&rutas.join(" "), cx);
    }

    fn copia(&mut self, cx: &mut Context<Self>) -> bool {
        let elegido = self.term.lock().selection_to_string().filter(|t| !t.is_empty());
        let hay = elegido.is_some();
        if let Some(texto) = elegido {
            al_portapapeles(texto, cx);
            self.term.lock().selection = None;
            cx.notify();
        }
        hay
    }

    fn ajusta(&mut self, zona: Bounds<Pixels>, celda: Size<Pixels>) {
        (self.zona, self.celda) = (zona, celda);
        let columnas = (zona.size.width / celda.width).floor().max(4.) as u16;
        let filas = (zona.size.height / celda.height).floor().max(2.) as u16;
        if (columnas, filas) != (self.ventana.num_cols, self.ventana.num_lines) {
            self.ventana = WindowSize {
                num_lines: filas,
                num_cols: columnas,
                cell_width: f32::from(celda.width) as u16,
                cell_height: f32::from(celda.height) as u16,
            };
            self.term.lock().resize(Medida { filas: filas.into(), columnas: columnas.into() });
            self.canal.send(Msg::Resize(self.ventana)).ok();
        }
    }

    /// La casilla que hay debajo del ratón y de qué lado queda.
    fn casilla(&self, raton: Point<Pixels>) -> (Sitio<usize>, Side) {
        let x = ((raton.x - self.zona.origin.x) / self.celda.width).max(0.);
        let y = ((raton.y - self.zona.origin.y) / self.celda.height).max(0.);
        let columna = (x as usize).min(self.ventana.num_cols as usize - 1);
        let fila = (y as usize).min(self.ventana.num_lines as usize - 1);
        let lado = if x.fract() < 0.5 { Side::Left } else { Side::Right };
        (Sitio::new(fila, Column(columna)), lado)
    }

    fn teclea(&mut self, suceso: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let tecla = &suceso.keystroke;
        if suceso.prefer_character_input || self.acabado {
            return;
        }
        let m = &tecla.modifiers;
        if m.control && !m.shift && !m.alt && tecla.key == "c" && self.copia(cx) {
            cx.stop_propagation();
            return;
        }
        let modo = *self.term.lock().mode();
        if m.shift && !modo.contains(TermMode::ALT_SCREEN) {
            let salto = match tecla.key.as_str() {
                "pageup" => Some(Scroll::PageUp),
                "pagedown" => Some(Scroll::PageDown),
                "home" => Some(Scroll::Top),
                "end" => Some(Scroll::Bottom),
                _ => None,
            };
            if let Some(salto) = salto {
                self.term.lock().scroll_display(salto);
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
        if let Some(bruto) = traduce(tecla, modo) {
            self.escribe(bruto, cx);
            cx.stop_propagation();
        }
    }

    fn baja_el_boton(&mut self, suceso: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.foco, cx);
        let (sitio, lado) = self.casilla(suceso.position);
        if self.avisa_del_raton(suceso.button, true, sitio, &suceso.modifiers) {
            return;
        }
        match suceso.button {
            MouseButton::Left if suceso.modifiers.control => {
                if let Some(enlace) = self.enlace_en(sitio) {
                    crate::red::abre_pagina(&enlace, cx);
                }
            }
            MouseButton::Left => {
                let clase = match suceso.click_count {
                    1 => SelectionType::Simple,
                    2 => SelectionType::Semantic,
                    _ => SelectionType::Lines,
                };
                let mut term = self.term.lock();
                let punto = viewport_to_point(term.grid().display_offset(), sitio);
                term.selection = Some(Selection::new(clase, punto, lado));
                self.elige = true;
            }
            MouseButton::Right => {
                if !self.copia(cx)
                    && let Some(texto) = cx.read_from_clipboard().and_then(|c| c.text())
                {
                    self.pega(&texto, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn mueve(&mut self, suceso: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.elige || suceso.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let (sitio, lado) = self.casilla(suceso.position);
        let mut term = self.term.lock();
        let punto = viewport_to_point(term.grid().display_offset(), sitio);
        if let Some(elegido) = &mut term.selection {
            elegido.update(punto, lado);
        }
        drop(term);
        cx.notify();
    }

    fn suelta_el_boton(&mut self, suceso: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (sitio, _) = self.casilla(suceso.position);
        if !self.elige {
            self.avisa_del_raton(suceso.button, false, sitio, &suceso.modifiers);
        }
        self.elige = false;
        let mut term = self.term.lock();
        if term.selection.as_ref().is_some_and(Selection::is_empty) {
            term.selection = None;
        }
        drop(term);
        cx.notify();
    }

    /// Si el programa quiere el ratón para él, se le cuenta el clic. Con Mayúsculas se elige texto.
    fn avisa_del_raton(&self, boton: MouseButton, baja: bool, sitio: Sitio<usize>, m: &Modifiers) -> bool {
        let modo = *self.term.lock().mode();
        if !modo.intersects(TermMode::MOUSE_MODE) || m.shift {
            return false;
        }
        let codigo = match boton {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            _ => return false,
        };
        self.manda(raton(codigo + modificadores_del_raton(m), baja, sitio, modo));
        true
    }

    fn gira(&mut self, suceso: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.rueda += match suceso.delta {
            ScrollDelta::Pixels(p) => p.y / self.celda.height,
            ScrollDelta::Lines(l) => l.y,
        };
        let lineas = self.rueda.trunc() as i32;
        self.rueda -= lineas as f32;
        if lineas == 0 {
            return;
        }
        let modo = *self.term.lock().mode();
        if modo.intersects(TermMode::MOUSE_MODE) && !suceso.modifiers.shift {
            let (sitio, _) = self.casilla(suceso.position);
            let codigo = if lineas > 0 { 64 } else { 65 } + modificadores_del_raton(&suceso.modifiers);
            for _ in 0..lineas.abs() {
                self.manda(raton(codigo, true, sitio, modo));
            }
        } else if modo.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let flecha: &[u8] = if lineas > 0 { b"\x1bOA" } else { b"\x1bOB" };
            self.manda(flecha.repeat(lineas.unsigned_abs() as usize));
        } else {
            self.term.lock().scroll_display(Scroll::Delta(lineas));
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn enlace_en(&self, sitio: Sitio<usize>) -> Option<String> {
        enlace_de(&self.term.lock(), sitio)
    }
}

/// El que hay en esa casilla: el que haya puesto un programa debajo o el que se lee.
fn enlace_de<T>(term: &Term<T>, sitio: Sitio<usize>) -> Option<String> {
    let punto = viewport_to_point(term.grid().display_offset(), sitio);
    if let Some(enlace) = term.grid()[punto].hyperlink().filter(|enlace| es_de_internet(enlace.uri())) {
        return Some(enlace.uri().to_string());
    }
    // Un enlace largo sigue en la línea de abajo: se juntan las que se doblan.
    let doblada = |linea: Line| {
        term.grid()[Sitio::new(linea, term.last_column())].flags.contains(Flags::WRAPLINE)
    };
    let (mut primera, mut ultima) = (punto.line, punto.line);
    while primera > term.topmost_line() && doblada(primera - 1) {
        primera -= 1;
    }
    while ultima < term.bottommost_line() && doblada(ultima) {
        ultima += 1;
    }
    let mut letras = Vec::new();
    for linea in primera.0..=ultima.0 {
        letras.extend((0..term.columns()).map(|c| term.grid()[Sitio::new(Line(linea), Column(c))].c));
    }
    let aqui = (punto.line - primera).0 as usize * term.columns() + punto.column.0;
    enlace_alrededor(&letras, aqui).filter(|enlace| es_de_internet(enlace))
}

/// Lo demás no se abre: con una ruta o con otra clase de enlace, Windows pondría en marcha un programa.
fn es_de_internet(enlace: &str) -> bool {
    let enlace = enlace.to_ascii_lowercase();
    ["http://", "https://"].iter().any(|clase| enlace.strip_prefix(clase).is_some_and(|resto| !resto.is_empty()))
}

fn opciones(carpeta: PathBuf, orden: Vec<String>, puerto: Option<u16>) -> tty::Options {
    let args = ["-NoLogo".to_string()].into_iter().chain(orden).collect();
    let suyas = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor"), ("TERM_PROGRAM", "Lup")];
    let suyas = suyas.map(|(nombre, vale)| (nombre.to_string(), vale.to_string()));
    tty::Options {
        shell: Some(tty::Shell::new(consola(), args)),
        working_directory: Some(carpeta),
        drain_on_exit: true,
        env: suyas.into_iter().chain(crate::copias::puerto::entorno(puerto)).collect(),
        escape_args: true,
    }
}

/// PowerShell 7 si está; si no, el que trae Windows.
fn consola() -> String {
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|ruta| std::env::split_paths(&ruta).collect::<Vec<_>>())
        .map(|sitio| sitio.join("pwsh.exe"))
        .find(|programa| programa.is_file())
        .map_or_else(|| "powershell.exe".into(), |programa| programa.to_string_lossy().into_owned())
}

/// Los que leen lo que se escribe en un terminal. Cada uno entiende las comillas a su manera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Interprete {
    PowerShell,
    Bash,
    Cmd,
}

impl Interprete {
    fn de(programa: &str) -> Option<Self> {
        match programa.to_ascii_lowercase().as_str() {
            "pwsh" | "powershell" => Some(Self::PowerShell),
            "bash" | "sh" | "zsh" | "fish" | "wsl" => Some(Self::Bash),
            "cmd" => Some(Self::Cmd),
            _ => None,
        }
    }
}

/// Lo último que ha abierto un proceso y sigue en marcha: cómo se llama, sin «.exe», y su número.
fn lo_ultimo_de(pid: u32) -> Option<(String, u32)> {
    // Estos los pone Windows al lado de cada consola: no los ha abierto nadie.
    const CONSOLA: [&str; 2] = ["conhost", "openconsole"];
    hijos(pid).into_iter().rev().find_map(|hijo| {
        let nombre = Path::new(&hijo.programa).file_stem()?.to_string_lossy().into_owned();
        (!CONSOLA.contains(&nombre.to_ascii_lowercase().as_str())).then_some((nombre, hijo.pid))
    })
}

/// Qué hay en marcha dentro de un intérprete. Si es otro, lo que tenga ese: «cmd» no le dice nada a
/// nadie, y es lo que hay por medio al abrir cosas como npm.
fn en_marcha_en(pid: u32) -> Option<String> {
    let (mut nombre, mut pid) = lo_ultimo_de(pid)?;
    while Interprete::de(&nombre).is_some()
        && let Some(dentro) = lo_ultimo_de(pid)
    {
        (nombre, pid) = dentro;
    }
    Some(nombre)
}

/// El que está leyendo lo que se escribe: el PowerShell que abre Lup o uno abierto dentro.
fn interprete_abierto(mut pid: u32) -> Interprete {
    let mut interprete = Interprete::PowerShell;
    while let Some((nombre, dentro)) = lo_ultimo_de(pid)
        && let Some(suyo) = Interprete::de(&nombre)
    {
        (interprete, pid) = (suyo, dentro);
    }
    interprete
}

/// Una ruta para escribirla en una orden, sin que nada de su nombre se tome por otra cosa.
fn entre_comillas(ruta: &str, interprete: Interprete) -> String {
    let ruta: String = ruta.chars().filter(|letra| !letra.is_control()).collect();
    match interprete {
        Interprete::PowerShell => {
            // También cierra con las curvas. Doblada, cada una es una letra más.
            let doblada = |letra| std::iter::repeat_n(letra, if "'‘’‚‛".contains(letra) { 2 } else { 1 });
            format!("'{}'", ruta.chars().flat_map(doblada).collect::<String>())
        }
        Interprete::Bash => format!("'{}'", ruta.replace('\'', "'\\''")),
        // Dentro no se pueden poner más, pero un archivo de Windows no las lleva.
        Interprete::Cmd => format!("\"{}\"", ruta.replace('"', "")),
    }
}

fn pegado(texto: &str, entre_marcas: bool) -> Vec<u8> {
    let limpio = texto.replace("\r\n", "\r").replace('\n', "\r").replace('\u{1b}', "");
    if entre_marcas {
        format!("\u{1b}[200~{limpio}\u{1b}[201~").into_bytes()
    } else {
        limpio.into_bytes()
    }
}

fn enlace_alrededor(letras: &[char], aqui: usize) -> Option<String> {
    let corta = |c: char| c.is_whitespace() || "\"'<>`|│".contains(c);
    if letras.get(aqui).copied().is_none_or(corta) {
        return None;
    }
    let desde = letras[..aqui].iter().rposition(|c| corta(*c)).map_or(0, |ix| ix + 1);
    let hasta = letras[aqui..].iter().position(|c| corta(*c)).map_or(letras.len(), |ix| aqui + ix);
    let palabra: String = letras[desde..hasta].iter().collect();
    let inicio = palabra.find("https://").or_else(|| palabra.find("http://"))?;
    Some(palabra[inicio..].trim_end_matches(['.', ',', ';', ':', ')', ']']).to_string())
}

fn modificadores_del_raton(m: &Modifiers) -> u8 {
    u8::from(m.alt) * 8 + u8::from(m.control) * 16
}

fn raton(codigo: u8, baja: bool, sitio: Sitio<usize>, modo: TermMode) -> Vec<u8> {
    let (columna, fila) = (sitio.column.0 + 1, sitio.line + 1);
    if modo.contains(TermMode::SGR_MOUSE) {
        let fin = if baja { 'M' } else { 'm' };
        return format!("\u{1b}[<{codigo};{columna};{fila}{fin}").into_bytes();
    }
    if columna > 223 || fila > 223 {
        return vec![];
    }
    let codigo = if baja { codigo } else { 3 };
    vec![0x1b, b'[', b'M', 32 + codigo, 32 + columna as u8, 32 + fila as u8]
}

/// De una tecla a lo que espera un programa de terminal. `None`: es una letra normal, y esa llega
/// por el camino del texto, que es el que entiende de acentos.
fn traduce(tecla: &Keystroke, modo: TermMode) -> Option<Vec<u8>> {
    let m = &tecla.modifiers;
    let extra = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    let flecha = |letra: char| {
        if extra > 1 {
            format!("\u{1b}[1;{extra}{letra}")
        } else if modo.contains(TermMode::APP_CURSOR) {
            format!("\u{1b}O{letra}")
        } else {
            format!("\u{1b}[{letra}")
        }
    };
    let numero = |n: u8| {
        if extra > 1 { format!("\u{1b}[{n};{extra}~") } else { format!("\u{1b}[{n}~") }
    };
    let funcion = |letra: char| {
        if extra > 1 { format!("\u{1b}[1;{extra}{letra}") } else { format!("\u{1b}O{letra}") }
    };
    let texto = match tecla.key.as_str() {
        "enter" if m.shift || m.alt => "\u{1b}\r".into(),
        "enter" => "\r".into(),
        "tab" if m.shift => "\u{1b}[Z".into(),
        "tab" => "\t".into(),
        "escape" => "\u{1b}".into(),
        "backspace" if m.control => "\u{8}".into(),
        "backspace" if m.alt => "\u{1b}\u{7f}".into(),
        "backspace" => "\u{7f}".into(),
        "up" => flecha('A'),
        "down" => flecha('B'),
        "right" => flecha('C'),
        "left" => flecha('D'),
        "home" => flecha('H'),
        "end" => flecha('F'),
        "insert" => numero(2),
        "delete" => numero(3),
        "pageup" => numero(5),
        "pagedown" => numero(6),
        "f1" => funcion('P'),
        "f2" => funcion('Q'),
        "f3" => funcion('R'),
        "f4" => funcion('S'),
        "f5" => numero(15),
        "f6" => numero(17),
        "f7" => numero(18),
        "f8" => numero(19),
        "f9" => numero(20),
        "f10" => numero(21),
        "f11" => numero(23),
        "f12" => numero(24),
        "space" if m.control => "\0".into(),
        otra if m.control || m.alt => {
            let mut letras = otra.chars();
            let letra = letras.next().filter(|_| letras.next().is_none())?;
            let base = if m.control {
                match letra.to_ascii_lowercase() {
                    c @ 'a'..='z' => char::from(c as u8 & 0x1f),
                    '[' | '3' => '\u{1b}',
                    '\\' | '4' => '\u{1c}',
                    ']' | '5' => '\u{1d}',
                    '6' => '\u{1e}',
                    '/' | '-' | '_' | '7' => '\u{1f}',
                    '@' | '2' => '\0',
                    _ => return None,
                }
            } else {
                letra
            };
            if m.alt { format!("\u{1b}{base}") } else { base.to_string() }
        }
        _ => return None,
    };
    Some(texto.into_bytes())
}

// ---------------------------------------------------------------------------------------------
// Colores

fn color_con_nombre(nombre: NamedColor, t: &Tintes) -> u32 {
    use NamedColor::*;
    match nombre {
        Black | DimBlack => if t.oscuro { t.hondo } else { t.lana },
        Red | BrightRed | DimRed => t.grana,
        Green | BrightGreen | DimGreen => t.de_terminal[0],
        Yellow | BrightYellow | DimYellow => t.de_terminal[1],
        Blue | BrightBlue | DimBlue => t.azul_letra,
        Magenta | BrightMagenta | DimMagenta => t.de_terminal[2],
        Cyan | BrightCyan | DimCyan => t.de_terminal[3],
        White | DimWhite => t.lana_media,
        BrightBlack => t.lana_tenue,
        BrightWhite | Foreground | BrightForeground | Cursor => t.lana,
        DimForeground => t.lana_tenue,
        Background => t.pano,
    }
}

const CON_NOMBRE: [NamedColor; 16] = {
    use NamedColor::*;
    [
        Black, Red, Green, Yellow, Blue, Magenta, Cyan, White, BrightBlack, BrightRed, BrightGreen,
        BrightYellow, BrightBlue, BrightMagenta, BrightCyan, BrightWhite,
    ]
};

fn color_de_la_lista(ix: usize, t: &Tintes) -> u32 {
    match ix {
        0..=15 => color_con_nombre(CON_NOMBRE[ix], t),
        16..=231 => {
            let n = ix as u32 - 16;
            let canal = |v: u32| if v == 0 { 0 } else { 55 + v * 40 };
            canal(n / 36) << 16 | canal(n / 6 % 6) << 8 | canal(n % 6)
        }
        232..=255 => (8 + (ix as u32 - 232) * 10) * 0x010101,
        257 => t.pano,
        _ => t.lana,
    }
}

fn rgb_de(color: u32) -> Rgb {
    Rgb { r: (color >> 16) as u8, g: (color >> 8) as u8, b: color as u8 }
}

fn de_rgb(c: Rgb) -> u32 {
    u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b)
}

fn color(color: Color, suyos: &Colors, t: &Tintes) -> u32 {
    match color {
        Color::Spec(c) => de_rgb(c),
        Color::Indexed(ix) => suyos[ix as usize].map_or_else(|| color_de_la_lista(ix.into(), t), de_rgb),
        Color::Named(nombre) => suyos[nombre].map_or_else(|| color_con_nombre(nombre, t), de_rgb),
    }
}

fn luz(color: u32) -> f32 {
    let canal = |c: u32| ((c & 0xFF) as f32 / 255.).powf(2.2);
    0.2126 * canal(color >> 16) + 0.7152 * canal(color >> 8) + 0.0722 * canal(color)
}

/// Muchos programas dan por hecho un fondo negro. Si con el nuestro no se leería, se acerca la
/// letra al color de texto del tema hasta que se lea.
fn legible(letra: u32, fondo: u32, t: &Tintes) -> u32 {
    let contraste = |letra: u32| {
        let (a, b) = (luz(letra), luz(fondo));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    // Del mismo color que un fondo puesto a propósito: es algo que el programa quiere esconder.
    if (letra == fondo && fondo != t.pano) || contraste(letra) >= 3. {
        return letra;
    }
    let destino = if luz(fondo) > 0.35 { 0x000000 } else if t.oscuro { t.lana } else { 0xFFFFFF };
    let mezcla = |parte: u32| {
        [16, 8, 0].iter().fold(0, |suma, donde| {
            let (a, b) = (letra >> donde & 0xFF, destino >> donde & 0xFF);
            suma | ((a * (4 - parte) + b * parte) / 4) << donde
        })
    };
    (1..=4).map(mezcla).find(|c| contraste(*c) >= 3.).unwrap_or(destino)
}

// ---------------------------------------------------------------------------------------------
// Dibujo

#[derive(Clone, PartialEq)]
struct Estilo {
    letra: u32,
    tenue: bool,
    gruesa: bool,
    cursiva: bool,
    subrayada: bool,
    tachada: bool,
}

struct Tramo {
    fila: usize,
    columna: usize,
    texto: String,
    casillas: usize,
    estilo: Estilo,
}

struct Lamina {
    fondos: Vec<(usize, Range<usize>, Hsla)>,
    tramos: Vec<(Point<Pixels>, ShapedLine)>,
    cursor: Option<(Bounds<Pixels>, CursorShape, Option<ShapedLine>)>,
    celda: Size<Pixels>,
}

/// Junta las casillas de una pantalla en trozos del mismo estilo, que se dibujan de una vez.
fn trocea(term: &Term<Oreja>, t: &Tintes) -> (Vec<Tramo>, Vec<(usize, Range<usize>, Hsla)>) {
    let contenido = term.renderable_content();
    let mut tramos: Vec<Tramo> = Vec::new();
    let mut fondos: Vec<(usize, Range<usize>, Hsla)> = Vec::new();
    let elegido: Hsla = t.azul_letra().opacity(0.33);
    for casilla in contenido.display_iter {
        let fila = (casilla.point.line.0 + contenido.display_offset as i32) as usize;
        let columna = casilla.point.column.0;
        let marcas = casilla.flags;
        let ancha = marcas.contains(Flags::WIDE_CHAR);
        let casillas = if ancha { 2 } else { 1 };
        let (mut letra, mut fondo) =
            (color(casilla.fg, contenido.colors, t), color(casilla.bg, contenido.colors, t));
        if marcas.contains(Flags::INVERSE) {
            std::mem::swap(&mut letra, &mut fondo);
        }
        let mut pinta_fondo = |con: Hsla| match fondos.last_mut() {
            Some((f, tramo, c)) if *f == fila && tramo.end == columna && *c == con => {
                tramo.end = columna + 1;
            }
            _ => fondos.push((fila, columna..columna + 1, con)),
        };
        if fondo != t.pano {
            pinta_fondo(rgb(fondo).into());
        }
        if contenido.selection.is_some_and(|s| s.contains(casilla.point)) {
            pinta_fondo(elegido);
        }
        if marcas.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER | Flags::HIDDEN) {
            continue;
        }
        let estilo = Estilo {
            letra: legible(letra, fondo, t),
            tenue: marcas.contains(Flags::DIM),
            gruesa: marcas.contains(Flags::BOLD),
            cursiva: marcas.contains(Flags::ITALIC),
            subrayada: marcas.intersects(Flags::ALL_UNDERLINES),
            tachada: marcas.contains(Flags::STRIKEOUT),
        };
        let vacia = casilla.c == ' ' && !estilo.subrayada && !estilo.tachada;
        let normal = casilla.c.is_ascii() && casilla.zerowidth().is_none();
        match tramos.last_mut() {
            Some(tramo)
                if normal
                    && tramo.fila == fila
                    && tramo.columna + tramo.casillas == columna
                    && tramo.casillas == tramo.texto.len()
                    && (vacia || tramo.estilo == estilo) =>
            {
                tramo.texto.push(casilla.c);
                tramo.casillas += 1;
            }
            _ if vacia => {}
            _ => {
                let mut texto = String::from(casilla.c);
                texto.extend(casilla.zerowidth().into_iter().flatten());
                tramos.push(Tramo { fila, columna, texto, casillas, estilo });
            }
        }
    }
    (tramos, fondos)
}

fn letra_de(estilo: &Estilo) -> Font {
    Font {
        weight: if estilo.gruesa { FontWeight::SEMIBOLD } else { FontWeight::NORMAL },
        style: if estilo.cursiva { FontStyle::Italic } else { FontStyle::Normal },
        ..font(FIJA)
    }
}

fn prepara(este: &Entity<Terminal>, zona: Bounds<Pixels>, letra: Pixels, window: &mut Window, cx: &mut App) -> Lamina {
    let t = cx.t();
    let textos = window.text_system().clone();
    let fuente = textos.resolve_font(&font(FIJA));
    let ancho = textos.ch_advance(fuente, letra).unwrap_or(letra * 0.6);
    // Justo lo que mide la letra: así las rayas de los recuadros se tocan de una línea a otra.
    let alto = (textos.ascent(fuente, letra) + textos.descent(fuente, letra).abs()).ceil();
    let celda = size(ancho, alto);
    let enfocado = este.read(cx).foco.is_focused(window) && window.is_window_active();
    este.update(cx, |este, _| este.ajusta(zona, celda));

    let este = este.read(cx);
    let term = este.term.lock();
    let en = |fila: usize, columna: usize| {
        zona.origin + point(ancho * columna as f32, alto * fila as f32)
    };
    let (tramos, fondos) = trocea(&term, &t);
    let forma = |texto: String, estilo: &Estilo, casillas: usize| {
        let raya = |hay: bool| hay.then(|| px(1.));
        let largo = texto.len();
        let color: Hsla = rgb(estilo.letra).into();
        let tinta = TextRun {
            len: largo,
            font: letra_de(estilo),
            color: if estilo.tenue { color.opacity(0.7) } else { color },
            background_color: None,
            underline: raya(estilo.subrayada).map(|thickness| UnderlineStyle { thickness, ..Default::default() }),
            strikethrough: raya(estilo.tachada).map(|thickness| StrikethroughStyle { thickness, ..Default::default() }),
        };
        let ancho_fijo = (casillas == largo).then_some(ancho);
        textos.shape_line(texto.into(), letra, &[tinta], ancho_fijo)
    };
    let tramos = tramos
        .into_iter()
        .map(|tramo| (en(tramo.fila, tramo.columna), forma(tramo.texto, &tramo.estilo, tramo.casillas)))
        .collect();

    let contenido = term.renderable_content();
    let fila = contenido.cursor.point.line.0 + contenido.display_offset as i32;
    let visible = contenido.mode.contains(TermMode::SHOW_CURSOR)
        && !este.acabado
        && (0..i32::from(este.ventana.num_lines)).contains(&fila);
    let cursor = visible.then(|| {
        let punto = contenido.cursor.point;
        let bajo = &term.grid()[punto];
        let casillas = if bajo.flags.contains(Flags::WIDE_CHAR) { 2. } else { 1. };
        let caja = Bounds::new(en(fila as usize, punto.column.0), size(ancho * casillas, alto));
        let figura = if enfocado { contenido.cursor.shape } else { CursorShape::HollowBlock };
        let letra_debajo = (figura == CursorShape::Block && bajo.c != ' ').then(|| {
            let estilo = Estilo {
                letra: t.pano, tenue: false, gruesa: false, cursiva: false, subrayada: false, tachada: false,
            };
            forma(bajo.c.to_string(), &estilo, 1)
        });
        (caja, figura, letra_debajo)
    });
    drop(term);
    Lamina { fondos, tramos, cursor, celda }
}

fn dibuja(zona: Bounds<Pixels>, lamina: Lamina, window: &mut Window, cx: &mut App) {
    let t = cx.t();
    let Size { width: ancho, height: alto } = lamina.celda;
    window.with_content_mask(Some(ContentMask { bounds: zona }), |window| {
        for (fila, columnas, color) in lamina.fondos {
            let origen = zona.origin + point((ancho * columnas.start as f32).floor(), alto * fila as f32);
            let fin = zona.origin.x + (ancho * columnas.end as f32).ceil();
            let caja = Bounds::new(origen, size(fin - origen.x, alto));
            window.paint_quad(fill(caja, color));
        }
        for (origen, linea) in lamina.tramos {
            linea.paint(origen, alto, TextAlign::Left, None, window, cx).ok();
        }
        if let Some((caja, figura, letra)) = lamina.cursor {
            let color = t.lana();
            match figura {
                CursorShape::Block => window.paint_quad(fill(caja, color)),
                CursorShape::Beam => {
                    window.paint_quad(fill(Bounds::new(caja.origin, size(px(2.), alto)), color));
                }
                CursorShape::Underline => {
                    let origen = caja.origin + point(px(0.), alto - px(2.));
                    window.paint_quad(fill(Bounds::new(origen, size(caja.size.width, px(2.))), color));
                }
                CursorShape::HollowBlock => {
                    window.paint_quad(outline(caja, color.opacity(0.7), BorderStyle::Solid));
                }
                CursorShape::Hidden => {}
            }
            if let Some(letra) = letra {
                letra.paint(caja.origin, alto, TextAlign::Left, None, window, cx).ok();
            }
        }
    });
}

impl Render for Terminal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let este = cx.entity();
        let letra = crate::tema::letra_de_codigo(cx);
        div()
            .id("terminal")
            .size_full()
            .px_4()
            .pt_2()
            .key_context("Terminal")
            .track_focus(&self.foco)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|este, _: &Copiar, _, cx| {
                este.copia(cx);
            }))
            .on_action(cx.listener(|este, _: &Pegar, _, cx| {
                if let Some(texto) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    este.pega(&texto, cx);
                }
            }))
            .on_key_down(cx.listener(Self::teclea))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::baja_el_boton))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::baja_el_boton))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::baja_el_boton))
            .on_mouse_move(cx.listener(Self::mueve))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::suelta_el_boton))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::suelta_el_boton))
            .on_mouse_up(MouseButton::Right, cx.listener(Self::suelta_el_boton))
            .on_scroll(cx.listener(Self::gira))
            .on_drop(cx.listener(|este, rutas: &ExternalPaths, _, cx| este.suelta(rutas.paths(), cx)))
            .child(
                canvas(
                    {
                        let este = este.clone();
                        move |zona, window, cx| prepara(&este, zona, letra, window, cx)
                    },
                    move |zona, lamina, window, cx| {
                        let foco = este.read(cx).foco.clone();
                        window.handle_input(&foco, ElementInputHandler::new(zona, este), cx);
                        dibuja(zona, lamina, window, cx);
                    },
                )
                .size_full(),
            )
    }
}

impl EntityInputHandler for Terminal {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: 0..0, reversed: false })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        (!self.a_medias.is_empty()).then(|| 0..self.a_medias.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.a_medias.clear();
    }

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, texto: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.a_medias.clear();
        if !self.acabado {
            self.escribe(texto.replace('\n', "\r").into_bytes(), cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        texto: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.a_medias = texto.to_string();
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        zona: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let punto = self.term.lock().grid().cursor.point;
        let origen = zona.origin
            + point(self.celda.width * punto.column.0 as f32, self.celda.height * punto.line.0 as f32);
        Some(Bounds::new(origen, self.celda))
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod pruebas {
    use std::process::{Child, Stdio};
    use std::time::Duration;

    use super::{
        Config, Interprete, Medida, Term, TermMode, en_marcha_en, enlace_alrededor, enlace_de, entre_comillas,
        interprete_abierto, legible, pegado, raton, traduce,
    };
    use crate::sistema::hijos;
    use crate::tema::{BLANCO, NEGRO};
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::index::{Column, Point as Sitio};
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    use gpui_kit::Keystroke;

    fn t(tecla: &'static str, modo: TermMode) -> Option<String> {
        traduce(&Keystroke::parse(tecla).unwrap(), modo).map(|b| String::from_utf8(b).unwrap())
    }

    #[test]
    fn las_teclas_llegan_como_las_espera_un_programa() {
        let normal = TermMode::NONE;
        for (tecla, bruto) in [
            ("enter", "\r"), ("shift-enter", "\x1b\r"), ("tab", "\t"), ("shift-tab", "\x1b[Z"),
            ("ctrl-c", "\x03"), ("ctrl-r", "\x12"), ("alt-b", "\x1bb"), ("up", "\x1b[A"),
            ("ctrl-left", "\x1b[1;5D"), ("delete", "\x1b[3~"), ("f5", "\x1b[15~"), ("backspace", "\x7f"),
        ] {
            assert_eq!(t(tecla, normal).as_deref(), Some(bruto), "{tecla}");
        }
        assert_eq!(t("up", TermMode::APP_CURSOR).as_deref(), Some("\x1bOA"));
        assert_eq!(t("a", normal), None);
        assert_eq!(t("ñ", normal), None);
    }

    #[test]
    fn pegar_no_deja_colar_ordenes_escondidas() {
        assert_eq!(pegado("a\r\nb\nc", false), b"a\rb\rc");
        assert_eq!(pegado("x\x1b[201~y", true), b"\x1b[200~x[201~y\x1b[201~");
    }

    #[test]
    fn encuentra_el_enlace_bajo_el_raton() {
        let letras: Vec<char> = "Abre https://claude.ai/login?x=1. Gracias".chars().collect();
        assert_eq!(enlace_alrededor(&letras, 10).as_deref(), Some("https://claude.ai/login?x=1"));
        assert_eq!(enlace_alrededor(&letras, 1), None);
        assert_eq!(enlace_alrededor(&letras, 4), None);
    }

    #[test]
    fn el_raton_se_cuenta_en_los_dos_idiomas() {
        let sitio = Sitio::new(2, Column(4));
        assert_eq!(raton(0, true, sitio, TermMode::SGR_MOUSE), b"\x1b[<0;5;3M");
        assert_eq!(raton(0, false, sitio, TermMode::SGR_MOUSE), b"\x1b[<0;5;3m");
        assert_eq!(raton(0, true, sitio, TermMode::NONE), [0x1b, b'[', b'M', 32, 37, 35]);
    }

    #[test]
    fn la_letra_blanca_se_lee_tambien_de_dia() {
        assert_ne!(legible(0xFFFFFF, BLANCO.pano, &BLANCO), 0xFFFFFF);
        assert_ne!(legible(0x101010, NEGRO.pano, &NEGRO), 0x101010);
        assert_eq!(legible(0xFFFFFF, NEGRO.pano, &NEGRO), 0xFFFFFF);
        assert_eq!(legible(0xB3202F, 0xB3202F, &BLANCO), 0xB3202F);
    }

    #[test]
    fn de_un_enlace_solo_se_abre_internet() {
        let en = |texto: &str| {
            let mut pantalla = Term::new(Config::default(), &Medida { filas: 4, columnas: 80 }, VoidListener);
            Processor::<StdSyncHandler>::new().advance(&mut pantalla, texto.as_bytes());
            enlace_de(&pantalla, Sitio::new(0, Column(3)))
        };
        // Un programa puede poner un enlace debajo de cualquier palabra.
        let escondido = |enlace: &str, palabra: &str| en(&format!("\x1b]8;;{enlace}\x1b\\{palabra}\x1b]8;;\x1b\\"));
        for bueno in ["https://claude.ai/login?x=1", "http://localhost:3000", "HTTPS://CLAUDE.AI"] {
            assert_eq!(escondido(bueno, "pulsa aquí").as_deref(), Some(bueno));
        }
        for malo in [
            "file:///C:/Windows/System32/calc.exe", "C:\\Windows\\System32\\calc.exe", "\\\\servidor\\a.exe",
            "ms-settings:", "javascript:alert(1)", "http:calc.exe", "httpsx://a", "https://",
        ] {
            assert_eq!(escondido(malo, "pulsa aquí"), None, "{malo}");
            assert_eq!(en(malo), None, "{malo}");
        }
        // Lo que se lee es lo que se abre.
        assert_eq!(escondido("file:///C:/a.exe", "https://claude.ai").as_deref(), Some("https://claude.ai"));
        assert_eq!(en("https://claude.ai y ya").as_deref(), Some("https://claude.ai"));
    }

    #[test]
    fn lo_que_se_suelta_va_entre_las_comillas_de_cada_interprete() {
        let ruta = "C:\\fotos de l'avi\\a$b & c;d.png";
        for (interprete, bien) in [
            (Interprete::PowerShell, "'C:\\fotos de l''avi\\a$b & c;d.png'"),
            (Interprete::Bash, "'C:\\fotos de l'\\''avi\\a$b & c;d.png'"),
            (Interprete::Cmd, "\"C:\\fotos de l'avi\\a$b & c;d.png\""),
        ] {
            assert_eq!(entre_comillas(ruta, interprete), bien);
            // Un salto de línea en el nombre mandaría la orden a medias.
            assert_eq!(entre_comillas("a\r\nb\x1b\tc", interprete).trim_matches(['\'', '"']), "abc");
        }
        // Para PowerShell, estas también cierran.
        assert_eq!(entre_comillas("l’avi", Interprete::PowerShell), "'l’’avi'");
        assert_eq!(entre_comillas("l’avi", Interprete::Bash), "'l’avi'");
    }

    /// Un `cmd` sin ventana con otra orden dentro.
    fn cmd(orden: &[&str]) -> Child {
        let mut cmd = crate::motor::orden_sin_ventana("cmd".as_ref());
        cmd.arg("/c").args(orden).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap()
    }

    #[test]
    fn se_sabe_que_sigue_en_marcha_dentro_de_un_interprete() {
        // Los tres se quedan esperando: uno con un programa dentro de otro intérprete, otro con un
        // intérprete vacío y el último con nada.
        let mut todos = [cmd(&["cmd", "/c", "sort"]), cmd(&["cmd", "/c", "pause"]), cmd(&["pause"])];
        let bien = [
            (Some("sort".to_string()), Interprete::Cmd),
            (Some("cmd".to_string()), Interprete::Cmd),
            (None, Interprete::PowerShell),
        ];
        let mira = |cmd: &Child| (en_marcha_en(cmd.id()), interprete_abierto(cmd.id()));
        let (mut visto, mut consola) = (todos.each_ref().map(mira), false);
        for _ in 0..100 {
            if visto == bien && consola {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            visto = todos.each_ref().map(mira);
            consola = hijos(todos[2].id()).iter().any(|hijo| hijo.programa == "conhost.exe");
        }
        for cmd in &mut todos {
            cmd.kill().unwrap();
            cmd.wait().unwrap();
        }
        assert_eq!(visto, bien);
        // El que no tiene nada en marcha sí tiene lo que pone Windows para su consola.
        assert!(consola);
        assert_eq!(en_marcha_en(todos[0].id()), None);
    }

    #[test]
    fn se_reconocen_los_interpretes() {
        for (programa, interprete) in [
            ("pwsh", Some(Interprete::PowerShell)), ("PowerShell", Some(Interprete::PowerShell)),
            ("bash", Some(Interprete::Bash)), ("wsl", Some(Interprete::Bash)), ("CMD", Some(Interprete::Cmd)),
            ("node", None), ("claude", None),
        ] {
            assert_eq!(Interprete::de(programa), interprete, "{programa}");
        }
    }
}
