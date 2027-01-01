// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los modelos de todas las IA en una sola lista: cada uno con quien lo hace, con qué programa se usa y cómo se paga.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::App;
use gpui_kit::assets::IconName;

use super::{con_que_nombre, para_que};
use crate::claves::{Claves, Coste, Pago, trae_los_suyos};
use crate::cuentas::{Cuentas, Situacion};
use crate::flotante::llano;
use crate::guardado::Gusto;
use crate::ias::{Ia, Instaladas};
use crate::idioma::t;
use crate::listas::Listas;
use crate::logos::Casa;
use crate::modelos::{self, Uso};
use crate::motor::{Capacidades, Modelo};

/// Una manera de llegar a unos cuantos modelos: una IA, con su cuenta o con una clave.
pub struct Fuente {
    pub uso: Uso,
    pub sabe: Arc<Capacidades>,
    /// Ha dicho que lleva una clave en sus ajustes.
    pub cobra: bool,
    /// Es con la que se va ahora.
    pub suya: bool,
    pub estado: Estado,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Estado {
    #[default]
    Bien,
    FaltaEntrar,
    /// Se le está preguntando ahora mismo qué modelos tiene.
    Preguntando,
}

/// Un modelo, con una manera de usarlo.
#[derive(Debug, Clone, PartialEq)]
pub struct Uno {
    pub gusto: Gusto,
    pub icono: IconName,
    pub nombre: String,
    pub casa: Casa,
    pub coste: Coste,
    /// Para qué es, con qué programa y de quién.
    pub detalle: String,
    pub marcado: bool,
    /// De la misma IA y pagado con lo mismo: se cambia sin tocar nada más.
    pub suyo: bool,
    pub antiguo: bool,
    /// Lo que se mira al buscar, ya sin acentos.
    busca: String,
}

impl Uno {
    /// Si lo escrito está en él tal cual: cada palabra, en su nombre, su marca, su programa o cómo se paga.
    pub fn lleva(&self, palabras: &[String]) -> bool {
        palabras.iter().all(|palabra| self.busca.contains(palabra.as_str()))
    }

