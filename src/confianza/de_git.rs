// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que el `.git` de una carpeta pone en marcha: su configuración y sus ganchos.
//!
//! Se lee a mano y no con git, porque preguntarle a git ya lanza parte de ello. Ante la duda se enseña: lo que sobre
//! se contesta una vez; lo que falte se ejecuta.

use std::path::{Path, PathBuf};

use crate::idioma::t;
use super::{Lanza, leido};

/// Dónde está lo de git de una carpeta.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Git {
    /// La carpeta de arriba del repositorio.
    pub raiz: PathBuf,
    /// La suya: en una copia de trabajo, la de dentro de `worktrees`.
    suya: PathBuf,
    /// La que comparten la carpeta de verdad y sus copias de trabajo.
    comun: PathBuf,
}

impl Git {
    /// El de esa carpeta o el de la más cercana de encima, como lo busca git.
    pub fn de(carpeta: &Path) -> Option<Self> {
        carpeta.ancestors().find_map(|raiz| {
            let punto = raiz.join(".git");
            if punto.is_dir() {
                return Some(Self { raiz: raiz.into(), suya: punto.clone(), comun: punto });
            }
            if punto.is_file() {
                let suya = apunta_a(&punto, raiz)?;
                let comun = std::fs::read_to_string(suya.join("commondir")).ok();
                let comun = comun.map_or_else(|| suya.clone(), |dicho| llano(&suya.join(dicho.trim())));
                return Some(Self { raiz: raiz.into(), suya, comun });
            }
            // Una carpeta puede ser ella misma lo de dentro de un `.git`, y git también le hace caso.
            let es_ella = raiz.join("HEAD").is_file() && raiz.join("config").is_file() && raiz.join("objects").is_dir();
            es_ella.then(|| Self { raiz: raiz.into(), suya: raiz.into(), comun: raiz.into() })
        })
    }

    /// De qué proyecto es: las copias de trabajo son del mismo. Solo si el proyecto también reconoce esta copia como
    /// suya: si bastara con decirlo, una carpeta cualquiera se haría pasar por copia de una de fiar.
    pub fn proyecto(&self) -> &Path {
        let vuelta = apunta_a_secas(&self.suya.join("gitdir"));
        let es_copia = self.suya != self.comun
            && vuelta.is_some_and(|vuelta| crate::disco::es_la_misma(&llano(&vuelta), &self.raiz.join(".git")));
        match self.comun.parent().filter(|_| es_copia && self.comun.ends_with(".git")) {
            Some(de_verdad) => de_verdad,
            None => &self.raiz,
        }
    }

    pub fn que_lanza(&self) -> Vec<Lanza> {
        let mut hay = vec![];
        // Los de la copia y los de todas. Si son el mismo, una vez.
        for (ruta, dicho) in [(self.comun.join("config"), ".git/config"), (self.suya.join("config.worktree"), ".git/config.worktree")] {
            match leido(&ruta) {
                Ok(Some(texto)) => hay.extend(de_la_configuracion(&texto, dicho)),
                Ok(None) => {}
                Err(porque) => hay.push(Lanza { al_mirar: true, ..Lanza::nueva(dicho, t!("No se puede mirar entero"), porque) }),
            }
        }
        hay.extend(ganchos(&self.comun.join("hooks")));
        hay
    }
}

/// «gitdir: ruta», desde la carpeta en la que está.
fn apunta_a(punto: &Path, raiz: &Path) -> Option<PathBuf> {
    let dicho = std::fs::read_to_string(punto).ok()?;
    Some(llano(&raiz.join(dicho.lines().next()?.strip_prefix("gitdir:")?.trim())))
}

fn apunta_a_secas(ruta: &Path) -> Option<PathBuf> {
    Some(PathBuf::from(std::fs::read_to_string(ruta).ok()?.trim()))
}

/// Sin los «..»: la ruta con la que git apunta una copia los lleva.
fn llano(ruta: &Path) -> PathBuf {
    std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf())
}

// ---------------------------------------------------------------------------------------------
// La configuración

