//! Usar cualquier proveedor con tu propia clave: los que ha puesto la persona, con qué se paga cada hilo y qué se le
//! da a cada programa.
//!
//! Lo que no puede pasar es que alguien pague sin querer. Por eso lo normal es siempre la suscripción, una clave solo
//! se usa si se ha elegido, y mientras se usa se ve.

mod almacen;
mod catalogo;
mod clave;
mod conocidos;
mod direccion;
mod entorno;
mod lista;
mod panel;
mod pide;
mod proveedor;
mod prueba;
mod red;
mod surtido;

pub use entorno::Entorno;
pub use lista::{Suyo, con_coma, precio_corto};
/// Lo de dentro, sin título ni velo, para meterlo en otra ventana.
#[allow(unused_imports)]
pub use panel::Contenido as ContenidoDeClaves;
pub use panel::{AvisoClaves, VentanaDeClaves};
pub use pide::{Contestado, Elegido, pregunta};
pub use proveedor::Proveedor;
pub use surtido::{para_el_lobo, unos_cuantos};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{App, AppContext as _, BorrowAppContext as _, Global, TaskExt as _};

use crate::guardado::{self, Lectura};
use crate::ias::Ia;
use crate::listas::Listas;
use crate::motor::Capacidades;
use clave::Clave;
use conocidos::{CONOCIDOS, Suya, conocido};
use entorno::{claude_con, claude_de_siempre, codex_con, en_windows, la_de_windows, opencode_con};

/// En un hilo, que se paga con la clave que la persona tiene en las variables de Windows, y no con una puesta en Lup.
pub const LA_DE_WINDOWS: &str = "windows";

/// Un proveedor de los que ha puesto la persona.
#[derive(Debug, Clone, PartialEq)]
pub struct Puesto {
    pub proveedor: Proveedor,
    /// «••••1234». `None` si no lleva, o si la ha quitado alguien desde Windows.
    pub tapada: Option<String>,
    pub modelos: Arc<Vec<Suyo>>,
}

impl Puesto {
    pub fn listo(&self) -> bool {
        self.tapada.is_some() || !self.proveedor.necesita_clave()
    }

    /// Cómo se va con él desde esa IA, si se puede.
    fn suya(&self, ia: Ia) -> Option<Suya> {
        let conocido = self.proveedor.conocido()?;
        match ia {
            Ia::Claude => conocido.claude,
            Ia::Codex => conocido.codex,
            _ => None,
        }
    }

    /// Sin clave corre en el ordenador de la persona, y eso no lo cobra nadie.
    fn cobra(&self) -> bool {
        self.tapada.is_some()
    }
}

/// Una manera de pagar un hilo, para elegirla.
#[derive(Debug, Clone, PartialEq)]
pub struct Forma {
    /// `None` es la cuenta de la persona.
    pub clave_de: Option<String>,
    pub nombre: String,
    pub detalle: String,
    pub cobra: bool,
}

/// Quién cobra lo que se le pida a un modelo, para decirlo donde se elige.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cobro {
    /// Va con la cuenta de la persona.
    Cuenta,
    PorUso,
    Gratis,
    /// Corre en su ordenador.
    EnCasa,
    /// Va con algo que se puso fuera de Lup, y no se sabe con qué. Mejor avisar de más.
    PuedeCobrar,
    /// Su IA lo dirá al contestar, y aún no ha contestado.
    NoSeSabe,
}

impl Cobro {
    /// Si a alguien le puede costar dinero, aparte de lo que ya paga por su cuenta.
    pub fn puede_costar(self) -> bool {
        matches!(self, Self::PorUso | Self::PuedeCobrar)
    }

    /// «OpenCode · Por uso»: con quién se empieza donde no se ve el modelo. Que cobra se sabe antes de mandar nada.
    pub fn con_quien(self, ia: Ia) -> String {
        if self.puede_costar() { format!("{} · {}", ia.nombre(), self.dicho()) } else { ia.nombre().into() }
    }

    /// Lo que se lee a la derecha. De lo que corre en casa no hay nada que decir.
    pub fn dicho(self) -> &'static str {
        match self {
            Self::Cuenta => "Tu cuenta",
            Self::PorUso => "Por uso",
            Self::Gratis => "Gratis",
            Self::EnCasa | Self::NoSeSabe => "",
            Self::PuedeCobrar => "Puede cobrar",
        }
    }
}

