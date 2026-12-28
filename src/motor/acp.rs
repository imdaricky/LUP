//! La lengua común de las demás IA: el «Agent Client Protocol», versión 1.
//!
//! La hablan Antigravity, Copilot, OpenCode, Gemini y Grok, cada una desde su propio programa. Las formas de
//! los mensajes salen de https://agentclientprotocol.com/protocol (leído el 2026-12-26).

use std::collections::{HashMap, VecDeque};
use std::mem::discriminant;
use std::time::Duration;

use serde_json::{Value, json};

use super::{
    Capacidades, ClaseOpcion, ClasePermiso, DeSiempre, FUERA, Lengua, Modelo, OpcionPermiso, Orden, OrdenDeIa,
    PACIENCIA, Permiso, RESUME, Respuesta, SIN_PREGUNTAR, Suceso, cae_fuera, texto,
};
use crate::lleno::Lleno;

/// Qué se estaba esperando con cada número de petición.
#[derive(Debug, Clone, PartialEq)]
enum Espera {
    Saludo,
    Sesion,
    Turno,
    /// Un cambio, y cómo queda si contesta sin decirlo.
    Cambio(Suceso),
}

pub struct Acp {
    carpeta: String,
    retoma: Option<String>,
    sesion: Option<String>,
    numero: u64,
    esperas: HashMap<u64, Espera>,
    /// Lo que se ha pedido y aún no puede salir: falta abrir la sesión, o que conteste a un cambio.
    esperan: VecDeque<Orden>,
    /// El cambio que se está esperando.
    cambio: Option<u64>,
    /// Con qué va, como lo ha dicho la última vez: el modelo, el modo y cuánto piensa.
    puesto: Vec<Suceso>,
    /// Permisos sin contestar: si se para, hay que contestarlos igualmente.
    pendientes: Vec<Value>,
    /// Lo que se sabe de cada herramienta: se anuncia, y luego va llegando a trozos.
    herramientas: HashMap<String, Value>,
    elegibles: Elegibles,
}

/// Con qué nombre se cambia el modelo, el modo y cuánto piensa: cada IA lo llama a su manera.
#[derive(Default)]
struct Elegibles {
    modelo: Option<String>,
    modo: Option<String>,
    esfuerzo: Option<String>,
    /// Los modos que tiene, con sus palabras.
    modos: Vec<String>,
}

impl Elegibles {
    /// Cómo llama ella a un modo de Lup: «acceptEdits» puede ser «accept-edits». Cuando no tiene que preguntar nada le
    /// contesta Lup, así que ella se queda preguntando.
    fn a_su_manera(&self, modo: &str) -> String {
        let modo = if modo == SIN_PREGUNTAR { "default" } else { modo };
        self.modos.iter().find(|suyo| mismo_modo(suyo, modo)).cloned().unwrap_or_else(|| modo.into())
    }
}

/// Los modos que Lup sabe nombrar.
const NUESTROS: [&str; 3] = ["default", "acceptEdits", "plan"];

