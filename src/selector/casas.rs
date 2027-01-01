// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo se enseñan los modelos de todas las IA: juntos los de cada marca, los del ordenador aparte y, de lo que hay de sobra,
//! un renglón que lo abre. Buscando salen los que casan, estén donde estén.

use std::cmp::Reverse;
use std::collections::HashSet;

use gpui_kit::assets::IconName;

use super::todos::Uno;
use super::{AvisoSelector, Fila, Grupo};
use crate::claves::Pago;
use crate::flotante::{encaja, llano};
use crate::idioma::t;
use crate::logos::Casa;

/// Un grupo de los que se abren.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Monton {
    De(Casa),
    EnCasa,
}

/// Los de la marca con la que se va, los de las demás que no cuestan más, y los del ordenador.
const DE_LA_SUYA: usize = 8;
const DE_LAS_DEMAS: usize = 3;
/// Más renglones que estos ni se leen ni se pintan a tiempo: se busca.
const CABEN: usize = 60;

impl Monton {
    fn de(uno: &Uno) -> Self {
        if uno.coste.en_casa { Self::EnCasa } else { Self::De(uno.casa) }
    }

    fn nombre(self) -> &'static str {
        match self {
            Self::EnCasa => t!("En tu ordenador"),
            // No se sabe de quién son, o de uno de esos que solo hacen un par.
            Self::De(casa) => casa.nombre().unwrap_or(t!("De otros")),
        }
    }

    pub fn logo(self) -> Option<Casa> {
        match self {
            Self::De(casa) if casa.con_dibujo() => Some(casa),
            _ => None,
        }
    }

    fn grupo(self, filas: Vec<Fila>) -> Grupo {
        Grupo { nombre: self.nombre().into(), monton: Some(self), filas, nota: None }
    }
}

/// `al_elegir` dice qué pide cada uno: no es lo mismo cambiar de modelo que de IA.
fn fila(uno: &Uno, al_elegir: &dyn Fn(&Uno) -> AvisoSelector) -> Fila {
    let icono = match uno.icono {
        IconName::Box if uno.coste.en_casa => IconName::Monitor,
        IconName::Box if uno.coste.pago == Pago::Gratis => IconName::Gift,
        otro => otro,
    };
    let fila = Fila::nueva(icono, uno.nombre.clone(), uno.detalle.clone(), Some(al_elegir(uno)));
    fila.marcada(uno.marcado).con_valor(uno.coste.pago.dicho())
}

/// Cada montón, en el orden en que han salido.
fn por_montones<'a>(unos: impl Iterator<Item = &'a Uno>) -> Vec<(Monton, Vec<&'a Uno>)> {
    let mut montones: Vec<(Monton, Vec<&Uno>)> = vec![];
    for uno in unos {
        let cual = Monton::de(uno);
        match montones.iter_mut().find(|(monton, _)| *monton == cual) {
            Some((_, suyos)) => suyos.push(uno),
            None => montones.push((cual, vec![uno])),
        }
    }
    montones
}

/// No cuesta más de lo que ya se paga.
fn sin_sorpresas(uno: &Uno) -> bool {
    matches!(uno.coste.pago, Pago::Cuenta | Pago::Gratis)
}

/// Los que se ven de un montón sin abrirlo. El mismo modelo por otro camino no sale dos veces.
fn a_la_vista<'a>(monton: Monton, suyos: &[&'a Uno], primero: bool) -> Vec<&'a Uno> {
    let caben = if primero || monton == Monton::EnCasa { DE_LA_SUYA } else { DE_LAS_DEMAS };
    let con_la_suya = primero && suyos.iter().any(|uno| uno.suyo);
    let mut ya = HashSet::new();
    let mut van = 0;
    let se_ve = |uno: &&&Uno| {
        let toca = !uno.antiguo && if con_la_suya { uno.suyo } else { sin_sorpresas(uno) || monton == Monton::EnCasa };
        // El que se lleva está siempre, aunque sea de los de antes.
        let va = uno.marcado || (toca && van < caben && !ya.contains(&uno.a_secas()));
        if va {
            van += 1;
            ya.insert(uno.a_secas());
        }
        va
    };
    suyos.iter().filter(se_ve).copied().collect()
}

