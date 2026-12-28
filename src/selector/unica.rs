//! La lista única: los modelos de todas las IA de este ordenador juntos, por quién los hace, y de cada uno por dónde va
//! y cómo se paga.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use gpui_kit::assets::IconName;

use super::{AvisoSelector, Cuenta, Fila, Grupo, para_que, puntuadas};
use crate::claves::Cobro;
use crate::cuentas::Paso;
use crate::ias::Ia;
use crate::modelos::{self, EL_DE_SIEMPRE, Uso};
use crate::motor::{Capacidades, Modelo};

/// Los que se ven de cada casa sin pedir más.
const A_LA_VISTA: usize = 5;

/// Los que corren aquí van juntos, los sirva el programa que los sirva.
const DE_AQUI: &str = "En tu ordenador";

/// Lo dice el nombre de Ollama. Sus modelos de aquí ya van aparte, y de los que quedan sería mentira.
fn sin_decir_donde(quien: &str) -> &str {
    quien.trim_end_matches(", en tu ordenador")
}

/// Una IA de este ordenador, con lo que se sabe de ella.
pub(super) struct Fuente {
    pub uso: Uso,
    pub sabe: Arc<Capacidades>,
    /// De quién son sus modelos, si va con la clave de otro.
    pub con_la_de: Option<String>,
    pub cuenta: Cuenta,
}

impl Fuente {
    fn ia(&self) -> Ia {
        self.uso.gusto.ia
    }
}

/// Lo que se está haciendo con la lista.
pub(super) struct Mira<'a> {
    /// A cuál se le cambia el modelo. Sin ninguna, lo que se elija se añade a las que ya hay.
    pub cambia: Option<Ia>,
    pub elegidas: &'a [Ia],
    pub pide: &'a str,
    /// Las casas de las que se han pedido todos.
    pub abiertas: &'a HashSet<String>,
}

impl Mira<'_> {
    /// Por ahora va uno de cada programa: de los que ya llevan el suyo en otro botón no se ofrece nada.
    fn ofrece(&self, ia: Ia) -> bool {
        self.cambia == Some(ia) || !self.elegidas.contains(&ia)
    }
}

struct Uno {
    fila: Fila,
    antiguo: bool,
}

#[derive(Default)]
struct Casa {
    nombre: String,
    unos: Vec<Uno>,
    /// Lo que no es un modelo, detrás de ellos.
    ademas: Vec<Fila>,
    notas: Vec<String>,
}

/// Cómo se llama quien da los modelos de una IA. Copilot da los de otros, y se entra con la cuenta de GitHub.
fn casa_de(ia: Ia) -> &'static str {
    match ia {
        Ia::Copilot => "GitHub Copilot",
        Ia::OpenCode => "OpenCode",
        _ => ia.ficha().de,
    }
}

/// En qué casa va un modelo de OpenCode y cómo se llama. Los de las grandes, con los que da el programa de cada una.
fn de_opencode(modelo: &Modelo) -> (String, String) {
    let (quien, cual) = modelos::quien_y_cual(Ia::OpenCode, &modelo.nombre);
    let id = modelo.valor.split_once('/').map_or("", |(id, _)| id);
    let quien = match id {
        "anthropic" => casa_de(Ia::Claude),
        "openai" => casa_de(Ia::Codex),
        "google" => casa_de(Ia::Gemini),
        "xai" => casa_de(Ia::Grok),
        "github-copilot" => casa_de(Ia::Copilot),
        "" => quien.unwrap_or(casa_de(Ia::OpenCode)),
        id => quien.unwrap_or(id),
    };
    (sin_decir_donde(quien).into(), cual.into())
}

/// Todos los que se pueden elegir, casa por casa: delante, la del que se lleva; al final, los de este ordenador.
/// Buscando, delante la que mejor case. `cobro` dice cómo se paga uno.
pub(super) fn casas(fuentes: &[Fuente], mira: &Mira, cobro: impl Fn(&Fuente, Option<&str>) -> Cobro) -> Vec<Grupo> {
    let mut casas: Vec<Casa> = vec![];
    let mut las_que_van: Vec<&Fuente> = fuentes.iter().filter(|fuente| mira.ofrece(fuente.ia())).collect();
    // OpenCode lleva los de muchos: con los de una casa que ya está, los suyos van detrás.
    las_que_van.sort_by_key(|fuente| fuente.ia() == Ia::OpenCode);
    for fuente in las_que_van {
        pon_los_de(fuente, mira, &cobro, &mut casas);
    }
    let lleva_el_marcado = |casa: &Casa| casa.unos.iter().any(|uno| uno.fila.renglon.marcado == Some(true));
    casas.sort_by_key(|casa| (!lleva_el_marcado(casa), casa.nombre == DE_AQUI));
    let mut vistas: Vec<(i32, Grupo)> = casas.into_iter().filter_map(|casa| a_la_vista(casa, mira)).collect();
    if !mira.pide.is_empty() {
        vistas.sort_by_key(|(puntos, _)| Reverse(*puntos));
    }
    vistas.into_iter().map(|(_, grupo)| grupo).collect()
}

