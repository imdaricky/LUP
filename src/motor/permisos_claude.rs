// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los permisos de Claude Code, en claro: qué se concede de verdad con «siempre» y de qué avisa.
//!
//! Lo que no se entiende no se ofrece: un botón que dé más de lo que dice es peor que no tenerlo.

use serde_json::Value;

use crate::idioma::{di, t};
use super::herramienta::{a_la_vista, nombre_de_archivo, nombre_de_herramienta, recorta};
use super::texto;

/// Una cosa que se concedería: en corto para el botón, y entera para quien quiera leerla.
struct Concede {
    corto: String,
    entero: String,
    donde: &'static str,
}

/// El botón de «siempre» y su explicación, según lo que propone Claude Code.
pub fn siempre(sugerencias: &Value) -> Option<(String, String)> {
    let mut todo: Vec<Concede> = vec![];
    for sugerencia in sugerencias.as_array()? {
        todo.extend(una(sugerencia)?);
    }
    let mut sitios: Vec<&'static str> = vec![];
    for concede in &todo {
        if !sitios.contains(&concede.donde) {
            sitios.push(concede.donde);
        }
    }
    let grupos: Vec<String> = sitios
        .iter()
        .map(|donde| {
            let suyos: Vec<&str> = todo.iter().filter(|c| c.donde == *donde).map(|c| c.corto.as_str()).collect();
            format!("{} {donde}", seguidos(&suyos))
        })
        .collect();
    let entero: Vec<String> = todo.iter().map(|c| format!("· {} {}", c.entero, c.donde)).collect();
    (!todo.is_empty()).then(|| (t!("Permitir siempre {}", grupos.join(t!(" y "))), entero.join("\n")))
}

/// «a», «a y b», «a, b y 3 cosas más».
fn seguidos(cosas: &[&str]) -> String {
    match cosas {
        [] => String::new(),
        [una] => una.to_string(),
        [una, otra] => t!("{una} y {otra}"),
        [una, otra, ..] => t!("{una}, {otra} y {} más", cosas.len() - 2),
    }
}

fn una(sugerencia: &Value) -> Option<Vec<Concede>> {
    let donde = match texto(sugerencia, "destination") {
        "session" => t!("en este hilo"),
        "localSettings" => t!("en esta carpeta"),
        "projectSettings" => t!("en esta carpeta, también para quien la comparta"),
        "userSettings" => t!("en todas tus carpetas"),
        _ => return None,
    };
    let lista = |clave: &str| sugerencia[clave].as_array().filter(|lista| !lista.is_empty());
    let pares: Vec<(String, String)> = match texto(sugerencia, "type") {
        "setMode" => match texto(sugerencia, "mode") {
            "acceptEdits" => vec![(
                t!("cambiar y borrar archivos").into(),
                t!("crear, cambiar y borrar archivos sin preguntar").into(),
            )],
            "bypassPermissions" => vec![("todo".into(), t!("todo, también borrar y ejecutar cualquier orden").into())],
            _ => return None,
        },
        "addRules" if texto(sugerencia, "behavior") == "allow" => {
            lista("rules")?.iter().map(regla).collect::<Option<_>>()?
        }
        "addDirectories" => lista("directories")?
            .iter()
            .map(|carpeta| {
                let carpeta = a_la_vista(carpeta.as_str()?);
                Some((t!("entrar en «{}»", nombre_de_archivo(&carpeta)), t!("entrar en «{carpeta}»")))
            })
            .collect::<Option<_>>()?,
        _ => return None,
    };
    Some(pares.into_iter().map(|(corto, entero)| Concede { corto, entero, donde }).collect())
}

/// Una regla escrita entera, como en sus ajustes: `Bash(npm test:*)`. Si no se entiende, tal cual.
pub fn en_llano(escrita: &str) -> String {
    let (herramienta, contenido) = match escrita.split_once('(').and_then(|(h, resto)| Some((h, resto.strip_suffix(')')?))) {
        // `Bash(*)` es lo mismo que `Bash`.
        Some((herramienta, "*")) => (herramienta, ""),
        Some(partes) => partes,
        None => (escrita, ""),
    };
    let entendida = regla(&serde_json::json!({"toolName": herramienta, "ruleContent": contenido}));
    let Some((_, entera)) = entendida else { return escrita.to_string() };
    // «cambiar «/web/**»» es todo lo de esa carpeta.
    match contenido.strip_suffix("/**").map(|carpeta| carpeta.trim_start_matches("./")) {
        Some(carpeta) if !carpeta.is_empty() => {
            let suya = carpeta.strip_prefix('/').filter(|resto| !resto.starts_with('/')).unwrap_or(carpeta);
            entera.replace(&format!("«{contenido}»"), &t!("lo que hay en «{suya}»"))
        }
        _ => entera,
    }
}

