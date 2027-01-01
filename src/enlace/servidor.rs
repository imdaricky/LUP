// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El servidor: escucha en la dirección de casa y atiende a cada móvil en sus propios hilos.
//!
//! La ventana nunca espera a nadie. Deja aquí cómo está todo, y cada móvil recoge lo que ha cambiado desde lo último que
//! le llegó: uno lento recibe menos veces, no frena a los demás ni hace cola.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use smol::channel::{Receiver, Sender, TrySendError};

use super::apreton::{Claves, Saludo, VERSION, en_letras};
use super::cifrado::{Cerradura, azar};
use super::freno::Freno;
use super::habla::{Acuse, Cambios, Chat, Cuenta, Detalle, Dice, Lista, Orden, Porque, Quien, nombre_limpio};
use super::http::{self, No, Pide};
use super::moviles::{Apuntado, Moviles};
use super::red::Casa;
use super::ws::{self, Llega};
use super::pagina;
use crate::idioma::t;
use crate::piezas::ahora as hoy;

/// El primero que se prueba. No es de nadie conocido.
const PUERTO: u16 = 47_620;
/// Lo que se le da a alguien para decir qué quiere.
const PRESENTARSE: Duration = Duration::from_secs(5);
/// El móvil da señales cada 15 segundos. Pasado esto, no está.
const CALLADO: Duration = Duration::from_secs(45);
/// Si en esto no ha recogido lo que se le manda, se corta: ya volverá.
const RECOGER: Duration = Duration::from_secs(10);
const CONEXIONES: usize = 32;
const DE_UNO: usize = 12;
/// Las pestañas del mismo móvil, más la que se quedó a medias al cortarse la wifi.
const DEL_MISMO_MOVIL: usize = 3;
/// Los mensajes por segundo que se le leen a uno. Una persona no llega ni a diez.
const POR_SEGUNDO: u32 = 30;
const ACUSES: usize = 200;
const ENCARGOS: usize = 128;

/// Lo que el servidor le cuenta a la ventana.
#[derive(Debug)]
pub enum Aviso {
    /// Alguien ha entrado con el código.
    Nuevo(String),
    /// Han entrado, salido o cambiado de hilo.
    Cambian,
    /// Un móvil pide algo. Se contesta con `acusa`.
    Orden { movil: String, sena: String, orden: Orden },
    /// Quiere ver lo que hay dentro de un paso. Se contesta con `detalla`.
    Detalle { conexion: u64, hilo: u64, pieza: usize },
    /// Ha dejado de escuchar sin que se lo pidan.
    SeHaCaido,
}

struct Conexion {
    movil: String,
    mira: Option<Mira>,
    buzon: VecDeque<Cuenta>,
    adios: Option<Porque>,
    toma: TcpStream,
}

#[derive(Clone, Copy, PartialEq)]
struct Mira {
    hilo: u64,
    desde: Option<usize>,
    /// Cada vez que lo pide va entero: puede haber perdido lo que tenía.
    vez: u64,
}

/// Lo que ha pasado con cada orden de un móvil, para no hacerla dos veces.
#[derive(Default)]
struct Hechas(VecDeque<(String, Option<Acuse>)>);

impl Hechas {
    /// Si es la primera vez que se ve. Si no, y ya se sabe cómo acabó, lo que se le dijo.
    fn llega(&mut self, sena: &str) -> Result<(), Option<Acuse>> {
        if let Some((_, acuse)) = self.0.iter().find(|(una, _)| una == sena) {
            return Err(acuse.clone());
        }
        if self.0.len() >= ACUSES {
            self.0.pop_front();
        }
        self.0.push_back((sena.into(), None));
        Ok(())
    }

    fn acaba(&mut self, acuse: &Acuse) {
        if let Some((_, van)) = self.0.iter_mut().find(|(una, _)| *una == acuse.sena) {
            *van = Some(acuse.clone());
        }
    }
}

struct Dentro {
    moviles: Moviles,
    freno: Freno,
    lista: Arc<Lista>,
    /// Los que alguien está mirando.
    chats: HashMap<u64, Hay>,
    conexiones: HashMap<u64, Conexion>,
    hechas: HashMap<String, Hechas>,
    /// Cuántas tomas hay abiertas de cada sitio, también las que aún no han dicho quiénes son.
    abiertas: HashMap<IpAddr, usize>,
    siguiente: u64,
}

#[derive(Clone)]
enum Hay {
    Chat(Arc<Chat>),
    NoEsta,
}

struct Comun {
    dentro: Mutex<Dentro>,
    /// Suena cuando hay algo que contar.
    timbre: Condvar,
    /// De uno en uno, para que lo último que se escriba sea lo último que ha pasado.
    guardando: Mutex<()>,
    apagado: AtomicBool,
    avisa: Sender<Aviso>,
    casa: Casa,
    /// Tal y como lo escribe el navegador: `192.168.1.20:47620`.
    sitio: String,
    arranque: String,
    ordenador: String,
}

/// El servidor en marcha. Al soltarlo, se apaga y se despide de todos.
pub struct Servidor {
    comun: Arc<Comun>,
    escucha: Option<JoinHandle<()>>,
    direccion: SocketAddr,
}

/// Uno que está dentro ahora.
#[derive(Debug, Clone, PartialEq)]
pub struct Apunte {
    pub id: String,
    pub nombre: String,
    pub visto: u64,
    pub dentro: bool,
}