/// Por qué faltan los de algunas, si faltan.
pub(super) fn no_salen(mira: &Mira) -> Option<String> {
    let faltan: Vec<&str> = mira.elegidas.iter().filter(|ia| !mira.ofrece(**ia)).map(|ia| ia.nombre()).collect();
    let (ultima, otras) = faltan.split_last()?;
    let quienes = if otras.is_empty() { ultima.to_string() } else { format!("{} y {ultima}", otras.join(", ")) };
    Some(format!("Los que van con {quienes} no salen: ya has elegido uno, y por ahora va uno por programa."))
}

fn la_casa<'a>(casas: &'a mut Vec<Casa>, nombre: &str) -> &'a mut Casa {
    let sitio = casas.iter().position(|casa| casa.nombre == nombre).unwrap_or_else(|| {
        casas.push(Casa { nombre: nombre.into(), ..Default::default() });
        casas.len() - 1
    });
    &mut casas[sitio]
}

/// Añade a cada casa lo que da esta IA.
fn pon_los_de(fuente: &Fuente, mira: &Mira, cobro: &impl Fn(&Fuente, Option<&str>) -> Cobro, casas: &mut Vec<Casa>) {
    let (ia, nombre, sabe) = (fuente.ia(), fuente.ia().nombre(), &fuente.sabe);
    let suya = fuente.con_la_de.as_deref().map_or_else(|| casa_de(ia), sin_decir_donde);
    let (marcado, es_la_que_cambia) = (fuente.uso.marcado(sabe), mira.cambia == Some(ia));
    let mut pon = |quien: &str, cual: &str, icono: IconName, detalle: String, valor: Option<String>, antiguo: bool, paga: Cobro| {
        let marcada = es_la_que_cambia && marcado == valor;
        let es = valor.clone().or_else(|| modelos::cual_es_el_de_siempre(sabe));
        let pide = AvisoSelector::Modelo(fuente.uso.con_modelo(valor, sabe));
        let fila = Fila::nueva(icono, cual.to_string(), detalle, Some(pide)).marcada(marcada).con_valor(paga.dicho()).que_es(es);
        la_casa(casas, if paga == Cobro::EnCasa { DE_AQUI } else { quien }).unos.push(Uno { fila, antiguo });
    };

    let sin_saber = sabe.modelos.is_empty();
    let suyo = modelos::el_de_siempre(sabe);
    // Sin haber entrado y sin saber qué tiene, lo que toca es entrar.
    if suyo.is_none() && (es_la_que_cambia || !(sin_saber && fuente.cuenta.falta_entrar)) {
        let detalle = modelos::lo_de_siempre(sabe).unwrap_or_else(|| format!("El que use {nombre} si no se le dice otro"));
        let cual = sabe.de_siempre.as_ref().map(|suyo| suyo.modelo.as_str());
        pon(suya, &modelos::el_de_siempre_de(ia), IconName::Pin, detalle, None, false, cobro(fuente, cual));
    }
    // Claude llama «default» al que recomienda hoy, que ya está en la lista con su nombre.
    let otros = sabe.modelos.iter().filter(|modelo| modelo.valor != "default" && Some(*modelo) != suyo);
    let mut hay_gratis = None;
    for modelo in suyo.into_iter().chain(otros) {
        let es_el_de_siempre = Some(modelo) == suyo;
        let (quien, cual) = match (ia, &fuente.con_la_de) {
            (Ia::OpenCode, None) => de_opencode(modelo),
            _ => (suya.to_string(), modelo.nombre.clone()),
        };
        let (icono, para) = para_que(&modelo.detalle);
        let va = if es_el_de_siempre { format!("{EL_DE_SIEMPRE} con {nombre}") } else { format!("Con {nombre}") };
        let detalle = if para.is_empty() { va } else { format!("{va}. {para}") };
        let icono = if es_el_de_siempre { IconName::Pin } else { icono };
        let paga = cobro(fuente, Some(&modelo.valor));
        if paga == Cobro::Gratis {
            hay_gratis = Some(quien.clone());
        }
        let valor = (!es_el_de_siempre).then(|| modelo.valor.clone());
        pon(&quien, &cual, icono, detalle, valor, modelo.antiguo && !es_el_de_siempre, paga);
    }
    if let Some(quien) = hay_gratis {
        let dicho = "Los gratis lo son por un tiempo, y algunos usan lo que les mandas para mejorar.";
        la_casa(casas, &quien).notas.push(dicho.into());
    }

    if fuente.cuenta.falta_entrar {
        let pide = AvisoSelector::Conecta(Some(ia), Some(Paso::Entra));
        let fila = Fila::nueva(IconName::Bot, format!("Entrar en {nombre}"), "Con tu cuenta, para ver sus modelos", Some(pide));
        la_casa(casas, suya).ademas.push(fila.con_valor("Entrar"));
    } else if fuente.cuenta.nueva && es_la_que_cambia {
        let pide = AvisoSelector::Conecta(Some(ia), Some(Paso::PonAlDia));
        let fila = Fila::nueva(IconName::Download, format!("Hay un {nombre} más nuevo"), "Puede traer modelos nuevos", Some(pide));
        la_casa(casas, suya).ademas.push(fila.con_valor("Poner al día"));
    }
    let se_ofrece_preguntar = sin_saber && fuente.cuenta.por_preguntar && !fuente.cuenta.falta_entrar && !fuente.cuenta.preguntando;
    if se_ofrece_preguntar {
        let (nombre, pide) = (format!("Ver los modelos de {nombre}"), AvisoSelector::Pregunta(ia));
        la_casa(casas, suya).ademas.push(Fila::nueva(IconName::Ellipsis, nombre, "Se abre un momento para que los diga", Some(pide)));
    }
    let nota = match (sin_saber, ia) {
        (true, _) if fuente.cuenta.falta_entrar || se_ofrece_preguntar => None,
        (true, _) if fuente.cuenta.preguntando => Some(format!("Preguntando a {nombre} qué modelos tiene…")),
        (true, _) => Some(format!("{nombre} aún no ha dicho qué modelos tiene.")),
        (false, Ia::Antigravity) => Some(format!("Cuáles da {nombre} lo decide Google, según tu plan.")),
        (false, _) => None,
    };
    if let Some(nota) = nota {
        la_casa(casas, suya).notas.push(nota);
    }
}

