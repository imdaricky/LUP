// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que Lup recuerda de una vez para otra: proyectos, hilos, ventana y gustos.
//!
//! Va en `%APPDATA%\Lup`. Ahí no hay claves ni cuentas: las cuentas las guarda cada IA por su lado, y las claves,
//! Windows (`claves/almacen.rs`).
//!
//! Nada se escribe encima de algo que no se haya podido leer: lo roto se aparta con otro nombre y lo
//! que Windows no deja leer no se toca en toda la sesión.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::ayuda::Ayuda;
use crate::charla::Pieza;
use crate::claves::Proveedor;
use crate::edicion;
use crate::ias::Ia;
use crate::idioma::{Idioma, t};
use crate::largos::Largos;
use crate::letra::Letras;
use crate::lleno::{Lleno, Tope};
use crate::pestanas::Juntos;
use crate::recuerdos::Recuerdos;
use crate::sistema;
use crate::solo::SinTi;
use crate::ventana::Ventana;
use crate::volver::{Corte, Tramo, Vuelta, los_de_antes};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memoria {
    #[serde(deserialize_with = "si_se_conoce")]
    pub tema: Tema,
    #[serde(deserialize_with = "si_se_conoce")]
    pub idioma: Idioma,
    pub letra: f32,
    /// La del código. Un Lup de antes no la apuntaba: sin ella, sale de la otra.
    #[serde(default)]
    pub letra_codigo: f32,
    #[serde(deserialize_with = "los_conocidos")]
    pub proyectos: Vec<PathBuf>,
    pub proyecto: Option<PathBuf>,
    #[serde(deserialize_with = "los_conocidos")]
    pub hilos: Vec<HiloGuardado>,
    #[serde(deserialize_with = "columna_a_columna")]
    pub mesa: Vec<Vec<HuecoGuardado>>,
    /// Cuál de los escritorios se ve: lo suyo va en `mesa`.
    #[serde(deserialize_with = "si_se_conoce")]
    pub escritorio: usize,
    /// Lo que hay en los otros.
    #[serde(deserialize_with = "los_conocidos", skip_serializing_if = "Vec::is_empty")]
    pub aparte: Vec<EscritorioGuardado>,
    /// De los huecos con varios archivos, todos los que tienen: en la mesa va solo el que se ve.
    #[serde(deserialize_with = "los_conocidos")]
    pub pestanas: Vec<Juntos>,
    #[serde(deserialize_with = "los_conocidos")]
    pub preferidas: Vec<Ia>,
    #[serde(deserialize_with = "los_conocidos")]
    pub gustos: Vec<Gusto>,
    pub modo: String,
    /// Desde qué tanto por ciento avisa de que un chat se llena.
    #[serde(deserialize_with = "si_se_conoce")]
    pub avisa_al: Tope,
    /// Lo que el lobo hace solo, si se le ha dicho.
    pub ayuda: Ayuda,
    /// Qué se hace con los chats largos.
    pub largos: Largos,
    /// Lo que conviene recordar de cada proyecto.
    pub recuerdos: Recuerdos,
    /// Los proveedores a los que se va con una clave. Cada clave, en el Administrador de credenciales de Windows.
    #[serde(deserialize_with = "los_conocidos")]
    pub proveedores: Vec<Proveedor>,
    /// Lo mismo que el de un hilo, pero de lo que aún no se había empezado.
    pub borrador: String,
    pub lateral: bool,
    /// Que en el perfil de Discord salga que se está con Lup.
    pub discord: bool,
    /// La última vez que se empezó con varias se quitó lo de darle a cada una su copia del proyecto.
    pub sin_copias: bool,
    /// Los proyectos en los que cada copia lleva sus archivos de claves.
    pub con_claves: Vec<PathBuf>,
    #[serde(deserialize_with = "si_se_conoce")]
    pub ventana: Option<Ventana>,
    /// Lo que hace Lup cuando la persona no está.
    #[serde(deserialize_with = "si_se_conoce")]
    pub sin_ti: SinTi,
}

impl Default for Memoria {
    fn default() -> Self {
        Self {
            tema: Tema::de_serie(),
            idioma: Idioma::default(),
            letra: Letras::de_serie().texto,
            letra_codigo: Letras::de_serie().codigo,
            proyectos: vec![],
            proyecto: None,
            hilos: vec![],
            mesa: vec![],
            escritorio: 0,
            aparte: vec![],
            pestanas: vec![],
            preferidas: vec![Ia::Claude],
            gustos: vec![],
            modo: "default".into(),
            avisa_al: Tope::default(),
            ayuda: Ayuda::default(),
            largos: Largos::default(),
            recuerdos: Recuerdos::default(),
            proveedores: vec![],
            borrador: String::new(),
            lateral: true,
            // En qué se está trabajando no lo ve nadie hasta que la persona lo diga.
            discord: false,
            sin_copias: false,
            con_claves: vec![],
            ventana: None,
            sin_ti: SinTi::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tema {
    #[default]
    Negro,
    Blanco,
    Sistema,
    /// Los de Mr. Lup, cada uno con el color del ojo del lobo.
    #[serde(alias = "Ambar")]
    Brasa,
    Fosforo,
    Arch,
}

impl Tema {
    pub fn de_serie() -> Self {
        if edicion::es_mr() { Tema::Brasa } else { Tema::Negro }
    }

    /// Los que se pueden elegir en esta edición.
    pub fn los_que_hay() -> [Self; 3] {
        if edicion::es_mr() { [Tema::Brasa, Tema::Fosforo, Tema::Arch] } else { [Tema::Negro, Tema::Blanco, Tema::Sistema] }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Tema::Negro => t!("Noche"),
            Tema::Blanco => t!("Blanco"),
            Tema::Sistema => t!("El que tenga Windows"),
            Tema::Fosforo => t!("Fósforo"),
            Tema::Brasa => t!("Brasa"),
            Tema::Arch => t!("Arch"),
        }
    }
}

/// Con qué modelo se usa una IA y cuánto piensa. Lo que va vacío es lo suyo de siempre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gusto {
    pub ia: Ia,
    #[serde(default)]
    pub modelo: Option<String>,
    #[serde(default)]
    pub esfuerzo: Option<String>,
    /// De qué proveedor es la clave con la que se paga. Sin nada, la cuenta de la persona. La clave no está aquí.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clave_de: Option<String>,
}

impl Gusto {
    pub fn de_serie(ia: Ia) -> Self {
        Self { ia, modelo: None, esfuerzo: None, clave_de: None }
    }

