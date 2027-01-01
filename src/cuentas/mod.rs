// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las cuentas: instalar una IA, entrar con la cuenta de cada persona y ponerla al día, sin abrir un terminal.
//!
//! Lo hacen sus propios programas, sin que se vean, y solo cuando la persona lo pide. Aquí se sabe cómo va cada uno,
//! para contarlo igual en un chat que en «Agentes». La cuenta se guarda donde la guarde cada IA: aquí no llega.

mod agentes;
mod camino;
mod ordenes;
mod panel;
mod version;
mod vista;

pub use agentes::{Agentes, AvisoAgentes, Pestana};
pub use ordenes::Paso;
use panel::{AvisoPanel, Panel};
pub use version::{Versiones, pregunta_la_de_claude, se_queda_corta};
pub use vista::conexion;

use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Read, Write as _};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use gpui_kit::{App, AppContext as _, Global, Task};

use crate::claves::Claves;
use crate::ias::{Entra, Ia, Instaladas, casa};
use crate::idioma::t;
use crate::listas::Listas;
use crate::motor::orden_sin_ventana;
use crate::sistema::{self, Atadura};
use ordenes::Encargo;

/// Lo que se espera a que una IA diga si se ha entrado, o winget si hay algo más nuevo.
const PREGUNTA: Duration = Duration::from_secs(25);
/// Cada cuánto se mira si hay versiones nuevas.
const CADA_CUANTO: Duration = Duration::from_secs(6 * 60 * 60);

/// Lo que se está haciendo con una IA, o cómo ha fallado.
pub struct Gestion {
    pub paso: Paso,
    /// Lo que se ejecuta, para enseñarlo.
    pub orden: String,
    /// La página en la que se entra, por si el navegador no se abre solo, y el código que hay que escribir en ella.
    pub enlace: Option<String>,
    pub codigo: Option<String>,
    pub fallo: Option<String>,
    con_codigo: bool,
    abierto: Option<Abierto>,
    _tarea: Task<()>,
}

/// Cómo está una IA para quien la quiere usar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situacion {
    NoEsta,
    /// Está, y dice que no se ha entrado.
    FaltaEntrar,
    /// Está, y no se sabe si se ha entrado.
    NoSeSabe,
    Lista,
    EnMarcha(Paso),
    HaFallado(Paso),
}

fn situacion(ia: Ia, esta: bool, dentro: Option<bool>, gestion: Option<(Paso, bool)>) -> Situacion {
    match (gestion, dentro) {
        (Some((paso, true)), _) => Situacion::HaFallado(paso),
        (Some((paso, false)), _) => Situacion::EnMarcha(paso),
        _ if !esta => Situacion::NoEsta,
        _ if ia.ficha().entra == Entra::SinCuenta => Situacion::Lista,
        (_, Some(true)) => Situacion::Lista,
        (_, Some(false)) => Situacion::FaltaEntrar,
        (_, None) => Situacion::NoSeSabe,
    }
}

#[derive(Default)]
pub struct Cuentas {
    /// En cuáles se ha entrado, de las que lo han dicho.
    dentro: HashMap<Ia, bool>,
    /// De cuáles hay una versión más nueva.
    nuevas: HashSet<Ia>,
    gestiones: HashMap<Ia, Gestion>,
    /// Cuándo se miró por última vez si había versiones nuevas.
    miradas: Option<Instant>,
}

impl Global for Cuentas {}

impl Cuentas {
    pub fn como_esta(ia: Ia, cx: &App) -> Situacion {
        let gestion = Self::gestion(ia, cx).map(|gestion| (gestion.paso, gestion.fallo.is_some()));
        let dentro = cx.try_global::<Self>().and_then(|cuentas| cuentas.dentro.get(&ia).copied());
        situacion(ia, Instaladas::de(ia, cx).is_some(), dentro, gestion)
    }

    pub fn gestion(ia: Ia, cx: &App) -> Option<&Gestion> {
        cx.try_global::<Self>()?.gestiones.get(&ia)
    }