/// Lo que cambia al abrir una IA según con qué se paga.
#[derive(Debug, Default, PartialEq)]
pub struct Lleva {
    pub paga: Entorno,
    /// Lo que va delante de sus argumentos.
    pub delante: Vec<String>,
    /// Con cuál se abre, si no puede ser el suyo de siempre.
    pub modelo: Option<String>,
}

#[derive(Default)]
pub struct Claves {
    puestos: Vec<Puesto>,
}

impl Global for Claves {}

/// Los modelos que dijo tener cada uno la última vez que se probó.
fn ruta_de_los_modelos(sitio: &Path) -> PathBuf {
    sitio.join("claves").join("modelos.json")
}

impl Claves {
    /// Al abrir Lup, con lo que haya apuntado en su memoria. De cada clave solo se mira cómo acaba.
    pub fn abre(proveedores: &[Proveedor], cx: &mut App) {
        let mut modelos: BTreeMap<String, Vec<Suyo>> = match proveedores.is_empty() {
            true => BTreeMap::new(),
            false => match guardado::lee_json(&ruta_de_los_modelos(&guardado::sitio())) {
                Lectura::Bien(modelos) => modelos,
                _ => BTreeMap::new(),
            },
        };
        let puesto = |proveedor: &Proveedor| Puesto {
            tapada: almacen::lee(&proveedor.id).map(|clave| clave.tapada()),
            modelos: Arc::new(modelos.remove(&proveedor.id).unwrap_or_default()),
            proveedor: proveedor.clone(),
        };
        let puestos = proveedores.iter().map(puesto).collect();
        cx.set_global(Self { puestos });
    }

    pub fn puestos(cx: &App) -> &[Puesto] {
        cx.try_global::<Self>().map_or(&[], |claves| &claves.puestos)
    }

