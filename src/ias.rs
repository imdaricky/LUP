// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las IA que Lup sabe manejar: cómo se llaman, dónde están y cómo se instalan.
//!
//! Las órdenes salen de la página oficial de cada una y de «winget show» (2026-12-27). Lup no instala nada por su
//! cuenta: lo pide la persona, y mientras se hace se ve la orden (`cuentas/`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use crate::idioma::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Ia {
    Claude,
    Codex,
    Antigravity,
    Copilot,
    OpenCode,
    Grok,
    Gemini,
    Terminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Habla {
    Claude,
    Codex,
    /// El protocolo común, con lo que hay que añadir al programa para que lo hable.
    Comun(&'static [&'static str]),
    /// No es una IA: es un terminal.
    SoloTerminal,
}

/// Cómo se entra con la cuenta. Todas abren el navegador ellas mismas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entra {
    /// Funciona sin entrar.
    SinCuenta,
    /// Con esa orden. «codigo» es otra que da un código para escribirlo en su página, por si no se abre sola.
    Con { orden: &'static [&'static str], codigo: Option<&'static [&'static str]> },
    /// No tiene una orden: se le pide hablando la lengua común, con ese nombre.
    PorSuLengua { argumentos: &'static [&'static str], con: &'static str },
}

pub struct Ficha {
    pub nombre: &'static str,
    pub de: &'static str,
    pub programa: &'static str,
    pub habla: Habla,
    pub instala: Option<&'static str>,
    pub entra: Entra,
    /// Qué cuenta hace falta, si se sabe.
    pub cuenta: &'static str,
}

impl Ia {
    pub const TODAS: [Ia; 8] = [
        Ia::Claude,
        Ia::Codex,
        Ia::Antigravity,
        Ia::Copilot,
        Ia::OpenCode,
        Ia::Grok,
        Ia::Gemini,
        Ia::Terminal,
    ];

    pub fn ficha(self) -> Ficha {
        match self {
            Ia::Claude => Ficha {
                nombre: "Claude",
                de: "Anthropic",
                programa: "claude",
                habla: Habla::Claude,
                instala: Some("winget install --id Anthropic.ClaudeCode -e"),
                entra: Entra::Con { orden: &["auth", "login"], codigo: None },
                cuenta: t!("Plan Pro o superior"),
            },
            Ia::Codex => Ficha {
                nombre: "Codex",
                de: "OpenAI",
                programa: "codex",
                habla: Habla::Codex,
                instala: Some("winget install --id OpenAI.Codex -e"),
                entra: Entra::Con { orden: &["login"], codigo: Some(&["login", "--device-auth"]) },
                cuenta: t!("Cuenta de ChatGPT"),
            },
            Ia::Antigravity => Ficha {
                nombre: "Antigravity",
                de: "Google",
                programa: "agy",
                habla: Habla::Comun(&["acp"]),
                instala: Some("winget install --id Google.AntigravityCLI -e"),
                entra: Entra::Con { orden: &["login"], codigo: None },
                cuenta: t!("Cuenta de Google"),
            },
            Ia::Copilot => Ficha {
                nombre: "Copilot",
                de: "GitHub",
                programa: "copilot",
                habla: Habla::Comun(&["--acp"]),
                instala: Some("winget install --id GitHub.Copilot -e"),
                entra: Entra::Con { orden: &["login"], codigo: Some(&["login", "--device-code"]) },
                cuenta: t!("Plan de GitHub Copilot"),
            },
            Ia::OpenCode => Ficha {
                nombre: "OpenCode",
                de: t!("código abierto"),
                programa: "opencode",
                habla: Habla::Comun(&["acp"]),
                instala: Some("npm install -g @opencode/cli"),
                entra: Entra::SinCuenta,
                cuenta: t!("Sin cuenta: trae modelos gratis"),
            },
            Ia::Grok => Ficha {
                nombre: "Grok",
                de: "xAI",
                programa: "grok",
                habla: Habla::Comun(&["--no-auto-update", "agent", "stdio"]),
                instala: Some("winget install --id xAI.GrokBuild -e"),
                entra: Entra::Con { orden: &["login"], codigo: Some(&["login", "--device-auth"]) },
                cuenta: t!("Cuenta de xAI"),
            },
            Ia::Gemini => Ficha {
                nombre: "Gemini",
                de: "Google",
                programa: "gemini",
                habla: Habla::Comun(&["--acp"]),
                instala: Some("npm install -g @google/gemini-cli"),
                entra: Entra::PorSuLengua { argumentos: &["--acp"], con: "oauth-personal" },
                cuenta: t!("Con licencia de empresa. Para tu cuenta de siempre, Antigravity"),
            },
            Ia::Terminal => Ficha {
                nombre: t!("Terminal"),
                de: "PowerShell",
                programa: "powershell",
                habla: Habla::SoloTerminal,
                instala: None,
                entra: Entra::SinCuenta,
                cuenta: "",
            },
        }
    }

