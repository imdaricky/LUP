// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las instrucciones de cada IA: qué archivo lee de verdad, qué dice y cómo hacer que todas lean lo mismo.

use std::path::{Path, PathBuf};

use super::escribe::{self, Pega};
use super::{Donde, Sitios, json};
use crate::ias::Ia;
use crate::idioma::{di, t};
use crate::piezas::nombre_de;

/// Un archivo de instrucciones, en corto.
#[derive(Debug, Clone, PartialEq)]
pub struct Hoja {
    pub ruta: PathBuf,
    pub lineas: usize,
    pub primeras: Vec<String>,
}

/// Lo de una IA: lo que lee ahora y, si no lee nada, dónde se crearía.
#[derive(Debug, Clone, PartialEq)]
pub struct Suyas {
    pub ia: Ia,
    pub hojas: Vec<Hoja>,
    pub seria: PathBuf,
}

/// Los nombres que busca Gemini. El suyo es GEMINI.md, pero se le pueden decir otros en sus ajustes.
fn nombres_de_gemini(sitios: &Sitios) -> Vec<String> {
    let suyos = |ajustes: PathBuf| {
        let texto = escribe::lee(&ajustes).ok()??;
        let todo = json::lee(&texto).ok()?;
        let dicho = todo.en(&["context", "fileName"])?;
        let varios: Vec<String> =
            dicho.lista().iter().chain([dicho]).filter_map(|uno| uno.texto()).map(String::from).collect();
        (!varios.is_empty()).then_some(varios)
    };
    [sitios.proyecto.join(".gemini"), sitios.gemini.clone()]
        .into_iter()
        .find_map(|carpeta| suyos(carpeta.join("settings.json")))
        .unwrap_or_else(|| vec!["GEMINI.md".into()])
}

/// Los `.md` de una carpeta, por orden de nombre.
fn los_md_de(carpeta: &Path) -> Vec<PathBuf> {
    let dentro = std::fs::read_dir(carpeta).into_iter().flatten().flatten().map(|uno| uno.path());
    let mut hay: Vec<PathBuf> =
        dentro.filter(|ruta| ruta.extension().is_some_and(|fin| fin == "md") && ruta.is_file()).collect();
    hay.sort();
    hay
}

