// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se le pone y se le quita al programa de una IA según con qué se paga.
//!
//! Lo normal es la suscripción, y para eso hay que quitar: con una clave en el entorno, Claude Code deja el plan y
//! cobra por uso sin decirlo. Una clave se le da solo al programa que la usa, y no va en sus argumentos: esos los ve
//! cualquiera en el Administrador de tareas.

use std::process::Command;

use serde_json::{Map, Value, json};

use super::Puesto;
use super::clave::Clave;
use super::conocidos::Suya;
use super::lista::Suyo;

/// Con una de estas, Claude Code cobra por uso.
const LAS_DE_CLAUDE: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];
/// Lo que lo lleva a otro sitio o le cambia los modelos. Suelto no cobra a nadie.
const A_OTRO_SITIO: [&str; 8] = [
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_CUSTOM_HEADERS",
    "ANTHROPIC_MODEL",
    "ANTHROPIC_SMALL_FAST_MODEL",
    "ANTHROPIC_DEFAULT_OPUS_MODEL",
    "ANTHROPIC_DEFAULT_SONNET_MODEL",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL",
    "ANTHROPIC_DEFAULT_FABLE_MODEL",
];
/// Donde Codex busca la clave. Se la inventa Lup, para no pisar ninguna de la persona.
const LA_DE_CODEX: &str = "LUP_CLAVE";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entorno {
    /// Al imprimirlo, tapadas.
    pub claves: Vec<(String, Clave)>,
    pub pon: Vec<(String, String)>,
    pub quita: Vec<&'static str>,
}

impl Entorno {
    pub fn viste(&self, orden: &mut Command) {
        for una in &self.quita {
            orden.env_remove(una);
        }
        orden.envs(self.pon.iter().map(|(nombre, valor)| (nombre, valor)));
        orden.envs(self.claves.iter().map(|(nombre, clave)| (nombre, clave.entera())));
    }
}

/// Si en las variables de Windows de la persona hay algo con ese nombre.
pub fn en_windows(variable: &str) -> bool {
    std::env::var_os(variable).is_some_and(|valor| !valor.is_empty())
}

/// La que Claude Code usaría por su cuenta, si la persona tiene alguna en Windows.
pub fn la_de_windows(hay: impl Fn(&str) -> bool) -> Option<&'static str> {
    // Si están las dos, gana la segunda.
    LAS_DE_CLAUDE.into_iter().rev().find(|una| hay(una))
}

/// Claude Code con el plan de la persona, aunque en Windows haya una clave puesta.
pub fn claude_de_siempre(hay: impl Fn(&str) -> bool) -> Entorno {
    if la_de_windows(&hay).is_none() {
        return Entorno::default();
    }
    // Si esa clave era para otro sitio, sin ella no hay que ir allí: se le mandaría la cuenta de Claude.
    let sobra = if hay(A_OTRO_SITIO[0]) { &A_OTRO_SITIO[..] } else { &[] };
    Entorno { quita: LAS_DE_CLAUDE.iter().chain(sobra).copied().collect(), ..Entorno::default() }
}