    pub fn de<'a>(id: &str, cx: &'a App) -> Option<&'a Puesto> {
        Self::puestos(cx).iter().find(|puesto| puesto.proveedor.id == id)
    }

    /// Lo que se apunta en la memoria de Lup: cuáles hay, sin sus claves.
    pub fn apuntados(cx: &App) -> Vec<Proveedor> {
        Self::puestos(cx).iter().map(|puesto| puesto.proveedor.clone()).collect()
    }

    /// Lo pone, o le cambia la clave si ya estaba. Sin `clave` nueva se queda con la que tuviera.
    fn pon(proveedor: Proveedor, clave: Option<&Clave>, modelos: Option<Vec<Suyo>>, cx: &mut App) -> Result<(), String> {
        if let Some(otro) = Self::puestos(cx).iter().find(|puesto| es_la_misma(&puesto.proveedor, &proveedor)) {
            let (otro, este) = (&otro.proveedor.nombre, &proveedor.nombre);
            return Err(format!("{este} y {otro} usan la misma clave, y OpenCode ya la tiene por {otro}. Quita ese si prefieres este."));
        }
        if let Some(clave) = clave {
            almacen::guarda(&proveedor.id, clave)?;
        }
        cx.default_global::<Self>();
        cx.update_global(|claves: &mut Self, _| {
            let ya = claves.puestos.iter().position(|puesto| puesto.proveedor.id == proveedor.id);
            let antes = ya.map(|ya| claves.puestos.remove(ya));
            let (tenia, sabia) = antes.map(|antes| (antes.tapada, antes.modelos)).unwrap_or_default();
            let puesto = Puesto {
                proveedor,
                tapada: clave.map(Clave::tapada).or(tenia),
                modelos: modelos.map_or(sabia, Arc::new),
            };
            claves.puestos.insert(ya.unwrap_or(claves.puestos.len()), puesto);
        });
        Self::han_cambiado(cx);
        Ok(())
    }

    /// Lo que ha dicho al probarlo.
    fn trae_modelos(id: &str, modelos: Vec<Suyo>, cx: &mut App) {
        cx.update_global(|claves: &mut Self, _| {
            if let Some(puesto) = claves.puestos.iter_mut().find(|puesto| puesto.proveedor.id == id) {
                puesto.modelos = Arc::new(modelos);
            }
        });
        Self::han_cambiado(cx);
    }

    /// Quita su clave de Windows y a él de la lista. En su página, la clave sigue existiendo.
    fn quita(id: &str, cx: &mut App) -> Result<(), String> {
        almacen::quita(id)?;
        cx.update_global(|claves: &mut Self, _| claves.puestos.retain(|puesto| puesto.proveedor.id != id));
        Self::han_cambiado(cx);
        Ok(())
    }

    fn han_cambiado(cx: &mut App) {
        // Los modelos que da OpenCode dependen de los que haya puestos.
        Listas::con_otras_claves(Ia::OpenCode, cx);
        let modelos: BTreeMap<String, Arc<Vec<Suyo>>> =
            Self::puestos(cx).iter().map(|puesto| (puesto.proveedor.id.clone(), puesto.modelos.clone())).collect();
        cx.background_spawn(async move {
            let modelos: BTreeMap<&str, &Vec<Suyo>> = modelos.iter().map(|(id, suyos)| (id.as_str(), &**suyos)).collect();
            guardado::escribe_json(&ruta_de_los_modelos(&guardado::sitio()), &modelos)
        })
        .detach_and_log_err(cx);
    }

    // -----------------------------------------------------------------------------------------
    // Con qué se paga

    /// Entre qué se elige para pagar un hilo de esa IA. Vacío si no hay más que su cuenta.
    pub fn formas(ia: Ia, sabe: &Capacidades, cx: &App) -> Vec<Forma> {
        formas(ia, sabe.cobra == Some(true), Self::puestos(cx), la_de_windows(en_windows))
    }

    /// Lo que esa IA sabe hacer yendo con esa clave. `propias` es lo que ha dicho ella.
    pub fn sabe(ia: Ia, clave_de: Option<&str>, propias: Arc<Capacidades>, cx: &App) -> Arc<Capacidades> {
        let Some(id) = clave_de.filter(|id| *id != LA_DE_WINDOWS) else { return propias };
        let Some((puesto, suya)) = Self::de(id, cx).and_then(|puesto| Some((puesto, puesto.suya(ia)?))) else { return propias };
        if son_los_suyos(id) && !propias.modelos.is_empty() {
            return Arc::new(Capacidades { cobra: None, ..Arc::unwrap_or_clone(propias) });
        }
        Arc::new(surtido::con_los_suyos(ia, &suya, &puesto.modelos, &propias))
    }

    /// Lo que se le puede creer a un hilo sobre lo que sabe hacer su IA: con la clave de otro, los modelos que dice no
    /// son los que tendrá el siguiente.
    pub fn sin_lo_de_la_clave(clave_de: Option<&str>, dice: Capacidades) -> Capacidades {
        match clave_de {
            None => dice,
            Some(_) => Capacidades { modelos: vec![], de_siempre: None, cobra: None, ..dice },
        }
    }

    /// Lo que hay que ponerle a una IA para abrirla. `Err` si no se puede ir con eso: mejor no abrirla que abrirla
    /// cobrando a otro sitio.
    pub fn que_lleva(ia: Ia, clave_de: Option<&str>, modelo: Option<&str>, cx: &App) -> Result<Lleva, String> {
        let modelo = modelo.map(String::from);
        let con = |paga| Lleva { paga, delante: vec![], modelo: modelo.clone() };
        let Some(id) = clave_de else {
            return Ok(match ia {
                Ia::Claude => con(Self::solo_con_la_cuenta()),
                Ia::OpenCode => {
                    let listos = Self::puestos(cx).iter().filter(|puesto| puesto.listo());
                    let suyas = listos.map(|puesto| (puesto, almacen::lee(&puesto.proveedor.id))).collect();
                    con(opencode_con(suyas, std::env::var("OPENCODE_CONFIG_CONTENT").ok()))
                }
                _ => con(Entorno::default()),
            });
        };
        if id == LA_DE_WINDOWS {
            // Tal como la abriría la persona.
            return match la_de_windows(en_windows) {
                Some(_) => Ok(con(Entorno::default())),
                None => Err("La clave que había en las variables de Windows ya no está. Elige con qué se paga.".into()),
            };
        }
        let nombre = Self::de(id, cx).map(|puesto| puesto.proveedor.nombre.clone());
        let nombre = nombre.or_else(|| conocido(id).map(|uno| uno.nombre.into())).unwrap_or_else(|| id.into());
        let Some((puesto, suya)) = Self::de(id, cx).and_then(|puesto| Some((puesto, puesto.suya(ia)?))) else {
            return Err(format!("Este chat iba con tu clave de {nombre}, y ya no está puesta. Ponla otra vez o elige con qué se paga."));
        };
        let clave = almacen::lee(id);
        if clave.is_none() && puesto.proveedor.necesita_clave() {
            return Err(format!("No encuentro tu clave de {nombre} en Windows. Ponla otra vez en «Claves y proveedores»."));
        }
        let modelo = modelo.or_else(|| {
            let suyo = surtido::con_los_suyos(ia, &suya, &puesto.modelos, &Capacidades::default()).de_siempre;
            suyo.map(|suyo| suyo.modelo).filter(|_| !son_los_suyos(id))
        });
        if modelo.is_none() && !son_los_suyos(id) {
            return Err(format!("Aún no sé qué modelos tiene {nombre}. Pruébalo en «Claves y proveedores» y vuelve."));
        }
        Ok(match ia {
            Ia::Codex => {
                let (paga, delante) = codex_con(id, &suya, clave);
                Lleva { paga, delante, modelo }
            }
            _ => Lleva { paga: claude_con(&suya, clave, modelo.as_deref()), delante: vec![], modelo },
        })
    }

    /// Si un hilo se paga por uso, con qué: para que se vea. `modelo` es el que lleva, como lo llama ella.
    pub fn por_uso(ia: Ia, clave_de: Option<&str>, modelo: Option<&str>, sabe: &Capacidades, cx: &App) -> Option<String> {
        por_uso(ia, clave_de, modelo, sabe.cobra == Some(true), Self::puestos(cx), en_windows)
    }

    /// Lo mismo en una palabra, y también cuando no se paga por uso. `sabe` es lo que ha dicho ella.
    pub fn cobro(ia: Ia, clave_de: Option<&str>, modelo: Option<&str>, sabe: &Capacidades, cx: &App) -> Cobro {
        cobro(ia, clave_de, modelo, sabe.cobra, Self::puestos(cx), en_windows)
    }

    /// Por qué a un hilo con clave no le contestan: no vale, o se ha acabado el saldo.
    pub fn no_vale(clave_de: &str, sin_saldo: bool, cx: &App) -> String {
        let quien = Self::de(clave_de, cx).map(|puesto| puesto.proveedor.nombre.as_str());
        let que = match (quien, sin_saldo) {
            (Some(quien), false) => format!("{quien} no acepta tu clave. Pruébala en «Claves y proveedores»"),
            (Some(quien), true) => format!("En {quien} no te queda saldo. Se pone en su página"),
            (None, false) => "La clave que tienes en las variables de Windows no vale. Cámbiala allí".into(),
            (None, true) => "La clave que tienes en las variables de Windows se ha quedado sin saldo".into(),
        };
        format!("{que}, o elige con qué se paga donde pone el modelo.")
    }

    /// Si con eso alguien cobra por cada cosa que se le pida.
    pub fn cobra(clave_de: Option<&str>, cx: &App) -> bool {
        clave_de.is_some_and(|id| Self::de(id, cx).is_none_or(Puesto::cobra))
    }

    /// Claude como lo abre Lup con la cuenta de la persona: sin las claves que haya en Windows. Con ellas puestas diría que
    /// se ha entrado aunque no, y cobraría a la clave.
    pub fn solo_con_la_cuenta() -> Entorno {
        claude_de_siempre(en_windows)
    }

    pub fn hay_en_windows() -> bool {
        la_de_windows(en_windows).is_some()
    }

    /// Qué claves se le darían ahora a esa IA, sin decirlas: si cambia, lo que está abierto ya no vale. A OpenCode se le dan
    /// todas; a las demás, la del hilo.
    pub fn huella(ia: Ia, clave_de: Option<&str>, cx: &App) -> String {
        let le_toca = |puesto: &&Puesto| puesto.listo() && (ia == Ia::OpenCode || Some(puesto.proveedor.id.as_str()) == clave_de);
        let suyas = Self::puestos(cx).iter().filter(le_toca);
        suyas.map(|puesto| format!("{}{}", puesto.proveedor.id, puesto.tapada.as_deref().unwrap_or_default())).collect::<Vec<_>>().join(" ")
    }
}