    /// El mismo modelo se llama «Opus 5.6» en un sitio y «Claude Opus 5.6» en otro.
    pub fn a_secas(&self) -> String {
        let nombre = llano(&self.nombre);
        nombre.trim_start_matches("claude ").chars().filter(|letra| letra.is_alphanumeric()).collect()
    }
}

/// De dónde se sacan: la que se lleva, la primera; las demás instaladas con su cuenta; y las claves, por el programa que mejor
/// va con cada una. Con OpenCode van todas; sin él, las que sepan hablar como Claude Code o como Codex.
fn de_donde(va: Option<&Gusto>, hay: &[Ia], con_clave: impl Fn(Ia) -> Vec<String>) -> Vec<(Ia, Option<String>)> {
    let mut salen: Vec<(Ia, Option<String>)> = va.map(|va| (va.ia, va.clave_de.clone())).into_iter().collect();
    let mut pon = |una: (Ia, Option<String>)| {
        if !salen.contains(&una) {
            salen.push(una);
        }
    };
    hay.iter().filter(|ia| ia.conversa()).for_each(|ia| pon((*ia, None)));
    let con_opencode = hay.contains(&Ia::OpenCode);
    let mut ya: Vec<String> = vec![];
    for (ia, la_suya) in [(Ia::Claude, "anthropic"), (Ia::Codex, "openai")] {
        for id in con_clave(ia).into_iter().filter(|_| hay.contains(&ia)) {
            let toca = id == la_suya || (!con_opencode && !trae_los_suyos_de_otra(&id) && !ya.contains(&id));
            if toca {
                pon((ia, Some(id.clone())));
                ya.push(id);
            }
        }
    }
    salen
}

/// La clave de la casa de una IA solo se usa con ella. La de Windows, solo si se ha elegido.
fn trae_los_suyos_de_otra(id: &str) -> bool {
    !trae_los_suyos(Some(id))
}

/// Las fuentes de ahora mismo. Sin `va`, ninguna es la que se lleva.
pub fn fuentes(va: Option<&Uso>, carpeta: &Path, cx: &App) -> Vec<Fuente> {
    let propias = |ia| Listas::de(ia, carpeta, cx).unwrap_or_default();
    let con_clave = |ia| Claves::formas(ia, &propias(ia), cx).into_iter().filter_map(|forma| forma.clave_de).collect();
    let salen = de_donde(va.map(|va| &va.gusto), &Instaladas::cuales(cx), con_clave);
    let fuente = |(n, (ia, clave_de)): (usize, (Ia, Option<String>))| {
        let suya = n == 0 && va.is_some();
        let estado = if clave_de.is_none() && Cuentas::como_esta(ia, cx) == Situacion::FaltaEntrar {
            Estado::FaltaEntrar
        } else if Listas::preguntando(ia, carpeta, cx) {
            Estado::Preguntando
        } else {
            Estado::Bien
        };
        let propias = propias(ia);
        let cobra = clave_de.is_none() && propias.cobra == Some(true);
        let sabe = Claves::sabe(ia, clave_de.as_deref(), propias, cx);
        let uso = match va {
            Some(va) if suya => va.clone(),
            // La misma IA pagada con otra cosa: lo que se le ha dicho que piense sigue en pie.
            Some(va) if va.gusto.ia == ia => Uso::sin_empezar(Gusto { clave_de, modelo: None, ..va.gusto.clone() }),
            _ => Uso::sin_empezar(Gusto { clave_de, ..Gusto::de_serie(ia) }),
        };
        Fuente { uso, sabe, cobra, suya, estado }
    };
    salen.into_iter().enumerate().map(fuente).collect()
}

/// Cómo se llama el proveedor con ese id, si es de los puestos.
pub fn el_de(id: &str, cx: &App) -> Option<String> {
    Claves::de(id, cx).map(|puesto| puesto.proveedor.nombre.clone())
}

/// Lo que hace falta para contar cada modelo.
pub struct Cuenta<'a> {
    pub coste: &'a dyn Fn(Ia, Option<&str>, Option<&str>, bool) -> Coste,
    pub proveedor: &'a dyn Fn(&str) -> Option<String>,
    /// En un chat, con otra IA se sigue en otro hilo.
    pub en_un_chat: bool,
}

/// Todos, en el orden de las fuentes. Lo que ya se puede usar con el programa de quien lo hace no sale además por OpenCode.
pub fn junta(fuentes: &[Fuente], cuenta: &Cuenta) -> Vec<Uno> {
    let con_lo_suyo: Vec<&str> = fuentes.iter().filter_map(|fuente| fuente.uso.gusto.clave_de.as_deref()).collect();
    fuentes.iter().flat_map(|fuente| los_de(fuente, &con_lo_suyo, cuenta)).collect()
}

