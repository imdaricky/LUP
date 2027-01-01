// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo se paga cada modelo, dicho antes de elegirlo. Si no se sabe seguro, «puede costar»: nunca «gratis» por si acaso.

use gpui_kit::App;

use super::conocidos::conocido;
use super::entorno::en_windows;
use super::tarifas::{Catalogo, Tarifas, es_gratis, precio};
use super::{Claves, LA_DE_WINDOWS, Puesto, precio_corto, solo_una};
use crate::ias::Ia;
use crate::idioma::t;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pago {
    /// Con el plan de la persona.
    Cuenta,
    Gratis,
    /// Por lo que se use: dólares por millón de fichas, lo que se manda y lo que escribe, si se sabe.
    PorUso(Option<(f64, f64)>),
    PuedeCostar,
}

impl Pago {
    pub fn dicho(self) -> String {
        match self {
            Self::Cuenta => t!("Tu cuenta").into(),
            Self::Gratis => t!("Gratis").into(),
            Self::PorUso(Some(precio)) if precio != (0., 0.) => t!("Por uso: {}", precio_corto(precio)),
            Self::PorUso(_) => t!("Pago por uso").into(),
            Self::PuedeCostar => t!("Puede costar").into(),
        }
    }
}

/// Cómo se paga y si corre en el ordenador de la persona.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coste {
    pub pago: Pago,
    pub en_casa: bool,
}

const fn fuera(pago: Pago) -> Coste {
    Coste { pago, en_casa: false }
}

/// Con una de estas en Windows, esa IA puede cobrar a la clave en vez de ir con la cuenta. Cuál usa no lo dice.
fn puede_ir_con_clave(ia: Ia, en_windows: impl Fn(&str) -> bool) -> bool {
    let suyas: &[&str] = match ia {
        Ia::Gemini => &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
        Ia::Grok => &["XAI_API_KEY"],
        _ => &[],
    };
    suyas.iter().any(|una| en_windows(una))
}

/// Con un proveedor de los puestos. `modelo`, como lo llama él.
fn con_el_puesto(puesto: &Puesto, modelo: &str, catalogo: &Catalogo) -> Coste {
    if puesto.en_tu_ordenador() {
        // Ollama también ofrece algunos que corren en sus servidores, con su cuenta. Y de uno puesto a mano no se sabe qué hay
        // detrás: puede ser un programa que reparte a otros que cobran.
        let en_casa = !modelo.ends_with("cloud");
        let seguro = en_casa && !puesto.cobra() && puesto.proveedor.conocido().is_some();
        return Coste { pago: if seguro { Pago::Gratis } else { Pago::PuedeCostar }, en_casa };
    }
    let id = puesto.proveedor.id.as_str();
    // Claude Code llama a algunos con una marca detrás.
    let modelo = modelo.split('[').next().unwrap_or(modelo);
    let cuesta = puesto.precio(modelo).or_else(|| precio(catalogo, id, modelo));
    fuera(if es_gratis(id, modelo, cuesta) { Pago::Gratis } else { Pago::PorUso(cuesta) })
}

fn coste(
    ia: Ia,
    clave_de: Option<&str>,
    modelo: Option<&str>,
    cobra: bool,
    puestos: &[Puesto],
    en_windows: impl Fn(&str) -> bool,
    catalogo: &Catalogo,
) -> Coste {
    match clave_de {
        Some(LA_DE_WINDOWS) => return fuera(Pago::PorUso(None)),
        Some(id) => {
            let suyo = puestos.iter().find(|puesto| puesto.proveedor.id == id);
            return suyo.map_or(fuera(Pago::PuedeCostar), |puesto| con_el_puesto(puesto, modelo.unwrap_or_default(), catalogo));
        }
        None if cobra => return fuera(Pago::PorUso(None)),
        None if ia != Ia::OpenCode => {
            return fuera(if puede_ir_con_clave(ia, en_windows) { Pago::PuedeCostar } else { Pago::Cuenta });
        }
        None => {}
    }
    let Some((id, suyo)) = modelo.and_then(|modelo| modelo.split_once('/')) else { return fuera(Pago::PuedeCostar) };
    if let Some(puesto) = solo_una::el_suyo(modelo, puestos) {
        return con_el_puesto(puesto, suyo, catalogo);
    }
    let cuesta = precio(catalogo, id, suyo);
    let con_clave_de_windows = || conocido(id).is_some_and(|uno| !uno.variable.is_empty() && en_windows(uno.variable));
    fuera(match cuesta {
        _ if es_gratis(id, suyo, cuesta) => Pago::Gratis,
        Some(_) if id == "opencode" => Pago::PorUso(cuesta),
        _ if con_clave_de_windows() => Pago::PorUso(cuesta),
        // OpenCode lo tiene conectado por su cuenta: puede ser un plan o puede ser una clave.
        _ => Pago::PuedeCostar,
    })
}

impl Claves {
    /// Lo que cuesta ir con ese modelo. `cobra` es que la IA ya ha dicho que lleva una clave en sus ajustes.
    pub fn coste(ia: Ia, clave_de: Option<&str>, modelo: Option<&str>, cobra: bool, cx: &App) -> Coste {
        coste(ia, clave_de, modelo, cobra, Self::puestos(cx), en_windows, &Tarifas::catalogo(cx))
    }
}

#[cfg(test)]
mod pruebas {
    use std::sync::Arc;

