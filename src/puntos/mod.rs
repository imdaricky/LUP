// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo estaba la carpeta antes de cada mensaje, para poder volver ahí con cualquier IA, también sin git.
//!
//! De cada turno se guardan dos fotos: la de antes de escribirle y la de cuando acaba. Con las dos se sabe qué cambió
//! mientras trabajaba, también con una orden de consola, y qué ha cambiado después la persona u otro chat.
//!
//! De cada carpeta se ocupa un hilo aparte, que hace las cosas en orden: así no hay dos fotos a la vez ni nadie espera.

mod almacen;
mod foto;
mod quien;

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, SystemTime};

use gpui_kit::{App, AppContext as _, BorrowAppContext as _, Global};
use serde::{Deserialize, Serialize};

pub use almacen::{Almacen, huella};
pub use foto::es_secreto;
pub use quien::{Cambiado, Mano};

use crate::guardado::{Lectura, escribe_json, lee_json};
use crate::idioma::{di, t};
use crate::piezas::ahora;
use foto::{Hojas, Sabido};

/// Los mensajes de cada chat a los que se puede volver con sus archivos.
pub const TURNOS: usize = 20;
/// Lo que nadie ha tocado en este tiempo ya no va a hacer falta.
const UN_MES: u64 = 30 * 86_400;
/// Lo que puede ocupar lo de una carpeta. Si se pasa, se va lo más viejo.
const OCUPA: u64 = 1 << 30;
/// Cada cuánto se quita lo que sobra.
const LIMPIA: Duration = Duration::from_secs(86_400);

/// Un turno: desde que se le escribe hasta que acaba.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Punto {
    id: u64,
    hilo: u64,
    /// El número del mensaje que lo empezó, en cuanto la IA lo dice.
    mensaje: Option<String>,
    cuando: u64,
    /// Cuándo acabó, contado como su `id`.
    acabo: Option<u64>,
    antes: Option<String>,
    despues: Option<String>,
    /// Por qué no hay foto de antes.
    porque: Option<String>,
    /// De estos no se sabe cómo estaban.
    dudas: Vec<String>,
    /// Los que dice la IA que ha cambiado, con «/» y desde la carpeta.
    tocados: Vec<String>,
}

/// Lo que se sabe de un mensaje al querer volver a él.
#[derive(Debug, Clone, PartialEq)]
pub struct Mirado {
    pub almacen: Almacen,
    pub raiz: PathBuf,
    pub cambiados: Vec<Cambiado>,
    /// Han cambiado, pero no se guardó cómo estaban: ocupan demasiado, o alguien los tocó en ese momento.
    pub sin_guardar: Vec<String>,
    /// Había otro chat trabajando en la carpeta: lo que no conste de quién es puede ser suyo.
    pub acompanada: bool,
}

enum Pide {
    /// Hace una foto sin guardarla en ningún turno, para que la siguiente sea corta.
    Prepara,
    Empieza { id: u64, hilo: u64, desde: SystemTime },
    Numera { hilo: u64, mensaje: String },
    Acaba { hilo: u64, tocados: Vec<String> },
    Mira { hilo: u64, mensaje: String, contesta: smol::channel::Sender<Result<Mirado, String>> },
    Cambia { id: u64, hilo: u64, hace: Box<dyn FnOnce() -> Vec<PathBuf> + Send> },
}

#[derive(Default)]
pub struct Puntos {
    datos: PathBuf,
    carpetas: HashMap<PathBuf, Sender<Pide>>,
    siguiente: u64,
}

impl Global for Puntos {}

/// Un encargo de «/away» apunta lo suyo con otro número, para no mezclarlo con lo de cada turno del mismo chat.
pub fn del_encargo(hilo: u64) -> u64 {
    u64::MAX - hilo
}