    pub fn hay_nueva(ia: Ia, cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|cuentas| cuentas.nuevas.contains(&ia))
    }

    pub fn con_version_nueva(cx: &App) -> HashSet<Ia> {
        cx.try_global::<Self>().map(|cuentas| cuentas.nuevas.clone()).unwrap_or_default()
    }

    /// Lo ha dicho ella al abrir un chat: vale más que lo que se supiera.
    pub fn ha_dicho(ia: Ia, dentro: bool, cx: &mut App) {
        if cx.try_global::<Self>().and_then(|cuentas| cuentas.dentro.get(&ia).copied()) != Some(dentro) {
            cx.default_global::<Self>().dentro.insert(ia, dentro);
        }
    }

    pub fn empieza(ia: Ia, paso: Paso, cx: &mut App) {
        Self::empieza_asi(ia, paso, false, Duration::ZERO, cx);
    }

    /// Por si el navegador no se abre: en vez de volver solo, da un código para escribirlo en la página.
    pub fn entra_con_codigo(ia: Ia, cx: &mut App) {
        Self::cancela(ia, cx);
        Self::empieza_asi(ia, Paso::Entra, true, Duration::ZERO, cx);
    }

    /// `espera` es lo que tardan en cerrarse los chats que la tenían abierta: en uso, Windows no deja cambiarla.
    pub fn pon_al_dia(ia: Ia, espera: Duration, cx: &mut App) {
        Self::empieza_asi(ia, Paso::PonAlDia, false, espera, cx);
    }

    fn empieza_asi(ia: Ia, paso: Paso, con_codigo: bool, espera: Duration, cx: &mut App) {
        if matches!(Self::como_esta(ia, cx), Situacion::EnMarcha(_)) {
            return;
        }
        let (npm, programa) = (Instaladas::npm(cx), Instaladas::de(ia, cx).map(|esta| esta.programa));
        let encargos: Vec<Encargo> = match (paso, programa) {
            (Paso::Instala, _) => ordenes::instala(ia, npm.as_deref()),
            (Paso::Entra, Some(programa)) => ordenes::entra(ia, &programa, con_codigo).into_iter().collect(),
            (Paso::PonAlDia, Some(programa)) => ordenes::pon_al_dia(ia, &programa, npm.as_deref()).into_iter().collect(),
            (_, None) => vec![],
        };
        let Some(primero) = encargos.first() else { return };
        let orden = primero.dicho();
        let (avisa, oye) = smol::channel::unbounded();
        std::thread::spawn(move || {
            std::thread::sleep(espera);
            let mut acaba = Ok(());
            for encargo in &encargos {
                avisa.send_blocking(Dicho::Empieza(encargo.dicho())).ok();
                acaba = corre(encargo, paso == Paso::Entra, None, &avisa);
                if acaba.is_err() || avisa.is_closed() {
                    break;
                }
            }
            avisa.send_blocking(Dicho::Acaba(acaba)).ok();
        });
        let tarea = cx.spawn(async move |cx| {
            let mut dichas = vec![];
            while let Ok(dicho) = oye.recv().await {
                match dicho {
                    Dicho::Acaba(como) => {
                        let como = como.map_err(|error| ordenes::lo_ultimo(&dichas).unwrap_or(error));
                        return cx.update(|cx| Self::acaba(ia, paso, como, cx));
                    }
                    Dicho::Linea(linea) => {
                        let (enlace, codigo) = (ordenes::enlace(&linea), ordenes::codigo(&linea));
                        dichas.push(linea);
                        if enlace.is_some() || codigo.is_some() {
                            cx.update(|cx| {
                                Self::cambia(ia, cx, |gestion| {
                                    gestion.enlace = gestion.enlace.take().or(enlace);
                                    gestion.codigo = gestion.codigo.take().or(codigo);
                                });
                            });
                        }
                    }
                    Dicho::Empieza(orden) => cx.update(|cx| Self::cambia(ia, cx, |gestion| gestion.orden = orden)),
                    Dicho::Abierto(abierto) => {
                        cx.update(|cx| Self::cambia(ia, cx, |gestion| gestion.abierto = Some(abierto)));
                    }
                }
            }
        });
        let gestion = Gestion {
            paso,
            orden,
            enlace: None,
            codigo: None,
            fallo: None,
            con_codigo,
            abierto: None,
            _tarea: tarea,
        };
        cx.default_global::<Self>().gestiones.insert(ia, gestion);
    }

    fn cambia(ia: Ia, cx: &mut App, como: impl FnOnce(&mut Gestion)) {
        if let Some(gestion) = cx.default_global::<Self>().gestiones.get_mut(&ia) {
            como(gestion);
        }
    }

    /// No se ha podido ni empezar, y por qué.
    pub fn no_puede(ia: Ia, paso: Paso, porque: String, cx: &mut App) {
        let gestion = Gestion {
            paso,
            orden: String::new(),
            enlace: None,
            codigo: None,
            fallo: Some(porque),
            con_codigo: false,
            abierto: None,
            _tarea: Task::ready(()),
        };
        cx.default_global::<Self>().gestiones.insert(ia, gestion);
    }

    /// Para lo que se esté haciendo, o quita de en medio lo que ha fallado.
    pub fn cancela(ia: Ia, cx: &mut App) {
        if let Some(gestion) = cx.default_global::<Self>().gestiones.remove(&ia)
            && let Some(abierto) = gestion.abierto
        {
            std::thread::spawn(move || abierto.cierra());
        }
    }

    fn acaba(ia: Ia, paso: Paso, como: Result<(), String>, cx: &mut App) {
        if paso == Paso::Entra {
            match como {
                Ok(()) => {
                    Listas::ha_cambiado(ia, cx);
                    let cuentas = cx.default_global::<Self>();
                    cuentas.gestiones.remove(&ia);
                    cuentas.dentro.insert(ia, true);
                }
                Err(error) => Self::cambia(ia, cx, |gestion| gestion.fallo = Some(error)),
            }
            return;
        }
        // Lo que cuenta es si ahora está: winget puede quejarse de algo que no importa.
        let mira = cx.background_spawn(async { Instaladas::mira() });
        let antes = Instaladas::de(ia, cx).map(|esta| esta.programa);
        cx.spawn(async move |cx| {
            let hay = mira.await;
            let suya = hay.programa(ia);
            let dentro = match suya.clone() {
                Some(programa) if paso == Paso::Instala => {
                    cx.background_spawn(async move { pregunta_si_esta(ia, programa) }).await
                }
                _ => None,
            };
            cx.update(|cx| {
                cx.set_global(hay);
                let fallo = match como {
                    Err(error) if suya.is_none() || suya == antes => Some(error),
                    Ok(()) if suya.is_none() => Some(t!("Se ha instalado, pero no aparece. Cierra Lup y ábrelo otra vez.").into()),
                    _ => None,
                };
                if fallo.is_some() {
                    return Self::cambia(ia, cx, |gestion| gestion.fallo = fallo);
                }
                Listas::ha_cambiado(ia, cx);
                version::olvida(cx);
                let cuentas = cx.default_global::<Self>();
                cuentas.gestiones.remove(&ia);
                cuentas.nuevas.remove(&ia);
                if let Some(dentro) = dentro {
                    cuentas.dentro.insert(ia, dentro);
                }
                // Recién instalada, lo siguiente es entrar: no hay que volver a pedirlo.
                let falta = matches!(Self::como_esta(ia, cx), Situacion::FaltaEntrar | Situacion::NoSeSabe);
                if paso == Paso::Instala && falta {
                    Self::empieza(ia, Paso::Entra, cx);
                }
            });
        })
        .detach();
    }

    /// Les pregunta a las que hay si se ha entrado. Las que no saben decirlo se quedan como estaban.
    pub fn pregunta_quien_esta(cx: &mut App) {
        for ia in Instaladas::cuales(cx) {
            let Some(programa) = Instaladas::de(ia, cx).map(|esta| esta.programa) else { continue };
            let pregunta = cx.background_spawn(async move { pregunta_si_esta(ia, programa) });
            cx.spawn(async move |cx| {
                if let Some(dentro) = pregunta.await {
                    cx.update(|cx| Self::ha_dicho(ia, dentro, cx));
                }
            })
            .detach();
        }
    }

    /// Mira si hay versiones más nuevas de las que se instalan con winget, de vez en cuando. No cambia nada.
    pub fn mira_si_hay_nuevas(cx: &mut App) {
        let hace_poco = |miradas: Instant| miradas.elapsed() < CADA_CUANTO;
        if winget().is_none() || cx.default_global::<Self>().miradas.is_some_and(hace_poco) {
            return;
        }
        let suyas: Vec<(Ia, &str)> =
            Instaladas::cuales(cx).into_iter().filter_map(|ia| Some((ia, ordenes::en_winget(ia)?))).collect();
        if suyas.is_empty() {
            return;
        }
        cx.default_global::<Self>().miradas = Some(Instant::now());
        let mira = cx.background_spawn(async move {
            let hay = |(ia, id): &(Ia, &str)| {
                let (_, dicho) = oye_entero(&ordenes::pregunta_si_hay_nueva(id))?;
                ordenes::hay_nueva(&dicho, id).then_some(*ia)
            };
            suyas.iter().filter_map(hay).collect::<HashSet<Ia>>()
        });
        cx.spawn(async move |cx| {
            let nuevas = mira.await;
            cx.update(|cx| {
                if cx.default_global::<Self>().nuevas != nuevas {
                    cx.default_global::<Self>().nuevas = nuevas;
                }
            });
        })
        .detach();
    }
}

