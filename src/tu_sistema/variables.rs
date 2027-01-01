// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las variables de un proyecto: los `.env`. Se cambia la línea que toca y nada más, y un valor no sale de aquí: ni a un
//! registro, ni a la memoria de Lup, ni a una IA. Por eso nada de esto sabe imprimirse.

use std::collections::HashSet;
use std::path::Path;

use super::escribe::{self, Pega, salto};
use crate::idioma::t;
use crate::repo;

/// Una variable y su sitio en el archivo.
#[derive(Clone, PartialEq)]
pub struct Variable {
    pub nombre: String,
    pub valor: String,
    /// Las comillas con las que va escrita.
    comillas: Option<char>,
    /// Dónde está el valor, con sus comillas.
    de: usize,
    a: usize,
    /// Sus líneas enteras, con el salto.
    desde: usize,
    hasta: usize,
}

/// Con los nombres basta para saber qué ha pasado. El valor, nunca.
impl std::fmt::Debug for Variable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}=…", self.nombre)
    }
}

/// Lo que no se entiende se salta: se queda en el archivo como está.
pub fn lee(texto: &str) -> Vec<Variable> {
    let mut todas = vec![];
    let mut desde = if texto.starts_with('\u{feff}') { 3 } else { 0 };
    while desde < texto.len() {
        let fin = texto[desde..].find('\n').map_or(texto.len(), |ix| desde + ix + 1);
        let una = lee_una(texto, desde, fin);
        desde = una.as_ref().map_or(fin, |una| una.hasta);
        todas.extend(una);
    }
    todas
}

fn lee_una(texto: &str, desde: usize, fin: usize) -> Option<Variable> {
    let linea = &texto[desde..fin];
    let (izquierda, _) = linea.split_once('=')?;
    let nombre = izquierda.trim();
    let nombre = nombre.strip_prefix("export ").map_or(nombre, str::trim);
    let vale = !nombre.is_empty() && nombre.chars().all(|letra| letra.is_ascii_alphanumeric() || "_.-".contains(letra));
    if !vale {
        return None;
    }
    let tras = desde + izquierda.len() + 1;
    let hueco = texto[tras..fin].len() - texto[tras..fin].trim_start_matches([' ', '\t']).len();
    let de = tras + hueco;
    let suelto = || {
        let resto = texto[de..fin].trim_end();
        // Una almohadilla solo empieza un comentario si lleva un espacio delante, o si no hay valor.
        let corte =
            resto.char_indices().find(|(ix, letra)| *letra == '#' && (*ix == 0 || resto[..*ix].ends_with([' ', '\t'])));
        let valor = resto[..corte.map_or(resto.len(), |(ix, _)| ix)].trim_end();
        (valor.to_string(), None, de + valor.len(), fin)
    };
    let entre_comillas = || {
        let comilla = texto[de..fin].chars().next().filter(|letra| "\"'`".contains(*letra))?;
        let mut fin_valor = de + 1;
        loop {
            let letra = texto[fin_valor..].chars().next()?;
            if letra == comilla {
                break;
            }
            fin_valor += letra.len_utf8();
            if letra == '\\' && comilla == '"' {
                fin_valor += texto[fin_valor..].chars().next()?.len_utf8();
            }
        }
        let dentro = &texto[de + 1..fin_valor];
        let valor = if comilla == '"' { dentro.replace("\\n", "\n").replace("\\\"", "\"") } else { dentro.into() };
        let hasta = texto[fin_valor..].find('\n').map_or(texto.len(), |ix| fin_valor + ix + 1);
        // Detrás solo puede venir un comentario; si no, las comillas eran parte del valor.
        let resto = texto[fin_valor + 1..hasta].trim();
        (resto.is_empty() || resto.starts_with('#')).then_some((valor, Some(comilla), fin_valor + 1, hasta))
    };
    let (valor, comillas, a, hasta) = entre_comillas().unwrap_or_else(suelto);
    Some(Variable { nombre: nombre.into(), valor, comillas, de, a, desde, hasta })
}

