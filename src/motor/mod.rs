// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los motores: cómo se habla con una IA que deja llevar la conversación desde fuera.
//!
//! Un motor es un programa aparte (el de cada marca, con la cuenta de cada persona) que lee y
//! escribe una línea de JSON por mensaje. Aquí se traduce lo de cada uno a los mismos `Suceso`,
//! para que la pantalla de la conversación no sepa con cuál está hablando.

pub mod acp;
mod avisos_claude;
pub mod claude;
pub mod codex;
pub mod conexiones;
pub mod en_llano;
mod habilidades;
pub mod herramienta;
pub mod imagenes;
pub mod permisos_claude;

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::clase;
use crate::claves::Entorno;
use crate::ias::Ia;
use crate::idioma::t;
use crate::largos::Limpieza;
use crate::largos::cache::Cache;
use crate::lleno::Lleno;
use crate::sistema::{self, Atadura};

/// Lo que dice un motor cuando no se ha entrado con la cuenta. La pantalla le pone un botón.
pub const FALTA_ENTRAR: &str = "Falta entrar con tu cuenta.";

/// Lo que dice un motor cuando la conversación que tenía que retomar ya no está. Se sigue empezando otra.
pub const YA_NO_ESTA: &str = "Esta conversación ya no está en el ordenador. Lo que mandes ahora empieza otra, y se le cuenta lo que ves aquí.";

/// Si lo que contesta una IA al pedirle que retome una conversación es que ya no la tiene. Cada una lo dice a su manera.
fn ya_no_la_tiene(dicho: &str) -> bool {
    let dicho = dicho.to_lowercase();
    ["not found", "no rollout", "no such", "does not exist", "doesn't exist", "unknown session"].iter().any(|ya_no| dicho.contains(ya_no))
}

/// Lo que se le contesta a una IA que ha pedido permiso y no se le da. Detrás puede ir el porqué.
pub const DICHO_QUE_NO: &str = "La persona ha dicho que no.";
/// Lo mismo cuando la persona no está y contesta Lup: es él quien dice que no, y así se le cuenta.
pub const DICHO_POR_LUP: &str = "Lup ha dicho que no:";
/// Como empieza el aviso de que algo que hacía de fondo ha ido bien.
pub const ACABA_DE_FONDO: &str = "Ha acabado lo que hacía de fondo";
pub const HA_FALLADO_DE_FONDO: &str = "Ha fallado lo que hacía de fondo";
pub const SE_HA_PARADO_DE_FONDO: &str = "Se ha parado lo que hacía de fondo";

/// Igual cuando pasa que al leerlo otro día.
pub fn dice_de_fondo(como: &str, frase: &str) -> String {
    if frase.is_empty() { format!("{como}.") } else { format!("{como}: {frase}") }
}

/// El modo en el que a los permisos que pida la IA contesta Lup. La palabra es la de Claude Code.
pub const SIN_PREGUNTAR: &str = "bypassPermissions";

/// Como llama Claude Code a preguntar solo lo que él ve peligroso.
pub const SI_HAY_RIESGO: &str = "auto";

/// Lo que se le escribe a Claude para que se olvide de lo hablado.
pub const VACIA: &str = "/clear";

/// Así se le pide a Claude, y a las que hablan la lengua común, que resuma lo anterior.
const RESUME: &str = "/compact";

/// Lo que se espera a que una IA conteste a un cambio de modelo. Después, el mensaje que iba detrás sale igual: mejor
/// que conteste otro que quedarse sin respuesta.
const PACIENCIA: Duration = Duration::from_secs(10);