fn mismo_modo(uno: &str, otro: &str) -> bool {
    let letras = |modo: &str| modo.chars().filter(|c| c.is_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect::<String>();
    letras(uno) == letras(otro)
}

/// Un modo suyo, con el nombre de Lup si es de los que conoce.
fn a_nuestra_manera(suyo: &str) -> String {
    NUESTROS.into_iter().find(|modo| mismo_modo(modo, suyo)).unwrap_or(suyo).into()
}

impl Acp {
    pub fn nueva(carpeta: &str, retoma: Option<String>) -> Self {
        Self {
            carpeta: carpeta.into(),
            retoma,
            sesion: None,
            numero: 0,
            esperas: HashMap::new(),
            esperan: VecDeque::new(),
            cambio: None,
            puesto: vec![],
            pendientes: vec![],
            herramientas: HashMap::new(),
            elegibles: Elegibles::default(),
        }
    }

    fn pide(&mut self, metodo: &str, datos: Value, espera: Espera) -> Value {
        self.numero += 1;
        self.esperas.insert(self.numero, espera);
        json!({"jsonrpc": "2.0", "id": self.numero, "method": metodo, "params": datos})
    }

    fn cambia(&mut self, metodo: &str, datos: Value, queda: Suceso) -> Vec<Value> {
        let pide = self.pide(metodo, datos, Espera::Cambio(queda));
        self.cambio = Some(self.numero);
        vec![pide]
    }

    /// Lo que se ha pedido sale en orden, y detrás de un cambio no sale nada hasta que conteste: de él depende
    /// cuánto se puede pensar, y un mensaje lo contestaría el modelo de antes.
    fn suelta(&mut self) -> Vec<Value> {
        let mut salen = vec![];
        while self.abierta() && self.cambio.is_none() {
            let Some(orden) = self.esperan.pop_front() else { break };
            salen.extend(self.en_su_lengua(orden));
        }
        salen
    }

    fn contesta(&mut self, linea: &Value) -> (Vec<Suceso>, Vec<Value>) {
        let id = linea["id"].as_u64();
        let espera = id.and_then(|id| self.esperas.remove(&id));
        // Puede llegar cuando ya no se le esperaba: lo que dice vale igual.
        self.cambio = self.cambio.filter(|cambio| Some(*cambio) != id);
        if let Some(error) = linea.get("error") {
            return self.dice_que_no(espera, error_en_claro(error));
        }
        let resultado = &linea["result"];
        match espera {
            Some(Espera::Saludo) => {
                let sabe_retomar = resultado["agentCapabilities"]["loadSession"] == true;
                let carpeta = self.carpeta.clone();
                let pedido = match self.retoma.clone().filter(|_| sabe_retomar) {
                    Some(sesion) => {
                        self.sesion = Some(sesion.clone());
                        self.pide(
                            "session/load",
                            json!({"sessionId": sesion, "cwd": carpeta, "mcpServers": []}),
                            Espera::Sesion,
                        )
                    }
                    None => self.pide(
                        "session/new",
                        json!({"cwd": carpeta, "mcpServers": []}),
                        Espera::Sesion,
                    ),
                };
                (vec![], vec![pedido])
            }
            Some(Espera::Sesion) => {
                let nueva = resultado["sessionId"].as_str();
                if let Some(sesion) = nueva {
                    self.sesion = Some(sesion.into());
                }
                let (modelos, mut puesto) = self.apunta_elegibles(resultado);
                if self.esperan.iter().any(|orden| matches!(orden, Orden::Modo(_))) {
                    // Se abre con el suyo, pero la persona ya ha elegido otro.
                    puesto.retain(|suceso| !matches!(suceso, Suceso::Modo(_)));
                }
                // Una nueva se abre sin haberle pedido nada: eso va después.
                let de_siempre = nueva.and_then(|_| lo_que_dice(&puesto));
                let mut sucesos = vec![Suceso::Lista(Capacidades { modelos, de_siempre, ..Default::default() })];
                sucesos.extend(self.sesion.clone().map(Suceso::Sesion));
                sucesos.extend(puesto);
                (sucesos, self.suelta())
            }
            Some(Espera::Turno) => {
                let error = match texto(resultado, "stopReason") {
                    "refusal" => Some("No ha querido contestar a esto.".to_string()),
                    "max_tokens" => Some("Ha llegado al límite de una respuesta.".to_string()),
                    "max_turn_requests" => Some("Ha llegado al límite de pasos seguidos.".to_string()),
                    _ => None,
                };
                (vec![Suceso::FinTexto, Suceso::FinTurno { error }], vec![])
            }
            Some(Espera::Cambio(queda)) => {
                let mut sucesos = self.como_ha_quedado(resultado);
                if sucesos.is_empty() {
                    sucesos = self.pone(queda);
                }
                (sucesos, self.suelta())
            }
            None => (vec![], vec![]),
        }
    }

    fn dice_que_no(&mut self, a: Option<Espera>, dicho: String) -> (Vec<Suceso>, Vec<Value>) {
        match a {
            Some(Espera::Turno) => (vec![Suceso::FinTurno { error: Some(dicho) }], vec![]),
            Some(Espera::Saludo | Espera::Sesion) => (vec![Suceso::Cerrado(Some(dicho))], vec![]),
            Some(Espera::Cambio(pedido)) => {
                if matches!(pedido, Suceso::Modelo(_)) {
                    // Lo que iba a pensar se había elegido para ese.
                    let suyo = |orden: &&Orden| matches!(orden, Orden::Esfuerzo(_));
                    self.esperan.drain(..self.esperan.iter().take_while(suyo).count());
                }
                // Sigue con lo que llevaba.
                let mut sucesos = vec![Suceso::Aviso(dicho), Suceso::Rechaza(Box::new(pedido))];
                sucesos.extend(self.puesto.clone());
                (sucesos, self.suelta())
            }
            None => (vec![Suceso::Aviso(dicho)], vec![]),
        }
    }

    /// Al cambiar algo lo cuenta todo otra vez: con otro modelo puede no pensar lo mismo.
    fn como_ha_quedado(&mut self, datos: &Value) -> Vec<Suceso> {
        let (modelos, mut sucesos) = self.apunta_elegibles(datos);
        if !modelos.is_empty() {
            sucesos.push(Suceso::Lista(Capacidades { modelos, ..Default::default() }));
        }
        sucesos
    }

    /// Ha cambiado una cosa sola.
    fn pone(&mut self, una: Suceso) -> Vec<Suceso> {
        self.puesto.retain(|otra| discriminant(otra) != discriminant(&una));
        self.puesto.push(una.clone());
        vec![una]
    }

    /// Qué modelos tiene y con qué va. Vienen de una lista de opciones o, en programas más viejos, sueltos.
    fn apunta_elegibles(&mut self, datos: &Value) -> (Vec<Modelo>, Vec<Suceso>) {
        let (mut modelos, mut niveles, mut piensa, mut puesto) = (vec![], vec![], None, vec![]);
        let opciones = datos["configOptions"].as_array();
        if opciones.is_some() {
            // Las cuenta todas cada vez: si falta cuánto piensa, con este modelo no se elige.
            self.elegibles.esfuerzo = None;
        }
        for opcion in opciones.into_iter().flatten() {
            let id = texto(opcion, "id").to_string();
            let actual = texto(opcion, "currentValue");
            match texto(opcion, "category") {
                "model" => {
                    self.elegibles.modelo = Some(id);
                    modelos = opciones_planas(&opcion["options"]);
                    puesto.push(Suceso::Modelo(actual.into()));
                }
                "mode" => {
                    self.elegibles.modo = Some(id);
                    self.elegibles.modos = opciones_planas(&opcion["options"]).into_iter().map(|modo| modo.valor).collect();
                    puesto.push(Suceso::Modo(a_nuestra_manera(actual)));
                }
                "thought_level" => {
                    self.elegibles.esfuerzo = Some(id);
                    niveles = opciones_planas(&opcion["options"]).into_iter().map(|nivel| nivel.valor).collect();
                    piensa = Some(actual.to_string());
                }
                _ => {}
            }
        }
        if opciones.is_some() {
            puesto.push(Suceso::Esfuerzo(piensa));
        }
        if modelos.is_empty() {
            modelos = datos["models"]["availableModels"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| Modelo {
                    valor: texto(m, "modelId").into(),
                    nombre: texto(m, "name").into(),
                    detalle: texto(m, "description").into(),
                    ..Default::default()
                })
                .collect();
            if let Some(actual) = datos["models"]["currentModelId"].as_str() {
                puesto.push(Suceso::Modelo(actual.into()));
            }
        }
        // Lo que se puede pensar no lo dice modelo a modelo, sino para el que está puesto.
        let en_uso = puesto.iter().find_map(|una| if let Suceso::Modelo(valor) = una { Some(valor) } else { None });
        for modelo in &mut modelos {
            modelo.sin_abrir = Some(&modelo.valor) != en_uso;
            if !modelo.sin_abrir {
                modelo.esfuerzos = niveles.clone();
            }
        }
        for una in &puesto {
            self.pone(una.clone());
        }
        (modelos, puesto)
    }

    fn novedad(&mut self, novedad: &Value) -> Vec<Suceso> {
        if texto(novedad, "sessionUpdate") == "usage_update" {
            return lleno(novedad).into_iter().collect();
        }
        // Al retomar, vuelve a contar toda la conversación: eso ya está en pantalla.
        if self.esperas.values().any(|e| *e == Espera::Sesion) {
            return vec![];
        }
        match texto(novedad, "sessionUpdate") {
            "agent_message_chunk" => vec![Suceso::Texto(texto(&novedad["content"], "text").into())],
            "agent_thought_chunk" => {
                vec![Suceso::Pensando(texto(&novedad["content"], "text").into())]
            }
            "tool_call" => {
                let mut sucesos = vec![Suceso::FinTexto];
                sucesos.extend(self.junta(novedad).2);
                sucesos.extend(resultado(novedad));
                sucesos
            }
            "tool_call_update" => {
                let mut sucesos: Vec<Suceso> = self.junta(novedad).2.into_iter().collect();
                sucesos.extend(resultado(novedad));
                sucesos
            }
            "plan" => {
                let pasos: Vec<Value> = novedad["entries"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| json!({"content": p["content"], "status": p["status"]}))
                    .collect();
                vec![Suceso::Herramienta {
                    id: "plan".into(),
                    nombre: "TodoWrite".into(),
                    entrada: json!({"todos": pasos}),
                }]
            }
            "available_commands_update" => {
                let ordenes = novedad["availableCommands"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| OrdenDeIa {
                        nombre: texto(c, "name").into(),
                        detalle: texto(c, "description").into(),
                        pide: texto(&c["input"], "hint").into(),
                        ..Default::default()
                    })
                    .collect();
                vec![Suceso::Lista(Capacidades { ordenes, ..Default::default() })]
            }
            "current_mode_update" => self.pone(Suceso::Modo(a_nuestra_manera(texto(novedad, "currentModeId")))),
            "config_option_update" => self.como_ha_quedado(novedad),
            "notice" => vec![Suceso::Aviso(texto(novedad, "title").into())],
            _ => vec![],
        }
    }

    /// Junta lo que va diciendo de una herramienta: cada aviso trae solo lo que ha cambiado, y el
    /// permiso muchas veces solo un título. Si con eso cambia lo que se enseña, sale otra vez.
    fn junta(&mut self, llamada: &Value) -> (String, Value, Option<Suceso>) {
        let id = texto(llamada, "toolCallId").to_string();
        if id.is_empty() {
            let (nombre, entrada) = traduce(llamada);
            return (nombre, entrada, None);
        }
        let antes = self.herramientas.get(&id).map(traduce);
        let junto = self.herramientas.entry(id.clone()).or_insert_with(|| json!({}));
        for clave in ["title", "kind", "rawInput", "locations", "content"] {
            let nuevo = &llamada[clave];
            // Lo que va escribiendo no se guarda, ni borra los cambios de archivos que ya había dicho.
            if !nuevo.is_null() && (clave != "content" || diferencias(nuevo).next().is_some()) {
                junto[clave] = nuevo.clone();
            }
        }
        let (nombre, entrada) = traduce(junto);
        let sale = (antes.as_ref() != Some(&(nombre.clone(), entrada.clone())))
            .then(|| Suceso::Herramienta { id, nombre: nombre.clone(), entrada: entrada.clone() });
        (nombre, entrada, sale)
    }

    fn permiso(&mut self, linea: &Value) -> Vec<Suceso> {
        self.pendientes.push(linea["id"].clone());
        let llamada = &linea["params"]["toolCall"];
        let anunciada = self.herramientas.contains_key(texto(llamada, "toolCallId"));
        let (herramienta, entrada, sale) = self.junta(llamada);
        let opciones = linea["params"]["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| {
                let (clase, de_serie) = match texto(o, "kind") {
                    "allow_once" => (ClaseOpcion::Permitir, "Permitir"),
                    "reject_once" => (ClaseOpcion::Negar, "No"),
                    "reject_always" => (ClaseOpcion::NegarSiempre, "No, nunca"),
                    // Si es de una clase que no se conoce, que no salga nunca por un atajo.
                    _ => (ClaseOpcion::PermitirSiempre, "Permitir siempre"),
                };
                let nombre = Some(texto(o, "name")).filter(|n| !n.is_empty()).unwrap_or(de_serie);
                OpcionPermiso::nueva(texto(o, "optionId"), nombre, clase)
            })
            .collect();
        let mut rutas = vec![texto(&entrada, "file_path")];
        rutas.extend(entrada["archivos"].as_array().into_iter().flatten().map(|a| texto(a, "ruta")));
        let fuera = rutas.iter().any(|ruta| !ruta.is_empty() && cae_fuera(ruta, &self.carpeta));
        let permiso = Suceso::Permiso(Permiso {
            paso: Some(texto(llamada, "toolCallId").to_string()).filter(|paso| !paso.is_empty()),
            id: linea["id"].to_string(),
            herramienta,
            de: None,
            avisos: if fuera { vec![FUERA.into()] } else { vec![] },
            entrada,
            opciones,
            clase: ClasePermiso::Accion,
            delicado: false,
            para_contestar: Value::Null,
        });
        // La que nunca se anunció no se cuenta aparte: puede que solo exista para preguntar.
        sale.filter(|_| anunciada).into_iter().chain([permiso]).collect()
    }
}