/// Lo que se ve de una casa y cuánto casa con lo que se busca. `None` si nada.
fn a_la_vista(casa: Casa, mira: &Mira) -> Option<(i32, Grupo)> {
    let Casa { nombre, unos, ademas, notas } = casa;
    if !mira.pide.is_empty() {
        let filas = unos.into_iter().map(|uno| uno.fila).chain(ademas).collect();
        let casan = puntuadas(filas, mira.pide, &nombre);
        let mejor = casan.first()?.0;
        return Some((mejor, Grupo { nombre, filas: casan.into_iter().map(|(_, fila)| fila).collect(), nota: None }));
    }
    let (todos, mut van, mut faltan) = (mira.abiertas.contains(&nombre), 0, 0);
    let mut filas: Vec<Fila> = vec![];
    for Uno { fila, antiguo } in unos {
        let cabe = !antiguo && van < A_LA_VISTA;
        if todos || cabe || fila.renglon.marcado == Some(true) {
            van += 1;
            filas.push(fila);
        } else {
            faltan += 1;
        }
    }
    if faltan > 0 {
        let dicho = if nombre == DE_AQUI { "Más en tu ordenador".into() } else { format!("Más de {nombre}") };
        let mas = Fila::nueva(IconName::Ellipsis, dicho, "También se pueden buscar", None);
        filas.push(mas.con_valor(faltan.to_string()));
    }
    filas.extend(ademas);
    let nota = (!notas.is_empty()).then(|| notas.join(" "));
    (!filas.is_empty()).then_some((0, Grupo { nombre, filas, nota }))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::guardado::Gusto;
    use crate::motor::DeSiempre;
    use crate::selector::pruebas::se_ve;
    use crate::selector::{Senas, con_sus_senas, el_de_salida, por_cual_va};

    /// El nombre del renglón por el que se va.
    fn va_por(vistos: &[Grupo], en: &Senas, buscando: bool) -> Option<String> {
        por_cual_va(vistos, Some(en), buscando).map(|en| con_sus_senas(vistos).nth(en).unwrap().1.renglon.nombre.to_string())
    }

    fn el_que_se_llama(vistos: &[Grupo], nombre: &str) -> Senas {
        con_sus_senas(vistos).find(|(_, fila)| fila.renglon.nombre == nombre).unwrap().0
    }

    fn modelo(valor: &str, nombre: &str) -> Modelo {
        Modelo { valor: valor.into(), nombre: nombre.into(), ..Default::default() }
    }

    fn fuente(ia: Ia, de_siempre: &str, modelos: &[(&str, &str)]) -> Fuente {
        let sabe = Capacidades {
            modelos: modelos.iter().map(|(valor, nombre)| modelo(valor, nombre)).collect(),
            de_siempre: (!de_siempre.is_empty()).then(|| DeSiempre { modelo: de_siempre.into(), esfuerzo: None }),
            ..Default::default()
        };
        Fuente { uso: Uso::sin_empezar(Gusto::de_serie(ia)), sabe: Arc::new(sabe), con_la_de: None, cuenta: Cuenta::default() }
    }

    fn con(fuente: Fuente, modelo: &str) -> Fuente {
        let gusto = Gusto { modelo: Some(modelo.into()), ..fuente.uso.gusto.clone() };
        Fuente { uso: Uso::sin_empezar(gusto), ..fuente }
    }

    fn claude() -> Fuente {
        fuente(Ia::Claude, "opus", &[("default", "Default"), ("opus", "Opus 5.6"), ("haiku", "Haiku 5.5")])
    }

    fn codex() -> Fuente {
        fuente(Ia::Codex, "gpt-6", &[("gpt-6", "GPT 6"), ("gpt-6-mini", "GPT 6 Mini")])
    }

    /// Unos con el nombre como lo da OpenCode de verdad, y otro como lo dan los de mentira.
    fn opencode() -> Fuente {
        fuente(Ia::OpenCode, "opencode/big-pickle", &[
            ("opencode/big-pickle", "OpenCode Zen / Big Pickle"),
            ("deepseek/deepseek-flash", "DeepSeek/DeepSeek V4.1 Flash"),
            ("anthropic/claude-opus-5-6", "Anthropic / Claude Opus 5.6"),
            ("openrouter/z-ai/glm-5", "OpenRouter / Z.ai: GLM 5"),
            ("ollama/qwen3", "Ollama / Qwen 3"),
        ])
    }

    fn paga(fuente: &Fuente, modelo: Option<&str>) -> Cobro {
        match modelo.and_then(|modelo| modelo.split_once('/')) {
            _ if fuente.uso.gusto.clave_de.is_some() => Cobro::PorUso,
            Some(("opencode", _)) => Cobro::Gratis,
            Some(("ollama", cual)) if cual.ends_with("cloud") => Cobro::PuedeCobrar,
            Some(("ollama", _)) => Cobro::EnCasa,
            Some(_) => Cobro::PorUso,
            None if fuente.sabe.modelos.is_empty() => Cobro::NoSeSabe,
            None => Cobro::Cuenta,
        }
    }

    fn mira<'a>(cambia: Option<Ia>, elegidas: &'a [Ia], pide: &'a str, abiertas: &'a HashSet<String>) -> Mira<'a> {
        Mira { cambia, elegidas, pide, abiertas }
    }

    /// Cambiando el de esa, que es la única elegida.
    fn cambiando(ia: Ia, fuentes: &[Fuente], pide: &str) -> Vec<Grupo> {
        casas(fuentes, &mira(Some(ia), &[ia], pide, &HashSet::new()), paga)
    }

    #[test]
    fn salen_todos_juntos_por_quien_los_hace_y_con_como_se_paga() {
        let vistos = cambiando(Ia::Claude, &[claude(), codex(), opencode()], "");
        assert_eq!(se_ve(&vistos), [
            "Anthropic: Opus 5.6* (Tu cuenta), Haiku 5.5 (Tu cuenta), Claude Opus 5.6 (Por uso)",
            "OpenAI: GPT 6 (Tu cuenta), GPT 6 Mini (Tu cuenta)",
            "OpenCode Zen: Big Pickle (Gratis)",
            "DeepSeek: DeepSeek V4.1 Flash (Por uso)",
            "OpenRouter: Z.ai: GLM 5 (Por uso)",
            "En tu ordenador: Qwen 3",
        ]);
        // Por dónde va cada uno: el mismo modelo puede ir con el plan o con una clave.
        let detalles: Vec<&str> = vistos[0].filas.iter().map(|fila| fila.renglon.detalle.as_ref()).collect();
        assert_eq!(detalles, ["El de siempre con Claude", "Con Claude", "Con OpenCode"]);
        assert!(vistos[2].nota.as_deref().unwrap().contains("para mejorar"), "de los gratis se dice lo que cuestan");
    }

    #[test]
    fn elegir_uno_dice_con_que_ia_va() {
        let vistos = cambiando(Ia::Claude, &[claude(), opencode()], "deepseek");
        let Some(AvisoSelector::Modelo(gusto)) = &vistos[0].filas[0].pide else { panic!() };
        assert_eq!((gusto.ia, gusto.modelo.as_deref()), (Ia::OpenCode, Some("deepseek/deepseek-flash")));
        // El de siempre de otra no se le pide por su nombre: si mañana es otro, será el otro.
        let vistos = cambiando(Ia::Claude, &[claude(), codex()], "gpt 6");
        assert_eq!(vistos[0].filas[0].pide, Some(AvisoSelector::Modelo(Gusto::de_serie(Ia::Codex))));
    }

    #[test]
    fn delante_va_la_casa_del_que_se_lleva() {
        let vistos = cambiando(Ia::OpenCode, &[claude(), codex(), con(opencode(), "deepseek/deepseek-flash")], "");
        let nombres: Vec<&str> = vistos.iter().map(|grupo| grupo.nombre.as_str()).collect();
        assert_eq!(nombres, ["DeepSeek", "Anthropic", "OpenAI", "OpenCode Zen", "OpenRouter", "En tu ordenador"]);
        assert_eq!(se_ve(&vistos)[0], "DeepSeek: DeepSeek V4.1 Flash* (Por uso)");
        // Lo elegido en las que no se están cambiando no se marca: aquí solo se cambia una.
        let marcados = vistos.iter().flat_map(|grupo| &grupo.filas).filter(|fila| fila.renglon.marcado == Some(true)).count();
        assert_eq!(marcados, 1);
    }

    #[test]
    fn se_busca_por_el_modelo_por_quien_lo_hace_y_por_el_programa() {
        let fuentes = [claude(), codex(), opencode()];
        let busca = |pide| se_ve(&cambiando(Ia::Claude, &fuentes, pide));
        assert_eq!(busca("opus"), ["Anthropic: Opus 5.6* (Tu cuenta), Claude Opus 5.6 (Por uso)"]);
        assert_eq!(busca("openai"), ["OpenAI: GPT 6 (Tu cuenta), GPT 6 Mini (Tu cuenta)"]);
        assert_eq!(busca("codex"), ["OpenAI: GPT 6 (Tu cuenta), GPT 6 Mini (Tu cuenta)"]);
        // De quién y cuál, en cualquier orden.
        assert_eq!(busca("glm openrouter"), ["OpenRouter: Z.ai: GLM 5 (Por uso)"]);
        // Delante va la casa del que mejor casa, y no la del que se lleva.
        assert_eq!(busca("flash")[0], "DeepSeek: DeepSeek V4.1 Flash (Por uso)");
        assert!(busca("no está").is_empty());
    }

    #[test]
    fn de_cada_casa_se_ven_unos_pocos_y_los_demas_se_piden_casa_por_casa() {
        let muchos: Vec<(String, String)> = (0..9).map(|n| (format!("openrouter/m{n}"), format!("OpenRouter / M{n}"))).collect();
        let muchos: Vec<(&str, &str)> = muchos.iter().map(|(valor, nombre)| (valor.as_str(), nombre.as_str())).collect();
        let fuentes = [claude(), con(fuente(Ia::OpenCode, "", &muchos), "openrouter/m8")];
        let de = |abiertas: &HashSet<String>| {
            let vistos = casas(&fuentes, &mira(Some(Ia::OpenCode), &[Ia::OpenCode], "", abiertas), paga);
            se_ve(&vistos).into_iter().find(|linea| linea.starts_with("OpenRouter")).unwrap().replace(" (Por uso)", "")
        };
        // El que se lleva no se esconde.
        assert_eq!(de(&HashSet::new()), "OpenRouter: M0, M1, M2, M3, M4, M8*, Más de OpenRouter (3)");
        assert_eq!(de(&HashSet::from(["Anthropic".into()])), de(&HashSet::new()));
        assert_eq!(de(&HashSet::from(["OpenRouter".into()])), "OpenRouter: M0, M1, M2, M3, M4, M5, M6, M7, M8*");
        assert_eq!(se_ve(&cambiando(Ia::Claude, &fuentes, "m7")), ["OpenRouter: M7 (Por uso)"], "buscando salen todos");
        let de_aqui: Vec<(String, String)> = (0..7).map(|n| (format!("ollama/m{n}"), format!("Ollama / m{n}"))).collect();
        let de_aqui: Vec<(&str, &str)> = de_aqui.iter().map(|(valor, nombre)| (valor.as_str(), nombre.as_str())).collect();
        let vistos = se_ve(&cambiando(Ia::Claude, &[claude(), fuente(Ia::OpenCode, "ollama/m0", &de_aqui)], ""));
        assert_eq!(vistos[1], "En tu ordenador: m0, m1, m2, m3, m4, Más en tu ordenador (2)");
        // Los de antes no se ven aunque quepan.
        let mut con_viejo = claude();
        Arc::make_mut(&mut con_viejo.sabe).modelos.push(Modelo { antiguo: true, ..modelo("claude-opus-5", "Opus 5") });
        let vistos = cambiando(Ia::Claude, &[con_viejo], "");
        assert_eq!(se_ve(&vistos), ["Anthropic: Opus 5.6* (Tu cuenta), Haiku 5.5 (Tu cuenta), Más de Anthropic (1)"]);
        assert_eq!(vistos[0].filas[2].pide, None);
    }

    #[test]
    fn de_la_que_aun_no_ha_dicho_nada_se_puede_elegir_el_suyo() {
        let nada = |ia, cuenta| Fuente { cuenta, ..fuente(ia, "", &[]) };
        let vistos = cambiando(Ia::Claude, &[claude(), nada(Ia::Codex, Cuenta { preguntando: true, ..Default::default() })], "");
        assert_eq!(se_ve(&vistos)[1], "OpenAI: Codex, el de siempre", "cómo se paga aún no lo ha dicho");
        assert_eq!(vistos[1].nota.as_deref(), Some("Preguntando a Codex qué modelos tiene…"));
        assert_eq!(cambiando(Ia::Claude, &[nada(Ia::Codex, Cuenta::default())], "")[0].nota.as_deref(), Some("Codex aún no ha dicho qué modelos tiene."));
        // Sin haber entrado, lo que toca es entrar.
        let fuera = Cuenta { falta_entrar: true, preguntando: true, ..Default::default() };
        let vistos = cambiando(Ia::Claude, &[claude(), nada(Ia::Codex, fuera)], "");
        assert_eq!((se_ve(&vistos)[1].as_str(), &vistos[1].nota), ("OpenAI: Entrar en Codex (Entrar)", &None));
        assert_eq!(vistos[1].filas[0].pide, Some(AvisoSelector::Conecta(Some(Ia::Codex), Some(Paso::Entra))));
        // La que se lleva sale marcada aunque falte entrar.
        assert_eq!(se_ve(&cambiando(Ia::Codex, &[nada(Ia::Codex, fuera)], ""))[0], "OpenAI: Codex, el de siempre*, Entrar en Codex (Entrar)");
        // Si no se sabe si se ha entrado, no se le pregunta sin permiso: se ofrece.
        let sin_preguntar = Cuenta { por_preguntar: true, ..Default::default() };
        let vistos = cambiando(Ia::Claude, &[claude(), nada(Ia::Copilot, sin_preguntar)], "");
        assert_eq!((se_ve(&vistos)[1].as_str(), &vistos[1].nota), ("GitHub Copilot: Copilot, el de siempre, Ver los modelos de Copilot", &None));
        assert_eq!(vistos[1].filas[1].pide, Some(AvisoSelector::Pregunta(Ia::Copilot)));
        // Preguntándole ya, o si ya los ha dicho, no.
        let vistos = cambiando(Ia::Claude, &[nada(Ia::Copilot, Cuenta { preguntando: true, ..sin_preguntar })], "");
        assert_eq!(se_ve(&vistos), ["GitHub Copilot: Copilot, el de siempre"]);
        let vistos = cambiando(Ia::Claude, &[Fuente { cuenta: sin_preguntar, ..codex() }], "");
        assert_eq!(se_ve(&vistos), ["OpenAI: GPT 6 (Tu cuenta), GPT 6 Mini (Tu cuenta)"]);
    }

    #[test]
    fn el_renglon_por_el_que_se_va_es_el_mismo_aunque_lleguen_otros_por_encima() {
        let nada = |ia| fuente(ia, "", &[]);
        let antes = cambiando(Ia::Claude, &[claude(), nada(Ia::Codex), opencode()], "");
        let despues = cambiando(Ia::Claude, &[claude(), codex(), opencode()], "");
        let deepseek = el_que_se_llama(&antes, "DeepSeek V4.1 Flash");
        let puesto = |vistos: &[Grupo]| por_cual_va(vistos, Some(&deepseek), false).unwrap();
        assert_eq!(puesto(&despues), puesto(&antes) + 1, "Codex ha dicho uno más");
        assert_eq!(va_por(&despues, &deepseek, false).as_deref(), Some("DeepSeek V4.1 Flash"));
        // El suyo de siempre es el mismo antes y después de decir cuál es.
        let el_de_codex = el_que_se_llama(&antes, "Codex, el de siempre");
        assert_eq!(va_por(&despues, &el_de_codex, false).as_deref(), Some("GPT 6"));
        // Y uno cualquiera lo sigue siendo aunque resulte ser el de siempre, o deje de serlo.
        let con_otro = |de_siempre: &str| {
            let mut otro = opencode();
            Arc::make_mut(&mut otro.sabe).de_siempre = (!de_siempre.is_empty()).then(|| DeSiempre { modelo: de_siempre.into(), esfuerzo: None });
            cambiando(Ia::Claude, &[claude(), otro], "")
        };
        for (uno, otro) in [("", "deepseek/deepseek-flash"), ("deepseek/deepseek-flash", "opencode/big-pickle")] {
            let deepseek = el_que_se_llama(&con_otro(uno), "DeepSeek V4.1 Flash");
            assert_eq!(va_por(&con_otro(otro), &deepseek, false).as_deref(), Some("DeepSeek V4.1 Flash"));
        }
        // Si ya no está, Intro no elige ninguno en su lugar.
        for buscando in [true, false] {
            assert_eq!(va_por(&cambiando(Ia::Claude, &[claude(), codex()], ""), &deepseek, buscando), None);
        }
    }

    #[test]
    fn buscando_se_queda_en_el_que_salio_primero_aunque_llegue_otro_que_case_mejor() {
        let mini = fuente(Ia::Codex, "", &[("gpt-6-flash-mini", "GPT 6 Flash Mini")]);
        let antes = cambiando(Ia::Claude, &[claude(), mini], "flash");
        let elegido = el_de_salida(&antes, true, true).unwrap();
        let mini = fuente(Ia::Codex, "", &[("gpt-6-flash-mini", "GPT 6 Flash Mini")]);
        let grok = fuente(Ia::Grok, "", &[("flash", "Flash")]);
        let despues = cambiando(Ia::Claude, &[claude(), mini, grok], "flash");
        assert_eq!(despues[0].filas[0].renglon.nombre, "Flash");
        assert_eq!(va_por(&despues, &elegido, true).as_deref(), Some("GPT 6 Flash Mini"));
        // Lo que se ofrece cuando no hay ninguno no se queda: en cuanto llega uno, va delante.
        let nadie = [super::super::si_no_esta(false, vec![super::super::usar_tu_clave()], None)];
        assert_eq!(el_de_salida(&nadie, true, true), None);
    }

    #[test]
    fn sin_haberse_movido_intro_elige_el_que_se_veia_aunque_se_vaya_a_otro_sitio() {
        let anadiendo = |fuentes: &[Fuente]| casas(fuentes, &mira(None, &[Ia::Claude], "", &HashSet::new()), paga);
        let con_el_de_casa = || {
            let mut suyo = opencode();
            Arc::make_mut(&mut suyo.sabe).de_siempre = Some(DeSiempre { modelo: "ollama/qwen3".into(), esfuerzo: None });
            suyo
        };
        let (antes, despues) = (anadiendo(&[fuente(Ia::OpenCode, "", &[])]), anadiendo(&[con_el_de_casa()]));
        assert_eq!(se_ve(&antes), ["OpenCode: OpenCode, el de siempre"]);
        assert_eq!(se_ve(&despues).last().unwrap(), "En tu ordenador: Qwen 3", "el suyo se ha ido al final");
        let en = el_de_salida(&antes, false, false);
        let va = por_cual_va(&despues, en.as_ref(), false).map(|en| con_sus_senas(&despues).nth(en).unwrap().1.renglon.nombre.to_string());
        assert_eq!(va.as_deref(), Some("Qwen 3"));
        // Cambiando uno se empieza en el que se lleva. Si aún no ha llegado, se espera, y al llegar se va a él.
        let en_deepseek = || con(opencode(), "deepseek/deepseek-flash");
        let ya = cambiando(Ia::OpenCode, &[claude(), en_deepseek()], "");
        assert_eq!(va_por(&ya, &el_de_salida(&ya, false, true).unwrap(), false).as_deref(), Some("DeepSeek V4.1 Flash"));
        let sin_llegar = cambiando(Ia::OpenCode, &[claude(), con(fuente(Ia::OpenCode, "", &[]), "deepseek/deepseek-flash")], "");
        assert_eq!(el_de_salida(&sin_llegar, false, true), None);
    }

    #[test]
    fn de_ollama_los_que_no_corren_aqui_no_se_dicen_de_este_ordenador() {
        let fuentes = [claude(), fuente(Ia::OpenCode, "", &[
            ("ollama/qwen3", "Ollama, en tu ordenador / qwen3"),
            ("ollama/glm-5:cloud", "Ollama, en tu ordenador / glm-5:cloud"),
        ])];
        let vistos = se_ve(&cambiando(Ia::Claude, &fuentes, ""));
        assert!(vistos.contains(&"Ollama: glm-5:cloud (Puede cobrar)".to_string()), "{vistos:?}");
        assert_eq!(vistos.last().unwrap(), "En tu ordenador: qwen3");
    }

    #[test]
    fn que_hay_una_version_nueva_solo_se_dice_de_la_que_se_cambia() {
        let nueva = |una: Fuente| Fuente { cuenta: Cuenta { nueva: true, ..Default::default() }, ..una };
        let vistos = cambiando(Ia::Claude, &[nueva(claude()), nueva(codex())], "");
        assert!(se_ve(&vistos)[0].ends_with("Hay un Claude más nuevo (Poner al día)"));
        assert!(!se_ve(&vistos)[1].contains("más nuevo"));
    }

    #[test]
    fn con_la_clave_de_otro_sus_modelos_van_en_la_casa_de_ese_otro() {
        let mut con_clave = fuente(Ia::Claude, "~sonnet", &[("~sonnet", "Claude Sonnet (el último)"), ("z-ai/glm", "GLM 5")]);
        con_clave.uso.gusto.clave_de = Some("openrouter".into());
        con_clave.con_la_de = Some("OpenRouter".into());
        let vistos = cambiando(Ia::Claude, &[con_clave], "");
        assert_eq!(se_ve(&vistos), ["OpenRouter: Claude Sonnet (el último)* (Por uso), GLM 5 (Por uso)"]);
    }

    #[test]
    fn para_anadir_no_salen_los_de_las_que_ya_estan_y_se_dice() {
        let (fuentes, abiertas) = ([claude(), codex(), opencode()], HashSet::new());
        let anade = mira(None, &[Ia::Claude, Ia::Codex], "", &abiertas);
        let vistos = casas(&fuentes, &anade, paga);
        // Los de Claude por OpenCode sí: van con otro programa.
        assert!(se_ve(&vistos).contains(&"Anthropic: Claude Opus 5.6 (Por uso)".to_string()));
        assert!(!se_ve(&vistos).iter().any(|linea| linea.starts_with("OpenAI")));
        assert!(no_salen(&anade).unwrap().starts_with("Los que van con Claude y Codex no salen"));
        // Con una sola, cambiarla no quita nada.
        assert_eq!(no_salen(&mira(Some(Ia::Claude), &[Ia::Claude], "", &abiertas)), None);
        assert!(no_salen(&mira(Some(Ia::Claude), &[Ia::Claude, Ia::Codex], "", &abiertas)).unwrap().contains("con Codex no"));
    }
}
