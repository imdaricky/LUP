// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuáles de los modelos de un proveedor se enseñan primero: algunos tienen cientos.

use super::conocidos::Suya;
use super::lista::{Suyo, precio_dicho};
use crate::ias::Ia;
use crate::motor::{Capacidades, DeSiempre, Modelo};

/// Los que se ven sin pedir más.
const A_LA_VISTA: usize = 8;

/// Con esto detrás, Claude Code sabe que en ese modelo cabe un millón de fichas. En su lista no lo lleva.
const DE_UN_MILLON: &str = "[1m]";

/// Los que ella hace mejor: Claude Code está pensado para los de Claude, y Codex, para los de OpenAI.
fn es_de_la_casa(ia: Ia, id: &str) -> bool {
    match ia {
        Ia::Claude => id.contains("claude"),
        Ia::Codex => id.contains("gpt") || id.contains("codex"),
        _ => false,
    }
}

/// «~anthropic/claude-sonnet-latest» no es un modelo, sino el último que haya: «Claude Sonnet (el último)».
fn el_ultimo(id: &str) -> Option<String> {
    let nombre = id.rsplit('/').next()?.strip_suffix("-latest")?;
    let palabra = |una: &str| match una {
        "gpt" | "glm" => una.to_uppercase(),
        _ => una.chars().take(1).flat_map(char::to_uppercase).chain(una.chars().skip(1)).collect(),
    };
    Some(format!("{} (el último)", nombre.split('-').map(palabra).collect::<Vec<_>>().join(" ")))
}

fn detalle(uno: &Suyo) -> String {
    let precio = uno.precio.map(precio_dicho);
    let no_guarda = uno.no_guarda.then(|| "No guarda nada".to_string());
    no_guarda.into_iter().chain(precio).collect::<Vec<_>>().join(". ")
}

/// Lo que esa IA sabe hacer yendo con ese proveedor: los modelos son los de él, y lo demás, lo suyo.
pub fn con_los_suyos(ia: Ia, suya: &Suya, modelos: &[Suyo], propias: &Capacidades) -> Capacidades {
    let el_de_siempre = if suya.modelo.is_empty() { modelos.first().map_or("", |uno| uno.id.as_str()) } else { suya.modelo };
    let sin_marca = el_de_siempre.trim_end_matches(DE_UN_MILLON);
    // Si está en su lista, con su nombre y su precio, pero llamándolo como hay que pedírselo.
    let sin_ver = || Suyo { nombre: el_ultimo(sin_marca).unwrap_or_else(|| sin_marca.into()), ..Suyo::llamado(sin_marca) };
    let primero = modelos.iter().find(|uno| uno.id == sin_marca).cloned().unwrap_or_else(sin_ver);
    let primero = Suyo { id: el_de_siempre.into(), ..primero };
    let otros = || modelos.iter().filter(|uno| uno.id != sin_marca);
    // Los que llevan algo detrás de los dos puntos son el mismo con otras condiciones.
    let buenos = || otros().filter(|uno| es_de_la_casa(ia, &uno.id) && !uno.id.contains(':'));
    let hay_buenos = buenos().next().is_some();
    let delante: Vec<&Suyo> = if hay_buenos { buenos().take(A_LA_VISTA).collect() } else { otros().take(A_LA_VISTA).collect() };
    let detras = otros().filter(|uno| !delante.iter().any(|otro| otro.id == uno.id));
    let modelo = |uno: &Suyo, antiguo| Modelo {
        valor: uno.id.clone(),
        nombre: uno.nombre.clone(),
        detalle: detalle(uno),
        esfuerzos: vec![],
        antiguo,
    };
    let todos = delante.iter().map(|uno| modelo(uno, false)).chain(detras.map(|uno| modelo(uno, true)));
    let hay_alguno = !el_de_siempre.is_empty();
    Capacidades {
        modelos: hay_alguno.then(|| modelo(&primero, false)).into_iter().chain(todos).collect(),
        de_siempre: hay_alguno.then(|| DeSiempre { modelo: el_de_siempre.into(), esfuerzo: None }),
        cobra: None,
        ..propias.clone()
    }
}

/// Los pequeños que hace cada uno para cosas como las del lobo. Un modelo baratísimo de hace dos años no está aquí: escribe
/// peor de lo que ahorra.
const PEQUENOS: [&str; 7] = ["haiku", "flash", "luna", "mini", "small", "lite", "nano"];

/// Para lo que hace el lobo: unos cuantos pequeños delante, en el orden en que los da el proveedor, que pone antes los
/// nuevos, y detrás los demás, de barato a caro. Dice cuántos van delante.
pub fn para_el_lobo(modelos: &[Suyo]) -> (Vec<&Suyo>, usize) {
    const DELANTE: usize = 4;
    let es_pequeno = |uno: &&Suyo| PEQUENOS.iter().any(|parte| uno.id.to_ascii_lowercase().contains(parte)) && !uno.id.contains(':');
    let mut todos: Vec<&Suyo> = modelos.iter().filter(es_pequeno).take(DELANTE).collect();
    let ya = todos.len();
    let mut detras: Vec<&Suyo> = modelos.iter().filter(|uno| !todos.iter().any(|otro| otro.id == uno.id)).collect();
    detras.sort_by(|uno, otro| uno.carestia().total_cmp(&otro.carestia()));
    todos.extend(detras);
    let delante = ya.max(DELANTE.min(todos.len()));
    (todos, delante)
}

/// Con más que estos a la vista no se elige: se busca.
const DEMASIADOS: usize = 40;