impl Servidor {
    pub fn enciende(casa: Casa, ordenador: String, mut moviles: Moviles) -> io::Result<(Self, Receiver<Aviso>)> {
        if !casa.vale() {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, t!("No es una dirección de una red de casa.")));
        }
        let puertos = moviles.puerto.into_iter().chain(PUERTO..PUERTO + 10).chain([0]);
        let mut fallo = None;
        let oido = puertos.into_iter().find_map(|puerto| {
            TcpListener::bind((casa.ip, puerto)).map_err(|error| fallo = Some(error)).ok()
        });
        let Some(oido) = oido else { return Err(fallo.unwrap_or_else(|| io::ErrorKind::AddrInUse.into())) };
        let direccion = oido.local_addr()?;
        if moviles.puerto != Some(direccion.port()) {
            moviles.puerto = Some(direccion.port());
            moviles.para_guardar().guarda().ok();
        }
        let (avisa, avisos) = smol::channel::bounded(ENCARGOS);
        let comun = Arc::new(Comun {
            dentro: Mutex::new(Dentro {
                moviles,
                freno: Freno::default(),
                lista: Arc::default(),
                chats: HashMap::new(),
                conexiones: HashMap::new(),
                hechas: HashMap::new(),
                abiertas: HashMap::new(),
                siguiente: 1,
            }),
            timbre: Condvar::new(),
            guardando: Mutex::new(()),
            apagado: AtomicBool::new(false),
            avisa,
            casa,
            sitio: direccion.to_string(),
            arranque: en_letras(&azar::<9>()),
            ordenador,
        });
        let suyo = comun.clone();
        let escucha = thread::Builder::new().name("lup-movil".into()).spawn(move || suyo.escucha(&oido))?;
        Ok((Self { comun, escucha: Some(escucha), direccion }, avisos))
    }

    pub fn sitio(&self) -> &str {
        &self.comun.sitio
    }

    /// Lo que va en el código: la dirección y, detrás de `#`, el secreto, que el navegador no manda a nadie.
    pub fn saca_codigo(&self) -> String {
        let secreto = self.comun.mira().moviles.saca_codigo(Instant::now());
        format!("http://{}/#{}", self.comun.sitio, en_letras(&secreto))
    }

    pub fn tira_el_codigo(&self) {
        self.comun.mira().moviles.tira_el_codigo();
    }

    pub fn codigo_vivo(&self) -> Option<Duration> {
        self.comun.mira().moviles.codigo_vivo(Instant::now())
    }

    pub fn moviles(&self) -> Vec<Apunte> {
        let dentro = self.comun.mira();
        let esta = |id: &str| dentro.conexiones.values().any(|una| una.movil == id && una.adios.is_none());
        let apunte = |uno: &Apuntado| Apunte { id: uno.id.clone(), nombre: uno.nombre.clone(), visto: uno.visto, dentro: esta(&uno.id) };
        dentro.moviles.apuntados().iter().map(apunte).collect()
    }

    /// Los hilos que alguien tiene delante, y desde qué pieza los quiere quien quiere más.
    pub fn que_miran(&self) -> HashMap<u64, Option<usize>> {
        let dentro = self.comun.mira();
        let mut miran: HashMap<u64, Option<usize>> = HashMap::new();
        for mira in dentro.conexiones.values().filter_map(|una| una.mira) {
            let desde = miran.entry(mira.hilo).or_default();
            *desde = [*desde, mira.desde].into_iter().flatten().min();
        }
        miran
    }

    pub fn quita(&self, movil: &str) {
        let mut dentro = self.comun.mira();
        dentro.moviles.quita(movil);
        dentro.hechas.remove(movil);
        for una in dentro.conexiones.values_mut().filter(|una| una.movil == movil) {
            una.adios = Some(Porque::Quitado);
        }
        drop(dentro);
        self.comun.timbre.notify_all();
        // Sin dejarlo para luego: si Lup se cierra ahora, que no vuelva a entrar.
        self.comun.guarda();
    }

    pub fn publica_la_lista(&self, lista: Lista) {
        let mut dentro = self.comun.mira();
        if *dentro.lista != lista {
            dentro.lista = Arc::new(lista);
            self.comun.timbre.notify_all();
        }
    }

    /// Cómo está ese chat. Nada, si ya no existe.
    pub fn publica_un_chat(&self, hilo: u64, chat: Option<Chat>) {
        let mut dentro = self.comun.mira();
        dentro.chats.insert(hilo, chat.map_or(Hay::NoEsta, |chat| Hay::Chat(Arc::new(chat))));
        self.comun.timbre.notify_all();
    }

    /// Los que ya no mira nadie, fuera.
    pub fn solo_estos_chats(&self, miran: &HashMap<u64, Option<usize>>) {
        self.comun.mira().chats.retain(|hilo, _| miran.contains_key(hilo));
    }

    pub fn acusa(&self, movil: &str, acuse: Acuse) {
        self.comun.acusa(movil, acuse);
    }

    pub fn detalla(&self, conexion: u64, detalle: Detalle) {
        if let Some(una) = self.comun.mira().conexiones.get_mut(&conexion) {
            una.buzon.push_back(Cuenta::Detalle(detalle));
        }
        self.comun.timbre.notify_all();
    }
}

