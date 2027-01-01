// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una pregunta suelta a un modelo de un proveedor, sin nada más: ni herramientas, ni conversación guardada. Es lo que
//! usa el lobo cuando no va con Claude. Tarda: nunca en el hilo de la ventana.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::almacen;
use super::clave::Clave;
use super::lista::Suyo;
use super::proveedor::Proveedor;
use super::red::{Peticion, pide};
use crate::motor::texto;

const PACIENCIA: Duration = Duration::from_secs(60);
const TOPE: usize = 4 << 20;
/// Lo más que se le deja escribir. A los que piensan antes de contestar, lo pensado también les cuenta.
const FICHAS: u32 = 4_000;

/// A qué modelo de qué proveedor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Elegido {
    pub proveedor: Proveedor,
    pub modelo: Suyo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Contestado {
    pub dicho: String,
    /// Entre leer y escribir.
    pub fichas: u64,
    /// En dólares, si lo dice él o se sabe su precio.
    pub cuesta: Option<f64>,
}

/// Le pregunta con la clave que haya guardada.
pub fn pregunta(a: &Elegido, encargo: &str, dice: &str) -> Result<Contestado, String> {
    let clave = almacen::lee(&a.proveedor.id);
    if clave.is_none() && a.proveedor.necesita_clave() {
        return Err(format!("Falta la clave de {}. Se pone en «Claves y proveedores».", a.proveedor.nombre));
    }
    con_esa_clave(a, clave.as_ref(), encargo, dice)
}

fn con_esa_clave(a: &Elegido, clave: Option<&Clave>, encargo: &str, dice: &str) -> Result<Contestado, String> {
    let nombre = &a.proveedor.nombre;
    let peticion = peticion(a, clave, encargo, dice).ok_or_else(|| format!("Lup no sabe hablar con {nombre}."))?;
    let quien = peticion.a.servidor.clone();
    let trae = pide(&peticion).map_err(|fallo| fallo.dicho(&quien))?;
    let dice = trae.json();
    if trae.estado != 200 {
        let porque = que_ha_pasado(trae.estado, &dice, a);
        // Algunos repiten en el error lo que se les ha mandado.
        return Err(clave.map_or(porque.clone(), |clave| porque.replace(clave.entera(), "[tu clave]")));
    }
    entiende(&dice, a.modelo.precio)
        .filter(|contestado| !contestado.dicho.is_empty())
        .ok_or_else(|| format!("{} no ha contestado nada. Prueba con otro modelo.", a.modelo.nombre))
}

fn peticion(a: &Elegido, clave: Option<&Clave>, encargo: &str, dice: &str) -> Option<Peticion> {
    let direccion = a.proveedor.direccion()?;
    let modelo = &a.modelo.id;
    if a.proveedor.id == "anthropic" {
        let cuerpo = json!({"model": modelo, "max_tokens": FICHAS, "system": encargo, "messages": [{"role": "user", "content": dice}]});
        let suya = clave.map(|clave| ("x-api-key", clave.entera().to_string()));
        let cabeceras = suya.into_iter().chain([("anthropic-version", "2023-06-01".to_string())]).collect();
        return Some(Peticion { a: direccion.con("/messages"), cabeceras, cuerpo: Some(cuerpo.to_string()), paciencia: PACIENCIA, tope: TOPE });
    }
    let mut cuerpo = json!({"model": modelo, "messages": [{"role": "system", "content": encargo}, {"role": "user", "content": dice}]});
    match a.proveedor.id.as_str() {
        // Los nuevos de OpenAI ya no admiten el nombre de siempre.
        "openai" => cuerpo["max_completion_tokens"] = json!(FICHAS),
        _ => cuerpo["max_tokens"] = json!(FICHAS),
    }
    // Se ha elegido porque no guarda nada: que lo sirva solo quien lo cumpla.
    if a.proveedor.id == "openrouter" && a.modelo.no_guarda {
        cuerpo["provider"] = json!({"zdr": true});
    }
    let cabeceras = clave.map(|clave| ("Authorization", format!("Bearer {}", clave.entera()))).into_iter().collect();
    Some(Peticion { a: direccion.con("/chat/completions"), cabeceras, cuerpo: Some(cuerpo.to_string()), paciencia: PACIENCIA, tope: TOPE })
}