impl Puntos {
    pub fn abre(datos: &Path) -> Self {
        let aqui = datos.to_path_buf();
        std::thread::Builder::new().name("puntos-viejos".into()).spawn(move || quita_los_viejos(&aqui)).ok();
        Self { datos: datos.into(), ..Self::default() }
    }

    /// En las pruebas de una pieza suelta no hay dónde guardar.
    fn hay(cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|este| !este.datos.as_os_str().is_empty())
    }

    /// Dos seguidos no pueden llamarse igual, y el siguiente tiene que ir detrás.
    fn otro_numero(desde: SystemTime, cx: &mut App) -> u64 {
        cx.update_global::<Self, _>(|este, _| {
            este.siguiente = foto::en_nanos(desde).max(este.siguiente + 1);
            este.siguiente
        })
    }

    fn pide(raiz: &Path, pide: Pide, cx: &mut App) {
        if !Self::hay(cx) {
            return;
        }
        cx.update_global::<Self, _>(|este, _| {
            let datos = este.datos.clone();
            let abre = |raiz: &Path| {
                let (manda, llega) = channel();
                let taller = raiz.to_path_buf();
                std::thread::Builder::new().name("puntos".into()).spawn(move || Libreta::abre(&datos, &taller).atiende(&llega)).ok();
                manda
            };
            let suya = este.carpetas.entry(raiz.to_path_buf()).or_insert_with(|| abre(raiz));
            suya.send(pide).ok();
        });
    }

    /// Se va a escribir en un chat de esa carpeta.
    pub fn prepara(raiz: &Path, cx: &mut App) {
        let ya = cx.try_global::<Self>().is_none_or(|este| este.carpetas.contains_key(raiz));
        if !ya {
            Self::pide(raiz, Pide::Prepara, cx);
        }
    }

    /// Se le acaba de escribir. El mensaje sale sin esperar a la foto.
    pub fn empieza(hilo: u64, raiz: &Path, cx: &mut App) {
        if Self::hay(cx) {
            let desde = SystemTime::now();
            let id = Self::otro_numero(desde, cx);
            Self::pide(raiz, Pide::Empieza { id, hilo, desde }, cx);
        }
    }

    /// La IA ha dicho cómo llama al mensaje.
    pub fn numera(hilo: u64, raiz: &Path, mensaje: &str, cx: &mut App) {
        Self::pide(raiz, Pide::Numera { hilo, mensaje: mensaje.into() }, cx);
    }

    /// Ha acabado. `tocados`: los que dice ella que ha cambiado, con la ruta entera.
    pub fn acaba(hilo: u64, raiz: &Path, tocados: &[String], cx: &mut App) {
        let tocados = tocados.iter().filter_map(|ruta| desde_la_carpeta(raiz, ruta)).collect();
        Self::pide(raiz, Pide::Acaba { hilo, tocados }, cx);
    }

    /// Qué ha cambiado desde antes de ese mensaje. Contesta un error que se puede enseñar si no se sabe.
    pub fn mira(hilo: u64, raiz: &Path, mensaje: &str, cx: &mut App) -> smol::channel::Receiver<Result<Mirado, String>> {
        let (contesta, espera) = smol::channel::bounded(1);
        Self::pide(raiz, Pide::Mira { hilo, mensaje: mensaje.into(), contesta }, cx);
        espera
    }

    /// Cambia archivos por cuenta de un chat, como al volver atrás. Cuenta como otro turno suyo: si no, al volver otra vez
    /// parecería que los ha cambiado otra mano. `hace` dice también cuáles ha cambiado. Contesta en cuanto están.
    pub fn cambia<T: Send + 'static>(
        hilo: u64,
        raiz: &Path,
        hace: impl FnOnce() -> (T, Vec<PathBuf>) + Send + 'static,
        cx: &mut App,
    ) -> smol::channel::Receiver<T> {
        let (contesta, espera) = smol::channel::bounded(1);
        let hace = move || {
            let (dicho, cambiados) = hace();
            contesta.send_blocking(dicho).ok();
            cambiados
        };
        if Self::hay(cx) {
            let id = Self::otro_numero(SystemTime::now(), cx);
            Self::pide(raiz, Pide::Cambia { id, hilo, hace: Box::new(hace) }, cx);
        } else {
            cx.background_spawn(async move { drop(hace()) }).detach();
        }
        espera
    }
}

