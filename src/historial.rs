// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las conversaciones que Claude Code ya tiene guardadas en este ordenador.
//!
//! Son archivos de una línea de JSON por mensaje y pueden pesar más de un giga, así que nunca se
//! leen enteros: solo el final.

mod imagenes;

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use crate::idioma::t;
use crate::largos::marcas::sin_ellas;
use crate::sistema;
use crate::solo::se_ve::como_se_veia;
use crate::motor::claude::{como_se_escribe, ocupa, texto_de_resultado};
use crate::motor::{
    ACABA_DE_FONDO, HA_FALLADO_DE_FONDO, SE_HA_PARADO_DE_FONDO, Suceso, VACIA, dice_de_fondo, herramienta::recorta, texto,
};

pub use imagenes::imagen_de;

#[derive(Debug, Clone, PartialEq)]
pub struct Vieja {
    pub id: String,
    pub titulo: String,
    pub cuando: SystemTime,
}

/// Un mensaje de antes: lo que dijo la persona o lo que hizo la IA.
#[derive(Debug, Clone, PartialEq)]
pub enum Pasado {
    Persona { texto: String, imagenes: usize },
    Suceso(Suceso),
    /// Lo que viene detrás es de esa hora, en segundos desde 1970.
    Hora(u64),
}

/// Un trozo de una conversación: lo que se habló, y en qué byte de su archivo empieza.
#[derive(Debug, Default, PartialEq)]
pub struct Parte {
    pub desde: u64,
    pub pasado: Vec<Pasado>,
}

/// Lo que dijo alguien, con sus palabras. Lo que hizo la IA y lo que le contestaron los programas no cuenta.
#[derive(Debug, Clone, PartialEq)]
pub struct Dicho {
    pub es_tuyo: bool,
    pub texto: String,
}

const COLA_TITULO: u64 = 256 * 1024;
pub const COLA_CHARLA: u64 = 3 * 1024 * 1024;
const PRINCIPIO: u64 = 1024 * 1024;
/// Lo que se trae alrededor de un mensaje que queda lejos del final.
const ANTES_DE_UNO: u64 = 1024 * 1024;
const DESDE_UNO: u64 = 3 * 1024 * 1024;

/// La carpeta donde Claude Code guarda las conversaciones de un proyecto.
pub fn carpeta(proyecto: &Path) -> Option<PathBuf> {
    let directa = carpeta_para(proyecto)?;
    if directa.is_dir() {
        return Some(directa);
    }
    let (todas, nombre) = (directa.parent()?, directa.file_name()?.to_string_lossy());
    // La letra del disco a veces va en minúscula y a veces no.
    std::fs::read_dir(todas)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(&nombre))
        .map(|e| e.path())
}

/// Donde tendría que estar el archivo de esa conversación, aunque ni él ni su carpeta estén ya.
pub fn donde_iria(proyecto: &Path, id: &str) -> Option<PathBuf> {
    Some(carpeta(proyecto).or_else(|| carpeta_para(proyecto))?.join(format!("{id}.jsonl")))
}

fn carpeta_para(proyecto: &Path) -> Option<PathBuf> {
    let nombre: String = proyecto
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Some(crate::ias::casa()?.join(".claude").join("projects").join(nombre))
}

/// Donde Claude guarda cómo estaban los archivos que va a tocar en una conversación.
pub fn copias_de(id: &str) -> Option<PathBuf> {
    Some(crate::ias::casa()?.join(".claude").join("file-history").join(id))
}

/// Un hilo que pasa a trabajar en otra carpeta se lleva su conversación: Claude las busca según la carpeta.
pub fn muda(id: &str, de: &Path, a: &Path) -> io::Result<()> {
    let (Some(de), Some(a)) = (carpeta(de), carpeta(a).or_else(|| carpeta_para(a))) else { return Ok(()) };
    let suya = format!("{id}.jsonl");
    pon_al_dia(&de.join(&suya), &a.join(&suya))
}

/// La copia. Si ya estaba, le añade lo que le falte; si no es el principio de la misma, no la toca.
fn pon_al_dia(de: &Path, a: &Path) -> io::Result<()> {
    if !de.is_file() {
        return Ok(());
    }
    if !a.exists() {
        std::fs::create_dir_all(a.parent().unwrap_or(a))?;
        let a_medias = a.with_extension("lup");
        std::fs::copy(de, &a_medias)?;
        return std::fs::rename(&a_medias, a);
    }
    let mut nueva = BufReader::new(File::open(de)?);
    let mut antes = BufReader::new(File::open(a)?);
    let (mut unos, mut otros) = ([0; 64 * 1024], [0; 64 * 1024]);
    loop {
        let leidos = antes.read(&mut otros)?;
        if leidos == 0 {
            break;
        }
        if nueva.read_exact(&mut unos[..leidos]).is_err() || unos[..leidos] != otros[..leidos] {
            return Ok(());
        }
    }
    io::copy(&mut nueva, &mut File::options().append(true).open(a)?).map(drop)
}