/// Dos que buscan su clave en la misma variable. No pueden ir los dos con una distinta.
fn es_la_misma(uno: &Proveedor, otro: &Proveedor) -> bool {
    uno.id != otro.id && uno.variable().is_some() && uno.variable() == otro.variable()
}

/// Si con esa clave los modelos entre los que se elige son los del proveedor, y no los que diga la IA.
pub fn trae_los_suyos(clave_de: Option<&str>) -> bool {
    clave_de.is_some_and(|id| id != LA_DE_WINDOWS && !son_los_suyos(id))
}

/// Con estos, los modelos son los mismos que con la cuenta.
fn son_los_suyos(id: &str) -> bool {
    matches!(id, "anthropic" | "openai")
}

fn formas(ia: Ia, cobra: bool, puestos: &[Puesto], de_windows: Option<&str>) -> Vec<Forma> {
    let suyos = puestos.iter().filter(|puesto| puesto.listo() && puesto.suya(ia).is_some());
    let mut hay: Vec<Forma> = suyos
        .map(|puesto| Forma {
            clave_de: Some(puesto.proveedor.id.clone()),
            nombre: match puesto.cobra() {
                true => format!("Tu clave de {}", puesto.proveedor.nombre),
                false => puesto.proveedor.nombre.clone(),
            },
            detalle: puesto.tapada.clone().unwrap_or_else(|| "Sin clave".into()),
            cobra: puesto.cobra(),
        })
        .collect();
    if let (Ia::Claude, Some(variable)) = (ia, de_windows) {
        hay.push(Forma {
            clave_de: Some(LA_DE_WINDOWS.into()),
            nombre: "La clave que tienes en Windows".into(),
            detalle: variable.into(),
            cobra: true,
        });
    }
    if hay.is_empty() {
        return hay;
    }
    let detalle = match (cobra, ia) {
        (true, _) => format!("En sus ajustes, {} lleva una clave puesta", ia.nombre()),
        (false, Ia::Codex) => "Tu cuenta de ChatGPT".into(),
        (false, _) => format!("Tu cuenta de {}", ia.nombre()),
    };
    let nombre = if cobra { format!("Lo que diga {}", ia.nombre()) } else { "Tu suscripción".into() };
    hay.insert(0, Forma { clave_de: None, nombre, detalle, cobra });
    hay
}