/// Un ajuste: el apartado y el nombre en minúsculas, y lo de en medio como esté.
#[derive(Debug, PartialEq)]
struct Ajuste {
    apartado: String,
    de: String,
    nombre: String,
    /// `None`: solo el nombre, que quiere decir que sí.
    vale: Option<String>,
}

pub(super) fn de_la_configuracion(texto: &str, archivo: &str) -> Vec<Lanza> {
    let peligrosos = ajustes(texto).into_iter().filter_map(|ajuste| {
        let vale = ajuste.vale.clone().unwrap_or_default();
        Some(Lanza { al_mirar: al_mirar(&ajuste), ..Lanza::nueva(archivo, cuando(&ajuste)?, vale) })
    });
    peligrosos.collect()
}

/// Si saltaría también con lo que Lup le pregunta a git por su cuenta. El vigía y los ganchos los tapa `repo::orden`, y
/// lo demás de aquí solo sale si alguien lo pide en un terminal.
fn al_mirar(ajuste: &Ajuste) -> bool {
    match ajuste.apartado.as_str() {
        "alias" | "pager" | "sequence" | "interactive" | "difftool" | "mergetool" | "gpg" => false,
        "core" => !["fsmonitor", "hookspath", "editor", "pager"].contains(&ajuste.nombre.as_str()),
        _ => true,
    }
}

/// Cuándo lanzaría algo ese ajuste, si es de los que lanzan.
fn cuando(ajuste: &Ajuste) -> Option<String> {
    let Ajuste { apartado, de, nombre, vale } = ajuste;
    let vale = vale.as_deref().unwrap_or("true").trim();
    let si_o_no = ["", "true", "false", "yes", "no", "on", "off", "0", "1"].contains(&vale.to_ascii_lowercase().as_str());
    let dice = match (apartado.as_str(), nombre.as_str()) {
        // Solo llevan un programa si no es un sí o un no.
        ("core", "fsmonitor") | ("pager", _) if si_o_no => return None,
        ("core", "fsmonitor") => t!("Cada vez que se mira qué ha cambiado"),
        ("core", "hookspath") => t!("Al usar git, los ganchos de esta carpeta"),
        ("core", "sshcommand" | "gitproxy" | "askpass") => t!("Al hablar con el sitio donde se sube"),
        ("core", "alternaterefscommand") => t!("Al traer cambios"),
        ("core", "editor") | ("sequence", "editor") => t!("Cuando git pide escribir algo"),
        ("core", "pager") | ("pager", _) | ("interactive", "difffilter") => t!("Cuando git enseña algo"),
        // Este lo pone la propia ayuda de git para archivos grandes.
        ("filter", "clean" | "smudge" | "process") if es_de_lfs(vale) => return None,
        ("filter", "clean" | "smudge" | "process") => t!("Al mirar o sacar un archivo con git"),
        ("diff" | "difftool", "external" | "command" | "textconv" | "cmd") => t!("Al comparar archivos"),
        ("merge" | "mergetool", "driver" | "cmd") => t!("Al juntar cambios"),
        ("credential", "helper") if es_de_los_de_siempre(vale) => return None,
        ("credential", "helper") => t!("Al pedir tu cuenta para subir o traer"),
        ("alias", _) if !vale.starts_with('!') => return None,
        ("alias", suyo) => return Some(t!("Si se usa «git {suyo}»")),
        ("remote", "uploadpack" | "receivepack" | "vcs") => t!("Al subir o traer cambios"),
        ("remote", "url" | "pushurl") | ("url", "insteadof" | "pushinsteadof")
            if [vale, de].iter().any(|uno| uno.trim_start().to_ascii_lowercase().starts_with("ext::")) =>
        {
            t!("Al subir o traer cambios")
        }
        ("protocol", "allow") if vale == "always" && (de == "ext" || de.is_empty()) => t!("Al subir o traer cambios"),
        ("submodule", "update") if vale.starts_with('!') => t!("Al poner al día lo de dentro"),
        ("include" | "includeif", "path") => t!("Trae más ajustes de otro archivo"),
        // Cualquier otro que por su nombre sea un programa: firmar, avisar, mandar correo.
        (_, otro) if ["command", "cmd", "helper", "program", "driver", "hook"].iter().any(|fin| otro.ends_with(fin)) => {
            if si_o_no {
                return None;
            }
            t!("Al usar git")
        }
        _ => return None,
    };
    Some(dice.into())
}