    use super::super::catalogo::Hallado;
    use super::super::lista::Suyo;
    use super::*;

    fn puesto(id: &str, tapada: Option<&str>, modelos: Vec<Suyo>) -> Puesto {
        Puesto { proveedor: conocido(id).unwrap().into(), tapada: tapada.map(Into::into), modelos: Arc::new(modelos) }
    }

    fn catalogo() -> Catalogo {
        let uno = |precios: &[(&str, (f64, f64))]| Hallado {
            precios: precios.iter().map(|(id, precio)| (id.to_string(), *precio)).collect(),
            ..Hallado::default()
        };
        [
            ("opencode", uno(&[("big-pickle", (0., 0.)), ("claude-opus-5-6", (5., 25.))])),
            ("github-copilot", uno(&[("gpt-6.3-astra", (0., 0.))])),
            ("anthropic", uno(&[("claude-opus-5-6", (5., 25.))])),
            ("groq", uno(&[("pan", (0.1, 0.2))])),
        ]
        .map(|(id, uno)| (id.to_string(), uno))
        .into()
    }

    #[test]
    fn cada_uno_dice_como_se_paga_y_gratis_solo_si_es_seguro() {
        let sin_pagar = Suyo { precio: Some((0., 0.)), ..Suyo::llamado("meta/llama:free") };
        let puestos = [
            puesto("openrouter", Some("••••1234"), vec![sin_pagar, Suyo { precio: Some((0.6, 2.2)), ..Suyo::llamado("z-ai/glm") }]),
            puesto("ollama", None, vec![]),
            puesto("anthropic", Some("••••5555"), vec![]),
        ];
        let de = |ia, clave_de, modelo| coste(ia, clave_de, modelo, false, &puestos, |una| una == "GROQ_API_KEY", &catalogo()).pago;
        for (ia, clave_de, modelo, pago) in [
            (Ia::Claude, None, Some("opus"), Pago::Cuenta),
            (Ia::Codex, None, None, Pago::Cuenta),
            (Ia::Claude, Some("anthropic"), Some("claude-opus-5-6[1m]"), Pago::PorUso(Some((5., 25.)))),
            (Ia::Claude, Some("anthropic"), Some("raro"), Pago::PorUso(None)),
            (Ia::Claude, Some(LA_DE_WINDOWS), None, Pago::PorUso(None)),
            (Ia::Claude, Some("quitado"), Some("x"), Pago::PuedeCostar),
            (Ia::OpenCode, None, Some("opencode/big-pickle"), Pago::Gratis),
            (Ia::OpenCode, None, Some("opencode/claude-opus-5-6"), Pago::PorUso(Some((5., 25.)))),
            (Ia::OpenCode, None, Some("opencode/recien-salido"), Pago::PuedeCostar),
            // Un plan de pago sale a cero en el catálogo, y gratis no es.
            (Ia::OpenCode, None, Some("github-copilot/gpt-6.3-astra"), Pago::PuedeCostar),
            (Ia::OpenCode, None, Some("openrouter/meta/llama:free"), Pago::Gratis),
            (Ia::OpenCode, None, Some("openrouter/z-ai/glm"), Pago::PorUso(Some((0.6, 2.2)))),
            (Ia::OpenCode, None, Some("groq/pan"), Pago::PorUso(Some((0.1, 0.2)))),
            (Ia::OpenCode, None, Some("mistral/pan"), Pago::PuedeCostar),
            (Ia::OpenCode, None, None, Pago::PuedeCostar),
        ] {
            assert_eq!(de(ia, clave_de, modelo), pago, "{ia:?} {clave_de:?} {modelo:?}");
        }
        assert_eq!(coste(Ia::Claude, None, None, true, &[], |_| false, &catalogo()).pago, Pago::PorUso(None), "lleva una clave en sus ajustes");
        // Con una clave suya en Windows, Gemini puede ir con ella.
        assert_eq!(coste(Ia::Gemini, None, None, false, &[], |una| una == "GEMINI_API_KEY", &catalogo()).pago, Pago::PuedeCostar);
        assert_eq!(coste(Ia::Gemini, None, None, false, &[], |_| false, &catalogo()).pago, Pago::Cuenta);
    }

    #[test]
    fn lo_de_tu_ordenador_es_gratis_salvo_lo_que_corre_en_otro() {
        let puestos = [puesto("ollama", None, vec![])];
        let de = |modelo| coste(Ia::OpenCode, None, Some(modelo), false, &puestos, |_| false, &catalogo());
        assert_eq!(de("ollama/qwen3:8b"), Coste { pago: Pago::Gratis, en_casa: true });
        assert_eq!(de("ollama/gpt-oss:120b-cloud"), Coste { pago: Pago::PuedeCostar, en_casa: false });
    }

    #[test]
    fn se_dice_en_dos_palabras() {
        let dicho = [Pago::Cuenta, Pago::Gratis, Pago::PorUso(Some((0.6, 2.2))), Pago::PorUso(None), Pago::PuedeCostar].map(Pago::dicho);
        assert_eq!(dicho, ["Tu cuenta", "Gratis", "Por uso: 0,60 $ y 2,20 $", "Pago por uso", "Puede costar"]);
        // Un cero de quien cobra no es «gratis».
        assert_eq!(Pago::PorUso(Some((0., 0.))).dicho(), "Pago por uso");
    }
}