impl Lengua for Acp {
    fn abierta(&self) -> bool {
        self.sesion.is_some() && !self.esperas.values().any(|e| matches!(e, Espera::Saludo | Espera::Sesion))
    }

    fn saludo(&mut self) -> Vec<Value> {
        let datos = json!({
            "protocolVersion": 1,
            // Leer y escribir lo hace ella por su cuenta: aquí no se promete lo que no se hace.
            "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
            "clientInfo": {"name": "lup", "title": "Lup", "version": env!("CARGO_PKG_VERSION")},
        });
        vec![self.pide("initialize", datos, Espera::Saludo)]
    }

    fn oye(&mut self, linea: &Value) -> (Vec<Suceso>, Vec<Value>) {
        match linea.get("method").and_then(Value::as_str) {
            None => self.contesta(linea),
            Some("session/update") => (self.novedad(&linea["params"]["update"]), vec![]),
            Some("session/request_permission") => (self.permiso(linea), vec![]),
            Some(_) if linea.get("id").is_some() => {
                let no = json!({"jsonrpc": "2.0", "id": linea["id"],
                    "error": {"code": -32601, "message": "Lup no hace esto"}});
                (vec![], vec![no])
            }
            Some(_) => (vec![], vec![]),
        }
    }

    fn dice(&mut self, orden: Orden) -> Vec<Value> {
        match orden {
            Orden::Mensaje { .. } | Orden::Resume | Orden::Modelo(_) | Orden::Esfuerzo(_) | Orden::Modo(_) => {
                self.esperan.push_back(orden);
                self.suelta()
            }
            // A un permiso se le contesta en el acto, y parar no espera a nada.
            _ => self.en_su_lengua(orden),
        }
    }

    fn paciencia(&self) -> Option<Duration> {
        self.cambio.map(|_| PACIENCIA)
    }

    fn se_cansa(&mut self) -> (Vec<Suceso>, Vec<Value>) {
        let esperaban = std::mem::take(&mut self.esperan);
        let salen = esperaban.into_iter().flat_map(|orden| self.en_su_lengua(orden)).collect();
        self.cambio = None;
        (self.puesto.clone(), salen)
    }
}

impl Acp {
    fn en_su_lengua(&mut self, orden: Orden) -> Vec<Value> {
        let Some(sesion) = self.sesion.clone().filter(|_| self.abierta()) else { return vec![] };
        match orden {
            Orden::Mensaje { texto, imagenes } => {
                let mut partes: Vec<Value> = imagenes
                    .iter()
                    .map(|i| json!({"type": "image", "mimeType": i.tipo, "data": i.base64}))
                    .collect();
                if !texto.is_empty() {
                    partes.push(json!({"type": "text", "text": texto}));
                }
                let datos = json!({"sessionId": sesion, "prompt": partes});
                vec![self.pide("session/prompt", datos, Espera::Turno)]
            }
            Orden::Responder { permiso, respuesta } => {
                let id: Value = serde_json::from_str(&permiso.id).unwrap_or(Value::Null);
                self.pendientes.retain(|p| *p != id);
                let elegida = match respuesta {
                    Respuesta::Opcion(opcion) => Some(opcion),
                    _ => permiso
                        .opciones
                        .iter()
                        .find(|o| o.clase == ClaseOpcion::Negar)
                        .map(|o| o.id.clone()),
                };
                let final_ = match elegida {
                    Some(opcion) => json!({"outcome": "selected", "optionId": opcion}),
                    None => json!({"outcome": "cancelled"}),
                };
                vec![json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": final_}})]
            }
            Orden::Interrumpir => {
                let mut salen = self.adelanta_el_mensaje();
                salen.extend(std::mem::take(&mut self.pendientes).into_iter().map(|id| {
                    json!({"jsonrpc": "2.0", "id": id,
                        "result": {"outcome": {"outcome": "cancelled"}}})
                }));
                salen.push(json!({"jsonrpc": "2.0", "method": "session/cancel",
                    "params": {"sessionId": sesion}}));
                salen
            }
            // El protocolo no cuenta si algo se queda de fondo, ni deja escribir a mitad de un turno.
            Orden::PararFondo | Orden::ParaUno(_) | Orden::Movil(_) | Orden::Conexiones(_) | Orden::AMitad { .. } | Orden::Retira(_) => vec![],
            Orden::Resume => self.en_su_lengua(Orden::Mensaje { texto: RESUME.into(), imagenes: vec![] }),
            Orden::Modelo(modelo) => {
                let (metodo, datos) = match &self.elegibles.modelo {
                    Some(id) => (
                        "session/set_config_option",
                        json!({"sessionId": sesion, "configId": id, "value": modelo}),
                    ),
                    None => {
                        ("session/set_model", json!({"sessionId": sesion, "modelId": modelo}))
                    }
                };
                self.cambia(metodo, datos, Suceso::Modelo(modelo))
            }
            Orden::Esfuerzo(nivel) => {
                let Some(id) = self.elegibles.esfuerzo.clone() else { return vec![] };
                let datos = json!({"sessionId": sesion, "configId": id, "value": nivel});
                self.cambia("session/set_config_option", datos, Suceso::Esfuerzo(Some(nivel)))
            }
            Orden::Modo(modo) => {
                let suyo = self.elegibles.a_su_manera(&modo);
                let (metodo, datos) = match &self.elegibles.modo {
                    Some(id) => (
                        "session/set_config_option",
                        json!({"sessionId": sesion, "configId": id, "value": suyo}),
                    ),
                    None => ("session/set_mode", json!({"sessionId": sesion, "modeId": suyo})),
                };
                self.cambia(metodo, datos, Suceso::Modo(a_nuestra_manera(&suyo)))
            }
        }
    }

    /// Un mensaje que espera a un cambio sale ya: si no, se pondría con él después de haberle dicho que pare.
    fn adelanta_el_mensaje(&mut self) -> Vec<Value> {
        let es_mensaje = |orden: &Orden| matches!(orden, Orden::Mensaje { .. } | Orden::Resume);
        let mensaje = self.esperan.iter().position(es_mensaje).and_then(|ix| self.esperan.remove(ix));
        mensaje.map(|mensaje| self.en_su_lengua(mensaje)).unwrap_or_default()
    }
}

/// Lo que lleva y lo que le cabe. Si al llenarse resume ella sola, la lengua común no lo dice.
fn lleno(novedad: &Value) -> Option<Suceso> {
    Lleno::nuevo(novedad["used"].as_u64()?, novedad["size"].as_u64()?, false).map(Suceso::Lleno)
}

/// Con qué modelo ha dicho que está y cuánto piensa.
fn lo_que_dice(sucesos: &[Suceso]) -> Option<DeSiempre> {
    let modelo = sucesos.iter().find_map(|suceso| if let Suceso::Modelo(m) = suceso { Some(m.clone()) } else { None });
    let esfuerzo = sucesos.iter().find_map(|suceso| if let Suceso::Esfuerzo(n) = suceso { n.clone() } else { None });
    Some(DeSiempre { modelo: modelo?, esfuerzo })
}

/// Las opciones pueden venir sueltas o por grupos.
fn opciones_planas(opciones: &Value) -> Vec<Modelo> {
    opciones
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|o| match o["options"].as_array() {
            Some(grupo) => grupo.clone(),
            None => vec![o.clone()],
        })
        .map(|o| Modelo {
            valor: texto(&o, "value").into(),
            nombre: texto(&o, "name").into(),
            detalle: texto(&o, "description").into(),
            ..Default::default()
        })
        .collect()
}