/// Una regla de las suyas, como `Bash(npm test:*)` o `WebFetch(domain:example.com)`.
fn regla(regla: &Value) -> Option<(String, String)> {
    let herramienta = Some(texto(regla, "toolName")).filter(|h| !h.is_empty())?;
    let contenido = a_la_vista(texto(regla, "ruleContent"));
    let (verbo, sin_nada) = match herramienta {
        "Bash" | "PowerShell" | "Monitor" => ("", t!("cualquier orden")),
        "Read" => ("leer ", t!("leer cualquier archivo")),
        "Edit" | "MultiEdit" | "NotebookEdit" => ("cambiar ", t!("cambiar cualquier archivo")),
        "Write" => ("escribir ", t!("escribir cualquier archivo")),
        "WebFetch" => ("abrir ", t!("abrir cualquier página")),
        "WebSearch" => (t!("buscar en internet "), t!("buscar en internet")),
        "Skill" => (t!("usar la habilidad "), t!("usar cualquier habilidad")),
        "Task" | "Agent" => (t!("encargar trabajo a "), t!("encargar trabajo a cualquier ayudante")),
        _ => {
            let todo_lo_de = herramienta
                .strip_prefix("mcp__")
                .and_then(|h| h.strip_suffix("__*").or(Some(h).filter(|h| !h.contains("__"))));
            let que = match todo_lo_de {
                Some(sitio) => t!("usar todo lo de {}", sitio.replace('_', " ")),
                None => t!("usar {}", nombre_de_herramienta(herramienta)),
            };
            let que = if contenido.is_empty() { que } else { format!("{que} ({contenido})") };
            return Some((recorta(&que, 60), que));
        }
    };
    if contenido.is_empty() {
        return Some((sin_nada.into(), sin_nada.into()));
    }
    let frase = |tope: usize| {
        if let Some(sitio) = contenido.strip_prefix("domain:") {
            return format!("{verbo}{}", recorta(sitio, tope));
        }
        match contenido.strip_suffix(":*").or(contenido.strip_suffix(" *")) {
            Some(principio) if verbo.is_empty() => t!("lo que empiece por «{}»", en_una(principio, tope)),
            _ => format!("{verbo}«{}»", en_una(&contenido, tope)),
        }
    };
    Some((frase(32), frase(usize::MAX)))
}

/// La primera línea, recortada; si había más, se nota.
fn en_una(texto: &str, tope: usize) -> String {
    if tope == usize::MAX {
        return texto.to_string();
    }
    let primera = texto.lines().next().unwrap_or_default();
    let corta = recorta(primera, tope);
    if corta == primera && primera.len() < texto.len() { format!("{corta}…") } else { corta }
}

/// Lo que hay que saber antes de decir que sí.
pub fn avisos(pedido: &Value) -> Vec<String> {
    const DELICADO: &str = "Es un archivo delicado: con él se cambia cómo trabajan tus programas.";
    const FUERA: &str = "Está fuera de la carpeta de este proyecto.";
    let mut avisos: Vec<String> = vec![];
    if let Some(sitio) = pedido["link_outside"]["landing"].as_str() {
        avisos.push(t!("Es un enlace a otro sitio: en realidad toca {sitio}"));
    }
    match (texto(pedido, "protected_file"), texto(pedido, "decision_reason_type")) {
        ("claude_config", _) => avisos.push(t!("Es un archivo delicado: con él se cambia cómo trabaja Claude Code.").into()),
        ("", "safetyCheck") => avisos.push(di(DELICADO).into()),
        ("", "workingDir") => avisos.push(di(FUERA).into()),
        ("", _) => {}
        _ => avisos.push(di(DELICADO).into()),
    }
    if pedido["no_sandbox"] == true {
        avisos.push(t!("Va sin la caja de protección.").into());
    }
    for clave in ["decision_reason", "tool_warning", "command_reason"] {
        let dicho = texto(pedido, clave).trim();
        let aviso = match dicho {
            "A nested command in this command can't be checked before it runs" => {
                t!("Lleva otra orden dentro que no se puede mirar antes.").to_string()
            }
            "Path is outside allowed working directories" => di(FUERA).into(),
            // Estas solo dicen que hay que preguntar, y ya se está preguntando.
            "" | "This command requires approval" => continue,
            _ if dicho.starts_with("Claude requested permissions to ") => continue,
            _ => t!("Claude Code avisa: {dicho}"),
        };
        if !avisos.contains(&aviso) {
            avisos.push(aviso);
        }
    }
    if avisos.is_empty() && texto(pedido, "tool_name") == "Bash" && solo_es_por_las_letras(texto(&pedido["input"], "command")) {
        avisos.push(t!("Lleva acentos o «ñ», y con esas letras Claude Code pregunta aunque la orden solo lea.").into());
    }
    avisos.iter().map(|aviso| a_la_vista(aviso)).collect()
}

