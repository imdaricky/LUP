// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La lengua de Codex cuando se le lleva desde fuera (`codex app-server`).
//!
//! Una línea de JSON por mensaje, sin la cabecera «jsonrpc». Las formas salen de los tipos que
//! escribe el propio programa (`codex app-server generate-ts`, versión 0.180.0).

use std::collections::HashMap;

use serde_json::{Value, json};

use super::{Imagen, 
    Capacidades, ClaseOpcion, ClasePermiso, DeSiempre, FALTA_ENTRAR, FUERA, Lengua, Limite, Modelo, Opcion,
    OpcionPermiso, Orden, Permiso, Pregunta, Respuesta, Retoma, Suceso, YA_NO_ESTA, cae_fuera, texto, ya_no_la_tiene,
};
use super::imagenes::las_trae;
use crate::idioma::{di, t};
use crate::largos::cache::Cache;
use crate::lleno::Lleno;

enum Espera {
    Saludo,
    Cuenta,
    Modelos,
    Hilo,
    /// Un turno. Si empieza con algo escrito al acabar el anterior, cuál es.
    Turno(Option<String>),
    /// Algo que se le ha escrito con el turno en marcha.
    AMitad(String),
    Limites,
    /// Puede que su versión no lo tenga, y entonces no pasa nada.
    SiSabe,
    Otra,
}

pub struct Codex {
    carpeta: String,
    retoma: Option<String>,
    /// Sigue en otro hilo, que solo recuerda hasta ese turno.
    hasta: Option<String>,
    modelo: Option<String>,
    esfuerzo: Option<String>,
    modo: String,
    /// El modo ha cambiado y hay que decírselo con el siguiente mensaje.
    modo_nuevo: bool,
    hilo: Option<String>,
    turno: Option<String>,
    /// Se ha pedido parar un turno que aún no ha dicho cuál es.
    parar: bool,
    numero: u64,
    esperas: HashMap<u64, Espera>,
    guardado: Vec<Orden>,
    /// Lo escrito mientras trabaja y que aún no ha leído: su número y su texto.
    a_mitad: Vec<(String, String)>,
    /// Lo que se ha escrito antes de saber qué turno es.
    sin_turno: Vec<Orden>,
    cambios: HashMap<String, Value>,
}

impl Codex {
    pub fn nueva(carpeta: &str, retoma: Option<Retoma>, modelo: Option<String>, modo: &str) -> Self {
        Self {
            carpeta: carpeta.into(),
            retoma: retoma.map(|retoma| retoma.sesion.into()),
            hasta: retoma.and_then(|retoma| retoma.hasta).map(Into::into),
            modelo,
            esfuerzo: None,
            modo: modo.into(),
            modo_nuevo: false,
            hilo: None,
            turno: None,
            parar: false,
            numero: 0,
            esperas: HashMap::new(),
            guardado: vec![],
            a_mitad: vec![],
            sin_turno: vec![],
            cambios: HashMap::new(),
        }
    }

    fn pide(&mut self, metodo: &str, datos: Value, espera: Espera) -> Value {
        self.numero += 1;
        self.esperas.insert(self.numero, espera);
        json!({"id": self.numero, "method": metodo, "params": datos})
    }

    fn abre_hilo(&mut self) -> Value {
        self.modo_nuevo = false;
        let (permiso, caja) = normas(&self.modo);
        let mut datos = json!({"cwd": self.carpeta, "approvalPolicy": permiso, "sandbox": caja});
        if let Some(modelo) = &self.modelo {
            datos["model"] = json!(modelo);
        }
        match self.retoma.clone() {
            Some(hilo) => {
                datos["threadId"] = json!(hilo);
                datos["excludeTurns"] = json!(true);
                let metodo = if let Some(turno) = &self.hasta {
                    datos["lastTurnId"] = json!(turno);
                    "thread/fork"
                } else {
                    "thread/resume"
                };
                self.pide(metodo, datos, Espera::Hilo)
            }
            None => self.pide("thread/start", datos, Espera::Hilo),
        }
    }

    fn contesta(&mut self, linea: &Value) -> (Vec<Suceso>, Vec<Value>) {
        let espera = linea["id"].as_u64().and_then(|id| self.esperas.remove(&id));
        if let Some(error) = linea.get("error") {
            let dicho = texto(error, "message").to_string();
            let suceso = match espera {
                Some(Espera::Hilo) if self.retoma.is_some() && ya_no_la_tiene(&dicho) => {
                    Suceso::FinTurno { error: Some(YA_NO_ESTA.into()) }
                }
                Some(Espera::Saludo | Espera::Hilo) => Suceso::Cerrado(Some(dicho)),
                Some(Espera::Turno(escrito)) => {
                    let vuelve = escrito.into_iter().map(Suceso::Devuelto);
                    return (vuelve.chain([Suceso::FinTurno { error: Some(dicho) }]).collect(), vec![]);
                }
                // Ha acabado justo antes, o es un turno al que no se le puede añadir nada: ya se le dirá.
                Some(Espera::AMitad(id)) => return (self.vuelve_sin_leer(&id), vec![]),
                Some(Espera::Limites | Espera::Modelos | Espera::SiSabe) => return (vec![], vec![]),
                _ => Suceso::Aviso(dicho),
            };
            return (vec![suceso], vec![]);
        }
        let resultado = &linea["result"];
        match espera {
            Some(Espera::Saludo) => {
                let cuenta = self.pide("account/read", json!({}), Espera::Cuenta);
                (vec![], vec![json!({"method": "initialized"}), cuenta])
            }
            Some(Espera::Cuenta) => {
                // La cuenta no se guarda ni se enseña: solo interesa si la hay.
                if resultado["account"].is_null() && resultado["requiresOpenaiAuth"] == true {
                    return (vec![Suceso::Cerrado(Some(FALTA_ENTRAR.into()))], vec![]);
                }
                // Se puede entrar con una clave en vez de con ChatGPT, y entonces se paga por uso.
                let cobra = resultado["account"]["type"].as_str().map(|tipo| tipo == "apiKey");
                let sucesos = cobra.map(|si| Suceso::Lista(Capacidades { cobra: Some(si), ..Default::default() }));
                let salen = vec![
                    self.pide("model/list", json!({}), Espera::Modelos),
                    self.pide("account/rateLimits/read", json!({}), Espera::Limites),
                    self.abre_hilo(),
                ];
                (sucesos.into_iter().collect(), salen)
            }
            Some(Espera::Modelos) => {
                let modelos = resultado["data"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|m| m["hidden"] != true)
                    .map(|m| Modelo {
                        valor: texto(m, "model").into(),
                        nombre: texto(m, "displayName").into(),
                        detalle: texto(m, "description").into(),
                        esfuerzos: esfuerzos(m),
                        antiguo: false,
                    })
                    .collect();
                (vec![Suceso::Lista(Capacidades { modelos, ..Default::default() })], vec![])
            }
            Some(Espera::Limites) => (limites(&resultado["rateLimits"]), vec![]),
            Some(Espera::Hilo) => {
                let hilo = texto(&resultado["thread"], "id").to_string();
                self.hilo = Some(hilo.clone());
                let modelo = texto(resultado, "model").to_string();
                let esfuerzo = resultado["reasoningEffort"].as_str().map(String::from);
                let mut sucesos =
                    vec![Suceso::Sesion(hilo), Suceso::Modelo(modelo.clone()), Suceso::Esfuerzo(esfuerzo.clone())];
                if self.retoma.is_none() && self.modelo.is_none() {
                    let de_siempre = Some(DeSiempre { modelo, esfuerzo });
                    sucesos.push(Suceso::Lista(Capacidades { de_siempre, ..Default::default() }));
                }
                let guardado = std::mem::take(&mut self.guardado);
                let salen = guardado.into_iter().flat_map(|orden| self.dice(orden)).collect();
                (sucesos, salen)
            }
            // Al pedirle que resuma contesta sin decir qué turno es: eso llega aparte.
            Some(Espera::Turno(escrito)) if resultado["turn"].is_object() => {
                let turno = &resultado["turn"];
                let numero = turno["id"].as_str().map(|suyo| Suceso::Numero(suyo.into()));
                (escrito.into_iter().map(Suceso::Leido).chain(numero).collect(), self.empieza(turno))
            }
            _ => (vec![], vec![]),
        }
    }