/// Claude Code con la clave de un proveedor. `modelo` es con el que se abre.
pub fn claude_con(suya: &Suya, clave: Option<Clave>, modelo: Option<&str>) -> Entorno {
    let mut este = Entorno { quita: LAS_DE_CLAUDE.into_iter().chain(A_OTRO_SITIO).collect(), ..Entorno::default() };
    // Que no gane la que haya en sus ajustes, y que lo que ejecute no pueda leer esta.
    este.pon.push(("CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST".into(), "1".into()));
    if suya.direccion.is_empty() {
        este.claves.extend(clave.map(|clave| (LAS_DE_CLAUDE[0].into(), clave)));
        return este;
    }
    este.pon.push(("ANTHROPIC_BASE_URL".into(), suya.direccion.into()));
    // Delante de sus instrucciones Claude Code pone una marca que cambia de una conversación a otra y, en las versiones de
    // antes, con cada mensaje. Anthropic la quita al recibirla; para los demás es texto, y lo que va detrás deja de ser
    // igual que la vez anterior: lo cobrarían entero siempre.
    este.pon.push(("CLAUDE_CODE_ATTRIBUTION_HEADER".into(), "0".into()));
    // Vacía a propósito: es lo que piden ellos para que no use la de Anthropic.
    este.pon.push((LAS_DE_CLAUDE[0].into(), String::new()));
    // Uno en este ordenador no mira la clave, pero Claude Code no llama a nadie sin una.
    let clave = clave.or_else(|| Clave::nueva("ninguna"));
    este.claves.extend(clave.map(|clave| (LAS_DE_CLAUDE[1].into(), clave)));
    let modelo = modelo.unwrap_or(suya.modelo);
    let rapido = if suya.rapido.is_empty() { modelo } else { suya.rapido };
    if !modelo.is_empty() {
        // Sus agentes y lo pequeño que hace por detrás piden «sonnet» o «haiku», y allí no hay nada que se llame así.
        for cual in ["OPUS", "SONNET", "FABLE", "HAIKU"] {
            let va = if cual == "HAIKU" { rapido } else { modelo };
            este.pon.push((format!("ANTHROPIC_DEFAULT_{cual}_MODEL"), va.into()));
        }
    }
    este
}

/// Codex con la clave de un proveedor: el entorno, y lo que va delante de sus argumentos.
pub fn codex_con(id: &str, suya: &Suya, clave: Option<Clave>) -> (Entorno, Vec<String>) {
    let mut ajustes = vec![
        "model_provider='lup'".to_string(),
        format!("model_providers.lup.name='{id}'"),
        format!("model_providers.lup.base_url='{}'", suya.direccion),
        "model_providers.lup.wire_api='responses'".into(),
        // Que las órdenes que ejecute no vean ninguna clave.
        "shell_environment_policy.ignore_default_excludes=false".into(),
    ];
    if clave.is_some() {
        ajustes.push(format!("model_providers.lup.env_key='{LA_DE_CODEX}'"));
    }
    let claves = clave.map(|clave| (LA_DE_CODEX.into(), clave)).into_iter().collect();
    (Entorno { claves, ..Entorno::default() }, ajustes.into_iter().flat_map(|uno| ["-c".into(), uno]).collect())
}

/// Donde OpenCode encuentra la clave de los que no conoce.
fn variable_de_uno_a_mano(id: &str) -> String {
    let letra = |letra: char| if letra.is_ascii_alphanumeric() { letra.to_ascii_uppercase() } else { '_' };
    format!("LUP_CLAVE_{}", id.chars().map(letra).collect::<String>())
}

/// OpenCode con el proveedor del modelo que lleva, si es de los puestos en Lup: las claves de los demás no le llegan. A los
/// de su catálogo los conecta con encontrar su variable; los otros hay que contárselos. `ya_tiene` es lo que la persona le
/// diga por la misma puerta, para no pisárselo. De fábrica toca lo que quiera fuera del proyecto: con `pregunta_fuera`,
/// pide permiso.
pub fn opencode_con(suyo: Option<(&Puesto, Option<Clave>)>, ya_tiene: Option<String>, pregunta_fuera: bool) -> Entorno {
    let mut este = Entorno::default();
    let mut suyos = Map::new();
    if let Some((puesto, clave)) = suyo {
        let proveedor = &puesto.proveedor;
        if let (Some(variable), false) = (proveedor.variable(), proveedor.es_a_mano()) {
            este.claves.extend(clave.map(|clave| (variable.into(), clave)));
        } else if let Some(direccion) = proveedor.direccion() {
            let escritos = proveedor.modelos.iter().map(|id| (id.clone(), id.clone()));
            let traidos = puesto.modelos.iter().map(|uno: &Suyo| (uno.id.clone(), uno.nombre.clone()));
            let modelos: Map<String, Value> = traidos.chain(escritos).map(|(id, nombre)| (id, json!({"name": nombre}))).collect();
            let mut uno = json!({
                "npm": "@ai-sdk/openai-compatible",
                "name": proveedor.nombre,
                "options": {"baseURL": direccion.entera()},
                "models": modelos,
            });
            if let Some(clave) = clave {
                let variable = variable_de_uno_a_mano(&proveedor.id);
                uno["env"] = json!([variable]);
                este.claves.push((variable, clave));
            }
            suyos.insert(proveedor.id.clone(), uno);
        }
    }
    if (pregunta_fuera || !suyos.is_empty())
        && let Some(entero) = junta(ya_tiene, suyos, pregunta_fuera)
    {
        este.pon.push(("OPENCODE_CONFIG_CONTENT".into(), entero));
    }
    este
}