/// «C:/obra/src/a.rs» → «src/a.rs». Nada, si está en otro sitio.
fn desde_la_carpeta(raiz: &Path, ruta: &str) -> Option<String> {
    let llana = |ruta: &str| ruta.replace('\\', "/");
    let (raiz, ruta) = (llana(&raiz.to_string_lossy()), llana(ruta));
    let raiz = raiz.trim_end_matches('/');
    let delante = ruta.get(..raiz.len()).is_some_and(|delante| delante.to_lowercase() == raiz.to_lowercase());
    let dentro = ruta.get(raiz.len()..)?.strip_prefix('/').filter(|dentro| delante && !dentro.is_empty())?;
    Some(dentro.to_string())
}

/// Las carpetas en las que hace más de un mes que no se trabaja.
fn quita_los_viejos(datos: &Path) {
    for una in fs::read_dir(almacen::todos(datos)).into_iter().flatten().flatten() {
        let lista = una.path().join(LISTA);
        let cuando = fs::metadata(&lista).and_then(|datos| datos.modified()).map_or(0, foto::en_nanos) / 1_000_000_000;
        if lista.is_file() && ahora().saturating_sub(cuando) > UN_MES {
            fs::remove_dir_all(una.path()).ok();
        }
    }
}

const LISTA: &str = "lista.json";
const SABIDO: &str = "sabido";
const LIMPIO: &str = "limpio";
pub const NO_SE_GUARDO: &str = "Lup no guardó cómo estaban en ese mensaje: lo hace con los 20 últimos de cada chat.";

/// Lo de una carpeta, en manos de su hilo.
struct Libreta {
    almacen: Almacen,
    raiz: PathBuf,
    sabido: Sabido,
    puntos: Vec<Punto>,
}

impl Libreta {
    fn abre(datos: &Path, raiz: &Path) -> Self {
        let almacen = Almacen::de(datos, raiz);
        let puntos = match lee_json(&almacen.sitio().join(LISTA)) {
            Lectura::Bien(puntos) => puntos,
            _ => vec![],
        };
        Self { sabido: Sabido::abre(&almacen.sitio().join(SABIDO)), puntos, almacen, raiz: raiz.into() }
    }

    fn atiende(mut self, llega: &Receiver<Pide>) {
        let mut cola = VecDeque::new();
        loop {
            let pide = match cola.pop_front() {
                Some(pide) => pide,
                None => match llega.try_recv() {
                    Ok(pide) => pide,
                    Err(TryRecvError::Disconnected) => return,
                    Err(TryRecvError::Empty) => {
                        // Solo se hace limpieza cuando nadie está esperando.
                        self.limpia_si_toca();
                        let Ok(pide) = llega.recv() else { return };
                        pide
                    }
                },
            };
            // Un número que ya ha llegado vale para el turno de ahora, aunque se dijera mientras se hacía la foto.
            cola.extend(llega.try_iter());
            self.hace(pide);
        }
    }

