// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los modelos que dice tener un proveedor, con lo que cuestan si lo dice. Cada uno lo cuenta a su manera.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::idioma::t;
use crate::motor::texto;
use crate::piezas::con_su_coma;

/// Un modelo de un proveedor.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suyo {
    pub id: String,
    pub nombre: String,
    /// Dólares por millón de fichas: lo que se le manda y lo que escribe.
    pub precio: Option<(f64, f64)>,
    /// Quien lo sirve dice que no guarda nada.
    pub no_guarda: bool,
}

impl Suyo {
    pub fn llamado(id: &str) -> Self {
        Self { id: id.into(), nombre: id.into(), ..Default::default() }
    }

    /// Lo que suele costar una cosa pequeña: manda el doble de lo que escribe.
    pub fn carestia(&self) -> f64 {
        self.precio.map_or(f64::MAX, |(entra, sale)| entra * 2. + sale)
    }
}

/// «0,10 $ y 0,50 $ por millón de fichas».
pub fn precio_dicho(precio: (f64, f64)) -> String {
    let corto = precio_corto(precio);
    if precio == (0., 0.) { corto } else { t!("{corto} por millón de fichas") }
}

/// «0,10 $ y 0,50 $», donde ya se ha dicho de cuántas es.
pub fn precio_corto((entra, sale): (f64, f64)) -> String {
    if entra == 0. && sale == 0. {
        return t!("Gratis").into();
    }
    t!("{} $ y {} $", con_coma(entra), con_coma(sale))
}

/// Con los decimales que hagan falta para que no parezca gratis lo que no lo es.
pub fn con_coma(dolares: f64) -> String {
    let con_tres = format!("{dolares:.3}");
    if dolares > 0. && con_tres == "0.000" {
        return t!("menos de 0,001").into();
    }
    let justo = if dolares < 0.1 && !con_tres.ends_with('0') { con_tres } else { format!("{dolares:.2}") };
    con_su_coma(&justo)
}

/// Lo que no sirve para hablar: dibujar, oír, buscar parecidos…
const DE_OTRA_COSA: [&str; 16] = [
    "embed", "whisper", "tts", "dall-e", "image", "imagen", "moderation", "realtime", "transcribe", "audio", "rerank", "sora", "veo",
    "guard", "ocr", "voxtral",
];

fn habla(modelo: &Value, id: &str) -> bool {
    let tipo = texto(modelo, "type");
    if !matches!(tipo, "" | "chat" | "language" | "code" | "model" | "text") {
        return false;
    }
    let saca = [&modelo["output_modalities"], &modelo["architecture"]["output_modalities"], &modelo["modalities"]["output"]];
    if let Some(saca) = saca.into_iter().find_map(Value::as_array) {
        return saca.iter().any(|uno| uno == "text") && !id.contains("whisper");
    }
    if let Some(hace) = modelo["supportedGenerationMethods"].as_array() {
        return hace.iter().any(|uno| uno == "generateContent") && !DE_OTRA_COSA.iter().any(|otra| id.contains(otra));
    }
    let id = id.to_ascii_lowercase();
    !DE_OTRA_COSA.iter().any(|otra| id.contains(otra))
}

fn numero(valor: &Value) -> Option<f64> {
    valor.as_f64().or_else(|| valor.as_str()?.parse().ok()).filter(|n| *n >= 0.)
}

fn precio(modelo: &Value) -> Option<(f64, f64)> {
    const MILLON: f64 = 1_000_000.;
    let suyo = &modelo["pricing"];
    // Casi todos lo dan por ficha y con letra. Con números y estos nombres, es por millón.
    let por_ficha = |entra: &str, sale: &str| Some((numero(&suyo[entra])? * MILLON, numero(&suyo[sale])? * MILLON));
    if let Some(precio) = por_ficha("prompt", "completion") {
        return Some(precio);
    }
    if suyo["input"].is_number() { Some((numero(&suyo["input"])?, numero(&suyo["output"])?)) } else { por_ficha("input", "output") }
}

fn uno(modelo: &Value) -> Option<Suyo> {
    // Google los llama «models/gemini-4».
    let id = [texto(modelo, "id"), texto(modelo, "name")].into_iter().find(|id| !id.is_empty())?;
    let id = id.strip_prefix("models/").unwrap_or(id);
    // Los de por lotes tardan horas en contestar.
    let por_lotes = id.ends_with(":batch") || id.ends_with("-batch");
    if por_lotes || !habla(modelo, id) {
        return None;
    }
    let nombres = ["display_name", "displayName", "name"].map(|como| texto(modelo, como));
    let nombre = nombres.into_iter().find(|nombre| !nombre.is_empty() && !nombre.starts_with("models/")).unwrap_or(id);
    // NEAR marca los suyos, que corren donde no los lee nadie, y Vercel, los que solo sirve quien no guarda.
    let no_guarda = texto(modelo, "zdr") == "all" || matches!(texto(modelo, "owned_by"), "nearai" | "attested 3p");
    Some(Suyo { id: id.into(), nombre: nombre.into(), precio: precio(modelo), no_guarda })
}