/// Lo que llega de una IA, ya en común para todas.
#[derive(Debug, Clone, PartialEq)]
pub enum Suceso {
    /// Está lista y dice qué sabe hacer.
    Lista(Capacidades),
    /// Lo que cree que va a ser el mensaje siguiente.
    Propone(String),
    /// El identificador con el que se puede retomar la conversación.
    Sesion(String),
    /// Un trozo de texto de la respuesta.
    Texto(String),
    /// Se ha acabado el bloque de texto: lo siguiente va aparte.
    FinTexto,
    /// Un trozo de lo que va pensando. Puede llegar vacío: solo dice que piensa.
    Pensando(String),
    Herramienta {
        id: String,
        nombre: String,
        entrada: Value,
    },
    Resultado {
        id: String,
        texto: String,
        error: bool,
    },
    /// Las imágenes que ha devuelto un paso. Van justo antes de su resultado.
    Imagenes {
        id: String,
        suyas: Vec<Imagen>,
    },
    /// Le pasa algo a lo que ha puesto en marcha aparte: un agente, o una orden que deja de fondo. `id` es el del paso
    /// con el que lo encargó.
    Aparte {
        id: String,
        que: Aparte,
    },
    Permiso(Permiso),
    /// La pregunta ya no hace falta (se ha cancelado).
    PermisoRetirado(String),
    /// Se pone a trabajar, aunque nadie le haya escrito: al acabar algo de fondo, sigue ella sola.
    Empieza,
    /// Lo que tiene en marcha por detrás, cada cosa con su frase. Vacío cuando ya no queda nada.
    DeFondo(Vec<String>),
    /// Eso ya no está entre lo que tiene en marcha. Cómo ha acabado puede no haberlo dicho aún. Es el nombre con el que
    /// se le pararía.
    YaNoSigue(String),
    /// Ha leído lo que se le escribió mientras trabajaba.
    Leido(String),
    /// Eso no lo ha leído, ni lo va a leer.
    Devuelto(String),
    FinTurno {
        error: Option<String>,
    },
    Limites(Vec<Limite>),
    /// Se ha quedado sin plan a mitad, y espera ella a esa hora (segundos desde 1970) para seguir.
    EsperaAlPlan(u64),
    /// Cuánto lleva lleno el chat.
    Lleno(Lleno),
    /// Lo que no ha tenido que leer de cero. Una vez por cada respuesta, si lo dice.
    Cache(Cache),
    /// Ha empezado de nuevo: de lo anterior ya no se acuerda.
    DeNuevo,
    /// Y ha empezado con una nota de lo anterior. Esto no lo dice ninguna IA: lo apunta Lup.
    Limpio(Limpieza),
    Modelo(String),
    /// Cuánto piensa antes de contestar. `None` es que con ese modelo no se elige.
    Esfuerzo(Option<String>),
    Modo(String),
    /// Dice que no a ponerse así: sigue con lo que llevaba.
    Rechaza(Box<Suceso>),
    Aviso(String),
    /// Algo que la persona ha escrito en este chat desde otro sitio.
    Persona {
        texto: String,
        imagenes: usize,
    },
    /// El número con el que la IA reconoce lo último que ha dicho la persona.
    Numero(String),
    /// Ha resumido lo anterior para hacer sitio. Si se sabe, en qué se ha quedado.
    Resumido(String),
    /// Cómo va lo de seguir el chat en el móvil.
    Movil(Movil),
    /// Cómo van sus conexiones, o por qué no ha podido con una.
    Conexiones(Result<Vec<conexiones::EnVivo>, String>),
    /// El programa se ha cerrado. Si ha sido con error, qué ha dicho.
    Cerrado(Option<String>),
}

