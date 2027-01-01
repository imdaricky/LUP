// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los proveedores más usados, con lo que hay que saber de cada uno. Todo comprobado en su documentación el 27 de
//! diciembre de 2026: si algo cambia allí, se cambia aquí con su fecha.

/// Cómo se sabe si una clave vale sin gastar nada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comprueba {
    /// Su lista de modelos ya la pide.
    ConLaLista,
    /// La lista es pública, pero aquí sí la pide.
    En(&'static str),
    /// Mandándole una petición sin nada dentro: la rechaza antes de llegar a ningún modelo, y por qué la rechaza dice si
    /// la clave vale.
    ConUnaVacia,
    /// No lleva clave.
    NoHaceFalta,
}

/// Cómo se le dice a Claude Code o a Codex que vayan con él.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suya {
    /// Vacía: la que ya usa el programa.
    pub direccion: &'static str,
    /// El que lleva si no se elige otro. Vacío: el de siempre del programa.
    pub modelo: &'static str,
    /// Para lo pequeño que hace por detrás. Vacío: el mismo.
    pub rapido: &'static str,
}

/// Qué hace con lo que se le manda, según él mismo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Datos {
    pub dice: &'static str,
    /// La página donde lo dice.
    pub donde: &'static str,
    /// Si no la fecha la propia página, cuándo se leyó.
    pub cuando: &'static str,
}

pub struct Conocido {
    /// Como lo llaman models.dev y OpenCode.
    pub id: &'static str,
    pub nombre: &'static str,
    pub para: &'static str,
    /// Donde OpenCode busca su clave.
    pub variable: &'static str,
    /// La compatible con OpenAI.
    pub direccion: &'static str,
    /// La página donde se saca la clave.
    pub saca: &'static str,
    pub comprueba: Comprueba,
    pub claude: Option<Suya>,
    pub codex: Option<Suya>,
    pub datos: Option<Datos>,
}

const LEIDO: &str = "leído el 27 de diciembre de 2026";

const fn suya(direccion: &'static str, modelo: &'static str, rapido: &'static str) -> Option<Suya> {
    Some(Suya { direccion, modelo, rapido })
}

const fn dice(dice: &'static str, donde: &'static str, cuando: &'static str) -> Option<Datos> {
    Some(Datos { dice, donde, cuando })
}