/// OpenCode los da todos seguidos, y con un proveedor de los grandes son cientos. De cada uno se dejan ver los primeros;
/// los demás, buscando. `None` si caben todos.
pub fn unos_cuantos<'a>(modelos: impl Iterator<Item = &'a str> + Clone) -> Option<Vec<bool>> {
    const DE_CADA_UNO: usize = 4;
    if modelos.clone().count() <= DEMASIADOS {
        return None;
    }
    let mut van: std::collections::HashMap<&str, usize> = Default::default();
    let se_ve = |modelo: &'a str| {
        let van = van.entry(modelo.split_once('/').map_or("", |(de, _)| de)).or_default();
        *van += 1;
        *van <= DE_CADA_UNO
    };
    Some(modelos.map(se_ve).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::claves::conocidos::conocido;

    fn suyos(ids: &[&str]) -> Vec<Suyo> {
        ids.iter().map(|id| Suyo::llamado(id)).collect()
    }

    fn a_la_vista(sabe: &Capacidades) -> Vec<String> {
        sabe.modelos.iter().filter(|uno| !uno.antiguo).map(|uno| uno.valor.clone()).collect()
    }

    #[test]
    fn con_cientos_se_ven_primero_los_que_mejor_le_van() {
        let lista = suyos(&["x/pan", "anthropic/claude-opus-5.6", "openai/gpt-6.3-astra", "anthropic/claude-haiku-5.5", "anthropic/claude-haiku-5.5:free"]);
        let suya = conocido("openrouter").unwrap().claude.unwrap();
        let sabe = con_los_suyos(Ia::Claude, &suya, &lista, &Capacidades::default());
        assert_eq!(a_la_vista(&sabe), ["~anthropic/claude-sonnet-latest", "anthropic/claude-opus-5.6", "anthropic/claude-haiku-5.5"]);
        assert_eq!(sabe.modelos.len(), 6, "los demás están detrás, no se pierden");
        assert_eq!(sabe.modelos[0].nombre, "Claude Sonnet (el último)");
        assert_eq!(sabe.de_siempre.unwrap().modelo, "~anthropic/claude-sonnet-latest");
        let suya = conocido("openrouter").unwrap().codex.unwrap();
        assert_eq!(a_la_vista(&con_los_suyos(Ia::Codex, &suya, &lista, &Capacidades::default()))[1..], ["openai/gpt-6.3-astra"]);
        assert_eq!(el_ultimo("~openai/gpt-sol-latest").as_deref(), Some("GPT Sol (el último)"));
        assert_eq!(el_ultimo("kimi-k3"), None);
    }

    #[test]
    fn el_de_siempre_no_sale_dos_veces_aunque_se_le_pida_con_su_marca() {
        let lista = [Suyo { nombre: "DeepSeek Flash".into(), precio: Some((0.1, 0.2)), ..Suyo::llamado("deepseek-flash") }, Suyo::llamado("deepseek-pro")];
        let suya = conocido("deepseek").unwrap().claude.unwrap();
        let sabe = con_los_suyos(Ia::Claude, &suya, &lista, &Capacidades::default());
        assert_eq!(a_la_vista(&sabe), ["deepseek-flash[1m]", "deepseek-pro"]);
        assert_eq!((sabe.modelos[0].nombre.as_str(), sabe.modelos[0].detalle.as_str()), ("DeepSeek Flash", "0,10 $ y 0,20 $ por millón de fichas"));
    }

    #[test]
    fn el_de_casa_va_con_lo_que_haya_bajado() {
        let suya = conocido("ollama").unwrap().claude.unwrap();
        let sabe = con_los_suyos(Ia::Claude, &suya, &suyos(&["qwen3:8b", "gemma4"]), &Capacidades::default());
        assert_eq!(a_la_vista(&sabe), ["qwen3:8b", "gemma4"]);
        assert_eq!(sabe.de_siempre.unwrap().modelo, "qwen3:8b");
        assert_eq!(con_los_suyos(Ia::Claude, &suya, &[], &Capacidades::default()), Capacidades::default());
    }

    #[test]
    fn con_cientos_en_opencode_se_ven_unos_cuantos_de_cada_proveedor() {
        let muchos: Vec<String> = (0..60).map(|n| format!("openrouter/x/{n}")).chain(["groq/pan".into(), "groq/hogaza".into()]).collect();
        let ven = unos_cuantos(muchos.iter().map(String::as_str)).unwrap();
        assert_eq!((ven.iter().filter(|si| **si).count(), ven[3], ven[4], ven[61]), (6, true, false, true));
        assert_eq!(unos_cuantos(["groq/pan", "groq/hogaza"].into_iter()), None);
    }

    #[test]
    fn al_lobo_se_le_ensenan_primero_los_pequenos() {
        let de = |id: &str, precio| Suyo { precio: Some(precio), ..Suyo::llamado(id) };
        let lista = [
            de("gpt-6.3-astra", (5., 20.)),
            de("viejo", (0.01, 0.01)),
            de("gpt-6-luna", (0.1, 0.5)),
            Suyo::llamado("sin-precio"),
            de("gemini-4-flash", (0.2, 0.6)),
            de("gpt-6-luna:free", (0., 0.)),
        ];
        let (todos, delante) = para_el_lobo(&lista);
        let ids: Vec<_> = todos.iter().map(|uno| uno.id.as_str()).collect();
        assert_eq!(ids, ["gpt-6-luna", "gemini-4-flash", "gpt-6-luna:free", "viejo", "gpt-6.3-astra", "sin-precio"]);
        assert_eq!(delante, 4);
        assert_eq!(para_el_lobo(&[]), (vec![], 0));
    }
}