/// El archivo donde Claude Code guarda esa conversación.
pub fn archivo_de(proyecto: &Path, id: &str) -> Option<PathBuf> {
    Some(carpeta(proyecto)?.join(format!("{id}.jsonl")))
}

/// Los archivos de todas las conversaciones de un proyecto, con la hora de lo último que pasó en cada una.
pub fn archivos(proyecto: &Path) -> Vec<(SystemTime, PathBuf)> {
    carpeta(proyecto)
        .and_then(|carpeta| std::fs::read_dir(carpeta).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|fin| fin == "jsonl"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect()
}

/// Las últimas conversaciones de un proyecto, de la más nueva a la más vieja.
pub fn lista(proyecto: &Path, cuantas: usize) -> Vec<Vieja> {
    let mut archivos = archivos(proyecto);
    archivos.sort_by(|a, b| b.0.cmp(&a.0));
    archivos
        .into_iter()
        .filter_map(|(cuando, ruta)| {
            let id = ruta.file_stem()?.to_string_lossy().into_owned();
            Some(Vieja { id, titulo: titulo_de(&ruta)?, cuando })
        })
        .take(cuantas)
        .collect()
}

/// Lo que ocupaba entera una conversación la última vez que contestó.
pub fn lo_que_llevaba(proyecto: &Path, id: &str) -> Option<u64> {
    lo_que_ocupa(&cola(&archivo_de(proyecto, id)?, COLA_CHARLA)?)
}

/// Lo que se habló justo antes de un mensaje, y ese mensaje con lo que vino después, sin pasar de `tope`. El
/// mensaje es el que empieza en ese byte. Dice también hasta qué byte ha llegado.
pub fn alrededor(ruta: &Path, mensaje: u64, tope: u64) -> Option<(Parte, Parte, u64)> {
    let hasta = (mensaje + DESDE_UNO).min(tope);
    let de = |desde, hasta| parte(ruta, desde, hasta, false);
    Some((de(mensaje.saturating_sub(ANTES_DE_UNO), mensaje)?, de(mensaje, hasta)?, hasta))
}

/// Si lo último que hizo fue resumir, no se sabe: lo que apunta ahí es solo el resumen, sin sus instrucciones.
fn lo_que_ocupa(texto_: &str) -> Option<u64> {
    let mut ocupado = None;
    for fila in filas(texto_).filter(|fila| fila["isSidechain"] != true) {
        match texto(&fila, "type") {
            "assistant" => ocupado = ocupa(&fila["message"]["usage"]).or(ocupado),
            "system" if texto(&fila, "subtype") == "compact_boundary" => ocupado = None,
            _ => {}
        }
    }
    ocupado
}

fn cola(ruta: &Path, maximo: u64) -> Option<String> {
    let largo = std::fs::metadata(ruta).ok()?.len();
    Some(trozo(ruta, largo.saturating_sub(maximo), largo)?.1)
}

/// Lo que se dijo en una conversación. De las larguísimas, el principio y el final: es donde se dice de qué van.
pub fn lo_dicho(proyecto: &Path, id: &str) -> Vec<Dicho> {
    archivo_de(proyecto, id).map(|ruta| lo_dicho_en(&ruta, PRINCIPIO, COLA_CHARLA)).unwrap_or_default()
}

fn lo_dicho_en(ruta: &Path, principio: u64, final_: u64) -> Vec<Dicho> {
    let Ok(largo) = std::fs::metadata(ruta).map(|datos| datos.len()) else { return vec![] };
    // La línea que se queda cortada por la mitad no se entiende, y se salta sola.
    let trozos = if largo <= principio + final_ { vec![(0, largo)] } else { vec![(0, principio), (largo - final_, largo)] };
    trozos
        .into_iter()
        .filter_map(|(desde, hasta)| trozo(ruta, desde, hasta))
        .flat_map(|(_, texto)| filas(&texto).flat_map(|fila| dichos(&fila)).collect::<Vec<_>>())
        .collect()
}

/// Lo que se habló en las líneas que empiezan en ese trozo del archivo. `ya_esta` si lo de antes de su resumen se lee
/// en otro archivo: lo último que se dijo se guarda con el resumen, y saldría dos veces.
pub fn parte(ruta: &Path, desde: u64, hasta: u64, ya_esta: bool) -> Option<Parte> {
    let (desde, texto) = trozo(ruta, desde, hasta)?;
    Some(Parte { desde, pasado: if ya_esta { lee_filas(sin_lo_guardado(filas(&texto))) } else { lee(&texto) } })
}

/// Sin los mensajes que la IA se guardó tal cual al resumir y que van otra vez detrás del resumen.
fn sin_lo_guardado(filas: impl Iterator<Item = Value>) -> impl Iterator<Item = Value> {
    let mut guardados = std::collections::HashSet::new();
    filas.filter(move |fila| {
        let suyos = fila["compactMetadata"]["preservedMessages"]["allUuids"].as_array();
        guardados.extend(suyos.into_iter().flatten().filter_map(Value::as_str).map(String::from));
        !guardados.contains(texto(fila, "uuid"))
    })
}

/// Las líneas que empiezan en ese trozo del archivo, y en qué byte empieza la primera.
fn trozo(ruta: &Path, desde: u64, hasta: u64) -> Option<(u64, String)> {
    let mut archivo = File::open(ruta).ok()?;
    // Un byte antes: si ahí acaba una línea, la primera de este trozo está entera.
    let antes = desde.saturating_sub(1);
    archivo.seek(SeekFrom::Start(antes)).ok()?;
    let mut bruto = Vec::with_capacity((hasta - antes) as usize);
    archivo.take(hasta - antes).read_to_end(&mut bruto).ok()?;
    let entera = match desde {
        0 => 0,
        _ => bruto.iter().position(|byte| *byte == b'\n').map_or(bruto.len(), |fin| fin + 1),
    };
    Some((antes + entera as u64, String::from_utf8_lossy(&bruto[entera..]).into_owned()))
}

/// El programa que tiene abierta esa conversación ahora mismo, si hay alguno. Claude Code deja una ficha
/// por cada una; si se cerró de golpe, la ficha se queda y por eso se mira que el proceso siga vivo.
pub fn abierta_en(id: &str) -> Option<&'static str> {
    let fichas = std::fs::read_dir(crate::ias::casa()?.join(".claude").join("sessions")).ok()?;
    fichas
        .flatten()
        .map(|entrada| entrada.path())
        .filter(|ruta| ruta.extension().is_some_and(|fin| fin == "json"))
        .filter_map(|ruta| std::fs::read_to_string(ruta).ok())
        .find_map(|ficha| {
            let (proceso, arranco, programa) = quien_la_tiene(&ficha, id)?;
            let nacio = sistema::nacio(proceso)?;
            arranco.is_none_or(|arranco| arranco == nacio).then_some(programa)
        })
}