    /// El que haya apuntado de esa IA, si alguna vez se ha elegido algo.
    pub fn de(ia: Ia, gustos: &[Self]) -> Self {
        gustos.iter().find(|gusto| gusto.ia == ia).cloned().unwrap_or_else(|| Self::de_serie(ia))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HiloGuardado {
    pub id: u64,
    pub ia: Ia,
    pub proyecto: PathBuf,
    /// Con lo que la IA reconoce la conversación al retomarla.
    pub sesion: Option<String>,
    pub titulo: String,
    #[serde(default)]
    pub titulo_a_mano: bool,
    /// Los mensajes que se le han escrito, y los que llevaba cuando el lobo le puso el título.
    #[serde(default, skip_serializing_if = "es_cero")]
    pub mensajes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titulado: Option<usize>,
    pub modelo: Option<String>,
    #[serde(default)]
    pub esfuerzo: Option<String>,
    /// Lo mismo que en `Gusto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clave_de: Option<String>,
    pub modo: String,
    /// La única carpeta en la que cambia archivos, desde el proyecto y con «/».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encierro: Option<String>,
    /// Segundos desde 1970 de lo último que pasó.
    pub cuando: u64,
    /// Lo que se estaba escribiendo cuando se cerró Lup.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub borrador: String,
    /// Las conversaciones de Claude que ha habido aquí antes, de la más vieja a la más nueva: solo para seguir
    /// enseñándolas.
    #[serde(default, alias = "anterior", deserialize_with = "los_de_antes", skip_serializing_if = "Vec::is_empty")]
    pub antes: Vec<Tramo>,
    /// Por dónde se ha cortado la de ahora, si se ha vuelto a un mensaje de antes y aún no se ha mandado nada.
    #[serde(default, deserialize_with = "si_se_conoce", skip_serializing_if = "Option::is_none")]
    pub corte: Option<Corte>,
    /// Cómo estaba antes de cada una de esas veces, para deshacerlas.
    #[serde(default, deserialize_with = "los_conocidos", skip_serializing_if = "Vec::is_empty")]
    pub vueltas: Vec<Vuelta>,
    /// Cuánto llevaba lleno la última vez que lo dijo.
    #[serde(default, deserialize_with = "si_se_conoce", skip_serializing_if = "Option::is_none")]
    pub lleno: Option<Lleno>,
    /// Dónde trabaja ahora, si la IA aún no lo sabe: lo que hay que decirle con el próximo mensaje.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mudado: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HuecoGuardado {
    Hilo(u64),
    Archivo(PathBuf),
    Cambios(PathBuf),
}

/// Lo que había en un escritorio que no se veía.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EscritorioGuardado {
    pub cual: usize,
    #[serde(deserialize_with = "columna_a_columna")]
    pub mesa: Vec<Vec<HuecoGuardado>>,
}

/// Lo que haya puesto otra versión de Lup y esta no entienda se queda como de fábrica.
pub(crate) fn si_se_conoce<'de, D: Deserializer<'de>, T: Default + DeserializeOwned>(lee: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(lee)?).unwrap_or_default())
}

fn es_cero(cuantos: &usize) -> bool {
    *cuantos == 0
}

/// En una lista se salta solo lo que no se entiende: por una IA que no se conoce no se van los demás hilos.
pub(crate) fn los_conocidos<'de, D: Deserializer<'de>, T: DeserializeOwned>(lee: D) -> Result<Vec<T>, D::Error> {
    Ok(conocidos(Vec::deserialize(lee)?))
}

fn columna_a_columna<'de, D: Deserializer<'de>, T: DeserializeOwned>(lee: D) -> Result<Vec<Vec<T>>, D::Error> {
    Ok(Vec::deserialize(lee)?.into_iter().map(conocidos).collect())
}

fn conocidos<T: DeserializeOwned>(lista: Vec<Value>) -> Vec<T> {
    lista.into_iter().filter_map(|uno| serde_json::from_value(uno).ok()).collect()
}

pub fn sitio() -> PathBuf {
    std::env::var_os("LUP_DATOS")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join(edicion::carpeta())))
        .unwrap_or_else(|| PathBuf::from("lup-datos"))
}

/// Donde lo guardaba cuando se llamaba Llop.
pub fn sitio_de_antes(ahora: &Path) -> PathBuf {
    ahora.with_file_name("Llop")
}

#[derive(Debug, PartialEq)]
pub enum DeAntes {
    /// Ya se trajo, o nunca hubo nada.
    NoHaceFalta,
    Traido,
    /// Lo que se hiciera en él después de traerlo se perdería: antes hay que cerrarlo.
    SigueAbierto,
}