fn error_en_claro(error: &Value) -> String {
    let dicho = texto(error, "message");
    if error["code"] == -32000 || dicho.contains("uthenticat") {
        return super::FALTA_ENTRAR.into();
    }
    let detalle = match &error["data"] {
        Value::String(detalle) => detalle.clone(),
        otro => texto(otro, "details").to_string(),
    };
    [dicho, &detalle].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": ")
}

/// Los cambios de archivos que trae el contenido de una herramienta.
fn diferencias(contenido: &Value) -> impl Iterator<Item = &Value> {
    contenido.as_array().into_iter().flatten().filter(|c| texto(c, "type") == "diff")
}

/// Le pone el nombre de siempre al dato principal, si no lo trae ya: lo que tenga con otro nombre, o el título.
fn pon(entrada: &mut Value, clave: &str, otros: &[&str], si_no: &str) {
    if entrada[clave].is_string() {
        return;
    }
    let suyo = otros.iter().find(|otro| entrada[**otro].is_string());
    let valor = suyo.and_then(|otro| entrada.as_object_mut()?.remove(*otro));
    entrada[clave] = valor.unwrap_or_else(|| json!(si_no));
}

/// Los archivos que cambia de sitio un «patch» de OpenCode, que solo lo dice ahí.
fn los_que_mueve(parche: &str) -> Value {
    let (mut de, mut movidos) = (None, vec![]);
    for linea in parche.lines() {
        if let Some(ruta) = linea.strip_prefix("*** Update File: ") {
            de = Some(ruta.trim());
        } else if let (Some(a), Some(de)) = (linea.strip_prefix("*** Move to: "), de) {
            movidos.push(json!({"de": de, "a": a.trim()}));
        }
    }
    json!(movidos)
}

/// Pasa sus herramientas a los nombres que ya sabe contar `herramienta.rs`, sin perder nada de lo
/// que trae: lo que aquí no se entienda, la tarjeta del permiso lo enseña tal cual.
fn traduce(llamada: &Value) -> (String, Value) {
    let titulo = texto(llamada, "title");
    let archivos: Vec<Value> = diferencias(&llamada["content"])
        .map(|diff| {
            let clase = if diff["oldText"].is_null() { "nuevo" } else { "cambia" };
            json!({"ruta": diff["path"], "clase": clase, "antes": diff["oldText"], "ahora": diff["newText"],
                "parche": diff["newText"]})
        })
        .collect();
    let sitios: Vec<&str> =
        llamada["locations"].as_array().into_iter().flatten().map(|l| texto(l, "path")).filter(|p| !p.is_empty()).collect();
    if let Some(primero) = archivos.first() {
        let mut entrada = json!({"file_path": primero["ruta"], "archivos": archivos});
        // Al mover un archivo, el cambio solo dice el sitio nuevo: el de antes está aquí.
        if sitios.len() > archivos.len() {
            entrada["sitios"] = json!(sitios);
            entrada["movidos"] = los_que_mueve(texto(&llamada["rawInput"], "patchText"));
        }
        return ("Edit".into(), entrada);
    }
    let mut entrada = match &llamada["rawInput"] {
        Value::Null => json!({}),
        suelta if !suelta.is_object() => json!({"entrada": suelta}),
        entera => entera.clone(),
    };
    const RUTAS: [&str; 5] = ["path", "filePath", "filepath", "absolute_path", "file"];
    let sitio = sitios.first().copied().unwrap_or(titulo);
    let nombre = match texto(llamada, "kind") {
        "read" => {
            pon(&mut entrada, "file_path", &RUTAS, sitio);
            "Read"
        }
        "edit" => {
            pon(&mut entrada, "file_path", &RUTAS, sitio);
            if sitios.len() > 1 {
                entrada["sitios"] = json!(sitios);
            }
            // Con los nombres de siempre se ve qué va a cambiar antes de que cuente cómo ha quedado.
            for (suyo, el_de_siempre) in [("oldString", "old_string"), ("newString", "new_string"), ("replaceAll", "replace_all")] {
                if let Some(valor) = entrada.as_object_mut().and_then(|entrada| entrada.remove(suyo)) {
                    entrada[el_de_siempre] = valor;
                }
            }
            if entrada["content"].is_string() && entrada["old_string"].is_null() { "Write" } else { "Edit" }
        }
        "delete" if !sitios.is_empty() => {
            entrada["archivos"] = sitios.iter().map(|ruta| json!({"ruta": ruta, "clase": "borra"})).collect();
            entrada["file_path"] = json!(sitios[0]);
            "Edit"
        }
        "execute" => {
            if let Value::Array(partes) = &entrada["command"] {
                let partes = partes.iter().map(|parte| match parte.as_str() {
                    Some(parte) if parte.contains(char::is_whitespace) => format!("\"{parte}\""),
                    Some(parte) => parte.to_string(),
                    None => parte.to_string(),
                });
                entrada["command"] = json!(partes.collect::<Vec<_>>().join(" "));
            }
            let dicha = ["command", "cmd"].iter().any(|clave| entrada[*clave].is_string());
            pon(&mut entrada, "command", &["cmd"], titulo);
            // Con la orden a la vista, el título es su explicación.
            if dicha && entrada["description"].is_null() && !titulo.is_empty() && entrada["command"] != titulo {
                entrada["description"] = json!(titulo);
            }
            "Bash"
        }
        "search" => {
            pon(&mut entrada, "pattern", &["query", "regex"], titulo);
            "Grep"
        }
        "fetch" => {
            pon(&mut entrada, "url", &["uri"], titulo);
            "WebFetch"
        }
        _ => titulo,
    };
    (nombre.to_string(), entrada)
}