fn que_ha_pasado(estado: u16, dice: &Value, a: &Elegido) -> String {
    let (quien, modelo) = (&a.proveedor.nombre, &a.modelo.nombre);
    match estado {
        401 | 403 => format!("{quien} no acepta tu clave. Pruébala en «Claves y proveedores»."),
        402 => format!("En {quien} no te queda saldo."),
        404 => format!("{quien} ya no tiene {modelo}, o no con lo que se le pide. Elige otro."),
        429 => format!("{quien} dice que ya has pedido demasiado por ahora. Prueba en un rato."),
        500.. => format!("{quien} está fallando por su lado. Prueba en un rato."),
        _ => {
            let porque = [&dice["error"]["message"], &dice["message"], &dice["error"]].into_iter().find_map(Value::as_str);
            let porque: String = porque.unwrap_or("no dice por qué").chars().take(200).collect();
            format!("{quien} no lo ha querido hacer: {porque}")
        }
    }
}

/// Lo que hay entre las marcas con las que algunos piensan en voz alta no es la respuesta.
fn sin_lo_pensado(dicho: &str) -> &str {
    let dicho = dicho.trim();
    let detras = dicho.starts_with("<think>").then(|| dicho.split_once("</think>").map_or("", |(_, detras)| detras));
    detras.unwrap_or(dicho).trim()
}

/// Un texto, o varios trozos con el texto dentro.
fn escrito(contenido: &Value) -> String {
    match contenido {
        Value::String(dicho) => dicho.clone(),
        Value::Array(trozos) => trozos.iter().map(|trozo| texto(trozo, "text")).collect(),
        _ => String::new(),
    }
}