    /// Al retomar puede hablar de él antes de decir que ya está abierto.
    fn es_su_hilo(&self, cual: &str) -> bool {
        self.hilo.as_deref().or(self.retoma.as_deref()) == Some(cual)
    }

    /// Ya se sabe qué turno es: si se había pedido pararlo, es ahora.
    fn empieza(&mut self, turno: &Value) -> Vec<Value> {
        self.turno = turno["id"].as_str().map(String::from);
        let esperaban = std::mem::take(&mut self.sin_turno);
        let mut salen: Vec<Value> = esperaban.into_iter().flat_map(|orden| self.dice(orden)).collect();
        if std::mem::take(&mut self.parar) {
            salen.extend(self.dice(Orden::Interrumpir));
        }
        salen
    }

    fn vuelve_sin_leer(&mut self, id: &str) -> Vec<Suceso> {
        let sitio = self.a_mitad.iter().position(|(suyo, _)| suyo == id);
        sitio.map(|sitio| Suceso::Devuelto(self.a_mitad.remove(sitio).0)).into_iter().collect()
    }

    /// Lo que se le ha escrito sale en el turno cuando lo lee. Lo que lo empezó también sale, y ese ya se ve.
    fn ha_leido(&mut self, dicho: &Value) -> Vec<Suceso> {
        let partes = dicho["content"].as_array().into_iter().flatten();
        let escrito = partes.map(|parte| texto(parte, "text")).collect::<String>();
        let sitio = self.a_mitad.iter().position(|(_, suyo)| *suyo == escrito);
        sitio.map(|sitio| Suceso::Leido(self.a_mitad.remove(sitio).0)).into_iter().collect()
    }

    /// Si el turno acaba bien es que lo ha tenido en cuenta, aunque no lo haya contado. Si lo han parado o ha fallado, no.
    fn se_queda_sin_leer(&mut self, como: &str) -> Vec<Suceso> {
        let suceso: fn(String) -> Suceso = if como == "completed" { Suceso::Leido } else { Suceso::Devuelto };
        std::mem::take(&mut self.a_mitad).into_iter().map(|(id, _)| suceso(id)).collect()
    }

    fn partes(texto: &str, imagenes: &[Imagen]) -> Vec<Value> {
        let imagen = |i: &Imagen| json!({"type": "image", "url": format!("data:{};base64,{}", i.tipo, i.base64)});
        let escrito = (!texto.is_empty()).then(|| json!({"type": "text", "text": texto, "text_elements": []}));
        imagenes.iter().map(imagen).chain(escrito).collect()
    }

    fn empieza_un_turno(&mut self, hilo: &str, partes: Vec<Value>, escrito: Option<String>) -> Value {
        self.parar = false;
        let mut datos = json!({"threadId": hilo, "input": partes});
        if let Some(modelo) = &self.modelo {
            datos["model"] = json!(modelo);
        }
        if let Some(nivel) = &self.esfuerzo {
            datos["effort"] = json!(nivel);
        }
        if std::mem::take(&mut self.modo_nuevo) {
            let (permiso, caja) = normas(&self.modo);
            datos["approvalPolicy"] = json!(permiso);
            datos["sandboxPolicy"] = caja_entera(caja);
        }
        self.pide("turn/start", datos, Espera::Turno(escrito))
    }

    fn cosa(&mut self, cosa: &Value, acabada: bool) -> Vec<Suceso> {
        let id = texto(cosa, "id").to_string();
        let herramienta = |nombre: &str, entrada: Value| Suceso::Herramienta {
            id: id.clone(),
            nombre: nombre.into(),
            entrada,
        };
        let fin = |dicho: String| Suceso::Resultado {
            id: id.clone(),
            texto: dicho,
            error: matches!(texto(cosa, "status"), "failed" | "declined"),
        };
        match (texto(cosa, "type"), acabada) {
            ("agentMessage", true) => vec![Suceso::FinTexto],
            ("userMessage", _) => self.ha_leido(cosa),
            ("reasoning", false) => vec![Suceso::Pensando(String::new())],
            ("commandExecution", false) => {
                vec![herramienta("Bash", json!({"command": cosa["command"]}))]
            }
            ("commandExecution", true) => vec![fin(texto(cosa, "aggregatedOutput").into())],
            ("fileChange", _) => {
                let entrada = entrada_de_cambios(&cosa["changes"]);
                self.cambios.insert(id.clone(), entrada.clone());
                let mut sucesos = vec![herramienta("Edit", entrada)];
                if acabada {
                    sucesos.push(fin(String::new()));
                }
                sucesos
            }
            ("mcpToolCall", false) => {
                let nombre = format!("mcp__{}__{}", texto(cosa, "server"), texto(cosa, "tool"));
                vec![herramienta(&nombre, cosa["arguments"].clone())]
            }
            ("webSearch", false) => vec![herramienta("WebSearch", json!({"query": cosa["query"]}))],
            ("mcpToolCall" | "webSearch", true) => {
                las_trae(&id, &cosa["result"]["content"]).into_iter().chain([fin(String::new())]).collect()
            }
            ("imageView", true) if cosa["path"].is_string() => {
                vec![herramienta("Read", json!({"file_path": cosa["path"]})), fin(String::new())]
            }
            ("contextCompaction", true) => {
                vec![Suceso::Resumido(String::new())]
            }
            _ => vec![],
        }
    }