/// Lo que se ve sin buscar nada: primero la marca del que se lleva, luego las que se pueden usar sin pagar más, los del
/// ordenador y, en un renglón cada una, las demás.
pub fn sin_buscar(unos: &[Uno], abiertos: &HashSet<Monton>, al_elegir: &dyn Fn(&Uno) -> AvisoSelector) -> Vec<Grupo> {
    let el_suyo = unos.iter().find(|uno| uno.marcado).map(Monton::de);
    let mut montones = por_montones(unos.iter());
    let puesto = |(monton, suyos): &(Monton, Vec<&Uno>)| match monton {
        _ if Some(*monton) == el_suyo => 0,
        Monton::EnCasa => 4,
        // «De otros» no es ninguna: detrás de las que sí.
        Monton::De(Casa::Otra) => 3,
        _ if suyos.iter().any(|uno| uno.coste.pago == Pago::Cuenta) => 1,
        _ => 2,
    };
    montones.sort_by_key(puesto);
    let (mut grupos, mut en_casa, mut plegados) = (vec![], None, vec![]);
    for (monton, suyos) in &montones {
        let vistos = a_la_vista(*monton, suyos, Some(*monton) == el_suyo);
        let abierto = abiertos.contains(monton);
        if vistos.is_empty() && !abierto {
            plegados.push(plegado(*monton, suyos));
            continue;
        }
        // Al abrirlo, los que ya se veían no se mueven.
        let detras: Vec<&Uno> = suyos.iter().filter(|uno| !vistos.contains(uno)).copied().collect();
        let caben = CABEN.saturating_sub(vistos.len());
        let mut filas: Vec<Fila> = vistos.iter().map(|uno| fila(uno, al_elegir)).collect();
        let mut nota = None;
        if abierto {
            filas.extend(detras.iter().take(caben).map(|uno| fila(uno, al_elegir)));
            nota = detras.len().checked_sub(caben).filter(|faltan| *faltan > 0).map(quedan);
        } else if !detras.is_empty() {
            let mas = Fila::nueva(IconName::Ellipsis, t!("Más {}", de_cual(*monton)), de_que_van(&detras), None);
            filas.push(mas.con_valor(detras.len().to_string()).que_abre(*monton));
        }
        let grupo = Grupo { nota, ..monton.grupo(filas) };
        if *monton == Monton::EnCasa && Some(*monton) != el_suyo { en_casa = Some(grupo) } else { grupos.push(grupo) }
    }
    if !plegados.is_empty() {
        let nombre = if grupos.is_empty() { t!("Por marcas") } else { t!("Más marcas") };
        grupos.push(Grupo { nombre: nombre.into(), monton: None, filas: plegados, nota: None });
    }
    grupos.extend(en_casa);
    grupos
}

fn de_cual(monton: Monton) -> String {
    match monton {
        Monton::EnCasa => t!("de tu ordenador").into(),
        Monton::De(Casa::Otra) => t!("de otros").into(),
        Monton::De(_) => t!("de {}", monton.nombre()),
    }
}

/// Una marca entera en un renglón: con cuántos y con qué dos, para saber si merece la pena abrirla.
fn plegado(monton: Monton, suyos: &[&Uno]) -> Fila {
    let nombre = if monton == Monton::De(Casa::Otra) { t!("Las demás") } else { monton.nombre() };
    Fila::nueva(IconName::ChevronRight, nombre, de_que_van(suyos), None).con_valor(suyos.len().to_string()).que_abre(monton)
}

/// «GLM 5.3, GLM 5.3 Flash…»: los primeros, sin repetir.
fn de_que_van(unos: &[&Uno]) -> String {
    const DICHOS: usize = 3;
    let mut ya = HashSet::new();
    let distintos: Vec<&str> = unos.iter().filter(|uno| ya.insert(uno.a_secas())).map(|uno| uno.nombre.as_str()).collect();
    let y_mas = if distintos.len() > DICHOS { "…" } else { "" };
    format!("{}{y_mas}", distintos[..distintos.len().min(DICHOS)].join(", "))
}

fn quedan(cuantos: usize) -> String {
    match cuantos {
        1 => t!("Hay uno más. Escribe algo más para encontrarlo.").into(),
        _ => t!("Hay {cuantos} más. Escribe algo más para encontrarlos."),
    }
}