impl Gestion {
    /// Si aún puede probar con un código.
    pub fn le_queda_el_codigo(&self, ia: Ia) -> bool {
        self.paso == Paso::Entra && !self.con_codigo && matches!(ia.ficha().entra, Entra::Con { codigo: Some(_), .. })
    }
}

// ---------------------------------------------------------------------------------------------
// Los programas

enum Dicho {
    Empieza(String),
    Abierto(Abierto),
    Linea(String),
    Acaba(Result<(), String>),
}

/// Un programa en marcha, para poder cerrarlo.
#[derive(Clone)]
struct Abierto {
    pid: u32,
    atadura: Arc<Atadura>,
}

impl Abierto {
    /// Lo que haya abierto él va por libre: es el navegador, y ese no se cierra. Pero muchas IA son un programa que abre
    /// a otro, y ese sí es suyo.
    fn cierra(&self) {
        let suyos = |pid| sistema::hijos(pid).into_iter().filter(|hijo| hijo.programa.eq_ignore_ascii_case("node.exe"));
        for hijo in suyos(self.pid).flat_map(|hijo| suyos(hijo.pid).chain([hijo.clone()])).collect::<Vec<_>>() {
            sistema::cierra(hijo.pid);
        }
        self.atadura.corta();
    }
}

/// En las pruebas no se toca lo que haya instalado en el ordenador: hay uno de mentira, o ninguno.
fn winget() -> Option<PathBuf> {
    if cfg!(feature = "manejo") { std::env::var_os("LUP_WINGET").map(PathBuf::from) } else { Some("winget".into()) }
}

