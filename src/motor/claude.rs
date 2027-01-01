// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La lengua de Claude Code cuando se le lleva desde fuera (`--output-format stream-json`).
//!
//! Comprobado con la versión 2.1.358: las pruebas de abajo usan líneas suyas, recortadas.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde_json::{Value, json};

use super::{
    Agente, Aparte, Capacidades, ClaseOpcion, ClasePermiso, DICHO_POR_LUP, DICHO_QUE_NO, DeQuien, DeSiempre, Encargo, Final, Imagen,
    Lengua, Limite, Modelo, Movil, Opcion, OpcionPermiso, Orden, OrdenDeIa, Permiso, Pregunta, RESUME, Respuesta, Retoma,
    Suceso, YA_NO_ESTA, avisos_claude, conexiones, en_llano, permisos_claude, texto, textos,
};
use super::conexiones::CONEXION;
use super::habilidades::Habilidades;
use super::imagenes::las_trae;
use crate::agentes::donde_escribe;
use crate::encierro::Encierro;
use crate::historial::dicho_por_la_persona;
use crate::idioma::{di, t};
use crate::largos::cache::Cache;
use crate::lleno::Lleno;

/// Lo que apunta como dicho por la persona cuando se le para.
const PARADO: &str = "[Request interrupted";

/// Cómo empieza el número de cuando se le pregunta cómo está puesto, para reconocer su respuesta.
const COMO: &str = "lup-como";
/// Y el de cuando se le pregunta cuánto lleva lleno el chat.
const CUANTO: &str = "lup-cuanto";
/// Y los de cuando se le pide que se pueda seguir desde el móvil, o que deje de poderse.
const MOVIL: &str = "lup-movil";
const SIN_MOVIL: &str = "lup-sin-movil";
/// Y los de cuando se retira algo que se le ha escrito.
const RETIRA: &str = "lup-retira";
/// Y los de cuando se le dice que deje de proponer el mensaje siguiente, o que siga.
const PROPONE: &str = "lup-propone";

#[derive(Default)]
pub struct Claude {
    /// Ya ha dicho algo: a partir de ahí atiende a lo que se le pida.
    ha_hablado: bool,
    pedidos: u32,
    /// Mensajes que ya han llegado trozo a trozo: su copia entera no se repite.
    a_trozos: HashSet<String>,
    interrumpido: bool,
    /// Lo que tiene en marcha por detrás: su número y su frase.
    de_fondo: Vec<DeFondo>,
    /// Lo último que ha dejado de estar ahí: de ello puede faltar que diga cómo ha acabado.
    idas: Vec<DeFondo>,
    elegido: bool,
    de_siempre: Option<DeSiempre>,
    /// Los cambios a los que aún no ha contestado, y cómo quedaría con cada uno.
    cambios: HashMap<String, Suceso>,
    /// A cuántos se espera, y lo que se le ha mandado mientras tanto.
    cambiando: usize,
    esperan: Vec<Value>,
    /// Cuánto le cabe a este chat, y si al llenarse lo resume ella. No se sabe hasta que lo dice.
    cabe: Option<(u64, bool)>,
    /// Lo que se le ha mandado desde aquí. Repite todo lo que le llega: lo que no esté, viene del móvil.
    mios: HashSet<String>,
    /// De eso, lo que se le ha escrito mientras trabajaba y aún no ha leído.
    a_mitad: HashSet<String>,
    /// Acaba de resumir: lo siguiente que meta por su cuenta es el resumen.
    ha_resumido: bool,
    /// Dónde se sigue desde el móvil, y cuál de las veces que se ha encendido es.
    enlace: Option<(String, u64)>,
    /// La única carpeta en la que puede cambiar archivos.
    encierro: Option<Encierro>,
    /// Las que ha usado: si una va aparte, se ve como un ayudante.
    habilidades: Habilidades,
    /// Si al acabar cada turno tiene que proponer el mensaje siguiente.
    propone: bool,
}

pub fn argumentos(
    retoma: Option<Retoma>,
    modelo: Option<&str>,
    esfuerzo: Option<&str>,
    modo: &str,
) -> Vec<String> {
    let mut args: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--include-partial-messages",
        "--verbose",
        "--permission-prompt-tool",
        "stdio",
        "--permission-mode",
        modo,
        // No le deja hacer nada más: es para que luego, a mitad del chat, se le pueda decir que no pregunte.
        "--allow-dangerously-skip-permissions",
        // Repite lo que se le escribe: así se ve también lo que llega desde el móvil.
        "--replay-user-messages",
    ]
    .map(String::from)
    .to_vec();
    if let Some(modelo) = modelo {
        args.extend(["--model".into(), modelo.into()]);
    }
    if let Some(esfuerzo) = esfuerzo {
        args.extend(["--effort".into(), esfuerzo.into()]);
    }
    if let Some(Retoma { sesion, hasta }) = retoma {
        args.extend(["--resume".into(), sesion.into()]);
        if let Some(hasta) = hasta {
            // En otra aparte: la de antes se queda entera, con lo que vino después.
            args.extend(["--resume-session-at".into(), hasta.into(), "--fork-session".into()]);
        }
    }
    args
}

impl Claude {
    /// `elegido` es que se le ha pedido un modelo o cuánto piensa, o que sigue una conversación de antes: con lo
    /// que se abra no es lo suyo de siempre.
    pub fn nueva(elegido: bool) -> Self {
        Self { elegido, ..Default::default() }
    }

    /// Hay que decírselo al nacer: es entonces cuando se le pide que avise antes de cada cosa que haga.
    pub fn encerrado(self, encierro: Option<Encierro>) -> Self {
        Self { encierro, ..self }
    }

    /// Que al acabar cada turno diga qué cree que se le va a pedir. Gasta un poco del plan. Se le dice al saludarla y no
    /// con una opción del programa: las versiones que no lo conocen se lo saltan, y con una opción no se abrirían.
    pub fn que_proponga(self, propone: bool) -> Self {
        Self { propone, ..self }
    }

    fn control(&mut self, pedido: Value) -> Value {
        self.pide("lup", pedido)
    }

    fn pide(&mut self, que: &str, pedido: Value) -> Value {
        self.pedidos += 1;
        json!({"type": "control_request", "request_id": format!("{que}-{}", self.pedidos), "request": pedido})
    }

    /// Con qué modelo está y cuánto piensa. Se le pregunta porque puede no ser lo que se le ha pedido.
    fn como_esta(&mut self) -> Value {
        self.pide(COMO, json!({"subtype": "get_settings"}))
    }

    /// Cuánto lleva lleno el chat y cuánto le cabe. Contesta sin gastar nada, también antes de hablar.
    fn cuanto_lleva(&mut self) -> Value {
        self.pide(CUANTO, json!({"subtype": "get_context_usage"}))
    }

    /// Lo que contesta. Lo que cabe no es lo que dice al acabar un turno: ahí cuenta lo que da de sí el modelo, y
    /// ella resume bastante antes.
    fn mide(&mut self, dicho: &Value) -> Vec<Suceso> {
        let cabe = dicho["autoWindowAhead"].as_u64().or(dicho["maxTokens"].as_u64()).unwrap_or_default();
        self.cabe = Some((cabe, dicho["isAutoCompactEnabled"] == true));
        // Si ya ha hablado, la misma cuenta que mientras habla: si no, bajaría un poco al acabar.
        let lleva = ocupa(&dicho["apiUsage"]).or(dicho["totalTokens"].as_u64());
        lleva.and_then(|lleva| self.lleno(lleva)).into_iter().collect()
    }

    fn lleno(&self, lleva: u64) -> Option<Suceso> {
        let (cabe, se_resume) = self.cabe?;
        Lleno::nuevo(lleva, cabe, se_resume).map(Suceso::Lleno)
    }

    /// Otro modelo, o pensar más o menos.
    fn cambia(&mut self, pedido: Value, queda: Suceso) -> Vec<Value> {
        self.cambiando += 1;
        self.elegido = true;
        let pide = self.control(pedido);
        self.cambios.insert(texto(&pide, "request_id").into(), queda);
        vec![pide]
    }

    /// No lo hace en orden: hasta que no contesta al cambio, a cómo está puesto diría lo de antes, y un mensaje lo
    /// contestaría el otro modelo.
    fn ha_cambiado(&mut self) -> Vec<Value> {
        self.cambiando = self.cambiando.saturating_sub(1);
        if self.cambiando > 0 { vec![] } else { self.sigue() }
    }

    /// Se mira cómo ha quedado y sale lo que esperaba.
    fn sigue(&mut self) -> Vec<Value> {
        let mut manda = vec![self.como_esta(), self.cuanto_lleva()];
        manda.append(&mut self.esperan);
        manda
    }

    /// Lo que contesta a encender lo del móvil.
    fn del_movil(&mut self, respuesta: &Value) -> Movil {
        let dicho = &respuesta["response"];
        if texto(respuesta, "subtype") == "error" {
            return Movil::Falla(sin_movil_porque(texto(respuesta, "error")));
        }
        let enlace = texto(dicho, "session_url");
        if !enlace.starts_with("https://") {
            return Movil::Falla(t!("No ha dicho dónde se sigue.").into());
        }
        self.enlace = Some((enlace.into(), dicho["bridge_epoch"].as_u64().unwrap_or_default()));
        Movil::Puesto(enlace.into())
    }

    /// Algo le ha pasado a la conexión con el móvil.
    fn va_el_movil(&mut self, linea: &Value) -> Option<Movil> {
        let (enlace, vez) = self.enlace.clone()?;
        if linea["bridge_epoch"].as_u64().is_some_and(|suya| suya != vez) {
            return None;
        }
        let queda = match texto(linea, "state") {
            "policy_disabled" => Movil::Falla(t!("Tu cuenta de Claude lo tiene desactivado.").into()),
            "failed" if texto(linea, "failure_kind") == "ended_elsewhere" => Movil::Apagado,
            "failed" => return Some(Movil::Cortado),
            "connected" if linea["recovered"] == true => return Some(Movil::Puesto(enlace)),
            _ => return None,
        };
        self.enlace = None;
        Some(queda)
    }

    /// Lo que repite de lo que le han escrito. Solo se cuenta lo que no ha salido de aquí.
    fn repetido(&mut self, linea: &Value) -> Vec<Suceso> {
        let de_una_persona = texto(&linea["origin"], "kind") == "human" && linea["isSynthetic"] != true;
        let (numero, mio) = (texto(linea, "uuid"), self.mios.remove(texto(linea, "uuid")));
        if self.a_mitad.remove(numero) {
            return vec![Suceso::Leido(numero.into())];
        }
        if mio {
            return vec![Suceso::Numero(numero.into())];
        }
        let (texto, imagenes) = dicho_por_la_persona(&linea["message"]["content"]);
        if !de_una_persona || (texto.is_empty() && imagenes == 0) {
            return vec![];
        }
        vec![Suceso::Persona { texto, imagenes }, Suceso::Numero(numero.into())]
    }

    /// Cómo va algo que se le ha escrito. Lo cuenta de todo: solo hace falta de lo que se le escribe mientras trabaja.
    fn va_lo_escrito(&mut self, numero: &str, como: &str) -> Vec<Suceso> {
        let suceso: fn(String) -> Suceso = match como {
            "started" | "completed" => Suceso::Leido,
            "cancelled" => Suceso::Devuelto,
            _ => return vec![],
        };
        if self.a_mitad.remove(numero) { vec![suceso(numero.into())] } else { vec![] }
    }