fn entiende(dice: &Value, precio: Option<(f64, f64)>) -> Option<Contestado> {
    // El de Anthropic es una lista de trozos; en los demás hay varias respuestas posibles, y se pide una.
    let contenido = if dice["content"].is_array() { &dice["content"] } else { &dice["choices"][0]["message"]["content"] };
    let dicho = sin_lo_pensado(&escrito(contenido)).to_string();
    let gasta = &dice["usage"];
    let cuantas = |nombres: [&str; 2]| nombres.into_iter().find_map(|uno| gasta[uno].as_u64()).unwrap_or_default();
    let (entran, salen) = (cuantas(["prompt_tokens", "input_tokens"]), cuantas(["completion_tokens", "output_tokens"]));
    let echando_cuentas = || precio.map(|(entra, sale)| (entran as f64 * entra + salen as f64 * sale) / 1_000_000.);
    Some(Contestado { dicho, fichas: entran + salen, cuesta: gasta["cost"].as_f64().or_else(echando_cuentas) })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::claves::conocidos::conocido;
    use crate::claves::direccion::Direccion;
    use crate::claves::red::de_mentira::servidor;

    fn de(id: &str, modelo: Suyo) -> Elegido {
        Elegido { proveedor: conocido(id).unwrap().into(), modelo }
    }

    fn cuerpo(a: &Elegido) -> Value {
        let clave = Clave::nueva("inventada-0000");
        serde_json::from_str(&peticion(a, clave.as_ref(), "Pon un título", "hola").unwrap().cuerpo.unwrap()).unwrap()
    }

    #[test]
    fn a_cada_uno_se_le_pide_como_lo_entiende() {
        let clave = Clave::nueva("inventada-0000");
        let anthropic = peticion(&de("anthropic", Suyo::llamado("haiku")), clave.as_ref(), "Pon un título", "hola").unwrap();
        assert_eq!((anthropic.a.entera().as_str(), anthropic.cabeceras[0].0), ("https://api.anthropic.com/v1/messages", "x-api-key"));
        assert_eq!(cuerpo(&de("anthropic", Suyo::llamado("haiku")))["system"], "Pon un título");
        let openai = cuerpo(&de("openai", Suyo::llamado("gpt-6-luna")));
        assert!(openai["max_completion_tokens"].is_u64() && openai["max_tokens"].is_null());
        assert_eq!(openai["messages"][1]["content"], "hola");
        assert!(cuerpo(&de("groq", Suyo::llamado("pan")))["max_tokens"].is_u64());
    }

    #[test]
    fn si_se_ha_elegido_por_no_guardar_nada_se_exige() {
        let que_no_guarda = Suyo { no_guarda: true, ..Suyo::llamado("pan") };
        assert_eq!(cuerpo(&de("openrouter", que_no_guarda.clone()))["provider"]["zdr"], true);
        assert!(cuerpo(&de("openrouter", Suyo::llamado("pan")))["provider"].is_null());
        assert!(cuerpo(&de("nearai", que_no_guarda))["provider"].is_null());
    }

    #[test]
    fn se_sabe_lo_que_dice_lo_que_gasta_y_lo_que_cuesta() {
        let openrouter = json!({"choices": [{"message": {"content": " Lateral lento\n"}}], "usage": {"prompt_tokens": 1000, "completion_tokens": 20, "cost": 0.0003}});
        assert_eq!(entiende(&openrouter, None), Some(Contestado { dicho: "Lateral lento".into(), fichas: 1_020, cuesta: Some(0.0003) }));
        let anthropic = json!({"content": [{"type": "thinking", "thinking": "mmm"}, {"type": "text", "text": "Lateral"}], "usage": {"input_tokens": 1_000_000, "output_tokens": 0}});
        assert_eq!(entiende(&anthropic, Some((0.1, 0.5))), Some(Contestado { dicho: "Lateral".into(), fichas: 1_000_000, cuesta: Some(0.1) }));
        let pensando = json!({"choices": [{"message": {"content": "<think>a ver</think>\nLateral"}}]});
        assert_eq!(entiende(&pensando, None), Some(Contestado { dicho: "Lateral".into(), fichas: 0, cuesta: None }));
    }

    #[test]
    fn si_no_sale_se_dice_por_que_y_sin_la_clave() {
        let clave = Clave::nueva("inventada-0000").unwrap();
        let con = |estado, cuerpo| {
            let (direccion, _pedido) = servidor(vec![(estado, cuerpo)]);
            let proveedor = Proveedor::a_mano("Mío", &Direccion::de(&direccion).unwrap(), vec![]);
            con_esa_clave(&Elegido { proveedor, modelo: Suyo::llamado("pan") }, Some(&clave), "Pon un título", "hola").unwrap_err()
        };
        assert!(con(401, r#"{"error":{"message":"Incorrect API key: inventada-0000"}}"#).contains("no acepta tu clave"));
        assert!(con(402, "{}").contains("saldo") && con(429, "{}").contains("demasiado") && con(503, "").contains("fallando"));
        assert!(con(400, r#"{"error":{"message":"No entiendo eso"}}"#).ends_with("No entiendo eso"));
        assert!(con(200, "{}").contains("no ha contestado nada"));
        // Aunque la repitan, no sale en la pantalla.
        assert!(con(400, r#"{"error":{"message":"Clave rara: inventada-0000"}}"#).ends_with("Clave rara: [tu clave]"));
    }

    #[test]
    fn sin_clave_no_se_llama_a_nadie() {
        let porque = pregunta(&de("mistral", Suyo::llamado("pan")), "a", "b").unwrap_err();
        assert!(porque.contains("Falta la clave de Mistral"), "{porque}");
    }
}