    pub fn nombre(self) -> &'static str {
        self.ficha().nombre
    }

    /// Si se habla con ella en un chat: todas, menos el terminal.
    pub fn conversa(self) -> bool {
        self.ficha().habla != Habla::SoloTerminal
    }

    /// Las que se instalan con npm necesitan Node antes.
    pub fn pide_node(self) -> bool {
        self.ficha().instala.is_some_and(|orden| orden.starts_with("npm "))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Encontrada {
    pub programa: PathBuf,
    /// Vive dentro de la extensión de VS Code: si se quita VS Code, se va con él.
    pub prestada: bool,
}

/// Dónde está el programa de una IA en este ordenador.
pub fn busca(ia: Ia, sitios: &[PathBuf]) -> Option<Encontrada> {
    let nombre = ia.ficha().programa;
    let propia = sitios
        .iter()
        .flat_map(|sitio| ["exe", "cmd"].map(|fin| sitio.join(nombre).with_extension(fin)))
        .find(|ruta| ruta.is_file())
        .map(|programa| Encontrada { programa, prestada: false });
    if propia.is_some() || ia != Ia::Claude {
        return propia;
    }
    let extensiones = casa()?.join(".vscode").join("extensions");
    let carpetas = std::fs::read_dir(extensiones).ok()?.flatten().map(|e| e.path());
    mas_nueva(carpetas.collect()).map(|carpeta| Encontrada {
        programa: carpeta.join("resources").join("native-binary").join("claude.exe"),
        prestada: true,
    })
}

/// De las versiones de la extensión de Claude, la última que trae el programa.
fn mas_nueva(carpetas: Vec<PathBuf>) -> Option<PathBuf> {
    carpetas
        .into_iter()
        .filter_map(|carpeta| {
            let nombre = carpeta.file_name()?.to_str()?;
            let version = nombre.strip_prefix("anthropic.claude-code-")?;
            let numeros: Vec<u32> = version
                .split(['.', '-'])
                .map_while(|parte| parte.parse().ok())
                .collect();
            let esta = carpeta.join("resources").join("native-binary").join("claude.exe").is_file();
            esta.then_some((numeros, carpeta))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, carpeta)| carpeta)
}

/// Las carpetas donde Windows busca programas, leídas ahora: si se acaba de instalar algo, el
/// PATH con el que arrancó Lup ya está viejo.
pub fn sitios() -> Vec<PathBuf> {
    // En las pruebas, las que se digan: las que haya de verdad en el ordenador ni se miran.
    if let Some(estos) = std::env::var_os("LUP_SITIOS").filter(|_| cfg!(feature = "manejo")) {
        return std::env::split_paths(&estos).collect();
    }
    let mut sitios: Vec<PathBuf> = Vec::new();
    if let Some(casa) = casa() {
        sitios.push(casa.join(".local").join("bin"));
    }
    if let Some(ruta) = std::env::var_os("PATH") {
        sitios.extend(std::env::split_paths(&ruta));
    }
    for clave in [
        r"HKCU\Environment",
        r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
    ] {
        let salida = crate::motor::orden_sin_ventana(Path::new("reg"))
            .args(["query", clave, "/v", "Path"])
            .output();
        if let Ok(salida) = salida {
            sitios.extend(rutas_del_registro(&String::from_utf8_lossy(&salida.stdout)));
        }
    }
    for (variable, resto) in [
        ("LOCALAPPDATA", r"Microsoft\WinGet\Links"),
        ("LOCALAPPDATA", "GitHubCopilotCLI"),
        ("APPDATA", "npm"),
    ] {
        if let Some(base) = std::env::var_os(variable) {
            sitios.push(PathBuf::from(base).join(resto));
        }
    }
    let mut vistos = std::collections::HashSet::new();
    sitios.retain(|sitio| !sitio.as_os_str().is_empty() && vistos.insert(sitio.clone()));
    sitios
}

/// De lo que contesta `reg query`, las carpetas del PATH con sus variables ya puestas.
fn rutas_del_registro(salida: &str) -> Vec<PathBuf> {
    salida
        .lines()
        .filter_map(|linea| linea.split_once("REG_EXPAND_SZ").or(linea.split_once("REG_SZ")))
        .flat_map(|(_, valor)| valor.trim().split(';').map(expande).collect::<Vec<_>>())
        .collect()
}

fn expande(ruta: &str) -> PathBuf {
    let mut partes = ruta.split('%');
    let mut lista = String::from(partes.next().unwrap_or_default());
    let mut es_variable = true;
    for parte in partes {
        match std::env::var(parte) {
            Ok(valor) if es_variable => lista.push_str(&valor),
            _ => lista.push_str(parte),
        }
        es_variable = !es_variable;
    }
    PathBuf::from(lista)
}

/// Las que hay en este ordenador, para no buscarlas cada vez que se pinta.
#[derive(Default)]
pub struct Instaladas {
    ias: HashMap<Ia, Encontrada>,
    /// Con lo que se instalan algunas.
    npm: Option<PathBuf>,
}

impl gpui_kit::Global for Instaladas {}

impl Instaladas {
    /// Mira el disco y el registro: fuera del hilo de la ventana.
    pub fn mira() -> Self {
        let sitios = sitios();
        Self {
            ias: Ia::TODAS.into_iter().filter_map(|ia| Some((ia, busca(ia, &sitios)?))).collect(),
            npm: sitios.iter().map(|sitio| sitio.join("npm.cmd")).find(|npm| npm.is_file()),
        }
    }

    pub fn programa(&self, ia: Ia) -> Option<PathBuf> {
        self.ias.get(&ia).map(|esta| esta.programa.clone())
    }

    pub fn npm(cx: &gpui_kit::App) -> Option<PathBuf> {
        cx.try_global::<Self>()?.npm.clone()
    }

    /// Si ya se ha mirado. Hasta entonces no se puede decir que falte ninguna.
    pub fn se_sabe(cx: &gpui_kit::App) -> bool {
        cx.has_global::<Self>()
    }

    /// Para lo que no puede esperar: si Lup se acaba de abrir y aún se están buscando, las mira ya. Sin esto, lo que
    /// se manda en el primer segundo diría que la IA no está.
    pub fn asegura(cx: &mut gpui_kit::App) {
        if !Self::se_sabe(cx) {
            cx.set_global(Self::mira());
        }
    }

    pub fn de(ia: Ia, cx: &gpui_kit::App) -> Option<Encontrada> {
        cx.try_global::<Self>()?.ias.get(&ia).cloned()
    }

    /// Las que hay, en el orden de siempre. El terminal no cuenta: no es una IA.
    pub fn cuales(cx: &gpui_kit::App) -> Vec<Ia> {
        let Some(hay) = cx.try_global::<Self>() else { return vec![] };
        Ia::TODAS.into_iter().filter(|ia| *ia != Ia::Terminal && hay.ias.contains_key(ia)).collect()
    }
}

pub fn casa() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_el_path_del_registro() {
        let casa = std::env::var("USERPROFILE").unwrap();
        let salida = "\r\nHKEY_CURRENT_USER\\Environment\r\n    Path    REG_EXPAND_SZ    %USERPROFILE%\\bin;C:\\otra carpeta\r\n";
        assert_eq!(
            rutas_del_registro(salida),
            [PathBuf::from(format!("{casa}\\bin")), PathBuf::from("C:\\otra carpeta")]
        );
    }

    #[test]
    fn elige_la_extension_mas_nueva_por_numero_y_no_por_letra() {
        let base = std::env::temp_dir().join(format!("lup-ext-{}", std::process::id()));
        for version in ["2.1.99", "2.1.358", "2.1.400"] {
            let carpeta = base.join(format!("anthropic.claude-code-{version}-win32-x64"));
            let dentro = carpeta.join("resources").join("native-binary");
            std::fs::create_dir_all(&dentro).unwrap();
            // La última está a medio bajar: no trae el programa.
            if version != "2.1.400" {
                std::fs::write(dentro.join("claude.exe"), "").unwrap();
            }
        }
        let carpetas = std::fs::read_dir(&base).unwrap().flatten().map(|e| e.path()).collect();
        let elegida = mas_nueva(carpetas).unwrap();
        assert!(elegida.to_string_lossy().contains("2.1.358"), "{elegida:?}");
        std::fs::remove_dir_all(base).ok();
    }

    #[test]
    fn todas_las_ia_hablan_con_la_pantalla_de_lup() {
        let en_un_terminal: Vec<&str> = Ia::TODAS.into_iter().filter(|ia| !ia.conversa()).map(Ia::nombre).collect();
        assert_eq!(en_un_terminal, ["Terminal"]);
        assert_eq!(Ia::Antigravity.ficha().habla, Habla::Comun(&["acp"]));
    }

    #[test]
    fn encuentra_un_programa_instalado_con_npm() {
        let base = std::env::temp_dir().join(format!("lup-npm-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("opencode.cmd"), "").unwrap();
        let e = busca(Ia::OpenCode, std::slice::from_ref(&base)).unwrap();
        assert!(!e.prestada && e.programa.ends_with("opencode.cmd"));
        assert_eq!(busca(Ia::Grok, std::slice::from_ref(&base)), None);
        std::fs::remove_dir_all(base).ok();
    }
}