    fn contestado(&mut self, respuesta: &Value) -> Vec<Suceso> {
        let dicho = &respuesta["response"];
        if dicho["cancelled"] == true {
            return self.va_lo_escrito(texto(dicho, "message_uuid"), "cancelled");
        }
        if texto(respuesta, "request_id").starts_with(MOVIL) {
            return vec![Suceso::Movil(self.del_movil(respuesta))];
        }
        if texto(respuesta, "request_id").starts_with(CONEXION) {
            return conexiones::contesta(respuesta).map(Suceso::Conexiones).into_iter().collect();
        }
        if texto(respuesta, "subtype") == "error" {
            // Una versión que no sabe decir cómo está no ha fallado en nada que se le haya pedido. Lo del móvil ya se
            // dio por apagado al pedirlo. Y lo que no sabe retirar, lo lee.
            let calla = [COMO, CUANTO, SIN_MOVIL, RETIRA, PROPONE].iter().any(|que| texto(respuesta, "request_id").starts_with(que));
            return if calla { vec![] } else { vec![Suceso::Aviso(texto(respuesta, "error").into())] };
        }
        if dicho["models"].is_array() {
            return vec![Suceso::Lista(Capacidades { de_siempre: self.de_siempre.take(), ..capacidades(dicho) })];
        }
        if dicho["maxTokens"].is_u64() {
            return self.mide(dicho);
        }
        // Ahí vienen todos los ajustes de la persona: solo se miran estos dos.
        let puesto = &dicho["applied"];
        let Some(modelo) = puesto["model"].as_str() else { return vec![] };
        let esfuerzo = puesto["effort"].as_str().map(String::from);
        if !self.elegido {
            self.de_siempre = Some(DeSiempre { modelo: modelo.into(), esfuerzo: esfuerzo.clone() });
        }
        vec![Suceso::Modelo(modelo.into()), Suceso::Esfuerzo(esfuerzo)]
    }

    fn mensaje_entero(&self, linea: &Value) -> Vec<Suceso> {
        let mensaje = &linea["message"];
        // Lo que cuenta de un fallo lo repite al acabar el turno, y es entonces cuando se enseña.
        let ya_visto = self.a_trozos.contains(texto(mensaje, "id")) || linea["is_api_error_message"] == true;
        if let Some(suyo) = linea["parent_tool_use_id"].as_str() {
            return de_un_agente(suyo, mensaje);
        }
        let mut sucesos = Vec::new();
        for bloque in mensaje["content"].as_array().into_iter().flatten() {
            match texto(bloque, "type") {
                "tool_use" => sucesos.push(Suceso::Herramienta {
                    id: texto(bloque, "id").into(),
                    nombre: texto(bloque, "name").into(),
                    entrada: bloque["input"].clone(),
                }),
                "text" if !ya_visto => {
                    sucesos.push(Suceso::Texto(texto(bloque, "text").into()));
                    sucesos.push(Suceso::FinTexto);
                }
                _ => {}
            }
        }
        sucesos
    }

    fn trozo(&mut self, linea: &Value) -> Vec<Suceso> {
        if !linea["parent_tool_use_id"].is_null() {
            return vec![];
        }
        let evento = &linea["event"];
        match texto(evento, "type") {
            "message_start" => {
                self.a_trozos.insert(texto(&evento["message"], "id").into());
                // Al acabar algo de fondo sigue ella sola, sin que nadie le escriba.
                let gasto = &evento["message"]["usage"];
                let lleno = ocupa(gasto).and_then(|lleva| self.lleno(lleva));
                let cache = Cache::de_claude(gasto).map(Suceso::Cache);
                [Suceso::Empieza].into_iter().chain(lleno).chain(cache).collect()
            }
            "message_delta" => {
                ocupa(&evento["usage"]).and_then(|lleva| self.lleno(lleva)).into_iter().collect()
            }
            "content_block_start" if texto(&evento["content_block"], "type") == "thinking" => {
                vec![Suceso::Pensando(String::new())]
            }
            "content_block_delta" => {
                let delta = &evento["delta"];
                match texto(delta, "type") {
                    "text_delta" => vec![Suceso::Texto(texto(delta, "text").into())],
                    "thinking_delta" => vec![Suceso::Pensando(texto(delta, "thinking").into())],
                    _ => vec![],
                }
            }
            "content_block_stop" => vec![Suceso::FinTexto],
            _ => vec![],
        }
    }

    fn permiso(linea: &Value) -> Suceso {
        let pedido = &linea["request"];
        let entrada = pedido["input"].clone();
        let nombre = texto(pedido, "tool_name");
        let clase = match nombre {
            "AskUserQuestion" => ClasePermiso::Preguntas(preguntas(&entrada)),
            "ExitPlanMode" => ClasePermiso::Plan(texto(&entrada, "plan").into()),
            _ => ClasePermiso::Accion,
        };
        let mut opciones = vec![OpcionPermiso::nueva("si", t!("Permitir"), ClaseOpcion::Permitir)];
        let delicado = clase == ClasePermiso::Accion && permisos_claude::es_delicado(pedido);
        // Lo delicado se decide cada vez.
        let vetado = delicado || pedido["suppress_always_allow_rule"] == true || pedido["managed_rules_only"] == true;
        if let (ClasePermiso::Accion, false) = (&clase, vetado)
            && let Some((nombre, detalle)) = permisos_claude::siempre(&pedido["permission_suggestions"])
        {
            opciones.push(OpcionPermiso { detalle, ..OpcionPermiso::nueva("siempre", &nombre, ClaseOpcion::PermitirSiempre) });
        }
        opciones.push(OpcionPermiso::nueva("no", t!("No"), ClaseOpcion::Negar));
        Suceso::Permiso(Permiso {
            id: texto(linea, "request_id").into(),
            herramienta: nombre.into(),
            entrada,
            opciones,
            de: pedido["agent_id"].as_str().map(Into::into),
            avisos: permisos_claude::avisos(pedido),
            delicado,
            clase,
            // Hacen falta tal cual para contestar «siempre».
            para_contestar: pedido["permission_suggestions"].clone(),
        })
    }

    /// Algo de lo que hacía de fondo ha acabado. Lo de los ayudantes de sus ayudantes no se cuenta, ni que uno suyo haya
    /// acabado bien: eso ya se ve en su fila.
    fn acaba_de_fondo(&self, linea: &Value) -> Vec<Suceso> {
        let id = texto(linea, "task_id");
        let suya = self.de_fondo.iter().chain(&self.idas).find(|una| una.id == id);
        let Some(DeFondo { frase, es_agente, .. }) = suya else { return vec![] };
        let como = match texto(linea, "status") {
            "failed" => super::HA_FALLADO_DE_FONDO,
            _ if *es_agente => return vec![],
            "completed" => super::ACABA_DE_FONDO,
            _ => super::SE_HA_PARADO_DE_FONDO,
        };
        vec![Suceso::Aviso(super::dice_de_fondo(como, frase))]
    }
}

/// Lo que ocupa una respuesta suya: lo que ha leído, sacado o no de lo que tenía guardado, y lo que ha escrito.
pub fn ocupa(gasto: &Value) -> Option<u64> {
    let partes = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens", "output_tokens"];
    Some(partes.iter().filter_map(|parte| gasto[parte].as_u64()).sum()).filter(|todo| *todo > 0)
}

/// Algo que tiene en marcha por detrás: una orden o un agente.
struct DeFondo {
    id: String,
    frase: String,
    es_agente: bool,
}

