// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El logo de quien hace cada modelo, en una tinta y del color del texto que lleva al lado.
//!
//! Las marcas son de sus dueños: aquí solo sirven para nombrarlas. De dónde salen los dibujos, en `LICENCIAS.md`.

use gpui_kit::*;

use crate::ias::Ia;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Casa {
    Anthropic,
    OpenAi,
    Google,
    GitHub,
    Xai,
    OpenCode,
    Alibaba,
    DeepSeek,
    Zai,
    Moonshot,
    Mistral,
    Meta,
    MiniMax,
    Nvidia,
    Amazon,
    Microsoft,
    Cohere,
    Xiaomi,
    /// No se sabe de quién es: un dibujo propio, y sin nombre.
    Otra,
}

/// Por cómo se llaman sus modelos. Se mira entero o el principio de cada palabra: «o3» no puede salir de «demo3».
const MODELOS: [(&str, Casa); 31] = [
    ("claude", Casa::Anthropic),
    ("opus", Casa::Anthropic),
    ("sonnet", Casa::Anthropic),
    ("haiku", Casa::Anthropic),
    ("fable", Casa::Anthropic),
    ("gpt", Casa::OpenAi),
    ("codex", Casa::OpenAi),
    ("o1", Casa::OpenAi),
    ("o3", Casa::OpenAi),
    ("o4", Casa::OpenAi),
    ("gemini", Casa::Google),
    ("grok", Casa::Xai),
    ("qwen", Casa::Alibaba),
    ("gemma", Casa::Google),
    ("deepseek", Casa::DeepSeek),
    ("glm", Casa::Zai),
    ("kimi", Casa::Moonshot),
    ("mistral", Casa::Mistral),
    ("ministral", Casa::Mistral),
    ("mixtral", Casa::Mistral),
    ("magistral", Casa::Mistral),
    ("devstral", Casa::Mistral),
    ("codestral", Casa::Mistral),
    ("minimax", Casa::MiniMax),
    ("nemotron", Casa::Nvidia),
    ("command", Casa::Cohere),
    ("mimo", Casa::Xiaomi),
    ("nova", Casa::Amazon),
    ("phi", Casa::Microsoft),
    // Detrás de los demás: hay muchos hechos a partir de los de Meta que llevan los dos nombres.
    ("llama", Casa::Meta),
    ("muse", Casa::Meta),
];

/// Como firman donde se juntan los de muchos: «z-ai/glm-5». A veces llevan algo detrás: «mistralai», «deepseek-ai».
const FIRMAS: [(&str, Casa); 19] = [
    ("anthropic", Casa::Anthropic),
    ("openai", Casa::OpenAi),
    ("google", Casa::Google),
    ("x-ai", Casa::Xai),
    ("xai", Casa::Xai),
    ("qwen", Casa::Alibaba),
    ("alibaba", Casa::Alibaba),
    ("deepseek", Casa::DeepSeek),
    ("z-ai", Casa::Zai),
    ("zai", Casa::Zai),
    ("moonshot", Casa::Moonshot),
    ("mistral", Casa::Mistral),
    ("meta", Casa::Meta),
    ("minimax", Casa::MiniMax),
    ("nvidia", Casa::Nvidia),
    ("amazon", Casa::Amazon),
    ("microsoft", Casa::Microsoft),
    ("cohere", Casa::Cohere),
    ("xiaomi", Casa::Xiaomi),
];

impl Casa {
    /// La dueña del modelo: Copilot y OpenCode llevan los de otros, y entonces manda el modelo.
    pub fn de(ia: Ia, modelo: Option<&str>) -> Self {
        modelo.and_then(Self::del_modelo).unwrap_or(match ia {
            Ia::Claude => Self::Anthropic,
            Ia::Codex => Self::OpenAi,
            Ia::Antigravity | Ia::Gemini => Self::Google,
            // De un modelo que no se conoce no se dice que sea de quien lo sirve.
            _ if modelo.is_some_and(|modelo| !modelo.is_empty()) && matches!(ia, Ia::Copilot | Ia::OpenCode) => Self::Otra,
            Ia::Copilot => Self::GitHub,
            Ia::OpenCode => Self::OpenCode,
            Ia::Grok => Self::Xai,
            Ia::Terminal => Self::Otra,
        })
    }

    pub fn del_modelo(modelo: &str) -> Option<Self> {
        let modelo = modelo.to_lowercase();
        let palabras: Vec<&str> = modelo.split(|letra: char| !letra.is_alphanumeric()).collect();
        MODELOS
            .iter()
            .find(|(nombre, _)| palabras.iter().any(|palabra| palabra == nombre || (nombre.len() > 2 && palabra.starts_with(nombre))))
            .map(|(_, casa)| *casa)
    }

    /// De quién es uno de los que sirve un proveedor, como lo llama él. Si va firmado manda la firma, y si no, su nombre.
    pub fn del_servido(modelo: &str) -> Self {
        // «~openai/gpt-latest» es el último que haya.
        let modelo = modelo.trim_start_matches('~').to_lowercase();
        let firmado = modelo.split_once('/').map(|(quien, _)| {
            FIRMAS.iter().find(|(firma, _)| quien.starts_with(firma)).map_or(Self::Otra, |(_, casa)| *casa)
        });
        firmado.unwrap_or_else(|| Self::del_modelo(&modelo).unwrap_or(Self::Otra))
    }