/// Lo ejecuta y va contando lo que dice. No vuelve hasta que acaba. `por_libre`, si lo que abra no se cierra con él.
fn corre(
    encargo: &Encargo,
    por_libre: bool,
    tope: Option<Duration>,
    avisa: &smol::channel::Sender<Dicho>,
) -> Result<(), String> {
    let codigo = ejecuta(encargo, por_libre, tope, |dicho| avisa.send_blocking(dicho).is_ok())?;
    if ordenes::ha_ido_bien(codigo) { Ok(()) } else { Err(t!("Se ha cerrado sin decir por qué.").into()) }
}

/// Lo mismo, y devuelve con qué ha acabado. Si `avisa` dice que no, es que ya no interesa: se cierra.
fn ejecuta(
    encargo: &Encargo,
    por_libre: bool,
    tope: Option<Duration>,
    avisa: impl Fn(Dicho) -> bool,
) -> Result<Option<i32>, String> {
    let es_winget = encargo.programa.as_os_str() == "winget";
    let programa = if es_winget { winget().ok_or(t!("Aquí no hay winget."))? } else { encargo.programa.clone() };
    let mut orden = orden_sin_ventana(&programa);
    Claves::solo_con_la_cuenta().viste(&mut orden);
    orden
        .args(&encargo.argumentos)
        .current_dir(casa().unwrap_or_else(std::env::temp_dir))
        .stdin(if encargo.escribe.is_empty() { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let abre = if por_libre { sistema::abre_solo } else { sistema::abre_atado };
    let (mut hijo, atadura) = abre(&mut orden).map_err(|error| t!("No ha podido abrirse: {error}"))?;
    let abierto = Abierto { pid: hijo.id(), atadura: Arc::new(atadura) };
    let mut sigue = avisa(Dicho::Abierto(abierto.clone()));
    // Sin soltarla: quedarse sin entrada, para algunas, es que hay que cerrarse.
    let mut entrada = hijo.stdin.take();
    if let Some(entrada) = &mut entrada {
        for linea in &encargo.escribe {
            writeln!(entrada, "{linea}").and_then(|()| entrada.flush()).ok();
        }
    }
    let (manda, lineas) = mpsc::channel();
    let salidas: [Option<Box<dyn Read + Send>>; 2] =
        [hijo.stdout.take().map(|s| Box::new(s) as _), hijo.stderr.take().map(|s| Box::new(s) as _)];
    for salida in salidas.into_iter().flatten() {
        let manda = manda.clone();
        std::thread::spawn(move || trozos(salida).try_for_each(|linea| manda.send(linea)));
    }
    drop(manda);
    let empezo = Instant::now();
    let mut ha_contestado = None;
    loop {
        match lineas.recv_timeout(Duration::from_millis(150)) {
            Ok(linea) => {
                let linea = ordenes::sin_adornos(&linea);
                if !encargo.escribe.is_empty() {
                    ha_contestado = ordenes::contesta(&linea);
                }
                sigue = sigue && (linea.is_empty() || avisa(Dicho::Linea(linea)));
            }
            // El navegador puede quedarse con su salida: si él ya se ha cerrado, no hay más que oír.
            Err(mpsc::RecvTimeoutError::Timeout) if matches!(hijo.try_wait(), Ok(Some(_))) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => sigue = sigue && tope.is_none_or(|tope| empezo.elapsed() < tope),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if ha_contestado.is_some() || !sigue {
            abierto.cierra();
            break;
        }
    }
    let codigo = hijo.wait().ok().and_then(|estado| estado.code());
    match ha_contestado {
        Some(como) => como.map(|()| Some(0)),
        None if !sigue => Err(t!("Se ha parado.").into()),
        None => Ok(codigo),
    }
}

/// Todo lo que dice, de una vez, y con qué acaba. `None` si no se ha podido, o tarda demasiado.
fn oye_entero(encargo: &Encargo) -> Option<(Option<i32>, String)> {
    let dicho = std::cell::RefCell::new(String::new());
    let codigo = ejecuta(encargo, false, Some(PREGUNTA), |uno| {
        if let Dicho::Linea(linea) = uno {
            dicho.borrow_mut().push_str(&(linea + "\n"));
        }
        true
    });
    Some((codigo.ok()?, dicho.into_inner()))
}

fn pregunta_si_esta(ia: Ia, programa: PathBuf) -> Option<bool> {
    let (codigo, _) = oye_entero(&ordenes::pregunta_si_esta(ia, &programa)?)?;
    ordenes::esta_dentro(codigo)
}

/// Lo que va diciendo, cortado por líneas. Una barra de progreso vuelve al principio de la suya: también corta ahí.
fn trozos(lee: impl Read) -> impl Iterator<Item = String> {
    let mut bytes = BufReader::new(lee).bytes().map_while(Result::ok);
    std::iter::from_fn(move || {
        let mut linea = vec![];
        loop {
            match bytes.next() {
                Some(b'\n' | b'\r') => break,
                Some(byte) => linea.push(byte),
                None if linea.is_empty() => return None,
                None => break,
            }
        }
        Some(String::from_utf8_lossy(&linea).into_owned())
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cmd(orden: &str) -> Encargo {
        Encargo { programa: "cmd".into(), argumentos: vec!["/c".into(), orden.into()], escribe: vec![] }
    }

    /// Lo que cuenta un programa de verdad, y cómo acaba.
    fn oye(encargo: &Encargo) -> (Vec<String>, Result<(), String>) {
        let (avisa, llega) = smol::channel::unbounded();
        let como = corre(encargo, true, Some(Duration::from_secs(20)), &avisa);
        drop(avisa);
        let lineas = std::iter::from_fn(|| llega.recv_blocking().ok());
        (lineas.filter_map(|dicho| if let Dicho::Linea(linea) = dicho { Some(linea) } else { None }).collect(), como)
    }

    #[test]
    fn cuenta_lo_que_dice_el_programa_y_si_ha_ido_bien() {
        let (dicho, como) = oye(&cmd("echo Abre https://x.ai/oauth2/authorize& echo otra 1>&2"));
        assert!(dicho.iter().any(|linea| linea == "Abre https://x.ai/oauth2/authorize"), "{dicho:?}");
        assert!(dicho.iter().any(|linea| linea == "otra"), "{dicho:?}");
        assert_eq!(como, Ok(()));
        assert!(oye(&cmd("exit 3")).1.is_err());
        let no_hay = Encargo { programa: "no-hay-tal-programa".into(), ..cmd("") };
        assert!(oye(&no_hay).1.unwrap_err().starts_with("No ha podido abrirse"));
    }

    #[test]
    fn si_ya_no_interesa_se_cierra() {
        let espera = cmd("ping -n 30 127.0.0.1");
        let empezo = Instant::now();
        assert!(ejecuta(&espera, false, None, |dicho| !matches!(dicho, Dicho::Linea(_))).is_err());
        assert!(ejecuta(&espera, false, Some(Duration::from_millis(300)), |_| true).is_err());
        assert!(empezo.elapsed() < Duration::from_secs(10), "{:?}", empezo.elapsed());
    }

    #[test]
    fn una_barra_de_progreso_no_se_queda_sin_leer() {
        let dicho: Vec<String> = trozos("10 %\r20 %\r\nhecho".as_bytes()).collect();
        assert_eq!(dicho, ["10 %", "20 %", "", "hecho"]);
    }

    #[test]
    fn cada_ia_esta_en_un_sitio_del_camino() {
        let de = |ia, esta, dentro, gestion| situacion(ia, esta, dentro, gestion);
        assert_eq!(de(Ia::Claude, false, None, None), Situacion::NoEsta);
        assert_eq!(de(Ia::Claude, true, None, None), Situacion::NoSeSabe);
        assert_eq!(de(Ia::Claude, true, Some(false), None), Situacion::FaltaEntrar);
        assert_eq!(de(Ia::Claude, true, Some(true), None), Situacion::Lista);
        // La que funciona sin cuenta está lista con estar.
        assert_eq!(de(Ia::OpenCode, true, None, None), Situacion::Lista);
        assert_eq!(de(Ia::OpenCode, false, None, Some((Paso::Instala, false))), Situacion::EnMarcha(Paso::Instala));
        assert_eq!(de(Ia::Grok, true, Some(true), Some((Paso::PonAlDia, true))), Situacion::HaFallado(Paso::PonAlDia));
        // Quitada después de haber entrado, ya no está.
        assert_eq!(de(Ia::Claude, false, Some(true), None), Situacion::NoEsta);
    }
}
