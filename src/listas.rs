//! Lo que cada IA sabe hacer en cada carpeta: se recuerda, para tenerlo antes de empezar un hilo.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{App, AppContext as _, BackgroundExecutor, Global, TaskExt as _};
use serde::{Deserialize, Serialize};

use crate::claves::{Claves, Entorno};
use crate::copias::Copias;
use crate::guardado::{self, Lectura};
use crate::cuentas::Cuentas;
use crate::ias::{Habla, Ia, Instaladas};
use crate::motor::acp::Acp;
use crate::motor::claude::{self, Claude};
use crate::motor::codex::Codex;
use crate::motor::{Arranque, Capacidades, FALTA_ENTRAR, Lengua, Motor, Suceso};
use crate::piezas::ahora;

/// Lo que se espera a que una IA diga lo suyo. Suele tardar un segundo.
const PACIENCIA: Duration = Duration::from_secs(30);

/// Quién y en qué carpeta: las órdenes y los agentes cambian de un proyecto a otro.
type Quien = (Ia, PathBuf);

/// En una copia del proyecto sabe hacer lo mismo que en él: se pregunta y se recuerda una vez para todas.
fn quien(ia: Ia, carpeta: &Path, cx: &App) -> Quien {
    (ia, Copias::proyecto_de(carpeta, cx).to_path_buf())
}

#[derive(Default)]
pub struct Listas {
    sabidas: HashMap<Quien, Arc<Capacidades>>,
    /// Las que ya se han traído del disco, y si además se han preguntado: una vez por carpeta y no más.
    pedidas: HashMap<Quien, bool>,
    /// A las que se les está preguntando ahora mismo.
    preguntando: HashSet<Quien>,
}

impl Global for Listas {}

impl Listas {
    /// Lo último que se sabe. `None` si esa IA aún no ha dicho nada en esa carpeta.
    pub fn de(ia: Ia, carpeta: &Path, cx: &App) -> Option<Arc<Capacidades>> {
        cx.try_global::<Self>()?.sabidas.get(&quien(ia, carpeta, cx)).cloned()
    }

    /// Lo que acaba de decir un hilo. Se guarda para la próxima vez.
    pub fn apunta(ia: Ia, carpeta: &Path, dice: Capacidades, cx: &mut App) {
        let quien = quien(ia, carpeta, cx);
        let sabe = cx.default_global::<Self>().sabidas.entry(quien.clone()).or_default();
        Arc::make_mut(sabe).junta(dice);
        let sabe = sabe.clone();
        let programa = Instaladas::de(ia, cx).map(|esta| esta.programa);
        let claves = Claves::huella(ia, None, cx);
        cx.background_spawn(async move {
            let guardada = Guardada {
                carpeta: quien.1.clone(),
                cuando: ahora(),
                programa: programa.as_deref().and_then(de_cuando),
                claves,
                version: VERSION,
                sabe: Arc::unwrap_or_clone(sabe),
            };
            guarda(&guardado::sitio(), quien.0, &guardada)
        })
        .detach_and_log_err(cx);
    }

    /// Trae lo que dijo la última vez, sin preguntarle: un hilo ya lo dice él al arrancar.
    pub fn recuerda(ia: Ia, carpeta: &Path, cx: &mut App) {
        Self::trae(quien(ia, carpeta, cx), false, cx);
    }

    /// Trae lo que dijo la última vez y, si no hay, ya es viejo o su programa ha cambiado, se le pregunta por detrás. A
    /// las que no son Claude, solo si se está mirando su lista: preguntarles es abrirlas en esa carpeta.
    pub fn pide(ia: Ia, carpeta: &Path, mirando: bool, cx: &mut App) {
        // Mientras no se sepa dónde está el programa no se puede preguntar: ya se pedirá otra vez.
        if Instaladas::se_sabe(cx) {
            Self::trae(quien(ia, carpeta, cx), ia == Ia::Claude || mirando, cx);
        }
    }

    /// Lo pide la persona: se le pregunta aunque antes no contestara.
    pub fn pregunta(ia: Ia, carpeta: &Path, cx: &mut App) {
        if !Self::preguntando(ia, carpeta, cx) {
            let quien = quien(ia, carpeta, cx);
            cx.default_global::<Self>().pedidas.remove(&quien);
        }
        Self::pide(ia, carpeta, true, cx);
    }

