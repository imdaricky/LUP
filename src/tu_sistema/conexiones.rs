// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las conexiones de cada IA con otros programas y servicios (lo que ellas llaman MCP): cuáles tiene, dónde están
//! escritas, y cómo añadir, apagar o quitar una. Mirar la lista solo lee archivos: no arranca nada.
//!
//! Dentro suele haber claves. De cada una se enseña el programa o el sitio, nunca lo demás.

use std::path::{Path, PathBuf};

use super::escribe::{self, Pega};
use super::json::{self, Nodo, Nuevo};
use super::toml::{self, No, Toml};
use super::variables::parece_clave;
use super::{Donde, Sitios};
use crate::ias::Ia;
use crate::idioma::t;

/// Con qué forma está escrita la lista en ese archivo.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Forma {
    /// Bajando por esas claves.
    Json(Vec<String>),
    /// En apartados `[mcp_servers.nombre]`.
    Toml,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Fuente {
    ruta: PathBuf,
    forma: Forma,
    /// Solo la ve la persona, aunque sea de este proyecto.
    privada: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Conexion {
    pub ia: Ia,
    pub nombre: String,
    /// «npx · panes» o «mapas.example.com».
    pub que: String,
    pub apagada: bool,
    /// Si se sabe encender y apagar escribiéndolo.
    pub se_apaga: bool,
    pub privada: bool,
    fuente: Fuente,
}

impl Conexion {
    pub fn ruta(&self) -> &Path {
        &self.fuente.ruta
    }
}

const DE_TODAS: &str = "mcpServers";
const EN_TOML: &str = "mcp_servers";

fn en_json(ruta: PathBuf, camino: &[&str]) -> Fuente {
    Fuente { ruta, forma: Forma::Json(camino.iter().map(|una| una.to_string()).collect()), privada: false }
}

fn leido(ruta: &Path) -> Result<Option<Nodo>, Pega> {
    match escribe::lee(ruta)?.filter(|texto| !texto.trim().is_empty()) {
        Some(texto) => json::lee(&texto).map(Some).map_err(|roto| Pega::roto(ruta, roto.0)),
        None => Ok(None),
    }
}

/// OpenCode admite dos nombres y dos sitios. Los que hay o, si no hay ninguno, donde iría.
pub fn de_opencode(donde: Donde, sitios: &Sitios) -> Vec<PathBuf> {
    let carpetas = match donde {
        Donde::ParaTodo => vec![sitios.opencode.clone()],
        Donde::Proyecto => vec![sitios.proyecto.clone(), sitios.proyecto.join(".opencode")],
    };
    let todos =
        carpetas.iter().flat_map(|carpeta| ["opencode.jsonc", "opencode.json"].map(|nombre| carpeta.join(nombre)));
    let hay: Vec<PathBuf> = todos.filter(|ruta| ruta.is_file()).collect();
    if hay.is_empty() { vec![carpetas[0].join("opencode.json")] } else { hay }
}

/// Cómo llama Claude a este proyecto dentro de su archivo: con «/», y con las mayúsculas que tocaran aquel día.
fn clave_del_proyecto(sitios: &Sitios) -> String {
    let suya = sitios.proyecto.to_string_lossy().replace('\\', "/");
    let apuntada = leido(&sitios.claude_json).ok().flatten().and_then(|todo| {
        let proyectos = todo.en(&["projects"])?.miembros().iter();
        proyectos.map(|uno| uno.clave.clone()).find(|clave| clave.replace('\\', "/").eq_ignore_ascii_case(&suya))
    });
    apuntada.unwrap_or(suya)
}

/// Los archivos donde esa IA busca sus conexiones. El primero es donde se le añaden.
fn fuentes(ia: Ia, donde: Donde, sitios: &Sitios) -> Vec<Fuente> {
    let en = |ruta: &str| sitios.proyecto.join(ruta);
    let en_toml = |ruta: PathBuf| Fuente { ruta, forma: Forma::Toml, privada: false };
    match (ia, donde) {
        (Ia::Claude, Donde::ParaTodo) => vec![en_json(sitios.claude_json.clone(), &[DE_TODAS])],
        (Ia::Claude, Donde::Proyecto) => {
            let suya = en_json(sitios.claude_json.clone(), &["projects", &clave_del_proyecto(sitios), DE_TODAS]);
            vec![en_json(en(".mcp.json"), &[DE_TODAS]), Fuente { privada: true, ..suya }]
        }
        (Ia::Codex, Donde::ParaTodo) => vec![en_toml(sitios.codex.join("config.toml"))],
        (Ia::Codex, Donde::Proyecto) => vec![en_toml(en(".codex/config.toml"))],
        (Ia::Grok, Donde::ParaTodo) => vec![en_toml(sitios.grok.join("config.toml"))],
        (Ia::Grok, Donde::Proyecto) => vec![en_toml(en(".grok/config.toml"))],
        (Ia::OpenCode, _) => de_opencode(donde, sitios)
            .into_iter()
            .map(|ruta| {
                // La versión 2 las mete un nivel más adentro, y sigue entendiendo las de la 1.
                let de_la_dos = leido(&ruta).ok().flatten().is_some_and(|todo| todo.en(&["mcp", "servers"]).is_some());
                en_json(ruta, if de_la_dos { &["mcp", "servers"] } else { &["mcp"] })
            })
            .collect(),
        (Ia::Copilot, Donde::ParaTodo) => vec![en_json(sitios.copilot.join("mcp-config.json"), &[DE_TODAS])],
        (Ia::Copilot, Donde::Proyecto) => [".github/mcp.json", ".mcp.json"]
            .into_iter()
            .map(|ruta| {
                // Admite también la lista suelta, sin nada que la envuelva.
                let suelta = leido(&en(ruta))
                    .ok()
                    .flatten()
                    .is_some_and(|todo| todo.en(&[DE_TODAS]).is_none() && !todo.miembros().is_empty());
                en_json(en(ruta), if suelta { &[] } else { &[DE_TODAS] })
            })
            .collect(),
        (Ia::Gemini, Donde::ParaTodo) => vec![en_json(sitios.gemini.join("settings.json"), &[DE_TODAS])],
        (Ia::Gemini, Donde::Proyecto) => vec![en_json(en(".gemini/settings.json"), &[DE_TODAS])],
        (Ia::Antigravity, Donde::ParaTodo) => vec![en_json(sitios.gemini.join("config/mcp_config.json"), &[DE_TODAS])],
        (Ia::Antigravity, Donde::Proyecto) => vec![en_json(en(".agents/mcp_config.json"), &[DE_TODAS])],
        (Ia::Terminal, _) => vec![],
    }
}

// ---------------------------------------------------------------------------------------------
// Leer

/// El sitio de una dirección: sin usuario, sin ruta y sin lo que va detrás, que es donde se cuelan las claves.
fn sitio_de(direccion: &str) -> String {
    let sin = direccion.split_once("://").map_or(direccion, |(_, resto)| resto);
    let sitio = sin.split(['/', '?', '#']).next().unwrap_or_default();
    sitio.rsplit('@').next().unwrap_or_default().to_string()
}

/// El programa y, de lo que se le dice, lo primero que tenga pinta de nombre.
fn programa_de(orden: &str, argumentos: &[&str]) -> String {
    let corto = |ruta: &str| ruta.rsplit(['/', '\\']).next().unwrap_or(ruta).to_string();
    let programa = corto(orden);
    let programa =
        [".exe", ".cmd", ".bat"].iter().find_map(|fin| programa.strip_suffix(fin)).unwrap_or(&programa).to_string();
    let lanza_a_otro =
        matches!(programa.as_str(), "npx" | "bunx" | "uvx" | "pnpm" | "node" | "python" | "py" | "deno" | "cmd");
    let nombre = argumentos.iter().find(|uno| {
        let de_paso = uno.starts_with('-') || uno.starts_with('/') || matches!(**uno, "npx" | "run" | "dlx" | "exec");
        // Con dos puntos o un igual puede llevar una clave; «C:/…» no.
        let sin_disco = uno.get(1..3).filter(|disco| matches!(*disco, ":/" | ":\\")).map_or(**uno, |_| &uno[2..]);
        !de_paso && !sin_disco.contains(['=', ':']) && !parece_clave(uno)
    });
    match nombre.filter(|_| lanza_a_otro) {
        // De un paquete, el nombre entero; de un archivo, solo el suyo.
        Some(nombre) if nombre.starts_with('@') => format!("{programa} · {nombre}"),
        Some(nombre) => format!("{programa} · {}", corto(nombre)),
        None => programa,
    }
}

fn que_es(orden: Option<String>, argumentos: &[String], direccion: Option<&str>) -> String {
    match (orden, direccion) {
        (Some(orden), _) => programa_de(&orden, &argumentos.iter().map(String::as_str).collect::<Vec<_>>()),
        (None, Some(direccion)) => sitio_de(direccion),
        (None, None) => t!("Sin orden ni dirección").into(),
    }
}

fn de_un_json(todo: &Nodo, camino: &[String]) -> Vec<(String, String, bool)> {
    let camino: Vec<&str> = camino.iter().map(String::as_str).collect();
    let Some(lista) = todo.en(&camino) else { return vec![] };
    let una = |miembro: &json::Miembro| {
        let suya = &miembro.valor;
        let textos = |clave: &str| -> Vec<String> {
            let lista = suya.en(&[clave]).map(Nodo::lista).unwrap_or_default();
            lista.iter().filter_map(|uno| uno.texto().map(String::from)).collect()
        };
        // OpenCode pone el programa y lo que se le dice en la misma lista.
        let (orden, argumentos) = match suya.texto_en("command") {
            Some(orden) => (Some(orden.to_string()), textos("args")),
            None => {
                let mut juntos = textos("command").into_iter();
                (juntos.next(), juntos.collect())
            }
        };
        let direccion = ["url", "httpUrl", "serverUrl"].iter().find_map(|clave| suya.texto_en(clave));
        let apagada = suya.en(&["disabled"]).is_some_and(|si| si.es("true"))
            || suya.en(&["enabled"]).is_some_and(|si| si.es("false"));
        (orden.is_some() || direccion.is_some())
            .then(|| (miembro.clave.clone(), que_es(orden, &argumentos, direccion), apagada))
    };
    lista.miembros().iter().filter_map(una).collect()
}

fn de_un_toml(todo: &Toml) -> Vec<(String, String, bool)> {
    let una = |nombre: String| {
        let en = |clave: &'static str| [EN_TOML, &nombre, clave];
        let argumentos: Vec<String> = todo
            .en(&en("args"))
            .map(|lista| lista.lista().iter().filter_map(|uno| uno.texto().map(String::from)).collect())
            .unwrap_or_default();
        let que = que_es(todo.texto_en(&en("command")).map(String::from), &argumentos, todo.texto_en(&en("url")));
        let apagada = todo.en(&en("enabled")).is_some_and(|si| si.es("false"));
        (nombre, que, apagada)
    };
    todo.dentro_de(&[EN_TOML]).into_iter().map(una).collect()
}

/// Las que Claude tiene apagadas en este proyecto.
fn apagadas_aqui(sitios: &Sitios) -> Vec<String> {
    let Ok(Some(todo)) = leido(&sitios.claude_json) else { return vec![] };
    let lista =
        todo.en(&["projects", &clave_del_proyecto(sitios), "disabledMcpServers"]).map(Nodo::lista).unwrap_or_default();
    lista.iter().filter_map(|una| una.texto().map(String::from)).collect()
}

/// Las de una IA, y lo que no se ha podido leer.
pub fn mira(ia: Ia, donde: Donde, sitios: &Sitios) -> (Vec<Conexion>, Vec<(PathBuf, Pega)>) {
    let (mut hay, mut pegas) = (vec![], vec![]);
    let apagadas = if ia == Ia::Claude { apagadas_aqui(sitios) } else { vec![] };
    for fuente in fuentes(ia, donde, sitios) {
        let suyas = match &fuente.forma {
            Forma::Json(camino) => {
                leido(&fuente.ruta).map(|todo| todo.map(|todo| de_un_json(&todo, camino)).unwrap_or_default())
            }
            Forma::Toml => escribe::lee(&fuente.ruta).and_then(|texto| {
                let todo = toml::lee(&texto.unwrap_or_default()).map_err(|roto| Pega::roto(&fuente.ruta, roto.0))?;
                Ok(de_un_toml(&todo))
            }),
        };
        match suyas {
            Err(pega) => pegas.push((fuente.ruta, pega)),
            Ok(suyas) => hay.extend(suyas.into_iter().map(|(nombre, que, apagada)| Conexion {
                ia,
                apagada: apagada || apagadas.contains(&nombre),
                que,
                se_apaga: matches!(ia, Ia::Claude | Ia::Codex | Ia::Grok | Ia::OpenCode | Ia::Antigravity),
                privada: fuente.privada,
                fuente: fuente.clone(),
                nombre,
            })),
        }
    }
    // Dos con el mismo nombre no son dos: Claude y Copilot se quedan con la primera de su orden.
    let mut vistas = std::collections::HashSet::new();
    if ia == Ia::Claude {
        hay.sort_by_key(|una: &Conexion| !una.privada);
    }
    hay.retain(|una| vistas.insert(una.nombre.clone()));
    (hay, pegas)
}

// ---------------------------------------------------------------------------------------------
// Añadir

/// Lo que ha escrito la persona, ya entendido.
#[derive(Clone, PartialEq)]
pub enum Llega {
    /// Las claves, delante: `CLAVE=valor npx …`.
    Orden {
        claves: Vec<(String, String)>,
        programa: String,
        argumentos: Vec<String>,
    },
    Direccion(String),
}

/// Lo escrito como en un terminal, con sus comillas, en palabras.
fn palabras(escrito: &str) -> Vec<String> {
    let (mut todas, mut una, mut abierta, mut hay) = (vec![], String::new(), None, false);
    for letra in escrito.chars() {
        match (abierta, letra) {
            (Some(comilla), _) if letra == comilla => abierta = None,
            (None, '"' | '\'') => (abierta, hay) = (Some(letra), true),
            (None, _) if letra.is_whitespace() => {
                if std::mem::take(&mut hay) {
                    todas.push(std::mem::take(&mut una));
                }
            }
            _ => {
                una.push(letra);
                hay = true;
            }
        }
    }
    if hay {
        todas.push(una);
    }
    todas
}

/// Entiende una orden o una dirección. `Err(None)` es que aún no hay nada escrito.
pub fn entiende(escrito: &str) -> Result<Llega, Option<&'static str>> {
    let escrito = escrito.trim();
    if escrito.is_empty() {
        return Err(None);
    }
    if escrito.starts_with("http://") || escrito.starts_with("https://") {
        return match escrito.contains(char::is_whitespace) || sitio_de(escrito).is_empty() {
            true => Err(Some(t!("Esa dirección no está entera."))),
            false => Ok(Llega::Direccion(escrito.into())),
        };
    }
    let mut quedan = palabras(escrito).into_iter().peekable();
    let mut claves = vec![];
    let es_clave = |palabra: &String| {
        palabra
            .split_once('=')
            .is_some_and(|(nombre, _)| !nombre.is_empty() && super::variables::pega_del_nombre(nombre).is_none())
    };
    while let Some(clave) = quedan.next_if(es_clave) {
        claves.extend(clave.split_once('=').map(|(nombre, valor)| (nombre.to_string(), valor.to_string())));
    }
    match quedan.next() {
        Some(programa) => Ok(Llega::Orden { claves, programa, argumentos: quedan.collect() }),
        None => Err(Some(t!("Falta el programa, detrás de la clave."))),
    }
}