/// Los que casan con lo escrito: por su nombre, su marca, su programa o cómo se pagan. Si ninguno lo lleva tal cual, los que
/// tengan esas letras en orden: «h4» es Haiku 4.5.
pub fn buscando(unos: &[Uno], pide: &str, al_elegir: &dyn Fn(&Uno) -> AvisoSelector) -> Vec<Grupo> {
    let palabras: Vec<String> = llano(pide).split_whitespace().map(String::from).collect();
    let mut casan: Vec<(i32, &Uno)> = unos.iter().filter(|uno| uno.lleva(&palabras)).map(|uno| (puntos(uno, &palabras), uno)).collect();
    if casan.is_empty() {
        let suelto = |uno: &'_ Uno| encaja(pide, &uno.nombre).map(|casa| casa.puntos + largo(uno));
        let suelto = |uno| Some((suelto(uno)?, uno));
        casan = unos.iter().filter_map(suelto).collect();
    }
    // A igualdad, el que se lleva, y luego los que no cuestan más.
    casan.sort_by_key(|(puntos, uno)| (Reverse(*puntos), !uno.suyo, !sin_sorpresas(uno)));
    let sobran = casan.len().saturating_sub(CABEN);
    casan.truncate(CABEN);
    let montones = por_montones(casan.iter().map(|(_, uno)| *uno));
    let con_sus_letras = |uno: &Uno| {
        let mut fila = fila(uno, al_elegir);
        let mut letras: Vec<_> = match palabras.iter().filter(|palabra| llano(&uno.nombre).contains(palabra.as_str())).collect::<Vec<_>>() {
            enteras if !enteras.is_empty() => enteras.iter().filter_map(|palabra| encaja(palabra, &uno.nombre)).flat_map(|casa| casa.letras).collect(),
            _ => encaja(pide, &uno.nombre).map(|casa| casa.letras).unwrap_or_default(),
        };
        // Dos palabras pueden caer en el mismo sitio, y los trozos no se pueden pisar.
        letras.sort_by_key(|trozo| trozo.start);
        letras.dedup_by(|este, antes| este.start < antes.end);
        fila.renglon.letras = letras;
        fila
    };
    let mut grupos: Vec<Grupo> = montones.into_iter().map(|(monton, suyos)| monton.grupo(suyos.into_iter().map(con_sus_letras).collect())).collect();
    if let (Some(ultimo), true) = (grupos.last_mut(), sobran > 0) {
        ultimo.nota = Some(quedan(sobran));
    }
    grupos
}

/// Lo que se pierde por tener el nombre largo se devuelve: a igualdad manda el orden de la lista, que pone antes los nuevos.
fn largo(uno: &Uno) -> i32 {
    uno.nombre.chars().count() as i32
}

/// Más, cuanto más de lo escrito esté en su nombre. Lo que está en otra parte no resta.
fn puntos(uno: &Uno, palabras: &[String]) -> i32 {
    let nombre = llano(&uno.nombre);
    let suyas = palabras.iter().filter(|palabra| nombre.contains(palabra.as_str()));
    suyas.filter_map(|palabra| encaja(palabra, &uno.nombre)).map(|casa| casa.puntos + largo(uno)).sum()
}

/// Lo que se cuenta de los precios, si sale alguno.
pub fn de_los_precios(grupos: &[Grupo]) -> Option<String> {
    let con_precio = |fila: &Fila| fila.renglon.valor.contains('$');
    let hay = grupos.iter().flat_map(|grupo| &grupo.filas).any(con_precio);
    hay.then(|| t!("Los precios son por millón de fichas: lo que se le manda y lo que escribe.").into())
}

#[cfg(test)]
mod pruebas {
    use super::super::todos::pruebas::{fuente, junta_de_mentira, modelo};
    use super::*;
    use crate::ias::Ia;

    fn pide(uno: &Uno) -> AvisoSelector {
        if uno.suyo { AvisoSelector::Modelo(uno.gusto.clone()) } else { AvisoSelector::Otro(uno.gusto.clone()) }
    }

    fn se_ve(grupos: &[Grupo]) -> Vec<String> {
        let fila = |fila: &Fila| {
            let marca = if fila.renglon.marcado == Some(true) { "*" } else { "" };
            let cuantos = fila.abre.map(|_| format!(" ({})", fila.renglon.valor)).unwrap_or_default();
            format!("{}{marca}{cuantos}", fila.renglon.nombre)
        };
        grupos.iter().map(|grupo| format!("{}: {}", grupo.nombre, grupo.filas.iter().map(fila).collect::<Vec<_>>().join(", "))).collect()
    }

    fn unos() -> Vec<Uno> {
        let viejo = crate::motor::Modelo { antiguo: true, ..modelo("claude-opus-5", "Opus 5") };
        let claude = vec![modelo("opus", "Opus 5.6"), modelo("haiku", "Haiku 5.5"), viejo];
        let copilot = vec![modelo("gpt-6.3-astra", "GPT-6.3 Astra"), modelo("claude-opus-5.6", "Claude Opus 5.6")];
        let opencode = vec![
            modelo("opencode/big-pickle", "OpenCode Zen/Big Pickle"),
            modelo("openrouter/z-ai/glm-5", "OpenRouter/GLM 5"),
            modelo("openrouter/z-ai/glm-5-flash", "OpenRouter/GLM 5 Flash"),
            modelo("openrouter/openai/gpt-6.3-astra", "OpenRouter/GPT-6.3 Astra"),
            modelo("ollama/qwen3:8b", "Ollama/qwen3:8b"),
        ];
        junta_de_mentira(
            &[fuente(Ia::Claude, None, true, claude), fuente(Ia::Copilot, None, false, copilot), fuente(Ia::OpenCode, None, false, opencode)],
            false,
        )
    }