/// Lo que dice que tiene en marcha por detrás, menos lo suyo de siempre, que no es un encargo.
fn tareas_de_fondo(linea: &Value) -> Vec<DeFondo> {
    linea["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|tarea| tarea["ambient"] != true)
        .map(|tarea| DeFondo {
            id: texto(tarea, "task_id").into(),
            frase: texto(tarea, "description").into(),
            es_agente: texto(tarea, "task_type") == "local_agent",
        })
        .collect()
}

fn aparte(id: &str, que: Aparte) -> Suceso {
    Suceso::Aparte { id: id.into(), que }
}

fn hace(id: &str, suceso: Suceso) -> Suceso {
    aparte(id, Aparte::Hace(Box::new(suceso)))
}

/// Para que guarde cómo estaba cada archivo antes de tocarlo, como hace en el terminal: es lo que deja volver atrás.
pub const CON_PUNTOS: (&str, &str) = ("CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING", "1");

/// Lo que se le pone al abrirlo. Los pasos que le quedan, en los modelos nuevos, no se los apunta si no se le pide.
pub fn entorno(con_pasos: bool) -> Vec<(&'static str, &'static str)> {
    [CON_PUNTOS].into_iter().chain(con_pasos.then_some(("CLAUDE_CODE_ENABLE_TODO_TOOLS", "1"))).collect()
}

/// Un mensaje de un agente. Su texto llega siempre entero, no a trozos.
fn de_un_agente(suyo: &str, mensaje: &Value) -> Vec<Suceso> {
    let modelo = mensaje["model"].as_str().map(|modelo| aparte(suyo, Aparte::Modelo(modelo.into())));
    let mut sucesos: Vec<Suceso> = modelo.into_iter().collect();
    for bloque in mensaje["content"].as_array().into_iter().flatten() {
        let dicho = texto(bloque, "text");
        match texto(bloque, "type") {
            "tool_use" => sucesos.push(hace(suyo, Suceso::Herramienta {
                id: texto(bloque, "id").into(),
                nombre: texto(bloque, "name").into(),
                entrada: bloque["input"].clone(),
            })),
            "thinking" => sucesos.push(hace(suyo, Suceso::Pensando(texto(bloque, "thinking").into()))),
            "text" if !dicho.trim().is_empty() => {
                sucesos.push(hace(suyo, Suceso::Texto(dicho.into())));
                sucesos.push(hace(suyo, Suceso::FinTexto));
            }
            _ => {}
        }
    }
    sucesos
}

/// Pone en marcha un agente, o una orden que se queda de fondo. Las que no se quedan son un paso como los demás.
fn empieza_aparte(linea: &Value) -> Option<Suceso> {
    let (id, tipo) = (linea["tool_use_id"].as_str()?, linea["subagent_type"].as_str());
    let de_fondo = linea["is_backgrounded"] != false;
    if linea["ambient"] == true || (tipo.is_none() && !de_fondo) {
        return None;
    }
    Some(aparte(id, Aparte::Empieza(Encargo {
        tarea: texto(linea, "description").into(),
        tipo: tipo.map(Into::into),
        encargo: texto(linea, "prompt").into(),
        para: linea["task_id"].as_str().map(Into::into),
        de_fondo,
    })))
}

fn lo_gastado(linea: &Value) -> Option<Suceso> {
    Some(aparte(linea["tool_use_id"].as_str()?, Aparte::Gasta(linea["usage"]["total_tokens"].as_u64()?)))
}

fn acaba_aparte(linea: &Value) -> Vec<Suceso> {
    let Some(id) = linea["tool_use_id"].as_str() else { return vec![] };
    let como = match texto(linea, "status") {
        "completed" => Final::Bien,
        "failed" => Final::Mal,
        _ => Final::Parado,
    };
    let acaba = aparte(id, Aparte::Acaba { como, dice: texto(linea, "summary").into() });
    lo_gastado(linea).into_iter().chain([acaba]).collect()
}

/// Lo que le contesta una herramienta que pone algo en marcha es para ella, en inglés y con sus números. A la persona se
/// le da lo que ha dicho el agente o, si sigue, nada.
fn en_claro(dicho: String, mas: &Value) -> String {
    if dicho.starts_with("Async agent launched") {
        String::new()
    } else if dicho.starts_with("Command running in background") {
        t!("Sigue de fondo.").into()
    } else if mas["agentId"].is_string() && mas["content"].is_array() {
        texto_de_resultado(&mas["content"])
    } else {
        dicho
    }
}

impl Lengua for Claude {
    fn abierta(&self) -> bool {
        self.ha_hablado
    }

    fn saludo(&mut self) -> Vec<Value> {
        // Contesta en orden: al decir lo que sabe hacer ya se sabe con qué modelo.
        let mut saludo = json!({"subtype": "initialize"});
        if self.encierro.is_some() {
            saludo["hooks"] = avisos_claude::lo_que_se_pide();
        }
        if self.propone {
            saludo["promptSuggestions"] = json!(true);
        }
        vec![self.como_esta(), self.control(saludo), self.cuanto_lleva()]
    }

    fn oye(&mut self, linea: &Value) -> (Vec<Suceso>, Vec<Value>) {
        self.ha_hablado = true;
        let sucesos = match (texto(linea, "type"), texto(linea, "subtype")) {
            ("control_response", _) => {
                let respuesta = &linea["response"];
                let mut sucesos = self.contestado(respuesta);
                let Some(cambio) = self.cambios.remove(texto(respuesta, "request_id")) else {
                    return (sucesos, vec![]);
                };
                if texto(respuesta, "subtype") == "error" {
                    sucesos.push(Suceso::Rechaza(Box::new(cambio)));
                }
                return (sucesos, self.ha_cambiado());
            }
            ("control_request", _) => match texto(&linea["request"], "subtype") {
                "can_use_tool" => vec![Self::permiso(linea)],
                "hook_callback" => return (vec![], vec![avisos_claude::contesta(linea, self.encierro.as_ref())]),
                // Algo que esta versión no sabe hacer: se le dice, para que no se quede esperando.
                otro => {
                    let no = json!({"type": "control_response", "response": {
                        "subtype": "error", "request_id": linea["request_id"],
                        "error": format!("Lup no sabe hacer «{otro}»")}});
                    return (vec![], vec![no]);
                }
            },
            ("prompt_suggestion", _) => vec![Suceso::Propone(texto(linea, "suggestion").into())],
            ("control_cancel_request", _) => {
                vec![Suceso::PermisoRetirado(texto(linea, "request_id").into())]
            }
            ("system", "init") => {
                let sucesos = vec![
                    Suceso::Sesion(texto(linea, "session_id").into()),
                    Suceso::Modelo(texto(linea, "model").into()),
                    Suceso::Modo(texto(linea, "permissionMode").into()),
                ];
                // Recién abierta aún puede no saber desde cuándo resume, y cree que le cabe más.
                return (sucesos, vec![self.cuanto_lleva()]);
            }
            ("system", "status") if linea["permissionMode"].is_string() => {
                vec![Suceso::Modo(texto(linea, "permissionMode").into())]
            }
            ("system", "compact_boundary") => {
                self.ha_resumido = true;
                vec![Suceso::Resumido(String::new())]
            }
            ("conversation_reset", _) => vec![Suceso::DeNuevo],
            // Lo cuenta cada poco mientras espera; los demás reintentos son de segundos y no hay nada que decir.
            ("system", "api_retry") => linea["usage_limit"]["resets_at"].as_u64().map(Suceso::EsperaAlPlan).into_iter().collect(),
            ("system", "background_tasks_changed") => {
                const IDAS: usize = 20;
                let siguen = tareas_de_fondo(linea);
                let antes = std::mem::replace(&mut self.de_fondo, siguen).into_iter();
                let idas: Vec<_> = antes.filter(|una| !self.de_fondo.iter().any(|otra| otra.id == una.id)).collect();
                let hay = Suceso::DeFondo(self.de_fondo.iter().map(|una| una.frase.clone()).collect());
                let sucesos = [hay].into_iter().chain(idas.iter().map(|una| Suceso::YaNoSigue(una.id.clone()))).collect();
                self.idas.extend(idas);
                self.idas.drain(..self.idas.len().saturating_sub(IDAS));
                sucesos
            }
            ("system", "task_started") => empieza_aparte(linea).into_iter().collect(),
            ("system", "task_progress") => lo_gastado(linea).into_iter().collect(),
            ("system", "task_notification") => acaba_aparte(linea).into_iter().chain(self.acaba_de_fondo(linea)).collect(),
            ("stream_event", _) => self.trozo(linea),
            ("assistant", _) => self.mensaje_entero(linea),
            ("command_lifecycle", _) => self.va_lo_escrito(texto(linea, "command_uuid"), texto(linea, "state")),
            ("system", "bridge_state") => self.va_el_movil(linea).map(Suceso::Movil).into_iter().collect(),
            ("user", _) if linea["isReplay"] == true => self.repetido(linea),
            ("user", _) if linea["parent_tool_use_id"].is_string() => {
                let suyo = texto(linea, "parent_tool_use_id");
                resultados(linea).into_iter().map(|suceso| hace(suyo, suceso)).collect()
            }
            ("user", _) if linea["isSynthetic"] == true && std::mem::take(&mut self.ha_resumido) => {
                vec![Suceso::Resumido(dicho_por_la_persona(&linea["message"]["content"]).0)]
            }
            ("user", _) => {
                // Lo dice justo antes de acabar, también si lo han parado desde el móvil.
                self.interrumpido |= dicho_por_la_persona(&linea["message"]["content"]).0.starts_with(PARADO);
                resultados(linea)
            }
            ("rate_limit_event", _) => {
                let limites = limites(&linea["rate_limit_info"]);
                if limites.is_empty() { vec![] } else { vec![Suceso::Limites(limites)] }
            }
            ("result", subtipo) => {
                self.a_trozos.clear();
                // Lo ha parado la persona, o lo ha dejado para contestar a algo que no podía esperar.
                let lo_deja = texto(linea, "terminal_reason").starts_with("aborted");
                let cortado = std::mem::take(&mut self.interrumpido) || lo_deja;
                let mal = linea["is_error"].as_bool().unwrap_or(subtipo != "success");
                let error = (mal && !cortado).then(|| motivo(linea, subtipo));
                return (vec![Suceso::FinTurno { error }], vec![self.cuanto_lleva()]);
            }
            _ => vec![],
        };
        (self.habilidades.repasa(sucesos), vec![])
    }

    fn dice(&mut self, orden: Orden) -> Vec<Value> {
        let espera = match orden {
            Orden::Modelo(_) | Orden::Esfuerzo(_) => false,
            Orden::Mensaje { .. } | Orden::AMitad { .. } | Orden::Resume => self.cambiando > 0,
            // Lo que se pide después de un mensaje va después.
            _ => !self.esperan.is_empty(),
        };
        let lineas = self.en_su_lengua(orden);
        if espera {
            self.esperan.extend(lineas);
            return vec![];
        }
        lineas
    }

    fn paciencia(&self) -> Option<Duration> {
        (self.cambiando > 0).then_some(super::PACIENCIA)
    }

    fn se_cansa(&mut self) -> (Vec<Suceso>, Vec<Value>) {
        self.cambiando = 0;
        (vec![], self.sigue())
    }
}

impl Claude {
    /// Un mensaje de aquí, con su número: al leerlo, lo repite con el mismo.
    fn escrito(&mut self, numero: String, texto: &str, imagenes: &[Imagen]) -> Value {
        let imagen = |imagen: &Imagen| {
            json!({"type": "image", "source": {"type": "base64", "media_type": imagen.tipo, "data": imagen.base64}})
        };
        let letra = (!texto.is_empty()).then(|| json!({"type": "text", "text": texto}));
        let contenido: Vec<Value> = imagenes.iter().map(imagen).chain(letra).collect();
        self.mios.insert(numero.clone());
        json!({"type": "user", "parent_tool_use_id": null, "session_id": "", "uuid": numero,
            "message": {"role": "user", "content": contenido}})
    }

    fn en_su_lengua(&mut self, orden: Orden) -> Vec<Value> {
        match orden {
            Orden::Mensaje { texto, imagenes } => {
                self.interrumpido = false;
                vec![self.escrito(uuid::Uuid::new_v4().to_string(), &texto, &imagenes)]
            }
            Orden::AMitad { id, texto, imagenes, ya } => {
                self.a_mitad.insert(id.clone());
                let mut linea = self.escrito(id, &texto, &imagenes);
                linea["priority"] = json!(if ya { "now" } else { "next" });
                vec![linea]
            }
            Orden::Retira(id) => {
                vec![self.pide(RETIRA, json!({"subtype": "cancel_async_message", "message_uuid": id}))]
            }
            Orden::Responder { permiso, respuesta } => {
                let entrada = &permiso.entrada;
                let respuesta = match (respuesta, &permiso.clase) {
                    (Respuesta::Opcion(id), _) if id == "si" => {
                        json!({"behavior": "allow", "updatedInput": entrada})
                    }
                    (Respuesta::Opcion(id), _) if id == "siempre" => {
                        json!({"behavior": "allow", "updatedInput": entrada,
                            "updatedPermissions": permiso.para_contestar})
                    }
                    (Respuesta::Respuestas(dichas), ClasePermiso::Preguntas(preguntas)) => {
                        let respuestas: serde_json::Map<String, Value> = preguntas
                            .iter()
                            .zip(dichas)
                            .map(|(pregunta, dicha)| (pregunta.texto.clone(), Value::String(dicha)))
                            .collect();
                        let mut entrada = entrada.clone();
                        entrada["answers"] = Value::Object(respuestas);
                        json!({"behavior": "allow", "updatedInput": entrada})
                    }
                    (Respuesta::No(porque), _) if porque.starts_with(DICHO_POR_LUP) => {
                        json!({"behavior": "deny", "message": porque})
                    }
                    (Respuesta::No(porque), _) if !porque.is_empty() => {
                        json!({"behavior": "deny", "message": format!("{} {porque}", di(DICHO_QUE_NO))})
                    }
                    _ => json!({"behavior": "deny", "message": di(DICHO_QUE_NO)}),
                };
                vec![json!({"type": "control_response", "response": {
                    "subtype": "success", "request_id": permiso.id, "response": respuesta}})]
            }
            Orden::Interrumpir => {
                self.interrumpido = true;
                vec![self.control(json!({"subtype": "interrupt"}))]
            }
            Orden::PararFondo => {
                let ids: Vec<String> = self.de_fondo.iter().map(|una| una.id.clone()).collect();
                ids.iter().map(|id| self.control(json!({"subtype": "stop_task", "task_id": id}))).collect()
            }
            Orden::ParaUno(id) => vec![self.control(json!({"subtype": "stop_task", "task_id": id}))],
            Orden::Resume => self.en_su_lengua(Orden::Mensaje { texto: RESUME.into(), imagenes: vec![] }),
            Orden::Modelo(modelo) => {
                self.cambia(json!({"subtype": "set_model", "model": modelo}), Suceso::Modelo(modelo))
            }
            Orden::Esfuerzo(nivel) => {
                let pedido = json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": nivel}});
                self.cambia(pedido, Suceso::Esfuerzo(Some(nivel)))
            }
            Orden::Modo(modo) => {
                vec![self.control(json!({"subtype": "set_permission_mode", "mode": modo}))]
            }
            Orden::Movil(Some(nombre)) => {
                vec![self.pide(MOVIL, json!({"subtype": "remote_control", "enabled": true, "name": nombre}))]
            }
            Orden::Movil(None) => {
                self.enlace = None;
                vec![self.pide(SIN_MOVIL, json!({"subtype": "remote_control", "enabled": false}))]
            }
            Orden::Conexiones(que) => vec![self.pide(CONEXION, que.en_su_lengua())],
            Orden::Objetivo(objetivo) => {
                let texto = format!("/goal {}", objetivo.as_deref().unwrap_or("clear"));
                self.en_su_lengua(Orden::Mensaje { texto, imagenes: vec![] })
            }
            Orden::Propone(si) => {
                vec![self.pide(PROPONE, json!({"subtype": "apply_flag_settings", "settings": {"promptSuggestionEnabled": si}}))]
            }
        }
    }
}

/// Por qué no se puede seguir en el móvil, si es de lo que se sabe decir en claro.
fn sin_movil_porque(dicho: &str) -> String {
    if dicho.contains("subscription") {
        t!("Hace falta un plan de pago de Claude, y haber entrado con esa cuenta.").into()
    } else if dicho.contains("organization's policy") {
        t!("Tu organización lo tiene desactivado.").into()
    } else {
        dicho.into()
    }
}

fn motivo(linea: &Value, subtipo: &str) -> String {
    let dicho = texto(linea, "result");
    if !dicho.is_empty() {
        return dicho.into();
    }
    let errores: Vec<&str> = linea["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    // Lo segundo, si se vuelve a un mensaje que ya no está en su archivo.
    const YA_NO: [&str; 2] = ["No conversation found with session ID", "No message found with message.uuid of"];
    if errores.iter().any(|error| YA_NO.iter().any(|ya_no| error.starts_with(ya_no))) {
        YA_NO_ESTA.into()
    } else if errores.is_empty() {
        t!("Ha acabado con un error ({subtipo}).")
    } else {
        errores.join("\n")
    }
}

/// Si se va a pagar por uso, con una clave que la persona tenga puesta en los ajustes de Claude. Lo dice al saludar, antes
/// de gastar nada. De la cuenta no se mira nada más.
fn cobra(cuenta: &Value) -> Option<bool> {
    let (clave, con_que) = (texto(cuenta, "apiKeySource"), texto(cuenta, "tokenSource"));
    let con_clave = !matches!(clave, "" | "none" | "oauth") || con_que.starts_with("ANTHROPIC_AUTH_TOKEN") || con_que == "apiKeyHelper";
    // En una nube de empresa tampoco se paga con el plan.
    let en_una_nube = !matches!(texto(cuenta, "apiProvider"), "" | "firstParty");
    if con_clave || en_una_nube {
        return Some(true);
    }
    (!matches!(con_que, "" | "none")).then_some(false)
}

fn capacidades(respuesta: &Value) -> Capacidades {
    let lista = |clave: &str| respuesta[clave].as_array().map_or(&[][..], Vec::as_slice).iter();
    Capacidades {
        modelos: lista("models")
            .map(|m| Modelo {
                valor: texto(m, "value").into(),
                nombre: texto(m, "displayName").into(),
                detalle: texto(m, "description").into(),
                esfuerzos: textos(&m["supportedEffortLevels"]),
                antiguo: m["overflow"] == true,
            })
            .collect(),
        ordenes: lista("commands").filter(|c| se_ensena(c)).map(orden).collect(),
        agentes: agentes(lista("agents")),
        de_siempre: None,
        cobra: cobra(&respuesta["account"]),
    }
}

/// Así llama Claude a un ayudante que se nombra en un mensaje: «@agent-panadero». En Lup se escribe sin eso.
pub const AGENTE: &str = "agent-";

/// Lo escrito, con los ayudantes nombrados como los entiende Claude.
pub fn con_sus_agentes(texto: &str, agentes: &[Agente]) -> String {
    let mut dicho = texto.to_string();
    // De atrás adelante: así lo que se mete no mueve lo que falta por mirar.
    for (arroba, _) in texto.rmatch_indices('@') {
        if nombrado_en(texto, arroba).is_some_and(|nombre| agentes.iter().any(|uno| uno.nombre == nombre)) {
            dicho.insert_str(arroba + 1, AGENTE);
        }
    }
    dicho
}

/// Al revés, para leer lo que quedó guardado.
pub fn como_se_escribe(texto: &str) -> String {
    let mut dicho = texto.to_string();
    for (arroba, _) in texto.rmatch_indices('@') {
        let suyo = nombrado_en(texto, arroba).and_then(|nombre| nombre.strip_prefix(AGENTE));
        if suyo.is_some_and(|nombre| !nombre.is_empty()) {
            dicho.replace_range(arroba + 1..arroba + 1 + AGENTE.len(), "");
        }
    }
    dicho
}

/// A quién se nombra con esa arroba, si no es la de un correo ni la de un archivo.
fn nombrado_en(texto: &str, arroba: usize) -> Option<&str> {
    let pegada = texto[..arroba].chars().next_back().is_some_and(char::is_alphanumeric);
    let detras = &texto[arroba + 1..];
    let acaba = detras.find(|letra: char| !letra.is_alphanumeric() && !"-_:".contains(letra));
    let nombre = detras[..acaba.unwrap_or(detras.len())].trim_end_matches(':');
    let mut sigue = detras[nombre.len()..].chars();
    let es_archivo = match sigue.next() {
        Some('/' | '\\') => true,
        Some('.') => sigue.next().is_some_and(char::is_alphanumeric),
        _ => false,
    };
    (!pegada && !nombre.is_empty() && !es_archivo).then_some(nombre)
}

/// Primero los de la persona y los del proyecto. Los que trae Claude, detrás y contados en español.
fn agentes<'a>(todos: impl Iterator<Item = &'a Value>) -> Vec<Agente> {
    let (mut suyos, mut de_claude) = (vec![], vec![]);
    for agente in todos {
        let (nombre, detalle) = (texto(agente, "name"), texto(agente, "description"));
        match en_llano::ayudante(nombre, detalle) {
            // El que vale para todo se llama como él y hace lo que ya hace él.
            Some(_) if nombre == "claude" => {}
            Some(detalle) => de_claude.push(Agente { nombre: nombre.into(), detalle: detalle.into() }),
            None => suyos.push(Agente { nombre: nombre.into(), detalle: detalle.into() }),
        }
    }
    suyos.append(&mut de_claude);
    suyos
}

/// Algunas son para sus programas y no para una persona, y otras ya solo dicen que se han quitado. El modelo y
/// cuánto piensa se eligen en la lista de Lup; escritas a mano, le llegan igual.
fn se_ensena(orden: &Value) -> bool {
    let (nombre, detalle) = (texto(orden, "name"), texto(orden, "description"));
    let suya = nombre.starts_with("__") || nombre == "workflow-launch-exec";
    let de_lup = orden["builtin"] == true && ["model", "effort"].contains(&nombre);
    !suya && !de_lup && !detalle.starts_with("(removed)") && !detalle.starts_with("Renamed to ")
}

fn orden(c: &Value) -> OrdenDeIa {
    let larga = texto(c, "description");
    // Al final dice de quién es, y eso ya se cuenta aparte.
    let entera = larga.strip_suffix(texto(c, "descriptionEnding")).unwrap_or(larga);
    let corta = Some(texto(c, "menuDescription")).filter(|corta| !corta.is_empty());
    let nombre = texto(c, "name");
    let otros = textos(&c["aliases"]);
    // Las que vienen de la cuenta pueden ser de Anthropic o de la persona.
    let de_anthropic = |nombre: &str| nombre.starts_with("anthropic-skills:");
    let de_claude = c["builtin"] == true || de_anthropic(nombre) || otros.iter().any(|otro| de_anthropic(otro));
    let de = match texto(c, "source") {
        "project" => DeQuien::Proyecto,
        "" => DeQuien::Ia,
        _ if de_claude => DeQuien::Ia,
        _ => DeQuien::Tuya,
    };
    let pide = texto(c, "argumentHint");
    let en_llano = match de {
        DeQuien::Ia => en_llano::orden(nombre),
        _ => en_llano::habilidad(nombre, entera).map(|detalle| (detalle, pide)),
    };
    let (detalle, pide) = en_llano.unwrap_or((corta.unwrap_or(entera).trim(), pide));
    OrdenDeIa { nombre: nombre.into(), detalle: detalle.into(), pide: pide.into(), otros, de }
}

fn preguntas(entrada: &Value) -> Vec<Pregunta> {
    entrada["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| Pregunta {
            texto: texto(p, "question").into(),
            varias: p["multiSelect"].as_bool().unwrap_or(false),
            opciones: p["options"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|o| Opcion {
                    valor: texto(o, "label").into(),
                    nombre: texto(o, "label").into(),
                    detalle: texto(o, "description").into(),
                })
                .collect(),
        })
        .collect()
}