/// La primera vez que se abre con el nombre nuevo se trae lo que recordaba con el de antes. Se copia entero o nada: con
/// la mitad parecería que lo demás se ha perdido. Lo de antes se queda donde estaba.
pub fn trae_lo_de_antes(antes: &Path, ahora: &Path) -> anyhow::Result<DeAntes> {
    if ahora.exists() || !antes.exists() {
        return Ok(DeAntes::NoHaceFalta);
    }
    // Mientras se copia, que tampoco se abra.
    let cerrojo = File::options().write(true).open(antes.join(ABIERTO)).ok();
    if cerrojo.as_ref().is_some_and(|cerrojo| cerrojo.try_lock().is_err()) {
        return Ok(DeAntes::SigueAbierto);
    }
    let a_medias = ahora.with_extension(format!("trayendo-{}", std::process::id()));
    let traido = copia_carpeta(antes, &a_medias).and_then(|()| insiste(10, || fs::rename(&a_medias, ahora)));
    if let Err(error) = traido {
        // Es la copia que se acaba de empezar.
        fs::remove_dir_all(&a_medias).ok();
        return Err(error.into());
    }
    Ok(DeAntes::Traido)
}

/// Con esto cogido se sabe que está abierto.
pub const ABIERTO: &str = "abierto";

/// Lo que deja escrito el segundo Lup para el que ya estaba abierto: la carpeta que se le ha pedido.
const PIDE_ABRIR: &str = "abre-esta";

pub fn pide_abrir(sitio: &Path, carpetas: &[PathBuf]) {
    if let Some(carpeta) = carpetas.last().and_then(|carpeta| carpeta.to_str()) {
        fs::write(sitio.join(PIDE_ABRIR), carpeta).ok();
    }
}

/// La carpeta que se ha pedido desde fuera, si hay alguna. Se dice una vez.
pub fn la_que_piden(sitio: &Path) -> Option<PathBuf> {
    let nota = sitio.join(PIDE_ABRIR);
    let carpeta = PathBuf::from(fs::read_to_string(&nota).ok()?);
    fs::remove_file(&nota).ok();
    (carpeta.is_absolute() && carpeta.is_dir()).then_some(carpeta)
}

fn copia_carpeta(de: &Path, a: &Path) -> io::Result<()> {
    fs::create_dir_all(a)?;
    for uno in fs::read_dir(de)? {
        let uno = uno?;
        let nombre = uno.file_name();
        if uno.file_type()?.is_dir() {
            copia_carpeta(&uno.path(), &a.join(nombre))?;
        } else if nombre != ABIERTO {
            insiste(10, || fs::copy(uno.path(), a.join(&nombre)))?;
        }
    }
    Ok(())
}

/// Donde se apunta la memoria mientras Lup está abierto, y lo que haya que contarle a la persona.
pub struct Cuaderno {
    sitio: PathBuf,
    aviso: Option<String>,
    /// Ya sabe que no se está guardando: se le dice una vez, no en cada intento.
    avisado: bool,
}

impl Cuaderno {
    pub fn abre(sitio: PathBuf) -> (Self, Memoria) {
        let (memoria, aviso, avisado) = match lee_json(&ruta_memoria(&sitio)) {
            Lectura::Bien(memoria) => (memoria, None, false),
            Lectura::NoHay => (Memoria::default(), None, false),
            Lectura::Rota(apartada) => {
                let aviso = t!(
                    "Lo que Lup recordaba de otras veces estaba estropeado y se empieza de cero. No se ha borrado: \
                     está en {}",
                    apartada.display(),
                );
                (Memoria::default(), Some(aviso), false)
            }
            Lectura::Cogida(error) => {
                let aviso = t!(
                    "Windows no deja leer lo que Lup recuerda de otras veces. Para no pisarlo, esta vez se abre vacío \
                     y no se guarda nada: cierra Lup y vuelve a abrirlo en un rato. El motivo: {error}"
                );
                (Memoria::default(), Some(aviso), true)
            }
        };
        let Letras { texto, codigo } = Letras::guardadas(memoria.letra, memoria.letra_codigo);
        (Self { sitio, aviso, avisado }, Memoria { letra: texto, letra_codigo: codigo, ..memoria })
    }

    pub fn guarda(&mut self, memoria: &Memoria) {
        match escribe_json(&ruta_memoria(&self.sitio), memoria) {
            Ok(()) => self.avisado = false,
            Err(error) if !self.avisado => {
                self.avisado = true;
                self.aviso = Some(t!(
                    "No se han podido guardar los hilos, las carpetas y los gustos. Se vuelve a intentar con cada \
                     cambio. El motivo: {error}"
                ));
            }
            Err(_) => {}
        }
    }

    /// Lo que hay que contar, si hay algo nuevo.
    pub fn aviso(&mut self) -> Option<String> {
        self.aviso.take()
    }

    /// El número más alto de las charlas guardadas, aunque su hilo ya no esté en la lista: otro hilo
    /// con ese número escribiría encima.
    pub fn ultima_charla(&self) -> u64 {
        let Ok(archivos) = fs::read_dir(self.sitio.join("hilos")) else { return 0 };
        archivos
            .filter_map(|archivo| archivo.ok()?.file_name().to_str()?.split('.').next()?.parse().ok())
            .max()
            .unwrap_or(0)
    }
}

fn ruta_memoria(sitio: &Path) -> PathBuf {
    sitio.join("memoria.json")
}