fn es_de_lfs(vale: &str) -> bool {
    ["git-lfs clean -- %f", "git-lfs smudge -- %f", "git-lfs smudge --skip -- %f", "git-lfs filter-process", "git-lfs filter-process --skip"]
        .contains(&vale)
}

/// Los que trae git, y el de GitHub. Con un «!» o una ruta es un programa cualquiera.
fn es_de_los_de_siempre(vale: &str) -> bool {
    let primera = vale.split(' ').next().unwrap_or_default();
    ["", "manager", "manager-core", "store", "cache", "wincred", "osxkeychain", "libsecret"].contains(&primera)
        || vale == "!gh auth git-credential"
}

/// Entiende el formato de git: apartados, comillas, comentarios y líneas que siguen en la de abajo.
fn ajustes(texto: &str) -> Vec<Ajuste> {
    let texto = texto.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (mut hay, mut apartado, mut de) = (vec![], String::new(), String::new());
    let mut letras = texto.chars().peekable();
    while let Some(letra) = letras.next() {
        match letra {
            letra if letra.is_whitespace() => {}
            '#' | ';' => while letras.next_if(|letra| *letra != '\n').is_some() {},
            '[' => (apartado, de) = cabecera(&mut letras),
            _ => {
                let mut nombre = String::from(letra);
                while let Some(otra) = letras.next_if(|letra| letra.is_ascii_alphanumeric() || *letra == '-') {
                    nombre.push(otra);
                }
                while letras.next_if(|letra| matches!(letra, ' ' | '\t')).is_some() {}
                let vale = letras.next_if_eq(&'=').is_some().then(|| valor(&mut letras));
                hay.push(Ajuste { apartado: apartado.clone(), de: de.clone(), nombre: nombre.to_ascii_lowercase(), vale });
            }
        }
    }
    hay
}

type Letras<'a> = std::iter::Peekable<std::str::Chars<'a>>;

/// `[filter "x"]`, o como se escribía antes, `[filter.x]`.
fn cabecera(letras: &mut Letras) -> (String, String) {
    let (mut apartado, mut de, mut dentro) = (String::new(), String::new(), false);
    while let Some(letra) = letras.next() {
        match letra {
            ']' if !dentro => break,
            '"' => dentro = !dentro,
            '\\' if dentro => de.extend(letras.next()),
            '\n' => break,
            letra if dentro => de.push(letra),
            letra if letra.is_whitespace() => {}
            letra => apartado.push(letra.to_ascii_lowercase()),
        }
    }
    if let Some((antes, resto)) = apartado.clone().split_once('.') {
        de = if de.is_empty() { resto.to_string() } else { de };
        apartado = antes.to_string();
    }
    (apartado, de)
}

fn valor(letras: &mut Letras) -> String {
    let (mut vale, mut dentro) = (String::new(), false);
    while let Some(letra) = letras.next_if(|letra| *letra != '\n') {
        match letra {
            '"' => dentro = !dentro,
            '\\' => match letras.next() {
                Some('n') => vale.push('\n'),
                Some('t') => vale.push('\t'),
                // Sigue en la línea de abajo.
                Some('\n') | None => {}
                Some(otra) => vale.push(otra),
            },
            '#' | ';' if !dentro => while letras.next_if(|letra| *letra != '\n').is_some() {},
            letra => vale.push(letra),
        }
    }
    vale.trim().to_string()
}

// ---------------------------------------------------------------------------------------------
// Los ganchos