/// Los que da gratis OpenCode, como los llama él (mirado en su página el 28 de diciembre de 2026). Los demás suyos van
/// con saldo. Los «:free» de OpenRouter no cuentan: OpenCode pone los títulos con otro modelo del mismo sitio, que puede
/// ser de pago.
fn es_gratis(modelo: &str) -> bool {
    modelo.strip_prefix("opencode/").is_some_and(|suyo| suyo.ends_with("-free") || suyo == "big-pickle")
}

/// Programas que corren modelos en el ordenador de la persona, como los llama OpenCode.
const DE_CASA: [&str; 3] = ["ollama", "lmstudio", "llama.cpp"];

/// Los que Ollama enseña con los demás, pero corren en sus máquinas y no en este ordenador.
fn corre_fuera(modelo: &str) -> bool {
    modelo.to_ascii_lowercase().ends_with("cloud")
}

fn cobro(
    ia: Ia,
    clave_de: Option<&str>,
    modelo: Option<&str>,
    cobra: Option<bool>,
    puestos: &[Puesto],
    en_windows: impl Fn(&str) -> bool,
) -> Cobro {
    let en_casa = |id: &str| match puestos.iter().find(|puesto| puesto.proveedor.id == id) {
        Some(puesto) => puesto.listo() && !puesto.cobra(),
        None => ia == Ia::OpenCode && DE_CASA.contains(&id),
    };
    // Sin saber con qué modelo va OpenCode, solo se sabe que puede.
    let se_sabe = ia != Ia::OpenCode || modelo.is_some();
    if se_sabe && por_uso(ia, clave_de, modelo, cobra == Some(true), puestos, &en_windows).is_some() {
        return Cobro::PorUso;
    }
    let suyo = |id: &str| match en_casa(id) && !modelo.is_some_and(corre_fuera) {
        true => Cobro::EnCasa,
        false => Cobro::PuedeCobrar,
    };
    // Estas dos usan la clave que haya en Windows sin decirlo.
    let con_la_de_windows = match ia {
        Ia::Grok => en_windows("XAI_API_KEY"),
        Ia::Gemini => en_windows("GEMINI_API_KEY") || en_windows("GOOGLE_API_KEY"),
        _ => false,
    };
    match (clave_de, ia, modelo) {
        (Some(id), ..) => suyo(id),
        (None, Ia::OpenCode, Some(modelo)) if es_gratis(modelo) => Cobro::Gratis,
        (None, Ia::OpenCode, Some(modelo)) => match modelo.split_once('/').map_or("", |(id, _)| id) {
            // Ahí solo se entra con la cuenta.
            "github-copilot" => Cobro::Cuenta,
            id => suyo(id),
        },
        (None, Ia::OpenCode, None) => Cobro::PuedeCobrar,
        _ if con_la_de_windows => Cobro::PuedeCobrar,
        (None, Ia::Claude | Ia::Codex, _) if cobra.is_none() => Cobro::NoSeSabe,
        _ => Cobro::Cuenta,
    }
}