/// `None` si lo que ya había no se entiende: mejor quedarse sin los de Lup que tirar lo de la persona.
fn junta(ya_tiene: Option<String>, suyos: Map<String, Value>, pregunta_fuera: bool) -> Option<String> {
    let mut entero: Value = match ya_tiene.filter(|dice| !dice.trim().is_empty()) {
        Some(dice) => serde_json::from_str(&dice).ok()?,
        None => json!({}),
    };
    let raiz = entero.as_object_mut()?;
    if !suyos.is_empty() {
        raiz.entry("provider").or_insert_with(|| json!({})).as_object_mut()?.extend(suyos);
    }
    if pregunta_fuera {
        // Así lo entienden la versión de ahora y la de antes. Si la persona ya lo escribe de la manera nueva, en la suya.
        match raiz.get_mut("permissions") {
            Some(reglas) => reglas.as_array_mut()?.push(json!({"action": "external_directory", "resource": "*", "effect": "ask"})),
            None => {
                let reglas = raiz.entry("permission").or_insert_with(|| json!({}));
                reglas.as_object_mut()?.insert("external_directory".into(), json!("ask"));
            }
        }
    }
    Some(entero.to_string())
}

#[cfg(test)]
mod pruebas {
    use std::sync::Arc;

    use super::*;
    use crate::claves::conocidos::conocido;
    use crate::claves::direccion::Direccion;
    use crate::claves::proveedor::Proveedor;

    fn clave() -> Option<Clave> {
        Clave::nueva("inventada-0000")
    }