/// La lista corta, en el orden en que sale. Claude Code y Codex, solo con los que explican ellos mismos cómo se hace.
pub static CONOCIDOS: [Conocido; 17] = [
    Conocido {
        id: "openrouter",
        nombre: "OpenRouter",
        para: "Una sola clave para casi todos los modelos que hay.",
        variable: "OPENROUTER_API_KEY",
        direccion: "https://openrouter.ai/api/v1",
        saca: "https://openrouter.ai/settings/keys",
        comprueba: Comprueba::En("https://openrouter.ai/api/v1/key"),
        claude: suya("https://openrouter.ai/api", "~anthropic/claude-sonnet-latest", "~anthropic/claude-haiku-latest"),
        codex: suya("https://openrouter.ai/api/v1", "~openai/gpt-sol-latest", ""),
        datos: dice(
            "No guarda lo que mandas si no se lo permites. Cada modelo lo sirve otra empresa, con sus normas.",
            "https://openrouter.ai/docs/guides/privacy/data-collection",
            LEIDO,
        ),
    },
    Conocido {
        id: "vercel",
        nombre: "Vercel AI Gateway",
        para: "Muchos modelos con una clave, y se puede pedir que nadie guarde nada.",
        variable: "AI_GATEWAY_API_KEY",
        direccion: "https://ai-gateway.vercel.sh/v1",
        saca: "https://vercel.com/d?to=%2F%5Bteam%5D%2F%7E%2Fai-gateway%2Fapi-keys",
        comprueba: Comprueba::En("https://ai-gateway.vercel.sh/v1/credits"),
        claude: suya("https://ai-gateway.vercel.sh/claude-code", "anthropic/claude-sonnet-5.6", "anthropic/claude-haiku-5.5"),
        codex: suya("https://ai-gateway.vercel.sh/codex/v1", "openai/gpt-6.3-astra", ""),
        datos: dice(
            "Borra lo que mandas en cuanto contesta. Quien sirve cada modelo puede guardarlo, salvo que se le pida que no.",
            "https://vercel.com/docs/ai-gateway/security-and-compliance/zdr",
            "del 17 de diciembre de 2026",
        ),
    },
    Conocido {
        id: "nearai",
        nombre: "NEAR AI",
        para: "Servidor privado: en sus modelos confidenciales no puede leerte nadie.",
        variable: "NEARAI_API_KEY",
        direccion: "https://cloud-api.near.ai/v1",
        saca: "https://cloud.near.ai",
        comprueba: Comprueba::ConUnaVacia,
        claude: suya("https://cloud-api.near.ai", "anthropic/claude-sonnet-5-6", "anthropic/claude-haiku-5-5"),
        codex: suya("https://cloud-api.near.ai/v1", "z-ai/glm-5.3-flash", ""),
        datos: dice(
            "En los modelos confidenciales nadie ve lo que mandas, ni ellos. Los de Anthropic, OpenAI y Google sí les llegan a esas empresas.",
            "https://docs.near.ai/cloud/models",
            LEIDO,
        ),
    },
    Conocido {
        id: "anthropic",
        nombre: "Anthropic",
        para: "Los modelos de Claude, pagando por uso en vez de con el plan.",
        variable: "ANTHROPIC_API_KEY",
        direccion: "https://api.anthropic.com/v1",
        saca: "https://platform.claude.com/settings/keys",
        comprueba: Comprueba::ConLaLista,
        claude: suya("", "", ""),
        codex: None,
        datos: dice(
            "Lo guarda como mucho 30 días.",
            "https://privacy.claude.com/en/articles/7996866-how-long-do-you-store-my-organization-s-data",
            "del 1 de julio de 2026",
        ),
    },
    Conocido {
        id: "openai",
        nombre: "OpenAI",
        para: "Los modelos GPT, pagando por uso en vez de con ChatGPT.",
        variable: "OPENAI_API_KEY",
        direccion: "https://api.openai.com/v1",
        saca: "https://platform.openai.com/api-keys",
        comprueba: Comprueba::ConLaLista,
        claude: None,
        codex: suya("https://api.openai.com/v1", "", ""),
        datos: dice(
            "No entrena con lo que mandas, y lo guarda hasta 30 días por si hay abusos.",
            "https://developers.openai.com/api/docs/guides/your-data",
            LEIDO,
        ),
    },
    Conocido {
        id: "google",
        nombre: "Google",
        para: "Los modelos Gemini. Tiene una clave gratis, con límites.",
        variable: "GOOGLE_GENERATIVE_AI_API_KEY",
        direccion: "https://generativelanguage.googleapis.com/v1beta/openai",
        saca: "https://aistudio.google.com/api-keys",
        comprueba: Comprueba::ConLaLista,
        claude: None,
        codex: None,
        datos: dice(
            "Con la clave gratis entrena con lo que mandas y puede leerlo una persona. Con la de pago no, y en Europa tampoco.",
            "https://aistudio.google.com/docs/terms",
            "del 23 de marzo de 2026",
        ),
    },
    Conocido {
        id: "xai",
        nombre: "xAI",
        para: "Los modelos Grok.",
        variable: "XAI_API_KEY",
        direccion: "https://api.x.ai/v1",
        saca: "https://console.x.ai",
        comprueba: Comprueba::ConLaLista,
        claude: None,
        codex: None,
        datos: dice(
            "No entrena con lo que mandas sin tu permiso, y lo guarda 30 días.",
            "https://docs.grok.com/developers/faq/security",
            LEIDO,
        ),
    },
    Conocido {
        id: "deepseek",
        nombre: "DeepSeek",
        para: "Modelos chinos muy baratos y buenos con el código.",
        variable: "DEEPSEEK_API_KEY",
        direccion: "https://api.deepseek.com",
        saca: "https://platform.deepseek.com/api_keys",
        comprueba: Comprueba::ConLaLista,
        claude: suya("https://api.deepseek.com/anthropic", "deepseek-flash[1m]", "deepseek-flash"),
        codex: suya("https://api.deepseek.com", "deepseek-flash", ""),
        datos: dice(
            "Su política dice que entrena con lo que se le escribe y que lo guarda en China.",
            "https://cdn.deepseek.com/policies/en-US/deepseek-privacy-policy.html",
            "del 10 de febrero de 2026",
        ),
    },
    Conocido {
        id: "alibaba",
        nombre: "Alibaba (Qwen)",
        para: "Los modelos Qwen, de los más baratos que hay.",
        variable: "DASHSCOPE_API_KEY",
        direccion: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
        saca: "https://www.alibabacloud.com/help/en/model-studio/get-api-key",
        comprueba: Comprueba::ConLaLista,
        claude: suya("https://dashscope-intl.aliyuncs.com/apps/anthropic", "qwen3.7-max", "qwen3.6-flash"),
        codex: suya("https://dashscope-intl.aliyuncs.com/compatible-mode/v1", "qwen3.7-max", ""),
        datos: dice(
            "No entrena con lo que mandas, pero sí lo guarda.",
            "https://www.alibabacloud.com/help/en/model-studio/privacy-notice",
            "del 11 de octubre de 2026",
        ),
    },
    Conocido {
        id: "zai",
        nombre: "Z.ai",
        para: "Los modelos GLM, buenos con el código y baratos.",
        variable: "ZHIPU_API_KEY",
        direccion: "https://api.z.ai/api/paas/v4",
        saca: "https://z.ai/manage-apikey/apikey-list",
        comprueba: Comprueba::ConLaLista,
        claude: suya("https://api.z.ai/api/anthropic", "glm-5.4[1m]", "glm-5.3-flash[1m]"),
        codex: suya("https://api.z.ai/api/v1", "glm-5.4", ""),
        datos: dice(
            "No entrena con lo que mandas, salvo para evitar abusos, y lo guarda lo justo para dar el servicio.",
            "https://docs.z.ai/legal-agreement/privacy-policy",
            "del 5 de diciembre de 2026",
        ),
    },
    Conocido {
        id: "moonshotai",
        nombre: "Moonshot (Kimi)",
        para: "Los modelos Kimi, para trabajos largos.",
        variable: "MOONSHOT_API_KEY",
        direccion: "https://api.moonshot.ai/v1",
        saca: "https://platform.kimi.ai/console/api-keys",
        comprueba: Comprueba::ConLaLista,
        claude: suya("https://api.moonshot.ai/anthropic", "kimi-k3[1m]", ""),
        codex: suya("https://api.moonshot.ai/v1", "kimi-k3.1-pro", ""),
        // Su política no dice qué hace con lo que llega por aquí.
        datos: None,
    },
    Conocido {
        id: "mistral",
        nombre: "Mistral",
        para: "Modelos europeos, hechos en Francia.",
        variable: "MISTRAL_API_KEY",
        direccion: "https://api.mistral.ai/v1",
        saca: "https://console.mistral.ai/api-keys",
        comprueba: Comprueba::ConLaLista,
        claude: None,
        codex: None,
        datos: dice(
            "En el plan gratis puede entrenar con lo que mandas, salvo que lo quites en sus ajustes.",
            "https://help.mistral.ai/en/articles/347617-do-you-use-my-user-data-to-train-your-artificial-intelligence-models",
            LEIDO,
        ),
    },
    Conocido {
        id: "groq",
        nombre: "Groq",
        para: "Modelos abiertos que contestan rapidísimo.",
        variable: "GROQ_API_KEY",
        direccion: "https://api.groq.com/openai/v1",
        saca: "https://console.groq.com/keys",
        comprueba: Comprueba::ConLaLista,
        claude: None,
        codex: None,
        datos: dice(
            "No guarda lo que mandas. Si mira un fallo o un abuso, hasta 30 días.",
            "https://console.groq.com/docs/your-data",
            LEIDO,
        ),
    },
    Conocido {
        id: "togetherai",
        nombre: "Together AI",
        para: "Muchos modelos abiertos, en sus propios servidores.",
        variable: "TOGETHER_API_KEY",
        direccion: "https://api.together.ai/v1",
        saca: "https://api.together.ai/settings/api-keys",
        comprueba: Comprueba::ConLaLista,
        claude: None,
        codex: None,
        datos: dice(
            "En las cuentas nuevas no guarda lo que mandas, salvo que lo enciendas en sus ajustes.",
            "https://docs.together.ai/docs/administration/privacy",
            LEIDO,
        ),
    },
    Conocido {
        id: "fireworks-ai",
        nombre: "Fireworks AI",
        para: "Modelos abiertos, rápidos y a buen precio.",
        variable: "FIREWORKS_API_KEY",
        direccion: "https://api.fireworks.ai/inference/v1",
        saca: "https://app.fireworks.ai/settings/users/api-keys",
        comprueba: Comprueba::ConLaLista,
        claude: suya("https://api.fireworks.ai/inference", "glm-latest", ""),
        codex: suya("https://api.fireworks.ai/inference/v1", "glm-latest", ""),
        datos: dice(
            "Con los modelos abiertos no guarda lo que mandas, salvo que se lo permitas.",
            "https://docs.fireworks.ai/guides/security_compliance/data_handling",
            LEIDO,
        ),
    },
    Conocido {
        id: "ollama",
        nombre: "Ollama, en tu ordenador",
        para: "Modelos que corren aquí mismo y gratis. Los que acaban en «cloud», no.",
        variable: "",
        direccion: "http://127.0.0.1:11434/v1",
        saca: "https://ollama.com/download",
        comprueba: Comprueba::NoHaceFalta,
        claude: suya("http://127.0.0.1:11434", "", ""),
        codex: suya("http://127.0.0.1:11434/v1", "", ""),
        datos: None,
    },
    // Comprobado en lmstudio.ai/docs/developer el 1 de enero de 2027: habla como Claude y como OpenAI, sin clave.
    Conocido {
        id: "lmstudio",
        nombre: "LM Studio, en tu ordenador",
        para: "Modelos que corren aquí mismo y gratis. Enciende su servidor.",
        variable: "",
        direccion: "http://127.0.0.1:1234/v1",
        saca: "https://lmstudio.ai/download",
        comprueba: Comprueba::NoHaceFalta,
        claude: suya("http://127.0.0.1:1234", "", ""),
        codex: suya("http://127.0.0.1:1234/v1", "", ""),
        datos: None,
    },
];

