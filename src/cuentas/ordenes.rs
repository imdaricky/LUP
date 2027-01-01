// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Qué hay que ejecutar para instalar una IA, entrar con su cuenta o ponerla al día, y cómo se lee lo que contesta.
//!
//! Son sus propios programas y los de Windows. La cuenta la guarda cada IA por su lado: aquí no llega ninguna
//! contraseña, y del navegador solo se sabe si ha acabado bien.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::ias::{Entra, Ia};

/// Lo que se le está haciendo a una IA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    Instala,
    Entra,
    PonAlDia,
}

/// Un programa que se ejecuta sin que se vea.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Encargo {
    pub programa: PathBuf,
    pub argumentos: Vec<String>,
    /// Lo que se le escribe al abrirlo. Entonces no se espera a que se cierre, sino a que conteste a lo último.
    pub escribe: Vec<String>,
}

impl Encargo {
    fn nuevo(programa: impl Into<PathBuf>, argumentos: &[&str]) -> Self {
        let argumentos = argumentos.iter().map(ToString::to_string).collect();
        Self { programa: programa.into(), argumentos, escribe: vec![] }
    }

    /// Lo mismo, como se escribiría en un terminal: es lo que se enseña.
    pub fn dicho(&self) -> String {
        let programa = self.programa.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        [programa].into_iter().chain(self.argumentos.iter().cloned()).collect::<Vec<_>>().join(" ")
    }
}

/// Que no pregunte nada: nadie lo vería.
const SIN_PREGUNTAR: [&str; 4] =
    ["--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"];

fn con_winget(que: &str, id: &str) -> Encargo {
    let argumentos: Vec<&str> = [que, "--id", id, "-e"].into_iter().chain(SIN_PREGUNTAR).collect();
    Encargo::nuevo("winget", &argumentos)
}

/// Con qué nombre la conoce winget, si se instala con él.
pub fn en_winget(ia: Ia) -> Option<&'static str> {
    let orden = ia.ficha().instala?.strip_prefix("winget install --id ")?;
    orden.split_whitespace().next()
}

fn en_npm(ia: Ia) -> Option<&'static str> {
    ia.ficha().instala?.strip_prefix("npm install -g ")
}

/// Una cosa detrás de otra. `npm` es dónde está, si lo hay: sin él, antes va Node.js.
pub fn instala(ia: Ia, npm: Option<&Path>) -> Vec<Encargo> {
    if let Some(id) = en_winget(ia) {
        return vec![con_winget("install", id)];
    }
    let Some(paquete) = en_npm(ia) else { return vec![] };
    let suyo = |npm: &Path| Encargo::nuevo(npm, &["install", "-g", paquete]);
    match npm {
        Some(npm) => vec![suyo(npm)],
        None => vec![con_winget("install", "OpenJS.NodeJS.LTS"), suyo(&en_su_sitio())],
    }
}

/// Donde deja Node.js el suyo: recién instalado, el PATH de Lup aún no lo sabe.
fn en_su_sitio() -> PathBuf {
    let programas = std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
    PathBuf::from(programas).join("nodejs").join("npm.cmd")
}

/// Según de dónde haya salido la que hay.
pub fn pon_al_dia(ia: Ia, programa: &Path, npm: Option<&Path>) -> Option<Encargo> {
    let es_de = |carpeta: &str| programa.components().any(|parte| parte.as_os_str().eq_ignore_ascii_case(carpeta));
    if let (Some(paquete), Some(npm)) = (en_npm(ia), npm) {
        return Some(Encargo::nuevo(npm, &["install", "-g", &format!("{paquete}@latest")]));
    }
    match en_winget(ia) {
        Some(id) if es_de("WinGet") || ia != Ia::Claude => Some(con_winget("upgrade", id)),
        // Puesta con el instalador de su página: se pone al día ella sola.
        Some(_) => Some(Encargo::nuevo(programa, &["update"])),
        None => None,
    }
}