fn los_de(fuente: &Fuente, con_lo_suyo: &[&str], cuenta: &Cuenta) -> Vec<Uno> {
    let (uso, sabe) = (&fuente.uso, &*fuente.sabe);
    let ia = uso.gusto.ia;
    let no_se_puede = !fuente.suya && fuente.estado == Estado::FaltaEntrar;
    if no_se_puede {
        return vec![];
    }
    let marcado = fuente.suya.then(|| uso.marcado(sabe));
    let suyo = modelos::el_de_siempre(sabe);
    let uno = |modelo: Option<&Modelo>, nombre: String, para: String, valor: Option<String>| {
        let (proveedor, nombre) = con_su_proveedor(ia, modelo, nombre);
        let se_pide = modelo.map(|modelo| como_en_el_catalogo(ia, modelo));
        let coste = (cuenta.coste)(ia, uso.gusto.clave_de.as_deref(), se_pide.as_deref(), fuente.cobra);
        let con = con_que(fuente, proveedor.as_deref(), cuenta);
        let detalle = junta_frases([con.clone(), sin_precio(&para)]);
        let casa = modelo.map_or(Casa::de(ia, None), |modelo| de_quien(ia, uso.gusto.clave_de.as_deref(), modelo, &nombre));
        let nombre = sin_la_marca(nombre, casa);
        let compacto: String = nombre.chars().filter(|letra| letra.is_alphanumeric()).collect();
        let marca = casa.nombre().unwrap_or_default();
        let pago = coste.pago.dicho();
        let otro_nombre = match coste.pago {
            _ if coste.en_casa => t!("en tu ordenador"),
            Pago::Cuenta => t!("suscripción plan"),
            _ => "",
        };
        let busca = llano(&format!("{nombre} {compacto} {marca} {} {con} {para} {pago} {otro_nombre}", ia.nombre()));
        let icono = match modelo.map_or(IconName::Box, |modelo| para_que(&modelo.detalle).0) {
            IconName::Box if valor.is_none() && fuente.suya => IconName::Pin,
            otro => otro,
        };
        Uno {
            icono,
            marcado: marcado.as_ref() == Some(&valor),
            gusto: uso.con_modelo(valor, sabe),
            suyo: fuente.suya,
            antiguo: modelo.is_some_and(|modelo| modelo.antiguo),
            nombre,
            casa,
            coste,
            detalle,
            busca,
        }
    };
    let (nombre, para) = con_que_nombre(suyo, ia, sabe);
    let para = match fuente.estado {
        Estado::Preguntando if sabe.modelos.is_empty() => t!("Preguntándole qué modelos tiene…").into(),
        _ => para,
    };
    // De las demás, el de siempre sin nombre solo sale si no se sabe ninguno.
    let primero = (fuente.suya || suyo.is_some() || sabe.modelos.is_empty()).then(|| uno(suyo, nombre, para, None));
    // Claude llama «default» al que recomienda hoy, que ya está en la lista con su nombre.
    let otros = sabe.modelos.iter().filter(|modelo| modelo.valor != "default" && Some(*modelo) != suyo);
    let por_otro_lado = |modelo: &&Modelo| {
        let proveedor = modelo.valor.split_once('/').map(|(quien, _)| quien);
        ia == Ia::OpenCode && !fuente.suya && proveedor.is_some_and(|quien| con_lo_suyo.contains(&quien))
    };
    let otros = otros.filter(|modelo| !por_otro_lado(modelo));
    let otros = otros.map(|modelo| uno(Some(modelo), modelo.nombre.clone(), para_que(&modelo.detalle).1.into(), Some(modelo.valor.clone())));
    primero.into_iter().chain(otros).collect()
}

/// OpenCode los llama «OpenRouter/DeepSeek V3»: de quién y cuál.
fn con_su_proveedor(ia: Ia, modelo: Option<&Modelo>, nombre: String) -> (Option<String>, String) {
    if ia != Ia::OpenCode || modelo.is_none() {
        return (None, nombre);
    }
    match nombre.split_once('/') {
        Some((proveedor, suyo)) if !suyo.is_empty() => (Some(proveedor.into()), suyo.into()),
        _ => (None, nombre),
    }
}

/// «Z.ai: GLM 5.4» → «GLM 5.4»: la marca ya está encima. Si no se conoce, es lo único que la dice.
fn sin_la_marca(nombre: String, casa: Casa) -> String {
    match nombre.split_once(": ") {
        Some((_, suyo)) if casa.nombre().is_some() && !suyo.trim().is_empty() => suyo.trim().into(),
        _ => nombre,
    }
}

fn de_quien(ia: Ia, clave_de: Option<&str>, modelo: &Modelo, nombre: &str) -> Casa {
    let por_el_nombre = || Casa::del_modelo(nombre).unwrap_or(Casa::Otra);
    let servido = |modelo: &str| Some(Casa::del_servido(modelo)).filter(|casa| *casa != Casa::Otra);
    match modelo.valor.split_once('/') {
        Some((quien, suyo)) if ia == Ia::OpenCode => {
            // Lo que sirve quien hace los suyos, aunque el nombre no diga nada.
            let de_la_firma = || servido(&format!("{quien}/")).filter(|_| !suyo.contains('/'));
            servido(suyo).or_else(de_la_firma).unwrap_or_else(por_el_nombre)
        }
        _ if trae_los_suyos(clave_de) => servido(&modelo.valor).unwrap_or_else(por_el_nombre),
        _ => match Casa::de(ia, Some(&modelo.valor)) {
            Casa::Otra => por_el_nombre(),
            casa => Casa::del_modelo(nombre).unwrap_or(casa),
        },
    }
}