/// Lo que lee una IA de lo que hay, y el archivo que se le crearía si no hay nada.
fn lo_que_lee(ia: Ia, donde: Donde, sitios: &Sitios) -> (Vec<PathBuf>, PathBuf) {
    let hay = |rutas: &[PathBuf]| -> Vec<PathBuf> { rutas.iter().filter(|ruta| ruta.is_file()).cloned().collect() };
    // De varios, el primero que haya.
    let uno = |rutas: &[PathBuf]| hay(rutas).into_iter().take(1).collect::<Vec<_>>();
    let en = |nombres: &[&str]| nombres.iter().map(|nombre| sitios.proyecto.join(nombre)).collect::<Vec<_>>();
    if donde == Donde::ParaTodo {
        let de_claude = sitios.claude.join("CLAUDE.md");
        return match ia {
            Ia::Codex => (
                uno(&[sitios.codex.join("AGENTS.override.md"), sitios.codex.join("AGENTS.md")]),
                sitios.codex.join("AGENTS.md"),
            ),
            // Sin las suyas, coge las de Claude.
            Ia::OpenCode => (uno(&[sitios.opencode.join("AGENTS.md"), de_claude]), sitios.opencode.join("AGENTS.md")),
            Ia::Copilot => {
                (hay(&[sitios.copilot.join("copilot-instructions.md")]), sitios.copilot.join("copilot-instructions.md"))
            }
            Ia::Gemini => {
                let nombres = nombres_de_gemini(sitios);
                (
                    hay(&nombres.iter().map(|nombre| sitios.gemini.join(nombre)).collect::<Vec<_>>()),
                    sitios.gemini.join(&nombres[0]),
                )
            }
            Ia::Antigravity => {
                let suyas = ["AGENTS.md", "GEMINI.md", "config/AGENTS.md", "config/GEMINI.md"];
                (hay(&suyas.map(|nombre| sitios.gemini.join(nombre))), sitios.gemini.join("AGENTS.md"))
            }
            Ia::Grok => (los_md_de(&sitios.grok.join("rules")), sitios.grok.join("rules").join("instrucciones.md")),
            Ia::Claude | Ia::Terminal => (hay(std::slice::from_ref(&de_claude)), de_claude),
        };
    }
    let comun = sitios.proyecto.join("AGENTS.md");
    match ia {
        Ia::Claude | Ia::Terminal => {
            let suyas = hay(&en(&["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"]));
            // Solo si no tiene ninguna suya lee la de las demás.
            (if suyas.is_empty() { hay(&[comun]) } else { suyas }, sitios.proyecto.join("CLAUDE.md"))
        }
        Ia::Codex => (uno(&en(&["AGENTS.override.md", "AGENTS.md"])), comun),
        Ia::OpenCode => (uno(&en(&["AGENTS.md", "CLAUDE.md"])), comun),
        Ia::Copilot => (hay(&en(&[".github/copilot-instructions.md", "AGENTS.md", "CLAUDE.md", "GEMINI.md"])), comun),
        Ia::Antigravity => (hay(&en(&["AGENTS.md", "GEMINI.md", ".agents/AGENTS.md", ".agents/GEMINI.md"])), comun),
        Ia::Grok => (hay(&en(&["AGENTS.md", "CLAUDE.md", "CLAUDE.local.md"])), comun),
        Ia::Gemini => {
            let nombres = nombres_de_gemini(sitios);
            let rutas: Vec<PathBuf> = nombres.iter().map(|nombre| sitios.proyecto.join(nombre)).collect();
            (hay(&rutas), rutas[0].clone())
        }
    }
}

fn hoja(ruta: PathBuf) -> Hoja {
    let texto = escribe::lee(&ruta).ok().flatten().unwrap_or_default();
    let texto = texto.trim_start_matches('\u{feff}');
    let con_algo = texto.lines().map(str::trim).filter(|linea| !linea.is_empty() && !linea.starts_with("<!--"));
    Hoja { ruta, lineas: texto.lines().count(), primeras: con_algo.take(3).map(String::from).collect() }
}

pub fn mira(ias: &[Ia], donde: Donde, sitios: &Sitios) -> Vec<Suyas> {
    ias.iter()
        .map(|ia| {
            let (lee, seria) = lo_que_lee(*ia, donde, sitios);
            Suyas { ia: *ia, hojas: lee.into_iter().map(hoja).collect(), seria }
        })
        .collect()
}

/// Qué otras leen también alguno de esos archivos.
pub fn quien_mas(suyas: &Suyas, todas: &[Suyas]) -> Vec<Ia> {
    let comparte = |otra: &&Suyas| otra.hojas.iter().any(|hoja| suyas.hojas.iter().any(|mia| mia.ruta == hoja.ruta));
    todas.iter().filter(|otra| otra.ia != suyas.ia).filter(comparte).map(|otra| otra.ia).collect()
}