/// De la ficha de una conversación abierta: qué proceso la tiene, cuándo arrancó y qué programa es.
fn quien_la_tiene(ficha: &str, id: &str) -> Option<(u32, Option<u64>, &'static str)> {
    let ficha: Value = serde_json::from_str(ficha).ok()?;
    if texto(&ficha, "sessionId") != id {
        return None;
    }
    let programa = match texto(&ficha, "entrypoint") {
        "claude-vscode" => t!("VS Code"),
        "cli" => t!("un terminal"),
        _ => t!("otro programa"),
    };
    Some((ficha["pid"].as_u64()?.try_into().ok()?, texto(&ficha, "procStart").parse().ok(), programa))
}

/// El nombre que le ha puesto Claude (o una persona) a una conversación, si ya tiene.
pub fn nombre_de(proyecto: &Path, id: &str) -> Option<String> {
    nombre_puesto(&cola(&archivo_de(proyecto, id)?, COLA_TITULO)?)
}

/// Cómo se llama la conversación de ese archivo, o lo último que se dijo si nadie le ha puesto nombre.
pub fn titulo_de(ruta: &Path) -> Option<String> {
    titulo(&cola(ruta, COLA_TITULO)?)
}

fn nombre_puesto(texto: &str) -> Option<String> {
    let [puesto, suyo, _] = titulos(texto);
    primero_con_algo([puesto, suyo])
}

/// El título que se le puso a mano, el que le puso Claude o lo último que se le dijo.
fn titulo(texto: &str) -> Option<String> {
    primero_con_algo(titulos(texto))
}

fn primero_con_algo<const N: usize>(titulos: [Option<String>; N]) -> Option<String> {
    titulos
        .into_iter()
        .flatten()
        .map(|t| recorta(t.split_whitespace().collect::<Vec<_>>().join(" ").trim(), 90))
        .find(|t| !t.is_empty())
}

fn titulos(texto_: &str) -> [Option<String>; 3] {
    let (mut puesto, mut suyo, mut ultimo) = (None, None, None);
    for fila in filas(texto_) {
        match texto(&fila, "type") {
            "custom-title" => puesto = Some(texto(&fila, "customTitle").to_string()),
            "ai-title" => suyo = Some(texto(&fila, "aiTitle").to_string()),
            "last-prompt" => ultimo = Some(como_se_escribe(texto(&fila, "lastPrompt"))),
            "user" if es_de_la_charla(&fila) => {
                let (dicho, _) = dicho_por_la_persona(&fila["message"]["content"]);
                if !dicho.is_empty() {
                    ultimo = Some(dicho);
                }
            }
            _ => {}
        }
    }
    [puesto, suyo, ultimo]
}

pub fn filas(texto: &str) -> impl Iterator<Item = Value> {
    texto.lines().filter_map(|linea| serde_json::from_str(linea).ok())
}

pub fn es_de_la_charla(fila: &Value) -> bool {
    ["isSidechain", "isMeta", "isCompactSummary", "isVisibleInTranscriptOnly"]
        .iter()
        .all(|marca| fila[marca] != true)
}