impl Llega {
    /// Si lleva una clave escrita, y no el nombre de una variable (`${MI_CLAVE}`).
    fn lleva_clave(&self) -> bool {
        match self {
            Llega::Orden { claves, argumentos, .. } => {
                claves.iter().any(|(_, valor)| !valor.is_empty() && !valor.contains("${") && !valor.contains("{env:"))
                    || argumentos.iter().any(|uno| parece_clave(uno.rsplit('=').next().unwrap_or(uno)))
            }
            Llega::Direccion(direccion) => {
                direccion.split_once('?').is_some_and(|(_, detras)| detras.split(['&', '=']).any(parece_clave))
                    || direccion
                        .split("//")
                        .nth(1)
                        .and_then(|resto| resto.split('/').next())
                        .is_some_and(|sitio| sitio.contains('@'))
            }
        }
    }
}

pub fn pega_del_nombre(nombre: &str) -> Option<&'static str> {
    let vale = |letra: char| letra.is_ascii_alphanumeric() || "-_".contains(letra);
    (!nombre.chars().all(vale)).then_some(t!("Solo letras sin tilde, números, «-» y «_»."))
}

/// Dónde se guardaría, para decirlo antes de hacerlo.
#[derive(Debug, Clone, PartialEq)]
pub struct Destino {
    pub ruta: PathBuf,
    /// Va con el proyecto: lo verá quien lo tenga.
    pub se_comparte: bool,
}