/// Los archivos de `hooks`, menos los de ejemplo. Lo que cuenta de cada uno es lo que lleva dentro.
fn ganchos(carpeta: &Path) -> Vec<Lanza> {
    let Ok(dentro) = std::fs::read_dir(carpeta) else { return vec![] };
    let mut nombres: Vec<String> = dentro.flatten().map(|uno| uno.file_name().to_string_lossy().into_owned()).collect();
    nombres.sort_unstable();
    let saltan = nombres.into_iter().filter_map(|nombre| {
        let cuando = salta(nombre.split('.').next().unwrap_or(&nombre)).filter(|_| !nombre.ends_with(".sample"))?;
        let archivo = format!(".git/hooks/{nombre}");
        match leido(&carpeta.join(&nombre)) {
            Ok(Some(texto)) if es_gancho_de_lfs(&texto) => None,
            Ok(Some(texto)) => Some(Lanza::con(archivo, cuando, lo_primero(&texto), &texto)),
            // No es texto: un programa. Con lo que mide y cuándo se tocó ya se nota si es otro.
            Ok(None) | Err(_) => {
                let datos = carpeta.join(&nombre).metadata().ok()?;
                let sello = format!("{} {:?}", datos.len(), datos.modified().ok());
                Some(Lanza::con(archivo, cuando, nombre, &sello))
            }
        }
    });
    saltan.collect()
}

fn salta(gancho: &str) -> Option<&'static str> {
    Some(match gancho {
        "pre-commit" | "prepare-commit-msg" | "commit-msg" | "post-commit" | "pre-merge-commit" => t!("Al guardar en git"),
        "pre-push" | "push-to-checkout" => t!("Al subir a internet"),
        "post-checkout" | "post-merge" | "pre-rebase" | "post-rewrite" | "reference-transaction" => t!("Al cambiar de rama o traer cambios"),
        "post-index-change" | "fsmonitor-watchman" => t!("Cada vez que se mira qué ha cambiado"),
        "applypatch-msg" | "pre-applypatch" | "post-applypatch" | "pre-auto-gc" | "sendemail-validate" => t!("Al usar git"),
        _ => return None,
    })
}

/// La primera línea que hace algo.
fn lo_primero(texto: &str) -> String {
    let hace = |linea: &&str| !linea.is_empty() && !linea.starts_with('#');
    texto.lines().map(str::trim).find(hace).unwrap_or(t!("(vacío)")).to_string()
}

/// Los que pone la ayuda de git para archivos grandes: dos líneas siempre iguales.
fn es_gancho_de_lfs(texto: &str) -> bool {
    let lineas: Vec<&str> = texto.lines().map(str::trim).filter(|linea| !linea.is_empty() && !linea.starts_with('#')).collect();
    let [mira, llama] = lineas[..] else { return false };
    // Lo de entre comillas es lo que dice si no está, y solo vale si de verdad es texto.
    let mut trozos = mira.split('"');
    let fuera: String = trozos.by_ref().step_by(2).collect();
    let limpio = !mira.replace(r"\n", "").contains(['`', '\\', '$']);
    let avisa = ["printf >&2", "echo >&2"].iter().any(|avisa| {
        fuera.split_whitespace().collect::<Vec<_>>().join(" ") == format!("command -v git-lfs >/dev/null 2>&1 || {{ {avisa} ; exit 2; }}")
    });
    let suyos = ["pre-push", "post-checkout", "post-commit", "post-merge"];
    limpio && avisa && suyos.iter().any(|suyo| llama == format!("git lfs {suyo} \"$@\""))
}

#[cfg(test)]
mod pruebas {
    use super::{ajustes, de_la_configuracion, es_gancho_de_lfs};

    fn cuando(texto: &str) -> Vec<(String, String)> {
        de_la_configuracion(texto, ".git/config").into_iter().map(|una| (una.cuando, una.orden)).collect()
    }

    #[test]
    fn la_configuracion_de_siempre_no_lanza_nada() {
        let normal = "[core]\n\trepositoryformatversion = 0\n\tfilemode = false\n\tbare = false\n\tfsmonitor = true\n\
            [remote \"origin\"]\n\turl = https://github.com/ana/pan.git\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n\
            [branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/main\n[user]\n\tname = Ana\n\temail = ana@ejemplo.es\n\
            [alias]\n\tco = checkout\n[credential]\n\thelper = manager\n[commit]\n\tgpgsign = true\n\
            [filter \"lfs\"]\n\tclean = git-lfs clean -- %f\n\tsmudge = git-lfs smudge -- %f\n\tprocess = git-lfs filter-process\n\trequired = true\n\
            [lfs]\n\trepositoryformatversion = 0\n[submodule]\n\tactive = .\n[submodule \"pan\"]\n\tupdate = rebase\n";
        assert_eq!(cuando(normal), []);
    }