fn resultado(novedad: &Value) -> Option<Suceso> {
    let estado = texto(novedad, "status");
    if !matches!(estado, "completed" | "failed") {
        return None;
    }
    let trozos: Vec<&str> = novedad["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| texto(c, "type") == "content")
        .map(|c| texto(&c["content"], "text"))
        .filter(|t| !t.is_empty())
        .collect();
    Some(Suceso::Resultado {
        id: texto(novedad, "toolCallId").into(),
        texto: trozos.join("\n"),
        error: estado == "failed",
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::motor::DeQuien;
    use crate::motor::herramienta::{self, Como};

    /// Una IA de mentira ya saludada y con la sesión abierta.
    fn lista() -> Acp {
        let mut acp = Acp::nueva("C:\\x", None);
        acp.saludo();
        let (_, pide) = acp.oye(&json!({"id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}));
        assert_eq!(pide[0]["method"], "session/new");
        acp.oye(&json!({"id":2,"result":{"sessionId":"s1"}}));
        acp
    }

    #[test]
    fn lo_que_se_escribe_antes_de_estar_lista_sale_despues() {
        let mut acp = Acp::nueva("C:\\x", None);
        assert_eq!(acp.saludo()[0]["method"], "initialize");
        assert!(acp.dice(Orden::Mensaje { texto: "hola".into(), imagenes: vec![] }).is_empty());
        acp.oye(&json!({"id":1,"result":{"protocolVersion":1}}));
        let (sucesos, salen) = acp.oye(&json!({"id":2,"result":{"sessionId":"s1"}}));
        assert!(sucesos.contains(&Suceso::Sesion("s1".into())));
        assert_eq!(salen[0]["method"], "session/prompt");
        assert_eq!(salen[0]["params"]["prompt"][0]["text"], "hola");
        assert_eq!(acp.oye(&json!({"id":3,"result":{"stopReason":"end_turn"}})).0, [Suceso::FinTexto, Suceso::FinTurno { error: None }]);
    }

    fn di(texto: &str) -> Orden {
        Orden::Mensaje { texto: texto.into(), imagenes: vec![] }
    }

    /// Con qué va y qué se puede elegir: lo cuenta entero cada vez. Cuánto piensa, solo si con ese modelo se elige.
    fn va_con(modelo: &str, piensa: Option<&str>) -> Value {
        let mut hay = vec![json!({"id":"m","category":"model","currentValue":modelo,
            "options":[{"value":"molde","name":"Molde"},{"value":"centeno","name":"Centeno"}]})];
        hay.extend(piensa.map(|nivel| json!({"id":"n","category":"thought_level","currentValue":nivel,
            "options":[{"value":"low","name":"Low"},{"value":"high","name":"High"}]})));
        json!({"sessionId": "s1", "configOptions": hay})
    }

    /// Lo que se le pide, en corto: «m centeno» es cambiar «m», y de un mensaje, lo que dice.
    fn en_corto(salen: &[Value]) -> Vec<String> {
        let corto = |pide: &Value| match (texto(pide, "method"), &pide["params"]) {
            ("session/set_config_option", datos) => format!("{} {}", texto(datos, "configId"), texto(datos, "value")),
            ("session/prompt", datos) => texto(&datos["prompt"][0], "text").into(),
            (metodo, _) => metodo.into(),
        };
        salen.iter().map(corto).collect()
    }

    /// Una que se ha abierto con «molde», que no piensa.
    fn con_molde() -> Acp {
        let mut acp = Acp::nueva("C:\\x", None);
        acp.saludo();
        acp.oye(&json!({"id":1,"result":{"protocolVersion":1}}));
        acp.oye(&json!({"id":2,"result":va_con("molde", None)}));
        acp
    }

    fn no_quiere(id: u64) -> Value {
        json!({"id":id,"error":{"code":-32602,"message":"No está en tu plan"}})
    }

    fn rechaza(cambio: Suceso) -> Suceso {
        Suceso::Rechaza(Box::new(cambio))
    }

    #[test]
    fn dice_cuanto_lleva_el_chat_tambien_mientras_se_retoma() {
        let llena = json!({"method":"session/update","params":{"sessionId":"s1","update":{
            "sessionUpdate":"usage_update","used":184000,"size":200000,"cost":{"amount":0.12,"currency":"USD"}}}});
        let lleno = [Suceso::Lleno(Lleno::nuevo(184_000, 200_000, false).unwrap())];
        assert_eq!(lista().oye(&llena).0, lleno);
        let mut acp = Acp::nueva("C:\\x", Some("s1".into()));
        acp.saludo();
        acp.oye(&json!({"id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}));
        assert_eq!(acp.oye(&llena).0, lleno);
        // Sin las dos cifras no hay nada que enseñar.
        let coja = json!({"method":"session/update","params":{"update":{"sessionUpdate":"usage_update","used":184000}}});
        assert!(lista().oye(&coja).0.is_empty());
    }

    /// Antigravity ya abierta, con sus palabras para cuánta mano tiene. «antes» es lo que se le pide mientras se abre.
    fn con_modos(antes: Vec<Orden>) -> (Acp, Vec<Suceso>, Vec<Value>) {
        let mut acp = Acp::nueva("C:\\x", None);
        acp.saludo();
        for orden in antes {
            assert!(acp.dice(orden).is_empty());
        }
        acp.oye(&json!({"id":1,"result":{"protocolVersion":1}}));
        let hay = ["default", "accept-edits", "auto", "plan"].map(|modo| json!({"value": modo, "name": modo}));
        let modo = json!({"id":"mode","category":"mode","currentValue":"default","options":hay});
        let (sucesos, salen) = acp.oye(&json!({"id":2,"result":{"sessionId":"s1","configOptions":[modo]}}));
        (acp, sucesos, salen)
    }

    #[test]
    fn cuanta_mano_se_le_da_se_dice_con_sus_palabras_y_se_oye_con_las_nuestras() {
        let (mut acp, sucesos, _) = con_modos(vec![]);
        assert!(sucesos.contains(&Suceso::Modo("default".into())));
        assert_eq!(en_corto(&acp.dice(Orden::Modo("acceptEdits".into()))), ["mode accept-edits"]);
        // Contesta sin decir cómo ha quedado: es lo que se le ha pedido, con el nombre de Lup.
        assert_eq!(acp.oye(&json!({"id":3,"result":{}})).0, [Suceso::Modo("acceptEdits".into())]);
        let sola = json!({"method":"session/update","params":{"update":{
            "sessionUpdate":"current_mode_update","currentModeId":"accept-edits"}}});
        assert_eq!(acp.oye(&sola).0, [Suceso::Modo("acceptEdits".into())]);
        // Cuando no tiene que preguntar nada, a los permisos contesta Lup: ella sigue preguntando.
        assert_eq!(en_corto(&acp.dice(Orden::Modo("bypassPermissions".into()))), ["mode default"]);
    }

    #[test]
    fn la_mano_elegida_antes_de_abrirse_no_la_pisa_la_suya() {
        let (_, sucesos, salen) = con_modos(vec![Orden::Modo("plan".into())]);
        assert!(!sucesos.iter().any(|suceso| matches!(suceso, Suceso::Modo(_))), "{sucesos:?}");
        assert_eq!(en_corto(&salen), ["mode plan"]);
    }

    #[test]
    fn se_le_pide_que_resuma_como_un_mensaje_mas() {
        let mut acp = con_molde();
        assert_eq!(en_corto(&acp.dice(Orden::Resume)), ["/compact"]);
        acp.dice(Orden::Modelo("centeno".into()));
        assert!(acp.dice(Orden::Resume).is_empty());
        assert_eq!(en_corto(&acp.dice(Orden::Interrumpir)), ["/compact", "session/cancel"]);
    }

    #[test]
    fn lo_elegido_llega_antes_que_el_primer_mensaje() {
        let mut acp = Acp::nueva("C:\\x", None);
        acp.saludo();
        for orden in [Orden::Modelo("centeno".into()), Orden::Esfuerzo("high".into()), di("hola")] {
            assert!(acp.dice(orden).is_empty());
        }
        acp.oye(&json!({"id":1,"result":{"protocolVersion":1}}));
        assert!(!acp.abierta());
        let (_, salen) = acp.oye(&json!({"id":2,"result":va_con("molde", None)}));
        assert!(acp.abierta());
        assert_eq!(en_corto(&salen), ["m centeno"]);
        // Cuánto piensa se elige entre lo que trae el modelo nuevo: con el de antes no se podía.
        let (s, salen) = acp.oye(&json!({"id":3,"result":va_con("centeno", Some("low"))}));
        assert!(s.contains(&Suceso::Modelo("centeno".into())), "{s:?}");
        assert_eq!(en_corto(&salen), ["n high"]);
        let (s, salen) = acp.oye(&json!({"id":4,"result":va_con("centeno", Some("high"))}));
        assert!(s.contains(&Suceso::Esfuerzo(Some("high".into()))), "{s:?}");
        assert_eq!(en_corto(&salen), ["hola"]);
    }

    #[test]
    fn con_el_chat_abierto_el_mensaje_tambien_espera_al_cambio() {
        let mut acp = con_molde();
        assert_eq!(en_corto(&acp.dice(Orden::Modelo("centeno".into()))), ["m centeno"]);
        assert!(acp.dice(di("hola")).is_empty());
        assert_eq!(en_corto(&acp.oye(&json!({"id":3,"result":va_con("centeno", Some("low"))})).1), ["hola"]);
        assert_eq!(en_corto(&acp.dice(di("otra"))), ["otra"]);
        // El de ahora no deja elegir cuánto piensa: no se le pide, y se dice que no se sabe.
        acp.dice(Orden::Modelo("molde".into()));
        assert!(acp.dice(Orden::Esfuerzo("low".into())).is_empty() && acp.dice(di("y otra")).is_empty());
        let (s, salen) = acp.oye(&json!({"id":6,"result":va_con("molde", None)}));
        assert!(s.contains(&Suceso::Esfuerzo(None)), "{s:?}");
        assert_eq!(en_corto(&salen), ["y otra"]);
    }

    #[test]
    fn si_dice_que_no_al_cambio_contesta_con_el_que_lleva() {
        let mut acp = con_molde();
        acp.dice(Orden::Modelo("centeno".into()));
        acp.dice(di("hola"));
        let (s, salen) = acp.oye(&no_quiere(3));
        assert_eq!(s[..2], [Suceso::Aviso("No está en tu plan".into()), rechaza(Suceso::Modelo("centeno".into()))]);
        assert!(s.contains(&Suceso::Modelo("molde".into())), "{s:?}");
        assert_eq!(en_corto(&salen), ["hola"]);
    }

    #[test]
    fn si_dice_que_no_a_un_modelo_tampoco_piensa_lo_que_era_para_ese() {
        let mut acp = con_molde();
        acp.dice(Orden::Modelo("centeno".into()));
        acp.oye(&json!({"id":3,"result":va_con("centeno", Some("low"))}));
        for orden in [Orden::Modelo("otro".into()), Orden::Esfuerzo("high".into()), di("hola")] {
            acp.dice(orden);
        }
        assert_eq!(en_corto(&acp.oye(&no_quiere(4)).1), ["hola"]);
        acp.dice(Orden::Esfuerzo("max".into()));
        let (s, _) = acp.oye(&no_quiere(6));
        assert_eq!(s[1], rechaza(Suceso::Esfuerzo(Some("max".into()))));
        assert!(s.contains(&Suceso::Esfuerzo(Some("low".into()))), "{s:?}");
    }

    #[test]
    fn si_tarda_demasiado_en_cambiar_el_mensaje_sale_igual() {
        let mut acp = con_molde();
        assert_eq!(acp.paciencia(), None);
        acp.dice(Orden::Modelo("centeno".into()));
        acp.dice(di("hola"));
        assert!(acp.paciencia().is_some());
        let (s, salen) = acp.se_cansa();
        assert!(s.contains(&Suceso::Modelo("molde".into())), "{s:?}");
        assert_eq!((en_corto(&salen), acp.paciencia()), (vec!["hola".to_string()], None));
        // Y si al final cambia, se dice.
        let (s, salen) = acp.oye(&json!({"id":3,"result":va_con("centeno", Some("low"))}));
        assert!(s.contains(&Suceso::Modelo("centeno".into())), "{s:?}");
        assert!(salen.is_empty(), "{salen:?}");
    }

    #[test]
    fn parar_alcanza_al_mensaje_que_esperaba_a_un_cambio() {
        let mut acp = con_molde();
        for orden in [Orden::Modelo("centeno".into()), Orden::Esfuerzo("high".into()), di("hola")] {
            acp.dice(orden);
        }
        assert_eq!(en_corto(&acp.dice(Orden::Interrumpir)), ["hola", "session/cancel"]);
        // Lo elegido no se pierde por eso.
        assert_eq!(en_corto(&acp.oye(&json!({"id":3,"result":va_con("centeno", Some("low"))})).1), ["n high"]);
    }

    #[test]
    fn sin_entrar_lo_dice_en_claro() {
        let mut acp = Acp::nueva("C:\\x", None);
        acp.saludo();
        acp.oye(&json!({"id":1,"result":{"protocolVersion":1}}));
        // Lo que contesta Copilot 1.0.105 sin haber entrado.
        let (s, _) = acp.oye(&json!({"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"Authentication required"}}));
        assert_eq!(s, [Suceso::Cerrado(Some(crate::motor::FALTA_ENTRAR.into()))]);
    }

    #[test]
    fn al_retomar_no_repite_lo_que_ya_esta_en_pantalla() {
        let mut acp = Acp::nueva("C:\\x", Some("vieja".into()));
        acp.saludo();
        let (_, pide) = acp.oye(&json!({"id":1,"result":{"agentCapabilities":{"loadSession":true}}}));
        assert_eq!((pide[0]["method"].as_str(), pide[0]["params"]["sessionId"].as_str()), (Some("session/load"), Some("vieja")));
        let eco = json!({"method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"viejo"}}}});
        assert!(acp.oye(&eco).0.is_empty());
        acp.oye(&json!({"id":2,"result":{}}));
        assert_eq!(acp.oye(&eco).0, [Suceso::Texto("viejo".into())]);
    }

    #[test]
    fn el_permiso_se_contesta_con_su_misma_opcion() {
        let mut acp = lista();
        let (s, _) = acp.oye(&json!({"id":7,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"c1","title":"npm test","kind":"execute","rawInput":{"command":"npm test"}},"options":[{"optionId":"a","name":"Allow","kind":"allow_once"},{"optionId":"r","name":"Reject","kind":"reject_once"}]}}));
        let [Suceso::Permiso(permiso)] = &s[..] else { panic!("{s:?}") };
        assert_eq!((permiso.herramienta.as_str(), permiso.entrada["command"].as_str()), ("Bash", Some("npm test")));
        let r = acp.dice(Orden::Responder { permiso: permiso.clone(), respuesta: Respuesta::Opcion("a".into()) });
        assert_eq!(r[0], json!({"jsonrpc":"2.0","id":7,"result":{"outcome":{"outcome":"selected","optionId":"a"}}}));
        let no = acp.dice(Orden::Responder { permiso: permiso.clone(), respuesta: Respuesta::No(String::new()) });
        assert_eq!(no[0]["result"]["outcome"]["optionId"], "r");
    }

    #[test]
    fn el_permiso_que_solo_trae_titulo_ensena_lo_que_se_anuncio() {
        let mut acp = lista();
        acp.oye(&json!({"method":"session/update","params":{"update":{"sessionUpdate":"tool_call","toolCallId":"c1","title":"Run","kind":"execute","status":"pending","rawInput":{"command":"rm -rf x"}}}}));
        let (s, _) = acp.oye(&json!({"id":7,"method":"session/request_permission","params":{"toolCall":{"toolCallId":"c1","title":"Clean up"},"options":[]}}));
        let Some(Suceso::Permiso(permiso)) = s.last() else { panic!("{s:?}") };
        assert_eq!((permiso.herramienta.as_str(), permiso.entrada["command"].as_str()), ("Bash", Some("rm -rf x")));
        assert_eq!(permiso.entrada["description"], "Clean up");
    }

    fn permiso(acp: &mut Acp, llamada: Value) -> Permiso {
        let (s, _) = acp.oye(&json!({"id":7,"method":"session/request_permission","params":{"toolCall":llamada,"options":[
            {"optionId":"a","name":"","kind":"allow_once"},{"optionId":"b","name":"Todo hoy","kind":"allow_day"},
            {"optionId":"n","name":"","kind":"reject_always"}]}}));
        let Some(Suceso::Permiso(permiso)) = s.last() else { panic!("{s:?}") };
        permiso.clone()
    }

    #[test]
    fn el_permiso_no_se_calla_nada_de_lo_que_trae() {
        let mut acp = lista();
        let p = permiso(&mut acp, json!({"toolCallId":"c1","title":"Run","kind":"execute","rawInput":{"command":["bash","-lc","rm -rf x"],"cwd":"/otra"}}));
        assert_eq!((p.herramienta.as_str(), &p.entrada), ("Bash", &json!({"command":"bash -lc \"rm -rf x\"","cwd":"/otra","description":"Run"})));
        // Sin orden ninguna, el título es lo único que hay, y no se repite como explicación.
        let p = permiso(&mut acp, json!({"toolCallId":"c2","title":"npm test","kind":"execute"}));
        assert_eq!(p.entrada, json!({"command":"npm test"}));
        let p = permiso(&mut acp, json!({"toolCallId":"c3","title":"Lee","kind":"read","rawInput":{"filePath":"C:\\Windows\\a.ini","limit":3}}));
        assert_eq!((&p.entrada, p.avisos.len()), (&json!({"file_path":"C:\\Windows\\a.ini","limit":3}), 1));
        let p = permiso(&mut acp, json!({"toolCallId":"c4","title":"send_mail","kind":"other","rawInput":{"to":"x"}}));
        assert_eq!((p.herramienta.as_str(), &p.entrada, p.avisos.len()), ("send_mail", &json!({"to":"x"}), 0));
        let p = permiso(&mut acp, json!({"toolCallId":"c5","title":"Borra","kind":"delete","locations":[{"path":"a"},{"path":"b"}]}));
        let cambios = herramienta::cambios(&p.herramienta, &p.entrada);
        assert_eq!(cambios.iter().map(|c| (c.ruta.as_str(), c.como)).collect::<Vec<_>>(), [("a", Como::Borra), ("b", Como::Borra)]);
    }

    #[test]
    fn decir_que_no_nunca_elige_otra_cosa() {
        let mut acp = lista();
        let p = permiso(&mut acp, json!({"toolCallId":"c1","title":"x"}));
        let clases: Vec<_> = p.opciones.iter().map(|o| (o.nombre.as_str(), o.clase)).collect();
        assert_eq!(clases, [
            ("Permitir", ClaseOpcion::Permitir),
            ("Todo hoy", ClaseOpcion::PermitirSiempre),
            ("No, nunca", ClaseOpcion::NegarSiempre),
        ]);
        // No hay un «no» de una sola vez: se cancela, en vez de negarlo para siempre.
        let no = acp.dice(Orden::Responder { permiso: p, respuesta: Respuesta::No(String::new()) });
        assert_eq!(no[0]["result"]["outcome"], json!({"outcome":"cancelled"}));
    }

    #[test]
    fn parar_contesta_los_permisos_que_quedaban() {
        let mut acp = lista();
        acp.oye(&json!({"id":7,"method":"session/request_permission","params":{"toolCall":{"toolCallId":"c1"},"options":[]}}));
        let salen = acp.dice(Orden::Interrumpir);
        assert_eq!(salen[0]["result"]["outcome"]["outcome"], "cancelled");
        assert_eq!(salen[1]["method"], "session/cancel");
    }

    #[test]
    fn ensena_el_cambio_aunque_llegue_mas_tarde() {
        let mut acp = lista();
        let novedad = |u: Value| json!({"method":"session/update","params":{"update":u}});
        acp.oye(&novedad(json!({"sessionUpdate":"tool_call","toolCallId":"c1","title":"Edit a.rs","kind":"edit","status":"pending"})));
        let (s, _) = acp.oye(&novedad(json!({"sessionUpdate":"tool_call_update","toolCallId":"c1","status":"completed","content":[{"type":"diff","path":"a.rs","oldText":"1","newText":"2"}]})));
        let Suceso::Herramienta { nombre, entrada, .. } = &s[0] else { panic!("{s:?}") };
        assert_eq!(herramienta::cambios(nombre, entrada)[0].cuenta(), (1, 1));
        assert!(matches!(&s[1], Suceso::Resultado { error: false, .. }));
        // Lo que escriba después no se lleva por delante el cambio, ni lo repite.
        let (s, _) = acp.oye(&novedad(json!({"sessionUpdate":"tool_call_update","toolCallId":"c1","content":[{"type":"content","content":{"type":"text","text":"hecho"}}]})));
        assert!(s.is_empty(), "{s:?}");
    }

    #[test]
    fn ensena_todos_los_archivos_que_cambia() {
        let mut acp = lista();
        let p = permiso(&mut acp, json!({"toolCallId":"c1","title":"Edit","kind":"edit","content":[
            {"type":"diff","path":"a.rs","oldText":"1","newText":"2"},
            {"type":"content","content":{"type":"text","text":"y"}},
            {"type":"diff","path":"b.rs","oldText":null,"newText":"3\n4"}]}));
        let cambios = herramienta::cambios(&p.herramienta, &p.entrada);
        let visto: Vec<_> = cambios.iter().map(|c| (c.ruta.as_str(), c.como, c.cuenta())).collect();
        assert_eq!(visto, [("a.rs", Como::Cambia, (1, 1)), ("b.rs", Como::Nuevo, (2, 0))]);
    }

    /// Lo que mandó OpenCode 2.6.7 de verdad, con un modelo de mentira: al escribir uno entero no cuenta cómo queda.
    #[test]
    fn lo_que_va_a_escribir_se_ve_aunque_no_cuente_como_queda() {
        let mut acp = lista();
        let mut dice = |id: &str, titulo: &str, suyo: Value| {
            let (s, _) = acp.oye(&json!({"method":"session/update","params":{"update":{"sessionUpdate":"tool_call_update","toolCallId":id,
                "status":"in_progress","kind":"edit","title":titulo,"locations":[{"path":"C:\\x\\a.md"}],"rawInput":suyo}}}));
            let Suceso::Herramienta { nombre, entrada, .. } = &s[0] else { panic!("{s:?}") };
            let cambios = herramienta::cambios(nombre, entrada);
            (nombre.clone(), cambios[0].ruta.clone(), cambios[0].cuenta())
        };
        let ruta = "C:\\x\\a.md";
        assert_eq!(dice("c1", "write", json!({"path": ruta, "content": "uno\ndos\n"})), ("Write".into(), ruta.into(), (2, 0)));
        assert_eq!(dice("c2", "edit", json!({"path": ruta, "oldString": "1", "newString": "2\n3"})), ("Edit".into(), ruta.into(), (2, 1)));
    }

    #[test]
    fn al_mover_un_archivo_se_sabe_tambien_de_donde() {
        let mut acp = lista();
        let novedad = |u: Value| json!({"method":"session/update","params":{"update":u}});
        // Como lo cuenta OpenCode 2.6.7 con su «patch».
        let sitios = json!([{"path":"C:\\x\\a.md"},{"path":"C:\\x\\b.md"}]);
        let (s, _) = acp.oye(&novedad(json!({"sessionUpdate":"tool_call_update","toolCallId":"c1","status":"in_progress","kind":"edit",
            "title":"patch","locations":sitios,"rawInput":{"patchText":"*** Begin Patch\n*** Update File: a.md\n*** Move to: b.md\n@@\n-1\n+2\n*** End Patch"}})));
        let Suceso::Herramienta { entrada, .. } = &s[0] else { panic!("{s:?}") };
        assert_eq!(entrada["sitios"], json!(["C:\\x\\a.md", "C:\\x\\b.md"]));
        let (s, _) = acp.oye(&novedad(json!({"sessionUpdate":"tool_call_update","toolCallId":"c1","status":"completed","locations":sitios,
            "content":[{"type":"diff","path":"C:\\x\\b.md","oldText":"1","newText":"2"}]})));
        let Suceso::Herramienta { entrada, .. } = &s[0] else { panic!("{s:?}") };
        assert_eq!((entrada["archivos"][0]["ruta"].as_str(), entrada["sitios"][0].as_str()), (Some("C:\\x\\b.md"), Some("C:\\x\\a.md")));
        assert_eq!(entrada["movidos"], json!([{"de": "a.md", "a": "b.md"}]));
        // Con un solo archivo no hace falta decirlo.
        let (s, _) = acp.oye(&novedad(json!({"sessionUpdate":"tool_call","toolCallId":"c2","kind":"edit","title":"edit","status":"pending",
            "locations":[{"path":"C:\\x\\a.md"}]})));
        assert!(matches!(&s[1], Suceso::Herramienta { entrada, .. } if entrada["sitios"].is_null()), "{s:?}");
    }

    #[test]
    fn dice_sus_ordenes_y_lo_que_piden() {
        let (s, _) = lista().oye(&json!({"method":"session/update","params":{"update":{"sessionUpdate":"available_commands_update","availableCommands":[
            {"name":"plan","description":"Planea antes","input":{"hint":"qué hay que hacer"}},{"name":"limpia","description":"Empieza de cero","input":null}]}}}));
        let [Suceso::Lista(sabe)] = &s[..] else { panic!("{s:?}") };
        let ordenes: Vec<_> = sabe.ordenes.iter().map(|o| (o.nombre.as_str(), o.pide.as_str(), o.de)).collect();
        assert_eq!(ordenes, [("plan", "qué hay que hacer", DeQuien::Ia), ("limpia", "", DeQuien::Ia)]);
    }

    #[test]
    fn al_abrirse_dice_sus_modelos_cuanto_pueden_pensar_y_con_que_va_siempre() {
        let sabe = |retoma: Option<&str>, abierta: Value| {
            let mut acp = Acp::nueva("C:\\x", retoma.map(String::from));
            acp.saludo();
            acp.oye(&json!({"id":1,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true}}}));
            let mut resultado = json!({"configOptions":[
                {"id":"m","category":"model","currentValue":"grande","options":[
                    {"value":"grande","name":"Grande"},{"value":"rapido","name":"Rápido"}]},
                {"id":"n","category":"thought_level","currentValue":"high","options":[
                    {"value":"low","name":"Low"},{"value":"high","name":"High"}]}]});
            resultado["sessionId"] = abierta;
            let (s, _) = acp.oye(&json!({"id":2,"result":resultado}));
            let Suceso::Lista(sabe) = &s[0] else { panic!("{s:?}") };
            sabe.clone()
        };
        let nueva = sabe(None, json!("s1"));
        let modelos: Vec<_> = nueva.modelos.iter().map(|m| (m.valor.as_str(), m.esfuerzos.join(" "), m.sin_abrir)).collect();
        // De los demás no lo dice hasta que se ponen: no se les cuelga lo que puede este.
        assert_eq!(modelos, [("grande", "low high".to_string(), false), ("rapido", String::new(), true)]);
        assert_eq!(nueva.de_siempre, Some(DeSiempre { modelo: "grande".into(), esfuerzo: Some("high".into()) }));
        // Una de antes puede ir con lo que se eligió entonces.
        assert_eq!(sabe(Some("s0"), Value::Null).de_siempre, None);
    }

    #[test]
    fn cambia_el_modelo_como_diga_cada_una() {
        let mut acp = lista();
        assert_eq!(acp.dice(Orden::Modelo("m".into()))[0]["method"], "session/set_model");
        // Las que no cuentan cómo quedan lo han hecho como se les ha pedido.
        assert_eq!(acp.oye(&json!({"id":3,"result":{}})).0, [Suceso::Modelo("m".into())]);
        acp.oye(&json!({"method":"session/update","params":{"update":{"sessionUpdate":"config_option_update","configOptions":[{"id":"modelo","category":"model","currentValue":"a","options":[{"value":"a","name":"A"}]}]}}}));
        let r = acp.dice(Orden::Modelo("a".into()));
        assert_eq!((r[0]["method"].as_str(), r[0]["params"]["configId"].as_str()), (Some("session/set_config_option"), Some("modelo")));
    }

    #[test]
    fn cambia_cuanto_piensa_si_lo_deja_elegir_y_oye_como_ha_quedado() {
        let mut acp = lista();
        assert!(acp.dice(Orden::Esfuerzo("high".into())).is_empty(), "no ha dicho que se pueda");
        let opciones = |nivel: &str| json!([{"id":"nivel","category":"thought_level","currentValue":nivel,
            "options":[{"value":"low","name":"Low"},{"value":"high","name":"High"}]}]);
        let dice = json!({"sessionUpdate":"config_option_update","configOptions":opciones("low")});
        acp.oye(&json!({"method":"session/update","params":{"update":dice}}));
        let r = acp.dice(Orden::Esfuerzo("high".into()));
        let pide = (r[0]["params"]["configId"].as_str(), r[0]["params"]["value"].as_str());
        assert_eq!(pide, (Some("nivel"), Some("high")));
        let (s, _) = acp.oye(&json!({"id":r[0]["id"],"result":{"configOptions":opciones("high")}}));
        assert_eq!(s, [Suceso::Esfuerzo(Some("high".into()))]);
    }
}