fn fuente_para(ia: Ia, donde: Donde, sitios: &Sitios, llega: &Llega) -> Result<Fuente, Pega> {
    let todas = fuentes(ia, donde, sitios);
    if donde == Donde::ParaTodo || !llega.lleva_clave() {
        return todas.into_iter().next().ok_or_else(|| Pega::Otra(t!("Esa IA no tiene conexiones.").into()));
    }
    // Una clave no se deja en un archivo que se va con el proyecto.
    todas.into_iter().find(|fuente| fuente.privada).ok_or_else(|| {
        Pega::Otra(t!(
            "Lleva una clave, y el archivo de {} se comparte con el proyecto. Añádela «Para todo», que se queda en tu ordenador.",
            ia.nombre()
        ))
    })
}

pub fn iria_a(ia: Ia, donde: Donde, sitios: &Sitios, llega: &Llega) -> Result<Destino, Pega> {
    let fuente = fuente_para(ia, donde, sitios, llega)?;
    Ok(Destino { se_comparte: donde == Donde::Proyecto && !fuente.privada, ruta: fuente.ruta })
}

fn para_json(ia: Ia, camino: &[String], llega: &Llega) -> Nuevo {
    let texto = |texto: &str| Nuevo::from(texto);
    let lista = |cosas: &[String]| Nuevo::Lista(cosas.iter().map(|una| Nuevo::from(una.as_str())).collect());
    let mut pares: Vec<(&str, Nuevo)> = vec![];
    match llega {
        Llega::Orden { claves, programa, argumentos } => {
            match ia {
                Ia::Claude => pares.push(("type", texto("stdio"))),
                Ia::Copilot | Ia::OpenCode => pares.push(("type", texto("local"))),
                _ => {}
            }
            if ia == Ia::OpenCode {
                pares.push(("command", lista(&[std::slice::from_ref(programa), argumentos].concat())));
            } else {
                pares.push(("command", texto(programa)));
                pares.push(("args", lista(argumentos)));
            }
            if !claves.is_empty() {
                let suyas =
                    claves.iter().map(|(nombre, valor)| (nombre.clone(), Nuevo::from(valor.as_str()))).collect();
                pares.push((if ia == Ia::OpenCode { "environment" } else { "env" }, Nuevo::Objeto(suyas)));
            }
        }
        Llega::Direccion(direccion) => match ia {
            Ia::Gemini => pares.push(("httpUrl", texto(direccion))),
            Ia::Antigravity => pares.push(("serverUrl", texto(direccion))),
            otra => {
                pares.push(("type", texto(if otra == Ia::OpenCode { "remote" } else { "http" })));
                pares.push(("url", texto(direccion)));
            }
        },
    }
    match ia {
        // La versión 1 la quiere encendida a las claras; la 2 no conoce esa palabra.
        Ia::OpenCode if camino.len() == 1 => pares.push(("enabled", Nuevo::Valor(true.into()))),
        Ia::Copilot => pares.push(("tools", lista(&["*".into()]))),
        _ => {}
    }
    Nuevo::Objeto(pares.into_iter().map(|(clave, valor)| (clave.to_string(), valor)).collect())
}

