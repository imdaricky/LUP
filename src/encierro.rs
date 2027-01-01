// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un chat encerrado en una carpeta: los archivos de fuera no los cambia, y se le dice por qué.
//!
//! Vale para las herramientas que dicen qué archivo van a tocar. Una orden de consola puede escribir en cualquier parte
//! y desde aquí no se sabe dónde: por esas se pregunta siempre. Es un aviso, no una barrera.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::idioma::t;
use crate::motor::herramienta::{Clase, describe, nombre_de_archivo};
use crate::motor::texto;
use crate::red;

/// Lo que hay que saber de cada permiso que se pide estando encerrado.
pub const NO_ES_BARRERA: &str = "podría tocar algo de fuera, y eso Lup no lo ve.";

#[derive(Debug, Clone, PartialEq)]
pub struct Encierro {
    proyecto: PathBuf,
    /// Desde el proyecto, con «/» y sin la del final.
    carpeta: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Juicio {
    /// No cambia nada, o lo que cambia está dentro: sigue como si no hubiera encierro.
    Deja,
    /// No, y por qué. Lo lee la IA.
    No(String),
    /// No se sabe lo que puede tocar: que lo diga la persona.
    Pregunta,
}

impl Encierro {
    pub fn nuevo(proyecto: &Path, carpeta: &str) -> Self {
        Self { proyecto: proyecto.into(), carpeta: carpeta.into() }
    }

    pub fn mira(&self, herramienta: &str, entrada: &Value) -> Juicio {
        match describe(herramienta, entrada).clase {
            Clase::Lectura | Clase::Busqueda | Clase::Web | Clase::Lista | Clase::Encargo => Juicio::Deja,
            Clase::Orden => Juicio::Pregunta,
            Clase::Otra if NO_CAMBIAN_NADA.contains(&herramienta) => Juicio::Deja,
            Clase::Otra => Juicio::Pregunta,
            Clase::Edicion => {
                let rutas = las_que_toca(entrada);
                match rutas.iter().find(|ruta| !self.es_dentro(ruta) && !es_un_plan(ruta)) {
                    // Si no dice cuál, no se sabe.
                    None if rutas.is_empty() => Juicio::Pregunta,
                    None => Juicio::Deja,
                    Some(ruta) => Juicio::No(self.porque(ruta)),
                }
            }
        }
    }

    fn porque(&self, ruta: &str) -> String {
        t!(
            "Este chat está encerrado en la carpeta «{}»: la persona no quiere que cambies nada de fuera, y «{}» está \
             fuera. No lo intentes de otra manera. Si hace falta cambiarlo, díselo y que decida.",
            self.carpeta,
            nombre_de_archivo(ruta),
        )
    }

    /// Donde de verdad acabaría escribiendo, contando con los «..» y con los enlaces a otras carpetas.
    fn es_dentro(&self, ruta: &str) -> bool {
        let Some(ruta) = red::desde(&self.proyecto, ruta) else { return false };
        de_verdad(&ruta).starts_with(de_verdad(&self.proyecto.join(&self.carpeta)))
    }
}

/// Las de Claude que no tocan ningún archivo, o que solo hablan con la persona.
const NO_CAMBIAN_NADA: [&str; 15] = [
    "AskUserQuestion", "ExitPlanMode", "EnterPlanMode", "Skill", "ToolSearch", "TaskGet", "TaskList", "TaskOutput",
    "TaskStop", "BashOutput", "KillShell", "ListMcpResourcesTool", "ReadMcpResourceTool", "LSP", "SendMessage",
];

/// Todos los archivos que dice que va a tocar, y adónde los lleva si los mueve.
fn las_que_toca(entrada: &Value) -> Vec<&str> {
    let sueltas = ["file_path", "notebook_path"].map(|clave| texto(entrada, clave));
    let juntas = entrada["archivos"].as_array().into_iter().flatten().flat_map(|uno| [texto(uno, "ruta"), texto(uno, "a")]);
    sueltas.into_iter().chain(juntas).filter(|ruta| !ruta.is_empty()).collect()
}

/// El plan de Claude es un archivo suyo, en su carpeta: sin él no puede planear.
fn es_un_plan(ruta: &str) -> bool {
    let Some(casa) = std::env::home_dir() else { return false };
    let ruta = sin_vueltas(Path::new(ruta));
    ruta.extension().is_some_and(|final_| final_ == "md") && ruta.parent() == Some(&casa.join(".claude").join("plans"))
}

/// La ruta a la que lleva. De lo que aún no existe, se mira la carpeta más honda que sí.
fn de_verdad(ruta: &Path) -> PathBuf {
    let ruta = sin_vueltas(ruta);
    for hay in ruta.ancestors() {
        if let Ok(entera) = hay.canonicalize() {
            return ruta.strip_prefix(hay).map_or(entera.clone(), |resto| entera.join(resto));
        }
    }
    ruta
}

/// Sin «.» ni «..», como la entiende Windows: «a\enlace\..» es «a», vaya adonde vaya el enlace.
fn sin_vueltas(ruta: &Path) -> PathBuf {
    let mut limpia = PathBuf::new();
    for trozo in ruta.components() {
        match trozo {
            Component::CurDir => {}
            Component::ParentDir => drop(limpia.pop()),
            otro => limpia.push(otro),
        }
    }
    limpia
}

#[cfg(test)]
mod pruebas {
    use serde_json::{Value, json};