impl Drop for Servidor {
    fn drop(&mut self) {
        self.comun.apagado.store(true, Ordering::Relaxed);
        for una in self.comun.mira().conexiones.values_mut() {
            una.adios = Some(Porque::Apagado);
        }
        self.comun.timbre.notify_all();
        // Está dormido esperando a que llegue alguien: se le llama para que se entere. Luego se le espera, que es un
        // instante, para que la puerta esté cerrada de verdad cuando la pantalla diga que lo está.
        if TcpStream::connect_timeout(&self.direccion, Duration::from_millis(500)).is_ok()
            && let Some(escucha) = self.escucha.take()
        {
            escucha.join().ok();
        }
    }
}

impl Comun {
    fn mira(&self) -> MutexGuard<'_, Dentro> {
        // Si un hilo se ha roto con esto en la mano, lo de dentro sigue valiendo: son listas y mapas.
        self.dentro.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Escribir en el disco puede tardar, y mientras tanto la ventana no puede esperar por lo de dentro.
    fn guarda(&self) {
        let _turno = self.guardando.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let para_guardar = self.mira().moviles.para_guardar();
        para_guardar.guarda().ok();
    }

    fn escucha(self: Arc<Self>, oido: &TcpListener) {
        let mut seguidos = 0;
        while !self.apagado.load(Ordering::Relaxed) {
            match oido.accept() {
                Ok((toma, SocketAddr::V4(de))) => {
                    seguidos = 0;
                    self.clone().llega(toma, *de.ip());
                }
                Ok(_) => {}
                // Quien se arrepiente a mitad da un error que no es de nadie. Muchos seguidos, es que esto se ha roto.
                Err(_) if seguidos < 50 => {
                    seguidos += 1;
                    thread::sleep(Duration::from_millis(20));
                }
                Err(_) => {
                    self.avisa.try_send(Aviso::SeHaCaido).ok();
                    return;
                }
            }
        }
    }

    fn llega(self: Arc<Self>, mut toma: TcpStream, de: Ipv4Addr) {
        if self.apagado.load(Ordering::Relaxed) || !self.casa.es_de_aqui(de) {
            return;
        }
        let de = IpAddr::V4(de);
        let cabe = {
            let mut dentro = self.mira();
            let todas: usize = dentro.abiertas.values().sum();
            let suyas = dentro.abiertas.entry(de).or_default();
            let cabe = todas < CONEXIONES && *suyas < DE_UNO;
            *suyas += usize::from(cabe);
            cabe
        };
        toma.set_write_timeout(Some(if cabe { RECOGER } else { Duration::from_millis(100) })).ok();
        toma.set_nodelay(true).ok();
        if !cabe {
            http::manda_un_no(&mut toma, &self.sitio, No::Ocupado).ok();
            return;
        }
        let suyo = self.clone();
        let va = thread::Builder::new().name("lup-un-movil".into()).spawn(move || {
            // Pase lo que pase con este, su sitio queda libre.
            let _sitio = Sitio { comun: suyo.clone(), de };
            suyo.atiende(toma, de).ok();
        });
        if va.is_err() {
            drop(Sitio { comun: self, de });
        }
    }

    fn atiende(self: &Arc<Self>, mut toma: TcpStream, de: IpAddr) -> io::Result<()> {
        let cabecera = http::escucha(&mut toma, Instant::now() + PRESENTARSE)?;
        match http::entiende(&cabecera, &self.sitio) {
            Ok(Pide::Archivo(ruta)) => match pagina::de(&ruta) {
                Some((tipo, datos)) => http::manda_archivo(&mut toma, &self.sitio, tipo, datos),
                None => http::manda_un_no(&mut toma, &self.sitio, No::NoEsta),
            },
            Ok(Pide::Canal(llave)) => {
                http::abre_canal(&mut toma, &llave)?;
                self.canal(toma, de)
            }
            Err(no) => http::manda_un_no(&mut toma, &self.sitio, no),
        }
    }

    /// Le dice que no y por qué, a la vista: quien no tiene la clave no podría leerlo de otra manera.
    fn no_entra(&self, toma: &mut TcpStream, no: &str, segundos: u64) -> io::Result<()> {
        ws::manda_letras(toma, &serde_json::json!({ "no": no, "segundos": segundos }).to_string())?;
        ws::dice_adios(toma)?;
        // Sin esperar un poco, Windows corta de golpe y el móvil no llega a leerlo.
        ws::escucha(toma, Duration::from_secs(1)).map(drop)
    }