/// Lo que escribió la persona en esa línea: un mensaje, o el que mandó con la IA trabajando, que Claude guarda de
/// otra manera. Por ahí llegan también avisos de los ayudantes, y esos no los ha escrito nadie.
pub fn escrito_en(fila: &Value) -> Option<&Value> {
    let adjunto = &fila["attachment"];
    match texto(fila, "type") {
        "user" => Some(&fila["message"]["content"]),
        "attachment" => (texto(adjunto, "type") == "queued_command"
            && texto(adjunto, "commandMode") == "prompt"
            && matches!(texto(&adjunto["origin"], "kind"), "" | "human"))
        .then(|| &adjunto["prompt"]),
        _ => None,
    }
}

/// Lo que se dijo en una línea del archivo, en el orden en que se dijo. Lo que escribe el programa con la voz de
/// alguien, como «no hay conexión» o «lo has parado», no lo ha dicho nadie.
pub fn dichos(fila: &Value) -> Vec<Dicho> {
    if !es_de_la_charla(fila) {
        return vec![];
    }
    if let Some(escrito) = escrito_en(fila) {
        let (texto, _) = dicho_por_la_persona(escrito);
        let dicho = !texto.is_empty() && !texto.starts_with("[Request interrupted");
        return if dicho { vec![Dicho { es_tuyo: true, texto }] } else { vec![] };
    }
    let mensaje = &fila["message"];
    if texto(fila, "type") != "assistant" || texto(mensaje, "model") == "<synthetic>" {
        return vec![];
    }
    let bloques = mensaje["content"].as_array().into_iter().flatten();
    bloques
        .filter(|bloque| texto(bloque, "type") == "text")
        .map(|bloque| Dicho { es_tuyo: false, texto: sin_ellas(texto(bloque, "text")).into_owned() })
        .filter(|dicho| !dicho.texto.trim().is_empty())
        .collect()
}

/// Los segundos desde 1970 de una hora como la escribe Claude: «2026-12-27T10:15:00.000Z».
pub fn segundos(hora: &str) -> Option<u64> {
    let numero = |desde: usize, hasta: usize| hora.get(desde..hasta)?.parse::<u64>().ok();
    let (ano, mes, dia) = (numero(0, 4)?, numero(5, 7)?, numero(8, 10)?);
    let (horas, minutos, segundos) = (numero(11, 13)?, numero(14, 16)?, numero(17, 19)?);
    if ano < 1970 || !(1..=12).contains(&mes) {
        return None;
    }
    // El año empieza en marzo: así el día de más de los bisiestos va al final.
    let (ano, mes) = if mes > 2 { (ano, mes - 3) } else { (ano - 1, mes + 9) };
    let dias = ano * 365 + ano / 4 - ano / 100 + ano / 400 + (mes * 153 + 2) / 5 + dia;
    const HASTA_1970: u64 = 719_469;
    Some((dias - HASTA_1970) * 86_400 + horas * 3_600 + minutos * 60 + segundos)
}

fn lee(texto_: &str) -> Vec<Pasado> {
    lee_filas(filas(texto_))
}

fn lee_filas(filas: impl Iterator<Item = Value>) -> Vec<Pasado> {
    let mut pasado = Vec::new();
    for fila in filas {
        let antes = pasado.len();
        lee_una(&fila, &mut pasado);
        if let Some(hora) = segundos(texto(&fila, "timestamp")).filter(|_| pasado.len() > antes) {
            pasado.insert(antes, Pasado::Hora(hora));
        }
    }
    pasado
}

fn lee_una(fila: &Value, pasado: &mut Vec<Pasado>) {
    if fila["isCompactSummary"] == true {
        let (resumen, _) = dicho_por_la_persona(&fila["message"]["content"]);
        pasado.push(Pasado::Suceso(Suceso::Resumido(resumen)));
    }
    if let Some(aviso) = lo_de_fondo(fila) {
        return pasado.extend(aviso.map(|aviso| Pasado::Suceso(Suceso::Aviso(aviso))));
    }
    if !es_de_la_charla(fila) {
        return;
    }
    let contenido = &fila["message"]["content"];
    match texto(fila, "type") {
        "user" | "attachment" => {
            let Some(contenido) = escrito_en(fila) else { return };
            for bloque in contenido.as_array().into_iter().flatten() {
                if texto(bloque, "type") == "tool_result" {
                    pasado.push(Pasado::Suceso(Suceso::Resultado {
                        id: texto(bloque, "tool_use_id").into(),
                        texto: texto_de_resultado(&bloque["content"]),
                        error: bloque["is_error"] == true,
                    }));
                }
            }
            let (dicho, imagenes) = dicho_por_la_persona(contenido);
            match dicho.as_str() {
                // El archivo de una que se ha vaciado empieza así, y ahí no hay nada de lo de antes.
                VACIA => pasado.push(Pasado::Suceso(Suceso::DeNuevo)),
                // Que ha resumido ya lo dice ella aparte.
                "/compact" => {}
                "" if imagenes == 0 => {}
                _ => {
                    pasado.push(Pasado::Persona { texto: dicho, imagenes });
                    // De lo que se escribe con ella trabajando no se guarda cómo estaba todo.
                    let numero = fila["uuid"].as_str().filter(|_| texto(fila, "type") == "user");
                    pasado.extend(numero.map(|suyo| Pasado::Suceso(Suceso::Numero(suyo.into()))));
                }
            }
        }
        "assistant" => {
            for bloque in contenido.as_array().into_iter().flatten() {
                match texto(bloque, "type") {
                    "text" => {
                        pasado.push(Pasado::Suceso(Suceso::Texto(texto(bloque, "text").into())));
                        pasado.push(Pasado::Suceso(Suceso::FinTexto));
                    }
                    "tool_use" => pasado.push(Pasado::Suceso(Suceso::Herramienta {
                        id: texto(bloque, "id").into(),
                        nombre: texto(bloque, "name").into(),
                        entrada: bloque["input"].clone(),
                    })),
                    _ => {}
                }
            }
        }
        "system" if texto(fila, "subtype") == "compact_boundary" => {
            pasado.push(Pasado::Suceso(Suceso::Resumido(String::new())));
        }
        _ => {}
    }
}