/// Claude Code los llama a su manera, y los precios van por el nombre entero: «opus» es «claude-opus-5-6».
fn como_en_el_catalogo(ia: Ia, modelo: &Modelo) -> String {
    let es_corto = ia == Ia::Claude && !modelo.valor.contains(['-', '/']);
    if es_corto { format!("claude-{}", modelo.nombre.to_lowercase().replace([' ', '.'], "-")) } else { modelo.valor.clone() }
}

/// Con qué se usa, si no es con lo que ya se lleva.
fn con_que(fuente: &Fuente, proveedor: Option<&str>, cuenta: &Cuenta) -> String {
    let gusto = &fuente.uso.gusto;
    // «Ollama, en tu ordenador»: donde está ya se dice aparte.
    let corto = |nombre: &str| nombre.split(t!(", en ")).next().unwrap_or(nombre).to_string();
    // Lo de OpenCode es de OpenCode: no hay que decirlo dos veces.
    let proveedor = proveedor.filter(|nombre| !nombre.starts_with(gusto.ia.nombre())).map(corto);
    if fuente.suya {
        return proveedor.map(|nombre| t!("De {nombre}")).unwrap_or_default();
    }
    let de = match (&gusto.clave_de, proveedor) {
        (Some(id), _) => {
            let nombre = (cuenta.proveedor)(id).map_or_else(|| id.clone(), |nombre| corto(&nombre));
            let en_casa = (cuenta.coste)(gusto.ia, Some(id), None, false).en_casa;
            if en_casa { t!(", de {nombre}") } else { t!(", con tu clave de {nombre}") }
        }
        (None, Some(nombre)) => t!(", de {nombre}"),
        (None, None) => String::new(),
    };
    let donde = if cuenta.en_un_chat { t!(", en otro hilo") } else { "" };
    t!("Con {}{de}{donde}", gusto.ia.nombre())
}

/// Lo que cuesta ya va a la derecha.
fn sin_precio(para: &str) -> String {
    let es_precio = |frase: &&str| frase.ends_with(t!("por millón de fichas")) || *frase == t!("Gratis");
    para.split(". ").filter(|frase| !es_precio(frase)).collect::<Vec<_>>().join(". ")
}

fn junta_frases<const N: usize>(frases: [String; N]) -> String {
    frases.into_iter().filter(|frase| !frase.is_empty()).collect::<Vec<_>>().join(". ")
}

#[cfg(test)]
pub mod pruebas {
    use super::*;
    use crate::motor::DeSiempre;

    pub fn modelo(valor: &str, nombre: &str) -> Modelo {
        Modelo { valor: valor.into(), nombre: nombre.into(), esfuerzos: vec!["low".into(), "high".into()], ..Modelo::default() }
    }

    pub fn fuente(ia: Ia, clave_de: Option<&str>, suya: bool, modelos: Vec<Modelo>) -> Fuente {
        let de_siempre = modelos.first().map(|uno| DeSiempre { modelo: uno.valor.clone(), esfuerzo: None });
        let uso = Uso::sin_empezar(Gusto { clave_de: clave_de.map(Into::into), ..Gusto::de_serie(ia) });
        let sabe = Arc::new(Capacidades { modelos, de_siempre, ..Capacidades::default() });
        Fuente { uso, sabe, cobra: false, suya, estado: Estado::Bien }
    }

    /// Las cuentas, con el plan; las claves, por uso; lo de Ollama, en casa; lo demás de OpenCode, no se sabe.
    pub fn de_mentira(ia: Ia, clave_de: Option<&str>, modelo: Option<&str>, cobra: bool) -> Coste {
        let fuera = |pago| Coste { pago, en_casa: false };
        match (ia, clave_de, modelo) {
            (_, Some("ollama"), _) => Coste { pago: Pago::Gratis, en_casa: true },
            (_, Some(_), Some("claude-opus-5-6")) => fuera(Pago::PorUso(Some((5., 25.)))),
            (_, Some(_), _) => fuera(Pago::PorUso(None)),
            _ if cobra => fuera(Pago::PorUso(None)),
            (Ia::OpenCode, None, Some(modelo)) if modelo.starts_with("ollama/") => Coste { pago: Pago::Gratis, en_casa: true },
            (Ia::OpenCode, None, Some(modelo)) if modelo.starts_with("opencode/") => fuera(Pago::Gratis),
            (Ia::OpenCode, None, Some(modelo)) if modelo.starts_with("openrouter/") => fuera(Pago::PorUso(Some((0.6, 2.2)))),
            (Ia::OpenCode, ..) => fuera(Pago::PuedeCostar),
            _ => fuera(Pago::Cuenta),
        }
    }