    fn canal(self: &Arc<Self>, mut toma: TcpStream, de: IpAddr) -> io::Result<()> {
        let espera = self.mira().freno.espera(de, Instant::now());
        if let Some(espera) = espera {
            return self.no_entra(&mut toma, "espera", espera.as_secs() + 1);
        }
        let Llega::Letras(dicho) = ws::escucha(&toma, PRESENTARSE)? else { return Ok(()) };
        let Ok(saludo) = serde_json::from_slice::<Saludo>(&dicho) else {
            self.mira().freno.falla(de, Instant::now());
            return Ok(());
        };
        if saludo.version != VERSION {
            return self.no_entra(&mut toma, "version", 0);
        }
        let es_nuevo = saludo.movil.is_none();
        let no_vale = if es_nuevo { "codigo" } else { "quitado" };
        let secreto = self.mira().moviles.secreto(saludo.movil.as_deref(), Instant::now(), hoy());
        let Some((secreto, (vuelta, claves))) = secreto.and_then(|secreto| Some((secreto, saludo.responde(&secreto)?))) else {
            self.mira().freno.falla(de, Instant::now());
            return self.no_entra(&mut toma, no_vale, 0);
        };
        ws::manda_letras(&mut toma, &serde_json::to_string(&vuelta)?)?;
        let Claves { mut manda, mut recibe } = claves;
        let hola = match ws::escucha(&toma, PRESENTARSE)? {
            Llega::Datos(datos) => recibe.abre(&datos).and_then(|claro| Dice::lee(&claro)),
            _ => None,
        };
        // Hasta aquí no ha demostrado nada: que se abra es que tiene el secreto.
        let Some(Dice::Hola { nombre }) = hola else {
            self.mira().freno.falla(de, Instant::now());
            return self.no_entra(&mut toma, no_vale, 0);
        };
        let quien = {
            let mut dentro = self.mira();
            let quien = match &saludo.movil {
                Some(movil) => {
                    dentro.moviles.ha_entrado(movil, hoy());
                    Some((movil.clone(), None))
                }
                None => dentro.moviles.apunta(&secreto, &nombre_limpio(&nombre), Instant::now(), hoy()).map(|uno| {
                    let quien = Quien { movil: uno.id.clone(), clave: en_letras(&uno.clave) };
                    self.avisa.try_send(Aviso::Nuevo(uno.nombre)).ok();
                    (uno.id, Some(quien))
                }),
            };
            if quien.is_some() {
                dentro.freno.entra(de);
            }
            quien
        };
        let Some((movil, quien)) = quien else { return self.no_entra(&mut toma, "codigo", 0) };
        self.guarda();
        let hola = Cuenta::Hola { arranque: self.arranque.clone(), ordenador: self.ordenador.clone(), quien };
        self.manda(&mut toma, &mut manda, &hola)?;
        self.dentro(toma, &movil, manda, &mut recibe)
    }

    fn manda(&self, toma: &mut TcpStream, con: &mut Cerradura, que: &Cuenta) -> io::Result<()> {
        ws::manda_datos(toma, &con.cierra(&serde_json::to_vec(que)?))
    }

    fn dentro(self: &Arc<Self>, toma: TcpStream, movil: &str, manda: Cerradura, recibe: &mut Cerradura) -> io::Result<()> {
        let suya = toma.try_clone()?;
        let id = {
            let mut dentro = self.mira();
            // Mientras se presentaba han podido apagarlo o quitarle: entonces entra solo para que se lo digan.
            let adios = if self.apagado.load(Ordering::Relaxed) {
                Some(Porque::Apagado)
            } else if dentro.moviles.apuntados().iter().all(|uno| uno.id != movil) {
                Some(Porque::Quitado)
            } else {
                None
            };
            let mut suyas: Vec<u64> = dentro.conexiones.iter().filter(|(_, una)| una.movil == movil).map(|(id, _)| *id).collect();
            suyas.sort_unstable();
            for vieja in suyas.iter().rev().skip(DEL_MISMO_MOVIL - 1) {
                dentro.conexiones.get_mut(vieja).into_iter().for_each(|una| una.adios = Some(Porque::Repetido));
            }
            let id = dentro.siguiente;
            dentro.siguiente += 1;
            let una = Conexion { movil: movil.into(), mira: None, buzon: VecDeque::new(), adios, toma: toma.try_clone()? };
            dentro.conexiones.insert(id, una);
            id
        };
        self.timbre.notify_all();
        let suyo = self.clone();
        let cuenta = thread::Builder::new().name("lup-a-un-movil".into()).spawn(move || {
            suyo.va_contando(id, suya, manda).ok();
            suyo.sale(id);
        });
        self.avisa.try_send(Aviso::Cambian).ok();
        if cuenta.is_ok() {
            self.va_oyendo(id, movil, &toma, recibe).ok();
        }
        self.sale(id);
        Ok(())
    }

    /// Una de sus dos manos ha acabado: se corta, y así se entera la otra.
    fn sale(&self, id: u64) {
        let estaba = {
            let mut dentro = self.mira();
            let estaba = dentro.conexiones.remove(&id);
            if let Some(una) = &estaba {
                dentro.moviles.ha_entrado(&una.movil, hoy());
            }
            estaba
        };
        self.timbre.notify_all();
        if let Some(una) = estaba {
            una.toma.shutdown(Shutdown::Both).ok();
            self.avisa.try_send(Aviso::Cambian).ok();
        }
    }

    fn va_oyendo(&self, id: u64, movil: &str, toma: &TcpStream, recibe: &mut Cerradura) -> io::Result<()> {
        let (mut desde, mut van) = (Instant::now(), 0);
        loop {
            let Llega::Datos(datos) = ws::escucha(toma, CALLADO)? else { return Ok(()) };
            // Uno que no se abre es que falta alguno, sobra o lo ha tocado alguien: se acabó.
            let Some(dice) = recibe.abre(&datos).and_then(|claro| Dice::lee(&claro)) else { return Ok(()) };
            van += 1;
            if desde.elapsed() >= Duration::from_secs(1) {
                (desde, van) = (Instant::now(), 0);
            } else if van > POR_SEGUNDO {
                // Deja de leerle un rato: al otro lado se le llena la tubería y se para él solo.
                thread::sleep(Duration::from_secs(1).saturating_sub(desde.elapsed()));
            }
            self.hace(id, movil, dice);
        }
    }