pub fn ruta_charla(sitio: &Path, hilo: u64) -> PathBuf {
    sitio.join("hilos").join(format!("{hilo}.json"))
}

pub fn hay_charla(sitio: &Path, hilo: u64) -> bool {
    ruta_charla(sitio, hilo).is_file()
}

/// Las conversaciones que no guarda Claude Code las guarda Lup, para verlas al volver.
pub fn lee_charla(sitio: &Path, hilo: u64) -> Vec<Pieza> {
    match lee_json(&ruta_charla(sitio, hilo)) {
        Lectura::Bien(piezas) => conocidos(piezas),
        Lectura::NoHay => vec![],
        Lectura::Rota(apartada) => vec![Pieza::Aviso(t!(
            "Lo que se habló aquí estaba estropeado y no se puede enseñar. No se ha borrado: está en {}",
            apartada.display(),
        ))],
        Lectura::Cogida(error) => vec![Pieza::Aviso(t!(
            "Windows no deja leer lo que se habló aquí. Para no pisarlo, lo que se hable ahora no se guarda: cierra \
             Lup y vuelve a abrirlo en un rato. El motivo: {error}"
        ))],
    }
}

/// Lo mismo, solo para mirar: si está rota ni se aparta ni se avisa, que de eso se encarga quien la abre.
pub fn mira_charla(ruta: &Path) -> io::Result<Vec<Pieza>> {
    Ok(conocidos(serde_json::from_slice(&fs::read(ruta)?)?))
}

pub fn guarda_charla(sitio: &Path, hilo: u64, piezas: &[Pieza]) -> anyhow::Result<()> {
    escribe_json(&ruta_charla(sitio, hilo), &piezas)
}

/// Cómo ha ido al leer un archivo.
pub enum Lectura<T> {
    Bien(T),
    NoHay,
    /// No se entendía. Ahora está aquí, con otro nombre.
    Rota(PathBuf),
    /// Está, pero no se deja leer (o, si estaba roto, apartar).
    Cogida(io::Error),
}

/// Los archivos que están y no se han podido leer. Las charlas se leen y se guardan cada una por su
/// lado, así que se apuntan aquí para todos.
static INTOCABLES: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

pub fn lee_json<T: DeserializeOwned>(ruta: &Path) -> Lectura<T> {
    let lectura = match insiste(10, || fs::read(ruta)) {
        Ok(bruto) => match serde_json::from_slice(&bruto) {
            Ok(valor) => Lectura::Bien(valor),
            Err(_) => aparta(ruta).map_or_else(Lectura::Cogida, Lectura::Rota),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => Lectura::NoHay,
        Err(error) => Lectura::Cogida(error),
    };
    let mut intocables = INTOCABLES.lock().unwrap();
    if matches!(lectura, Lectura::Cogida(_)) {
        intocables.insert(ruta.to_path_buf());
    } else {
        intocables.remove(ruta);
    }
    lectura
}

/// Le cambia el nombre a lo que no se entiende, por si hay que rescatarlo. Uno que nadie tenga:
/// cambiar el nombre a un archivo borra al que ya se llame así.
fn aparta(ruta: &Path) -> io::Result<PathBuf> {
    let cuando = sistema::fecha_y_hora();
    let mut apartado = ruta.with_extension(format!("roto-{cuando}.json"));
    let mut otro = 2;
    while apartado.exists() {
        apartado = ruta.with_extension(format!("roto-{cuando}-{otro}.json"));
        otro += 1;
    }
    insiste(5, || fs::rename(ruta, &apartado))?;
    Ok(apartado)
}

/// Un antivirus o una copia de seguridad cogen un archivo un momento y lo sueltan: se espera un poco
/// y se vuelve a probar.
pub fn insiste<T>(veces: usize, mut prueba: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 1..veces {
        match prueba() {
            Err(error) if error.kind() != ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(50)),
            fin => return fin,
        }
    }
    prueba()
}

