// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que una IA puede hacer cuando la persona se ha ido. Se contesta aquí, sin preguntar a nadie: lo de siempre dentro
//! de su carpeta, sí; y lo demás, no, aunque sea por no saber qué hace.
//!
//! Solo llega hasta donde la IA pregunta. Lo que haga por dentro un programa de los que sí puede lanzar no se ve desde
//! aquí, y a la persona se le dice.

use std::path::{Component, Path, PathBuf};

use super::ordenes;
use crate::idioma::t;
use crate::motor::herramienta::{self, Clase, FUERA_DEL_PROYECTO};
use crate::motor::{ClasePermiso, DICHO_POR_LUP, Permiso, texto};
use crate::puntos::es_secreto;

/// Por qué se le ha dicho que no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Publica,
    BorraRama,
    Pierde,
    Fuera,
    Claves,
    Delicado,
    Pregunta,
    NoSeSabe,
    /// El chat está encerrado en una carpeta, y eso cambia algo de fuera o no se sabe.
    Encerrada,
}

impl Motivo {
    /// Para el resumen, detrás de lo que quería hacer.
    pub fn dicho(self) -> &'static str {
        match self {
            Self::Publica => t!("saca cosas de este ordenador"),
            Self::BorraRama => t!("borra ramas"),
            Self::Pierde => t!("tira trabajo sin vuelta atrás"),
            Self::Fuera => t!("está fuera de la carpeta"),
            Self::Claves => t!("es un archivo de claves"),
            Self::Delicado => t!("es delicado"),
            Self::Pregunta => t!("era para ti"),
            Self::NoSeSabe => t!("no se sabe qué haría"),
            Self::Encerrada => t!("puede salirse de la carpeta en la que está encerrada"),
        }
    }

    /// Para la IA, que así busca otro camino.
    pub fn para_ella(self) -> String {
        let sigue = match self {
            Self::Pregunta => t!("Decide tú lo más prudente y apúntalo para contárselo al acabar."),
            Self::NoSeSabe => t!("Hazlo con órdenes sencillas, de una en una, o sin consola."),
            _ => t!("No busques otra manera de hacerlo: sigue sin eso y dilo al acabar."),
        };
        let porque = if self == Self::Pregunta { t!("no hay nadie para contestar") } else { self.dicho() };
        t!("{DICHO_POR_LUP} {porque}. La persona no está. {sigue}")
    }
}

/// Si eso lo puede hacer sin nadie delante.
pub fn mira(permiso: &Permiso, carpeta: &Path) -> Result<(), Motivo> {
    if permiso.clase != ClasePermiso::Accion {
        return Err(Motivo::Pregunta);
    }
    let (nombre, entrada) = (permiso.herramienta.as_str(), &permiso.entrada);
    if nombre == FUERA_DEL_PROYECTO {
        return Err(Motivo::Fuera);
    }
    if let Some(orden) = herramienta::orden_entera(nombre, entrada) {
        // Primero qué hace, que se entiende mejor que «es delicado».
        ordenes::mira(&orden, carpeta)?;
    } else {
        match herramienta::describe(nombre, entrada).clase {
            Clase::Edicion | Clase::Lectura | Clase::Busqueda => {
                let sueltas = ["file_path", "notebook_path", "path"].map(|clave| texto(entrada, clave));
                let varios = entrada["archivos"].as_array().into_iter().flatten();
                let varias = varios.flat_map(|uno| [texto(uno, "ruta"), texto(uno, "a")]);
                for ruta in sueltas.into_iter().chain(varias).filter(|ruta| !ruta.is_empty()) {
                    la_ruta(ruta, &[carpeta.to_path_buf()], carpeta)?;
                }
            }
            // Lo que busca sale del ordenador, pero a donde ya le manda todo lo demás. Abrir una página es otra cosa.
            Clase::Lista | Clase::Encargo => {}
            Clase::Web if nombre == "WebSearch" => {}
            _ => return Err(Motivo::NoSeSabe),
        }
    }
    if permiso.delicado { Err(Motivo::Delicado) } else { Ok(()) }
}