/// Cómo se entra con la cuenta. `con_codigo` es para cuando el navegador no se abre solo.
pub fn entra(ia: Ia, programa: &Path, con_codigo: bool) -> Option<Encargo> {
    match ia.ficha().entra {
        Entra::SinCuenta => None,
        Entra::Con { codigo: Some(argumentos), .. } if con_codigo => Some(Encargo::nuevo(programa, argumentos)),
        Entra::Con { orden, .. } => Some(Encargo::nuevo(programa, orden)),
        Entra::PorSuLengua { argumentos, con } => {
            let saludo = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1,
                "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}}});
            let entra = json!({"jsonrpc": "2.0", "id": 2, "method": "authenticate", "params": {"methodId": con}});
            let escribe = vec![saludo.to_string(), entra.to_string()];
            Some(Encargo { escribe, ..Encargo::nuevo(programa, argumentos) })
        }
    }
}

/// Cómo se le pregunta si ya se ha entrado, a las que lo dicen.
pub fn pregunta_si_esta(ia: Ia, programa: &Path) -> Option<Encargo> {
    let argumentos: &[&str] = match ia {
        Ia::Claude => &["auth", "status"],
        Ia::Codex => &["login", "status"],
        Ia::Antigravity => &["login", "--status"],
        _ => return None,
    };
    Some(Encargo::nuevo(programa, argumentos))
}

pub fn pregunta_la_version(programa: &Path) -> Encargo {
    Encargo::nuevo(programa, &["--version"])
}