pub fn conocido(id: &str) -> Option<&'static Conocido> {
    CONOCIDOS.iter().find(|uno| uno.id == id)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::claves::direccion::Direccion;

    #[test]
    fn a_todos_se_les_puede_llamar_y_no_hay_dos_iguales() {
        for (n, uno) in CONOCIDOS.iter().enumerate() {
            let suyas = [uno.claude, uno.codex].into_iter().flatten().map(|suya| suya.direccion).filter(|una| !una.is_empty());
            for direccion in suyas.chain([uno.direccion, uno.saca]) {
                assert!(Direccion::de(direccion).is_ok(), "{}: {direccion}", uno.id);
            }
            let otra_clave = |otro: &Conocido| uno.variable.is_empty() || otro.variable != uno.variable;
            assert!(CONOCIDOS[n + 1..].iter().all(|otro| otro.id != uno.id && otra_clave(otro)), "{}", uno.id);
        }
    }

    #[test]
    fn lo_que_se_dice_de_cada_uno_cabe_y_lleva_su_fuente() {
        for uno in &CONOCIDOS {
            assert!(uno.para.chars().count() <= 75, "{}: {}", uno.id, uno.para);
            let Some(datos) = uno.datos else { continue };
            assert!(datos.dice.ends_with('.') && datos.dice.chars().count() <= 140, "{}: {}", uno.id, datos.dice);
            assert!(datos.donde.starts_with("https://") && datos.cuando.contains("2026"), "{}", uno.id);
        }
    }

    #[test]
    fn solo_los_de_tu_ordenador_no_llevan_clave() {
        let sin: Vec<_> = CONOCIDOS.iter().filter(|uno| uno.comprueba == Comprueba::NoHaceFalta).map(|uno| uno.id).collect();
        assert_eq!(sin, ["ollama", "lmstudio"]);
        assert!(CONOCIDOS.iter().all(|uno| uno.variable.is_empty() == sin.contains(&uno.id)));
    }
}
