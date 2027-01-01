// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El árbol de archivos de la barra lateral: lo que hay en las carpetas abiertas, leído del disco, y los renglones que
//! salen. De una carpeta cerrada no se lee nada hasta que se abre: en `node_modules` puede haber cien mil archivos.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::repo;

/// Cada carpeta leída, con lo que tiene dentro y ya en su orden. La del proyecto es «».
#[derive(Debug, Default, PartialEq)]
pub struct Arbol(HashMap<String, Vec<Hijo>>);

#[derive(Debug, Clone, PartialEq)]
struct Hijo {
    nombre: String,
    carpeta: bool,
    /// Git no lo sigue a propósito, como `.env` o `node_modules`: sale atenuado y al final de lo suyo.
    aparte: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Renglon {
    /// Desde el proyecto y con «/».
    pub ruta: String,
    pub nombre: String,
    pub nivel: usize,
    pub que: Que,
    pub aparte: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    Carpeta { abierta: bool },
    Archivo,
    /// Lo que se está creando: aún no tiene nombre.
    PorNombrar,
}

impl Arbol {
    /// `sabidos` son los archivos que ya se conocen, en orden: de ellos no hace falta preguntarle nada a git.
    pub fn lee(raiz: &Path, abiertas: &HashSet<String>, sabidos: &[String]) -> Self {
        let mut carpetas = HashMap::new();
        let mut por_ver = vec![String::new()];
        while let Some(carpeta) = por_ver.pop() {
            let hijos = lo_que_hay_en(&raiz.join(&carpeta));
            let dentro = hijos.iter().filter(|hijo| hijo.carpeta).map(|hijo| une(&carpeta, &hijo.nombre));
            por_ver.extend(dentro.filter(|ruta| abiertas.contains(ruta)));
            carpetas.insert(carpeta, hijos);
        }
        let todas = carpetas.iter().flat_map(|(carpeta, hijos)| hijos.iter().map(move |hijo| (carpeta, hijo)));
        let sueltas: Vec<String> = todas
            .map(|(carpeta, hijo)| (une(carpeta, &hijo.nombre), hijo.carpeta))
            .filter(|(ruta, es_carpeta)| !se_sabe(sabidos, ruta, *es_carpeta))
            .map(|(ruta, _)| ruta)
            .collect();
        let aparte = repo::aparte(raiz, &sueltas);
        for (carpeta, hijos) in &mut carpetas {
            hijos.iter_mut().for_each(|hijo| hijo.aparte = aparte.contains(&une(carpeta, &hijo.nombre)));
            // Las carpetas primero, y sin mirar las mayúsculas, para que «LEEME» no se vaya arriba del todo.
            hijos.sort_by_cached_key(|hijo| (!hijo.carpeta, hijo.aparte, hijo.nombre.to_lowercase()));
        }
        Self(carpetas)
    }

    pub fn leido(&self) -> bool {
        !self.0.is_empty()
    }

    /// Los renglones de lo que está abierto. En la carpeta `por_nombrar` se deja sitio para escribir un nombre.
    pub fn visibles(&self, abiertas: &HashSet<String>, por_nombrar: Option<&str>) -> Vec<Renglon> {
        let mut renglones = Vec::new();
        self.baja("", 0, abiertas, por_nombrar, &mut renglones);
        renglones
    }