/// Primero entero en un archivo aparte, y en el disco de verdad, y luego se cambia uno por otro: si se
/// va la luz a medias, queda el de antes.
pub fn escribe_json(ruta: &Path, valor: &impl Serialize) -> anyhow::Result<()> {
    // De uno en uno: dos a la vez usarían el mismo archivo aparte.
    static TURNO: Mutex<()> = Mutex::new(());
    let _turno = TURNO.lock().unwrap();
    if INTOCABLES.lock().unwrap().contains(ruta) {
        anyhow::bail!(t!("No se escribe encima de {}: no se ha podido leer.", ruta.display()));
    }
    if let Some(carpeta) = ruta.parent() {
        fs::create_dir_all(carpeta)?;
    }
    let nuevo = ruta.with_extension("nuevo");
    let mut archivo = insiste(5, || File::create(&nuevo))?;
    archivo.write_all(&serde_json::to_vec_pretty(valor)?)?;
    archivo.sync_all()?;
    drop(archivo);
    insiste(5, || fs::rename(&nuevo, ruta))?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use std::os::windows::fs::OpenOptionsExt as _;

    use serde_json::json;

    use super::*;

    fn carpeta(nombre: &str) -> PathBuf {
        std::env::temp_dir().join(format!("lup-{nombre}-{}", std::process::id()))
    }

    /// Una carpeta de usar y tirar con esto en `memoria.json`.
    fn con_memoria(nombre: &str, texto: &str) -> PathBuf {
        let sitio = carpeta(nombre);
        fs::create_dir_all(&sitio).unwrap();
        fs::write(sitio.join("memoria.json"), texto).unwrap();
        sitio
    }

    #[test]
    fn la_carpeta_que_se_pide_desde_fuera_se_dice_una_vez_y_solo_si_esta() {
        let sitio = con_memoria("pide-abrir", "{}");
        assert_eq!(la_que_piden(&sitio), None);
        pide_abrir(&sitio, &[sitio.join("otra"), sitio.clone()]);
        assert_eq!(la_que_piden(&sitio), Some(sitio.clone()));
        assert_eq!(la_que_piden(&sitio), None);
        // Ni una que ya no está, ni una que no se sepa de dónde cuelga.
        for mala in [sitio.join("no-esta"), PathBuf::from("src")] {
            pide_abrir(&sitio, &[mala]);
            assert_eq!(la_que_piden(&sitio), None);
        }
        fs::remove_dir_all(&sitio).unwrap();
    }

    /// Lo deja cogido, como un antivirus: mientras viva lo que devuelve, nadie más puede tocarlo.
    fn coge(ruta: PathBuf) -> File {
        File::options().read(true).share_mode(0).open(ruta).unwrap()
    }

    fn apartados(sitio: &Path) -> Vec<PathBuf> {
        let todos = fs::read_dir(sitio).unwrap().map(|archivo| archivo.unwrap().path());
        todos.filter(|ruta| ruta.to_string_lossy().contains(".roto")).collect()
    }

    #[test]
    fn vuelve_igual_que_se_guardo() {
        let sitio = carpeta("memoria");
        let mut memoria = Memoria::default();
        memoria.hilos.push(HiloGuardado {
            id: 7, ia: Ia::Codex, proyecto: "C:\\ñu".into(), sesion: Some("s".into()),
            titulo: "Arreglar".into(), titulo_a_mano: false, mensajes: 4, titulado: Some(3), modelo: None, esfuerzo: Some("high".into()),
            clave_de: Some("openrouter".into()), modo: "plan".into(), encierro: Some("src".into()), cuando: 9, borrador: "Y también".into(),
            antes: vec![Tramo::entero("r")], lleno: Lleno::nuevo(76_000, 200_000, true),
            corte: Some(Corte { hasta: Some("m1".into()), ..Corte::default() }), vueltas: vec![],
            mudado: Some("Ahora estás en otra carpeta.".into()),
        });
        memoria.avisa_al = Tope(None);
        memoria.ayuda = Ayuda { pasos: true, encargo: Some("En verso".into()), veces: 3, ..Ayuda::default() };
        memoria.borrador = "Una carta\nnueva".into();
        memoria.sin_copias = true;
        memoria.con_claves = vec!["C:\\ñu".into()];
        memoria.gustos = vec![Gusto { ia: Ia::Claude, modelo: Some("haiku".into()), esfuerzo: Some("low".into()), clave_de: None }];
        memoria.proveedores = vec![Proveedor::del_catalogo("openrouter", "OpenRouter", None, None, None)];
        memoria.mesa = vec![vec![HuecoGuardado::Hilo(7), HuecoGuardado::Cambios("C:\\ñu".into())]];
        let (uno, otro) = (PathBuf::from("C:\\ñu\\a.md"), PathBuf::from("C:\\ñu\\b.md"));
        memoria.mesa.push(vec![HuecoGuardado::Archivo(otro.clone())]);
        memoria.pestanas = vec![Juntos { se_ve: otro.clone(), todos: vec![uno, otro.clone()], de_paso: Some(otro) }];
        // La primera vez no hay nada que leer, y eso no es un fallo.
        let (mut cuaderno, vacia) = Cuaderno::abre(sitio.clone());
        assert_eq!((vacia, cuaderno.aviso()), (Memoria::default(), None));
        cuaderno.guarda(&memoria);
        cuaderno.guarda(&memoria);
        assert_eq!(cuaderno.aviso(), None);
        assert_eq!(Cuaderno::abre(sitio.clone()).1, memoria);
        fs::remove_dir_all(sitio).ok();
    }

    /// Lo que hay en una carpeta, con lo que pone en cada archivo.
    fn lo_de_dentro(sitio: &Path) -> Vec<(PathBuf, String)> {
        let mut todo = vec![];
        for uno in fs::read_dir(sitio).unwrap().map(|uno| uno.unwrap().path()) {
            if uno.is_dir() {
                todo.extend(lo_de_dentro(&uno).into_iter().map(|(ruta, dice)| (Path::new(uno.file_name().unwrap()).join(ruta), dice)));
            } else {
                todo.push((uno.file_name().unwrap().into(), fs::read_to_string(&uno).unwrap()));
            }
        }
        todo.sort();
        todo
    }

    /// Lo que tenía quien usaba Llop: su memoria, una charla y la señal de que estaba abierto.
    fn con_uno_de_antes(nombre: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = carpeta(nombre);
        let (antes, ahora) = (base.join("Llop"), base.join("Lup"));
        fs::create_dir_all(antes.join("hilos")).unwrap();
        fs::write(antes.join("memoria.json"), r#"{"letra":17.0}"#).unwrap();
        fs::write(antes.join("hilos").join("6.json"), "[]").unwrap();
        fs::write(antes.join("abierto"), "").unwrap();
        (base, antes, ahora)
    }

    #[test]
    fn lo_de_cuando_se_llamaba_llop_se_trae_la_primera_vez() {
        let (base, antes, ahora) = con_uno_de_antes("de-antes");
        let habia = lo_de_dentro(&antes);
        assert_eq!(trae_lo_de_antes(&antes, &ahora).unwrap(), DeAntes::Traido);
        let sin_la_senal: Vec<_> = habia.iter().filter(|(ruta, _)| ruta != Path::new("abierto")).cloned().collect();
        assert_eq!(lo_de_dentro(&ahora), sin_la_senal);
        // Lo suyo se queda donde estaba, por si hace falta.
        assert_eq!(lo_de_dentro(&antes), habia);
        // Y no se vuelve a traer: pisaría lo de ahora.
        fs::write(ahora.join("memoria.json"), r#"{"letra":13.0}"#).unwrap();
        assert_eq!(trae_lo_de_antes(&antes, &ahora).unwrap(), DeAntes::NoHaceFalta);
        assert_eq!(Cuaderno::abre(ahora).1.letra, 13.);
        fs::remove_dir_all(base).ok();
    }

    #[test]
    fn quien_no_lo_usaba_empieza_de_cero() {
        let base = carpeta("sin-antes");
        assert_eq!(trae_lo_de_antes(&base.join("Llop"), &base.join("Lup")).unwrap(), DeAntes::NoHaceFalta);
        assert!(!base.exists());
    }

    /// Lo que se hiciera en él después de traerlo no llegaría: antes hay que cerrarlo.
    #[test]
    fn mientras_el_de_antes_siga_abierto_no_se_trae_nada() {
        let (base, antes, ahora) = con_uno_de_antes("de-antes-abierto");
        let abierto = File::create(antes.join("abierto")).unwrap();
        abierto.try_lock().unwrap();
        assert_eq!(trae_lo_de_antes(&antes, &ahora).unwrap(), DeAntes::SigueAbierto);
        assert!(!ahora.exists());
        drop(abierto);
        assert_eq!(trae_lo_de_antes(&antes, &ahora).unwrap(), DeAntes::Traido);
        fs::remove_dir_all(base).ok();
    }

    /// Con la mitad parecería que lo demás se ha perdido, y ya no se volvería a traer.
    #[test]
    fn si_no_se_puede_traer_todo_no_se_trae_nada() {
        let (base, antes, ahora) = con_uno_de_antes("de-antes-cogido");
        let cogido = coge(antes.join("hilos").join("6.json"));
        assert!(trae_lo_de_antes(&antes, &ahora).is_err());
        assert!(!ahora.exists());
        drop(cogido);
        assert_eq!(trae_lo_de_antes(&antes, &ahora).unwrap(), DeAntes::Traido);
        assert_eq!(lo_de_dentro(&ahora).len(), 2);
        assert_eq!(fs::read_dir(&base).unwrap().count(), 2, "no queda nada a medias");
        fs::remove_dir_all(base).ok();
    }

    #[test]
    fn las_pestanas_se_entienden_con_uno_de_antes() {
        // El de antes solo conoce la mesa, con un archivo en cada hueco, y no apunta nada de pestañas.
        let de_antes: Memoria = serde_json::from_value(json!({"mesa": [[{"Archivo": "C:\\a.md"}]]})).unwrap();
        assert_eq!((de_antes.mesa.len(), de_antes.pestanas.len()), (1, 0));
        // Y lo que se apunta ahora, él lo lee: en la mesa no hay nada que no conozca.
        let juntos = Juntos { se_ve: "C:\\a.md".into(), todos: vec!["C:\\a.md".into(), "C:\\b.md".into()], de_paso: None };
        let ahora = serde_json::to_value(Memoria { pestanas: vec![juntos], ..de_antes }).unwrap();
        assert_eq!(ahora["mesa"], json!([[{"Archivo": "C:\\a.md"}]]));
        assert_eq!(ahora["pestanas"][0]["todos"].as_array().unwrap().len(), 2);
        // Unas que no se entienden no se llevan lo demás por delante.
        let raras = json!({"letra": 17., "pestanas": [7, {"todos": []}, {"se_ve": "C:\\a.md", "todos": ["C:\\a.md"]}]});
        let raras: Memoria = serde_json::from_value(raras).unwrap();
        assert_eq!((raras.letra, raras.pestanas.len()), (17., 1));
    }

    #[test]
    fn de_un_hilo_sin_nada_a_medio_escribir_no_se_apunta_nada_de_mas() {
        let suelto = json!({
            "id": 7, "ia": "Codex", "proyecto": "C:\\a", "sesion": null, "titulo": "", "titulo_a_mano": false,
            "modelo": null, "esfuerzo": null, "modo": "plan", "cuando": 9,
        });
        let hilo: HiloGuardado = serde_json::from_value(suelto.clone()).unwrap();
        assert_eq!((hilo.borrador.as_str(), hilo.lleno), ("", None));
        assert_eq!(serde_json::to_value(hilo).unwrap(), suelto);
        // Una medida que no se entiende no se lleva el hilo por delante.
        let mut raro = suelto;
        raro["lleno"] = json!({"lleva": 7, "cabe": 0, "se_resume": true});
        assert_eq!(serde_json::from_value::<HiloGuardado>(raro).unwrap().lleno, None);
    }

    #[test]
    fn un_archivo_roto_se_aparta_y_se_empieza_de_cero() {
        let sitio = con_memoria("rota", "{a medias");
        let (mut cuaderno, memoria) = Cuaderno::abre(sitio.clone());
        assert_eq!(memoria, Memoria::default());
        let apartado = apartados(&sitio).pop().expect("se aparta");
        assert_eq!(fs::read_to_string(&apartado).unwrap(), "{a medias");
        let aviso = cuaderno.aviso().expect("se avisa");
        assert!(aviso.contains(&apartado.display().to_string()), "{aviso}");
        assert_eq!(cuaderno.aviso(), None, "una sola vez");
        // De cero, pero se vuelve a guardar.
        cuaderno.guarda(&memoria);
        assert!(sitio.join("memoria.json").exists());
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn apartar_no_pisa_lo_que_ya_estaba_apartado() {
        let sitio = carpeta("rotas");
        for texto in ["{uno", "{dos", "{tres"] {
            con_memoria("rotas", texto);
            Cuaderno::abre(sitio.clone());
        }
        let mut quedan: Vec<_> = apartados(&sitio).into_iter().map(|ruta| fs::read_to_string(ruta).unwrap()).collect();
        quedan.sort();
        assert_eq!(quedan, ["{dos", "{tres", "{uno"]);
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn lo_que_no_se_deja_leer_no_se_pisa() {
        let sitio = con_memoria("cogida", r#"{"letra":18}"#);
        let archivo = sitio.join("memoria.json");
        let cogido = coge(archivo.clone());
        let (mut cuaderno, memoria) = Cuaderno::abre(sitio.clone());
        assert_eq!(memoria, Memoria::default());
        assert!(cuaderno.aviso().is_some());
        // Aunque luego se deje: lo que hay ahí no lo ha visto esta sesión. Y ya se ha dicho.
        drop(cogido);
        cuaderno.guarda(&memoria);
        assert_eq!(cuaderno.aviso(), None);
        assert_eq!(fs::read_to_string(archivo).unwrap(), r#"{"letra":18}"#);
        let (mut cuaderno, memoria) = Cuaderno::abre(sitio.clone());
        assert_eq!((memoria.letra, cuaderno.aviso()), (18., None), "la próxima vez vuelve todo");
        cuaderno.guarda(&Memoria::default());
        assert_eq!(Cuaderno::abre(sitio.clone()).1.letra, 15., "y se vuelve a guardar");
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn si_lo_sueltan_enseguida_ni_se_nota() {
        let sitio = con_memoria("soltada", r#"{"letra":18}"#);
        let cogida_un_momento = || {
            let cogido = coge(sitio.join("memoria.json"));
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(60));
                drop(cogido);
            })
        };
        let suelta = cogida_un_momento();
        let (mut cuaderno, memoria) = Cuaderno::abre(sitio.clone());
        suelta.join().unwrap();
        assert_eq!((memoria.letra, cuaderno.aviso()), (18., None));
        let suelta = cogida_un_momento();
        cuaderno.guarda(&Memoria { letra: 13., ..memoria });
        suelta.join().unwrap();
        assert_eq!(cuaderno.aviso(), None);
        assert_eq!(Cuaderno::abre(sitio.clone()).1.letra, 13.);
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn se_insiste_unas_pocas_veces_y_nunca_con_lo_que_no_existe() {
        let prueba = |errores: &[ErrorKind]| {
            let mut van = 0;
            let fin = insiste(3, || {
                van += 1;
                errores.get(van - 1).map_or(Ok(()), |clase| Err((*clase).into()))
            });
            (fin.is_ok(), van)
        };
        assert_eq!(prueba(&[ErrorKind::PermissionDenied; 2]), (true, 3));
        assert_eq!(prueba(&[ErrorKind::PermissionDenied; 9]), (false, 3));
        assert_eq!(prueba(&[ErrorKind::NotFound; 9]), (false, 1));
    }

    #[test]
    fn una_memoria_de_una_version_vieja_se_entiende() {
        let sitio = con_memoria("vieja", r#"{"tema":"Blanco","letra":99}"#);
        let (_, memoria) = Cuaderno::abre(sitio.clone());
        assert_eq!((memoria.tema, memoria.letra, memoria.modo.as_str()), (Tema::Blanco, 20., "default"));
        assert_eq!(memoria.letra_codigo, 18., "sin la del código, va detrás de la otra");
        fs::remove_dir_all(sitio).ok();
        let sitio = con_memoria("dos-letras", r#"{"letra":16,"letra_codigo":12}"#);
        let (_, memoria) = Cuaderno::abre(sitio.clone());
        assert_eq!((memoria.letra, memoria.letra_codigo), (16., 12.));
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn de_la_ia_en_la_que_no_se_ha_elegido_nada_vale_lo_suyo() {
        let gustos = [Gusto { modelo: Some("gpt-6".into()), ..Gusto::de_serie(Ia::Codex) }];
        assert_eq!(Gusto::de(Ia::Codex, &gustos), gustos[0]);
        assert_eq!(Gusto::de(Ia::Claude, &gustos), Gusto { ia: Ia::Claude, modelo: None, esfuerzo: None, clave_de: None });
    }

    #[test]
    fn lo_que_no_se_conoce_se_salta_y_lo_demas_queda() {
        let hilo = |id: u64, ia: &str| {
            format!(
                r#"{{"id":{id},"ia":"{ia}","proyecto":"C:\\ñu","sesion":null,"titulo":"","modelo":null,"modo":"","cuando":1}}"#
            )
        };
        let texto = format!(
            r#"{{"tema":"Alba","letra":17,"proyectos":["C:\\ñu",7],"hilos":[{},{},{}],"preferidas":["Nueva","Codex"],
                "gustos":[{{"ia":"Nueva"}},{{"ia":"Codex","modelo":"gpt-6"}}],
                "mesa":[[{{"Hilo":2}},{{"Video":"x"}}],[{{"Video":"y"}},{{"Archivo":"C:\\ñu\\a"}}]],"ventana":"rara"}}"#,
            hilo(1, "Nueva"), hilo(2, "Codex"), r#"{"id":3}"#,
        );
        let sitio = con_memoria("futura", &texto);
        let (mut cuaderno, memoria) = Cuaderno::abre(sitio.clone());
        assert_eq!((cuaderno.aviso(), apartados(&sitio)), (None, vec![]));
        assert_eq!((memoria.tema, memoria.letra, memoria.ventana), (Tema::Negro, 17., None));
        assert_eq!(memoria.hilos.iter().map(|hilo| hilo.id).collect::<Vec<_>>(), [2]);
        assert_eq!((memoria.proyectos, memoria.preferidas), (vec!["C:\\ñu".into()], vec![Ia::Codex]));
        assert_eq!(memoria.gustos, [Gusto { modelo: Some("gpt-6".into()), ..Gusto::de_serie(Ia::Codex) }]);
        assert_eq!(memoria.mesa, [[HuecoGuardado::Hilo(2)], [HuecoGuardado::Archivo("C:\\ñu\\a".into())]]);
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn un_escritorio_que_no_se_entiende_no_se_lleva_lo_demas() {
        for raro in [r#""dos""#, "-1", "null", "{}"] {
            let (_, memoria) = Cuaderno::abre(con_memoria("escritorio", &format!(r#"{{"escritorio":{raro},"lateral":false}}"#)));
            assert_eq!((memoria.escritorio, memoria.lateral), (0, false), "{raro}");
        }
    }

    #[test]
    fn si_no_se_puede_guardar_se_dice_una_vez() {
        let sitio = con_memoria("llena", "{}");
        let (mut cuaderno, memoria) = Cuaderno::abre(sitio.clone());
        for _ in 0..2 {
            let cogido = coge(sitio.join("memoria.json"));
            cuaderno.guarda(&memoria);
            assert!(cuaderno.aviso().is_some());
            cuaderno.guarda(&memoria);
            assert_eq!(cuaderno.aviso(), None);
            // Si se arregla y vuelve a fallar, es otra vez.
            drop(cogido);
            cuaderno.guarda(&memoria);
            assert_eq!(cuaderno.aviso(), None);
        }
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn una_charla_rota_se_aparta_y_lo_dice_ella_misma() {
        let sitio = carpeta("charla-rota");
        guarda_charla(&sitio, 3, &[]).unwrap();
        fs::write(sitio.join("hilos/3.json"), "[a medias").unwrap();
        let piezas = lee_charla(&sitio, 3);
        let apartada = apartados(&sitio.join("hilos")).pop().expect("se aparta");
        assert!(matches!(&piezas[..], [Pieza::Aviso(aviso)] if aviso.contains(&apartada.display().to_string())));
        assert_eq!(fs::read_to_string(apartada).unwrap(), "[a medias");
        // Lo nuevo se guarda detrás del aviso.
        guarda_charla(&sitio, 3, &piezas).unwrap();
        assert_eq!(lee_charla(&sitio, 3), piezas);
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn una_charla_que_no_se_deja_leer_no_se_pisa() {
        let sitio = carpeta("charla-cogida");
        let piezas = [Pieza::Aviso("de antes".into())];
        guarda_charla(&sitio, 3, &piezas).unwrap();
        let cogida = coge(sitio.join("hilos/3.json"));
        let leida = lee_charla(&sitio, 3);
        drop(cogida);
        assert!(matches!(&leida[..], [Pieza::Aviso(aviso)] if aviso != "de antes"), "{leida:?}");
        assert!(guarda_charla(&sitio, 3, &leida).is_err());
        assert_eq!(lee_charla(&sitio, 3), piezas);
        // Ya se ha leído: se puede seguir.
        assert!(guarda_charla(&sitio, 3, &piezas).is_ok());
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn una_pieza_que_no_se_conoce_se_salta() {
        let sitio = carpeta("charla-futura");
        assert_eq!(lee_charla(&sitio, 3), [], "aún no hay nada");
        guarda_charla(&sitio, 3, &[]).unwrap();
        fs::write(sitio.join("hilos/3.json"), r#"[{"Aviso":"uno"},{"Cancion":7},{"Error":"dos"}]"#).unwrap();
        assert_eq!(lee_charla(&sitio, 3), [Pieza::Aviso("uno".into()), Pieza::Error("dos".into())]);
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn dos_que_guardan_a_la_vez_no_se_mezclan() {
        let sitio = carpeta("a-la-vez");
        std::thread::scope(|hilos| {
            for largo in [1, 5_000, 90_000, 400_000] {
                let sitio = &sitio;
                hilos.spawn(move || {
                    for _ in 0..15 {
                        guarda_charla(sitio, 3, &[Pieza::Aviso("ñ".repeat(largo))]).unwrap();
                    }
                });
            }
        });
        let piezas = lee_charla(&sitio, 3);
        assert!(matches!(&piezas[..], [Pieza::Aviso(aviso)] if aviso.chars().all(|letra| letra == 'ñ')));
        fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn se_sabe_el_numero_mas_alto_de_las_charlas_guardadas() {
        let sitio = carpeta("numeros");
        let (cuaderno, _) = Cuaderno::abre(sitio.clone());
        assert_eq!(cuaderno.ultima_charla(), 0);
        for id in [3, 12, 7] {
            guarda_charla(&sitio, id, &[]).unwrap();
        }
        fs::write(sitio.join("hilos/15.roto-2026-12-26-194512.json"), "").unwrap();
        fs::write(sitio.join("hilos/notas.txt"), "").unwrap();
        assert_eq!(cuaderno.ultima_charla(), 15);
        fs::remove_dir_all(sitio).ok();
    }
}