    /// Cómo se llama la empresa, si se sabe.
    pub fn nombre(self) -> Option<&'static str> {
        Some(match self {
            Self::Anthropic => "Anthropic",
            Self::OpenAi => "OpenAI",
            Self::Google => "Google",
            Self::GitHub => "GitHub",
            Self::Xai => "xAI",
            Self::OpenCode => "OpenCode",
            Self::Alibaba => "Alibaba",
            Self::DeepSeek => "DeepSeek",
            Self::Zai => "Z.ai",
            Self::Moonshot => "Moonshot",
            Self::Mistral => "Mistral",
            Self::Meta => "Meta",
            Self::MiniMax => "MiniMax",
            Self::Nvidia => "NVIDIA",
            Self::Amazon => "Amazon",
            Self::Microsoft => "Microsoft",
            Self::Cohere => "Cohere",
            Self::Xiaomi => "Xiaomi",
            Self::Otra => return None,
        })
    }

    fn dibujo(self) -> &'static [u8] {
        match self {
            Self::Anthropic => include_bytes!("../recursos/logos/claude.svg"),
            Self::OpenAi => include_bytes!("../recursos/logos/openai.svg"),
            Self::Google => include_bytes!("../recursos/logos/gemini.svg"),
            Self::GitHub => include_bytes!("../recursos/logos/githubcopilot.svg"),
            Self::Xai => include_bytes!("../recursos/logos/grok.svg"),
            Self::OpenCode => include_bytes!("../recursos/logos/opencode.svg"),
            Self::Alibaba => include_bytes!("../recursos/logos/qwen.svg"),
            // De estas aún no hay dibujo: se dice su nombre.
            _ => include_bytes!("../recursos/logos/otra.svg"),
        }
    }

    pub fn con_dibujo(self) -> bool {
        use Casa::{Alibaba, Anthropic, GitHub, Google, OpenAi, OpenCode, Xai};
        matches!(self, Anthropic | OpenAi | Google | GitHub | Xai | OpenCode | Alibaba)
    }

    pub fn logo(self, lado: f32, color: Hsla) -> Svg {
        svg().data(self.dibujo()).size(px(lado)).flex_none().text_color(color)
    }
}

#[cfg(test)]
mod pruebas {
    use super::Casa;
    use crate::ias::Ia;

    #[test]
    fn cada_modelo_lleva_el_logo_de_quien_lo_hace() {
        for (modelo, casa) in [
            ("claude-opus-5-6", Casa::Anthropic),
            ("Sonnet 5.6", Casa::Anthropic),
            ("anthropic/claude-haiku-5-5", Casa::Anthropic),
            ("gpt-5.5-codex", Casa::OpenAi),
            ("o3", Casa::OpenAi),
            ("gemini-3-pro", Casa::Google),
            ("xai/grok-5", Casa::Xai),
            ("qwen3-coder", Casa::Alibaba),
            ("glm-5.3", Casa::Zai),
            ("deepseek-r1-distill-llama-70b", Casa::DeepSeek),
            ("llama-3.3-70b-versatile", Casa::Meta),
        ] {
            assert_eq!(Casa::del_modelo(modelo), Some(casa), "{modelo}");
        }
        for otro in ["demo3", "big-pickle", ""] {
            assert_eq!(Casa::del_modelo(otro), None, "{otro}");
        }
    }

    #[test]
    fn en_los_que_van_firmados_manda_la_firma() {
        for (modelo, casa) in [
            ("z-ai/glm-5", Casa::Zai),
            ("deepseek-ai/DeepSeek-V3.2", Casa::DeepSeek),
            ("meta-llama/llama-4-scout", Casa::Meta),
            ("nvidia/llama-3.1-nemotron-ultra", Casa::Nvidia),
            ("~openai/gpt-latest", Casa::OpenAi),
            // Hecho por otros con uno de Meta: de Meta no es.
            ("nousresearch/hermes-4-llama", Casa::Otra),
            ("gpt-oss-120b", Casa::OpenAi),
            ("big-pickle", Casa::Otra),
        ] {
            assert_eq!(Casa::del_servido(modelo), casa, "{modelo}");
        }
    }

    #[test]
    fn si_no_se_sabe_el_modelo_sale_el_de_la_ia_y_si_es_de_otro_no_se_inventa() {
        assert_eq!(Casa::de(Ia::Claude, None), Casa::Anthropic);
        assert_eq!(Casa::de(Ia::Copilot, None), Casa::GitHub);
        assert_eq!(Casa::de(Ia::Copilot, Some("claude-sonnet-5.6")), Casa::Anthropic);
        assert_eq!(Casa::de(Ia::OpenCode, Some("opencode/big-pickle")), Casa::Otra);
        assert_eq!((Casa::Otra.nombre(), Casa::Xai.nombre()), (None, Some("xAI")));
    }

    #[test]
    fn los_dibujos_son_solo_un_trazo_y_no_piden_nada_de_fuera() {
        let todas = [Casa::Anthropic, Casa::OpenAi, Casa::Google, Casa::GitHub, Casa::Xai, Casa::OpenCode, Casa::Alibaba, Casa::Otra];
        for casa in todas {
            let dibujo = std::str::from_utf8(casa.dibujo()).unwrap();
            assert!(dibujo.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\""), "{casa:?}");
            assert!(!["href", "<image", "<style", "<script", "url("].iter().any(|raro| dibujo.contains(raro)), "{casa:?}");
        }
    }
}
