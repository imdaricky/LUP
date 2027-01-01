// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que cuesta y lo que cabe en cada modelo según el catálogo, en memoria: se mira al pintar.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui_kit::{App, AppContext as _, BorrowAppContext as _, Global};

use super::catalogo::{self, Hallado};
use crate::guardado;

pub type Catalogo = BTreeMap<String, Hallado>;

#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
enum Pedido {
    #[default]
    Nada,
    /// El que hubiera guardado, sea de cuando sea.
    DelDisco,
    AlDia,
}

#[derive(Default)]
pub struct Tarifas {
    hay: Arc<Catalogo>,
    pedido: Pedido,
}

impl Global for Tarifas {}

impl Tarifas {
    /// Lo que hubiera guardado, sin salir a internet.
    pub fn recuerda(cx: &mut App) {
        Self::trae(Pedido::DelDisco, cx);
    }

    /// Se va a mirar la lista de modelos: si el guardado es viejo, se trae otro. No se manda nada de la persona.
    pub fn pide(cx: &mut App) {
        Self::trae(Pedido::AlDia, cx);
    }

    fn trae(como: Pedido, cx: &mut App) {
        // Sin tocarlo: quien esté pendiente de esto vuelve a pedirlo cada vez que se toca.
        let antes = cx.try_global::<Self>().map(|tarifas| tarifas.pedido).unwrap_or_default();
        if antes >= como {
            return;
        }
        cx.default_global::<Self>().pedido = como;
        let lee = cx.background_spawn(async move {
            match como {
                Pedido::AlDia => catalogo::trae(&guardado::sitio()),
                _ => Ok(catalogo::el_guardado(&guardado::sitio())),
            }
        });
        cx.spawn(async move |cx| {
            let hay = lee.await;
            cx.update(|cx| {
                cx.update_global(|tarifas: &mut Self, _| match hay {
                    Ok(hay) if !hay.is_empty() => tarifas.hay = Arc::new(hay.into_iter().map(|uno| (uno.proveedor.id.clone(), uno)).collect()),
                    Ok(_) => {}
                    // Sin internet se prueba otra vez la próxima.
                    Err(_) => tarifas.pedido = antes,
                });
            });
        })
        .detach();
    }

    pub fn catalogo(cx: &App) -> Arc<Catalogo> {
        cx.try_global::<Self>().map(|tarifas| tarifas.hay.clone()).unwrap_or_default()
    }
}

/// Cuánto cuesta uno de los modelos de un proveedor, si el catálogo lo dice.
pub fn precio(catalogo: &Catalogo, proveedor: &str, modelo: &str) -> Option<(f64, f64)> {
    catalogo.get(proveedor)?.precios.get(modelo).copied()
}

/// Lo más que OpenCode le deja llenar a uno de Claude, aunque quepa un millón: desde su versión 2.6.0, del mes pasado.
/// Con las de antes vale el millón, y lo dice ella al acabar cada mensaje.
const TOPE_DE_CLAUDE_EN_OPENCODE: u64 = 432_000;

/// Cuántas fichas caben en un modelo de OpenCode, que los llama «proveedor/modelo».
pub fn cabe_en_opencode(catalogo: &Catalogo, modelo: &str) -> Option<u64> {
    let (proveedor, suyo) = modelo.split_once('/')?;
    let cabe = *catalogo.get(proveedor)?.sitios.get(suyo)?;
    Some(if suyo.contains("claude") { cabe.min(TOPE_DE_CLAUDE_EN_OPENCODE) } else { cabe })
}

/// Solo cuando es seguro. En el catálogo, cero también es lo que pone en los planes de pago, donde cada mensaje no cuesta
/// pero el plan sí.
pub fn es_gratis(proveedor: &str, modelo: &str, precio: Option<(f64, f64)>) -> bool {
    let cero = precio == Some((0., 0.));
    match proveedor {
        "opencode" => cero,
        "openrouter" => cero && modelo.ends_with(":free"),
        _ => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn gratis_solo_si_es_seguro() {
        assert!(es_gratis("opencode", "big-pickle", Some((0., 0.))));
        assert!(es_gratis("openrouter", "meta/llama-5-70b:free", Some((0., 0.))));
        // Sin precio no se sabe, y un plan de pago también pone cero.
        assert!(!es_gratis("opencode", "big-pickle", None));
        assert!(!es_gratis("github-copilot", "gpt-6.3-astra", Some((0., 0.))));
        assert!(!es_gratis("zai-coding-plan", "glm-5.4", Some((0., 0.))));
        assert!(!es_gratis("openrouter", "meta/llama-5-70b", Some((0., 0.))));
        assert!(!es_gratis("openrouter", "meta/llama-5-70b:free", Some((0., 0.1))));
    }

    #[test]
    fn a_los_de_claude_opencode_no_les_deja_llenar_el_millon() {
        let sitios = [("anthropic/claude-opus-5.6", 1_000_000), ("anthropic/claude-haiku-4.5", 200_000), ("openai/gpt-6.3-astra", 1_050_000)];
        let openrouter = Hallado { sitios: sitios.map(|(id, cabe)| (id.to_string(), cabe)).into(), ..Hallado::default() };
        let catalogo = Catalogo::from([("openrouter".to_string(), openrouter)]);
        let cabe = |modelo| cabe_en_opencode(&catalogo, modelo);
        assert_eq!(cabe("openrouter/anthropic/claude-opus-5.6"), Some(432_000));
        assert_eq!(cabe("openrouter/anthropic/claude-haiku-4.5"), Some(200_000), "donde cabe menos, cabe menos");
        assert_eq!(cabe("openrouter/openai/gpt-6.3-astra"), Some(1_050_000));
        assert_eq!((cabe("openrouter/otro"), cabe("ollama/pan")), (None, None));
    }

    #[test]
    fn el_precio_es_el_de_quien_lo_sirve() {
        let uno = |precio| Hallado { precios: [("glm".to_string(), precio)].into(), ..Hallado::default() };
        let catalogo = Catalogo::from([("zai".to_string(), uno((1., 2.))), ("groq".to_string(), uno((3., 4.)))]);
        assert_eq!((precio(&catalogo, "groq", "glm"), precio(&catalogo, "groq", "pan"), precio(&catalogo, "x", "glm")), (Some((3., 4.)), None, None));
    }
}