    fn hace(&mut self, pide: Pide) {
        match pide {
            Pide::Prepara => drop(self.retrata(None)),
            Pide::Empieza { id, hilo, desde } => {
                let mut punto = Punto { id, hilo, cuando: ahora(), ..Punto::default() };
                match self.retrata(Some(desde)) {
                    Ok((antes, dudas)) => (punto.antes, punto.dudas) = (Some(antes), dudas),
                    Err(error) => punto.porque = Some(error.to_string()),
                }
                self.puntos.push(punto);
                self.solo_los_ultimos(hilo);
                self.apunta();
            }
            Pide::Numera { hilo, mensaje } => {
                if let Some(punto) = self.el_ultimo(hilo).filter(|punto| punto.mensaje.is_none()) {
                    punto.mensaje = Some(mensaje);
                    self.apunta();
                }
            }
            Pide::Acaba { hilo, tocados } => {
                let despues = self.retrata(None).ok().map(|(foto, _)| foto);
                if let Some(punto) = self.el_ultimo(hilo).filter(|punto| punto.despues.is_none()) {
                    (punto.despues, punto.tocados) = (despues, tocados);
                    punto.acabo = Some(foto::en_nanos(SystemTime::now()));
                    self.apunta();
                }
            }
            Pide::Mira { hilo, mensaje, contesta } => {
                contesta.send_blocking(self.mira(hilo, &mensaje)).ok();
            }
            Pide::Cambia { id, hilo, hace } => {
                let antes = self.retrata(None).ok().map(|(foto, _)| foto);
                let tocados = hace().iter().filter_map(|ruta| desde_la_carpeta(&self.raiz, &ruta.to_string_lossy())).collect();
                let despues = self.retrata(None).ok().map(|(foto, _)| foto);
                let acabo = Some(foto::en_nanos(SystemTime::now()));
                self.puntos.push(Punto { id, hilo, cuando: ahora(), acabo, antes, despues, tocados, ..Punto::default() });
                self.solo_los_ultimos(hilo);
                self.apunta();
            }
        }
    }

    fn el_ultimo(&mut self, hilo: u64) -> Option<&mut Punto> {
        self.puntos.iter_mut().rev().find(|punto| punto.hilo == hilo)
    }

    fn retrata(&mut self, desde: Option<SystemTime>) -> anyhow::Result<(String, Vec<String>)> {
        let foto = foto::haz(&self.almacen, &self.raiz, &mut self.sabido, desde)?;
        let guardada = foto::guarda(&self.almacen, &foto.hojas)?;
        self.sabido.guarda(&self.almacen.sitio().join(SABIDO)).ok();
        Ok((guardada, foto.dudas))
    }

    fn apunta(&self) {
        escribe_json(&self.almacen.sitio().join(LISTA), &self.puntos).ok();
    }

    fn solo_los_ultimos(&mut self, hilo: u64) {
        let suyos = self.puntos.iter().filter(|punto| punto.hilo == hilo).count();
        let mut sobran = suyos.saturating_sub(TURNOS);
        let viejo = ahora().saturating_sub(UN_MES);
        self.puntos.retain(|punto| {
            let sobra = punto.hilo == hilo && sobran > 0;
            sobran -= usize::from(sobra);
            !sobra && punto.cuando >= viejo
        });
    }