fn limites(info: &Value) -> Vec<Limite> {
    [("five_hour", "5 horas", 5 * 3_600), ("seven_day", "Semana", 7 * 86_400)]
        .iter()
        .filter_map(|(clave, nombre, dura)| {
            let ventana = &info["unifiedWindows"][clave];
            Some(Limite {
                nombre,
                usado: ventana["utilization"].as_f64()? as f32,
                renueva: ventana["resetsAt"].as_i64().unwrap_or(0),
                dura: *dura,
            })
        })
        .collect()
}

/// El texto de un resultado: a veces es una frase y a veces una lista de bloques.
pub fn texto_de_resultado(contenido: &Value) -> String {
    match contenido {
        Value::String(texto) => texto.clone(),
        Value::Array(bloques) => bloques
            .iter()
            .map(|b| match texto(b, "type") {
                "text" => texto(b, "text"),
                "image" => "[imagen]",
                _ => "",
            })
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn resultados(linea: &Value) -> Vec<Suceso> {
    linea["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| texto(b, "type") == "tool_result")
        .flat_map(|b| {
            let (id, dicho) = (texto(b, "tool_use_id"), texto_de_resultado(&b["content"]));
            let escribe = donde_escribe(&dicho).map(|donde| aparte(id, Aparte::Escribe(donde)));
            escribe.into_iter().chain(las_trae(id, &b["content"])).chain([Suceso::Resultado {
                id: id.into(),
                texto: en_claro(dicho, &linea["tool_use_result"]),
                error: b["is_error"].as_bool().unwrap_or(false),
            }])
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::motor::Imagen;

    fn oye(claude: &mut Claude, linea: Value) -> Vec<Suceso> {
        claude.oye(&linea).0
    }

    #[test]
    fn se_sabe_si_se_va_a_pagar_por_uso_antes_de_mandar_nada() {
        // Como lo cuenta la 2.1.356 al saludar.
        assert_eq!(cobra(&json!({"tokenSource": "claude.ai", "subscriptionType": "max", "apiProvider": "firstParty"})), Some(false));
        assert_eq!(cobra(&json!({"tokenSource": "none", "apiKeySource": "ANTHROPIC_API_KEY", "apiProvider": "firstParty"})), Some(true));
        assert_eq!(cobra(&json!({"tokenSource": "ANTHROPIC_AUTH_TOKEN", "apiKeySource": "none", "apiProvider": "firstParty"})), Some(true));
        assert_eq!(cobra(&json!({"tokenSource": "none", "apiKeySource": "apiKeyHelper"})), Some(true));
        assert_eq!(cobra(&json!({"apiProvider": "bedrock"})), Some(true));
        // Sin haber entrado, o si no lo dice, no se sabe.
        for no_se_sabe in [json!({"tokenSource": "none", "apiProvider": "firstParty"}), Value::Null] {
            assert_eq!(cobra(&no_se_sabe), None);
        }
    }

    #[test]
    fn el_texto_que_llega_a_trozos_no_se_repite_con_el_mensaje_entero() {
        let mut c = Claude::default();
        oye(&mut c, json!({"type":"stream_event","parent_tool_use_id":null,"event":{"type":"message_start","message":{"id":"m1"}}}));
        let trozo = oye(&mut c, json!({"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"listo"}}}));
        assert_eq!(trozo, [Suceso::Texto("listo".into())]);
        let entero = oye(&mut c, json!({"type":"assistant","parent_tool_use_id":null,"message":{"id":"m1","content":[{"type":"text","text":"listo"}]}}));
        assert_eq!(entero, []);
    }

    #[test]
    fn un_mensaje_que_no_ha_venido_a_trozos_si_se_ensena() {
        let entero = oye(&mut Claude::default(), json!({"type":"assistant","parent_tool_use_id":null,"message":{"id":"m2","content":[{"type":"text","text":"Sin saldo"}]}}));
        assert_eq!(entero, [Suceso::Texto("Sin saldo".into()), Suceso::FinTexto]);
    }

    #[test]
    fn un_fallo_no_se_lee_dos_veces() {
        // Recortado de lo que cuenta la 2.1.356 sin haber entrado.
        let dicho = "Not logged in · Please run /login";
        let mut c = Claude::default();
        let entero = json!({"type":"assistant","parent_tool_use_id":null,"error":"authentication_failed","is_api_error_message":true,"message":{"id":"m3","content":[{"type":"text","text":dicho}]}});
        assert_eq!(oye(&mut c, entero), []);
        let fin = json!({"type":"result","subtype":"success","is_error":true,"result":dicho});
        assert_eq!(oye(&mut c, fin), [Suceso::FinTurno { error: Some(dicho.into()) }]);
    }

    #[test]
    fn pide_permiso_y_se_contesta_con_lo_mismo_que_pedia() {
        let mut c = Claude::default();
        let entrada = json!({"file_path":"C:\\x\\hola.txt","content":"hola\n"});
        let sucesos = oye(&mut c, json!({"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Write","input":entrada,"permission_suggestions":[{"type":"setMode","mode":"acceptEdits","destination":"session"}],"tool_use_id":"t1"}}));
        let [Suceso::Permiso(permiso)] = &sucesos[..] else { panic!("{sucesos:?}") };
        assert_eq!(permiso.opciones.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["si", "siempre", "no"]);

        let si = c.dice(Orden::Responder { permiso: permiso.clone(), respuesta: Respuesta::Opcion("si".into()) });
        assert_eq!(si[0]["response"]["request_id"], "r1");
        assert_eq!(si[0]["response"]["response"], json!({"behavior":"allow","updatedInput":entrada}));

        let siempre = c.dice(Orden::Responder { permiso: permiso.clone(), respuesta: Respuesta::Opcion("siempre".into()) });
        assert_eq!(siempre[0]["response"]["response"]["updatedPermissions"][0]["mode"], "acceptEdits");

        let no = c.dice(Orden::Responder { permiso: permiso.clone(), respuesta: Respuesta::No("Mejor en otra carpeta".into()) });
        assert_eq!(no[0]["response"]["response"], json!({"behavior":"deny","message":"La persona ha dicho que no. Mejor en otra carpeta"}));
        // Si contesta Lup, no se le achaca a la persona.
        let dicho = format!("{DICHO_POR_LUP} es para subir cosas.");
        let no = c.dice(Orden::Responder { permiso: permiso.clone(), respuesta: Respuesta::No(dicho.clone()) });
        assert_eq!(no[0]["response"]["response"], json!({"behavior":"deny","message":dicho}));
    }

    #[test]
    fn lo_que_no_ofrece_para_siempre_no_se_pone() {
        let botones = |pedido: Value| {
            let mut linea = json!({"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"x"}}});
            linea["request"].as_object_mut().unwrap().extend(pedido.as_object().unwrap().clone());
            let sucesos = oye(&mut Claude::default(), linea);
            let [Suceso::Permiso(permiso)] = &sucesos[..] else { panic!("{sucesos:?}") };
            (permiso.opciones.iter().map(|o| o.id.clone()).collect::<Vec<_>>(), permiso.delicado)
        };
        let ls = json!([{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"ls"}],"behavior":"allow","destination":"localSettings"}]);
        assert_eq!(botones(json!({"permission_suggestions":ls})), (vec!["si".into(), "siempre".into(), "no".into()], false));
        assert_eq!(botones(json!({"permission_suggestions":[]})), (vec!["si".into(), "no".into()], false));
        let vetado = json!({"permission_suggestions":ls,"suppress_always_allow_rule":true});
        assert_eq!(botones(vetado), (vec!["si".into(), "no".into()], false));
        let delicado = json!({"permission_suggestions":ls,"default_to_no":true});
        assert_eq!(botones(delicado), (vec!["si".into(), "no".into()], true));
    }

    #[test]
    fn cuenta_lo_que_sigue_de_fondo_y_avisa_al_acabar() {
        let mut c = Claude::default();
        let tarea = json!({"task_id":"b2my1yzs5","task_type":"local_bash","description":"Sleep 12 seconds then print hecho"});
        let s = oye(&mut c, json!({"type":"system","subtype":"background_tasks_changed","tasks":[tarea,{"task_id":"z","ambient":true,"description":"suyo"}]}));
        assert_eq!(s, [Suceso::DeFondo(vec!["Sleep 12 seconds then print hecho".into()])]);
        // El turno acaba y la tarea sigue: se puede parar.
        assert_eq!(oye(&mut c, json!({"type":"result","subtype":"success","is_error":false})), [Suceso::FinTurno { error: None }]);
        let para = c.dice(Orden::PararFondo);
        assert_eq!((para.len(), para[0]["request"].clone()), (1, json!({"subtype":"stop_task","task_id":"b2my1yzs5"})));
        // La de un ayudante de su ayudante no es suya.
        assert_eq!(oye(&mut c, json!({"type":"system","subtype":"task_notification","task_id":"otra","status":"completed","owned_by_subagent":true})), []);
        let s = oye(&mut c, json!({"type":"system","subtype":"task_notification","task_id":"b2my1yzs5","status":"completed","summary":"Background command completed (exit code 0)"}));
        assert_eq!(s, [Suceso::Aviso("Ha acabado lo que hacía de fondo: Sleep 12 seconds then print hecho".into())]);
        assert_eq!(oye(&mut c, json!({"type":"system","subtype":"background_tasks_changed","tasks":[]})), [Suceso::DeFondo(vec![]), Suceso::YaNoSigue("b2my1yzs5".into())]);
        // Y sigue ella sola, sin que nadie le escriba. Lo de sus ayudantes no cuenta como empezar.
        let empieza = |padre: Value| json!({"type":"stream_event","parent_tool_use_id":padre,"event":{"type":"message_start","message":{"id":"m9"}}});
        assert_eq!(oye(&mut c, empieza(json!("t1"))), []);
        assert_eq!(oye(&mut c, empieza(Value::Null)), [Suceso::Empieza]);
    }

    #[test]
    fn si_deja_la_lista_antes_de_decir_como_ha_acabado_tambien_se_cuenta() {
        let mut c = Claude::default();
        let hay = |cuales: &[&str]| {
            let tareas: Vec<Value> = cuales.iter().map(|id| json!({"task_id":id,"task_type":"local_bash","description":format!("Lo de {id}")})).collect();
            json!({"type":"system","subtype":"background_tasks_changed","tasks":tareas})
        };
        oye(&mut c, hay(&["a", "b"]));
        assert_eq!(oye(&mut c, hay(&["b"])), [Suceso::DeFondo(vec!["Lo de b".into()]), Suceso::YaNoSigue("a".into())]);
        let s = oye(&mut c, json!({"type":"system","subtype":"task_notification","task_id":"a","status":"failed"}));
        assert!(matches!(&s[..], [Suceso::Aviso(dicho)] if dicho.ends_with("Lo de a")), "{s:?}");
    }

    #[test]
    fn la_lista_de_pasos_solo_se_enciende_si_se_pide() {
        assert_eq!(entorno(false), [CON_PUNTOS]);
        assert_eq!(entorno(true), [CON_PUNTOS, ("CLAUDE_CODE_ENABLE_TODO_TOOLS", "1")]);
    }

    #[test]
    fn de_un_agente_solo_se_avisa_en_el_chat_si_ha_fallado() {
        // Que acaba bien ya se ve en su fila, y ella misma lo cuenta después.
        let mut c = Claude::default();
        let tarea = |id: &str, tipo: &str| json!({"task_id":id,"task_type":tipo,"description":"Contar"});
        oye(&mut c, json!({"type":"system","subtype":"background_tasks_changed","tasks":[tarea("a", "local_agent"),tarea("b", "local_bash")]}));
        let avisos = |id: &str, como: &str| {
            let linea = json!({"type":"system","subtype":"task_notification","task_id":id,"status":como});
            c.acaba_de_fondo(&linea).len()
        };
        assert_eq!((avisos("a", "completed"), avisos("a", "stopped"), avisos("a", "failed")), (0, 0, 1));
        assert_eq!((avisos("b", "completed"), avisos("b", "stopped"), avisos("b", "failed")), (1, 1, 1));
    }

    #[test]
    fn las_preguntas_se_contestan_por_su_texto() {
        let mut c = Claude::default();
        let entrada = json!({"questions":[{"question":"¿Cuál?","header":"Estilo","multiSelect":false,"options":[{"label":"El 1","description":"tinta"},{"label":"El 2","description":"serie"}]}]});
        let sucesos = oye(&mut c, json!({"type":"control_request","request_id":"r2","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":entrada}}));
        let [Suceso::Permiso(permiso)] = &sucesos[..] else { panic!() };
        let ClasePermiso::Preguntas(preguntas) = &permiso.clase else { panic!() };
        assert_eq!(preguntas[0].opciones[1].nombre, "El 2");
        let r = c.dice(Orden::Responder { permiso: permiso.clone(), respuesta: Respuesta::Respuestas(vec!["El 2".into()]) });
        let r = &r[0]["response"]["response"];
        assert_eq!(r["behavior"], "allow");
        assert_eq!(r["updatedInput"]["answers"]["¿Cuál?"], "El 2");
        assert_eq!(r["updatedInput"]["questions"], entrada["questions"]);
    }

    #[test]
    fn el_plan_del_mes_sale_en_sus_dos_ventanas() {
        let s = oye(&mut Claude::default(), json!({"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":0.17,"resetsAt":1798311000},"seven_day":{"utilization":0.55,"resetsAt":1798524000}}}}));
        let [Suceso::Limites(l)] = &s[..] else { panic!() };
        assert_eq!((l[0].nombre, l[1].nombre), ("5 horas", "Semana"));
        assert!((l[1].usado - 0.55).abs() < 1e-6);
        assert_eq!(oye(&mut Claude::default(), json!({"type":"rate_limit_event","rate_limit_info":{}})), []);
    }

    /// Con la forma que dice su documentación: aquí no se ha podido gastar un plan entero para verlo.
    #[test]
    fn dice_hasta_cuando_espera_sin_plan_y_de_los_demas_reintentos_nada() {
        let espera = json!({"type":"system","subtype":"api_retry","attempt":3,"usage_limit":{"resets_at":1_798_311_000}});
        assert_eq!(oye(&mut Claude::default(), espera), [Suceso::EsperaAlPlan(1_798_311_000)]);
        assert_eq!(oye(&mut Claude::default(), json!({"type":"system","subtype":"api_retry","attempt":1,"error_status":529})), []);
    }

    #[test]
    fn si_no_encuentra_la_conversacion_lo_dice_en_claro() {
        let perdida = json!({"type":"result","subtype":"error_during_execution","is_error":true,"num_turns":0,
            "errors":["No conversation found with session ID: 11111111-2222-4333-8444-555555555555"]});
        let fin = |error: &str| [Suceso::FinTurno { error: Some(error.into()) }];
        assert_eq!(oye(&mut Claude::default(), perdida), fin(YA_NO_ESTA));
        let otra = json!({"type":"result","subtype":"error_during_execution","is_error":true,"errors":["Se ha ido la luz"]});
        assert_eq!(oye(&mut Claude::default(), otra), fin("Se ha ido la luz"));
    }

    #[test]
    fn parar_no_se_cuenta_como_error() {
        let mut c = Claude::default();
        let fin = json!({"type":"result","subtype":"error_during_execution","is_error":true});
        assert!(matches!(&oye(&mut c, fin.clone())[..], [Suceso::FinTurno { error: Some(_) }]));
        c.dice(Orden::Interrumpir);
        assert_eq!(oye(&mut c, fin), [Suceso::FinTurno { error: None }]);
    }

    /// Encendido, como lo contesta: antes y después cuenta cómo va la conexión.
    fn con_el_movil(c: &mut Claude) -> String {
        let pide = c.dice(Orden::Movil(Some("La carta".into())));
        assert_eq!(pide[0]["request"], json!({"subtype":"remote_control","enabled":true,"name":"La carta"}));
        assert_eq!(oye(c, json!({"type":"system","subtype":"bridge_state","state":"ready"})), []);
        let url = "https://claude.ai/code/session_01";
        let si = oye(c, json!({"type":"control_response","response":{"subtype":"success","request_id":pide[0]["request_id"],
            "response":{"session_url":url,"connect_url":"https://claude.ai/code?environment=","environment_id":"",
                "bridge_epoch":1,"bridge_session_id":"cse_01","keeps_session_on_exit":false}}}));
        assert_eq!(si, [Suceso::Movil(Movil::Puesto(url.into()))]);
        assert_eq!(oye(c, json!({"type":"system","subtype":"bridge_state","state":"connected","bridge_epoch":1})), []);
        url.into()
    }

    #[test]
    fn dice_como_van_sus_conexiones() {
        use crate::motor::conexiones::{Pide, Situacion};
        let mut c = Claude::default();
        let pide = c.dice(Orden::Conexiones(Pide::Como));
        assert_eq!(pide[0]["request"], json!({"subtype":"mcp_status"}));
        let si = oye(&mut c, json!({"type":"control_response","response":{"subtype":"success","request_id":pide[0]["request_id"],
            "response":{"mcpServers":[{"name":"panes","status":"connected"}]}}}));
        let [Suceso::Conexiones(Ok(hay))] = &si[..] else { panic!("{si:?}") };
        assert_eq!((hay[0].nombre.as_str(), hay[0].como), ("panes", Situacion::Conectada));
        // Que no pueda volver a conectar no es un aviso en mitad del chat: se dice donde se ha pedido.
        let pide = c.dice(Orden::Conexiones(Pide::Reconecta("panes".into())));
        assert_eq!(pide[0]["request"], json!({"subtype":"mcp_reconnect","serverName":"panes"}));
        let no = json!({"type":"control_response","response":{"subtype":"error","request_id":pide[0]["request_id"],"error":"Connection closed"}});
        assert!(matches!(&oye(&mut c, no)[..], [Suceso::Conexiones(Err(_))]));
        let pide = c.dice(Orden::Conexiones(Pide::Enciende("panes".into(), false)));
        assert_eq!(pide[0]["request"], json!({"subtype":"mcp_toggle","serverName":"panes","enabled":false}));
        assert_eq!(oye(&mut c, json!({"type":"control_response","response":{"subtype":"success","request_id":pide[0]["request_id"]}})), []);
    }

    #[test]
    fn se_enciende_y_se_apaga_lo_de_seguirlo_en_el_movil() {
        let mut c = Claude::default();
        con_el_movil(&mut c);
        let pide = c.dice(Orden::Movil(None));
        assert_eq!(pide[0]["request"], json!({"subtype":"remote_control","enabled":false}));
        // Ya no hay nada que cortar.
        assert_eq!(oye(&mut c, json!({"type":"system","subtype":"bridge_state","state":"failed","bridge_epoch":1})), []);
        // Quien lo apaga ya lo sabe. Si mientras lo ha vuelto a encender, esto llega tarde.
        for como in ["success", "error"] {
            let no = json!({"type":"control_response","response":{"subtype":como,"request_id":pide[0]["request_id"]}});
            assert_eq!(oye(&mut c, no), []);
        }
    }

    #[test]
    fn si_no_se_puede_seguir_en_el_movil_dice_por_que() {
        let mut c = Claude::default();
        let numero = c.dice(Orden::Movil(Some(String::new())))[0]["request_id"].clone();
        for (dice, sale) in [
            ("Remote Control is only available with claude.ai subscriptions. Run /login", "Hace falta un plan de pago"),
            ("Remote Control is disabled by your organization's policy.", "Tu organización lo tiene desactivado."),
            ("Remote Control cannot start", "Remote Control cannot start"),
        ] {
            let no = json!({"type":"control_response","response":{"subtype":"error","request_id":numero,"error":dice}});
            let [Suceso::Movil(Movil::Falla(porque))] = &oye(&mut c, no)[..] else { panic!("{dice}") };
            assert!(porque.starts_with(sale), "{porque}");
        }
        let vacia = json!({"type":"control_response","response":{"subtype":"success","request_id":numero,"response":{}}});
        assert!(matches!(&oye(&mut c, vacia)[..], [Suceso::Movil(Movil::Falla(_))]));
    }

    #[test]
    fn si_se_corta_la_conexion_se_dice_y_al_volver_tambien() {
        let mut c = Claude::default();
        let url = con_el_movil(&mut c);
        let va = |estado: &str| json!({"type":"system","subtype":"bridge_state","state":estado,"bridge_epoch":1});
        assert_eq!(oye(&mut c, va("failed")), [Suceso::Movil(Movil::Cortado)]);
        let mut vuelve = va("connected");
        vuelve["recovered"] = json!(true);
        assert_eq!(oye(&mut c, vuelve), [Suceso::Movil(Movil::Puesto(url))]);
        // De una vez anterior no se hace caso.
        assert_eq!(oye(&mut c, json!({"type":"system","subtype":"bridge_state","state":"failed","bridge_epoch":0})), []);
        let mut fuera = va("failed");
        fuera["failure_kind"] = json!("ended_elsewhere");
        assert_eq!(oye(&mut c, fuera), [Suceso::Movil(Movil::Apagado)]);
        con_el_movil(&mut c);
        assert!(matches!(&oye(&mut c, va("policy_disabled"))[..], [Suceso::Movil(Movil::Falla(_))]));
    }

    #[test]
    fn lo_que_se_escribe_en_el_movil_sale_y_lo_de_aqui_no_se_repite() {
        let mut c = Claude::default();
        let mio = c.dice(Orden::Mensaje { texto: "hola".into(), imagenes: vec![] });
        let repite = |numero: &Value, dicho: Value| json!({"type":"user","message":{"role":"user","content":dicho},
            "session_id":"s","parent_tool_use_id":null,"uuid":numero,"timestamp":"2026-12-27T05:16:56.796Z","isReplay":true});
        // De lo de aquí solo interesa con qué número se lo ha apuntado.
        let suyo = Suceso::Numero(texto(&mio[0], "uuid").into());
        assert_eq!(oye(&mut c, repite(&mio[0]["uuid"], json!([{"type":"text","text":"hola"}]))), [suyo]);
        // Lo que mete el programa por su cuenta no lo ha escrito nadie.
        assert_eq!(oye(&mut c, repite(&json!("x1"), json!("<local-command-stdout>nada</local-command-stdout>"))), []);
        let mut suyo = repite(&json!("x2"), json!([{"type":"image","source":{}},{"type":"text","text":"y ahora esto"}]));
        suyo["origin"] = json!({"kind":"human"});
        let sale = [Suceso::Persona { texto: "y ahora esto".into(), imagenes: 1 }, Suceso::Numero("x2".into())];
        assert_eq!(oye(&mut c, suyo.clone()), sale);
        suyo["isSynthetic"] = json!(true);
        assert_eq!(oye(&mut c, suyo), []);
    }

    /// Las líneas son las de la 2.1.356.
    #[test]
    fn al_resumir_se_sabe_lo_que_recuerda() {
        let mut c = Claude::default();
        let raya = json!({"type":"system","subtype":"compact_boundary","session_id":"s","uuid":"r","compact_metadata":{"trigger":"manual"}});
        assert_eq!(oye(&mut c, raya), [Suceso::Resumido(String::new())]);
        let dicho = |dicho: &str| json!({"type":"user","message":{"role":"user","content":dicho},"session_id":"s",
            "parent_tool_use_id":null,"uuid":"r2","isReplay":false,"isSynthetic":true});
        assert_eq!(oye(&mut c, dicho("Se habló del pan.")), [Suceso::Resumido("Se habló del pan.".into())]);
        // Lo que meta después por su cuenta ya no es el resumen.
        assert_eq!(oye(&mut c, dicho("Otra cosa")), []);
    }

    const TARDE: &str = "22222222-2222-4222-8222-222222222222";

    fn a_mitad(ya: bool) -> (Claude, Vec<Value>) {
        let mut c = Claude::default();
        let salen = c.dice(Orden::AMitad { id: TARDE.into(), texto: "y esto".into(), imagenes: vec![], ya });
        (c, salen)
    }

    fn va(como: &str) -> Value {
        json!({"type":"command_lifecycle","command_uuid":TARDE,"state":como,"uuid":"u","session_id":"s"})
    }

    fn repetido() -> Value {
        json!({"type":"user","message":{"role":"user","content":[{"type":"text","text":"y esto"}]},"session_id":"s",
            "parent_tool_use_id":null,"uuid":TARDE,"timestamp":"2026-12-27T15:36:52.612Z","isReplay":true})
    }

    #[test]
    fn lo_que_se_escribe_mientras_trabaja_lo_lee_sin_parar() {
        // Con lo que contesta de verdad la 2.1.356: repite el mensaje justo cuando lo lee.
        let (mut c, salen) = a_mitad(false);
        assert_eq!((texto(&salen[0], "priority"), texto(&salen[0], "uuid")), ("next", TARDE));
        assert_eq!(salen[0]["message"]["content"], json!([{"type":"text","text":"y esto"}]));
        assert_eq!(oye(&mut c, va("queued")), []);
        assert_eq!(oye(&mut c, repetido()), [Suceso::Leido(TARDE.into())]);
        assert_eq!([oye(&mut c, va("started")), oye(&mut c, va("completed"))], [[], []]);
        // Si llega con la respuesta ya acabando, empieza otro turno con él, y lo dice al revés.
        let (mut c, _) = a_mitad(false);
        assert_eq!(oye(&mut c, va("started")), [Suceso::Leido(TARDE.into())]);
        assert_eq!(oye(&mut c, repetido()), [Suceso::Numero(TARDE.into())]);
        assert_eq!(texto(&a_mitad(true).1[0], "priority"), "now");
    }

    #[test]
    fn se_puede_retirar_mientras_no_lo_haya_leido() {
        let (mut c, _) = a_mitad(false);
        let pide = c.dice(Orden::Retira(TARDE.into()));
        assert_eq!(pide[0]["request"], json!({"subtype":"cancel_async_message","message_uuid":TARDE}));
        let contesta = |dicho: Value| json!({"type":"control_response","response":{"subtype":"success",
            "request_id":pide[0]["request_id"],"response":dicho}});
        let retirado = contesta(json!({"cancelled":true,"message_uuid":TARDE}));
        assert_eq!(oye(&mut c, va("cancelled")), [Suceso::Devuelto(TARDE.into())]);
        assert_eq!(oye(&mut c, retirado.clone()), []);
        // Una versión que solo contesta.
        assert_eq!(oye(&mut a_mitad(false).0, retirado), [Suceso::Devuelto(TARDE.into())]);
        // Ya lo ha leído, o no sabe retirarlo: no hay nada que decir.
        assert_eq!(oye(&mut a_mitad(false).0, contesta(json!({"cancelled":false}))), []);
        let no_sabe = json!({"type":"control_response","response":{"subtype":"error","request_id":pide[0]["request_id"],
            "error":"Unsupported control request subtype"}});
        assert_eq!(oye(&mut a_mitad(false).0, no_sabe), []);
        // Al parar un turno, lo que ya había leído también lo da por retirado.
        let (mut c, _) = a_mitad(false);
        oye(&mut c, repetido());
        assert_eq!(oye(&mut c, va("cancelled")), []);
    }

    #[test]
    fn dejar_lo_que_hace_para_contestar_ya_no_es_un_error() {
        let fin = |porque: &str| json!({"type":"result","subtype":"error_during_execution","is_error":true,"terminal_reason":porque});
        assert_eq!(oye(&mut Claude::default(), fin("aborted_streaming")), [Suceso::FinTurno { error: None }]);
        assert!(matches!(&oye(&mut Claude::default(), fin("otra"))[..], [Suceso::FinTurno { error: Some(_) }]));
    }

    #[test]
    fn pararlo_desde_el_movil_tampoco_es_un_error() {
        let mut c = Claude::default();
        let parado = json!({"type":"user","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user]"}]},
            "parent_tool_use_id":null,"uuid":"x"});
        assert_eq!(oye(&mut c, parado), []);
        let fin = json!({"type":"result","subtype":"error_during_execution","is_error":true});
        assert_eq!(oye(&mut c, fin), [Suceso::FinTurno { error: None }]);
    }

    #[test]
    fn lo_que_no_sabe_hacer_lo_contesta() {
        let (s, r) = Claude::default().oye(&json!({"type":"control_request","request_id":"r9","request":{"subtype":"algo_nuevo"}}));
        assert!(s.is_empty());
        assert_eq!(r[0]["response"]["subtype"], "error");
        assert_eq!(r[0]["response"]["request_id"], "r9");
    }

    /// Lo que cuenta la 2.1.356 de un agente, recortado.
    #[test]
    fn de_un_agente_se_sabe_que_hace_con_que_modelo_y_como_acaba() {
        let mut c = Claude::default();
        let de = |que: Aparte| Suceso::Aparte { id: "t7".into(), que };
        let hace = |suceso: Suceso| de(Aparte::Hace(Box::new(suceso)));
        let s = oye(&mut c, json!({"type":"system","subtype":"task_started","task_id":"a6e2","tool_use_id":"t7","description":"Contar los archivos","subagent_type":"Explore","is_backgrounded":true,"spawn_depth":1,"task_type":"local_agent","prompt":"Cuenta cuántos hay"}));
        let encargo = Encargo { tarea: "Contar los archivos".into(), tipo: Some("Explore".into()), encargo: "Cuenta cuántos hay".into(), para: Some("a6e2".into()), de_fondo: true };
        assert_eq!(s, [de(Aparte::Empieza(encargo))]);
        let entrada = json!({"file_path":"C:/a/b.md"});
        let s = oye(&mut c, json!({"type":"assistant","parent_tool_use_id":"t7","agent_id":"a6e2","message":{"id":"m","model":"claude-haiku-5-5","content":[{"type":"thinking","thinking":""},{"type":"tool_use","id":"x","name":"Read","input":entrada}]}}));
        let lee = Suceso::Herramienta { id: "x".into(), nombre: "Read".into(), entrada };
        assert_eq!(s, [de(Aparte::Modelo("claude-haiku-5-5".into())), hace(Suceso::Pensando(String::new())), hace(lee)]);
        let s = oye(&mut c, json!({"type":"user","parent_tool_use_id":"t7","agent_id":"a6e2","message":{"role":"user","content":[{"tool_use_id":"x","type":"tool_result","content":"pan"}]}}));
        assert_eq!(s, [hace(Suceso::Resultado { id: "x".into(), texto: "pan".into(), error: false })]);
        let s = oye(&mut c, json!({"type":"system","subtype":"task_progress","task_id":"a6e2","tool_use_id":"t7","description":"Reading b.md","usage":{"total_tokens":20487,"tool_uses":1,"duration_ms":1590},"last_tool_name":"Read"}));
        assert_eq!(s, [de(Aparte::Gasta(20_487))]);
        let s = oye(&mut c, json!({"type":"assistant","parent_tool_use_id":"t7","message":{"id":"m2","model":"claude-haiku-5-5","content":[{"type":"text","text":"Hay tres"}]}}));
        assert_eq!(s[1..], [hace(Suceso::Texto("Hay tres".into())), hace(Suceso::FinTexto)]);
        let s = oye(&mut c, json!({"type":"system","subtype":"task_notification","task_id":"a6e2","tool_use_id":"t7","status":"completed","summary":"Hay tres","usage":{"total_tokens":22880,"tool_uses":6,"duration_ms":7330}}));
        assert_eq!(s, [de(Aparte::Gasta(22_880)), de(Aparte::Acaba { como: Final::Bien, dice: "Hay tres".into() })]);
    }

    #[test]
    fn se_puede_parar_uno_solo_y_se_sabe_que_se_ha_parado() {
        let mut c = Claude::default();
        assert_eq!(c.dice(Orden::ParaUno("afe1".into()))[0]["request"], json!({"subtype":"stop_task","task_id":"afe1"}));
        let s = oye(&mut c, json!({"type":"system","subtype":"task_notification","task_id":"afe1","tool_use_id":"t9","status":"stopped","summary":"Mirar todo despacio"}));
        assert_eq!(s, [Suceso::Aparte { id: "t9".into(), que: Aparte::Acaba { como: Final::Parado, dice: "Mirar todo despacio".into() } }]);
        // Al pararlo, a él le llega un mensaje como si lo hubiera cortado la persona: el turno de la principal sigue.
        oye(&mut c, json!({"type":"user","parent_tool_use_id":"t9","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user for tool use]"}]}}));
        assert!(!c.interrumpido);
    }

    #[test]
    fn una_orden_de_fondo_se_cuenta_aparte_y_la_que_no_lo_es_no() {
        let mut c = Claude::default();
        let orden = |de_fondo: bool| json!({"type":"system","subtype":"task_started","task_id":"b3","tool_use_id":"t8","description":"Esperar","is_backgrounded":de_fondo,"task_type":"local_bash"});
        assert_eq!(oye(&mut c, orden(false)), []);
        let encargo = Encargo { tarea: "Esperar".into(), tipo: None, encargo: String::new(), para: Some("b3".into()), de_fondo: true };
        assert_eq!(oye(&mut c, orden(true)), [Suceso::Aparte { id: "t8".into(), que: Aparte::Empieza(encargo) }]);
        // Lo que contesta es para ella: a la persona se le dice en claro, y se apunta dónde escribe.
        let s = oye(&mut c, json!({"type":"user","parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t8","content":"Command running in background with ID: b3. Output is being written to: C:\\T\\b3.output. You will be notified when it completes."}]}}));
        assert_eq!(s, [
            Suceso::Aparte { id: "t8".into(), que: Aparte::Escribe("C:\\T\\b3.output".into()) },
            Suceso::Resultado { id: "t8".into(), texto: "Sigue de fondo.".into(), error: false },
        ]);
    }

    #[test]
    fn lo_que_se_dicen_entre_ellos_no_se_le_ensena_a_la_persona() {
        let resultado = |dicho: Value, mas: Value| {
            let s = oye(&mut Claude::default(), json!({"type":"user","parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t7","content":[{"type":"text","text":dicho}]}]},"tool_use_result":mas}));
            let [Suceso::Resultado { texto, .. }] = &s[..] else { panic!("{s:?}") };
            texto.clone()
        };
        let lanzado = "Async agent launched successfully. (This tool result is internal metadata — never quote or paste any part of it)";
        assert_eq!(resultado(json!(lanzado), json!({"isAsync":true,"status":"async_launched"})), "");
        let vuelve = "[Subagent hand-back] The text below is the final report\nHay tres";
        assert_eq!(resultado(json!(vuelve), json!({"status":"completed","agentId":"a9","content":[{"type":"text","text":"Hay tres"}]})), "Hay tres");
        assert_eq!(resultado(json!("tal cual"), Value::Null), "tal cual");
    }

    #[test]
    fn las_imagenes_van_delante_del_texto() {
        let m = Claude::default().dice(Orden::Mensaje { texto: "mira".into(), imagenes: vec![Imagen { tipo: "image/png".into(), base64: "QQ==".into() }] });
        let c = &m[0]["message"]["content"];
        assert_eq!((texto(&c[0], "type"), texto(&c[1], "text")), ("image", "mira"));
    }

    #[test]
    fn dice_lo_que_sabe_hacer_y_de_quien_es_cada_orden() {
        // Recortado de lo que contesta la 2.1.358.
        let s = oye(&mut Claude::default(), json!({"type":"control_response","response":{"subtype":"success","response":{
            "commands":[
                {"name":"marketing-hoy","description":"La ronda de cada día (project)","argumentHint":"","source":"project","descriptionEnding":" (project)"},
                {"name":"taste-skill","description":"Webs con gusto (user)","argumentHint":"","aliases":["design-taste-frontend"],"source":"user","descriptionEnding":" (user)"},
                {"name":"writing-plans","description":"Use when you have a spec or requirements for a multi-step task (user)","argumentHint":"[spec]","source":"user","descriptionEnding":" (user)"},
                {"name":"ronda","description":"Tres pasos (dynamic workflow)","source":"workflow","descriptionEnding":" (dynamic workflow)"},
                {"name":"deep-research","description":"Deep research harness (dynamic workflow)","builtin":true,"source":"workflow","descriptionEnding":" (dynamic workflow)"},
                {"name":"recien-salida","description":"Something new","argumentHint":"[name]","builtin":true},
                {"name":"docx","description":"Use this skill whenever (claude.ai sync)","aliases":["anthropic-skills:docx"],"source":"synced","descriptionEnding":" (claude.ai sync)"},
                {"name":"compact","description":"Free up context by summarizing the conversation so far","argumentHint":"<optional custom summarization instructions>","builtin":true},
                {"name":"code-review","description":"Review the current diff, or a PR number","aliases":["review"],"builtin":true,"menuDescription":"Review the current diff or a PR for bugs"},
                {"name":"model","description":"Set the AI model","builtin":true},
                {"name":"effort","description":"De la persona, que se llama igual (user)","source":"user","descriptionEnding":" (user)"},
                {"name":"__remote-workflow","description":"Run it"},
                {"name":"workflow-launch-exec","description":"Execute it"},
                {"name":"agents","description":"(removed) Ask Claude to create/manage subagents"},
                {"name":"extra-usage","description":"Renamed to /usage-credits"}],
            "agents":[
                {"name":"claude","description":"Catch-all for any task that doesn't fit a more specific agent."},
                {"name":"Plan","description":"Software architect agent for designing","model":"inherit"},
                {"name":"panadero","description":"Sabe de pan"}],
            "models":[
                {"value":"opus","displayName":"Opus 5.6","description":"For complex work","supportsEffort":true,"supportedEffortLevels":["low","high","max"]},
                {"value":"claude-haiku-4-5-20251001","displayName":"Haiku 4.5","description":"Fastest","overflow":true}]}}}));
        let [Suceso::Lista(sabe)] = &s[..] else { panic!("{s:?}") };
        let ordenes: Vec<_> = sabe.ordenes.iter().map(|o| (o.nombre.as_str(), o.detalle.as_str(), o.de)).collect();
        assert_eq!(ordenes, [
            ("marketing-hoy", "La ronda de cada día", DeQuien::Proyecto),
            ("taste-skill", "Webs con gusto", DeQuien::Tuya),
            // Y las habilidades de otros que se conocen, también.
            ("writing-plans", "Escribe el plan antes de empezar", DeQuien::Tuya),
            ("ronda", "Tres pasos", DeQuien::Tuya),
            // Las suyas se cuentan en español; de las que aún no se conocen, lo que diga él.
            ("deep-research", "Investiga en internet y entrega un informe con sus fuentes", DeQuien::Ia),
            ("recien-salida", "Something new", DeQuien::Ia),
            ("docx", "Lee, crea y cambia documentos de Word", DeQuien::Ia),
            ("compact", "Resume lo hablado para hacer sitio", DeQuien::Ia),
            ("code-review", "Busca fallos en lo que ha cambiado", DeQuien::Ia),
            ("effort", "De la persona, que se llama igual", DeQuien::Tuya),
        ]);
        let pide = |ix: usize| sabe.ordenes[ix].pide.as_str();
        assert_eq!([pide(2), pide(5), pide(7)], ["[spec]", "[name]", "<instrucciones para resumir>"]);
        assert_eq!(sabe.ordenes[8].otros, ["review"]);
        // Los de la persona, delante. El que se llama como él no sale: sería nombrarle dos veces.
        let agentes: Vec<_> = sabe.agentes.iter().map(|a| (a.nombre.as_str(), a.detalle.as_str())).collect();
        assert_eq!(agentes, [("panadero", "Sabe de pan"), ("Plan", "Piensa cómo hacer algo antes de empezar")]);
        let modelos: Vec<_> = sabe.modelos.iter().map(|m| (m.valor.as_str(), m.esfuerzos.len(), m.antiguo)).collect();
        assert_eq!(modelos, [("opus", 3, false), ("claude-haiku-4-5-20251001", 0, true)]);
    }

    #[test]
    fn a_un_ayudante_se_le_nombra_sin_mas_y_claude_lo_recibe_como_lo_entiende() {
        let uno = |nombre: &str| Agente { nombre: nombre.into(), detalle: String::new() };
        let suyos = ["panadero", "Plan", "horno:pan-de-molde"].map(uno);
        for (escrito, le_llega) in [
            ("@panadero haz pan", "@agent-panadero haz pan"),
            ("que @Plan lo piense y (@panadero) lo haga", "que @agent-Plan lo piense y (@agent-panadero) lo haga"),
            ("@horno:pan-de-molde: dos", "@agent-horno:pan-de-molde: dos"),
            ("Díselo a @panadero.", "Díselo a @agent-panadero."),
        ] {
            assert_eq!(con_sus_agentes(escrito, &suyos), le_llega);
            assert_eq!(como_se_escribe(le_llega), escrito);
        }
        // Lo que ya lo lleva, otro nombre, un correo, un archivo o una carpeta se quedan como están.
        for igual in ["@agent-panadero", "@panaderos", "ana@panadero", "@panadero.md", "@panadero/masa.rs", "@ solo", "@"] {
            assert_eq!(con_sus_agentes(igual, &suyos), igual);
        }
        for igual in ["@agent-smith.md", "@agent-lista/uno", "ana@agent-panadero", "@agent-", "@src/pan.rs"] {
            assert_eq!(como_se_escribe(igual), igual);
        }
    }

    #[test]
    fn a_mitad_de_un_chat_se_le_puede_decir_que_no_pregunte_mas() {
        // Si no se abre con esto, la 2.1.358 contesta que no al cambio y sigue preguntando.
        const DEJA_CAMBIAR: &str = "--allow-dangerously-skip-permissions";
        for modo in ["default", "plan", "bypassPermissions"] {
            let args = argumentos(None, None, None, modo);
            assert!(args.iter().any(|a| a == DEJA_CAMBIAR), "{args:?}");
            // Pero empieza con el que se ha elegido.
            assert!(args.windows(2).any(|dos| dos == ["--permission-mode", modo]), "{args:?}");
            assert!(!args.iter().any(|a| a == "--dangerously-skip-permissions"));
        }
    }

    #[test]
    fn el_modelo_y_cuanto_piensa_van_al_arrancar_solo_si_se_han_elegido() {
        let args = argumentos(None, Some("haiku"), Some("low"), "default");
        for par in [["--model", "haiku"], ["--effort", "low"]] {
            assert!(args.windows(2).any(|dos| dos == par), "{args:?}");
        }
        assert!(!argumentos(None, None, None, "default").iter().any(|a| a == "--model" || a == "--effort"));
    }

    #[test]
    fn al_volver_atras_sigue_en_otra_y_la_de_antes_no_se_toca() {
        let con = |hasta| argumentos(Some(Retoma { sesion: "s1", hasta }), None, None, "default");
        let detras = |args: Vec<String>| args.iter().skip_while(|uno| *uno != "--resume").cloned().collect::<Vec<_>>();
        assert_eq!(detras(con(None)), ["--resume", "s1"]);
        assert_eq!(detras(con(Some("m3"))), ["--resume", "s1", "--resume-session-at", "m3", "--fork-session"]);
        // Con lo que contesta de verdad la 2.1.356 si ese mensaje ya no está.
        let falla = json!({"type":"result","subtype":"error_during_execution","is_error":true,
            "errors":["No message found with message.uuid of: 00000000-0000-4000-8000-000000000000"]});
        assert_eq!(oye(&mut Claude::default(), falla), [Suceso::FinTurno { error: Some(YA_NO_ESTA.into()) }]);
    }

    /// Que sí a lo que se le ha pedido en esa línea, y lo que hay que decirle después.
    fn hecho(c: &mut Claude, linea: &Value) -> Vec<Value> {
        c.oye(&json!({"type":"control_response","response":{"subtype":"success","request_id":linea["request_id"]}})).1
    }

    #[test]
    fn en_marcha_se_cambian_y_al_contestar_se_mira_como_ha_quedado() {
        let mut c = Claude::default();
        let alto = json!({"subtype":"apply_flag_settings","settings":{"effortLevel":"high"}});
        for (orden, pide) in [
            (Orden::Modelo("haiku".into()), json!({"subtype":"set_model","model":"haiku"})),
            (Orden::Esfuerzo("high".into()), alto),
        ] {
            let salen = c.dice(orden);
            assert_eq!(salen.iter().map(|linea| &linea["request"]).collect::<Vec<_>>(), [&pide]);
            // Antes de que conteste diría todavía lo de antes.
            // Y con otro modelo puede no caber lo mismo.
            let mira: Vec<_> = hecho(&mut c, &salen[0]).iter().map(|linea| linea["request"].clone()).collect();
            assert_eq!(mira, [json!({"subtype":"get_settings"}), json!({"subtype":"get_context_usage"})]);
        }
    }

    #[test]
    fn un_mensaje_espera_a_que_haya_cambiado_de_modelo() {
        let mut c = Claude::default();
        let di = |texto: &str| Orden::Mensaje { texto: texto.into(), imagenes: vec![] };
        let clase = |lineas: &[Value]| -> Vec<String> {
            lineas.iter().map(|linea| [texto(linea, "type"), texto(&linea["request"], "subtype")].concat()).collect()
        };
        let modelo = c.dice(Orden::Modelo("haiku".into()));
        let piensa = c.dice(Orden::Esfuerzo("low".into()));
        // Lo que venga detrás del mensaje tampoco se le adelanta.
        assert!(c.dice(di("hola")).is_empty() && c.dice(Orden::Interrumpir).is_empty());
        assert!(hecho(&mut c, &modelo[0]).is_empty());
        let salen = clase(&hecho(&mut c, &piensa[0]));
        assert_eq!(salen, [
            "control_requestget_settings", "control_requestget_context_usage", "user", "control_requestinterrupt",
        ]);
        assert_eq!(clase(&c.dice(di("otra"))), ["user"]);
    }

    #[test]
    fn si_no_contesta_al_cambio_el_mensaje_sale_igual() {
        let mut c = Claude::default();
        assert_eq!(c.paciencia(), None);
        let modelo = c.dice(Orden::Modelo("haiku".into()));
        assert!(c.dice(Orden::Mensaje { texto: "hola".into(), imagenes: vec![] }).is_empty());
        assert!(c.paciencia().is_some());
        let salen = c.se_cansa().1;
        assert_eq!((texto(&salen[0]["request"], "subtype"), texto(&salen[2], "type")), ("get_settings", "user"));
        assert_eq!(c.paciencia(), None);
        // Si al final contesta, se vuelve a mirar cómo ha quedado, y nada más.
        let mira = hecho(&mut c, &modelo[0]);
        assert!(mira.iter().all(|linea| texto(linea, "type") == "control_request") && mira.len() == 2);
    }

    /// Lo que contesta la 2.1.358, recortado. En lo demás van todos los ajustes de la persona, y no se miran.
    fn esta_puesto(modelo: &str, esfuerzo: Value) -> Value {
        json!({"type":"control_response","response":{"subtype":"success","request_id":"lup-1","response":{
            "effective":{"model":"opus"},"applied":{"model":modelo,"effort":esfuerzo,"ultracode":false}}}})
    }

    /// Lo que contesta la 2.1.358 a cuánto lleva, recortado: lo demás son listas de lo que tiene cargado.
    fn lleva(dicho: Value) -> Value {
        json!({"type":"control_response","response":{"subtype":"success","request_id":"lup-cuanto-3","response":dicho}})
    }

    fn lleno(lleva: u64, cabe: u64) -> Suceso {
        Suceso::Lleno(Lleno::nuevo(lleva, cabe, true).unwrap())
    }

    #[test]
    fn dice_cuanto_lleva_el_chat_antes_de_hablar_y_mientras_habla() {
        let mut c = Claude::default();
        let empieza = |gasto: Value, padre: Value| json!({"type":"stream_event","parent_tool_use_id":padre,"event":{"type":"message_start","message":{"id":"m1","usage":gasto}}});
        let gasto = json!({"input_tokens":2,"cache_creation_input_tokens":566,"cache_read_input_tokens":35441,"output_tokens":1});
        let cache = || Suceso::Cache(Cache::de_claude(&gasto).unwrap());
        // Sin saber cuánto le cabe, no se inventa.
        assert_eq!(oye(&mut c, empieza(gasto.clone(), Value::Null)), [Suceso::Empieza, cache()]);
        // Vacío ya lleva algo: sus instrucciones y sus herramientas.
        let vacio = lleva(json!({"totalTokens":30574,"maxTokens":1000000,"autoWindowAhead":400000,"isAutoCompactEnabled":true,"apiUsage":null}));
        assert_eq!(oye(&mut c, vacio), [lleno(30_574, 400_000)]);
        assert_eq!(oye(&mut c, empieza(gasto.clone(), Value::Null)), [Suceso::Empieza, lleno(36_010, 400_000), cache()]);
        // Lo de sus ayudantes va aparte: tienen su propio sitio.
        assert_eq!(oye(&mut c, empieza(gasto.clone(), json!("t1"))), []);
        let acaba = json!({"input_tokens":2,"cache_creation_input_tokens":566,"cache_read_input_tokens":35441,"output_tokens":25});
        let s = oye(&mut c, json!({"type":"stream_event","parent_tool_use_id":null,"event":{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":acaba}}));
        assert_eq!(s, [lleno(36_034, 400_000)]);
        // Al acabar se le pregunta otra vez, y le sale lo mismo.
        let (_, pide) = c.oye(&json!({"type":"result","subtype":"success","is_error":false,"modelUsage":{"claude-haiku-4-5":{"contextWindow":1000000}}}));
        assert_eq!(pide.iter().map(|linea| &linea["request"]).collect::<Vec<_>>(), [&json!({"subtype":"get_context_usage"})]);
        let fin = lleva(json!({"totalTokens":36009,"maxTokens":400000,"autoWindowAhead":400000,"isAutoCompactEnabled":true,"apiUsage":acaba}));
        assert_eq!(oye(&mut c, fin), [lleno(36_034, 400_000)]);
    }

    #[test]
    fn si_no_se_resume_sola_o_no_dice_desde_cuando_vale_todo_lo_que_le_cabe() {
        let dicho = json!({"totalTokens":20000,"maxTokens":200000,"isAutoCompactEnabled":false,"apiUsage":null});
        let s = oye(&mut Claude::default(), lleva(dicho));
        assert_eq!(s, [Suceso::Lleno(Lleno::nuevo(20_000, 200_000, false).unwrap())]);
    }

    #[test]
    fn dice_que_ha_empezado_de_nuevo_y_se_le_puede_pedir_que_resuma() {
        let mut c = Claude::default();
        assert_eq!(oye(&mut c, json!({"type":"conversation_reset","new_conversation_id":"s2","trigger":"clear"})), [Suceso::DeNuevo]);
        let salen = c.dice(Orden::Resume);
        assert_eq!((salen.len(), &salen[0]["message"]["content"][0]["text"]), (1, &json!("/compact")));
        // Con un cambio de modelo por contestar, espera como un mensaje.
        c.dice(Orden::Modelo("haiku".into()));
        assert!(c.dice(Orden::Resume).is_empty());
    }

    #[test]
    fn hasta_que_no_dice_algo_no_se_sabe_si_atiende() {
        let mut c = Claude::default();
        c.saludo();
        assert!(!c.abierta());
        oye(&mut c, esta_puesto("claude-opus-5-6", Value::Null));
        assert!(c.abierta());
    }

    #[test]
    fn dice_con_que_modelo_esta_y_cuanto_piensa_de_verdad() {
        let mut c = Claude::default();
        // Se le pidió «xhigh», que este modelo no tiene: se queda en el de debajo.
        assert_eq!(oye(&mut c, esta_puesto("claude-opus-4-6", json!("high"))), [
            Suceso::Modelo("claude-opus-4-6".into()), Suceso::Esfuerzo(Some("high".into())),
        ]);
        assert_eq!(oye(&mut c, esta_puesto("claude-haiku-4-5-20251001", Value::Null))[1], Suceso::Esfuerzo(None));
    }

    #[test]
    fn dice_con_que_va_siempre_si_se_abre_sin_elegirle_nada() {
        let sabe = |mut c: Claude| {
            oye(&mut c, esta_puesto("claude-opus-5-6", json!("xhigh")));
            let lista = json!({"subtype":"success","response":{"models":[]}});
            let s = oye(&mut c, json!({"type":"control_response","response":lista}));
            let [Suceso::Lista(sabe)] = &s[..] else { panic!("{s:?}") };
            sabe.de_siempre.clone()
        };
        let suyo = DeSiempre { modelo: "claude-opus-5-6".into(), esfuerzo: Some("xhigh".into()) };
        assert_eq!(sabe(Claude::nueva(false)), Some(suyo));
        assert_eq!(sabe(Claude::nueva(true)), None);
    }

    #[test]
    fn propone_el_mensaje_siguiente_solo_si_se_le_pide() {
        let saluda = |c: Claude| {
            let mut c = c;
            c.saludo().into_iter().find(|linea| linea["request"]["subtype"] == "initialize").unwrap()["request"].clone()
        };
        assert_eq!(saluda(Claude::nueva(false)), json!({"subtype": "initialize"}));
        assert_eq!(saluda(Claude::nueva(false).que_proponga(true))["promptSuggestions"], true);
        let mut c = Claude::default();
        let dicha = json!({"type":"prompt_suggestion","suggestion":"pasa las pruebas","uuid":"u","session_id":"s"});
        assert_eq!(oye(&mut c, dicha), [Suceso::Propone("pasa las pruebas".into())]);
        // Al apagarlo, una versión que no lo conoce se queja, y eso a la persona no le dice nada.
        let sale = c.dice(Orden::Propone(false)).remove(0);
        assert_eq!(sale["request"]["settings"], json!({"promptSuggestionEnabled": false}));
        let error = json!({"subtype":"error","request_id":sale["request_id"],"error":"Unknown request"});
        assert_eq!(oye(&mut c, json!({"type":"control_response","response":error})), []);
    }

    #[test]
    fn un_claude_que_no_sabe_decir_como_esta_puesto_no_molesta() {
        let mut c = Claude::default();
        let no = |id: &Value| {
            let error = json!({"subtype":"error","request_id":id,"error":"Unknown request"});
            json!({"type":"control_response","response":error})
        };
        let saludo = c.saludo();
        for que in ["get_settings", "get_context_usage"] {
            let pregunta = saludo.iter().find(|linea| linea["request"]["subtype"] == que).unwrap();
            assert_eq!(oye(&mut c, no(&pregunta["request_id"])), []);
        }
        // Pero si no quiere algo que se le ha pedido, se dice, y qué era.
        for (orden, cambio) in [
            (Orden::Modelo("claude-inventado-9".into()), Suceso::Modelo("claude-inventado-9".into())),
            (Orden::Esfuerzo("max".into()), Suceso::Esfuerzo(Some("max".into()))),
        ] {
            let salen = c.dice(orden);
            let dicho = [Suceso::Aviso("Unknown request".into()), Suceso::Rechaza(Box::new(cambio))];
            assert_eq!(oye(&mut c, no(&salen[0]["request_id"])), dicho);
        }
    }
}