/// Lo que se le dice a la IA cuando acaba algo que dejó de fondo no lo ha escrito nadie: se cuenta como cuando pasa. De
/// un agente que acaba bien no se dice nada, que ya lo cuenta ella.
fn lo_de_fondo(fila: &Value) -> Option<Option<String>> {
    const NOTA: &str = "<task-notification>";
    if fila["isSidechain"] == true {
        return None;
    }
    let adjunto = &fila["attachment"];
    let escrito = if texto(fila, "type") == "attachment" { &adjunto["prompt"] } else { &fila["message"]["content"] };
    let dicho = match escrito {
        Value::Array(trozos) => trozos.iter().map(|trozo| texto(trozo, "text")).find(|dicho| !dicho.is_empty())?,
        otro => otro.as_str()?,
    };
    let dicho = dicho.trim_start().strip_prefix(NOTA)?;
    let entre = |nombre: &str| {
        let (_, detras) = dicho.split_once(&format!("<{nombre}>"))?;
        Some(detras.split_once(&format!("</{nombre}>"))?.0.trim())
    };
    let cuenta = entre("summary").unwrap_or_default();
    let es_agente = cuenta.starts_with("Agent ");
    let como = match entre("status") {
        Some("failed") => HA_FALLADO_DE_FONDO,
        _ if es_agente => return Some(None),
        Some("completed") => ACABA_DE_FONDO,
        Some(_) => SE_HA_PARADO_DE_FONDO,
        None => return Some(None),
    };
    // «Background command "Compilar" completed (exit code 0)»: lo suyo va entre comillas.
    let frase = cuenta.split_once('"').and_then(|(_, detras)| Some(detras.rsplit_once('"')?.0)).unwrap_or_default();
    Some(Some(dice_de_fondo(como, frase)))
}

/// Lo que escribió la persona, sin las notas que el programa mete en medio.
pub fn dicho_por_la_persona(contenido: &Value) -> (String, usize) {
    let (mut textos, mut imagenes) = (Vec::new(), 0);
    match contenido {
        Value::String(texto) => textos.push(sin_notas(texto)),
        Value::Array(bloques) => {
            for bloque in bloques {
                match texto(bloque, "type") {
                    "text" => textos.push(sin_notas(texto(bloque, "text"))),
                    "image" => imagenes += 1,
                    _ => {}
                }
            }
        }
        _ => {}
    }
    textos.retain(|t| !t.is_empty());
    (textos.join("\n\n"), imagenes)
}

const NOTAS: [&str; 9] = [
    "system-reminder",
    "ide_opened_file",
    "ide_selection",
    "command-message",
    "command-args",
    "local-command-stdout",
    "local-command-caveat",
    "local-command-stderr",
    "task-notification",
];