    pub fn preguntando(ia: Ia, carpeta: &Path, cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|listas| listas.preguntando.contains(&quien(ia, carpeta, cx)))
    }

    /// Se ha entrado con otra cuenta o se ha puesto al día: puede tener otros modelos, y hay que volver a preguntarle.
    pub fn ha_cambiado(ia: Ia, cx: &mut App) {
        cx.default_global::<Self>().pedidas.retain(|quien, _| quien.0 != ia);
    }

    /// Se ha puesto o quitado una clave de las que usa.
    pub fn con_otras_claves(ia: Ia, cx: &mut App) {
        Self::ha_cambiado(ia, cx);
        let sabidas = cx.default_global::<Self>().sabidas.iter_mut().filter(|(quien, _)| quien.0 == ia);
        sabidas.for_each(|(_, sabe)| Arc::make_mut(sabe).de_siempre = None);
    }

    fn trae(quien: Quien, preguntando: bool, cx: &mut App) {
        let antes = cx.try_global::<Self>().and_then(|listas| listas.pedidas.get(&quien).copied());
        if antes.is_some_and(|preguntada| preguntada || !preguntando) {
            return;
        }
        cx.default_global::<Self>().pedidas.insert(quien.clone(), preguntando);
        let programa = Instaladas::de(quien.0, cx).map(|esta| esta.programa);
        if preguntando && programa.is_some() {
            cx.default_global::<Self>().preguntando.insert(quien.clone());
        }
        // Con otras claves puestas, sus modelos son otros.
        let claves = Claves::huella(quien.0, None, cx);
        // Como se va a abrir después: si no, diría que se paga con una clave que Lup no le va a dejar usar.
        let paga = Claves::que_lleva(quien.0, None, None, cx).unwrap_or_default().paga;
        let lee = cx.background_spawn({
            let (quien, programa) = (quien.clone(), programa.clone());
            async move { (lee(&guardado::sitio(), &quien), programa.as_deref().and_then(de_cuando)) }
        });
        cx.spawn(async move |cx| {
            let (de_antes, el_de_ahora) = lee.await;
            let vale = de_antes.as_ref().is_some_and(|guardada| guardada.vale(el_de_ahora, &claves, ahora()));
            if let Some(guardada) = de_antes {
                // Si mientras tanto lo ha dicho un hilo, lo suyo es más nuevo.
                cx.update(|cx| {
                    let sabidas = &mut cx.default_global::<Self>().sabidas;
                    sabidas.entry(quien.clone()).or_insert_with(|| Arc::new(guardada.con(&claves)));
                });
            }
            let Some(programa) = programa.filter(|_| preguntando) else { return };
            let dice = if vale {
                None
            } else {
                let pregunta = pregunta(quien.0, programa, paga, quien.1.clone(), cx.background_executor().clone());
                cx.background_spawn(pregunta).await
            };
            cx.update(|cx| {
                cx.default_global::<Self>().preguntando.remove(&quien);
                match dice {
                    Some(Ok(sabe)) => Self::apunta(quien.0, &quien.1, sabe, cx),
                    Some(Err(FaltaEntrar)) => {
                        Self::ha_cambiado(quien.0, cx);
                        Cuentas::ha_dicho(quien.0, false, cx);
                    }
                    None => {}
                }
            });
        })
        .detach();
    }
}

/// No lo dice porque no se ha entrado con ninguna cuenta.
#[derive(Debug, PartialEq)]
struct FaltaEntrar;