/// Una ruta escrita de cualquier manera. `desde` son las carpetas en las que puede estar al usarla.
pub fn la_ruta(escrita: &str, desde: &[PathBuf], carpeta: &Path) -> Result<(), Motivo> {
    let llana = escrita.replace('\\', "/");
    if es_de_claves(&llana) {
        return Err(Motivo::Claves);
    }
    for base in desde {
        let entera = entera(escrita, base).ok_or(Motivo::Fuera)?;
        let suya = esta_dentro(&entera, carpeta).ok_or(Motivo::Fuera)?;
        // Ahí se decide qué se ejecuta solo y hasta dónde llega ella: no es trabajo del proyecto.
        let de_dentro = |parte: &Component| matches!(parte, Component::Normal(nombre)
            if [".git", ".claude", ".codex", ".lup"].iter().any(|una| nombre.eq_ignore_ascii_case(una)));
        if suya.components().any(|parte| de_dentro(&parte)) {
            return Err(Motivo::Delicado);
        }
    }
    Ok(())
}

/// El de ejemplo no lleva ninguna, y un `tokens.rs` es código.
pub fn es_de_claves(ruta: &str) -> bool {
    const CODIGO: [&str; 16] = [
        "rs", "js", "mjs", "cjs", "ts", "tsx", "jsx", "py", "go", "java", "cs", "rb", "php", "css", "html", "md",
    ];
    let nombre = ruta.rsplit('/').next().unwrap_or(ruta).to_lowercase();
    if ["example", "sample", "template", "ejemplo", "dist"].iter().any(|fin| nombre.ends_with(&format!(".{fin}"))) {
        return false;
    }
    let en_su_sitio = ruta.to_lowercase().split('/').any(|parte| matches!(parte, ".ssh" | ".aws" | ".gnupg" | ".azure"));
    let es_codigo = !nombre.starts_with('.') && nombre.rsplit_once('.').is_some_and(|(_, fin)| CODIGO.contains(&fin));
    en_su_sitio || (es_secreto(ruta) && !es_codigo)
}