    fn mira(&mut self, hilo: u64, mensaje: &str) -> Result<Mirado, String> {
        let suyos: Vec<Punto> = self.puntos.iter().filter(|punto| punto.hilo == hilo).cloned().collect();
        let donde = suyos.iter().position(|punto| punto.mensaje.as_deref() == Some(mensaje)).ok_or(di(NO_SE_GUARDO))?;
        let suyos = &suyos[donde..];
        let no_estan = |_| t!("Ya no está guardado cómo estaban.").to_string();
        let Some(antes) = &suyos[0].antes else {
            return Err(suyos[0].porque.clone().unwrap_or_else(|| di(NO_SE_GUARDO).into()));
        };
        let antes = foto::saca(&self.almacen, antes).map_err(no_estan)?;
        let (ahora, _) = self.retrata(None).map_err(|error| error.to_string())?;
        let ahora = foto::saca(&self.almacen, &ahora).map_err(no_estan)?;
        let saca = |foto: &Option<String>| foto.as_ref().and_then(|foto| foto::saca(&self.almacen, foto).ok());
        let turnos: Vec<quien::Turno> = suyos
            .iter()
            .map(|punto| quien::Turno { antes: saca(&punto.antes), despues: saca(&punto.despues), tocados: &punto.tocados })
            .collect();
        // Lo de un encargo y lo de los turnos de su chat son la misma mano.
        let es_otro = |punto: &Punto| punto.hilo != hilo && punto.hilo != del_encargo(hilo);
        let a_la_vez = |punto: &&Punto| es_otro(punto) && punto.acabo.is_none_or(|acabo| acabo > suyos[0].id);
        let otros: Vec<&Punto> = self.puntos.iter().filter(a_la_vez).collect();
        let ajenos: Vec<String> = otros.iter().flat_map(|punto| punto.tocados.iter().cloned()).collect();
        let (cambiados, mut sin_guardar) = quien::que_ha_cambiado(&antes, &ahora, &turnos, &ajenos);
        sin_guardar.extend(suyos[0].dudas.iter().cloned());
        // Dice que los ha tocado y no salen en ninguna foto: son de los que git no mira, y no se sabe cómo estaban.
        let salen: HashSet<String> = antes.keys().chain(ahora.keys()).map(|ruta| ruta.to_lowercase()).collect();
        let sus_tocados = suyos.iter().flat_map(|punto| &punto.tocados);
        sin_guardar.extend(sus_tocados.filter(|ruta| !salen.contains(&ruta.to_lowercase()) && self.raiz.join(ruta).is_file()).cloned());
        sin_guardar.sort();
        sin_guardar.dedup();
        let acompanada = !otros.is_empty();
        Ok(Mirado { almacen: self.almacen.clone(), raiz: self.raiz.clone(), cambiados, sin_guardar, acompanada })
    }

    // -----------------------------------------------------------------------------------------
    // Limpieza

    fn limpia_si_toca(&mut self) {
        let sello = self.almacen.sitio().join(LIMPIO);
        let hace = fs::metadata(&sello).and_then(|datos| datos.modified()).ok().and_then(|cuando| cuando.elapsed().ok());
        if self.almacen.sitio().is_dir() && hace.is_none_or(|hace| hace > LIMPIA) {
            fs::write(&sello, b"").ok();
            self.limpia(OCUPA);
        }
    }

    fn limpia(&mut self, tope: u64) {
        loop {
            let hacen_falta = self.hacen_falta();
            let ocupa = self.almacen.limpia(&hacen_falta);
            self.sabido.solo(&hacen_falta);
            self.sabido.guarda(&self.almacen.sitio().join(SABIDO)).ok();
            if ocupa <= tope || self.puntos.is_empty() {
                return;
            }
            self.puntos.sort_by_key(|punto| punto.id);
            self.puntos.drain(..self.puntos.len().div_ceil(2));
            self.apunta();
        }
    }