    fn permiso(&mut self, linea: &Value) -> Option<Permiso> {
        let datos = &linea["params"];
        let mut avisos: Vec<String> = vec![];
        let mut para_contestar = Value::Null;
        // Lo que da «siempre» es distinto para cada cosa: la misma orden exacta, los mismos archivos o el mismo sitio.
        let mut siempre = t!("Permitir siempre esta misma orden en este hilo").to_string();
        let (herramienta, mut entrada, clase) = match texto(linea, "method") {
            "item/commandExecution/requestApproval" => {
                let sitio = texto(&datos["networkApprovalContext"], "host");
                if !sitio.is_empty() {
                    avisos.push(t!("Quiere conectarse a {sitio}."));
                    siempre = t!("Permitir siempre conectarse a {sitio} en este hilo");
                }
                if texto(datos, "kind") == "writeStdin" {
                    avisos.push(t!("Es para escribirle a un programa que ya está en marcha.").into());
                }
                let donde = texto(datos, "cwd");
                if !donde.is_empty() && cae_fuera(donde, &self.carpeta) {
                    avisos.push(t!("Lo ejecuta fuera de la carpeta de este proyecto: {donde}"));
                }
                ("Bash", json!({"command": datos["command"]}), ClasePermiso::Accion)
            }
            "item/fileChange/requestApproval" => {
                siempre = t!("Permitir siempre cambiar estos archivos en este hilo").into();
                let entrada = self.cambios.get(texto(datos, "itemId")).cloned().unwrap_or_else(|| json!({}));
                let archivos = entrada["archivos"].as_array().into_iter().flatten();
                let fuera = |ruta: &str| !ruta.is_empty() && cae_fuera(ruta, &self.carpeta);
                if archivos.flat_map(|a| [texto(a, "ruta"), texto(a, "a")]).any(fuera) {
                    avisos.push(di(FUERA).into());
                }
                if let Some(raiz) = datos["grantRoot"].as_str() {
                    avisos.push(t!("Si dices que sí, podrá escribir en todo lo que hay en {raiz} hasta que acabe este hilo."));
                }
                ("Edit", entrada, ClasePermiso::Accion)
            }
            "item/tool/requestUserInput" => {
                let preguntas = datos["questions"].as_array().cloned().unwrap_or_default();
                let clase = ClasePermiso::Preguntas(
                    preguntas
                        .iter()
                        .map(|p| Pregunta {
                            texto: texto(p, "question").into(),
                            varias: false,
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
                        .collect(),
                );
                para_contestar = preguntas.iter().map(|p| p["id"].clone()).collect();
                ("AskUserQuestion", json!({}), clase)
            }
            _ => return None,
        };
        if let Some(razon) = datos["reason"].as_str() {
            entrada["razon"] = json!(razon);
        }
        Some(Permiso {
            id: linea["id"].to_string(),
            herramienta: herramienta.into(),
            entrada,
            clase,
            opciones: vec![
                OpcionPermiso::nueva("accept", t!("Permitir"), ClaseOpcion::Permitir),
                OpcionPermiso::nueva("acceptForSession", &siempre, ClaseOpcion::PermitirSiempre),
                OpcionPermiso::nueva("decline", t!("No"), ClaseOpcion::Negar),
            ],
            de: None,
            avisos,
            delicado: false,
            para_contestar,
        })
    }
}

impl Lengua for Codex {
    fn abierta(&self) -> bool {
        self.hilo.is_some()
    }

    fn saludo(&mut self) -> Vec<Value> {
        let datos = json!({
            "clientInfo": {"name": "lup", "title": "Lup", "version": env!("CARGO_PKG_VERSION")},
            "capabilities": null,
        });
        vec![self.pide("initialize", datos, Espera::Saludo)]
    }

    fn oye(&mut self, linea: &Value) -> (Vec<Suceso>, Vec<Value>) {
        let datos = &linea["params"];
        let sucesos = match texto(linea, "method") {
            "" => return self.contesta(linea),
            _ if linea.get("id").is_some() => match self.permiso(linea) {
                Some(permiso) => vec![Suceso::Permiso(permiso)],
                None => {
                    let no = json!({"id": linea["id"],
                        "error": {"code": -32601, "message": "Lup no hace esto"}});
                    // Lo que era para la persona no se niega a escondidas.
                    let era_para_ti = matches!(
                        texto(linea, "method"),
                        "item/permissions/requestApproval" | "mcpServer/elicitation/request"
                    );
                    let aviso = t!("Ha pedido un permiso que Lup aún no sabe enseñar, y se le ha dicho que no.");
                    return (era_para_ti.then(|| Suceso::Aviso(aviso.into())).into_iter().collect(), vec![no]);
                }
            },
            "turn/started" => return (vec![Suceso::Empieza], self.empieza(&datos["turn"])),
            "item/agentMessage/delta" => vec![Suceso::Texto(texto(datos, "delta").into())],
            "item/reasoning/summaryTextDelta" => {
                vec![Suceso::Pensando(texto(datos, "delta").into())]
            }
            "item/started" => self.cosa(&datos["item"], false),
            "item/completed" => self.cosa(&datos["item"], true),
            "turn/plan/updated" => {
                let pasos: Vec<Value> = datos["plan"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| {
                        let estado = match texto(p, "status") {
                            "inProgress" => "in_progress",
                            otro => otro,
                        };
                        json!({"content": p["step"], "status": estado})
                    })
                    .collect();
                vec![Suceso::Herramienta {
                    id: format!("plan-{}", texto(datos, "turnId")),
                    nombre: "TodoWrite".into(),
                    entrada: json!({"todos": pasos}),
                }]
            }
            // Mientras lo vuelve a intentar no hay nada que contar.
            "error" if datos["willRetry"] != true => {
                vec![Suceso::Aviso(texto(&datos["error"], "message").into())]
            }
            "account/rateLimits/updated" => limites(&datos["rateLimits"]),
            // Los ayudantes van en su propio hilo, con su propio sitio.
            "thread/tokenUsage/updated" if self.es_su_hilo(texto(datos, "threadId")) => {
                let gasto = &datos["tokenUsage"];
                lleno(gasto).into_iter().chain(Cache::de_codex(&gasto["last"]).map(Suceso::Cache)).collect()
            }
            "turn/completed" => {
                self.turno = None;
                let turno = &datos["turn"];
                let error = (texto(turno, "status") == "failed")
                    .then(|| texto(&turno["error"], "message").to_string());
                let mut sucesos = self.se_queda_sin_leer(texto(turno, "status"));
                sucesos.push(Suceso::FinTurno { error });
                sucesos
            }
            _ => vec![],
        };
        (sucesos, vec![])
    }

    fn dice(&mut self, orden: Orden) -> Vec<Value> {
        let Some(hilo) = self.hilo.clone() else {
            match orden {
                Orden::Modelo(modelo) => self.modelo = Some(modelo),
                Orden::Esfuerzo(nivel) => self.esfuerzo = Some(nivel),
                Orden::Modo(modo) => {
                    // Puede que el hilo ya se haya pedido con el de antes.
                    self.modo = modo;
                    self.modo_nuevo = true;
                }
                Orden::Interrumpir
                | Orden::PararFondo
                | Orden::ParaUno(_)
                | Orden::Movil(_)
                | Orden::Conexiones(_)
                | Orden::Propone(_) => {}
                otra => self.guardado.push(otra),
            }
            return vec![];
        };
        match orden {
            Orden::Mensaje { texto, imagenes } => {
                vec![self.empieza_un_turno(&hilo, Self::partes(&texto, &imagenes), None)]
            }
            Orden::Responder { permiso, respuesta } => {
                let id: Value = serde_json::from_str(&permiso.id).unwrap_or(Value::Null);
                let resultado = match (&permiso.clase, respuesta) {
                    (ClasePermiso::Preguntas(_), Respuesta::Respuestas(dichas)) => {
                        let respuestas: serde_json::Map<String, Value> = permiso
                            .para_contestar
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .zip(dichas)
                            .map(|(id, dicha)| (id.to_string(), json!({"answers": [dicha]})))
                            .collect();
                        json!({"answers": respuestas})
                    }
                    (ClasePermiso::Preguntas(_), _) => json!({"answers": {}}),
                    (_, Respuesta::Opcion(opcion)) => json!({"decision": opcion}),
                    _ => json!({"decision": "decline"}),
                };
                vec![json!({"id": id, "result": resultado})]
            }
            Orden::Interrumpir => match self.turno.clone() {
                Some(turno) => vec![self.pide(
                    "turn/interrupt",
                    json!({"threadId": hilo, "turnId": turno}),
                    Espera::Otra,
                )],
                None => {
                    self.parar = true;
                    vec![]
                }
            },
            Orden::AMitad { id, texto, imagenes, ya } => {
                let partes = Self::partes(&texto, &imagenes);
                let empezando = self.esperas.values().any(|espera| matches!(espera, Espera::Turno(_)));
                match self.turno.clone() {
                    Some(turno) => {
                        self.a_mitad.push((id.clone(), texto));
                        let datos = json!({"threadId": hilo, "input": partes, "expectedTurnId": turno});
                        vec![self.pide("turn/steer", datos, Espera::AMitad(id))]
                    }
                    None if empezando => {
                        self.sin_turno.push(Orden::AMitad { id, texto, imagenes, ya });
                        vec![]
                    }
                    // El turno acaba de acabar.
                    None => vec![self.empieza_un_turno(&hilo, partes, Some(id))],
                }
            }
            // Lo suyo no se queda trabajando de fondo. Y lo que se le ha escrito a mitad ya no se puede retirar.
            Orden::PararFondo | Orden::ParaUno(_) | Orden::Movil(_) | Orden::Conexiones(_) | Orden::Retira(_) | Orden::Propone(_) => vec![],
            Orden::Objetivo(Some(objetivo)) => {
                let datos = json!({"threadId": hilo, "objective": objetivo, "status": "active"});
                vec![self.pide("thread/goal/set", datos, Espera::SiSabe)]
            }
            Orden::Objetivo(None) => vec![self.pide("thread/goal/clear", json!({"threadId": hilo}), Espera::SiSabe)],
            Orden::Resume => {
                self.parar = false;
                vec![self.pide("thread/compact/start", json!({"threadId": hilo}), Espera::Turno(None))]
            }
            Orden::Modelo(modelo) => {
                self.modelo = Some(modelo);
                vec![]
            }
            Orden::Esfuerzo(nivel) => {
                self.esfuerzo = Some(nivel);
                vec![]
            }
            Orden::Modo(modo) => {
                self.modo = modo;
                self.modo_nuevo = true;
                vec![]
            }
        }
    }
}

/// Lo que ha leído y escrito la última vez: la suma de todas las veces no dice cuánto sitio queda.
fn lleno(gasto: &Value) -> Option<Suceso> {
    let (lleva, cabe) = (gasto["last"]["totalTokens"].as_u64()?, gasto["modelContextWindow"].as_u64()?);
    Lleno::nuevo(lleva, cabe, true).map(Suceso::Lleno)
}

fn esfuerzos(modelo: &Value) -> Vec<String> {
    let suyos = modelo["supportedReasoningEfforts"].as_array().into_iter().flatten();
    suyos.map(|esfuerzo| texto(esfuerzo, "reasoningEffort").into()).collect()
}

/// Cuándo pregunta y qué puede tocar, según el modo elegido.
fn normas(modo: &str) -> (&'static str, &'static str) {
    match modo {
        "acceptEdits" => ("on-request", "workspace-write"),
        "plan" => ("on-request", "read-only"),
        "bypassPermissions" => ("never", "danger-full-access"),
        _ => ("untrusted", "workspace-write"),
    }
}

/// Al cambiar a media conversación, la misma norma se escribe de otra forma.
fn caja_entera(caja: &str) -> Value {
    match caja {
        "read-only" => json!({"type": "readOnly", "networkAccess": false}),
        "danger-full-access" => json!({"type": "dangerFullAccess"}),
        _ => json!({"type": "workspaceWrite", "writableRoots": [], "networkAccess": false,
            "excludeTmpdirEnvVar": false, "excludeSlashTmp": false}),
    }
}

/// Los cambios de una vez, archivo por archivo: cada uno es nuevo, se borra o cambia.
fn entrada_de_cambios(cambios: &Value) -> Value {
    let archivos: Vec<Value> = cambios
        .as_array()
        .into_iter()
        .flatten()
        .map(|cambio| {
            let (clase, destino) = match texto(&cambio["kind"], "type") {
                "add" => ("nuevo", ""),
                "delete" => ("borra", ""),
                _ => ("cambia", texto(&cambio["kind"], "move_path")),
            };
            let entero = texto(cambio, "diff");
            // Si además lo cambia de sitio, lo repite en inglés al final del parche.
            let parche = match entero.rsplit_once("\n\nMoved to: ") {
                Some((parche, _)) if !destino.is_empty() => parche,
                _ => entero,
            };
            json!({"ruta": cambio["path"], "a": destino, "clase": clase, "parche": parche})
        })
        .collect();
    json!({"file_path": archivos.first().map(|a| a["ruta"].clone()), "archivos": archivos})
}

fn limites(datos: &Value) -> Vec<Suceso> {
    let limites: Vec<Limite> = ["primary", "secondary"]
        .iter()
        .filter_map(|clave| {
            let ventana = &datos[clave];
            let minutos = ventana["windowDurationMins"].as_i64().unwrap_or(0);
            Some(Limite {
                nombre: match minutos {
                    1..=1440 => "5 horas",
                    1441..=20160 => "Semana",
                    _ => "Mes",
                },
                usado: ventana["usedPercent"].as_f64()? as f32 / 100.,
                renueva: ventana["resetsAt"].as_i64().unwrap_or(0),
                dura: u64::try_from(minutos).unwrap_or(0) * 60,
            })
        })
        .collect();
    if limites.is_empty() { vec![] } else { vec![Suceso::Limites(limites)] }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::motor::herramienta::{self, Como};

    fn lista(modo: &str) -> Codex {
        let mut c = Codex::nueva("C:\\x", None, None, modo);
        c.saludo();
        let (_, salen) = c.oye(&json!({"id":1,"result":{"userAgent":"lup/0.180.0"}}));
        assert_eq!((salen[0]["method"].as_str(), salen[1]["method"].as_str()), (Some("initialized"), Some("account/read")));
        let (_, salen) = c.oye(&json!({"id":2,"result":{"account":{"type":"chatgpt"},"requiresOpenaiAuth":true}}));
        assert_eq!(salen[2]["method"], "thread/start");
        let (s, _) = c.oye(&json!({"id":5,"result":{"thread":{"id":"h1"},"model":"m","reasoningEffort":"medium"}}));
        let medio = Some("medium".to_string());
        let de_siempre = Some(DeSiempre { modelo: "m".into(), esfuerzo: medio.clone() });
        assert_eq!(s, [
            Suceso::Sesion("h1".into()),
            Suceso::Modelo("m".into()),
            Suceso::Esfuerzo(medio),
            Suceso::Lista(Capacidades { de_siempre, ..Default::default() }),
        ]);
        c
    }

    #[test]
    fn con_un_modelo_elegido_no_dice_que_ese_sea_el_de_siempre() {
        let mut c = Codex::nueva("C:\\x", None, Some("gpt-6".into()), "default");
        c.saludo();
        c.oye(&json!({"id":1,"result":{}}));
        c.oye(&json!({"id":2,"result":{"account":{"type":"chatgpt"}}}));
        let (s, _) = c.oye(&json!({"id":5,"result":{"thread":{"id":"h1"},"model":"gpt-6"}}));
        assert!(s.contains(&Suceso::Modelo("gpt-6".into())));
        assert!(!s.iter().any(|suceso| matches!(suceso, Suceso::Lista(_))), "{s:?}");
    }

    #[test]
    fn sin_cuenta_lo_dice_y_no_abre_nada() {
        let mut c = Codex::nueva("C:\\x", None, None, "default");
        c.saludo();
        c.oye(&json!({"id":1,"result":{}}));
        // Lo que contesta la 0.180.0 sin haber entrado.
        let (s, salen) = c.oye(&json!({"id":2,"result":{"account":null,"userId":null,"requiresOpenaiAuth":true,"workspaceRouting":null}}));
        assert_eq!(s, [Suceso::Cerrado(Some(FALTA_ENTRAR.into()))]);
        assert!(salen.is_empty());
    }

    #[test]
    fn dice_si_se_paga_por_uso_antes_de_mandar_nada() {
        let cobra = |tipo: &str| {
            let mut c = Codex::nueva("C:\\x", None, None, "default");
            c.saludo();
            c.oye(&json!({"id":1,"result":{}}));
            c.oye(&json!({"id":2,"result":{"account":{"type":tipo},"requiresOpenaiAuth":true}})).0
        };
        let dice = |si| vec![Suceso::Lista(Capacidades { cobra: Some(si), ..Default::default() })];
        assert_eq!((cobra("apiKey"), cobra("chatgpt")), (dice(true), dice(false)));
    }

    #[test]
    fn dice_sus_modelos_y_cuanto_puede_pensar_cada_uno() {
        let mut c = lista("default");
        let (s, _) = c.oye(&json!({"id":3,"result":{"data":[
            {"model":"gpt-6","displayName":"GPT-6","description":"El de siempre","hidden":false,"supportedReasoningEfforts":[
                {"reasoningEffort":"low","description":"Rápido"},{"reasoningEffort":"high","description":"A fondo"}]},
            {"model":"viejo","displayName":"Viejo","description":"","hidden":true,"supportedReasoningEfforts":[]}]}}));
        let [Suceso::Lista(sabe)] = &s[..] else { panic!("{s:?}") };
        let modelos: Vec<_> = sabe.modelos.iter().map(|m| (m.valor.as_str(), m.esfuerzos.join(" "))).collect();
        assert_eq!(modelos, [("gpt-6", "low high".to_string())]);
    }

    #[test]
    fn manda_el_mensaje_a_su_hilo() {
        let mut c = lista("default");
        let m = c.dice(Orden::Mensaje { texto: "hola".into(), imagenes: vec![] });
        assert_eq!(m[0]["method"], "turn/start");
        assert_eq!(m[0]["params"]["threadId"], "h1");
        assert_eq!(m[0]["params"]["input"][0], json!({"type":"text","text":"hola","text_elements":[]}));
        assert!(m[0]["params"].get("sandboxPolicy").is_none());
    }

    #[test]
    fn el_modelo_y_cuanto_piensa_van_en_cada_mensaje_si_se_han_elegido() {
        let mut c = lista("default");
        let mut manda = |ordenes: Vec<Orden>| {
            ordenes.into_iter().for_each(|orden| assert!(c.dice(orden).is_empty()));
            let datos = c.dice(Orden::Mensaje { texto: "a".into(), imagenes: vec![] })[0]["params"].clone();
            (datos["model"].clone(), datos["effort"].clone())
        };
        assert_eq!(manda(vec![]), (Value::Null, Value::Null));
        let elige = vec![Orden::Modelo("gpt-6".into()), Orden::Esfuerzo("high".into())];
        assert_eq!(manda(elige), (json!("gpt-6"), json!("high")));
        assert_eq!(manda(vec![Orden::Esfuerzo("low".into())]), (json!("gpt-6"), json!("low")));
    }

    #[test]
    fn el_modo_nuevo_va_con_el_siguiente_mensaje_y_solo_con_ese() {
        let mut c = lista("default");
        c.dice(Orden::Modo("plan".into()));
        let m = c.dice(Orden::Mensaje { texto: "a".into(), imagenes: vec![] });
        assert_eq!(m[0]["params"]["sandboxPolicy"]["type"], "readOnly");
        let m = c.dice(Orden::Mensaje { texto: "b".into(), imagenes: vec![] });
        assert!(m[0]["params"].get("sandboxPolicy").is_none());
    }

    #[test]
    fn el_modo_cambiado_mientras_se_abre_el_hilo_tambien_cuenta() {
        let mut c = Codex::nueva("C:\\x", None, None, "bypassPermissions");
        c.saludo();
        c.oye(&json!({"id":1,"result":{}}));
        c.oye(&json!({"id":2,"result":{"account":{"type":"chatgpt"}}}));
        // El hilo ya se ha pedido con el modo de antes y aún no ha contestado.
        c.dice(Orden::Modo("plan".into()));
        c.oye(&json!({"id":5,"result":{"thread":{"id":"h1"},"model":"m"}}));
        let m = c.dice(Orden::Mensaje { texto: "a".into(), imagenes: vec![] });
        assert_eq!(m[0]["params"]["sandboxPolicy"]["type"], "readOnly");
    }

    #[test]
    fn pide_permiso_para_una_orden_y_para_un_cambio() {
        let mut c = lista("default");
        let (s, _) = c.oye(&json!({"id":0,"method":"item/commandExecution/requestApproval","params":{"itemId":"i1","command":"npm test","reason":"probar"}}));
        let [Suceso::Permiso(p)] = &s[..] else { panic!() };
        assert_eq!((p.entrada["command"].as_str(), p.entrada["razon"].as_str()), (Some("npm test"), Some("probar")));
        let r = c.dice(Orden::Responder { permiso: p.clone(), respuesta: Respuesta::Opcion("accept".into()) });
        assert_eq!(r[0], json!({"id":0,"result":{"decision":"accept"}}));

        c.oye(&json!({"method":"item/started","params":{"item":{"type":"fileChange","id":"i2","status":"inProgress","changes":[{"path":"a.rs","kind":{"type":"update"},"diff":"@@ -1 +1 @@\n-1\n+2"}]}}}));
        let (s, _) = c.oye(&json!({"id":1,"method":"item/fileChange/requestApproval","params":{"itemId":"i2"}}));
        let [Suceso::Permiso(p)] = &s[..] else { panic!() };
        assert_eq!(p.entrada["file_path"], "a.rs");
        assert!(p.avisos.is_empty());
        let r = c.dice(Orden::Responder { permiso: p.clone(), respuesta: Respuesta::No("no".into()) });
        assert_eq!(r[0]["result"]["decision"], "decline");
    }

    #[test]
    fn de_varios_archivos_de_una_vez_no_se_calla_ninguno() {
        let mut c = lista("default");
        let cambios = json!([
            {"path":"a.rs","kind":{"type":"update","move_path":"b.rs"},"diff":"@@ -1 +1 @@\n-1\n+2\n\nMoved to: b.rs"},
            {"path":"C:\\Windows\\win.ini","kind":{"type":"delete"},"diff":"[fonts]\n"},
            {"path":"c.rs","kind":{"type":"add"},"diff":"uno\ndos\n"},
        ]);
        c.oye(&json!({"method":"item/started","params":{"item":{"type":"fileChange","id":"i2","changes":cambios}}}));
        let (s, _) = c.oye(&json!({"id":1,"method":"item/fileChange/requestApproval","params":{"itemId":"i2","grantRoot":"C:\\x\\y"}}));
        let [Suceso::Permiso(p)] = &s[..] else { panic!() };
        let cambios = herramienta::cambios(&p.herramienta, &p.entrada);
        let visto: Vec<_> = cambios.iter().map(|c| (c.ruta.as_str(), c.como, c.cuenta())).collect();
        assert_eq!(visto, [
            ("a.rs → b.rs", Como::Cambia, (1, 1)),
            ("C:\\Windows\\win.ini", Como::Borra, (0, 1)),
            ("c.rs", Como::Nuevo, (2, 0)),
        ]);
        assert_eq!(p.avisos, [FUERA, "Si dices que sí, podrá escribir en todo lo que hay en C:\\x\\y hasta que acabe este hilo."]);
        assert_eq!(p.opciones[1].nombre, "Permitir siempre cambiar estos archivos en este hilo");
    }

    #[test]
    fn avisa_de_donde_y_a_donde() {
        let mut c = lista("default");
        let mut pide = |datos: Value| {
            let (s, _) = c.oye(&json!({"id":0,"method":"item/commandExecution/requestApproval","params":datos}));
            let [Suceso::Permiso(p)] = &s[..] else { panic!() };
            (p.avisos.join(" | "), p.opciones[1].nombre.clone())
        };
        let misma = "Permitir siempre esta misma orden en este hilo".to_string();
        assert_eq!(pide(json!({"kind":"command","command":"ls","cwd":"C:\\x"})), (String::new(), misma.clone()));
        assert_eq!(
            pide(json!({"kind":"command","command":"ls","cwd":"C:\\otra"})),
            ("Lo ejecuta fuera de la carpeta de este proyecto: C:\\otra".into(), misma.clone())
        );
        assert_eq!(
            pide(json!({"kind":"command","command":"npm i","networkApprovalContext":{"host":"registry.npmjs.org","protocol":"https"}})),
            ("Quiere conectarse a registry.npmjs.org.".into(), "Permitir siempre conectarse a registry.npmjs.org en este hilo".into())
        );
        assert_eq!(pide(json!({"kind":"writeStdin","command":"y"})).0, "Es para escribirle a un programa que ya está en marcha.");
    }

    #[test]
    fn sus_preguntas_se_contestan_por_su_numero() {
        let mut c = lista("default");
        let (s, _) = c.oye(&json!({"id":3,"method":"item/tool/requestUserInput","params":{"questions":[
            {"id":"q1","question":"¿Color?","options":[{"label":"Azul","description":""}]},{"id":"q2","question":"¿Nombre?"}]}}));
        let [Suceso::Permiso(p)] = &s[..] else { panic!() };
        let r = c.dice(Orden::Responder { permiso: p.clone(), respuesta: Respuesta::Respuestas(vec!["Azul".into(), "Lup".into()]) });
        assert_eq!(r[0]["result"]["answers"], json!({"q1":{"answers":["Azul"]},"q2":{"answers":["Lup"]}}));
    }

    #[test]
    fn lo_que_no_sabe_ensenar_no_se_niega_a_escondidas() {
        let mut c = lista("default");
        let (s, salen) = c.oye(&json!({"id":4,"method":"item/permissions/requestApproval","params":{}}));
        assert!(matches!(&s[..], [Suceso::Aviso(_)]));
        assert_eq!(salen[0]["error"]["code"], -32601);
        assert!(c.oye(&json!({"id":5,"method":"attestation/generate","params":{}})).0.is_empty());
    }

    #[test]
    fn los_reintentos_no_molestan_pero_el_fallo_final_si() {
        let mut c = lista("default");
        assert!(c.oye(&json!({"method":"error","params":{"error":{"message":"Reconnecting... 2/5"},"willRetry":true}})).0.is_empty());
        let (s, _) = c.oye(&json!({"method":"turn/completed","params":{"turn":{"id":"t","status":"failed","error":{"message":"sin red"}}}}));
        assert_eq!(s, [Suceso::FinTurno { error: Some("sin red".into()) }]);
    }

    #[test]
    fn si_se_para_antes_de_que_diga_que_turno_es_se_para_en_cuanto_lo_dice() {
        let di = |texto: &str| Orden::Mensaje { texto: texto.into(), imagenes: vec![] };
        let empieza = |turno: &str| json!({"method":"turn/started","params":{"turn":{"id":turno}}});
        let mut c = lista("default");
        let pide = c.dice(di("hola"));
        assert!(c.dice(Orden::Interrumpir).is_empty());
        let (_, salen) = c.oye(&json!({"id":pide[0]["id"],"result":{"turn":{"id":"t9"}}}));
        assert_eq!(salen.len(), 1, "no lo para");
        assert_eq!((texto(&salen[0], "method"), texto(&salen[0]["params"], "turnId")), ("turn/interrupt", "t9"));
        assert!(c.oye(&empieza("t9")).1.is_empty());
        // El siguiente no tiene nada que ver.
        c.oye(&json!({"method":"turn/completed","params":{"turn":{"id":"t9","status":"interrupted"}}}));
        c.dice(Orden::Interrumpir);
        c.dice(di("otra"));
        assert!(c.oye(&empieza("t10")).1.is_empty());
    }

    /// Con la forma de los tipos de la 0.180.0.
    fn gasta(hilo: &str, ultima: u64, cabe: Value) -> Value {
        let cuenta = |todo: u64| json!({"totalTokens":todo,"inputTokens":todo - 100,"cachedInputTokens":0,
            "cacheWriteInputTokens":0,"outputTokens":100,"reasoningOutputTokens":0});
        json!({"method":"thread/tokenUsage/updated","params":{"threadId":hilo,"turnId":"t1","tokenUsage":{
            "total":cuenta(900_000),"last":cuenta(ultima),"modelContextWindow":cabe}}})
    }

    #[test]
    fn dice_cuanto_lleva_el_chat_por_lo_ultimo_y_no_por_la_suma() {
        let mut c = lista("default");
        let lleno = |lleva| {
            let cache = Cache::de_codex(&json!({"inputTokens": lleva - 100, "cachedInputTokens": 0}));
            [Suceso::Lleno(Lleno::nuevo(lleva, 258_400, true).unwrap()), Suceso::Cache(cache.unwrap())]
        };
        assert_eq!(c.oye(&gasta("h1", 64_600, json!(258_400))).0, lleno(64_600));
        let sin_medida = c.oye(&gasta("h1", 64_600, Value::Null)).0;
        assert!(!sin_medida.iter().any(|uno| matches!(uno, Suceso::Lleno(_))), "se inventa cuánto cabe");
        assert!(c.oye(&gasta("ayudante", 9_000, json!(258_400))).0.is_empty());
        // Al retomar, lo dice antes de que el hilo esté abierto.
        let mut c = Codex::nueva("C:\\x", Some(Retoma { sesion: "h1", hasta: None }), None, "default");
        assert_eq!(c.oye(&gasta("h1", 31_000, json!(258_400))).0, lleno(31_000));
    }

    /// Con la forma que dice la guía de su app-server: aquí no hay ningún Codex con el que probarlo.
    #[test]
    fn al_volver_atras_sigue_en_otro_hilo_que_solo_recuerda_hasta_ahi() {
        let mut c = Codex::nueva("C:\\x", Some(Retoma { sesion: "h1", hasta: Some("t2") }), None, "default");
        c.saludo();
        c.oye(&json!({"id":1,"result":{}}));
        let (_, salen) = c.oye(&json!({"id":2,"result":{"account":{"type":"chatgpt"}}}));
        let abre = salen.iter().find(|linea| texto(linea, "method").starts_with("thread/")).unwrap();
        assert_eq!(abre["method"], "thread/fork");
        let datos = &abre["params"];
        assert_eq!([&datos["threadId"], &datos["lastTurnId"], &datos["excludeTurns"]], [&json!("h1"), &json!("t2"), &json!(true)]);
        let (s, _) = c.oye(&json!({"id":abre["id"],"result":{"thread":{"id":"h2"},"model":"m"}}));
        assert_eq!(s[0], Suceso::Sesion("h2".into()));
        // Lo que se le dice va al nuevo, y de cada mensaje se sabe qué turno es.
        let manda = c.dice(Orden::Mensaje { texto: "otra cosa".into(), imagenes: vec![] });
        assert_eq!(manda[0]["params"]["threadId"], "h2");
        assert_eq!(c.oye(&json!({"id":manda[0]["id"],"result":{"turn":{"id":"t7"}}})).0, [Suceso::Numero("t7".into())]);
    }

    /// Con la forma que dice la guía de su app-server.
    #[test]
    fn se_le_pone_y_se_le_quita_un_objetivo_y_si_no_sabe_no_pasa_nada() {
        let mut c = lista("default");
        let pone = c.dice(Orden::Objetivo(Some("Que pasen las pruebas".into())));
        let datos = json!({"threadId":"h1","objective":"Que pasen las pruebas","status":"active"});
        assert_eq!((texto(&pone[0], "method"), &pone[0]["params"]), ("thread/goal/set", &datos));
        let no_sabe = json!({"id":pone[0]["id"],"error":{"code":-32601,"message":"Method not found"}});
        assert_eq!(c.oye(&no_sabe), (vec![], vec![]));
        assert_eq!(texto(&c.dice(Orden::Objetivo(None))[0], "method"), "thread/goal/clear");
    }

    #[test]
    fn se_le_pide_que_resuma_y_se_puede_parar() {
        let mut c = lista("default");
        let pide = c.dice(Orden::Resume);
        assert_eq!((texto(&pide[0], "method"), &pide[0]["params"]), ("thread/compact/start", &json!({"threadId":"h1"})));
        assert_eq!(c.oye(&json!({"method":"turn/started","params":{"turn":{"id":"t3"}}})).0, [Suceso::Empieza]);
        assert_eq!(c.oye(&json!({"id":pide[0]["id"],"result":{}})), (vec![], vec![]));
        assert_eq!(c.dice(Orden::Interrumpir)[0]["params"]["turnId"], "t3");
        // Si no puede, el turno se da por acabado y dice por qué.
        let pide = c.dice(Orden::Resume);
        let (s, _) = c.oye(&json!({"id":pide[0]["id"],"error":{"code":-32600,"message":"nada que resumir"}}));
        assert_eq!(s, [Suceso::FinTurno { error: Some("nada que resumir".into()) }]);
    }

    fn a_mitad(id: &str, texto: &str) -> Orden {
        Orden::AMitad { id: id.into(), texto: texto.into(), imagenes: vec![], ya: false }
    }

    fn acaba(como: &str) -> Value {
        json!({"method":"turn/completed","params":{"turn":{"id":"t9","status":como}}})
    }

    #[test]
    fn lo_que_se_escribe_mientras_trabaja_se_suma_al_turno() {
        let empieza = json!({"method":"turn/started","params":{"turn":{"id":"t9"}}});
        let mut c = lista("default");
        c.dice(Orden::Mensaje { texto: "hola".into(), imagenes: vec![] });
        // Aún no ha dicho qué turno es: sale en cuanto lo dice.
        assert!(c.dice(a_mitad("a", "y esto")).is_empty());
        let (_, salen) = c.oye(&empieza);
        assert_eq!(texto(&salen[0], "method"), "turn/steer");
        assert_eq!(salen[0]["params"], json!({"threadId":"h1","expectedTurnId":"t9",
            "input":[{"type":"text","text":"y esto","text_elements":[]}]}));
        assert_eq!(c.oye(&json!({"id":salen[0]["id"],"result":{"turnId":"t9"}})), (vec![], vec![]));
        // Al leerlo, lo cuenta como una cosa más del turno.
        let lee = |dicho: &str| json!({"method":"item/started","params":{"item":{"type":"userMessage","id":"u",
            "content":[{"type":"text","text":dicho}]}}});
        assert!(c.oye(&lee("hola")).0.is_empty());
        assert_eq!(c.oye(&lee("y esto")).0, [Suceso::Leido("a".into())]);
        assert_eq!(c.oye(&acaba("completed")).0, [Suceso::FinTurno { error: None }]);
    }

    #[test]
    fn lo_que_no_ha_llegado_a_leer_vuelve() {
        let con_uno = || {
            let mut c = lista("default");
            c.oye(&json!({"method":"turn/started","params":{"turn":{"id":"t9"}}}));
            let sale = c.dice(a_mitad("a", "y esto"));
            (c, sale[0]["id"].clone())
        };
        // El turno ha acabado justo antes, o es uno al que no se le puede añadir nada.
        let (mut c, pide) = con_uno();
        assert_eq!(c.oye(&json!({"id":pide,"error":{"code":-32600,"message":"no active turn"}})).0, [Suceso::Devuelto("a".into())]);
        // Lo ha parado la persona antes de que lo leyera.
        let (mut c, _) = con_uno();
        assert_eq!(c.oye(&acaba("interrupted")).0, [Suceso::Devuelto("a".into()), Suceso::FinTurno { error: None }]);
        // Si acaba bien es que lo ha tenido en cuenta, aunque no lo haya contado.
        let (mut c, _) = con_uno();
        assert_eq!(c.oye(&acaba("completed")).0, [Suceso::Leido("a".into()), Suceso::FinTurno { error: None }]);
    }

    #[test]
    fn si_el_turno_ya_ha_acabado_lo_escrito_empieza_otro() {
        let mut c = lista("default");
        let pide = c.dice(a_mitad("a", "llego tarde"));
        assert_eq!(texto(&pide[0], "method"), "turn/start");
        let sale = [Suceso::Leido("a".into()), Suceso::Numero("t2".into())];
        assert_eq!(c.oye(&json!({"id":pide[0]["id"],"result":{"turn":{"id":"t2"}}})).0, sale);
        let pide = c.dice(a_mitad("b", "y otra"));
        assert_eq!(texto(&pide[0], "method"), "turn/steer");
    }

    #[test]
    fn no_atiende_hasta_que_no_hay_hilo() {
        assert!(!Codex::nueva("C:\\x", None, None, "default").abierta());
        assert!(lista("default").abierta());
    }

    #[test]
    fn para_el_turno_que_esta_en_marcha() {
        let mut c = lista("default");
        assert!(c.dice(Orden::Interrumpir).is_empty());
        assert_eq!(c.oye(&json!({"method":"turn/started","params":{"turn":{"id":"t9"}}})).0, [Suceso::Empieza]);
        assert_eq!(c.dice(Orden::Interrumpir)[0]["params"], json!({"threadId":"h1","turnId":"t9"}));
    }
}