    fn baja(
        &self,
        carpeta: &str,
        nivel: usize,
        abiertas: &HashSet<String>,
        por_nombrar: Option<&str>,
        renglones: &mut Vec<Renglon>,
    ) {
        if por_nombrar == Some(carpeta) {
            let que = Que::PorNombrar;
            renglones.push(Renglon { ruta: carpeta.into(), nombre: String::new(), nivel, que, aparte: false });
        }
        for hijo in self.0.get(carpeta).into_iter().flatten() {
            let ruta = une(carpeta, &hijo.nombre);
            let abierta = hijo.carpeta && abiertas.contains(&ruta);
            let que = if hijo.carpeta { Que::Carpeta { abierta } } else { Que::Archivo };
            renglones.push(Renglon { ruta: ruta.clone(), nombre: hijo.nombre.clone(), nivel, que, aparte: hijo.aparte });
            if abierta {
                self.baja(&ruta, nivel + 1, abiertas, por_nombrar, renglones);
            }
        }
    }
}

fn lo_que_hay_en(carpeta: &Path) -> Vec<Hijo> {
    let entradas = std::fs::read_dir(carpeta).into_iter().flatten().flatten();
    let hijos = entradas.filter_map(|entrada| {
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        let tipo = entrada.file_type().ok()?;
        // De un acceso a otro sitio solo se sabe si es una carpeta yendo a verlo.
        let carpeta = tipo.is_dir() || (tipo.is_symlink() && entrada.path().is_dir());
        (nombre != ".git").then_some(Hijo { nombre, carpeta, aparte: false })
    });
    hijos.collect()
}

/// Si git ya cuenta con ello: es uno de los suyos, o una carpeta con algo suyo dentro.
fn se_sabe(sabidos: &[String], ruta: &str, es_carpeta: bool) -> bool {
    let sabe = |ruta: &str| sabidos.binary_search_by(|otra| otra.as_str().cmp(ruta)).is_ok();
    if sabe(ruta) || hasta(ruta).iter().any(|carpeta| sabe(carpeta)) {
        // Lo segundo es un proyecto metido en otro: git lo da entero, y de lo de dentro no quiere saber nada.
        return true;
    }
    let dentro = format!("{ruta}/");
    let primero = sabidos.partition_point(|otra| otra.as_str() < dentro.as_str());
    es_carpeta && sabidos.get(primero).is_some_and(|otra| otra.starts_with(&dentro))
}

pub fn une(carpeta: &str, nombre: &str) -> String {
    if carpeta.is_empty() { nombre.to_string() } else { format!("{carpeta}/{nombre}") }
}

/// La carpeta en la que está. La del proyecto es «».
pub fn carpeta_de(ruta: &str) -> &str {
    ruta.rsplit_once('/').map_or("", |(carpeta, _)| carpeta)
}

/// Las carpetas que hay que abrir para que se vea un archivo.
pub fn hasta(ruta: &str) -> Vec<String> {
    ruta.match_indices('/').map(|(ix, _)| ruta[..ix].to_string()).collect()
}

/// Dónde queda algo cuando `de` pasa a llamarse `a`, si es eso mismo o está dentro.
pub fn mudada(ruta: &str, de: &str, a: &str) -> Option<String> {
    let resto = ruta.strip_prefix(de)?;
    (resto.is_empty() || resto.starts_with('/')).then(|| format!("{a}{resto}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flecha {
    Arriba,
    Abajo,
    Izquierda,
    Derecha,
}

/// Lo que hace una flecha en la lista.
#[derive(Debug, PartialEq)]
pub enum Paso {
    Elige(String),
    Abre(String),
    Cierra(String),
}

pub fn con_la_flecha(renglones: &[Renglon], elegido: Option<&str>, flecha: Flecha) -> Option<Paso> {
    let elige = |renglon: &Renglon| Paso::Elige(renglon.ruta.clone());
    let Some(aqui) = elegido.and_then(|elegido| renglones.iter().position(|renglon| renglon.ruta == elegido)) else {
        let primero = if flecha == Flecha::Arriba { renglones.last() } else { renglones.first() };
        return primero.map(elige);
    };
    let este = &renglones[aqui];
    match (flecha, este.que) {
        (Flecha::Arriba, _) => aqui.checked_sub(1).map(|otro| elige(&renglones[otro])),
        (Flecha::Abajo, _) => renglones.get(aqui + 1).map(elige),
        (Flecha::Derecha, Que::Carpeta { abierta: false }) => Some(Paso::Abre(este.ruta.clone())),
        // Ya abierta, entra en ella.
        (Flecha::Derecha, Que::Carpeta { .. }) => {
            renglones.get(aqui + 1).filter(|otro| otro.nivel > este.nivel).map(elige)
        }
        (Flecha::Derecha, _) => None,
        (Flecha::Izquierda, Que::Carpeta { abierta: true }) => Some(Paso::Cierra(este.ruta.clone())),
        (Flecha::Izquierda, _) => {
            Some(carpeta_de(&este.ruta)).filter(|carpeta| !carpeta.is_empty()).map(|carpeta| Paso::Elige(carpeta.into()))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::{Carpeta, guarda_todo, pon, repo_de_usar_y_tirar};

    fn abiertas(cuales: &[&str]) -> HashSet<String> {
        cuales.iter().map(ToString::to_string).collect()
    }

    /// Un renglón por línea, con su sangría. Lo atenuado, con «~».
    fn dibujo(base: &Path, cuales: &[&str]) -> Vec<String> {
        let abiertas = abiertas(cuales);
        let arbol = Arbol::lee(base, &abiertas, &repo::archivos(base));
        let uno = |r: Renglon| format!("{}{}{}", " ".repeat(r.nivel), if r.aparte { "~" } else { "" }, r.nombre);
        arbol.visibles(&abiertas, None).into_iter().map(uno).collect()
    }

    #[test]
    fn carpetas_primero_y_solo_lo_abierto() {
        let base = Carpeta::nueva("arbol");
        for ruta in ["LEEME.md", "src/tema.rs", "src/motor/mod.rs", "Docs/b.md", "a.txt"] {
            pon(&base, ruta, "");
        }
        assert_eq!(dibujo(&base, &[]), ["Docs", "src", "a.txt", "LEEME.md"]);
        assert_eq!(dibujo(&base, &["src"]), ["Docs", "src", " motor", " tema.rs", "a.txt", "LEEME.md"]);
        // Una carpeta abierta dentro de otra cerrada no asoma, ni se lee.
        assert_eq!(dibujo(&base, &["src/motor"]).len(), 4);
        assert_eq!(Arbol::lee(&base, &abiertas(&["src/motor"]), &[]).0.len(), 1);
        assert_eq!(hasta("src/motor/mod.rs"), ["src", "src/motor"]);
        assert!(hasta("a.txt").is_empty());
    }

    #[test]
    fn se_ven_las_carpetas_vacias_y_lo_que_git_no_sigue_va_atenuado_y_al_final() {
        let base = repo_de_usar_y_tirar("arbol");
        for ruta in ["LEEME.md", "app/a.js", "app/salida.log", ".env", "node_modules/react/index.js", "zeta.txt"] {
            pon(&base, ruta, "");
        }
        // Lo que se guardó en git se sigue viendo como los demás, aunque la regla diga que no se siga.
        pon(&base, "build/leeme.txt", "");
        guarda_todo(&base, "base");
        std::fs::create_dir_all(base.join("vacia/dentro")).unwrap();
        pon(&base, "build/pagina.html", "");
        pon(&base, ".gitignore", ".env\nnode_modules/\n*.log\nbuild/\n");
        crate::repo::pruebas::saca_de_git(&base, &[".env", "node_modules", "app/salida.log"]);

        let cerrado = ["app", "build", "vacia", "~node_modules", ".gitignore", "LEEME.md", "zeta.txt", "~.env"];
        assert_eq!(dibujo(&base, &[]), cerrado);
        let abierto = dibujo(&base, &["app", "build", "vacia", "node_modules"]);
        for dentro in [[" a.js", " ~salida.log"], [" leeme.txt", " ~pagina.html"]] {
            assert!(abierto.windows(2).any(|dos| dos == dentro), "{abierto:?}");
        }
        assert!(abierto.contains(&" dentro".to_string()) && abierto.contains(&" ~react".to_string()), "{abierto:?}");
        // Nada de esto se cuela en «@», en Ctrl P ni en lo que se busca.
        assert!(!repo::archivos(&base).iter().any(|ruta| ruta.contains("node_modules") || ruta == ".env"));
    }

    #[test]
    fn sin_git_lo_escondido_tambien_va_aparte() {
        let base = Carpeta::nueva("arbol-sin-git");
        for ruta in [".env", "node_modules/react/index.js", "web/base.css", "web/.oculto"] {
            pon(&base, ruta, "");
        }
        std::fs::create_dir(base.join("nueva")).unwrap();
        assert_eq!(dibujo(&base, &["web"]), ["nueva", "web", " base.css", " ~.oculto", "~node_modules", "~.env"]);
        assert_eq!(dibujo(&base, &["node_modules"])[3], " ~react");
    }

    #[test]
    fn un_proyecto_dentro_de_otro_se_puede_abrir() {
        let base = repo_de_usar_y_tirar("arbol-anidado");
        pon(&base, "LEEME.md", "");
        pon(&base, ".env", "");
        pon(&base, ".gitignore", ".env\n");
        guarda_todo(&base, "base");
        pon(&base, "modulo/x.txt", "");
        crate::repo::pruebas::como_modulo(&base, "modulo");
        // Por lo de dentro no se puede preguntar a git, y eso no tiene que estropear lo de fuera.
        assert_eq!(dibujo(&base, &["modulo"]), ["modulo", " x.txt", ".gitignore", "LEEME.md", "~.env"]);
    }

    fn renglones(cuales: &[(&str, Option<bool>)]) -> Vec<Renglon> {
        let uno = |(ruta, abierta): &(&str, Option<bool>)| Renglon {
            ruta: ruta.to_string(),
            nombre: ruta.rsplit('/').next().unwrap().into(),
            nivel: ruta.matches('/').count(),
            que: abierta.map_or(Que::Archivo, |abierta| Que::Carpeta { abierta }),
            aparte: false,
        };
        cuales.iter().map(uno).collect()
    }

    #[test]
    fn las_flechas_pasean_abren_y_cierran() {
        use Flecha::{Abajo, Arriba, Derecha, Izquierda};
        let lista = renglones(&[("src", Some(true)), ("src/a.rs", None), ("web", Some(false)), ("z.md", None)]);
        let elige = |ruta: &str| Some(Paso::Elige(ruta.into()));
        for (desde, flecha, hace) in [
            (None, Abajo, elige("src")),
            (None, Arriba, elige("z.md")),
            (Some("ya no está"), Derecha, elige("src")),
            (Some("src"), Abajo, elige("src/a.rs")),
            (Some("src"), Arriba, None),
            (Some("z.md"), Abajo, None),
            (Some("src"), Derecha, elige("src/a.rs")),
            (Some("web"), Derecha, Some(Paso::Abre("web".into()))),
            (Some("z.md"), Derecha, None),
            (Some("src"), Izquierda, Some(Paso::Cierra("src".into()))),
            (Some("src/a.rs"), Izquierda, elige("src")),
            (Some("web"), Izquierda, None),
        ] {
            assert_eq!(con_la_flecha(&lista, desde, flecha), hace, "{desde:?} {flecha:?}");
        }
        // Una carpeta abierta y vacía no lleva a la de al lado.
        let vacia = renglones(&[("src", Some(true)), ("web", Some(false))]);
        assert_eq!(con_la_flecha(&vacia, Some("src"), Derecha), None);
        assert_eq!(con_la_flecha(&[], None, Abajo), None);
    }

    #[test]
    fn el_nombre_nuevo_se_escribe_en_su_carpeta() {
        let base = Carpeta::nueva("arbol-nombra");
        pon(&base, "web/a.css", "");
        let web = abiertas(&["web"]);
        let arbol = Arbol::lee(&base, &web, &[]);
        assert!(arbol.leido() && !Arbol::default().leido());
        let sitio = |carpeta| {
            let renglones = arbol.visibles(&web, Some(carpeta));
            renglones.iter().position(|r| r.que == Que::PorNombrar).map(|ix| (ix, renglones[ix].nivel))
        };
        assert_eq!([sitio(""), sitio("web"), sitio("otra")], [Some((0, 0)), Some((1, 1)), None]);
    }

    #[test]
    fn al_cambiar_de_nombre_una_carpeta_se_muda_lo_de_dentro() {
        assert_eq!(mudada("web", "web", "sitio").as_deref(), Some("sitio"));
        assert_eq!(mudada("web/estilos/a.css", "web", "app/web").as_deref(), Some("app/web/estilos/a.css"));
        assert_eq!(mudada("webs/a.css", "web", "sitio"), None);
        assert_eq!((carpeta_de("web/a.css"), carpeta_de("a.css")), ("web", ""));
    }
}