fn sin_notas(texto: &str) -> String {
    if let Some(de_lup) = como_se_veia(texto) {
        return de_lup;
    }
    let mut limpio = texto.to_string();
    for nota in NOTAS {
        let (abre, cierra) = (format!("<{nota}>"), format!("</{nota}>"));
        while let Some(inicio) = limpio.find(&abre) {
            let fin = limpio[inicio..]
                .find(&cierra)
                .map_or(limpio.len(), |fin| inicio + fin + cierra.len());
            limpio.replace_range(inicio..fin, "");
        }
    }
    como_se_escribe(limpio.replace("<command-name>", "").replace("</command-name>", "").trim())
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::*;

    const CHARLA: &str = r#"{"type":"ai-title","aiTitle":"Arreglar el inicio"}
{"type":"user","message":{"role":"user","content":"<system-reminder>nada</system-reminder>hola\n"}}
{"type":"user","isMeta":true,"message":{"role":"user","content":"oculto"}}
{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""},{"type":"text","text":"Voy."},{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"a.md"}}]}}
{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"uno"}]}]}}
{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"de un ayudante"}]}}
{"type":"user","message":{"content":[{"type":"image","source":{}},{"type":"text","text":"mira esto"}]}}
esto no es json"#;

    #[test]
    fn lee_solo_lo_que_se_dijo() {
        let p = lee(CHARLA);
        assert_eq!(p.len(), 6, "{p:#?}");
        assert_eq!(p[0], Pasado::Persona { texto: "hola".into(), imagenes: 0 });
        assert_eq!(p[1], Pasado::Suceso(Suceso::Texto("Voy.".into())));
        assert!(matches!(&p[4], Pasado::Suceso(Suceso::Resultado { texto, error: false, .. }) if texto == "uno"));
        assert_eq!(p[5], Pasado::Persona { texto: "mira esto".into(), imagenes: 1 });
    }

    #[test]
    fn lo_que_acaba_de_fondo_se_cuenta_igual_que_cuando_paso() {
        let nota = |como: &str, cuenta: &str| {
            let dicho = format!("<task-notification>\n<task-id>b1</task-id>\n<status>{como}</status>\n<summary>{cuenta}</summary>\n</task-notification>");
            json!({"type":"user","message":{"role":"user","content":dicho}}).to_string()
        };
        let aviso = |como: &str| vec![Pasado::Suceso(Suceso::Aviso(dice_de_fondo(como, "Compilar")))];
        let orden = "Background command \"Compilar\" completed (exit code 0)";
        assert_eq!(lee(&nota("completed", orden)), aviso(ACABA_DE_FONDO));
        assert_eq!(lee(&nota("failed", orden)), aviso(HA_FALLADO_DE_FONDO));
        assert_eq!(lee(&nota("killed", orden)), aviso(SE_HA_PARADO_DE_FONDO));
        // De un agente que acaba bien no se dice nada, y lo que ella escribe después sí se lee.
        let sigue = json!({"type":"assistant","message":{"content":[{"type":"text","text":"Ya está compilado."}]}});
        let todo = format!("{}\n{sigue}", nota("completed", "Agent \"Contar\" completed"));
        assert_eq!(lee(&todo), [Pasado::Suceso(Suceso::Texto("Ya está compilado.".into())), Pasado::Suceso(Suceso::FinTexto)]);
        // Escrito dentro de otra cosa, es de la persona.
        let suyo = json!({"type":"user","message":{"role":"user","content":"¿Qué es <task-notification>?"}}).to_string();
        assert!(matches!(&lee(&suyo)[..], [Pasado::Persona { .. }, ..]));
    }

    #[test]
    fn de_una_larguisima_se_leen_el_principio_y_el_final() {
        let ruta = std::env::temp_dir().join(format!("lup-lo-dicho-{}.jsonl", std::process::id()));
        let lineas: Vec<String> =
            (0..100).map(|n| json!({"type":"user","message":{"role":"user","content":format!("mensaje {n}")}}).to_string()).collect();
        std::fs::write(&ruta, lineas.join("\n") + "\n").unwrap();
        let lee = |principio, final_| lo_dicho_en(&ruta, principio, final_).into_iter().map(|uno| uno.texto).collect::<Vec<_>>();
        let una = lineas[50].len() as u64 + 1;
        let (todos, pocos) = (lee(1_000_000, 1_000_000), lee(una * 2, una * 2 + 5));
        std::fs::remove_file(&ruta).unwrap();
        assert_eq!((todos.len(), todos[99].as_str()), (100, "mensaje 99"));
        assert_eq!(pocos, ["mensaje 0", "mensaje 1", "mensaje 98", "mensaje 99"]);
    }

    /// La línea de un mensaje mandado con la IA trabajando.
    fn en_cola(prompt: Value, modo: &str, de: &str) -> Value {
        json!({"type": "attachment", "attachment": {
            "type": "queued_command", "prompt": prompt, "commandMode": modo, "origin": {"kind": de},
        }})
    }

    #[test]
    fn lo_que_se_manda_con_la_ia_trabajando_tambien_se_dijo() {
        let persona = |texto: &str, imagenes| Pasado::Persona { texto: texto.into(), imagenes };
        let suelto = en_cola(json!("y que sea azul"), "prompt", "human");
        assert_eq!(lee(&suelto.to_string()), [persona("y que sea azul", 0)]);
        let con_foto = json!([{"type": "image", "source": {}}, {"type": "text", "text": "así"}]);
        let con_foto = en_cola(con_foto, "prompt", "human");
        assert_eq!(lee(&con_foto.to_string()), [persona("así", 1)]);
        // Lo que avisa un ayudante llega por el mismo sitio, y no lo ha escrito nadie.
        for aviso in [
            en_cola(json!("ya está"), "task-notification", "task-notification"),
            en_cola(json!("hola"), "prompt", "peer"),
        ] {
            assert_eq!((lee(&aviso.to_string()), dichos(&aviso)), (vec![], vec![]));
        }
        assert_eq!(dichos(&suelto), [Dicho { es_tuyo: true, texto: "y que sea azul".into() }]);
    }

    #[test]
    fn se_dijo_lo_que_se_escribio_y_nada_mas() {
        let dicho: Vec<Dicho> = filas(CHARLA).flat_map(|fila| dichos(&fila)).collect();
        let uno = |es_tuyo, texto: &str| Dicho { es_tuyo, texto: texto.into() };
        assert_eq!(dicho, [uno(true, "hola"), uno(false, "Voy."), uno(true, "mira esto")]);
        let del_programa = r#"{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"API Error"}]}}
{"type":"user","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}
{"type":"user","isCompactSummary":true,"message":{"content":"El resumen de todo"}}
{"type":"user","message":{"content":"<task-notification>ha acabado</task-notification>"}}"#;
        assert_eq!(filas(del_programa).flat_map(|fila| dichos(&fila)).count(), 0);
    }

    #[test]
    fn las_horas_se_entienden() {
        assert_eq!(segundos("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(segundos("2000-02-29T12:00:01.500Z"), Some(951_825_601));
        assert_eq!(segundos("2024-03-01T00:00:00Z"), Some(1_709_251_200));
        assert_eq!(segundos("2026-12-27T10:15:00.000Z"), Some(1_798_366_500));
        for mala in ["", "ayer", "2026-13-01T00:00:00Z", "2026-12-27", "ññññññññññññ"] {
            assert_eq!(segundos(mala), None, "{mala}");
        }
    }

    #[test]
    fn alrededor_de_un_mensaje_esta_lo_de_antes_y_lo_de_despues() {
        let ruta = std::env::temp_dir().join(format!("lup-alrededor-{}.jsonl", std::process::id()));
        let dice = |texto: &str| format!("{}\n", json!({"type": "user", "message": {"content": texto}}));
        let (uno, dos, tres) = (dice("uno"), dice("dos"), dice("tres"));
        std::fs::write(&ruta, format!("{uno}{dos}{tres}")).unwrap();
        let persona = |texto: &str| Pasado::Persona { texto: texto.into(), imagenes: 0 };
        let (byte, largo) = (uno.len() as u64, (uno.len() + dos.len() + tres.len()) as u64);
        let (antes, despues, hasta) = alrededor(&ruta, byte, largo).unwrap();
        assert_eq!(antes, Parte { desde: 0, pasado: vec![persona("uno")] });
        assert_eq!(despues, Parte { desde: byte, pasado: vec![persona("dos"), persona("tres")] });
        assert_eq!(hasta, largo);
        // Lo que ya está en la pantalla no se trae dos veces.
        let (_, despues, _) = alrededor(&ruta, byte, largo - tres.len() as u64).unwrap();
        assert_eq!(despues.pasado, [persona("dos")]);
        std::fs::remove_file(ruta).ok();
    }

    #[test]
    fn vaciarla_o_resumirla_no_se_lee_como_si_la_persona_lo_hubiera_dicho() {
        let vaciada = r#"{"type":"user","isMeta":true,"message":{"content":"<local-command-caveat>nada</local-command-caveat>"}}
{"type":"user","message":{"content":"<command-name>/clear</command-name>\n<command-message>clear</command-message>\n<command-args></command-args>"}}
{"type":"user","message":{"content":"hola"}}
{"type":"user","message":{"content":"<command-name>/compact</command-name>"}}"#;
        assert_eq!(lee(vaciada), [
            Pasado::Suceso(Suceso::DeNuevo),
            Pasado::Persona { texto: "hola".into(), imagenes: 0 },
        ]);
        // Sin nada encima no sale ni la raya.
        assert_eq!(crate::charla::Charla::de_antes(lee(vaciada)).piezas.len(), 1);
    }

    #[test]
    fn de_lo_que_resumio_se_lee_el_resumen_y_de_cada_mensaje_su_numero() {
        let guardado = r#"{"type":"user","uuid":"m1","message":{"content":"hola"}}
{"type":"attachment","uuid":"m2","attachment":{"type":"queued_command","prompt":"y otra","commandMode":"prompt"}}
{"type":"system","subtype":"compact_boundary","uuid":"r"}
{"type":"user","uuid":"m3","isCompactSummary":true,"isVisibleInTranscriptOnly":true,"message":{"content":"Se saludó."}}"#;
        let persona = |texto: &str| Pasado::Persona { texto: texto.into(), imagenes: 0 };
        assert_eq!(lee(guardado), [
            persona("hola"),
            Pasado::Suceso(Suceso::Numero("m1".into())),
            // Escrito con ella trabajando: ahí no se puede volver.
            persona("y otra"),
            Pasado::Suceso(Suceso::Resumido(String::new())),
            Pasado::Suceso(Suceso::Resumido("Se saludó.".into())),
        ]);
    }

    #[test]
    fn sabe_cuanto_ocupaba_por_su_ultima_respuesta() {
        let respuesta = |leido: u64, de_ayudante: bool| {
            let gasto = serde_json::json!({"input_tokens":2,"cache_read_input_tokens":leido,"cache_creation_input_tokens":100,"output_tokens":30});
            serde_json::json!({"type":"assistant","isSidechain":de_ayudante,"message":{"content":[],"usage":gasto}}).to_string()
        };
        let resumida = r#"{"type":"system","subtype":"compact_boundary","compactMetadata":{"postTokens":7566}}"#.to_string();
        let fallida = r#"{"type":"assistant","message":{"content":[],"usage":{"input_tokens":0,"output_tokens":0}}}"#.to_string();
        let ocupa = |filas: &[String]| lo_que_ocupa(&filas.join("\n"));
        let hablada = [respuesta(20_000, false), respuesta(50_000, false), respuesta(900, true), fallida];
        assert_eq!(ocupa(&hablada), Some(50_132));
        assert_eq!(ocupa(&[respuesta(50_000, false), resumida.clone()]), None);
        assert_eq!(ocupa(&[respuesta(50_000, false), resumida, respuesta(9_000, false)]), Some(9_132));
        assert_eq!(ocupa(&[CHARLA.into()]), None);
    }

    #[test]
    fn un_ayudante_nombrado_se_lee_como_se_escribio() {
        let guardado = r#"{"type":"user","message":{"content":"@agent-panadero haz pan"}}"#;
        assert_eq!(lee(guardado), [Pasado::Persona { texto: "@panadero haz pan".into(), imagenes: 0 }]);
        let ultimo = r#"{"type":"last-prompt","lastPrompt":"@agent-panadero haz pan"}"#;
        assert_eq!(titulos(ultimo)[2].as_deref(), Some("@panadero haz pan"));
    }

    #[test]
    fn se_sabe_que_programa_tiene_abierta_una_conversacion() {
        let ficha = r#"{"pid":18760,"sessionId":"f45d","procStart":"134427726246943905","entrypoint":"claude-vscode","status":"busy"}"#;
        assert_eq!(quien_la_tiene(ficha, "f45d"), Some((18760, Some(134427726246943905), "VS Code")));
        assert_eq!(quien_la_tiene(ficha, "otra"), None);
        assert_eq!(quien_la_tiene(r#"{"pid":7,"sessionId":"f45d","entrypoint":"nuevo"}"#, "f45d"), Some((7, None, "otro programa")));
        assert_eq!(quien_la_tiene("a medio escribir {", "f45d"), None);
    }

    #[test]
    fn el_titulo_puesto_a_mano_manda() {
        assert_eq!(titulo(CHARLA).as_deref(), Some("Arreglar el inicio"));
        let con_mano = format!("{CHARLA}\n{{\"type\":\"custom-title\",\"customTitle\":\"El mío\"}}");
        assert_eq!(titulo(&con_mano).as_deref(), Some("El mío"));
        assert_eq!(titulo(r#"{"type":"user","message":{"content":"solo esto"}}"#).as_deref(), Some("solo esto"));
        assert_eq!(titulo(""), None);
    }

    #[test]
    fn el_nombre_es_solo_el_que_alguien_le_puso() {
        assert_eq!(nombre_puesto(CHARLA).as_deref(), Some("Arreglar el inicio"));
        assert_eq!(nombre_puesto(r#"{"type":"user","message":{"content":"solo esto"}}"#), None);
        assert_eq!(nombre_puesto("{\"type\":\"ai-title\",\"aiTitle\":\"  \"}"), None);
    }

    #[test]
    fn al_mudarse_la_conversacion_va_entera_y_no_pisa_otra() {
        let sitio = std::env::temp_dir().join(format!("lup-muda-{}", std::process::id()));
        std::fs::create_dir_all(&sitio).unwrap();
        let (de, a) = (sitio.join("una.jsonl"), sitio.join("otra carpeta").join("una.jsonl"));
        let lee = |ruta: &Path| std::fs::read_to_string(ruta).unwrap();
        pon_al_dia(&de, &a).unwrap();
        assert!(!a.exists());
        std::fs::write(&de, "uno\n").unwrap();
        pon_al_dia(&de, &a).unwrap();
        assert_eq!(lee(&a), "uno\n");
        // Sigue allí, y al volver trae lo nuevo.
        std::fs::write(&a, "uno\ndos\n").unwrap();
        pon_al_dia(&a, &de).unwrap();
        assert_eq!(lee(&de), "uno\ndos\n");
        // Una más corta, o que ha ido por otro lado, no quita nada de la que está.
        std::fs::write(&de, "uno\n").unwrap();
        pon_al_dia(&de, &a).unwrap();
        std::fs::write(&de, "uno\ntres\ny cuatro\n").unwrap();
        pon_al_dia(&de, &a).unwrap();
        assert_eq!(lee(&a), "uno\ndos\n");
        std::fs::remove_dir_all(sitio).ok();
    }

    #[test]
    fn de_un_archivo_enorme_solo_lee_el_final() {
        let ruta = std::env::temp_dir().join(format!("lup-cola-{}.jsonl", std::process::id()));
        let fila = format!("{{\"type\":\"x\",\"relleno\":\"{}\"}}\n", "ñ".repeat(500));
        std::fs::write(&ruta, format!("{}{CHARLA}", fila.repeat(200))).unwrap();
        let final_ = cola(&ruta, 3000).unwrap();
        assert!(final_.len() <= 3100);
        assert_eq!(lee(&final_).len(), 6);
        std::fs::remove_file(ruta).ok();
    }
}