    #[test]
    fn primero_la_marca_del_que_se_lleva_y_lo_que_cuesta_mas_plegado() {
        let (unos, mut abiertos) = (unos(), HashSet::new());
        let ve = |abiertos: &_| se_ve(&sin_buscar(&unos, abiertos, &pide));
        assert_eq!(ve(&abiertos), [
            "Anthropic: Opus 5.6*, Haiku 5.5, Más de Anthropic (2)",
            "OpenAI: GPT-6.3 Astra, Más de OpenAI (1)",
            "De otros: Big Pickle",
            "Más marcas: Z.ai (2)",
            "En tu ordenador: qwen3:8b",
        ]);
        abiertos.extend([Monton::De(Casa::Anthropic), Monton::De(Casa::Zai)]);
        let vistos = ve(&abiertos);
        // El mismo por Copilot, que también lo tiene, está detrás.
        assert_eq!(vistos[0], "Anthropic: Opus 5.6*, Haiku 5.5, Opus 5, Claude Opus 5.6");
        assert!(vistos.contains(&"Z.ai: GLM 5, GLM 5 Flash".to_string()), "{vistos:?}");
    }

    #[test]
    fn se_busca_por_modelo_por_marca_por_programa_y_por_como_se_paga() {
        let unos = unos();
        let busca = |escrito| se_ve(&buscando(&unos, escrito, &pide));
        assert_eq!(busca("opus"), ["Anthropic: Opus 5.6*, Opus 5, Claude Opus 5.6"]);
        assert_eq!(busca("z.ai"), ["Z.ai: GLM 5, GLM 5 Flash"]);
        assert_eq!(busca("copilot"), ["OpenAI: GPT-6.3 Astra", "Anthropic: Claude Opus 5.6"]);
        assert_eq!(busca("gratis"), ["De otros: Big Pickle", "En tu ordenador: qwen3:8b"]);
        assert_eq!(busca("astra openrouter"), ["OpenAI: GPT-6.3 Astra"]);
        assert_eq!(busca("gpt63"), ["OpenAI: GPT-6.3 Astra, GPT-6.3 Astra"]);
        // Sin ninguno que lo lleve tal cual, con las letras en orden.
        assert_eq!(busca("hk5"), ["Anthropic: Haiku 5.5"]);
        assert!(busca("no hay tal").is_empty());
    }

    #[test]
    fn elegir_uno_de_otra_ia_no_es_lo_mismo_que_cambiar_de_modelo() {
        let unos = unos();
        let pedidos: Vec<_> = buscando(&unos, "astra", &pide).into_iter().flat_map(|grupo| grupo.filas).map(|fila| fila.pide).collect();
        // Antes el que va con la cuenta que el que cobra.
        assert!(matches!(&pedidos[0], Some(AvisoSelector::Otro(gusto)) if gusto.ia == Ia::Copilot), "{pedidos:?}");
        assert!(matches!(&pedidos[1], Some(AvisoSelector::Otro(gusto)) if gusto.ia == Ia::OpenCode));
        assert!(matches!(&buscando(&unos, "haiku", &pide)[0].filas[0].pide, Some(AvisoSelector::Modelo(_))));
    }

    #[test]
    fn con_cientos_ni_se_pintan_todos_ni_se_tarda() {
        let muchos = (0..3000).map(|n| modelo(&format!("openrouter/z-ai/glm-{n}"), &format!("OpenRouter/GLM {n}"))).collect();
        let fuentes = [fuente(Ia::Claude, None, true, vec![modelo("opus", "Opus 5.6")]), fuente(Ia::OpenCode, None, false, muchos)];
        let unos = junta_de_mentira(&fuentes, false);
        let antes = std::time::Instant::now();
        let vistos = buscando(&unos, "glm", &pide);
        assert_eq!(vistos[0].filas.len(), CABEN);
        assert_eq!(vistos[0].nota.as_deref(), Some("Hay 2940 más. Escribe algo más para encontrarlos."));
        let abiertos = HashSet::from([Monton::De(Casa::Zai)]);
        assert_eq!(sin_buscar(&unos, &abiertos, &pide)[1].filas.len(), CABEN);
        // Sin optimizar, y con las demás pruebas a la vez: lo justo para notar si alguien lo hace al cuadrado.
        assert!(antes.elapsed().as_secs() < 2, "{:?}", antes.elapsed());
    }
}