/// Lo que le pasa a algo que una IA ha puesto en marcha aparte.
#[derive(Debug, Clone, PartialEq)]
pub enum Aparte {
    Empieza(Encargo),
    /// Hace algo, contado igual que lo que hace ella.
    Hace(Box<Suceso>),
    Modelo(String),
    /// Las fichas que lleva gastadas.
    Gasta(u64),
    /// Dónde se va escribiendo lo que dice una orden.
    Escribe(PathBuf),
    Acaba {
        como: Final,
        dice: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Encargo {
    /// Qué hace, en una frase corta.
    pub tarea: String,
    /// De qué clase es el agente. `None` es una orden.
    pub tipo: Option<String>,
    /// Todo lo que se le ha pedido.
    pub encargo: String,
    /// Con qué se le nombra para pararlo.
    pub para: Option<String>,
    /// Sigue aunque ella acabe.
    pub de_fondo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Final {
    Bien,
    Mal,
    Parado,
}

/// Seguir un chat en el móvil, con la app de su IA.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Movil {
    #[default]
    Apagado,
    Conecta,
    /// Se sigue en esta dirección.
    Puesto(String),
    /// Se ha ido la conexión. Vuelve ella sola en cuanto puede.
    Cortado,
    Falla(String),
}

/// La conversación con la que sigue una IA. Con «hasta», en otra nueva que solo recuerda hasta ahí, sin tocar esa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Retoma<'a> {
    pub sesion: &'a str,
    pub hasta: Option<&'a str>,
}

/// Lo que una IA sabe hacer en una carpeta. Se guarda, para tenerlo antes de empezar (`listas.rs`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Capacidades {
    pub modelos: Vec<Modelo>,
    pub ordenes: Vec<OrdenDeIa>,
    pub agentes: Vec<Agente>,
    pub de_siempre: Option<DeSiempre>,
    /// Si, tal como está puesta, se paga por uso con una clave y no con la cuenta de la persona. `None` si no lo ha dicho.
    pub cobra: Option<bool>,
}

/// Con qué modelo va y cuánto piensa cuando no se le elige nada.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeSiempre {
    pub modelo: String,
    pub esfuerzo: Option<String>,
}