    fn hace(&self, id: u64, movil: &str, dice: Dice) {
        match dice {
            Dice::Hola { .. } => {}
            Dice::Latido => {
                self.le_deja(id, Cuenta::Latido);
            }
            Dice::Mira { hilo, desde } => {
                let hilo = hilo.map(|hilo| hilo.parse::<u64>());
                let mut dentro = self.mira();
                let vez = dentro.siguiente;
                dentro.siguiente += 1;
                let Some(una) = dentro.conexiones.get_mut(&id) else { return };
                una.mira = match hilo {
                    Some(Ok(hilo)) => Some(Mira { hilo, desde, vez }),
                    Some(Err(_)) => {
                        una.buzon.push_back(Cuenta::NoEsta { hilo: String::new() });
                        None
                    }
                    None => None,
                };
                drop(dentro);
                self.timbre.notify_all();
                self.avisa.try_send(Aviso::Cambian).ok();
            }
            Dice::Detalle { hilo, pieza } => {
                if let Ok(hilo) = hilo.parse() {
                    self.avisa.try_send(Aviso::Detalle { conexion: id, hilo, pieza }).ok();
                }
            }
            Dice::Orden { sena, orden } => {
                let llega = self.mira().hechas.entry(movil.into()).or_default().llega(&sena);
                match llega {
                    Ok(()) => {
                        let va = self.avisa.try_send(Aviso::Orden { movil: movil.into(), sena: sena.clone(), orden });
                        if let Err(TrySendError::Full(_) | TrySendError::Closed(_)) = va {
                            let dicho = t!("Lup está ocupado. Prueba otra vez.").into();
                            self.acusa(movil, Acuse { sena, bien: false, dicho, hilo: None });
                        }
                    }
                    Err(Some(acuse)) => self.le_deja(id, Cuenta::Acuse(acuse)),
                    // Está en ello: el acuse le llegará cuando acabe.
                    Err(None) => {}
                }
            }
        }
    }

    fn le_deja(&self, id: u64, que: Cuenta) {
        if let Some(una) = self.mira().conexiones.get_mut(&id) {
            una.buzon.push_back(que);
        }
        self.timbre.notify_all();
    }

    fn acusa(&self, movil: &str, acuse: Acuse) {
        let mut dentro = self.mira();
        if let Some(hechas) = dentro.hechas.get_mut(movil) {
            hechas.acaba(&acuse);
        }
        for una in dentro.conexiones.values_mut().filter(|una| una.movil == movil) {
            una.buzon.push_back(Cuenta::Acuse(acuse.clone()));
        }
        drop(dentro);
        self.timbre.notify_all();
    }

    /// Le va contando lo que cambia, a su ritmo.
    fn va_contando(&self, id: u64, mut toma: TcpStream, mut con: Cerradura) -> io::Result<()> {
        let mut lista: Option<Arc<Lista>> = None;
        let mut chat: Option<(Mira, Option<Arc<Chat>>)> = None;
        loop {
            let (nueva, mira, hay, buzon, adios) = {
                let mut dentro = self.mira();
                loop {
                    let Some(una) = dentro.conexiones.get_mut(&id) else { return Ok(()) };
                    let (adios, mira) = (una.adios, una.mira);
                    let buzon = std::mem::take(&mut una.buzon);
                    let nueva = Some(dentro.lista.clone()).filter(|hay| lista.as_ref().is_none_or(|tiene| !Arc::ptr_eq(tiene, hay)));
                    let hay = mira.and_then(|mira| dentro.chats.get(&mira.hilo).cloned());
                    let tiene = chat.as_ref().filter(|(cual, _)| Some(*cual) == mira);
                    let otro = match (&hay, tiene) {
                        (Some(Hay::Chat(hay)), Some((_, Some(tiene)))) => !Arc::ptr_eq(hay, tiene),
                        (Some(Hay::NoEsta), Some((_, None))) | (None, _) => false,
                        _ => true,
                    };
                    if adios.is_some() || nueva.is_some() || otro || !buzon.is_empty() {
                        break (nueva, mira, hay.filter(|_| otro), buzon, adios);
                    }
                    dentro = self.timbre.wait(dentro).unwrap_or_else(std::sync::PoisonError::into_inner);
                }
            };
            if let Some(nueva) = nueva {
                self.manda(&mut toma, &mut con, &Cuenta::Lista(nueva.clone()))?;
                lista = Some(nueva);
            }
            if let (Some(mira), Some(hay)) = (mira, hay) {
                let hilo = mira.hilo.to_string();
                match hay {
                    Hay::Chat(hay) => {
                        let tiene = chat.take().filter(|(cual, _)| *cual == mira).and_then(|(_, tiene)| tiene);
                        if let Some(cambios) = Cambios::entre(&hilo, tiene.as_deref(), &hay) {
                            self.manda(&mut toma, &mut con, &Cuenta::Chat(cambios))?;
                        }
                        chat = Some((mira, Some(hay)));
                    }
                    Hay::NoEsta => {
                        self.manda(&mut toma, &mut con, &Cuenta::NoEsta { hilo })?;
                        chat = Some((mira, None));
                    }
                }
            }
            // Los acuses, detrás: cuando llega uno, lo que ha hecho esa orden ya se ve.
            for que in buzon {
                self.manda(&mut toma, &mut con, &que)?;
            }
            if let Some(porque) = adios {
                self.manda(&mut toma, &mut con, &Cuenta::Adios { porque })?;
                ws::dice_adios(&mut toma)?;
                thread::sleep(Duration::from_millis(150));
                return Ok(());
            }
        }
    }
}

struct Sitio {
    comun: Arc<Comun>,
    de: IpAddr,
}