/// Lo que hay que saber de cómo lee las suyas esa IA, si hay algo.
pub fn que_saber(ia: Ia, donde: Donde) -> Option<&'static str> {
    Some(match (ia, donde) {
        (Ia::Claude, Donde::Proyecto) => {
            t!("Suma las tuyas de siempre y estas. Cuanto más cortas, más caso hace: mejor por debajo de 200 líneas.")
        }
        (Ia::Claude, Donde::ParaTodo) => t!("Las lee en todas tus carpetas, y después las de cada proyecto."),
        (Ia::Codex, _) => {
            t!("Lee hasta 32 KB entre todas; lo que pase de ahí no lo ve. Lo más cercano al archivo que toca va lo último.")
        }
        (Ia::OpenCode, Donde::ParaTodo) => t!("Si no tiene las suyas, lee las de Claude."),
        (Ia::OpenCode, Donde::Proyecto) => t!("Si no hay AGENTS.md, lee CLAUDE.md."),
        (Ia::Copilot, Donde::Proyecto) => t!("Junta todas las que encuentra, sin un orden fijo."),
        (Ia::Grok, Donde::Proyecto) => t!("Lee también las de Claude, si están."),
        (Ia::Antigravity, Donde::ParaTodo) => t!("Comparte carpeta con Gemini: lee también su GEMINI.md."),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// Crear las que faltan

const DE_LA_PERSONA: &str = "# Cómo quiero que trabajes\n\n\
- Contesta en español, claro y sin rodeos.\n\
- Si lo que pido se puede entender de dos maneras, pregunta antes de empezar.\n\
- No borres, publiques ni gastes nada sin que te lo diga.\n\
- Al acabar, di qué has cambiado, qué has comprobado y qué no.\n";

fn del_proyecto(nombre: &str) -> String {
    format!(
        "# {nombre}\n\n\
         Qué es: (en una o dos frases, y para quién)\n\n\
         ## Cómo se trabaja aquí\n\n\
         - Se arranca con: \n\
         - Se prueba con: \n\n\
         ## Normas\n\n\
         - Cambia lo justo y sigue el estilo de lo que ya hay.\n\
         - No toques: \n\
         - Antes de decir que está, pruébalo.\n"
    )
}

/// Con qué empieza el archivo que se le crea a esa IA.
pub fn plantilla(ia: Ia, donde: Donde, sitios: &Sitios) -> String {
    match donde {
        Donde::ParaTodo => di(DE_LA_PERSONA).into(),
        // En cuanto Claude tiene las suyas deja de leer las de todas: hay que traérselas.
        Donde::Proyecto if ia == Ia::Claude && sitios.proyecto.join("AGENTS.md").is_file() => {
            "@AGENTS.md\n\n# Solo para Claude\n\n- \n".into()
        }
        Donde::Proyecto => del_proyecto(&nombre_de(&sitios.proyecto)),
    }
}

// ---------------------------------------------------------------------------------------------
// Que todas lean lo mismo

#[derive(Debug, Clone, PartialEq)]
pub struct Paso {
    pub ruta: PathBuf,
    pub antes: Option<String>,
    pub despues: String,
    /// Qué se hace, en una frase.
    pub dice: String,
}

/// Si ese texto ya trae el otro archivo con una línea «@…».
fn trae(texto: &str, nombre: &str) -> bool {
    texto
        .split_whitespace()
        .any(|palabra| palabra.strip_prefix('@').is_some_and(|ruta| ruta.trim_start_matches("./") == nombre))
}

/// Lo que habría que escribir para que las que hay lean las mismas. Vacío, si ya las leen o si no hay ninguna.
pub fn las_mismas(ias: &[Ia], donde: Donde, sitios: &Sitios) -> Result<Vec<Paso>, Pega> {
    match donde {
        Donde::Proyecto => en_el_proyecto(ias, sitios),
        Donde::ParaTodo => para_todo(ias, sitios),
    }
}

/// En un proyecto manda `AGENTS.md`, que leen casi todas. Claude y Gemini se lo traen con una línea «@».
fn en_el_proyecto(ias: &[Ia], sitios: &Sitios) -> Result<Vec<Paso>, Pega> {
    let en = |nombre: &str| sitios.proyecto.join(nombre);
    let (comun, de_claude, de_gemini) = (en("AGENTS.md"), en("CLAUDE.md"), en("GEMINI.md"));
    let lleno = |ruta: &Path| Ok::<_, Pega>(escribe::lee(ruta)?.filter(|texto| !texto.trim().is_empty()));
    let (hay_comun, hay_claude, hay_gemini) =
        (escribe::lee(&comun)?, escribe::lee(&de_claude)?, escribe::lee(&de_gemini)?);
    let mut pasos = vec![];
    let mut de_quien = None;
    let texto = match lleno(&comun)? {
        Some(texto) => texto,
        None => {
            // Quien lee un archivo que ya entiende no necesita nada: solo se mueve si hay alguien que se lo pierde.
            let leen_claude = |ia: &Ia| matches!(ia, Ia::Claude | Ia::OpenCode | Ia::Copilot | Ia::Grok);
            let leen_gemini = |ia: &Ia| matches!(ia, Ia::Gemini | Ia::Antigravity | Ia::Copilot);
            let (ruta, texto, todas) = match (lleno(&de_claude)?, lleno(&de_gemini)?) {
                (Some(texto), _) => (&de_claude, texto, ias.iter().all(leen_claude)),
                (None, Some(texto)) => (&de_gemini, texto, ias.iter().all(leen_gemini)),
                (None, None) => return Ok(vec![]),
            };
            if todas {
                return Ok(vec![]);
            }
            let nombre = nombre_de(ruta);
            pasos.push(Paso {
                ruta: comun,
                antes: hay_comun,
                despues: texto.clone(),
                dice: t!("Se crea con lo que hoy dice {nombre}, tal cual."),
            });
            de_quien = Some(ruta.clone());
            texto
        }
    };
    let mut trae_a = |ruta: &Path, antes: Option<String>, linea: &str, quien: &str| {
        let nombre = nombre_de(ruta);
        let (despues, dice) = match &antes {
            // Lo que decía ya está en el común.
            Some(suyo) if de_quien.as_deref() == Some(ruta) || suyo.trim() == texto.trim() => (
                format!("{linea}\n"),
                t!("Se queda en una línea, que trae AGENTS.md. Lo tuyo solo para {quien}, debajo."),
            ),
            Some(suyo) if !suyo.trim().is_empty() => {
                let salto = escribe::salto(suyo);
                let marca = if suyo.starts_with('\u{feff}') { "\u{feff}" } else { "" };
                (
                    format!("{marca}{linea}{salto}{salto}{}", suyo.trim_start_matches('\u{feff}')),
                    t!("Gana una línea arriba, que trae AGENTS.md. Lo que ya decía {nombre} sigue debajo."),
                )
            }
            _ => (format!("{linea}\n"), t!("Se crea con una línea, para que {quien} lea AGENTS.md.")),
        };
        pasos.push(Paso { ruta: ruta.into(), antes, despues, dice });
    };
    // Claude ya lee AGENTS.md si no tiene ninguna suya.
    let otras_de_claude = en(".claude/CLAUDE.md").is_file() || en("CLAUDE.local.md").is_file();
    let le_falta = hay_claude.as_deref().map_or(otras_de_claude, |suyo| !trae(suyo, "AGENTS.md"));
    if ias.contains(&Ia::Claude) && le_falta {
        trae_a(&de_claude, hay_claude, "@AGENTS.md", "Claude");
    }
    let ya_lo_busca = nombres_de_gemini(sitios).iter().any(|nombre| nombre == "AGENTS.md");
    let le_falta = !ya_lo_busca && hay_gemini.as_deref().is_none_or(|suyo| !trae(suyo, "AGENTS.md"));
    if (ias.contains(&Ia::Gemini) && le_falta) || de_quien.as_deref() == Some(&de_gemini) {
        trae_a(&de_gemini, hay_gemini, "@./AGENTS.md", "Gemini");
    }
    Ok(pasos)
}

/// Para todo no hay un archivo que lean todas: a las que no tienen se les da el de la primera que tenga. Claude y
/// Antigravity saben traerlo de su sitio; a las demás hay que copiárselo.
fn para_todo(ias: &[Ia], sitios: &Sitios) -> Result<Vec<Paso>, Pega> {
    let suyas = mira(ias, Donde::ParaTodo, sitios);
    let con_algo = |hoja: &&Hoja| !hoja.primeras.is_empty();
    let Some((de, origen)) = suyas.iter().find_map(|una| Some((una.ia, una.hojas.iter().find(con_algo)?.ruta.clone())))
    else {
        return Ok(vec![]);
    };
    let texto = escribe::lee(&origen)?.unwrap_or_default();
    let desde_casa = sitios.en_corto(&origen);
    let mut pasos: Vec<Paso> = vec![];
    let sin_nada = |una: &&Suyas| una.hojas.iter().all(|hoja| hoja.primeras.is_empty());
    let gemini_no_tiene = suyas.iter().filter(sin_nada).any(|una| una.ia == Ia::Gemini);
    for una in suyas.iter().filter(sin_nada) {
        // Antigravity lee también las de Gemini: con dárselas a uno, las tendría dos veces.
        if una.ia == Ia::Antigravity && gemini_no_tiene {
            continue;
        }
        let quien = una.ia.nombre();
        let se_trae = desde_casa.starts_with("~/") && !desde_casa.contains(' ');
        let (despues, dice) = match una.ia {
            Ia::Claude if se_trae => (
                format!("@{desde_casa}\n"),
                t!("Una línea que trae las de {}: siempre serán las mismas.", de.nombre()),
            ),
            Ia::Antigravity if se_trae => (
                format!("@[Mis instrucciones]({desde_casa})\n"),
                t!("Una línea que trae las de {}: siempre serán las mismas.", de.nombre()),
            ),
            _ => (
                texto.clone(),
                t!(
                    "Una copia de las de {}. Si luego cambias unas, las otras no se enteran: {quien} no sabe traerlas de otro sitio.",
                    de.nombre()
                ),
            ),
        };
        pasos.push(Paso { ruta: una.seria.clone(), antes: escribe::lee(&una.seria)?, despues, dice });
    }
    Ok(pasos)
}

/// Escribe lo que se ha enseñado, y solo si todo sigue como se enseñó.
pub fn escribe_los_pasos(pasos: &[Paso]) -> Result<(), Pega> {
    for paso in pasos {
        if escribe::lee(&paso.ruta)? != paso.antes {
            return Err(Pega::HaCambiado(t!(
                "{} ha cambiado mientras tanto. No he escrito nada.",
                nombre_de(&paso.ruta)
            )));
        }
    }
    pasos.iter().try_for_each(|paso| escribe::cambia_lo_visto(&paso.ruta, paso.antes.as_deref(), &paso.despues))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::{Carpeta, pon};

    const TODAS: [Ia; 7] = [Ia::Claude, Ia::Codex, Ia::Antigravity, Ia::Copilot, Ia::OpenCode, Ia::Grok, Ia::Gemini];

    fn casa(nombre: &str, archivos: &[(&str, &str)]) -> (Carpeta, Sitios) {
        let base = Carpeta::nueva(&format!("instrucciones-{nombre}"));
        std::fs::create_dir_all(base.join("obra")).unwrap();
        archivos.iter().for_each(|(ruta, texto)| pon(&base, ruta, texto));
        let sitios = Sitios::de(&base, &base.join("obra"));
        (base, sitios)
    }

    /// De cada una, lo que lee, en corto.
    fn leen(donde: Donde, sitios: &Sitios) -> Vec<(Ia, String)> {
        let rutas =
            |una: &Suyas| una.hojas.iter().map(|hoja| sitios.en_corto(&hoja.ruta)).collect::<Vec<_>>().join(" ");
        mira(&TODAS, donde, sitios).iter().map(|una| (una.ia, rutas(una))).collect()
    }

    fn lee(sitios: &Sitios, ruta: &str) -> String {
        std::fs::read_to_string(sitios.proyecto.join(ruta)).unwrap_or_default()
    }

    #[test]
    fn cada_una_lee_lo_suyo() {
        let (_base, sitios) = casa(
            "cada-una",
            &[
                ("obra/AGENTS.md", "común"),
                ("obra/CLAUDE.md", "de claude"),
                (".claude/CLAUDE.md", "para todo"),
                (".gemini/GEMINI.md", "para todo"),
            ],
        );
        assert_eq!(
            leen(Donde::Proyecto, &sitios),
            [
                (Ia::Claude, "CLAUDE.md".into()),
                (Ia::Codex, "AGENTS.md".into()),
                (Ia::Antigravity, "AGENTS.md".into()),
                (Ia::Copilot, "AGENTS.md CLAUDE.md".into()),
                (Ia::OpenCode, "AGENTS.md".into()),
                (Ia::Grok, "AGENTS.md CLAUDE.md".into()),
                (Ia::Gemini, String::new()),
            ]
        );
        assert_eq!(
            leen(Donde::ParaTodo, &sitios),
            [
                (Ia::Claude, "~/.claude/CLAUDE.md".into()),
                (Ia::Codex, String::new()),
                (Ia::Antigravity, "~/.gemini/GEMINI.md".into()),
                (Ia::Copilot, String::new()),
                // Sin las suyas, coge las de Claude.
                (Ia::OpenCode, "~/.claude/CLAUDE.md".into()),
                (Ia::Grok, String::new()),
                (Ia::Gemini, "~/.gemini/GEMINI.md".into()),
            ]
        );
    }

    #[test]
    fn claude_lee_las_de_todas_solo_si_no_tiene_ninguna_suya() {
        let (base, sitios) = casa("claude", &[("obra/AGENTS.md", "común")]);
        assert_eq!(leen(Donde::Proyecto, &sitios)[0].1, "AGENTS.md");
        let quien = mira(&[Ia::Claude, Ia::Codex, Ia::Gemini], Donde::Proyecto, &sitios);
        assert_eq!(quien_mas(&quien[0], &quien), [Ia::Codex]);
        pon(&base, "obra/CLAUDE.local.md", "mío");
        assert_eq!(leen(Donde::Proyecto, &sitios)[0].1, "CLAUDE.local.md");
    }

    #[test]
    fn a_gemini_se_le_puede_decir_que_lea_otro() {
        let (_base, sitios) = casa(
            "gemini",
            &[
                ("obra/AGENTS.md", "común"),
                (".gemini/settings.json", r#"{ "context": { "fileName": ["AGENTS.md", "GEMINI.md"] } } // vale"#),
            ],
        );
        assert_eq!(leen(Donde::Proyecto, &sitios)[6].1, "AGENTS.md");
        assert!(las_mismas(&TODAS, Donde::Proyecto, &sitios).unwrap().is_empty());
    }

    #[test]
    fn la_hoja_se_cuenta_en_corto() {
        let (_base, sitios) =
            casa("hoja", &[("obra/AGENTS.md", "\u{feff}# Obra\r\n\r\n<!-- nota -->\r\nuno\r\ndos\r\ntres\r\n")]);
        let hoja = &mira(&[Ia::Codex], Donde::Proyecto, &sitios)[0].hojas[0];
        assert_eq!((hoja.lineas, hoja.primeras.clone()), (6, vec!["# Obra".into(), "uno".into(), "dos".into()]));
    }

    #[test]
    fn con_solo_las_de_claude_se_pasan_a_las_de_todas() {
        let (_base, sitios) = casa("solo-claude", &[("obra/CLAUDE.md", "# Obra\r\n@memoria/a.md\r\n")]);
        // Si nadie se las pierde, no se propone nada.
        assert!(las_mismas(&[Ia::Claude, Ia::Copilot, Ia::Grok], Donde::Proyecto, &sitios).unwrap().is_empty());
        let pasos = las_mismas(&[Ia::Claude, Ia::Codex, Ia::Gemini], Donde::Proyecto, &sitios).unwrap();
        let rutas: Vec<String> = pasos.iter().map(|paso| sitios.en_corto(&paso.ruta)).collect();
        assert_eq!(rutas, ["AGENTS.md", "CLAUDE.md", "GEMINI.md"]);
        escribe_los_pasos(&pasos).unwrap();
        assert_eq!(lee(&sitios, "AGENTS.md"), "# Obra\r\n@memoria/a.md\r\n");
        assert_eq!(lee(&sitios, "CLAUDE.md"), "@AGENTS.md\n");
        assert_eq!(lee(&sitios, "GEMINI.md"), "@./AGENTS.md\n");
        assert!(las_mismas(&TODAS, Donde::Proyecto, &sitios).unwrap().is_empty());
    }

    #[test]
    fn con_dos_distintas_no_se_pierde_ninguna() {
        let (_base, sitios) = casa("dos", &[("obra/CLAUDE.md", "solo de claude\n"), ("obra/AGENTS.md", "de todas\n")]);
        let pasos = las_mismas(&[Ia::Claude, Ia::Codex], Donde::Proyecto, &sitios).unwrap();
        assert_eq!(pasos.len(), 1);
        escribe_los_pasos(&pasos).unwrap();
        assert_eq!(lee(&sitios, "CLAUDE.md"), "@AGENTS.md\n\nsolo de claude\n");
        assert_eq!(lee(&sitios, "AGENTS.md"), "de todas\n");
        assert!(las_mismas(&[Ia::Claude, Ia::Codex], Donde::Proyecto, &sitios).unwrap().is_empty());
    }

    #[test]
    fn si_algo_ha_cambiado_desde_que_se_enseno_no_se_escribe_nada() {
        let (base, sitios) = casa("cambia", &[("obra/CLAUDE.md", "uno\n")]);
        let pasos = las_mismas(&[Ia::Claude, Ia::Codex], Donde::Proyecto, &sitios).unwrap();
        pon(&base, "obra/CLAUDE.md", "dos\n");
        assert!(escribe_los_pasos(&pasos).is_err());
        assert!(!sitios.proyecto.join("AGENTS.md").exists());
        assert_eq!(lee(&sitios, "CLAUDE.md"), "dos\n");
    }

    #[test]
    fn para_todo_se_trae_si_sabe_y_si_no_se_copia() {
        let (_base, sitios) =
            casa("para-todo", &[(".codex/AGENTS.md", "las mías\n"), (".copilot/copilot-instructions.md", "otras\n")]);
        let pasos = las_mismas(&TODAS, Donde::ParaTodo, &sitios).unwrap();
        let hechos: Vec<(String, String)> =
            pasos.iter().map(|paso| (sitios.en_corto(&paso.ruta), paso.despues.clone())).collect();
        // Las de Copilot, que ya tiene, no se tocan.
        assert_eq!(
            hechos,
            [
                ("~/.claude/CLAUDE.md", "@~/.codex/AGENTS.md\n"),
                ("~/.config/opencode/AGENTS.md", "las mías\n"),
                ("~/.grok/rules/instrucciones.md", "las mías\n"),
                ("~/.gemini/GEMINI.md", "las mías\n"),
            ]
            .map(|(ruta, texto)| (ruta.to_string(), texto.to_string()))
        );
        assert!(pasos[1].dice.contains("copia"));
        escribe_los_pasos(&pasos).unwrap();
        assert!(las_mismas(&TODAS, Donde::ParaTodo, &sitios).unwrap().is_empty());
        // Sin Gemini, Antigravity sí sabe traerlas.
        std::fs::remove_file(sitios.gemini.join("GEMINI.md")).unwrap();
        let pasos = las_mismas(&[Ia::Codex, Ia::Antigravity], Donde::ParaTodo, &sitios).unwrap();
        assert_eq!(pasos[0].despues, "@[Mis instrucciones](~/.codex/AGENTS.md)\n");
    }

    #[test]
    fn la_plantilla_dice_algo_y_no_deja_a_claude_sin_las_de_todas() {
        let (base, sitios) = casa("plantilla", &[]);
        assert!(plantilla(Ia::Codex, Donde::Proyecto, &sitios).starts_with("# obra\n"));
        assert!(plantilla(Ia::Claude, Donde::ParaTodo, &sitios).contains("sin que te lo diga"));
        pon(&base, "obra/AGENTS.md", "común");
        assert!(trae(&plantilla(Ia::Claude, Donde::Proyecto, &sitios), "AGENTS.md"));
    }
}