impl Capacidades {
    /// Unas IA dicen primero los modelos y después las órdenes: lo vacío no borra lo que ya se sabía.
    pub fn junta(&mut self, nuevas: Self) {
        fn pon<T>(sabe: &mut Vec<T>, dice: Vec<T>) {
            if !dice.is_empty() {
                *sabe = dice;
            }
        }
        pon(&mut self.modelos, nuevas.modelos);
        pon(&mut self.ordenes, nuevas.ordenes);
        pon(&mut self.agentes, nuevas.agentes);
        self.de_siempre = nuevas.de_siempre.or(self.de_siempre.take());
        self.cobra = nuevas.cobra.or(self.cobra);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Modelo {
    pub valor: String,
    pub nombre: String,
    pub detalle: String,
    /// Cuánto puede pensar, con sus palabras y de menos a más. Vacío si no se le puede decir.
    pub esfuerzos: Vec<String>,
    /// De los de antes, que ella misma aparta de su lista corta.
    pub antiguo: bool,
}

/// Una de las que se escriben con «/».
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OrdenDeIa {
    /// Sin la barra.
    pub nombre: String,
    pub detalle: String,
    /// Lo que se le escribe detrás, si pide algo.
    pub pide: String,
    /// Otros nombres con los que también se la llama.
    pub otros: Vec<String>,
    pub de: DeQuien,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeQuien {
    /// Está en la carpeta del proyecto.
    Proyecto,
    /// La ha puesto la persona, y vale para todos sus proyectos.
    Tuya,
    /// La trae la IA.
    #[default]
    Ia,
}

/// Un ayudante con nombre, al que se le puede encargar algo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Agente {
    pub nombre: String,
    pub detalle: String,
}

/// Una respuesta de las que da a elegir una IA que pregunta.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opcion {
    pub valor: String,
    pub nombre: String,
    pub detalle: String,
}

/// Cuánto se ha gastado de una de las ventanas del plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Limite {
    pub nombre: &'static str,
    /// De 0 a 1.
    pub usado: f32,
    /// Segundos desde 1970 en que se renueva.
    pub renueva: i64,
    /// Cuántos segundos dura entera.
    pub dura: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Permiso {
    pub id: String,
    pub herramienta: String,
    /// Lo que quiere hacer, tal cual: es lo que se enseña.
    pub entrada: Value,
    pub opciones: Vec<OpcionPermiso>,
    pub clase: ClasePermiso,
    /// El agente que lo pide, con el nombre que le da el motor. Si es la propia IA, no va.
    pub de: Option<String>,
    /// Lo que hay que saber antes de decir que sí, en frases.
    pub avisos: Vec<String>,
    /// De las que conviene pensarse: no se dice que sí con un toque cualquiera.
    pub delicado: bool,
    /// Lo que el motor necesita para contestar. No es cosa de la pantalla.
    pub para_contestar: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClasePermiso {
    /// ¿Le dejo hacer esto?
    Accion,
    /// La IA pregunta algo con respuestas para elegir.
    Preguntas(Vec<Pregunta>),
    /// Enseña su plan antes de empezar.
    Plan(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pregunta {
    pub texto: String,
    pub opciones: Vec<Opcion>,
    pub varias: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpcionPermiso {
    pub id: String,
    pub nombre: String,
    /// Todo lo que concede, si en el botón no cabe.
    pub detalle: String,
    pub clase: ClaseOpcion,
}

impl OpcionPermiso {
    pub fn nueva(id: &str, nombre: &str, clase: ClaseOpcion) -> Self {
        Self { id: id.into(), nombre: nombre.into(), detalle: String::new(), clase }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaseOpcion {
    Permitir,
    PermitirSiempre,
    Negar,
    NegarSiempre,
}

/// Lo que se le pide a una IA desde la pantalla.
#[derive(Debug, Clone)]
pub enum Orden {
    Mensaje {
        texto: String,
        imagenes: Vec<Imagen>,
    },
    /// Algo que se le escribe mientras trabaja, con el número que le pone Lup. Lo lee sin parar, en cuanto acaba el
    /// paso en el que está. Con `ya`, deja lo que hace.
    AMitad {
        id: String,
        texto: String,
        imagenes: Vec<Imagen>,
        ya: bool,
    },
    /// Que no lea uno de esos, si aún está a tiempo.
    Retira(String),
    Responder {
        permiso: Permiso,
        respuesta: Respuesta,
    },
    Interrumpir,
    /// Parar lo que tiene de fondo.
    PararFondo,
    /// Parar solo eso de lo que tiene en marcha aparte.
    ParaUno(String),
    /// Que resuma lo anterior y siga: así hace sitio.
    Resume,
    Modelo(String),
    Esfuerzo(String),
    Modo(String),
    /// Que se pueda seguir en el móvil, con ese nombre en su lista, o que deje de poderse.
    Movil(Option<String>),
    /// Cómo van sus conexiones, o algo con una de ellas.
    Conexiones(conexiones::Pide),
    /// Lo que tiene que perseguir hasta cumplirlo, si es de las que lo llevan por su cuenta, o que lo deje.
    Objetivo(Option<String>),
    /// Que proponga o no el mensaje siguiente, si al abrirla se le dijo que lo hiciera.
    Propone(bool),
}

#[derive(Debug, Clone)]
pub enum Respuesta {
    /// Una de las opciones que daba.
    Opcion(String),
    /// Las respuestas a sus preguntas, en el mismo orden.
    Respuestas(Vec<String>),
    /// Que no, y por qué.
    No(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Imagen {
    pub tipo: String,
    pub base64: String,
}

/// Si lee lo que se le escribe mientras trabaja. En el protocolo común, hasta que no acaba un mensaje no hay otro.
pub fn lee_a_mitad(ia: Ia) -> bool {
    matches!(ia, Ia::Claude | Ia::Codex)
}

/// Si, además, se le puede retirar o decir que lo lea ya.
pub fn suelta_lo_escrito(ia: Ia) -> bool {
    ia == Ia::Claude
}

/// La lengua de un motor: traduce en las dos direcciones. No toca procesos ni pantalla, así que se
/// prueba con líneas guardadas.
pub trait Lengua: Send {
    /// Lo primero que hay que decirle al arrancar.
    fn saludo(&mut self) -> Vec<Value>;
    /// Una línea suya: qué ha pasado y qué hay que contestarle ya.
    fn oye(&mut self, linea: &Value) -> (Vec<Suceso>, Vec<Value>);
    /// Algo que pide la persona.
    fn dice(&mut self, orden: Orden) -> Vec<Value>;
    /// Si ya atiende a lo que se le pide. Mientras se abre no puede parar nada.
    fn abierta(&self) -> bool;
    /// Si al cerrarla y abrirla otra vez se acuerda de lo hablado.
    fn sabe_volver(&self) -> bool {
        true
    }
    /// Lo que se le deja para contestar, si lo que se le pida ahora va a esperar a que lo haga.
    fn paciencia(&self) -> Option<Duration> {
        None
    }
    /// No ha contestado a tiempo: lo que esperaba sale igual.
    fn se_cansa(&mut self) -> (Vec<Suceso>, Vec<Value>) {
        (vec![], vec![])
    }
}

/// Cómo se arranca un motor.
#[derive(Debug, Clone)]
pub struct Arranque {
    pub programa: PathBuf,
    pub argumentos: Vec<String>,
    /// Lo que se le pone en su entorno.
    pub entorno: Vec<(&'static str, &'static str)>,
    /// Lo que cambia según con qué se paga. Las claves van aquí, que no se dejan imprimir.
    pub paga: Entorno,
    pub carpeta: PathBuf,
    /// El de la copia del proyecto en la que trabaja.
    pub puerto: Option<u16>,
}

/// Un motor en marcha. Al soltarlo se le cierra la entrada y acaba él solo.
pub struct Motor {
    lengua: Arc<Mutex<Box<dyn Lengua>>>,
    /// `None` es «ya está»: el hilo que oye también guarda una punta de este canal, así que soltar
    /// esta no basta para que se cierre.
    salida: mpsc::Sender<Option<Value>>,
    hijo: Arc<Mutex<Child>>,
    /// Él y todo lo que haya abierto.
    atadura: Arc<Atadura>,
}

impl Motor {
    pub fn arranca(
        arranque: &Arranque,
        lengua: Box<dyn Lengua>,
    ) -> anyhow::Result<(Self, smol::channel::Receiver<Suceso>)> {
        crate::confianza::comprueba(&arranque.carpeta)?;
        // Por aquí pasan todas, también las que se abren solo para preguntarles qué saben hacer.
        if let Some(porque) = clase::no_deja(clase::puerta::Pide::Explica) {
            anyhow::bail!(porque);
        }
        let mut orden = orden_sin_ventana(&arranque.programa);
        orden
            .args(&arranque.argumentos)
            .envs(arranque.entorno.iter().copied())
            .envs(crate::copias::puerto::entorno(arranque.puerto))
            .current_dir(&arranque.carpeta)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        arranque.paga.viste(&mut orden);
        let (mut hijo, atadura) = sistema::abre_atado(&mut orden)?;
        let entrada = hijo.stdin.take().expect("entrada pedida");
        let salida_hijo = hijo.stdout.take().expect("salida pedida");
        let errores = hijo.stderr.take().expect("errores pedidos");

        let hijo = Arc::new(Mutex::new(hijo));
        let lengua = Arc::new(Mutex::new(lengua));
        let (a_escribir, por_escribir) = mpsc::channel::<Option<Value>>();
        let (avisa, sucesos) = smol::channel::unbounded();

        std::thread::Builder::new().name("motor-escribe".into()).spawn({
            // Débil: el canal tiene que acabarse cuando acabe quien oye.
            let (lengua, avisa) = (lengua.clone(), avisa.downgrade());
            let avisa = move |suceso| {
                if let Some(avisa) = avisa.upgrade() {
                    avisa.send_blocking(suceso).ok();
                }
            };
            move || escribe(entrada, por_escribir, &lengua, avisa)
        })?;

        let ultimas = Arc::new(Mutex::new(VecDeque::<String>::new()));
        let lee_errores = std::thread::Builder::new().name("motor-errores".into()).spawn({
            let ultimas = ultimas.clone();
            move || {
                for linea in lineas(errores) {
                    let mut ultimas = ultimas.lock().unwrap();
                    if ultimas.len() == 12 {
                        ultimas.pop_front();
                    }
                    ultimas.push_back(linea);
                }
            }
        })?;

        for valor in lengua.lock().unwrap().saludo() {
            a_escribir.send(Some(valor)).ok();
        }

        std::thread::Builder::new().name("motor-oye".into()).spawn({
            let lengua = lengua.clone();
            // Débil: si se suelta el motor, el hilo de escribir tiene que acabar aunque este siga oyendo.
            let hijo = Arc::downgrade(&hijo);
            let a_escribir = a_escribir.clone();
            move || {
                let mut contesta = Some(a_escribir);
                for linea in lineas(salida_hijo) {
                    let Ok(valor) = serde_json::from_str::<Value>(&linea) else {
                        continue;
                    };
                    // Sin soltarla: lo que pida la persona a la vez tiene que salir detrás.
                    let mut lengua = lengua.lock().unwrap();
                    let (nuevos, respuestas) = lengua.oye(&valor);
                    for respuesta in respuestas {
                        if let Some(contesta) = &contesta {
                            contesta.send(Some(respuesta)).ok();
                        }
                    }
                    drop(lengua);
                    for suceso in nuevos {
                        if avisa.send_blocking(suceso).is_err() {
                            contesta = None;
                            break;
                        }
                    }
                    if contesta.is_none() {
                        return;
                    }
                }
                lee_errores.join().ok();
                let bien = hijo
                    .upgrade()
                    .and_then(|hijo| hijo.lock().unwrap().wait().ok())
                    .is_none_or(|estado| estado.success());
                let dicho = ultimas.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n");
                let error = (!bien).then(|| {
                    if dicho.trim().is_empty() {
                        t!("Se ha cerrado sin decir por qué.").to_string()
                    } else {
                        dicho
                    }
                });
                avisa.send_blocking(Suceso::Cerrado(error)).ok();
            }
        })?;

        Ok((
            Self {
                lengua,
                salida: a_escribir,
                hijo,
                atadura: Arc::new(atadura),
            },
            sucesos,
        ))
    }

    pub fn dice(&self, orden: Orden) {
        for valor in self.lengua.lock().unwrap().dice(orden) {
            self.salida.send(Some(valor)).ok();
        }
    }

    pub fn abierta(&self) -> bool {
        self.lengua.lock().unwrap().abierta()
    }

    pub fn sabe_volver(&self) -> bool {
        self.lengua.lock().unwrap().sabe_volver()
    }

    /// Su número de proceso. Nada, si justo se está cerrando.
    pub fn pid(&self) -> Option<u32> {
        self.hijo.try_lock().ok().map(|hijo| hijo.id())
    }
}

impl Drop for Motor {
    fn drop(&mut self) {
        // Quedarse sin entrada es su forma de saber que ha acabado. Si no se va por su pie, se le cierra.
        self.salida.send(None).ok();
        let (hijo, atadura) = (self.hijo.clone(), self.atadura.clone());
        std::thread::spawn(move || {
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                match hijo.try_lock().map(|mut hijo| hijo.try_wait()) {
                    Ok(Ok(Some(_))) => return,
                    _ => continue,
                }
            }
            // Muchas IA se abren a través de otros programas: cerrar solo el primero las dejaría en marcha.
            atadura.corta();
        });
    }
}

/// Le escribe a la IA lo que va saliendo, hasta que se suelta el motor. Lleva también el reloj de lo que se le deja
/// para contestar a un cambio.
fn escribe(
    mut entrada: impl Write,
    por_escribir: mpsc::Receiver<Option<Value>>,
    lengua: &Mutex<Box<dyn Lengua>>,
    avisa: impl Fn(Suceso),
) {
    loop {
        let paciencia = lengua.lock().unwrap().paciencia();
        let salen = match por_escribir.recv_timeout(paciencia.unwrap_or(Duration::MAX)) {
            Ok(Some(valor)) => vec![valor],
            // Contestó a tiempo y no había nada más que mandarle.
            Err(mpsc::RecvTimeoutError::Timeout) if lengua.lock().unwrap().paciencia().is_none() => continue,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let (sucesos, salen) = lengua.lock().unwrap().se_cansa();
                sucesos.into_iter().for_each(&avisa);
                salen
            }
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        for valor in salen {
            let linea = format!("{valor}\n");
            if entrada.write_all(linea.as_bytes()).is_err() || entrada.flush().is_err() {
                return;
            }
        }
    }
}

fn lineas(lee: impl Read) -> impl Iterator<Item = String> {
    // Sin exigir UTF-8 perfecto: una línea rara no puede tirar la conversación entera.
    let mut lee = BufReader::with_capacity(1 << 16, lee);
    std::iter::from_fn(move || {
        let mut bruto = Vec::new();
        match lee.read_until(b'\n', &mut bruto) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(String::from_utf8_lossy(&bruto).trim_end().to_string()),
        }
    })
}

/// Un programa que no abre una ventana negra y que no cree que está dentro de otra IA.
pub fn orden_sin_ventana(programa: &Path) -> Command {
    let mut orden = Command::new(programa);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        orden.creation_flags(CREATE_NO_WINDOW);
    }
    for (nombre, _) in std::env::vars() {
        if es_de_otra_sesion(&nombre) {
            orden.env_remove(nombre);
        }
    }
    orden
}

/// Claude Code no arranca bien si ve que ya está dentro de otro Claude Code.
pub fn es_de_otra_sesion(nombre: &str) -> bool {
    nombre == "CLAUDECODE" || nombre.starts_with("CLAUDE_CODE_") || nombre == "CLAUDE_PID"
}

pub(crate) fn texto<'a>(valor: &'a Value, clave: &str) -> &'a str {
    valor.get(clave).and_then(Value::as_str).unwrap_or_default()
}

/// Las que haya en una lista de textos.
pub fn textos(valor: &Value) -> Vec<String> {
    valor.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect()
}

const FUERA: &str = "Está fuera de la carpeta de este proyecto.";

/// Si una ruta cae fuera de la carpeta del proyecto. Solo mira cómo está escrita, sin ir al disco.
fn cae_fuera(ruta: &str, carpeta: &str) -> bool {
    fn partes(ruta: &str) -> Vec<String> {
        let mut partes: Vec<String> = vec![];
        for parte in ruta.trim_start_matches(r"\\?\").split(['/', '\\']) {
            match parte {
                "" | "." => {}
                ".." => drop(partes.pop()),
                _ => partes.push(parte.to_lowercase()),
            }
        }
        partes
    }
    let suelta = !Path::new(ruta).is_absolute() && !ruta.starts_with(['/', '\\', '~']);
    let entera = if suelta { format!("{carpeta}/{ruta}") } else { ruta.to_string() };
    !partes(&entera).starts_with(&partes(carpeta))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// La de un programa que ni escucha ni cuenta nada.
    struct Muda;

    impl Lengua for Muda {
        fn abierta(&self) -> bool {
            false
        }
        fn saludo(&mut self) -> Vec<Value> {
            vec![]
        }
        fn oye(&mut self, _: &Value) -> (Vec<Suceso>, Vec<Value>) {
            (vec![], vec![])
        }
        fn dice(&mut self, _: Orden) -> Vec<Value> {
            vec![]
        }
    }

    #[test]
    fn soltar_un_motor_que_no_se_va_cierra_tambien_lo_que_hay_detras() {
        // A ninguno le importa quedarse sin entrada.
        let arranque = Arranque {
            programa: "cmd".into(),
            // Como las que vienen con npm: uno que abre a otro que abre al de verdad.
            argumentos: ["/c", "cmd", "/c", "ping", "-n", "60", "127.0.0.1"].map(String::from).to_vec(),
            entorno: vec![],
            paga: Default::default(),
            carpeta: std::env::temp_dir(),
            puerto: None,
        };
        let (motor, _sucesos) = Motor::arranca(&arranque, Box::new(Muda)).unwrap();
        let suyo = motor.hijo.lock().unwrap().id();
        let hasta_que = |se_cumple: &dyn Fn() -> bool| {
            (0..100).any(|_| se_cumple() || { std::thread::sleep(Duration::from_millis(50)); false })
        };
        let detras = || {
            let suyos = sistema::hijos(suyo).into_iter().flat_map(|hijo| sistema::hijos(hijo.pid));
            suyos.into_iter().find(|nieto| nieto.programa.eq_ignore_ascii_case("ping.exe"))
        };
        assert!(hasta_que(&|| detras().is_some()));
        let detras = detras().unwrap().pid;
        drop(motor);
        assert!(hasta_que(&|| sistema::nacio(suyo).is_none() && sistema::nacio(detras).is_none()));
    }

    /// La de uno que no contesta a un cambio, con algo esperando detrás.
    struct Pendiente(bool);

    impl Lengua for Pendiente {
        fn abierta(&self) -> bool {
            true
        }
        fn saludo(&mut self) -> Vec<Value> {
            vec![]
        }
        fn oye(&mut self, _: &Value) -> (Vec<Suceso>, Vec<Value>) {
            (vec![], vec![])
        }
        fn dice(&mut self, _: Orden) -> Vec<Value> {
            vec![]
        }
        fn paciencia(&self) -> Option<Duration> {
            self.0.then_some(Duration::from_millis(20))
        }
        fn se_cansa(&mut self) -> (Vec<Suceso>, Vec<Value>) {
            self.0 = false;
            (vec![Suceso::FinTexto], vec!["lo que esperaba".into()])
        }
    }

    #[test]
    fn si_no_contesta_a_tiempo_sale_lo_que_esperaba() {
        let (manda, por_escribir) = mpsc::channel();
        let (avisa, sucesos) = mpsc::channel();
        let lengua: Mutex<Box<dyn Lengua>> = Mutex::new(Box::new(Pendiente(true)));
        let mut escrito = vec![];
        let dicho = std::thread::scope(|hilos| {
            hilos.spawn(|| escribe(&mut escrito, por_escribir, &lengua, |suceso| avisa.send(suceso).unwrap()));
            let dicho = sucesos.recv_timeout(Duration::from_secs(2));
            manda.send(None).unwrap();
            dicho
        });
        assert_eq!(dicho, Ok(Suceso::FinTexto));
        assert_eq!(String::from_utf8(escrito).unwrap(), "\"lo que esperaba\"\n");
    }

    #[test]
    fn lo_que_dice_a_trozos_se_junta_y_lo_vacio_no_borra() {
        let modelos = vec![Modelo { valor: "m".into(), ..Default::default() }];
        let ordenes = vec![OrdenDeIa { nombre: "o".into(), ..Default::default() }];
        let mut sabe = Capacidades { modelos: modelos.clone(), ..Default::default() };
        sabe.junta(Capacidades { ordenes: ordenes.clone(), ..Default::default() });
        assert_eq!((&sabe.modelos, &sabe.ordenes), (&modelos, &ordenes));
        let de_siempre = Some(DeSiempre { modelo: "m".into(), esfuerzo: None });
        sabe.junta(Capacidades { de_siempre: de_siempre.clone(), ..Default::default() });
        // Si dice otras, valen las nuevas.
        sabe.junta(Capacidades { ordenes: vec![OrdenDeIa::default()], ..Default::default() });
        assert_eq!(sabe.de_siempre, de_siempre);
        assert_eq!((&sabe.modelos, sabe.ordenes.len()), (&modelos, 1));
        assert_eq!(sabe.ordenes[0].nombre, "");
    }

    #[test]
    fn sabe_si_una_ruta_cae_fuera_del_proyecto() {
        let fuera = |ruta| cae_fuera(ruta, r"C:\casa\web");
        for dentro in ["a.rs", "src/a.rs", r"C:\casa\web\a.rs", "c:/CASA/web", r"\\?\C:\casa\web\a.rs", "src/../a.rs"] {
            assert!(!fuera(dentro), "{dentro}");
        }
        for si in [r"C:\casa\webs\a.rs", "../a.rs", "src/../../a.rs", r"C:\Windows\a.dll", "~/.ssh/id", "/etc/hosts", r"D:\casa\web\a.rs"] {
            assert!(fuera(si), "{si}");
        }
    }
}