/// Lo que contesta al pedirle sus modelos. `None` si eso no es una lista.
pub fn entiende(dice: &Value) -> Option<Vec<Suyo>> {
    let lista = [&dice["data"], &dice["models"], dice].into_iter().find_map(Value::as_array)?;
    Some(lista.iter().filter_map(uno).collect())
}

/// Los que OpenRouter sabe servir sin que nadie guarde nada.
pub fn marca_los_que_no_guardan(modelos: &mut [Suyo], dice: &Value) {
    let hay: std::collections::HashSet<&str> =
        dice["data"].as_array().into_iter().flatten().map(|uno| texto(uno, "model_id")).collect();
    modelos.iter_mut().for_each(|modelo| modelo.no_guarda |= hay.contains(modelo.id.as_str()));
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    /// Recortado de lo que contestó cada uno el 27 de diciembre de 2026.
    #[test]
    fn cada_uno_lo_cuenta_a_su_manera_y_se_entienden_todos() {
        let openrouter = json!({"data": [
            {"id": "anthropic/claude-haiku-5.5", "name": "Anthropic: Claude Haiku 5.5", "architecture": {"output_modalities": ["text"]}, "pricing": {"prompt": "0.0000001", "completion": "0.0000005"}},
            {"id": "anthropic/claude-haiku-5.5:batch", "name": "Por lotes", "architecture": {"output_modalities": ["text"]}},
            {"id": "un/dibujante", "architecture": {"output_modalities": ["image"]}},
        ]});
        let suyos = entiende(&openrouter).unwrap();
        assert_eq!(suyos.len(), 1);
        assert_eq!((suyos[0].nombre.as_str(), suyos[0].no_guarda), ("Anthropic: Claude Haiku 5.5", false));
        assert_eq!(suyos[0].precio.map(precio_dicho).as_deref(), Some("0,10 $ y 0,50 $ por millón de fichas"));

        let vercel = json!({"object": "list", "data": [
            {"id": "anthropic/claude-haiku-5.5", "name": "Claude Haiku 5.5", "type": "language", "zdr": "all", "pricing": {"input": "0.0000001", "output": "0.0000005"}},
            {"id": "alibaba/happywan", "type": "video"},
        ]});
        let suyos = entiende(&vercel).unwrap();
        assert_eq!((suyos.len(), suyos[0].no_guarda, suyos[0].carestia() < 1.), (1, true, true));

        let near = json!({"data": [
            {"id": "z-ai/glm-5.3-flash", "owned_by": "nearai", "name": "GLM 5.3 Flash", "output_modalities": ["text"], "pricing": {"input": 0.08, "output": 0.5, "prompt": "0.00000008", "completion": "0.0000005"}},
            {"id": "openai/gpt-6-luna", "owned_by": "openai", "name": "GPT-6 Luna", "output_modalities": ["text"]},
        ]});
        let suyos = entiende(&near).unwrap();
        assert_eq!(suyos.iter().map(|uno| uno.no_guarda).collect::<Vec<_>>(), [true, false]);
        assert_eq!(suyos[0].precio.map(precio_dicho).as_deref(), Some("0,08 $ y 0,50 $ por millón de fichas"));

        let google = json!({"models": [
            {"name": "models/gemini-4-neon", "displayName": "Gemini 4 Neon", "supportedGenerationMethods": ["generateContent"]},
            {"name": "models/gemini-embedding-2", "supportedGenerationMethods": ["embedContent"]},
        ]});
        assert_eq!(entiende(&google).unwrap(), [Suyo { id: "gemini-4-neon".into(), nombre: "Gemini 4 Neon".into(), ..Default::default() }]);

        // Together los da sueltos y con el precio por millón, y OpenAI, solo con su nombre.
        let together = json!([{"id": "Qwen/Qwen3.5-9B", "type": "chat", "pricing": {"input": 0.17, "output": 0.25}}]);
        assert_eq!(entiende(&together).unwrap()[0].precio, Some((0.17, 0.25)));
        let openai = json!({"data": [{"id": "gpt-6-luna", "object": "model"}, {"id": "whisper-1"}, {"id": "text-embedding-3-small"}]});
        assert_eq!(entiende(&openai).unwrap(), [Suyo::llamado("gpt-6-luna")]);
        assert_eq!(entiende(&json!({"error": "no"})), None);
    }

    #[test]
    fn se_marcan_los_que_se_pueden_servir_sin_guardar() {
        let mut suyos = [Suyo::llamado("uno"), Suyo::llamado("dos")];
        marca_los_que_no_guardan(&mut suyos, &json!({"data": [{"model_id": "dos"}]}));
        assert_eq!(suyos.map(|uno| uno.no_guarda), [false, true]);
    }

    #[test]
    fn un_precio_muy_pequeno_no_parece_gratis() {
        assert_eq!(precio_dicho((0.025, 0.035)), "0,025 $ y 0,035 $ por millón de fichas");
        assert_eq!(precio_dicho((0.03, 15.)), "0,03 $ y 15,00 $ por millón de fichas");
        assert_eq!(precio_dicho((0.0001, 0.1)), "menos de 0,001 $ y 0,10 $ por millón de fichas");
        assert_eq!(precio_dicho((0., 0.)), "Gratis");
    }
}