/// Una orden suelta de las de mirar, con letras que no son inglesas: desde la 2.1.347 pregunta por ellas, y sin decirlo
/// parece que pasa algo. Con cualquier cosa más en la orden, se calla: no es quién para decir que solo lee.
fn solo_es_por_las_letras(orden: &str) -> bool {
    const MIRAN: [&str; 13] = ["ls", "cat", "head", "tail", "wc", "grep", "rg", "stat", "file", "pwd", "git status", "git log", "git diff"];
    let mira = MIRAN.iter().any(|una| orden.strip_prefix(una).is_some_and(|resto| resto.starts_with(' ')));
    let mut raras = orden.chars().filter(|letra| !letra.is_ascii()).peekable();
    mira && raras.peek().is_some()
        && raras.all(char::is_alphabetic)
        && !orden.contains([';', '|', '&', '<', '>', '$', '`', '\n', '(', ')', '{', '}', '\\'])
        && !orden.contains("--output") && !orden.contains("--ext-diff") && !orden.contains("--pre")
}

/// De las que Claude Code tampoco da por buenas con un Intro.
pub fn es_delicado(pedido: &Value) -> bool {
    pedido["default_to_no"] == true
        || !texto(pedido, "protected_file").is_empty()
        || texto(pedido, "decision_reason_type") == "safetyCheck"
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn dice_cuando_solo_pregunta_por_los_acentos() {
        let dice = |orden: &str| avisos(&json!({"tool_name": "Bash", "input": {"command": orden}}));
        assert_eq!(dice("ls Música/año").len(), 1);
        assert!(dice("git log --author=Begoña")[0].contains("acentos"));
        // Ni cuando no es por eso, ni cuando la orden puede hacer algo más.
        for no in ["ls Musica", "rm año", "ls año; rm -rf .", "cat año > b", "lsof año", "grep ñ $(rm a)", "ls “a”", "git diff --output=año"] {
            assert!(dice(no).is_empty(), "{no}");
        }
        let fuera = avisos(&json!({"tool_name": "Bash", "input": {"command": "ls año"}, "decision_reason_type": "workingDir"}));
        assert_eq!(fuera, ["Está fuera de la carpeta de este proyecto."]);
    }

    fn boton(sugerencias: Value) -> Option<String> {
        siempre(&sugerencias).map(|(nombre, _)| nombre)
    }

    fn reglas(donde: &str, reglas: &[(&str, &str)]) -> Value {
        let reglas: Vec<Value> = reglas
            .iter()
            .map(|(h, c)| if c.is_empty() { json!({"toolName":h}) } else { json!({"toolName":h,"ruleContent":c}) })
            .collect();
        json!([{"type":"addRules","rules":reglas,"behavior":"allow","destination":donde}])
    }

    #[test]
    fn el_boton_de_siempre_dice_lo_que_da() {
        // Las sugerencias que manda la 2.1.358 al escribir encima de un archivo, y al escribir fuera.
        let editar = json!({"type":"setMode","mode":"acceptEdits","destination":"session"});
        assert_eq!(boton(json!([editar])).unwrap(), "Permitir siempre cambiar y borrar archivos en este hilo");
        let fuera = json!([editar, {"type":"addDirectories","directories":["C:\\Users\\x\\Temp"],"destination":"session"}]);
        let (nombre, entero) = siempre(&fuera).unwrap();
        assert_eq!(nombre, "Permitir siempre cambiar y borrar archivos y entrar en «Temp» en este hilo");
        assert!(entero.contains("entrar en «C:\\Users\\x\\Temp» en este hilo"), "{entero}");

        let una = |h, c| boton(reglas("localSettings", &[(h, c)])).unwrap();
        assert_eq!(una("Bash", "npm test:*"), "Permitir siempre lo que empiece por «npm test» en esta carpeta");
        assert_eq!(una("Bash", "npm run build"), "Permitir siempre «npm run build» en esta carpeta");
        assert_eq!(una("Bash", ""), "Permitir siempre cualquier orden en esta carpeta");
        assert_eq!(una("WebFetch", "domain:example.com"), "Permitir siempre abrir example.com en esta carpeta");
        assert_eq!(una("mcp__supabase__run_sql", ""), "Permitir siempre usar run sql de supabase en esta carpeta");
        assert_eq!(una("mcp__supabase", ""), "Permitir siempre usar todo lo de supabase en esta carpeta");
        assert_eq!(una("Read", "src/**"), "Permitir siempre leer «src/**» en esta carpeta");
    }

    #[test]
    fn dice_hasta_donde_llega() {
        let una = |donde| boton(reglas(donde, &[("Bash", "ls")])).unwrap();
        assert_eq!(una("projectSettings"), "Permitir siempre «ls» en esta carpeta, también para quien la comparta");
        assert_eq!(una("userSettings"), "Permitir siempre «ls» en todas tus carpetas");
        let dos = json!([
            {"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"ls"}],"behavior":"allow","destination":"localSettings"},
            {"type":"setMode","mode":"acceptEdits","destination":"session"},
        ]);
        assert_eq!(boton(dos).unwrap(), "Permitir siempre «ls» en esta carpeta y cambiar y borrar archivos en este hilo");
    }

    #[test]
    fn lo_largo_se_recorta_y_entero_va_aparte() {
        let larga = "curl -s https://example.com/hola.txt -o hola.txt";
        let (nombre, entero) = siempre(&reglas("localSettings", &[("Bash", larga)])).unwrap();
        assert_eq!(nombre, "Permitir siempre «curl -s https://example.com/hola…» en esta carpeta");
        assert_eq!(entero, format!("· «{larga}» en esta carpeta"));
        assert_eq!(boton(reglas("session", &[("Bash", "python -\nborra()")])).unwrap(), "Permitir siempre «python -…» en este hilo");
        let cuatro = reglas("session", &[("Bash", "a"), ("Bash", "b"), ("Bash", "c"), ("Bash", "d")]);
        assert_eq!(boton(cuatro).unwrap(), "Permitir siempre «a», «b» y 2 más en este hilo");
    }

    #[test]
    fn lo_que_no_se_entiende_no_se_ofrece() {
        let editar = json!({"type":"setMode","mode":"acceptEdits","destination":"session"});
        for no in [
            json!([]),
            Value::Null,
            json!([{"type":"setMode","mode":"dontAsk","destination":"session"}]),
            json!([{"type":"addRules","rules":[{"toolName":"Bash"}],"behavior":"deny","destination":"session"}]),
            json!([{"type":"addRules","rules":[],"behavior":"allow","destination":"session"}]),
            json!([{"type":"addRules","rules":[{"toolName":"Bash"}],"behavior":"allow","destination":"otro"}]),
            // Una que se entiende y otra que no: tampoco, porque se darían las dos.
            json!([editar, {"type":"algoNuevo","destination":"session"}]),
        ] {
            assert_eq!(boton(no.clone()), None, "{no}");
        }
    }

    #[test]
    fn avisa_de_lo_que_importa_y_calla_lo_que_no() {
        let dice = |pedido: Value| avisos(&pedido).join(" | ");
        // Tal como los manda la 2.1.358.
        assert_eq!(dice(json!({"decision_reason":"This command requires approval","decision_reason_type":"other"})), "");
        assert_eq!(
            dice(json!({"decision_reason":"Path is outside allowed working directories","decision_reason_type":"workingDir"})),
            "Está fuera de la carpeta de este proyecto."
        );
        assert_eq!(
            dice(json!({"decision_reason":"A nested command in this command can't be checked before it runs","decision_reason_type":"other"})),
            "Lleva otra orden dentro que no se puede mirar antes."
        );
        let delicado = json!({"decision_reason":"Claude requested permissions to write to C:\\x\\.claude\\settings.json, but you haven't granted it yet.","decision_reason_type":"safetyCheck"});
        assert_eq!(dice(delicado.clone()), "Es un archivo delicado: con él se cambia cómo trabajan tus programas.");
        assert!(es_delicado(&delicado));
        assert!(!es_delicado(&json!({"decision_reason_type":"other"})));

        assert_eq!(
            dice(json!({"link_outside":{"path":"a","landing":"C:\\Windows"},"tool_warning":"Ojo\u{202e}"})),
            "Es un enlace a otro sitio: en realidad toca C:\\Windows | Claude Code avisa: Ojo⟨U+202E⟩"
        );
    }

    #[test]
    fn una_regla_ya_guardada_se_dice_en_llano() {
        let dichas = ["Bash(npm test:*)", "Bash(*)", "Edit(/web/**)", "Read(//c/fotos/**)", "Read(./.env)", "Una(cosa rara)"].map(en_llano);
        assert_eq!(dichas, [
            "lo que empiece por «npm test»",
            "cualquier orden",
            "cambiar lo que hay en «web»",
            "leer lo que hay en «//c/fotos»",
            "leer «./.env»",
            "usar Una (cosa rara)",
        ]);
    }
}