/// Con un 0 dice que sí y con un 1 que no. Con otra cosa es que no ha entendido la pregunta.
pub fn esta_dentro(codigo: Option<i32>) -> Option<bool> {
    match codigo? {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// Cómo se le pregunta a winget si hay una más nueva. Lo que contesta va en el idioma de Windows, pero solo la nombra
/// si la hay.
pub fn pregunta_si_hay_nueva(id: &str) -> Encargo {
    let argumentos = ["list", "--id", id, "-e", "--upgrade-available", "--accept-source-agreements", "--disable-interactivity"];
    Encargo::nuevo("winget", &argumentos)
}

pub fn hay_nueva(dicho: &str, id: &str) -> bool {
    dicho.lines().any(|linea| linea.split_whitespace().any(|palabra| palabra.eq_ignore_ascii_case(id)))
}

/// winget no acaba en 0 si ya estaba puesta o si no hay nada más nuevo, y eso no es un fallo.
pub fn ha_ido_bien(codigo: Option<i32>) -> bool {
    const YA_ESTABA: u32 = 0x8A15_0061;
    const NADA_MAS_NUEVO: u32 = 0x8A15_002B;
    codigo.is_some_and(|codigo| matches!(codigo as u32, 0 | YA_ESTABA | NADA_MAS_NUEVO))
}

/// Sin los colores ni los movimientos del cursor de un terminal.
pub fn sin_adornos(linea: &str) -> String {
    let mut limpia = String::with_capacity(linea.len());
    let mut letras = linea.chars().peekable();
    while let Some(letra) = letras.next() {
        match letra {
            '\u{1b}' if letras.next_if_eq(&'[').is_some() => {
                // La orden acaba en su primera letra.
                letras.by_ref().find(|c| ('@'..='~').contains(c));
            }
            '\u{1b}' => {}
            letra if letra.is_control() => {}
            letra => limpia.push(letra),
        }
    }
    limpia.trim().to_string()
}

/// La página en la que se entra, si esa línea la dice.
pub fn enlace(linea: &str) -> Option<String> {
    let es_de_entrar = |pagina: &&str| ["auth", "login", "device"].iter().any(|parte| pagina.contains(parte));
    let quita = |c: char| matches!(c, '"' | '\'' | '<' | '>' | '(' | ')' | '.' | ',');
    let paginas = linea.split_whitespace().map(|palabra| palabra.trim_matches(quita));
    paginas.filter(|palabra| palabra.starts_with("https://")).find(es_de_entrar).map(String::from)
}

/// El código que hay que escribir en esa página: «WDJB-MJHT».
pub fn codigo(linea: &str) -> Option<String> {
    let es_codigo = |palabra: &&str| {
        let vale = |parte: &str| (4..=5).contains(&parte.len()) && parte.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        palabra.split_once('-').is_some_and(|(una, otra)| vale(una) && vale(otra))
    };
    linea.split_whitespace().map(|palabra| palabra.trim_matches(|c: char| !c.is_alphanumeric())).find(es_codigo).map(String::from)
}

/// Si es la respuesta a lo último que se le ha escrito, cómo ha ido.
pub fn contesta(linea: &str) -> Option<Result<(), String>> {
    let dicho: serde_json::Value = serde_json::from_str(linea).ok().filter(|dicho: &serde_json::Value| dicho["id"] == 2)?;
    Some(match dicho["error"]["message"].as_str() {
        Some(error) => Err(error.to_string()),
        None => Ok(()),
    })
}

/// De todo lo que ha dicho, la última frase que se entiende: ni barras de progreso ni direcciones.
pub fn lo_ultimo(dicho: &[String]) -> Option<String> {
    let se_lee = |linea: &&String| {
        let letras = linea.chars().filter(|c| c.is_alphabetic()).count();
        letras >= 8 && !linea.contains(['█', '▒', '▓']) && !linea.contains("://") && !linea.starts_with('{')
    };
    dicho.iter().rev().find(se_lee).map(|linea| crate::motor::herramienta::recorta(linea, 200))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DE_WINGET: &str = "--silent --accept-package-agreements --accept-source-agreements --disable-interactivity";

    fn dichos(encargos: &[Encargo]) -> Vec<String> {
        encargos.iter().map(Encargo::dicho).collect()
    }

    #[test]
    fn se_instala_sin_que_nadie_tenga_que_contestar_nada() {
        assert_eq!(dichos(&instala(Ia::Claude, None)), [format!("winget install --id Anthropic.ClaudeCode -e {DE_WINGET}")]);
        let npm = Path::new(r"C:\nodejs\npm.cmd");
        assert_eq!(dichos(&instala(Ia::Gemini, Some(npm))), ["npm install -g @google/gemini-cli"]);
        // Sin Node.js, primero va él.
        assert_eq!(dichos(&instala(Ia::Gemini, None)), [
            format!("winget install --id OpenJS.NodeJS.LTS -e {DE_WINGET}"),
            "npm install -g @google/gemini-cli".into(),
        ]);
        assert_eq!(instala(Ia::Terminal, None), []);
        // Todas las demás se pueden instalar desde aquí.
        for ia in Ia::TODAS.into_iter().filter(|ia| ia.conversa()) {
            assert!(!instala(ia, Some(npm)).is_empty(), "{}", ia.nombre());
        }
    }

    #[test]
    fn se_pone_al_dia_con_lo_mismo_que_la_puso() {
        let npm = Path::new(r"C:\nodejs\npm.cmd");
        let dice = |ia, programa: &str| pon_al_dia(ia, Path::new(programa), Some(npm)).unwrap().dicho();
        let de_winget = r"C:\Users\ana\AppData\Local\Microsoft\WinGet\Links\claude.exe";
        assert_eq!(dice(Ia::Claude, de_winget), format!("winget upgrade --id Anthropic.ClaudeCode -e {DE_WINGET}"));
        assert_eq!(dice(Ia::Claude, r"C:\Users\ana\.local\bin\claude.exe"), "claude update");
        assert_eq!(dice(Ia::OpenCode, r"C:\npm\opencode.cmd"), "npm install -g @opencode/cli@latest");
        assert_eq!(pon_al_dia(Ia::OpenCode, Path::new(r"C:\npm\opencode.cmd"), None), None);
    }

    #[test]
    fn se_entra_con_su_propio_programa() {
        let dice = |ia, con_codigo| entra(ia, Path::new(r"C:\x\la.exe"), con_codigo).map(|encargo| encargo.dicho());
        assert_eq!(dice(Ia::Claude, false).as_deref(), Some("la auth login"));
        assert_eq!(dice(Ia::Antigravity, false).as_deref(), Some("la login"));
        assert_eq!(dice(Ia::Copilot, true).as_deref(), Some("la login --device-code"));
        // La que no sabe con un código entra como siempre.
        assert_eq!(dice(Ia::Claude, true).as_deref(), Some("la auth login"));
        assert_eq!(dice(Ia::OpenCode, false), None);
        let gemini = entra(Ia::Gemini, Path::new("gemini.cmd"), false).unwrap();
        assert_eq!((gemini.argumentos.as_slice(), gemini.escribe.len()), (["--acp".to_string()].as_slice(), 2));
        assert!(gemini.escribe[1].contains("oauth-personal"));
    }

    #[test]
    fn lee_la_pagina_y_el_codigo_que_dice_cada_una() {
        let claude = "If the browser didn't open, visit: https://claude.com/cai/oauth/authorize?code=true&client_id=9d1c";
        assert_eq!(enlace(claude).as_deref(), Some("https://claude.com/cai/oauth/authorize?code=true&client_id=9d1c"));
        assert_eq!(enlace("  https://accounts.google.com/o/oauth2/auth?a=b").as_deref(), Some("https://accounts.google.com/o/oauth2/auth?a=b"));
        assert_eq!(enlace("Starting local login server on http://localhost:1455."), None);
        assert_eq!(enlace("Las novedades, en https://example.com/cambios"), None);
        let copilot = "To authenticate, visit https://github.com/login/device and enter code WDJB-MJHT.";
        assert_eq!(enlace(copilot).as_deref(), Some("https://github.com/login/device"));
        assert_eq!(codigo(copilot).as_deref(), Some("WDJB-MJHT"));
        assert_eq!(codigo("código 7K2Q-90XYZ").as_deref(), Some("7K2Q-90XYZ"));
        assert_eq!(codigo("Press Ctrl-C to cancel, UTF-8"), None);
    }

    #[test]
    fn quita_los_colores_del_terminal() {
        assert_eq!(sin_adornos("\u{1b}[1m\u{1b}[36mhola\u{1b}[0m \u{1b}[2Kadiós\r"), "hola adiós");
        assert_eq!(enlace(&sin_adornos("\u{1b}[34mhttps://x.ai/oauth2/authorize?a=1\u{1b}[0m")).as_deref(), Some("https://x.ai/oauth2/authorize?a=1"));
    }

    #[test]
    fn sabe_si_se_ha_entrado_solo_si_lo_dice_claro() {
        assert_eq!([Some(0), Some(1), Some(2), None].map(esta_dentro), [Some(true), Some(false), None, None]);
        assert!(ha_ido_bien(Some(0)) && ha_ido_bien(Some(0x8A15_002B_u32 as i32)));
        assert!(!ha_ido_bien(Some(1)) && !ha_ido_bien(None));
    }

    #[test]
    fn winget_solo_la_nombra_si_hay_una_mas_nueva() {
        let nada = "No se encontró ningún paquete que coincida con los criterios de entrada.";
        let hay = "Nombre      Id                   Versión   Disponible Origen\n---\nClaude Code Anthropic.ClaudeCode 2.1.340 2.1.356    winget";
        assert!(!hay_nueva(nada, "Anthropic.ClaudeCode") && hay_nueva(hay, "Anthropic.ClaudeCode"));
        assert!(!hay_nueva(hay, "OpenAI.Codex"));
    }

    #[test]
    fn a_la_que_entra_por_su_lengua_se_le_oye_la_respuesta() {
        assert_eq!(contesta(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#), None);
        assert_eq!(contesta(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#), Some(Ok(())));
        assert_eq!(contesta(r#"{"id":2,"error":{"code":1,"message":"No se ha entrado"}}"#), Some(Err("No se ha entrado".into())));
        assert_eq!(contesta("Loaded cached credentials."), None);
    }

    #[test]
    fn si_falla_cuenta_lo_ultimo_que_se_entiende() {
        let dicho = ["Descargando https://x.ai/cli/grok.exe", "Se ha cancelado la instalación.", "  ██████▒▒▒▒  40 MB / 90 MB", "", "-"];
        let dicho = dicho.map(String::from);
        assert_eq!(lo_ultimo(&dicho).as_deref(), Some("Se ha cancelado la instalación."));
        assert_eq!(lo_ultimo(&[]), None);
    }
}