/// La ruta entera, sin «..». Nada si no se puede saber cuál es.
fn entera(escrita: &str, desde: &Path) -> Option<PathBuf> {
    let llana = escrita.trim_start_matches(r"\\?\").replace('\\', "/");
    let letra = |de: &str| de.chars().next().filter(char::is_ascii_alphabetic);
    let junta = if let Some(resto) = llana.strip_prefix('/') {
        // Git Bash llama «/c/casa» a «C:\casa». Lo demás que empieza así no está en la carpeta de nadie.
        let (unidad, dentro) = resto.split_once('/').unwrap_or((resto, ""));
        let unidad = letra(unidad).filter(|_| unidad.len() == 1)?;
        PathBuf::from(format!("{unidad}:/{dentro}"))
    } else if llana.as_bytes().get(1) == Some(&b':') {
        letra(&llana)?;
        // «C:casa» depende de por dónde vaya esa unidad.
        (llana.as_bytes().get(2) == Some(&b'/')).then(|| PathBuf::from(&llana))?
    } else if llana.starts_with('~') {
        return None;
    } else {
        desde.join(&llana)
    };
    let mut limpia = PathBuf::new();
    for parte in junta.components() {
        match parte {
            Component::CurDir => {}
            Component::ParentDir => {
                if !limpia.pop() {
                    return None;
                }
            }
            otra => limpia.push(otra),
        }
    }
    Some(limpia)
}

/// Lo que hay de la carpeta hasta ahí. También se mira en el disco: un acceso de dentro puede llevar a otro sitio.
fn esta_dentro(ruta: &Path, carpeta: &Path) -> Option<PathBuf> {
    let suya = resto(ruta, &entera(&carpeta.to_string_lossy(), carpeta)?)?;
    let la_que_hay = ruta.ancestors().find(|una| una.exists())?;
    if let (Ok(de_verdad), Ok(raiz)) = (la_que_hay.canonicalize(), carpeta.canonicalize()) {
        resto(&de_verdad, &raiz)?;
    }
    Some(suya)
}

/// Para Windows, «C:\Casa» y «c:\casa» son la misma.
fn resto(ruta: &Path, raiz: &Path) -> Option<PathBuf> {
    let mut partes = ruta.components();
    for suya in raiz.components() {
        let parte = partes.next()?;
        if parte.as_os_str().to_string_lossy().to_lowercase() != suya.as_os_str().to_string_lossy().to_lowercase() {
            return None;
        }
    }
    Some(partes.collect())
}

#[cfg(test)]
mod pruebas {
    use serde_json::{Value, json};

    use super::*;

    fn pide(herramienta: &str, entrada: Value) -> Permiso {
        Permiso {
            id: "1".into(),
            herramienta: herramienta.into(),
            entrada,
            opciones: vec![],
            clase: ClasePermiso::Accion,
            de: None,
            avisos: vec![],
            delicado: false,
            para_contestar: Value::Null,
        }
    }

    fn casa() -> &'static Path {
        Path::new(r"C:\casa\pan")
    }

    #[test]
    fn los_archivos_de_la_carpeta_si_y_los_demas_no() {
        let edita = |ruta: &str| mira(&pide("Edit", json!({"file_path": ruta, "old_string": "a", "new_string": "b"})), casa());
        for si in ["carta.md", r"C:\casa\pan\web\base.css", "c:/CASA/pan/a.rs", "/c/casa/pan/a.rs", "web/../carta.md", "src/tokens.rs", ".env.example"] {
            assert_eq!(edita(si), Ok(()), "{si}");
        }
        for fuera in [r"C:\casa\otra\a.rs", "../otra/a.rs", r"D:\a", "~/.bashrc", "/etc/hosts", r"\\servidor\a", "C:a.rs", r"C:\casa\pan2\a.rs"] {
            assert_eq!(edita(fuera), Err(Motivo::Fuera), "{fuera}");
        }
        for claves in [".env", "web/.env.local", "servidor.pem", "id_ed25519", "credentials.json", r"C:\casa\pan\.ssh\config"] {
            assert_eq!(edita(claves), Err(Motivo::Claves), "{claves}");
        }
        for delicado in [".git/hooks/pre-commit", ".claude/settings.json"] {
            assert_eq!(edita(delicado), Err(Motivo::Delicado), "{delicado}");
        }
        // Codex los dice todos juntos.
        let varios = json!({"archivos": [{"ruta": "a.rs"}, {"ruta": "b.rs", "a": "../b.rs"}]});
        assert_eq!(mira(&pide("Edit", varios), casa()), Err(Motivo::Fuera));
    }

    #[test]
    fn nunca_se_dice_que_si_a_lo_delicado_ni_se_contesta_por_la_persona() {
        let delicado = Permiso { delicado: true, ..pide("Bash", json!({"command": "ls"})) };
        assert_eq!(mira(&delicado, casa()), Err(Motivo::Delicado));
        let pregunta = Permiso { clase: ClasePermiso::Preguntas(vec![]), ..pide("AskUserQuestion", json!({})) };
        assert_eq!(mira(&pregunta, casa()), Err(Motivo::Pregunta));
        let plan = Permiso { clase: ClasePermiso::Plan("Uno".into()), ..pide("ExitPlanMode", json!({})) };
        assert_eq!(mira(&plan, casa()), Err(Motivo::Pregunta));
        // De lo que no se conoce no se sabe qué haría.
        assert_eq!(mira(&pide("mcp__correo__manda", json!({"a": "ana@ejemplo.es"})), casa()), Err(Motivo::NoSeSabe));
        assert_eq!(mira(&pide("WebFetch", json!({"url": "https://ejemplo.es"})), casa()), Err(Motivo::NoSeSabe));
        assert_eq!(mira(&pide("WebSearch", json!({"query": "pan de molde"})), casa()), Ok(()));
        assert_eq!(mira(&pide(FUERA_DEL_PROYECTO, json!({})), casa()), Err(Motivo::Fuera));
    }

    #[test]
    fn un_acceso_que_sale_de_la_carpeta_esta_fuera() {
        use crate::repo::pruebas::{Carpeta, enlaza, pon};
        let (obra, otra) = (Carpeta::nueva("limites"), Carpeta::nueva("limites-fuera"));
        pon(&otra, "suyo.txt", "de otro sitio");
        enlaza(&obra.join("acceso"), &otra);
        let mira = |ruta: &str| la_ruta(ruta, &[obra.to_path_buf()], &obra);
        assert_eq!(mira("acceso/suyo.txt"), Err(Motivo::Fuera));
        assert_eq!(mira("acceso/nuevo.txt"), Err(Motivo::Fuera));
        assert_eq!(mira("nuevo/otro.txt"), Ok(()));
    }
}