    fn hacen_falta(&self) -> HashSet<String> {
        let fotos = self.puntos.iter().flat_map(|punto| [&punto.antes, &punto.despues]).flatten();
        let fotos: HashSet<String> = fotos.cloned().collect();
        let mut todas: HashSet<String> = fotos.clone();
        for una in &fotos {
            let hojas: Hojas = foto::saca(&self.almacen, una).unwrap_or_default();
            todas.extend(hojas.into_values().filter(|huella| foto::se_guardo(huella)));
        }
        todas
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::{Carpeta, pon};

    /// Lo que haría el hilo, sin hilo.
    fn turno(libreta: &mut Libreta, mensaje: &str, tocados: &[&str], haz: impl FnOnce()) {
        let id = libreta.puntos.last().map_or(1, |punto| punto.id + 1);
        libreta.hace(Pide::Empieza { id, hilo: 7, desde: SystemTime::now() });
        libreta.hace(Pide::Numera { hilo: 7, mensaje: mensaje.into() });
        haz();
        libreta.hace(Pide::Acaba { hilo: 7, tocados: tocados.iter().map(|uno| uno.to_string()).collect() });
    }

    fn dichos(mirado: &Mirado) -> Vec<(&str, Mano)> {
        mirado.cambiados.iter().map(|uno| (uno.ruta.as_str(), uno.mano)).collect()
    }

    #[test]
    fn lo_que_cambia_un_encargo_es_suyo_aunque_lo_apunte_tambien_su_chat() {
        let (datos, obra) = (Carpeta::nueva("puntos-encargo-datos"), Carpeta::nueva("puntos-encargo"));
        pon(&obra, "carta.md", "helado");
        let mut libreta = Libreta::abre(&datos, &obra);
        let encargo = del_encargo(7);
        libreta.hace(Pide::Empieza { id: 1, hilo: encargo, desde: SystemTime::now() });
        libreta.hace(Pide::Numera { hilo: encargo, mensaje: "me-voy".into() });
        turno(&mut libreta, "m1", &["carta.md"], || pon(&obra, "carta.md", "calabaza"));
        libreta.hace(Pide::Acaba { hilo: encargo, tocados: vec!["carta.md".into()] });
        for (hilo, mensaje) in [(encargo, "me-voy"), (7, "m1")] {
            let mirado = libreta.mira(hilo, mensaje).unwrap();
            assert_eq!((dichos(&mirado), mirado.acompanada), (vec![("carta.md", Mano::Suya)], false));
        }
    }

    #[test]
    fn se_sabe_que_ha_cambiado_y_quien_sin_git() {
        let (datos, obra) = (Carpeta::nueva("puntos-datos"), Carpeta::nueva("puntos"));
        for ruta in ["a.txt", "b.txt", "c.txt", "d.txt"] {
            pon(&obra, ruta, "antes");
        }
        let mut libreta = Libreta::abre(&datos, &obra);
        turno(&mut libreta, "m1", &["a.txt", "nuevo/e.txt", "d.txt"], || {
            pon(&obra, "a.txt", "de ella");
            pon(&obra, "nuevo/e.txt", "de ella");
            pon(&obra, "d.txt", "de ella");
            // Con una orden de consola: no lo cuenta.
            pon(&obra, "b.txt", "con una orden");
        });
        // La persona, entre un turno y otro.
        pon(&obra, "c.txt", "a mano");
        pon(&obra, "d.txt", "de ella y a mano");
        turno(&mut libreta, "m2", &[], || {});
        let mirado = libreta.mira(7, "m1").unwrap();
        let de = [("a.txt", Mano::Suya), ("nuevo/e.txt", Mano::Suya), ("b.txt", Mano::Mientras), ("c.txt", Mano::Otra), ("d.txt", Mano::Despues)];
        assert_eq!(dichos(&mirado), de);
        let antes = |ix: usize| mirado.cambiados[ix].antes.as_ref().map(|huella| mirado.almacen.saca(huella).unwrap());
        assert_eq!((antes(0), antes(1)), (Some(b"antes".to_vec()), None));
        // Desde el segundo mensaje no ha cambiado nada, y de otro chat no se sabe.
        assert_eq!(dichos(&libreta.mira(7, "m2").unwrap()), []);
        assert_eq!((libreta.mira(8, "m1"), libreta.mira(7, "m9")), (Err(NO_SE_GUARDO.into()), Err(NO_SE_GUARDO.into())));
        // Al abrir Lup otra vez sigue ahí.
        assert_eq!(dichos(&Libreta::abre(&datos, &obra).mira(7, "m1").unwrap()), de);
    }

    #[test]
    fn lo_que_cambia_lup_al_volver_no_parece_de_otra_mano() {
        let (datos, obra) = (Carpeta::nueva("puntos-cambia-datos"), Carpeta::nueva("puntos-cambia"));
        pon(&obra, "a.txt", "uno");
        pon(&obra, ".gitignore", "*.log");
        let mut libreta = Libreta::abre(&datos, &obra);
        turno(&mut libreta, "m1", &["a.txt"], || pon(&obra, "a.txt", "dos"));
        turno(&mut libreta, "m2", &["a.txt", "b.log"], || {
            pon(&obra, "a.txt", "tres");
            pon(&obra, "b.log", "git no lo mira");
        });
        // Vuelve a m2, y sigue por otro lado.
        let carta = obra.join("a.txt");
        let hace = Box::new(move || {
            fs::write(&carta, "dos").unwrap();
            vec![carta]
        });
        libreta.hace(Pide::Cambia { id: libreta.puntos.last().unwrap().id + 1, hilo: 7, hace });
        assert_eq!((libreta.mira(7, "m2").unwrap().cambiados, dichos(&libreta.mira(7, "m1").unwrap())), (vec![], vec![("a.txt", Mano::Suya)]));
        turno(&mut libreta, "m3", &["a.txt"], || pon(&obra, "a.txt", "cuatro"));
        let mirado = libreta.mira(7, "m1").unwrap();
        assert_eq!((dichos(&mirado), &mirado.sin_guardar[..], mirado.acompanada), (vec![("a.txt", Mano::Suya)], &["b.log".to_string()][..], false));
        // Otro chat, mientras, en la misma carpeta.
        libreta.hace(Pide::Empieza { id: u64::MAX - 1, hilo: 8, desde: SystemTime::now() });
        pon(&obra, "a.txt", "el otro");
        libreta.hace(Pide::Acaba { hilo: 8, tocados: vec!["a.txt".into()] });
        let mirado = libreta.mira(7, "m1").unwrap();
        assert_eq!((dichos(&mirado), mirado.acompanada), (vec![("a.txt", Mano::Despues)], true));
    }

    #[test]
    fn se_guardan_los_ultimos_y_lo_demas_se_limpia() {
        let (datos, obra) = (Carpeta::nueva("puntos-muchos-datos"), Carpeta::nueva("puntos-muchos"));
        let mut libreta = Libreta::abre(&datos, &obra);
        for n in 0..TURNOS + 3 {
            turno(&mut libreta, &format!("m{n}"), &["a.txt"], || pon(&obra, "a.txt", &format!("vez {n}")));
        }
        assert_eq!(libreta.puntos.len(), TURNOS);
        assert!(libreta.mira(7, "m2").is_err() && libreta.mira(7, "m3").is_ok());
        let cuantas = |libreta: &Libreta| libreta.hacen_falta().iter().filter(|una| libreta.almacen.esta(una)).count();
        let hacen_falta = libreta.hacen_falta().len();
        libreta.limpia(u64::MAX);
        assert_eq!(cuantas(&libreta), hacen_falta, "no se quita nada que haga falta");
        assert_eq!(libreta.mira(7, "m3").unwrap().cambiados.len(), 1);
        // Si no cabe, se va lo más viejo; y lo que se vuelva a mirar se vuelve a leer.
        libreta.limpia(0);
        assert!(libreta.puntos.is_empty());
        turno(&mut libreta, "otro", &["a.txt"], || pon(&obra, "a.txt", "fin"));
        let mirado = libreta.mira(7, "otro").unwrap();
        assert_eq!(mirado.almacen.saca(mirado.cambiados[0].antes.as_ref().unwrap()).unwrap(), format!("vez {}", TURNOS + 2).into_bytes());
    }

    #[test]
    fn de_la_ruta_entera_se_queda_lo_de_la_carpeta() {
        let de = |ruta| desde_la_carpeta(Path::new(r"C:\Obra\"), ruta);
        assert_eq!(de("c:/obra/src/Ñu.rs").as_deref(), Some("src/Ñu.rs"));
        assert_eq!((de(r"C:\obra2\a"), de(r"D:\x"), de(r"C:\Obra")), (None, None, None));
    }
}