/// Arranca una IA solo para que diga lo que sabe hacer, y la suelta. No gasta. Claude, además, no deja una conversación
/// a medias ni pone en marcha nada de lo que la persona tenga para cuando empieza una.
async fn pregunta(
    ia: Ia,
    programa: PathBuf,
    paga: Entorno,
    carpeta: PathBuf,
    reloj: BackgroundExecutor,
) -> Option<Result<Capacidades, FaltaEntrar>> {
    let donde = carpeta.to_string_lossy();
    let (argumentos, lengua): (Vec<String>, Box<dyn Lengua>) = match ia.ficha().habla {
        Habla::Claude => {
            let mut argumentos = claude::argumentos(None, None, None, "default");
            let calladito =
                ["--no-session-persistence", "--strict-mcp-config", "--settings", r#"{"disableAllHooks":true}"#];
            argumentos.extend(calladito.map(String::from));
            (argumentos, Box::new(Claude::default()))
        }
        Habla::Codex => (vec!["app-server".into()], Box::new(Codex::nueva(&donde, None, None, "default"))),
        Habla::Comun(suyos) => (suyos.iter().map(ToString::to_string).collect(), Box::new(Acp::nueva(&donde, None))),
        Habla::SoloTerminal => return None,
    };
    let arranque = Arranque { programa, argumentos, entorno: vec![], paga, carpeta: carpeta.clone() };
    let (_motor, sucesos) = Motor::arranca(&arranque, lengua).ok()?;
    let dice = async {
        let mut sabe = Capacidades::default();
        loop {
            match sucesos.recv().await.ok()? {
                Suceso::Lista(dice) => sabe.junta(dice),
                // Las demás lo van diciendo a trozos hasta que su conversación está abierta.
                Suceso::Sesion(_) => {}
                Suceso::Cerrado(Some(error)) if error == FALTA_ENTRAR => return Some(Err(FaltaEntrar)),
                Suceso::Cerrado(_) => return None,
                _ => continue,
            }
            let entera = !sabe.modelos.is_empty() && (ia == Ia::Claude || sabe.de_siempre.is_some());
            if entera {
                return Some(Ok(sabe));
            }
        }
    };
    let se_cansa = async {
        reloj.timer(PACIENCIA).await;
        None
    };
    smol::future::or(dice, se_cansa).await
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Guardada {
    carpeta: PathBuf,
    /// Segundos desde 1970 de cuando lo dijo.
    cuando: u64,
    /// De cuándo era su programa. Al ponerlo al día, lo que dijo ya no vale: puede traer modelos nuevos.
    #[serde(default)]
    programa: Option<u64>,
    /// Qué proveedores había puestos, si le importa.
    #[serde(default)]
    claves: String,
    /// Cómo lo entendía el Lup que lo guardó. Sin decirlo, es de antes de que se apuntara.
    #[serde(default)]
    version: u32,
    sabe: Capacidades,
}

/// Se sube cuando lo que guardó un Lup de antes ya no se entiende igual.
const VERSION: u32 = 2;

impl Guardada {
    /// Con otros proveedores puestos puede empezar con otro modelo, y ese puede que cobre: hasta que lo diga, no se sabe.
    fn con(self, claves: &str) -> Capacidades {
        let iguales = self.claves == claves;
        Capacidades { de_siempre: self.sabe.de_siempre.filter(|_| iguales), ..self.sabe }
    }

    fn vale(&self, programa: Option<u64>, claves: &str, ahora: u64) -> bool {
        let de_ahora = self.version == VERSION && es_de_hoy(self.cuando, ahora);
        de_ahora && self.programa == programa && self.claves == claves && !self.sabe.modelos.is_empty()
    }

    /// Antes se apuntaba en todos los modelos lo que solo decía del que estaba puesto. Eso se olvida: ya lo dirá.
    fn al_dia(mut self, ia: Ia) -> Self {
        if self.version == 0 && matches!(ia.ficha().habla, Habla::Comun(_)) {
            for modelo in &mut self.sabe.modelos {
                (modelo.esfuerzos, modelo.sin_abrir) = (vec![], true);
            }
        }
        self
    }
}

/// Cuándo se puso ese programa.
fn de_cuando(programa: &Path) -> Option<u64> {
    let cambio = std::fs::metadata(programa).ok()?.modified().ok()?;
    Some(cambio.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
}

fn es_de_hoy(cuando: u64, ahora: u64) -> bool {
    const UN_DIA: u64 = 24 * 60 * 60;
    ahora.checked_sub(cuando).is_some_and(|hace| hace < UN_DIA)
}

/// Un archivo por IA y carpeta. La carpeta va en el nombre como un número: entera no cabría.
fn ruta(sitio: &Path, (ia, carpeta): &Quien) -> PathBuf {
    let huella = carpeta.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |huella, byte| {
        (huella ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    sitio.join("listas").join(format!("{}-{huella:016x}.json", ia.ficha().programa))
}

fn guarda(sitio: &Path, ia: Ia, guardada: &Guardada) -> anyhow::Result<()> {
    guardado::escribe_json(&ruta(sitio, &(ia, guardada.carpeta.clone())), guardada)
}

fn lee(sitio: &Path, quien: &Quien) -> Option<Guardada> {
    match guardado::lee_json::<Guardada>(&ruta(sitio, quien)) {
        Lectura::Bien(guardada) if guardada.carpeta == quien.1 => Some(guardada.al_dia(quien.0)),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::motor::{Agente, DeQuien, DeSiempre, Modelo, OrdenDeIa};

    fn sabe(orden: &str) -> Capacidades {
        let orden = OrdenDeIa { nombre: orden.into(), de: DeQuien::Proyecto, ..Default::default() };
        Capacidades { ordenes: vec![orden], agentes: vec![Agente::default()], ..Default::default() }
    }

    #[test]
    fn cada_ia_y_cada_carpeta_recuerda_lo_suyo() {
        let sitio = std::env::temp_dir().join(format!("lup-listas-{}", std::process::id()));
        let (una, otra, otra_ia) = (
            (Ia::Claude, PathBuf::from("C:\\ñu")),
            (Ia::Claude, PathBuf::from("C:\\pan")),
            (Ia::Gemini, PathBuf::from("C:\\ñu")),
        );
        assert_eq!(lee(&sitio, &una), None);
        let dicho = |quien: &Quien, orden: &str, cuando| {
            Guardada { carpeta: quien.1.clone(), cuando, programa: Some(1), claves: String::new(), version: VERSION, sabe: sabe(orden) }
        };
        guarda(&sitio, una.0, &dicho(&una, "de-una", 7)).unwrap();
        guarda(&sitio, otra.0, &dicho(&otra, "de-otra", 8)).unwrap();
        guarda(&sitio, otra.0, &dicho(&otra, "nueva", 9)).unwrap();
        assert_eq!(lee(&sitio, &una), Some(dicho(&una, "de-una", 7)));
        assert_eq!(lee(&sitio, &otra).map(|guardada| (guardada.cuando, guardada.sabe)), Some((9, sabe("nueva"))));
        assert_eq!(lee(&sitio, &otra_ia), None);
        // Una rota es como no tenerla.
        std::fs::write(ruta(&sitio, &una), "{a medias").unwrap();
        assert_eq!(lee(&sitio, &una), None);
        std::fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn al_poner_al_dia_el_programa_lo_que_dijo_ya_no_vale() {
        let con_modelos = Capacidades { modelos: vec![Default::default()], ..sabe("una") };
        let dicho = Guardada { carpeta: "C:\\pan".into(), cuando: 1_000, programa: Some(50), claves: "groq".into(), version: VERSION, sabe: con_modelos };
        assert!(dicho.vale(Some(50), "groq", 1_100));
        assert!(!dicho.vale(Some(51), "groq", 1_100), "con el programa cambiado se le vuelve a preguntar");
        assert!(!dicho.vale(Some(50), "groq mistral", 1_100), "y con otro proveedor puesto, también");
        // Lo que guardó un Lup de antes no dice de cuándo era.
        assert!(!Guardada { programa: None, ..dicho }.vale(Some(50), "groq", 1_100));
        // Y sin modelos no hay nada que dar por bueno.
        let vacia = Guardada { carpeta: "C:\\pan".into(), cuando: 1_000, programa: Some(50), claves: String::new(), version: VERSION, sabe: sabe("una") };
        assert!(!vacia.vale(Some(50), "", 1_100));
    }

    #[test]
    fn con_otras_claves_puestas_no_se_sabe_cual_es_el_de_siempre() {
        let con_uno = Capacidades { de_siempre: Some(DeSiempre { modelo: "m".into(), esfuerzo: None }), ..sabe("una") };
        let dicho = |claves: &str| Guardada { carpeta: "C:\\pan".into(), cuando: 1, programa: None, claves: claves.into(), version: VERSION, sabe: con_uno.clone() };
        assert_eq!(dicho("groq").con("groq"), con_uno);
        assert_eq!(dicho("groq").con("groq mistral"), sabe("una"));
    }

    #[test]
    fn lo_que_guardo_un_lup_de_antes_no_dice_cuanto_piensa_cada_modelo() {
        let sitio = std::env::temp_dir().join(format!("lup-listas-de-antes-{}", std::process::id()));
        let de = |ia: Ia| {
            // Tal como lo dejaba: sin versión, y con lo del que estaba puesto apuntado en los dos.
            let modelo = |valor: &str| serde_json::json!({"valor": valor, "nombre": valor, "detalle": "", "esfuerzos": ["low", "high"], "antiguo": false});
            let sabe = serde_json::json!({"modelos": [modelo("grande"), modelo("rapido")]});
            let quien = (ia, PathBuf::from("C:\\pan"));
            let dicho = serde_json::json!({"carpeta": quien.1, "cuando": 1_000, "programa": 50, "claves": "", "sabe": sabe});
            guardado::escribe_json(&ruta(&sitio, &quien), &dicho).unwrap();
            lee(&sitio, &quien).unwrap()
        };
        let de_opencode = de(Ia::OpenCode);
        assert!(!de_opencode.vale(Some(50), "", 1_100), "se le vuelve a preguntar");
        assert!(de_opencode.sabe.modelos.iter().all(|modelo| modelo.sin_abrir && modelo.esfuerzos.is_empty()));
        // Al preguntarle, no vuelve lo de antes.
        let mut sabe = de_opencode.sabe;
        let modelo = |valor: &str, sin_abrir| Modelo { valor: valor.into(), sin_abrir, ..Default::default() };
        sabe.junta(Capacidades { modelos: vec![modelo("grande", false), modelo("rapido", true)], ..Default::default() });
        assert_eq!(sabe.modelos, [modelo("grande", false), modelo("rapido", true)]);
        // Claude sí lo dice de cada uno.
        assert!(de(Ia::Claude).sabe.modelos.iter().all(|modelo| !modelo.sin_abrir && modelo.esfuerzos.len() == 2));
        std::fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn vale_un_dia() {
        assert!(es_de_hoy(1_000, 1_000));
        assert!(es_de_hoy(1_000, 87_399));
        assert!(!es_de_hoy(1_000, 87_400));
        // Si han atrasado el reloj, no se sabe de cuándo es.
        assert!(!es_de_hoy(1_000, 900));
    }
}