    use super::{Encierro, Juicio};
    use crate::repo::pruebas::{Carpeta, enlaza, pon};

    fn edita(encierro: &Encierro, ruta: impl ToString) -> Juicio {
        encierro.mira("Edit", &json!({"file_path": ruta.to_string()}))
    }

    #[test]
    fn dentro_se_deja_y_fuera_se_niega_diciendo_por_que() {
        let base = Carpeta::nueva("encierro");
        pon(&base, "src/motor/uno.rs", "uno\n");
        pon(&base, "src-viejo/dos.rs", "dos\n");
        let encierro = Encierro::nuevo(&base, "src");
        let entera = |ruta: &str| base.join(ruta).to_string_lossy().into_owned();
        let bien = ["src/motor/uno.rs".into(), entera("src/motor/uno.rs"), entera("src/nueva/carpeta/tres.rs"),
            entera("SRC/motor/UNO.rs"), entera("src/motor/../otro.rs"), entera("src").replace('\\', "/") + "/a.rs"];
        for ruta in bien {
            assert_eq!(edita(&encierro, &ruta), Juicio::Deja, "{ruta}");
        }
        let mal = ["LEEME.md".into(), entera("src-viejo/dos.rs"), entera("src/../LEEME.md"), entera("src/motor/../../x.rs"),
            r"C:\Windows\win.ini".into(), r"\\malo\src\x.rs".into(), "~/src/x.rs/../../y".into()];
        for ruta in mal {
            assert!(matches!(edita(&encierro, &ruta), Juicio::No(_)), "{ruta}");
        }
        let Juicio::No(porque) = edita(&encierro, "docs/LEEME.md") else { panic!() };
        assert!(porque.contains("«src»") && porque.contains("«LEEME.md»"), "{porque}");
    }

    #[test]
    fn por_un_enlace_no_se_sale() {
        let (base, fuera) = (Carpeta::nueva("encierro-enlace"), Carpeta::nueva("encierro-enlace-fuera"));
        pon(&base, "src/uno.rs", "uno\n");
        enlaza(&base.join("src").join("acceso"), &fuera);
        let encierro = Encierro::nuevo(&base, "src");
        for ruta in ["src/acceso/x.rs", "src/acceso/nueva/x.rs"] {
            assert!(matches!(edita(&encierro, ruta), Juicio::No(_)), "{ruta}");
        }
    }

    #[test]
    fn de_varios_archivos_basta_con_que_uno_este_fuera() {
        let base = Carpeta::nueva("encierro-varios");
        pon(&base, "src/uno.rs", "uno\n");
        let encierro = Encierro::nuevo(&base, "src");
        let mira = |archivos: Value| encierro.mira("Edit", &json!({"archivos": archivos}));
        assert_eq!(mira(json!([{"ruta": "src/uno.rs"}, {"ruta": "src/dos.rs", "a": "src/tres.rs"}])), Juicio::Deja);
        assert!(matches!(mira(json!([{"ruta": "src/uno.rs"}, {"ruta": "x.rs"}])), Juicio::No(_)));
        // Llevárselo fuera también es cambiar algo de fuera.
        assert!(matches!(mira(json!([{"ruta": "src/uno.rs", "a": "uno.rs"}])), Juicio::No(_)));
        assert_eq!(mira(json!([])), Juicio::Pregunta);
    }

    #[test]
    fn por_lo_que_no_se_sabe_que_toca_se_pregunta_siempre() {
        let encierro = Encierro::nuevo(std::path::Path::new(r"C:\casa"), "src");
        for herramienta in ["Bash", "PowerShell", "Monitor", "mcp__disco__write_file", "EnterWorktree", "algo_nuevo"] {
            assert_eq!(encierro.mira(herramienta, &json!({"command": "ls"})), Juicio::Pregunta, "{herramienta}");
        }
        for herramienta in ["Read", "Grep", "WebSearch", "Agent", "TodoWrite", "AskUserQuestion", "Skill"] {
            assert_eq!(encierro.mira(herramienta, &json!({"file_path": "/otra"})), Juicio::Deja, "{herramienta}");
        }
    }
}