    fn pone<'a>(este: &'a Entorno, cual: &str) -> Option<&'a str> {
        let claves = este.claves.iter().map(|(nombre, clave)| (nombre, clave.entera()));
        este.pon.iter().map(|(nombre, valor)| (nombre, valor.as_str())).chain(claves).find(|(nombre, _)| *nombre == cual).map(|(_, v)| v)
    }

    #[test]
    fn con_la_suscripcion_no_se_cuela_una_clave_de_windows() {
        assert_eq!(claude_de_siempre(|_| false), Entorno::default());
        let quita = claude_de_siempre(|una| una == "ANTHROPIC_API_KEY").quita;
        assert_eq!(quita, ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"]);
        // Con la dirección de otro también puesta, sin quitarla se le mandaría la cuenta de Claude.
        let quita = claude_de_siempre(|una| matches!(una, "ANTHROPIC_AUTH_TOKEN" | "ANTHROPIC_BASE_URL")).quita;
        assert!(quita.contains(&"ANTHROPIC_BASE_URL") && quita.contains(&"ANTHROPIC_MODEL"));
        // Una dirección sola es cosa suya.
        assert_eq!(claude_de_siempre(|una| una == "ANTHROPIC_BASE_URL"), Entorno::default());
        assert_eq!(la_de_windows(|_| true), Some("ANTHROPIC_AUTH_TOKEN"));
    }

    #[test]
    fn claude_con_la_clave_de_otro_va_a_su_sitio_y_con_sus_modelos() {
        let suya = conocido("deepseek").unwrap().claude.unwrap();
        let este = claude_con(&suya, clave(), None);
        assert_eq!(pone(&este, "ANTHROPIC_BASE_URL"), Some("https://api.deepseek.com/anthropic"));
        assert_eq!((pone(&este, "ANTHROPIC_AUTH_TOKEN"), pone(&este, "ANTHROPIC_API_KEY")), (Some("inventada-0000"), Some("")));
        assert_eq!(pone(&este, "ANTHROPIC_DEFAULT_SONNET_MODEL"), Some("deepseek-flash[1m]"));
        assert_eq!(pone(&este, "ANTHROPIC_DEFAULT_HAIKU_MODEL"), Some("deepseek-flash"));
        assert_eq!(pone(&claude_con(&suya, clave(), Some("deepseek-pro")), "ANTHROPIC_DEFAULT_OPUS_MODEL"), Some("deepseek-pro"));
        // Lo que tuviera la persona para otro sitio no va a este.
        assert!(este.quita.contains(&"ANTHROPIC_CUSTOM_HEADERS"));
        // Sin esto, una clave en los ajustes de Claude ganaría a esta.
        assert_eq!(pone(&este, "CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST"), Some("1"));
    }

    #[test]
    fn claude_con_la_de_anthropic_se_queda_donde_estaba() {
        let este = claude_con(&conocido("anthropic").unwrap().claude.unwrap(), clave(), Some("opus"));
        assert_eq!(pone(&este, "ANTHROPIC_API_KEY"), Some("inventada-0000"));
        assert_eq!((pone(&este, "ANTHROPIC_BASE_URL"), pone(&este, "ANTHROPIC_AUTH_TOKEN")), (None, None));
        assert!(este.quita.contains(&"ANTHROPIC_BASE_URL"));
        // Allí la marca no estorba, y es la suya.
        assert_eq!(pone(&este, "CLAUDE_CODE_ATTRIBUTION_HEADER"), None);
    }

    #[test]
    fn con_otra_direccion_lo_primero_que_se_manda_es_siempre_igual() {
        for id in ["deepseek", "openrouter", "ollama"] {
            let suya = conocido(id).unwrap().claude.unwrap();
            let (una, otra) = (claude_con(&suya, clave(), Some("pan")), claude_con(&suya, clave(), Some("pan")));
            assert_eq!(pone(&una, "CLAUDE_CODE_ATTRIBUTION_HEADER"), Some("0"), "{id}");
            // Ni la hora ni un número al azar: abrirlo dos veces es ponerle lo mismo.
            assert_eq!(una, otra, "{id}");
        }
    }

    #[test]
    fn la_clave_no_va_en_los_argumentos_de_codex() {
        let suya = conocido("openrouter").unwrap().codex.unwrap();
        let (este, delante) = codex_con("openrouter", &suya, clave());
        assert_eq!(pone(&este, "LUP_CLAVE"), Some("inventada-0000"));
        let dicho = delante.join(" ");
        assert!(dicho.contains("model_providers.lup.base_url='https://openrouter.ai/api/v1'"), "{dicho}");
        assert!(dicho.contains("env_key='LUP_CLAVE'") && !dicho.contains("inventada"), "{dicho}");
        // A lo de casa no hace falta decirle dónde está.
        assert!(!codex_con("ollama", &suya, None).1.join(" ").contains("env_key"));
    }

    #[test]
    fn a_opencode_le_llega_el_suyo_y_si_es_de_a_mano_explicado() {
        let a_mano = Proveedor::a_mano("Mi casa", &Direccion::de("http://127.0.0.1:9000/v1").unwrap(), vec!["pan".into()]);
        let ollama = Puesto { proveedor: conocido("ollama").unwrap().into(), tapada: None, modelos: Arc::new(vec![Suyo::llamado("gemma")]) };
        let dice = opencode_con(Some((&ollama, None)), None, false);
        let dice: Value = serde_json::from_str(pone(&dice, "OPENCODE_CONFIG_CONTENT").unwrap()).unwrap();
        // Lo de casa no lleva variable, y su catálogo no lo conoce.
        assert_eq!(dice["provider"]["ollama"]["options"]["baseURL"], "http://127.0.0.1:11434/v1");
        assert_eq!(dice["provider"]["ollama"]["models"], json!({"gemma": {"name": "gemma"}}));

        let puesto = |proveedor| Puesto { proveedor, tapada: None, modelos: Arc::new(vec![Suyo::llamado("hogaza")]) };
        let (uno, otro) = (puesto(conocido("groq").unwrap().into()), puesto(a_mano));
        let ya_tenia = Some(r#"{"model":"groq/x","provider":{"suyo":{}}}"#.to_string());
        let este = opencode_con(Some((&otro, clave())), ya_tenia, false);
        assert_eq!(pone(&este, "LUP_CLAVE_MIO_MI_CASA"), Some("inventada-0000"));
        let dice = pone(&este, "OPENCODE_CONFIG_CONTENT").unwrap();
        assert!(!dice.contains("inventada"), "la clave no va ahí escrita: {dice}");
        let dice: Value = serde_json::from_str(dice).unwrap();
        assert_eq!((&dice["model"], &dice["provider"]["suyo"]), (&json!("groq/x"), &json!({})), "lo que ya tenía sigue");
        let suyo = &dice["provider"]["mio-mi-casa"];
        assert_eq!(suyo["options"]["baseURL"], "http://127.0.0.1:9000/v1");
        assert_eq!(suyo["models"], json!({"hogaza": {"name": "hogaza"}, "pan": {"name": "pan"}}));
        assert_eq!(suyo["env"], json!(["LUP_CLAVE_MIO_MI_CASA"]));
        // Si lo que tenía no se entiende, no se toca.
        assert!(opencode_con(Some((&otro, None)), Some("{no".into()), true).pon.is_empty());
        let este = opencode_con(Some((&uno, clave())), None, false);
        assert_eq!((pone(&este, "GROQ_API_KEY"), este.pon.len()), (Some("inventada-0000"), 0));
    }

    #[test]
    fn opencode_pregunta_antes_de_salir_del_proyecto() {
        let dice = |ya_tiene: Option<&str>| {
            let este = opencode_con(None, ya_tiene.map(String::from), true);
            serde_json::from_str::<Value>(pone(&este, "OPENCODE_CONFIG_CONTENT").unwrap()).unwrap()
        };
        assert_eq!(dice(None), json!({"permission": {"external_directory": "ask"}}));
        assert_eq!(
            dice(Some(r#"{"model":"groq/x","permission":{"bash":"deny"}}"#)),
            json!({"model": "groq/x", "permission": {"bash": "deny", "external_directory": "ask"}})
        );
        let suya = json!({"action": "shell", "resource": "rm *", "effect": "deny"});
        let este = dice(Some(&json!({"permissions": [suya]}).to_string()));
        assert_eq!(este["permissions"], json!([suya, {"action": "external_directory", "resource": "*", "effect": "ask"}]));
        assert!(este.get("permission").is_none());
    }

    #[test]
    fn al_imprimirlo_no_se_lee_ninguna_clave() {
        let este = claude_con(&conocido("groq").and(conocido("zai")).unwrap().claude.unwrap(), clave(), None);
        assert!(!format!("{este:?}").contains("inventada"), "{este:?}");
    }

    #[test]
    fn viste_a_un_programa_de_verdad() {
        let este = Entorno {
            claves: vec![("LUP_UNA".into(), clave().unwrap())],
            pon: vec![("LUP_OTRA".into(), "si".into())],
            quita: vec!["PATHEXT"],
        };
        let mut orden = crate::motor::orden_sin_ventana("cmd".as_ref());
        este.viste(orden.args(["/c", "echo %LUP_UNA% %LUP_OTRA% %PATHEXT%"]));
        let dicho = String::from_utf8_lossy(&orden.output().unwrap().stdout).trim().to_string();
        assert!(dicho.starts_with("inventada-0000 si"), "{dicho}");
        assert_eq!(std::env::var_os("LUP_UNA"), None, "lo de Lup no cambia, y sus terminales tampoco la ven");
    }
}