/// Los nombres, sin repetir. De una repetida vale la última, que es la que gana al leerlo.
pub fn las_que_valen(texto: &str) -> Vec<Variable> {
    let todas = lee(texto);
    let ultima = |nombre: &str| todas.iter().rposition(|una| una.nombre == nombre);
    (0..todas.len()).filter(|n| ultima(&todas[*n].nombre) == Some(*n)).map(|n| todas[n].clone()).collect()
}

/// Por qué ese nombre no vale, si es que no vale.
pub fn pega_del_nombre(nombre: &str) -> Option<&'static str> {
    let letras = |letra: char| letra.is_ascii_alphanumeric() || letra == '_';
    if nombre.is_empty() || (nombre.chars().all(letras) && !nombre.starts_with(|letra: char| letra.is_ascii_digit())) {
        return None;
    }
    Some(t!("Solo letras sin tilde, números y «_», y sin empezar por un número."))
}

/// Cómo se escribe ese valor: suelto si se puede y, si no, entre comillas; mejor, las que ya tenía.
fn escrito(valor: &str, tenia: Option<char>) -> Result<String, Pega> {
    let raro = |letra: char| letra.is_whitespace() || "#\"'`$\\".contains(letra);
    let cabe = |comilla: char| match comilla {
        '"' => !valor.contains(['"', '\\', '\r']),
        otra => !valor.contains([otra, '\n', '\r']),
    };
    let entre = |comilla: char| format!("{comilla}{}{comilla}", valor.replace('\n', "\\n"));
    match tenia.filter(|comilla| cabe(*comilla)) {
        Some(comilla) => Ok(entre(comilla)),
        None if !valor.contains(raro) => Ok(valor.into()),
        None => ['\'', '"'].into_iter().find(|comilla| cabe(*comilla)).map(entre).ok_or_else(|| {
            Pega::Otra(t!("Ese valor mezcla comillas o barras de una manera que no todos los programas leen igual. Ponlo tú en el archivo.").into())
        }),
    }
}

/// Cambia su valor o, si no está, la añade al final.
pub fn pon(texto: &str, nombre: &str, valor: &str) -> Result<String, Pega> {
    if let Some(pega) = pega_del_nombre(nombre).or(nombre.is_empty().then_some(t!("Falta el nombre."))) {
        // Si ya estaba, su nombre vale aunque sea raro.
        if !lee(texto).iter().any(|una| una.nombre == nombre) {
            return Err(Pega::Otra(pega.into()));
        }
    }
    let mut nuevo = texto.to_string();
    if let Some(una) = lee(texto).iter().rfind(|una| una.nombre == nombre) {
        nuevo.replace_range(una.de..una.a, &escrito(valor, una.comillas)?);
        return Ok(nuevo);
    }
    let salto = salto(texto);
    if !nuevo.is_empty() && !nuevo.ends_with('\n') && nuevo != "\u{feff}" {
        nuevo += salto;
    }
    Ok(nuevo + &format!("{nombre}={}{salto}", escrito(valor, None)?))
}

/// La quita, todas las veces que esté.
pub fn quita(texto: &str, nombre: &str) -> String {
    let mut nuevo = texto.to_string();
    for una in lee(texto).iter().rev().filter(|una| una.nombre == nombre) {
        nuevo.replace_range(una.desde..una.hasta, "");
    }
    nuevo
}

// ---------------------------------------------------------------------------------------------
// El de ejemplo, sin valores

/// Si una palabra tiene pinta de ser una clave: larga, y con letras y números revueltos.
pub fn parece_clave(palabra: &str) -> bool {
    let limpia = palabra.trim_matches(|letra: char| !letra.is_ascii_alphanumeric());
    let hay = |que: fn(&char) -> bool| limpia.chars().any(|letra| que(&letra));
    let conocida = ["sk-", "sk_", "pk_", "ghp_", "gho_", "github_pat_", "xox", "AIza", "AKIA", "eyJ", "glpat-", "npm_"]
        .iter()
        .any(|principio| limpia.starts_with(principio));
    conocida
        || (limpia.len() >= 20
            && hay(char::is_ascii_digit)
            && hay(char::is_ascii_alphabetic)
            && !limpia.contains(['/', '.', ' ']))
}