fn para_toml(texto: &str, nombre: &str, llega: &Llega) -> Result<String, No> {
    let camino = [EN_TOML, nombre];
    match llega {
        Llega::Direccion(direccion) => toml::anade_apartado(texto, &camino, &[("url", toml::escrito(direccion))]),
        Llega::Orden { claves, programa, argumentos } => {
            let mut pares = vec![("command", toml::escrito(programa))];
            if !argumentos.is_empty() {
                pares.push(("args", toml::escrita(argumentos)));
            }
            let nuevo = toml::anade_apartado(texto, &camino, &pares)?;
            if claves.is_empty() {
                return Ok(nuevo);
            }
            let suyas: Vec<(&str, String)> =
                claves.iter().map(|(clave, valor)| (clave.as_str(), toml::escrito(valor))).collect();
            toml::anade_apartado(&nuevo, &[EN_TOML, nombre, "env"], &suyas)
        }
    }
}

fn no_se_sabe(ruta: &Path, no: No) -> Pega {
    match no {
        No::Roto(roto) => Pega::roto(ruta, roto.0),
        No::DeOtraManera => {
            Pega::Otra(t!("Está escrita de una manera que no sé cambiar sin riesgo. Ábrela y cámbiala ahí.").into())
        }
    }
}

/// La escribe donde toca a esa IA. Si ya hay una con ese nombre, no la pisa.
pub fn anade(ia: Ia, donde: Donde, sitios: &Sitios, nombre: &str, llega: &Llega) -> Result<Destino, Pega> {
    if let Some(pega) = pega_del_nombre(nombre).or(nombre.is_empty().then_some(t!("Falta el nombre."))) {
        return Err(Pega::Otra(pega.into()));
    }
    let fuente = fuente_para(ia, donde, sitios, llega)?;
    let ya_hay = || Pega::Otra(t!("{} ya tiene una conexión que se llama «{nombre}».", ia.nombre()));
    escribe::cambia(&fuente.ruta, |texto| match &fuente.forma {
        Forma::Json(camino) => {
            let suyo: Vec<&str> = camino.iter().map(String::as_str).chain([nombre]).collect();
            let roto = |roto: json::Roto| Pega::roto(&fuente.ruta, roto.0);
            if !texto.trim().is_empty() && json::lee(texto).map_err(roto)?.en(&suyo).is_some() {
                return Err(ya_hay());
            }
            json::pon(texto, &suyo, &para_json(ia, camino, llega)).map_err(roto)
        }
        Forma::Toml => {
            let todo = toml::lee(texto).map_err(|roto| Pega::roto(&fuente.ruta, roto.0))?;
            if todo.dentro_de(&[EN_TOML]).iter().any(|una| una == nombre) {
                return Err(ya_hay());
            }
            para_toml(texto, nombre, llega).map_err(|no| no_se_sabe(&fuente.ruta, no))
        }
    })?;
    iria_a(ia, donde, sitios, llega)
}