    pub fn junta_de_mentira(fuentes: &[Fuente], en_un_chat: bool) -> Vec<Uno> {
        let proveedor = |id: &str| Some(id.to_uppercase());
        junta(fuentes, &Cuenta { coste: &de_mentira, proveedor: &proveedor, en_un_chat })
    }

    fn se_ven(unos: &[Uno]) -> Vec<String> {
        unos.iter()
            .map(|uno| {
                let marca = if uno.marcado { "*" } else { "" };
                format!("{}{marca} [{}] {} ({})", uno.nombre, uno.casa.nombre().unwrap_or("?"), uno.detalle, uno.coste.pago.dicho())
            })
            .collect()
    }

    #[test]
    fn la_marca_no_se_repite_en_el_nombre() {
        assert_eq!(sin_la_marca("Z.ai: GLM 5.4".into(), Casa::Zai), "GLM 5.4");
        assert_eq!(sin_la_marca("Otros: Modelo 3".into(), Casa::Otra), "Otros: Modelo 3");
        assert_eq!(sin_la_marca("qwen3:8b".into(), Casa::Alibaba), "qwen3:8b");
    }

    #[test]
    fn cada_uno_dice_quien_lo_hace_con_que_se_usa_y_como_se_paga() {
        let opencode = vec![
            modelo("opencode/big-pickle", "OpenCode Zen/Big Pickle"),
            modelo("openrouter/z-ai/glm-5", "OpenRouter/GLM 5"),
            modelo("ollama/qwen3:8b", "Ollama/qwen3:8b"),
            modelo("mistral/devstral-2", "Mistral/Devstral 2"),
        ];
        let unos = junta_de_mentira(
            &[
                fuente(Ia::Claude, None, true, vec![modelo("opus", "Opus 5.6")]),
                fuente(Ia::Codex, None, false, vec![modelo("gpt-6.3-astra", "GPT-6.3 Astra")]),
                fuente(Ia::OpenCode, None, false, opencode),
                fuente(Ia::Claude, Some("anthropic"), false, vec![modelo("opus", "Opus 5.6")]),
            ],
            false,
        );
        assert_eq!(se_ven(&unos), [
            "Opus 5.6* [Anthropic] El de siempre (Tu cuenta)",
            "GPT-6.3 Astra [OpenAI] Con Codex. El de siempre (Tu cuenta)",
            "Big Pickle [?] Con OpenCode. El de siempre (Gratis)",
            "GLM 5 [Z.ai] Con OpenCode, de OpenRouter (Por uso: 0,60 $ y 2,20 $)",
            "qwen3:8b [Alibaba] Con OpenCode, de Ollama (Gratis)",
            "Devstral 2 [Mistral] Con OpenCode, de Mistral (Puede costar)",
            "Opus 5.6 [Anthropic] Con Claude, con tu clave de ANTHROPIC. El de siempre (Por uso: 5,00 $ y 25,00 $)",
        ]);
        assert!(unos[4].coste.en_casa);
        // Elegirlo lleva todo lo que hace falta: el programa, el modelo y con qué se paga.
        assert_eq!(unos[3].gusto, Gusto { modelo: Some("openrouter/z-ai/glm-5".into()), ..Gusto::de_serie(Ia::OpenCode) });
        assert_eq!(unos[6].gusto, Gusto { clave_de: Some("anthropic".into()), ..Gusto::de_serie(Ia::Claude) });
    }