/// El mismo archivo sin ningún valor: los nombres, en su orden, y los comentarios que los explican.
pub fn de_ejemplo(texto: &str) -> String {
    let salto = salto(texto);
    let texto = texto.trim_start_matches('\u{feff}');
    let suyas = lee(texto);
    let mut nuevo = String::new();
    let mut desde = 0;
    while desde < texto.len() {
        if let Some(una) = suyas.iter().find(|una| una.desde == desde) {
            let escrito = texto[una.desde..una.de].trim();
            nuevo += &format!("{escrito}{salto}");
            desde = una.hasta;
            continue;
        }
        let fin = texto[desde..].find('\n').map_or(texto.len(), |ix| desde + ix + 1);
        let linea = texto[desde..fin].trim();
        desde = fin;
        if let Some(dicho) = linea.strip_prefix('#') {
            // Una variable quitada con una almohadilla suele guardar la clave vieja.
            match dicho.split_once('=') {
                Some((nombre, _)) => nuevo += &format!("#{}={salto}", nombre.trim_end()),
                None => {
                    let sin_claves =
                        |palabra: &str| if parece_clave(palabra) { "…".to_string() } else { palabra.into() };
                    let limpio = dicho.split(' ').map(sin_claves).collect::<Vec<_>>().join(" ");
                    nuevo += &format!("#{limpio}{salto}");
                }
            }
        } else if linea.is_empty() {
            nuevo += salto;
        }
    }
    nuevo
}

/// Las que tiene uno y le faltan al de ejemplo.
pub fn las_que_faltan(ejemplo: &str, texto: &str) -> Vec<String> {
    let hay: HashSet<String> = lee(ejemplo).into_iter().map(|una| una.nombre).collect();
    las_que_valen(texto).into_iter().map(|una| una.nombre).filter(|nombre| !hay.contains(nombre)).collect()
}