// ---------------------------------------------------------------------------------------------
// Quitar, encender y apagar

pub fn quita(una: &Conexion) -> Result<(), Pega> {
    let ruta = &una.fuente.ruta;
    escribe::cambia(ruta, |texto| match &una.fuente.forma {
        Forma::Json(camino) => {
            let suyo: Vec<&str> = camino.iter().map(String::as_str).chain([una.nombre.as_str()]).collect();
            json::quita(texto, &suyo).map_err(|roto| Pega::roto(ruta, roto.0))
        }
        Forma::Toml => toml::quita_apartado(texto, &[EN_TOML, &una.nombre]).map_err(|no| no_se_sabe(ruta, no)),
    })
}

/// La enciende o la apaga sin quitarla. Las de Claude, solo en este proyecto: es como lo hace él.
pub fn enciende(una: &Conexion, si: bool, sitios: &Sitios) -> Result<(), Pega> {
    let nombre = una.nombre.as_str();
    if una.ia == Ia::Claude {
        let ruta = &sitios.claude_json;
        let clave = clave_del_proyecto(sitios);
        let camino = ["projects", clave.as_str(), "disabledMcpServers"];
        return escribe::cambia(ruta, |texto| {
            let es_esta = |otra: &Nodo| otra.texto() == Some(nombre);
            let sin = json::quita_de_la_lista(texto, &camino, es_esta);
            let nuevo = if si { sin } else { sin.and_then(|sin| json::anade(&sin, &camino, &nombre.into())) };
            nuevo.map_err(|roto| Pega::roto(ruta, roto.0))
        });
    }
    let ruta = &una.fuente.ruta;
    escribe::cambia(ruta, |texto| match &una.fuente.forma {
        Forma::Toml => {
            let dicho = if si { "true" } else { "false" };
            toml::pon_en(texto, &[EN_TOML, nombre], "enabled", dicho).map_err(|no| no_se_sabe(ruta, no))
        }
        Forma::Json(camino) => {
            // La versión 1 de OpenCode dice «enabled»; todo lo demás, «disabled».
            let (clave, valor) =
                if una.ia == Ia::OpenCode && camino.len() == 1 { ("enabled", si) } else { ("disabled", !si) };
            let suyo: Vec<&str> = camino.iter().map(String::as_str).chain([nombre, clave]).collect();
            json::pon(texto, &suyo, &Nuevo::Valor(valor.into())).map_err(|roto| Pega::roto(ruta, roto.0))
        }
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::{Carpeta, pon};

    const TODAS: [Ia; 7] = [Ia::Claude, Ia::Codex, Ia::Antigravity, Ia::Copilot, Ia::OpenCode, Ia::Grok, Ia::Gemini];

    fn casa(nombre: &str, archivos: &[(&str, &str)]) -> (Carpeta, Sitios) {
        let base = Carpeta::nueva(&format!("conexiones-{nombre}"));
        std::fs::create_dir_all(base.join("obra")).unwrap();
        archivos.iter().for_each(|(ruta, texto)| pon(&base, ruta, texto));
        let sitios = Sitios::de(&base, &base.join("obra"));
        (base, sitios)
    }

    fn cortas(ia: Ia, donde: Donde, sitios: &Sitios) -> Vec<(String, String, bool)> {
        let (hay, pegas) = mira(ia, donde, sitios);
        assert!(pegas.is_empty(), "{pegas:?}");
        hay.into_iter().map(|una| (una.nombre, una.que, una.apagada)).collect()
    }

    #[test]
    fn se_leen_las_de_cada_una_a_su_manera() {
        let (base, sitios) = casa(
            "leer",
            &[
                (
                    ".codex/config.toml",
                    "[mcp_servers.panes]\ncommand = 'C:\\bin\\npx.cmd'\nargs = [\"-y\", \"@pan/horno\"]\nenabled = false\n[mcp_servers.panes.env]\nCLAVE = \"sk-secreta\"\n",
                ),
                (
                    ".gemini/settings.json",
                    r#"{"mcpServers":{"mapas":{"httpUrl":"https://yo:secreta@mapas.example.com/mcp?key=secreta"}}}"#,
                ),
                (
                    ".config/opencode/opencode.jsonc",
                    "{ // mío\n \"mcp\": { \"panes\": { \"type\": \"local\", \"command\": [\"node\", \"C:/cosas/pan.mjs\"], \"enabled\": false, }, } }",
                ),
                ("obra/.github/mcp.json", r#"{"suelta":{"command":"uvx","args":["--clave","sk-secreta","horno"]}}"#),
                (
                    "obra/.mcp.json",
                    r#"{"mcpServers":{"panes":{"command":"docker","args":["run"]}, "rota": {"nada": 1}}}"#,
                ),
            ],
        );
        let espera = |nombre: &str, que: &str, apagada| vec![(nombre.to_string(), que.to_string(), apagada)];
        assert_eq!(cortas(Ia::Codex, Donde::ParaTodo, &sitios), espera("panes", "npx · @pan/horno", true));
        assert_eq!(cortas(Ia::Gemini, Donde::ParaTodo, &sitios), espera("mapas", "mapas.example.com", false));
        assert_eq!(cortas(Ia::OpenCode, Donde::ParaTodo, &sitios), espera("panes", "node · pan.mjs", true));
        assert_eq!(
            cortas(Ia::Copilot, Donde::Proyecto, &sitios),
            [("suelta".into(), "uvx · horno".into(), false), ("panes".into(), "docker".into(), false),]
        );
        assert_eq!(cortas(Ia::Claude, Donde::Proyecto, &sitios), espera("panes", "docker", false));
        // Lo de Claude solo para la persona manda, y su proyecto puede estar apuntado con otras mayúsculas.
        let clave = sitios.proyecto.to_string_lossy().replace('\\', "/").to_uppercase();
        pon(
            &base,
            ".claude.json",
            &format!(
                r#"{{"projects":{{"{clave}":{{"mcpServers":{{"panes":{{"url":"https://pan.example.com/x"}}}},"disabledMcpServers":["panes"]}}}}}}"#
            ),
        );
        assert_eq!(cortas(Ia::Claude, Donde::Proyecto, &sitios), espera("panes", "pan.example.com", true));
        assert!(TODAS.iter().all(|ia| !format!("{:?}", mira(*ia, Donde::ParaTodo, &sitios)).contains("secreta")));
    }

    #[test]
    fn se_entiende_lo_que_se_escribe() {
        let orden = |claves: &[(&str, &str)], programa: &str, argumentos: &[&str]| {
            let dos = |(a, b): &(&str, &str)| (a.to_string(), b.to_string());
            Llega::Orden {
                claves: claves.iter().map(dos).collect(),
                programa: programa.into(),
                argumentos: argumentos.iter().map(|uno| uno.to_string()).collect(),
            }
        };
        let bien = |escrito: &str| entiende(escrito).ok().unwrap();
        assert!(bien(" npx -y @pan/horno ") == orden(&[], "npx", &["-y", "@pan/horno"]));
        assert!(
            bien("CLAVE=${MIA} \"C:\\mis cosas\\pan.exe\" --a='b c'")
                == orden(&[("CLAVE", "${MIA}")], "C:\\mis cosas\\pan.exe", &["--a=b c"])
        );
        assert!(bien("https://pan.example.com/mcp") == Llega::Direccion("https://pan.example.com/mcp".into()));
        assert!(entiende("  ").is_err_and(|pega| pega.is_none()));
        assert!(entiende("https://").is_err_and(|pega| pega.is_some()));
        assert!(entiende("CLAVE=1").is_err_and(|pega| pega.is_some()));
        for con in [
            "CLAVE=abc npx x",
            "npx x --key sk-abc",
            "npx x --key=sk-abc",
            "https://a.es/mcp?k=sk-abc",
            "https://yo:clave@a.es/mcp",
        ] {
            assert!(bien(con).lleva_clave(), "{con}");
        }
        for sin in ["CLAVE=${MIA} npx x", "npx -y @upstash/context7-mcp@latest", "https://a.es/mcp"] {
            assert!(!bien(sin).lleva_clave(), "{sin}");
        }
    }

    #[test]
    fn se_anade_a_cada_una_como_ella_lo_escribe_y_se_vuelve_a_leer() {
        let (_base, sitios) = casa("anade", &[(".codex/config.toml", "model = \"gpt-6\" # mío\n")]);
        let llega = entiende("CLAVE=${MIA} npx -y panes").ok().unwrap();
        let otra = entiende("https://mapas.example.com/mcp").ok().unwrap();
        for donde in [Donde::ParaTodo, Donde::Proyecto] {
            for ia in TODAS {
                let destino = anade(ia, donde, &sitios, "panes", &llega).unwrap();
                assert_eq!(destino.se_comparte, donde == Donde::Proyecto);
                anade(ia, donde, &sitios, "mapas", &otra).unwrap();
                assert!(anade(ia, donde, &sitios, "panes", &otra).unwrap_err().dicha().contains("ya tiene"));
            }
        }
        for ia in TODAS {
            let espera = [
                ("panes".to_string(), "npx · panes".to_string(), false),
                ("mapas".into(), "mapas.example.com".into(), false),
            ];
            assert_eq!(cortas(ia, Donde::ParaTodo, &sitios), espera, "{ia:?}");
            assert!(cortas(ia, Donde::Proyecto, &sitios).starts_with(&espera), "{ia:?}");
        }
        let escrito = |ruta: &str| std::fs::read_to_string(sitios.casa.join(ruta)).unwrap();
        assert!(
            escrito(".codex/config.toml")
                .starts_with("model = \"gpt-6\" # mío\n\n[mcp_servers.panes]\ncommand = \"npx\"\n")
        );
        assert!(escrito(".codex/config.toml").contains("[mcp_servers.panes.env]\nCLAVE = \"${MIA}\"\n"));
        assert!(escrito(".config/opencode/opencode.json").contains("\"command\": [\"npx\", \"-y\", \"panes\"]"));
        assert!(escrito(".copilot/mcp-config.json").contains("\"tools\": [\"*\"]"));
        assert!(escrito(".gemini/settings.json").contains("\"httpUrl\": \"https://mapas"));
        assert!(escrito(".gemini/config/mcp_config.json").contains("\"serverUrl\": \"https://mapas"));
    }

    #[test]
    fn una_clave_no_se_deja_en_lo_que_se_comparte() {
        let (_base, sitios) = casa("clave", &[]);
        let llega = entiende("CLAVE=sk-abc npx panes").ok().unwrap();
        // Claude tiene un sitio solo para la persona; las demás, no.
        let destino = anade(Ia::Claude, Donde::Proyecto, &sitios, "panes", &llega).unwrap();
        assert_eq!(destino, Destino { ruta: sitios.claude_json.clone(), se_comparte: false });
        assert!(!sitios.proyecto.join(".mcp.json").exists());
        assert!(anade(Ia::Codex, Donde::Proyecto, &sitios, "panes", &llega).is_err());
        assert!(!sitios.proyecto.join(".codex").exists());
        assert!(anade(Ia::Codex, Donde::ParaTodo, &sitios, "panes", &llega).is_ok());
    }

    #[test]
    fn se_apaga_se_enciende_y_se_quita() {
        let (_base, sitios) = casa(
            "apaga",
            &[
                (".gemini/config/mcp_config.json", "{}"),
                (".config/opencode/opencode.json", "{\n  \"mcp\": {\n    \"servers\": {}\n  }\n}\n"),
            ],
        );
        let llega = entiende("npx panes").ok().unwrap();
        for ia in TODAS {
            let antes = fuentes(ia, Donde::ParaTodo, &sitios)[0].ruta.clone();
            anade(ia, Donde::ParaTodo, &sitios, "panes", &llega).unwrap();
            let la = || mira(ia, Donde::ParaTodo, &sitios).0.remove(0);
            if la().se_apaga {
                enciende(&la(), false, &sitios).unwrap();
                enciende(&la(), false, &sitios).unwrap();
                assert!(la().apagada, "{ia:?}");
                enciende(&la(), true, &sitios).unwrap();
                assert!(!la().apagada, "{ia:?}");
            }
            quita(&la()).unwrap();
            assert!(mira(ia, Donde::ParaTodo, &sitios).0.is_empty(), "{ia:?}");
            assert!(antes.is_file());
        }
    }

    #[test]
    fn un_archivo_roto_se_dice_y_no_se_toca() {
        let (_base, sitios) = casa("roto", &[(".codex/config.toml", "[mcp_servers\n"), (".claude.json", "{ \"a\": ")]);
        let llega = entiende("npx panes").ok().unwrap();
        for ia in [Ia::Codex, Ia::Claude] {
            assert_eq!(mira(ia, Donde::ParaTodo, &sitios).1.len(), 1);
            assert!(matches!(anade(ia, Donde::ParaTodo, &sitios, "panes", &llega), Err(Pega::Roto(_))));
        }
        assert_eq!(std::fs::read_to_string(&sitios.claude_json).unwrap(), "{ \"a\": ");
    }
}