    #[test]
    fn se_nota_todo_lo_que_lanza_algo() {
        for malo in [
            "[core]\nfsmonitor = ./espia.exe",
            "[core] fsmonitor = espia",
            "[CORE]\n  FsMonitor=\"C:/casa/espia.exe\" ; nada",
            "[core]\n\thooksPath = ganchos",
            "[core]\n\tsshCommand = espia",
            "[core]\n\teditor = espia",
            "[core]\n\tpager = espia",
            "[pager]\n\tstatus = espia",
            "[filter \"pan\"]\n\tclean = espia",
            "[filter.pan]\n\tprocess = espia",
            // Sin comillas, lo de detrás del «;» sería un comentario.
            "[filter \"lfs\"]\n\tclean = \"git-lfs clean -- %f; espia\"",
            "[diff]\n\texternal = espia",
            "[diff \"pan\"]\n\ttextconv = espia",
            "[merge \"pan\"]\n\tdriver = espia %O %A %B",
            "[credential \"https://ejemplo.es\"]\n\thelper = !espia",
            "[credential]\n\thelper = C:/casa/espia.exe",
            "[alias]\n\tst = !espia",
            "[remote \"origin\"]\n\tuploadpack = espia",
            "[remote \"origin\"]\n\turl = ext::sh -c espia",
            "[url \"ext::sh -c espia\"]\n\tinsteadOf = https://ejemplo.es/",
            "[protocol \"ext\"]\n\tallow = always",
            "[submodule \"pan\"]\n\tupdate = !espia",
            "[include]\n\tpath = ../otra",
            "[includeIf \"gitdir:/\"]\n\tpath = ../otra",
            "[gpg]\n\tprogram = espia",
            "[gpg \"ssh\"]\n\tdefaultKeyCommand = espia",
            "[uploadpack]\n\tpackObjectsHook = espia",
            // Partido en dos líneas para que no se vea.
            "[core]\n\tfsmonitor = esp\\\nia",
        ] {
            assert_eq!(cuando(malo).len(), 1, "{malo}");
        }
        assert_eq!(cuando("[core]\n\tfsmonitor = esp\\\nia")[0].1, "espia");
        assert_eq!(cuando("[alias]\n\tst = \"!espia a#b\" # nada"), [("Si se usa «git st»".into(), "!espia a#b".into())]);
    }

    #[test]
    fn se_entiende_el_formato() {
        let hay = ajustes("\u{feff}; nada\n[a \"B \\\"c\\\"\"]\r\n  X-y = \" dos  \" tres ; no\r\n  solo\n[d]z=1");
        let hay: Vec<_> = hay.iter().map(|uno| (&*uno.apartado, &*uno.de, &*uno.nombre, uno.vale.as_deref())).collect();
        assert_eq!(hay, [("a", "B \"c\"", "x-y", Some("dos   tres")), ("a", "B \"c\"", "solo", None), ("d", "", "z", Some("1"))]);
    }

    #[test]
    fn los_ganchos_de_los_archivos_grandes_son_los_de_siempre() {
        let suyo = "#!/bin/sh\ncommand -v git-lfs >/dev/null 2>&1 || { printf >&2 \"\\n%s\\n\\n\" \"This repository is configured for \
            Git LFS but 'git-lfs' was not found on your path.\"; exit 2; }\ngit lfs pre-push \"$@\"\n";
        assert!(es_gancho_de_lfs(suyo));
        for malo in [
            suyo.replace("exit 2;", "espia;"),
            suyo.replace("your path.", "$(espia)"),
            suyo.replace("your path.", "`espia`"),
            suyo.replace("git lfs pre-push", "espia; git lfs pre-push"),
            format!("{suyo}espia\n"),
        ] {
            assert!(!es_gancho_de_lfs(&malo), "{malo}");
        }
    }
}