fn por_uso(
    ia: Ia,
    clave_de: Option<&str>,
    modelo: Option<&str>,
    cobra: bool,
    puestos: &[Puesto],
    en_windows: impl Fn(&str) -> bool,
) -> Option<String> {
    let con = |id: &str| puestos.iter().find(|puesto| puesto.proveedor.id == id);
    let con_la_suya = |puesto: &Puesto| {
        let tapada = puesto.tapada.as_ref()?;
        Some(format!("Con tu clave de {} ({tapada}): se paga por uso", puesto.proveedor.nombre))
    };
    match clave_de {
        Some(LA_DE_WINDOWS) => Some("Con la clave que tienes en las variables de Windows: se paga por uso".into()),
        // Si se ha quitado, no se sabe: al mandar se dirá que falta.
        Some(id) => con(id).and_then(con_la_suya),
        None if cobra => Some(format!("{} lleva una clave en sus ajustes: se paga por uso, no con tu plan", ia.nombre())),
        None if ia == Ia::OpenCode => {
            let Some(modelo) = modelo else {
                let puede = puestos.iter().any(Puesto::cobra) || CONOCIDOS.iter().any(|uno| !uno.variable.is_empty() && en_windows(uno.variable));
                return puede.then(|| "Si el suyo es de los que van con tu clave, se paga por uso".into());
            };
            let id = modelo.split_once('/')?.0;
            if es_gratis(modelo) {
                return None;
            }
            if let Some(puesto) = con(id) {
                return con_la_suya(puesto);
            }
            let suyo = conocido(id)?;
            (!suyo.variable.is_empty() && en_windows(suyo.variable))
                .then(|| format!("Con la clave de {} que tienes en las variables de Windows: se paga por uso", suyo.nombre))
        }
        None => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn puesto(id: &str, tapada: Option<&str>) -> Puesto {
        Puesto { proveedor: conocido(id).unwrap().into(), tapada: tapada.map(Into::into), modelos: Arc::default() }
    }

    fn se_ve(formas: &[Forma]) -> Vec<String> {
        formas.iter().map(|una| format!("{}{}", una.nombre, if una.cobra { " (por uso)" } else { "" })).collect()
    }

    #[test]
    fn delante_va_siempre_la_suscripcion() {
        let puestos = [puesto("openrouter", Some("••••1234")), puesto("ollama", None), puesto("groq", Some("••••9999")), puesto("zai", None)];
        // Groq no sabe hablar como Claude Code, y a Z.ai le falta la clave.
        let hay = formas(Ia::Claude, false, &puestos, None);
        assert_eq!(se_ve(&hay), ["Tu suscripción", "Tu clave de OpenRouter (por uso)", "Ollama, en tu ordenador"]);
        assert_eq!(hay[0].clave_de, None);
        let hay = formas(Ia::Claude, false, &[], Some("ANTHROPIC_API_KEY"));
        assert_eq!(se_ve(&hay), ["Tu suscripción", "La clave que tienes en Windows (por uso)"]);
        // La de Windows es de Claude: con Codex no pinta nada.
        assert_eq!(formas(Ia::Codex, false, &[], Some("ANTHROPIC_API_KEY")), []);
        assert_eq!(formas(Ia::Claude, false, &[], None), []);
    }

    #[test]
    fn si_claude_ya_lleva_una_clave_no_se_le_llama_suscripcion() {
        let hay = formas(Ia::Claude, true, &[puesto("openrouter", Some("••••1234"))], None);
        assert_eq!(se_ve(&hay)[0], "Lo que diga Claude (por uso)");
        assert!(por_uso(Ia::Claude, None, None, true, &[], |_| false).unwrap().contains("en sus ajustes"));
    }

    #[test]
    fn se_dice_cuando_se_paga_por_uso_y_cuando_no() {
        let puestos = [puesto("openrouter", Some("••••1234")), puesto("ollama", None)];
        let con = |ia, clave_de, modelo| por_uso(ia, clave_de, modelo, false, &puestos, |una| una == "GROQ_API_KEY");
        assert_eq!(con(Ia::Claude, None, Some("opus")), None);
        assert_eq!(con(Ia::Claude, Some("openrouter"), None).unwrap(), "Con tu clave de OpenRouter (••••1234): se paga por uso");
        assert_eq!(con(Ia::Claude, Some("ollama"), None), None, "lo que corre aquí no lo cobra nadie");
        assert!(con(Ia::Claude, Some(LA_DE_WINDOWS), None).unwrap().contains("Windows"));
        // En OpenCode depende del modelo.
        assert!(con(Ia::OpenCode, None, Some("openrouter/z-ai/glm")).unwrap().contains("OpenRouter"));
        assert!(con(Ia::OpenCode, None, Some("groq/pan")).unwrap().contains("Groq"));
        assert_eq!(con(Ia::OpenCode, None, Some("opencode/gratis")), None);
        // Con una clave de ellos puesta, los gratis siguen siéndolo.
        let zen = Proveedor::del_catalogo("opencode", "OpenCode Zen", None, Some("OPENCODE_API_KEY".into()), None);
        let zen = [Puesto { proveedor: zen, tapada: Some("••••1111".into()), modelos: Arc::default() }];
        let con_zen = |modelo| por_uso(Ia::OpenCode, None, Some(modelo), false, &zen, |_| false).is_some();
        assert_eq!((con_zen("opencode/gpt-6"), con_zen("opencode/big-pickle")), (true, false));
        assert_eq!(con(Ia::OpenCode, None, Some("mistral/pan")), None);
        // Mientras no diga cuál es, mejor avisar de más.
        assert!(con(Ia::OpenCode, None, None).unwrap().contains("Si el suyo"));
        assert_eq!(por_uso(Ia::OpenCode, None, None, false, &puestos[1..], |_| false), None);
    }

    #[test]
    fn de_cada_modelo_se_dice_como_se_paga_y_si_no_se_sabe_que_puede_cobrar() {
        let puestos = [puesto("openrouter", Some("••••1234")), puesto("ollama", None)];
        let con = |ia, clave_de, modelo| cobro(ia, clave_de, modelo, Some(false), &puestos, |una| matches!(una, "GROQ_API_KEY" | "XAI_API_KEY"));
        assert_eq!(con(Ia::Claude, None, Some("opus")), Cobro::Cuenta);
        assert_eq!(cobro(Ia::Codex, None, Some("gpt"), Some(true), &[], |_| false), Cobro::PorUso, "lleva una clave en sus ajustes");
        // Las dos que lo dicen, hasta que lo digan: prometer que va con la cuenta podría ser mentira.
        for ia in [Ia::Claude, Ia::Codex] {
            assert_eq!(cobro(ia, None, Some("uno"), None, &[], |_| false), Cobro::NoSeSabe);
        }
        assert_eq!(cobro(Ia::Copilot, None, Some("uno"), None, &[], |_| false), Cobro::Cuenta, "esta no lo dice nunca");
        assert_eq!(con(Ia::Claude, Some("openrouter"), None), Cobro::PorUso);
        assert_eq!(con(Ia::Claude, Some("ollama"), Some("qwen")), Cobro::EnCasa);
        assert_eq!(con(Ia::Codex, Some("ollama"), Some("glm-5:cloud")), Cobro::PuedeCobrar);
        assert_eq!(con(Ia::Claude, Some("groq"), None), Cobro::PuedeCobrar, "la han quitado: no se sabe");
        // En OpenCode depende del modelo.
        for (modelo, como) in [
            ("openrouter/z-ai/glm", Cobro::PorUso),
            ("groq/pan", Cobro::PorUso),
            ("ollama/qwen", Cobro::EnCasa),
            ("lmstudio/qwen", Cobro::EnCasa),
            // Ollama los sirve desde aquí, pero corren en sus máquinas y con su cuenta.
            ("ollama/gpt-oss:120b-cloud", Cobro::PuedeCobrar),
            ("ollama/glm-5:cloud", Cobro::PuedeCobrar),
            ("opencode/deepseek-v4.1-flash-free", Cobro::Gratis),
            ("opencode/big-pickle", Cobro::Gratis),
            ("opencode/gpt-6", Cobro::PuedeCobrar),
            ("opencode/freedom", Cobro::PuedeCobrar),
            // Que se llame así en otro sitio no quiere decir que sea gratis.
            ("mistral/pan-free", Cobro::PuedeCobrar),
            ("openrouter/z-ai/glm:free", Cobro::PorUso),
            ("github-copilot/gpt-6", Cobro::Cuenta),
        ] {
            assert_eq!(con(Ia::OpenCode, None, Some(modelo)), como, "{modelo}");
        }
        assert_eq!(con(Ia::OpenCode, None, None), Cobro::PuedeCobrar);
        // Grok y Gemini usan la clave de Windows si la hay, y no dicen cuál han usado.
        assert_eq!((con(Ia::Grok, None, None), con(Ia::Gemini, None, None)), (Cobro::PuedeCobrar, Cobro::Cuenta));
    }

    #[test]
    fn lo_que_dice_un_hilo_con_clave_no_se_apunta_como_suyo() {
        let dice = Capacidades { modelos: vec![Default::default()], agentes: vec![Default::default()], cobra: Some(true), ..Default::default() };
        assert_eq!(Claves::sin_lo_de_la_clave(None, dice.clone()), dice);
        let queda = Claves::sin_lo_de_la_clave(Some("openrouter"), dice);
        assert_eq!((queda.modelos.len(), queda.agentes.len(), queda.cobra), (0, 1, None));
    }

    #[test]
    fn donde_no_se_ve_el_modelo_se_dice_si_se_paga_por_uso() {
        assert_eq!(Cobro::PorUso.con_quien(Ia::OpenCode), "OpenCode · Por uso");
        assert_eq!(Cobro::PuedeCobrar.con_quien(Ia::OpenCode), "OpenCode · Puede cobrar");
        for cobro in [Cobro::Cuenta, Cobro::Gratis, Cobro::EnCasa, Cobro::NoSeSabe] {
            assert_eq!(cobro.con_quien(Ia::Claude), "Claude");
        }
    }

    #[test]
    fn dos_que_comparten_variable_son_la_misma_clave() {
        let plan = Proveedor::del_catalogo("zai-coding-plan", "Z.ai Coding Plan", None, Some("ZHIPU_API_KEY".into()), None);
        let zai: Proveedor = conocido("zai").unwrap().into();
        assert!(es_la_misma(&plan, &zai) && !es_la_misma(&zai, &zai));
        let casa = |nombre| Proveedor::a_mano(nombre, &direccion::Direccion::de("http://127.0.0.1:1/v1").unwrap(), vec![]);
        assert!(!es_la_misma(&casa("uno"), &casa("dos")));
    }
}