impl Drop for Sitio {
    fn drop(&mut self) {
        let mut dentro = self.comun.mira();
        if let Some(suyas) = dentro.abiertas.get_mut(&self.de) {
            *suyas -= 1;
            if *suyas == 0 {
                dentro.abiertas.remove(&self.de);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use std::io::{Read as _, Write as _};

    use super::super::apreton::{Clave, de_letras, de_mentira::Movil};
    use super::super::habla::{Cabecera, Pieza};
    use super::super::moviles;
    use super::super::ws::de_mentira::{enmascarada, oye};
    use super::*;

    const AQUI: Casa = Casa { ip: Ipv4Addr::LOCALHOST, largo: 8 };

    fn enciende() -> (Servidor, Receiver<Aviso>) {
        enciende_en(moviles::pruebas::carpeta())
    }

    fn enciende_en(carpeta: std::path::PathBuf) -> (Servidor, Receiver<Aviso>) {
        // Cada prueba en su puerto: van varias a la vez.
        let mut moviles = Moviles::abre(carpeta, hoy());
        moviles.puerto = moviles.puerto.or(Some(0));
        Servidor::enciende(AQUI, "Casa".into(), moviles).unwrap()
    }

    fn del_codigo(codigo: &str) -> Clave {
        de_letras(codigo.split_once("/#").unwrap().1).unwrap()
    }

    fn toca(sitio: &str) -> TcpStream {
        let toma = TcpStream::connect(sitio).unwrap();
        toma.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
        toma
    }

    fn pide(sitio: &str, cabecera: &str) -> String {
        let mut toma = toca(sitio);
        toma.write_all(cabecera.as_bytes()).unwrap();
        let mut dice = Vec::new();
        toma.read_to_end(&mut dice).ok();
        String::from_utf8_lossy(&dice).into_owned()
    }

    fn canal(sitio: &str) -> TcpStream {
        let mut toma = toca(sitio);
        let pide = format!(
            "GET /canal HTTP/1.1\r\nHost: {sitio}\r\nOrigin: http://{sitio}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
        );
        toma.write_all(pide.as_bytes()).unwrap();
        let mut dice = Vec::new();
        while !dice.ends_with(b"\r\n\r\n") {
            let mut b = [0];
            toma.read_exact(&mut b).unwrap();
            dice.push(b[0]);
        }
        assert!(dice.starts_with(b"HTTP/1.1 101"), "{}", String::from_utf8_lossy(&dice));
        toma
    }

    /// Un móvil que ya está dentro.
    struct Dentro {
        toma: TcpStream,
        claves: Claves,
    }

    impl Dentro {
        fn dice(&mut self, que: &serde_json::Value) {
            let va = self.claves.manda.cierra(que.to_string().as_bytes());
            self.toma.write_all(&enmascarada(0x82, &va)).unwrap();
        }

        fn oye(&mut self) -> Option<serde_json::Value> {
            match oye(&mut self.toma) {
                Ok((2, datos)) => Some(serde_json::from_slice(&self.claves.recibe.abre(&datos).unwrap()).unwrap()),
                _ => None,
            }
        }

        /// Lo primero que llegue de esa clase.
        fn espera(&mut self, clase: &str) -> serde_json::Value {
            for _ in 0..50 {
                let va = self.oye().unwrap_or_else(|| panic!("se ha cortado esperando {clase}"));
                if va["que"] == clase {
                    return va;
                }
            }
            panic!("no llega {clase}")
        }

        fn ordena(&mut self, sena: &str, texto: &str) {
            let orden = serde_json::json!({"hace": "escribe", "hilo": "7", "texto": texto, "ya": false});
            self.dice(&serde_json::json!({"que": "orden", "sena": sena, "orden": orden}));
        }
    }

    /// Lo que contesta Lup a quien se presenta así.
    fn entra(sitio: &str, movil: &Movil) -> Result<(Dentro, serde_json::Value), String> {
        let mut toma = canal(sitio);
        toma.write_all(&enmascarada(0x81, movil.saluda().as_bytes())).unwrap();
        let (_, vuelta) = oye(&mut toma).map_err(|e| e.to_string())?;
        let vuelta = String::from_utf8(vuelta).unwrap();
        let no = |dicho: &str| serde_json::from_str::<serde_json::Value>(dicho).ok()?["no"].as_str().map(str::to_string);
        if let Some(no) = no(&vuelta) {
            return Err(no);
        }
        let mut dentro = Dentro { claves: movil.oye(&vuelta).unwrap(), toma };
        dentro.dice(&serde_json::json!({"que": "hola", "nombre": "iPhone"}));
        match oye(&mut dentro.toma) {
            Ok((2, datos)) => {
                let hola = serde_json::from_slice(&dentro.claves.recibe.abre(&datos).unwrap()).unwrap();
                Ok((dentro, hola))
            }
            Ok((1, datos)) => Err(no(std::str::from_utf8(&datos).unwrap()).unwrap()),
            otra => Err(format!("{otra:?}")),
        }
    }

    fn se_apunta(lup: &Servidor) -> (Dentro, Movil) {
        let (dentro, hola) = entra(lup.sitio(), &Movil::nuevo(del_codigo(&lup.saca_codigo()))).unwrap();
        let quien = &hola["quien"];
        let clave = de_letras(quien["clave"].as_str().unwrap()).unwrap();
        (dentro, Movil::apuntado(quien["movil"].as_str().unwrap(), clave))
    }

    fn un_aviso(avisos: &Receiver<Aviso>, vale: impl Fn(&Aviso) -> bool) -> Aviso {
        let hasta = Instant::now() + Duration::from_secs(5);
        while Instant::now() < hasta {
            match avisos.try_recv() {
                Ok(aviso) if vale(&aviso) => return aviso,
                Ok(_) => {}
                Err(_) => thread::sleep(Duration::from_millis(5)),
            }
        }
        panic!("no llega el aviso");
    }

    fn un_chat(textos: &[&str]) -> Chat {
        let pieza = |texto: &&str| Arc::new(Pieza::Aviso { texto: (*texto).into() });
        Chat { cabecera: Arc::new(Cabecera::default()), desde: 0, piezas: textos.iter().map(pieza).collect() }
    }

    #[test]
    fn el_codigo_mete_a_un_movil_y_a_nadie_mas() {
        let (lup, avisos) = enciende();
        let codigo = lup.saca_codigo();
        assert!(codigo.starts_with("http://127.0.0.1:"));
        let secreto = del_codigo(&codigo);
        let (_uno, hola) = entra(lup.sitio(), &Movil::nuevo(secreto)).unwrap();
        assert_eq!((hola["que"].as_str(), hola["ordenador"].as_str()), (Some("hola"), Some("Casa")));
        assert!(matches!(un_aviso(&avisos, |a| matches!(a, Aviso::Nuevo(_))), Aviso::Nuevo(nombre) if nombre == "iPhone"));
        assert_eq!(entra(lup.sitio(), &Movil::nuevo(secreto)).err().as_deref(), Some("codigo"));
        assert_eq!(lup.moviles().iter().filter(|uno| uno.dentro).count(), 1);
        assert!(lup.codigo_vivo().is_none());
    }

    #[test]
    fn sin_el_secreto_no_se_entra_y_a_la_quinta_se_espera() {
        let (lup, _avisos) = enciende();
        lup.saca_codigo();
        for _ in 0..5 {
            assert_eq!(entra(lup.sitio(), &Movil::nuevo(azar())).err().as_deref(), Some("codigo"));
        }
        let bueno = Movil::nuevo(del_codigo(&lup.saca_codigo()));
        assert_eq!(entra(lup.sitio(), &bueno).err().as_deref(), Some("espera"));
        assert!(lup.moviles().is_empty());
    }

    #[test]
    fn uno_apuntado_vuelve_y_uno_quitado_no() {
        let (lup, _avisos) = enciende();
        let (mut dentro, movil) = se_apunta(&lup);
        let (mut otra_vez, hola) = entra(lup.sitio(), &movil).unwrap();
        assert!(hola.get("quien").is_none(), "la clave solo viaja una vez");
        lup.quita(&lup.moviles()[0].id);
        assert_eq!(dentro.espera("adios")["porque"], "quitado");
        assert_eq!(otra_vez.espera("adios")["porque"], "quitado");
        assert_eq!(entra(lup.sitio(), &movil).err().as_deref(), Some("quitado"));
    }

    #[test]
    fn al_apagarlo_se_despide_y_no_queda_nadie_escuchando() {
        let carpeta = moviles::pruebas::carpeta();
        let (lup, _avisos) = enciende_en(carpeta.clone());
        let (mut dentro, movil) = se_apunta(&lup);
        let sitio = lup.sitio().to_string();
        drop(lup);
        assert_eq!(dentro.espera("adios")["porque"], "apagado");
        assert!(TcpStream::connect_timeout(&sitio.parse().unwrap(), Duration::from_millis(500)).is_err());

        // Al encenderlo otra vez está en el mismo sitio y se acuerda del móvil, aunque siga colgado de antes.
        let (lup, _avisos) = enciende_en(carpeta);
        assert_eq!(lup.sitio(), sitio);
        assert!(entra(lup.sitio(), &movil).is_ok());
    }

    #[test]
    fn un_mensaje_repetido_o_tocado_corta_la_conexion() {
        let (lup, avisos) = enciende();
        let (mut dentro, _) = se_apunta(&lup);
        let orden = serde_json::json!({"hace": "para", "hilo": "7"});
        let va = dentro.claves.manda.cierra(serde_json::json!({"que": "orden", "sena": "a", "orden": orden}).to_string().as_bytes());
        dentro.toma.write_all(&enmascarada(0x82, &va)).unwrap();
        assert!(matches!(un_aviso(&avisos, |a| matches!(a, Aviso::Orden { .. })), Aviso::Orden { sena, .. } if sena == "a"));
        dentro.toma.write_all(&enmascarada(0x82, &va)).unwrap();
        while dentro.oye().is_some() {}
        thread::sleep(Duration::from_millis(100));
        while let Ok(aviso) = avisos.try_recv() {
            assert!(!matches!(aviso, Aviso::Orden { .. }), "se ha hecho dos veces");
        }
        assert!(lup.moviles().iter().all(|uno| !uno.dentro));
    }

    #[test]
    fn una_orden_que_se_manda_dos_veces_se_hace_una() {
        let (lup, avisos) = enciende();
        let (mut dentro, movil) = se_apunta(&lup);
        dentro.ordena("a", "hola");
        let Aviso::Orden { movil: quien, sena, .. } = un_aviso(&avisos, |a| matches!(a, Aviso::Orden { .. })) else { panic!() };
        // Se corta antes de que le llegue el acuse, y al volver la manda otra vez.
        drop(dentro);
        let (mut dentro, _) = entra(lup.sitio(), &movil).unwrap();
        dentro.ordena("a", "hola");
        thread::sleep(Duration::from_millis(100));
        lup.acusa(&quien, Acuse { sena, bien: true, dicho: String::new(), hilo: None });
        assert_eq!(dentro.espera("acuse")["sena"], "a");
        dentro.ordena("a", "hola");
        assert_eq!(dentro.espera("acuse")["bien"], true);
        while let Ok(aviso) = avisos.try_recv() {
            assert!(!matches!(aviso, Aviso::Orden { .. }), "se ha hecho dos veces");
        }
    }

    #[test]
    fn le_llega_el_chat_y_luego_solo_lo_que_cambia() {
        let (lup, avisos) = enciende();
        let (mut dentro, _) = se_apunta(&lup);
        dentro.dice(&serde_json::json!({"que": "mira", "hilo": "7"}));
        un_aviso(&avisos, |_| lup.que_miran().contains_key(&7));
        lup.publica_un_chat(7, Some(un_chat(&["uno", "dos"])));
        let va = dentro.espera("chat");
        assert_eq!((va["entero"].as_bool(), va["piezas"].as_array().unwrap().len()), (Some(true), 2));
        lup.publica_un_chat(7, Some(un_chat(&["uno", "dos", "tres"])));
        let va = dentro.espera("chat");
        assert_eq!((va["entero"].as_bool(), va["piezas"][0]["n"].as_u64()), (Some(false), Some(2)));
        assert_eq!(va["piezas"].as_array().unwrap().len(), 1);
        // Si lo vuelve a pedir es que no se fía de lo que tiene.
        dentro.dice(&serde_json::json!({"que": "mira", "hilo": "7", "desde": 0}));
        assert_eq!(dentro.espera("chat")["entero"], true);
        lup.publica_un_chat(7, None);
        assert_eq!(dentro.espera("no_esta")["hilo"], "7");
    }

    #[test]
    fn uno_que_no_recoge_no_frena_a_los_demas_ni_a_la_ventana() {
        let (lup, avisos) = enciende();
        let (mut parado, _) = se_apunta(&lup);
        let (mut otro, _) = se_apunta(&lup);
        for movil in [&mut parado, &mut otro] {
            movil.dice(&serde_json::json!({"que": "mira", "hilo": "7"}));
        }
        un_aviso(&avisos, |_| lup.dentro_miran() == 2);
        let largo = "a".repeat(200_000);
        let (empieza, mut peor) = (Instant::now(), Duration::ZERO);
        for i in 0..200 {
            let texto = format!("{i} {largo}");
            let ahora = Instant::now();
            lup.publica_un_chat(7, Some(un_chat(&[&texto])));
            peor = peor.max(ahora.elapsed());
        }
        lup.publica_un_chat(7, Some(un_chat(&["fin"])));
        assert!(peor < Duration::from_millis(100), "la ventana ha esperado {peor:?}");
        while otro.espera("chat")["piezas"][0]["pieza"]["texto"] != "fin" {}
        assert!(empieza.elapsed() < Duration::from_secs(8));
        drop(parado);
    }

    impl Servidor {
        fn dentro_miran(&self) -> usize {
            self.comun.mira().conexiones.values().filter(|una| una.mira.is_some()).count()
        }
    }

    #[test]
    fn quien_se_queda_callado_o_llena_la_puerta_no_cierra_el_paso() {
        let (lup, _avisos) = enciende();
        // Más de las que se dejan a uno solo: a las que sobran se les dice que no en el acto.
        let calladas: Vec<_> = (0..DE_UNO).map(|_| toca(lup.sitio())).collect();
        // Con el ordenador muy ocupado tarda un poco en contarlas.
        let dice_que_no = |_: &u32| {
            thread::sleep(Duration::from_millis(50));
            pide(lup.sitio(), "").starts_with("HTTP/1.1 503")
        };
        assert!((0..40).find(dice_que_no).is_some());
        drop(calladas);
        // Y a la que no dice nada, se le corta.
        let mut callada = toca(lup.sitio());
        let empieza = Instant::now();
        assert_eq!(callada.read(&mut [0; 1]).unwrap_or(0), 0);
        assert!(empieza.elapsed() < PRESENTARSE + Duration::from_secs(2));
        assert!(pide(lup.sitio(), &format!("GET /lup.js HTTP/1.1\r\nHost: {}\r\n\r\n", lup.sitio())).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn lo_que_no_es_la_pagina_no_se_sirve() {
        let (lup, _avisos) = enciende();
        let con = |ruta: &str, host: &str| pide(lup.sitio(), &format!("GET {ruta} HTTP/1.1\r\nHost: {host}\r\n\r\n"));
        assert!(con("/lup.css", lup.sitio()).starts_with("HTTP/1.1 200"));
        assert!(con("/../Cargo.toml", lup.sitio()).starts_with("HTTP/1.1 404"));
        assert!(con("/", "malo.com").starts_with("HTTP/1.1 403"));
        let de_fuera = format!(
            "GET /canal HTTP/1.1\r\nHost: {}\r\nOrigin: https://malo.com\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
            lup.sitio()
        );
        assert!(pide(lup.sitio(), &de_fuera).starts_with("HTTP/1.1 403"));
    }

    #[test]
    fn el_que_manda_sin_parar_va_a_paso_de_persona() {
        let (lup, _avisos) = enciende();
        let (mut dentro, _) = se_apunta(&lup);
        let empieza = Instant::now();
        for _ in 0..POR_SEGUNDO * 2 + 5 {
            dentro.dice(&serde_json::json!({"que": "latido"}));
        }
        for _ in 0..POR_SEGUNDO * 2 + 5 {
            dentro.espera("latido");
        }
        assert!(empieza.elapsed() >= Duration::from_millis(1_500), "{:?}", empieza.elapsed());
    }
}