    #[test]
    fn lo_que_va_por_su_programa_no_sale_otra_vez_por_opencode() {
        let opencode = vec![modelo("anthropic/claude-opus-5-6", "Anthropic/Claude Opus 5.6"), modelo("groq/llama-5", "Groq/Llama 5")];
        let con_clave = fuente(Ia::Claude, Some("anthropic"), true, vec![modelo("opus", "Opus 5.6")]);
        let unos = junta_de_mentira(&[con_clave, fuente(Ia::OpenCode, None, false, opencode.clone())], false);
        // El primero es además el suyo de siempre, y ese se queda: es el que usa si no se le dice nada.
        assert_eq!(unos.iter().map(|uno| uno.nombre.as_str()).collect::<Vec<_>>(), ["Opus 5.6", "Claude Opus 5.6", "Llama 5"]);
        let mut sin_el = fuente(Ia::OpenCode, None, false, opencode);
        sin_el.sabe = Arc::new(Capacidades { de_siempre: None, ..(*sin_el.sabe).clone() });
        let con_clave = fuente(Ia::Claude, Some("anthropic"), true, vec![modelo("opus", "Opus 5.6")]);
        let unos = junta_de_mentira(&[con_clave, sin_el], false);
        assert_eq!(unos.iter().map(|uno| uno.nombre.as_str()).collect::<Vec<_>>(), ["Opus 5.6", "Llama 5"]);
        assert_eq!(unos[0].a_secas(), "opus56");
    }

    #[test]
    fn de_la_que_no_se_sabe_nada_sale_el_suyo_y_en_la_que_falta_entrar_ninguno() {
        let mut codex = fuente(Ia::Codex, None, false, vec![]);
        codex.estado = Estado::Preguntando;
        let mut grok = fuente(Ia::Grok, None, false, vec![modelo("grok-5", "Grok 5")]);
        grok.estado = Estado::FaltaEntrar;
        let unos = junta_de_mentira(&[fuente(Ia::Claude, None, true, vec![modelo("opus", "Opus 5.6")]), codex, grok], true);
        assert_eq!(se_ven(&unos)[1..], ["El de siempre [OpenAI] Con Codex, en otro hilo. Preguntándole qué modelos tiene… (Tu cuenta)"]);
        assert_eq!(unos[1].gusto, Gusto::de_serie(Ia::Codex));
    }

    #[test]
    fn sale_la_que_se_lleva_las_que_hay_y_las_claves_por_donde_mejor_van() {
        let con_clave = |ia| match ia {
            Ia::Claude => vec!["anthropic".to_string(), "openrouter".into(), "ollama".into(), "windows".into()],
            _ => vec!["openai".to_string(), "openrouter".into()],
        };
        let dichas = |va: Option<&Gusto>, hay: &[Ia]| {
            let una = |(ia, clave): (Ia, Option<String>)| format!("{}{}", ia.nombre(), clave.map(|id| format!("+{id}")).unwrap_or_default());
            de_donde(va, hay, con_clave).into_iter().map(una).collect::<Vec<_>>().join(" ")
        };
        let todas = [Ia::Claude, Ia::Codex, Ia::OpenCode];
        assert_eq!(dichas(Some(&Gusto::de_serie(Ia::Codex)), &todas), "Codex Claude OpenCode Claude+anthropic Codex+openai");
        // Sin OpenCode, las demás claves van por Claude Code, que también sabe.
        assert_eq!(dichas(None, &todas[..2]), "Claude Codex Claude+anthropic Claude+openrouter Claude+ollama Codex+openai");
        let va = Gusto { clave_de: Some("openrouter".into()), ..Gusto::de_serie(Ia::Claude) };
        assert_eq!(dichas(Some(&va), &todas), "Claude+openrouter Claude Codex OpenCode Claude+anthropic Codex+openai");
    }

    #[test]
    fn el_precio_no_se_dice_dos_veces() {
        assert_eq!(sin_precio("No guarda nada. 0,10 $ y 0,50 $ por millón de fichas"), "No guarda nada");
        assert_eq!(sin_precio("Gratis"), "");
        assert_eq!(sin_precio("El de siempre. Para lo más difícil"), "El de siempre. Para lo más difícil");
    }
}