/// Lo que habría que escribir en el de ejemplo, tenga ya algo o no.
pub fn ejemplo_al_dia(ejemplo: Option<&str>, texto: &str) -> Result<String, Pega> {
    match ejemplo {
        None => Ok(de_ejemplo(texto)),
        Some(ejemplo) => {
            las_que_faltan(ejemplo, texto).iter().try_fold(ejemplo.to_string(), |va, nombre| pon(&va, nombre, ""))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Qué archivos hay

#[derive(Debug, Clone, PartialEq)]
pub struct Archivo {
    /// Desde el proyecto y con «/».
    pub ruta: String,
    pub de_ejemplo: bool,
}

/// `.env`, `.env.local`, `.env.produccion`… y el de ejemplo, que no lleva valores.
fn cual_es(nombre: &str) -> Option<bool> {
    let resto = nombre.strip_prefix(".env")?;
    if !resto.is_empty() && !resto.starts_with('.') {
        return None;
    }
    // Los que dejan los editores y las copias.
    if resto.ends_with('~') || resto.contains(".lup-") {
        return None;
    }
    Some(["example", "sample", "template", "ejemplo", "dist", "defaults"].iter().any(|uno| resto.contains(uno)))
}

/// Los que hay en el proyecto, primero los de más arriba. Lo que se instala o se fabrica no se mira.
pub fn busca(proyecto: &Path) -> Vec<Archivo> {
    const HONDO: usize = 3;
    const TOPE: usize = 3_000;
    let mut hay = vec![];
    let mut quedan = vec![(proyecto.to_path_buf(), String::new(), 0)];
    let mut miradas = 0;
    while let Some((carpeta, prefijo, hondo)) = quedan.pop() {
        for dentro in std::fs::read_dir(&carpeta).into_iter().flatten().flatten() {
            miradas += 1;
            if miradas > TOPE {
                break;
            }
            let nombre = dentro.file_name().to_string_lossy().into_owned();
            let Ok(clase) = dentro.file_type() else { continue };
            if clase.is_dir() {
                let aparte = nombre.starts_with('.')
                    || matches!(
                        nombre.as_str(),
                        "node_modules" | "target" | "dist" | "build" | "vendor" | "venv" | "__pycache__"
                    );
                if !aparte && hondo < HONDO {
                    quedan.push((dentro.path(), format!("{prefijo}{nombre}/"), hondo + 1));
                }
            } else if let Some(de_ejemplo) = cual_es(&nombre) {
                hay.push(Archivo { ruta: format!("{prefijo}{nombre}"), de_ejemplo });
            }
        }
    }
    hay.sort_by_key(|uno| (uno.ruta.matches('/').count(), uno.de_ejemplo, uno.ruta.clone()));
    hay
}

// ---------------------------------------------------------------------------------------------
// Lo que hace git con él

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnGit {
    /// Aquí no hay git, o no se ha podido saber.
    NoHay,
    /// Está guardado en la historia: quien tenga el proyecto tiene las claves.
    Seguido,
    /// Aún no, pero entraría con el próximo guardado de todo.
    SinApartar,
    Apartado,
}

pub fn mira_git(proyecto: &Path, ruta: &str) -> EnGit {
    let contesta = |argumentos: &[&str]| {
        let dicho = repo::lanza(&mut repo::orden(proyecto, argumentos), b"").ok()?;
        dicho.status.code()
    };
    let aqui = format!("./{ruta}");
    match contesta(&["ls-files", "--error-unmatch", "--", &format!(":(literal){ruta}")]) {
        Some(0) => EnGit::Seguido,
        Some(1) => match contesta(&["check-ignore", "-q", "--no-index", "--", &aqui]) {
            Some(0) => EnGit::Apartado,
            Some(1) => EnGit::SinApartar,
            _ => EnGit::NoHay,
        },
        _ => EnGit::NoHay,
    }
}

/// La línea de `.gitignore` que aparta justo ese.
fn renglon(ruta: &str) -> String {
    let mut limpia = String::new();
    for letra in ruta.chars() {
        if "\\*?[".contains(letra) {
            limpia.push('\\');
        }
        limpia.push(letra);
    }
    // Los de arriba del todo, sin barra: así vale también para el `.env` de cualquier carpeta de dentro.
    if ruta.contains('/') { format!("/{limpia}") } else { limpia }
}

pub fn apartado_en(gitignore: &str, ruta: &str) -> String {
    let salto = salto(gitignore);
    let mut nuevo = gitignore.to_string();
    if !nuevo.is_empty() && !nuevo.ends_with('\n') {
        nuevo += salto;
    }
    nuevo + &renglon(ruta) + salto
}

/// Lo aparta y, si git ya lo seguía, deja de seguirlo. El archivo se queda en la carpeta.
pub fn aparta(proyecto: &Path, ruta: &str) -> Result<(), Pega> {
    let estaba = mira_git(proyecto, ruta);
    let ya = || {
        let dicho = repo::lanza(
            &mut repo::orden(proyecto, &["check-ignore", "-q", "--no-index", "--", &format!("./{ruta}")]),
            b"",
        );
        dicho.is_ok_and(|dicho| dicho.status.success())
    };
    if !ya() {
        escribe::cambia(&proyecto.join(".gitignore"), |antes| Ok(apartado_en(antes, ruta)))?;
        if !ya() {
            return Err(Pega::Otra(
                t!("Lo he puesto en .gitignore, pero otra regla del proyecto lo deja pasar. Mírala.").into(),
            ));
        }
    }
    if estaba == EnGit::Seguido {
        let mut orden = repo::orden(proyecto, &["rm", "--cached", "--quiet", "--", &format!(":(literal){ruta}")]);
        let hecho = repo::lanza(&mut orden, b"").map_err(anyhow::Error::from).and_then(repo::bien);
        hecho.map_err(|error| Pega::Otra(t!("Git no ha podido dejar de seguirlo: {error}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::{Carpeta, guarda_todo, pon as pon_archivo, repo_de_usar_y_tirar};

    const ENV: &str = "# Las del banco\r\nexport BANCO_CLAVE=abc123 # la de pruebas\r\n\r\nNOMBRE='Dos palabras'\r\nCON_ALMOHADILLA=a#b\r\nVACIA=\r\nesto no es nada\r\nCERTIFICADO=\"uno\r\ndos\"\r\nNOMBRE=\"el que vale\"\r\nFIN = 1";

    fn valor(texto: &str, nombre: &str) -> Option<String> {
        las_que_valen(texto).into_iter().find(|una| una.nombre == nombre).map(|una| una.valor)
    }

    #[test]
    fn se_lee_como_lo_leen_los_programas() {
        let nombres: Vec<String> = las_que_valen(ENV).into_iter().map(|una| una.nombre).collect();
        assert_eq!(nombres, ["BANCO_CLAVE", "CON_ALMOHADILLA", "VACIA", "CERTIFICADO", "NOMBRE", "FIN"]);
        let vale = |nombre| valor(ENV, nombre).unwrap();
        assert_eq!(vale("BANCO_CLAVE"), "abc123");
        assert_eq!(vale("CON_ALMOHADILLA"), "a#b");
        assert_eq!(vale("VACIA"), "");
        assert_eq!(vale("CERTIFICADO"), "uno\r\ndos");
        assert_eq!(vale("NOMBRE"), "el que vale");
        assert_eq!(vale("FIN"), "1");
        assert_eq!(valor("A= # nada", "A").unwrap(), "");
        assert_eq!(valor("A=\"sin cerrar\nB=2", "B").unwrap(), "2");
        assert_eq!(valor("A=\"uno\\ndos\"", "A").unwrap(), "uno\ndos");
    }

    #[test]
    fn cambiar_una_no_toca_lo_demas() {
        let cambia = |nombre, vale| pon(ENV, nombre, vale).unwrap();
        assert_eq!(cambia("BANCO_CLAVE", "nueva"), ENV.replace("abc123", "nueva"));
        assert_eq!(cambia("BANCO_CLAVE", "con # y espacios"), ENV.replace("abc123", "'con # y espacios'"));
        // De la repetida se cambia la que vale, y con las comillas que tenía.
        assert_eq!(cambia("NOMBRE", "otra"), ENV.replace("el que vale", "otra"));
        assert_eq!(cambia("VACIA", "ya no"), ENV.replace("VACIA=", "VACIA='ya no'"));
        assert_eq!(cambia("NUEVA", "x"), format!("{ENV}\r\nNUEVA=x\r\n"));
        assert_eq!(pon("", "UNA", "").unwrap(), "UNA=\n");
    }

    #[test]
    fn lo_que_se_guarda_se_vuelve_a_leer_igual() {
        for vale in
            ["sencillo", "con espacios", "it's", "di \"hola\"", "a$b", "c:\\ruta", "dos\nlíneas", "#", "€ñ", "a=b=c"]
        {
            let texto = pon("A=1\nB=2\n", "A", vale).unwrap();
            assert_eq!(valor(&texto, "A").as_deref(), Some(vale), "{texto}");
            assert_eq!(valor(&texto, "B").as_deref(), Some("2"));
        }
        assert!(pon("", "A", "'\"").is_err());
        for malo in ["", "con espacio", "1A", "Ñ", "a-b", "A=B"] {
            assert!(pon("", malo, "x").is_err(), "{malo}");
        }
    }

    #[test]
    fn quitar_se_lleva_su_linea_y_las_repetidas() {
        let sin = quita(ENV, "NOMBRE");
        assert_eq!(sin, ENV.replace("NOMBRE='Dos palabras'\r\n", "").replace("NOMBRE=\"el que vale\"\r\n", ""));
        assert_eq!(quita(ENV, "CERTIFICADO"), ENV.replace("CERTIFICADO=\"uno\r\ndos\"\r\n", ""));
        assert_eq!(quita(ENV, "NO_ESTA"), ENV);
    }

    #[test]
    fn el_de_ejemplo_no_lleva_ni_un_valor() {
        let texto = "# Pídela en el banco\nCLAVE=sk-abc\n#VIEJA=sk-otra\n# antes era ghp_0123456789\n\nexport OTRA=\"x\ny\"\nbasura sk-123\n";
        let ejemplo = de_ejemplo(texto);
        assert_eq!(ejemplo, "# Pídela en el banco\nCLAVE=\n#VIEJA=\n# antes era …\n\nexport OTRA=\n");
        assert!(!de_ejemplo(ENV).contains("abc123"));
        assert!(las_que_faltan(&de_ejemplo(ENV), ENV).is_empty());
        assert_eq!(las_que_faltan("CLAVE=\n", texto), ["OTRA"]);
        assert_eq!(ejemplo_al_dia(Some("CLAVE=\n# lo mío\n"), texto).unwrap(), "CLAVE=\n# lo mío\nOTRA=\n");
    }

    #[test]
    fn un_valor_no_se_puede_imprimir() {
        assert_eq!(format!("{:?}", lee("CLAVE=sk-abc")), "[CLAVE=…]");
    }

    #[test]
    fn encuentra_los_del_proyecto_y_no_los_instalados() {
        let casa = Carpeta::nueva("variables-busca");
        for ruta in [
            ".env",
            ".env.example",
            ".env.local",
            "apps/web/.env",
            "node_modules/x/.env",
            ".envrc",
            "a.env",
            ".git/.env",
        ] {
            pon_archivo(&casa, ruta, "A=1");
        }
        let hay: Vec<(String, bool)> = busca(&casa).into_iter().map(|uno| (uno.ruta, uno.de_ejemplo)).collect();
        let espera = [(".env", false), (".env.local", false), (".env.example", true), ("apps/web/.env", false)];
        assert_eq!(hay, espera.map(|(ruta, ejemplo)| (ruta.to_string(), ejemplo)));
    }

    #[test]
    fn se_sabe_si_git_lo_sigue_y_se_arregla_sin_borrarlo() {
        let repo = repo_de_usar_y_tirar("variables");
        pon_archivo(&repo, ".gitignore", "node_modules");
        pon_archivo(&repo, ".env", "CLAVE=una");
        pon_archivo(&repo, "apps/[web]/.env", "CLAVE=otra");
        assert_eq!(mira_git(&repo, ".env"), EnGit::SinApartar);
        guarda_todo(&repo, "todo");
        assert_eq!(mira_git(&repo, ".env"), EnGit::Seguido);

        // Ha cambiado desde que se guardó, que es lo normal.
        pon_archivo(&repo, ".env", "CLAVE=dos");
        aparta(&repo, ".env").unwrap();
        assert_eq!(mira_git(&repo, ".env"), EnGit::Apartado);
        // El de otra carpeta sigue igual que estaba: se seguía y se sigue.
        assert_eq!(mira_git(&repo, "apps/[web]/.env"), EnGit::Seguido);
        aparta(&repo, "apps/[web]/.env").unwrap();
        assert_eq!(mira_git(&repo, "apps/[web]/.env"), EnGit::Apartado);
        assert_eq!(std::fs::read_to_string(repo.join(".env")).unwrap(), "CLAVE=dos");
        assert_eq!(std::fs::read_to_string(repo.join(".gitignore")).unwrap(), "node_modules\n.env\n");
    }

    #[test]
    fn el_renglon_de_gitignore_aparta_ese_y_no_otro() {
        assert_eq!(apartado_en("", ".env"), ".env\n");
        assert_eq!(apartado_en("a\r\nb", "x/[y]/.env"), "a\r\nb\r\n/x/\\[y]/.env\r\n");
        let fuera = Carpeta::nueva("variables-sin-git");
        assert_eq!(mira_git(&fuera, ".env"), EnGit::NoHay);
    }
}
