// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Qué está haciendo una IA, dicho en una frase corta y en español, y todo lo que lleva.

use std::path::Path;

use serde_json::Value;

use super::texto;
use crate::idioma::t;
use crate::red;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Orden,
    Edicion,
    Lectura,
    Busqueda,
    Web,
    Encargo,
    Lista,
    Otra,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Descripcion {
    pub clase: Clase,
    pub verbo: String,
    pub objeto: String,
}

/// Un cambio en un archivo, línea a línea.
#[derive(Debug, Clone, PartialEq)]
pub struct Cambio {
    pub ruta: String,
    pub como: Como,
    pub lineas: Vec<(Signo, String)>,
}

/// Qué le pasa al archivo entero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Como {
    Cambia,
    /// No estaba.
    Nuevo,
    Borra,
    /// Se escribe entero, y no se sabe qué había: lo que se enseña es solo cómo queda.
    Reescribe,
    Igual,
    SoloFinales,
}

impl Como {
    /// Lo que hay que saber además de las líneas.
    pub fn dicho(self) -> Option<&'static str> {
        match self {
            Como::Cambia => None,
            Como::Nuevo => Some(t!("Es nuevo")),
            Como::Borra => Some(t!("Lo borra")),
            Como::Reescribe => Some(t!("Lo reescribe entero")),
            Como::Igual => Some(t!("Lo deja igual que está")),
            Como::SoloFinales => Some(t!("Solo cambian los finales de línea")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signo {
    Igual,
    Quita,
    Pone,
    /// Aquí se salta un trozo que no ha cambiado.
    Salto,
}

impl Descripcion {
    /// «Lee pan.md».
    pub fn frase(&self) -> String {
        format!("{} {}", self.verbo, self.objeto).trim().into()
    }
}

impl Cambio {
    /// Cuántas líneas pone y cuántas quita.
    pub fn cuenta(&self) -> (usize, usize) {
        let de = |signo| self.lineas.iter().filter(|l| l.0 == signo).count();
        (de(Signo::Pone), de(Signo::Quita))
    }
}

pub fn describe(nombre: &str, entrada: &Value) -> Descripcion {
    let de = |clave| texto(entrada, clave).to_string();
    let archivo = |clave| nombre_de_archivo(texto(entrada, clave));
    let orden = || {
        let dicho = de("description");
        if dicho.is_empty() { primera_linea(&de("command")) } else { dicho }
    };
    let (clase, verbo, objeto) = match nombre {
        "Bash" | "PowerShell" => (Clase::Orden, t!("Ejecuta"), orden()),
        "Monitor" => (Clase::Orden, t!("Vigila"), orden()),
        "Read" => (Clase::Lectura, t!("Lee"), archivo("file_path")),
        "Edit" | "MultiEdit" => {
            let cuantos = entrada["archivos"].as_array().map_or(1, Vec::len);
            let mas = if cuantos > 1 { t!(" y {} más", cuantos - 1) } else { String::new() };
            (Clase::Edicion, t!("Edita"), archivo("file_path") + &mas)
        }
        "Write" => (Clase::Edicion, t!("Escribe"), archivo("file_path")),
        "NotebookEdit" => (Clase::Edicion, t!("Edita"), archivo("notebook_path")),
        "Grep" | "Glob" => (Clase::Busqueda, t!("Busca"), de("pattern")),
        "WebSearch" => (Clase::Web, t!("Busca en internet"), de("query")),
        "WebFetch" => (Clase::Web, t!("Abre"), de("url")),
        "Task" | "Agent" => (Clase::Encargo, t!("Encarga"), de("description")),
        "Workflow" => (Clase::Encargo, t!("Reparte el trabajo"), String::new()),
        "Skill" => (Clase::Otra, t!("Usa la habilidad"), de("skill")),
        "TodoWrite" => (Clase::Lista, t!("Apunta los pasos"), String::new()),
        "TaskCreate" => (Clase::Lista, t!("Apunta un paso"), de("subject")),
        "TaskUpdate" => (Clase::Lista, t!("Pone al día un paso"), String::new()),
        "AskUserQuestion" => (Clase::Otra, t!("Te pregunta"), String::new()),
        "ExitPlanMode" => (Clase::Otra, t!("Te enseña su plan"), String::new()),
        "ToolSearch" => (Clase::Otra, t!("Prepara sus herramientas"), String::new()),
        // OpenCode, cuando quiere salir del proyecto.
        FUERA_DEL_PROYECTO => {
            let donde = ["parentDir", "filepath", "path"].into_iter().map(de).find(|donde| !donde.is_empty());
            (Clase::Otra, t!("Sale del proyecto"), donde.unwrap_or_default())
        }
        _ => (Clase::Otra, t!("Usa"), nombre_de_herramienta(nombre)),
    };
    Descripcion { clase, verbo: verbo.into(), objeto }
}

/// Como llama OpenCode a tocar una carpeta que no es la del proyecto.
pub const FUERA_DEL_PROYECTO: &str = "external_directory";

/// `mcp__supabase__run_sql` → «run sql de supabase».
pub fn nombre_de_herramienta(nombre: &str) -> String {
    match nombre.strip_prefix("mcp__").and_then(|n| n.split_once("__")) {
        Some((sitio, que)) => t!("{} de {}", que.replace('_', " "), sitio.replace('_', " ")),
        None => nombre.to_string(),
    }
}

/// Los cambios que propone, si es de las que tocan archivos. Vacío mientras no diga qué cambia.
pub fn cambios(nombre: &str, entrada: &Value) -> Vec<Cambio> {
    if let Some(archivos) = entrada["archivos"].as_array() {
        return archivos.iter().map(de_la_lista).collect();
    }
    let (como, lineas) = match nombre {
        "Edit" if entrada["new_string"].is_string() => {
            (Como::Cambia, compara(texto(entrada, "old_string"), texto(entrada, "new_string")))
        }
        "MultiEdit" if entrada["edits"].is_array() => {
            let mut lineas = vec![];
            for trozo in entrada["edits"].as_array().into_iter().flatten() {
                if !lineas.is_empty() {
                    lineas.push((Signo::Salto, String::new()));
                }
                lineas.extend(compara(texto(trozo, "old_string"), texto(trozo, "new_string")));
            }
            (Como::Cambia, lineas)
        }
        "Write" if entrada["content"].is_string() => (Como::Reescribe, compara("", texto(entrada, "content"))),
        _ => return vec![],
    };
    vec![Cambio { ruta: texto(entrada, "file_path").to_string(), como, lineas }]
}

/// Un archivo de los de `archivos`: lo que traen Codex y las demás, que cambian varios de una vez.
/// `clase` es «nuevo», «borra» o «cambia»; y va con su `parche`, o con lo que había `antes` y hay `ahora`.
fn de_la_lista(archivo: &Value) -> Cambio {
    let parche = texto(archivo, "parche");
    let (como, lineas) = match texto(archivo, "clase") {
        "nuevo" => (Como::Nuevo, compara("", parche)),
        "borra" => (Como::Borra, compara(parche, "")),
        _ if archivo["ahora"].is_string() => {
            (Como::Cambia, resume(compara(texto(archivo, "antes"), texto(archivo, "ahora")), ALREDEDOR))
        }
        _ => (Como::Cambia, lineas_del_parche(parche)),
    };
    let ruta = match texto(archivo, "a") {
        "" => texto(archivo, "ruta").to_string(),
        destino => format!("{} → {destino}", texto(archivo, "ruta")),
    };
    Cambio { ruta, como, lineas }
}

/// Cuántas líneas sin cambiar se dejan alrededor de cada cambio.
const ALREDEDOR: usize = 3;
/// De ahí para arriba, un archivo no se compara: se dice que se reescribe entero.
const TOPE_COMPARA: u64 = 3 << 20;

/// Los mismos cambios, mirando cómo está ahora el archivo: así se ve lo que se perdería al
/// escribirlo entero. Lee el disco, de modo que va fuera del hilo de la pantalla.
pub fn cambios_de_verdad(nombre: &str, entrada: &Value, proyecto: &Path) -> Vec<Cambio> {
    let mut cambios = cambios(nombre, entrada);
    let ("Write", [cambio]) = (nombre, &mut cambios[..]) else { return cambios };
    let Some(sitio) = red::desde(proyecto, &cambio.ruta) else { return cambios };
    let ahora = texto(entrada, "content");
    let cabe = |sitio: &Path| std::fs::metadata(sitio).map(|datos| datos.len() <= TOPE_COMPARA);
    match cabe(&sitio).and_then(|cabe| if cabe { std::fs::read(&sitio).map(Some) } else { Ok(None) }) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => cambio.como = Como::Nuevo,
        Ok(Some(bytes)) => {
            let Ok(antes) = String::from_utf8(bytes) else { return cambios };
            let lineas = resume(compara(antes.trim_start_matches('\u{feff}'), ahora), ALREDEDOR);
            cambio.como = match lineas.is_empty() {
                true if antes == ahora => Como::Igual,
                true => Como::SoloFinales,
                false => Como::Cambia,
            };
            cambio.lineas = lineas;
        }
        // No se ha podido leer, o es enorme: se queda en «lo reescribe entero».
        _ => {}
    }
    cambios
}

/// Deja lo que cambia con unas líneas alrededor, y en lugar de lo demás, un salto.
pub fn resume(lineas: Vec<(Signo, String)>, alrededor: usize) -> Vec<(Signo, String)> {
    let cambian: Vec<usize> =
        lineas.iter().enumerate().filter(|(_, linea)| linea.0 != Signo::Igual).map(|(ix, _)| ix).collect();
    let mut cerca = vec![false; lineas.len()];
    for ix in cambian {
        let hasta = (ix + alrededor + 1).min(lineas.len());
        cerca[ix.saturating_sub(alrededor)..hasta].fill(true);
    }
    let mut queda: Vec<(Signo, String)> = vec![];
    let mut saltado = false;
    for (linea, cerca) in lineas.into_iter().zip(cerca) {
        if !cerca {
            saltado = true;
            continue;
        }
        if std::mem::take(&mut saltado) && !queda.is_empty() {
            queda.push((Signo::Salto, String::new()));
        }
        queda.push(linea);
    }
    queda
}

/// Compara dos textos línea a línea.
pub fn compara(antes: &str, despues: &str) -> Vec<(Signo, String)> {
    let a: Vec<&str> = antes.lines().collect();
    let b: Vec<&str> = despues.lines().collect();
    let igual = |lineas: &[&str]| {
        lineas.iter().map(|l| (Signo::Igual, l.to_string())).collect::<Vec<_>>()
    };
    let principio = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[principio..], &b[principio..]);
    let final_ = ra.iter().rev().zip(rb.iter().rev()).take_while(|(x, y)| x == y).count();
    let (ma, mb) = (&ra[..ra.len() - final_], &rb[..rb.len() - final_]);

    let mut lineas = igual(&a[..principio]);
    // Con trozos enormes, la comparación fina no compensa: se quita todo y se pone todo.
    if ma.len() * mb.len() > 4_000_000 {
        lineas.extend(ma.iter().map(|l| (Signo::Quita, l.to_string())));
        lineas.extend(mb.iter().map(|l| (Signo::Pone, l.to_string())));
    } else {
        let ancho = mb.len() + 1;
        let mut largo = vec![0u32; (ma.len() + 1) * ancho];
        for i in (0..ma.len()).rev() {
            for j in (0..mb.len()).rev() {
                largo[i * ancho + j] = if ma[i] == mb[j] {
                    largo[(i + 1) * ancho + j + 1] + 1
                } else {
                    largo[(i + 1) * ancho + j].max(largo[i * ancho + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < ma.len() || j < mb.len() {
            if i < ma.len() && j < mb.len() && ma[i] == mb[j] {
                lineas.push((Signo::Igual, ma[i].to_string()));
                (i, j) = (i + 1, j + 1);
            } else if j == mb.len()
                || (i < ma.len() && largo[(i + 1) * ancho + j] >= largo[i * ancho + j + 1])
            {
                lineas.push((Signo::Quita, ma[i].to_string()));
                i += 1;
            } else {
                lineas.push((Signo::Pone, mb[j].to_string()));
                j += 1;
            }
        }
    }
    lineas.extend(igual(&ra[ra.len() - final_..]));
    lineas
}

/// Lee un parche de los de siempre («@@ -1 +1 @@»), sin las cabeceras del archivo.
///
/// Las cabeceras solo se quitan fuera de los trozos: quitar la línea «-- nota» se escribe
/// «--- nota», igual que una cabecera, y saltársela sería esconder un cambio.
pub fn lineas_del_parche(parche: &str) -> Vec<(Signo, String)> {
    const CABECERAS: [&str; 15] = [
        "diff ", "index ", "--- ", "+++ ", "new file mode ", "deleted file mode ", "old mode ", "new mode ",
        "similarity index ", "dissimilarity index ", "rename from ", "rename to ", "copy from ", "copy to ",
        "GIT binary patch",
    ];
    let mut lineas: Vec<(Signo, String)> = Vec::new();
    // Las que faltan del trozo, de lo de antes y de lo de ahora.
    let (mut antes, mut ahora) = (0usize, 0usize);
    for linea in parche.lines() {
        // Sin números en la cabecera del trozo no se sabe dónde acaba: hasta el siguiente.
        let dentro = antes > 0 || ahora > 0;
        let sin_fin = antes == usize::MAX;
        if (!dentro || sin_fin) && linea.starts_with("@@") {
            if !lineas.is_empty() {
                lineas.push((Signo::Salto, String::new()));
            }
            (antes, ahora) = tamano_del_trozo(linea).unwrap_or((usize::MAX, usize::MAX));
            continue;
        }
        if linea.starts_with("\\ ") || (!dentro && CABECERAS.iter().any(|c| linea.starts_with(c))) {
            continue;
        }
        let resto = || linea.get(1..).unwrap_or_default().to_string();
        let (signo, dicho) = match linea.as_bytes().first() {
            Some(b'+') => (Signo::Pone, resto()),
            Some(b'-') => (Signo::Quita, resto()),
            Some(b' ') => (Signo::Igual, resto()),
            _ => (Signo::Igual, linea.to_string()),
        };
        if dentro && !sin_fin {
            antes = antes.saturating_sub((signo != Signo::Pone) as usize);
            ahora = ahora.saturating_sub((signo != Signo::Quita) as usize);
        }
        lineas.push((signo, dicho));
    }
    lineas
}

/// «@@ -12,3 +12,5 @@» → (3, 5). Sin la coma es una sola línea.
fn tamano_del_trozo(cabecera: &str) -> Option<(usize, usize)> {
    let mut partes = cabecera.strip_prefix("@@ ")?.split(' ');
    let mut cuantas = |marca: char| -> Option<usize> {
        let parte = partes.next()?.strip_prefix(marca)?;
        let (desde, cuantas) = parte.split_once(',').unwrap_or((parte, "1"));
        desde.parse::<usize>().ok().and(cuantas.parse().ok())
    };
    Some((cuantas('-')?, cuantas('+')?))
}

/// La orden entera que quiere ejecutar, para enseñarla antes de dar permiso.
pub fn orden_entera(nombre: &str, entrada: &Value) -> Option<String> {
    matches!(nombre, "Bash" | "PowerShell" | "Monitor").then(|| texto(entrada, "command").to_string())
}

/// Lo que lleva además de la orden o del cambio, y hay que saber antes de decir que sí.
pub fn ademas(entrada: &Value) -> Vec<String> {
    const YA_SE_VE: [&str; 12] = [
        "command", "description", "razon", "timeout", "timeout_ms", "file_path", "notebook_path", "old_string",
        "new_string", "content", "edits", "archivos",
    ];
    entrada
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(clave, valor)| !YA_SE_VE.contains(&clave.as_str()) && !valor.is_null())
        .filter_map(|(clave, valor)| {
            let sabida = match clave.as_str() {
                "run_in_background" => t!("Se queda trabajando de fondo."),
                "persistent" => t!("Sigue en marcha hasta que se pare."),
                "dangerouslyDisableSandbox" => t!("Va sin la caja de protección."),
                "replace_all" => t!("En todos los sitios donde aparece."),
                _ => return Some(format!("{}: {}", en_claro(clave), en_texto(valor))),
            };
            (*valor != Value::Bool(false)).then(|| sabida.to_string())
        })
        .collect()
}

/// Todo lo que lleva, campo a campo, menos lo que ya se ha dicho. Es lo que se enseña de lo que
/// aquí no se conoce: nada se queda fuera.
pub fn entera(entrada: &Value, ya_dicho: &[&str]) -> String {
    let Value::Object(campos) = entrada else {
        return if entrada.is_null() { String::new() } else { en_texto(entrada) };
    };
    let campos: Vec<(&String, &Value)> =
        campos.iter().filter(|(clave, valor)| !valor.is_null() && !ya_dicho.contains(&clave.as_str())).collect();
    // Con un solo dato de los de siempre, el nombre del dato sobra.
    if let [(clave, valor)] = campos[..]
        && en_claro(clave) != clave
    {
        return en_texto(valor);
    }
    campos
        .into_iter()
        .map(|(clave, valor)| {
            let (clave, valor) = (en_claro(clave), en_texto(valor));
            let corte = if valor.contains('\n') { '\n' } else { ' ' };
            format!("{clave}:{corte}{valor}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn en_claro(clave: &str) -> &str {
    match clave {
        "file_path" | "notebook_path" => "archivo",
        "path" => t!("dónde"),
        "url" => t!("dirección"),
        "pattern" | "query" => "busca",
        "prompt" => "encargo",
        "command" => "orden",
        "content" => "contenido",
        "description" => t!("descripción"),
        "razon" => t!("por qué"),
        "skill" => "habilidad",
        otra => otra,
    }
}

fn en_texto(valor: &Value) -> String {
    match valor {
        Value::String(texto) => texto.clone(),
        Value::Bool(si) => if *si { t!("sí") } else { "no" }.into(),
        Value::Array(_) | Value::Object(_) => serde_json::to_string_pretty(valor).unwrap_or_default(),
        otro => otro.to_string(),
    }
}

/// Lo que no se ve (cambios de sentido, espacios sin ancho, teclas de control) se enseña con su
/// código: con eso se puede disfrazar una orden de otra.
pub fn a_la_vista(texto: &str) -> String {
    let mut sale = String::with_capacity(texto.len());
    let mut letras = texto.chars().peekable();
    while let Some(letra) = letras.next() {
        match letra {
            '\r' if letras.peek() == Some(&'\n') => {}
            _ if se_esconde(letra) => sale.push_str(&format!("⟨U+{:04X}⟩", letra as u32)),
            _ => sale.push(letra),
        }
    }
    sale
}

fn se_esconde(letra: char) -> bool {
    let rara = matches!(
        letra,
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{3164}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}'
    );
    rara || (letra.is_control() && !matches!(letra, '\n' | '\t'))
}

pub fn nombre_de_archivo(ruta: &str) -> String {
    ruta.rsplit(['/', '\\']).find(|p| !p.is_empty()).unwrap_or(ruta).to_string()
}

pub fn primera_linea(texto: &str) -> String {
    let mut lineas = texto.lines().map(str::trim).filter(|l| !l.is_empty());
    let primera = lineas.next().unwrap_or_default();
    recorta(primera, 120)
}

/// Corta por letras, no por bytes: con acentos, cortar por bytes tira el programa.
pub fn recorta(texto: &str, maximo: usize) -> String {
    match texto.char_indices().nth(maximo) {
        Some((corte, _)) => format!("{}…", texto[..corte].trim_end()),
        None => texto.to_string(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn frase(nombre: &str, entrada: Value) -> String {
        let d = describe(nombre, &entrada);
        format!("{} {}", d.verbo, d.objeto).trim().to_string()
    }

    #[test]
    fn dice_lo_que_hace_en_corto() {
        assert_eq!(frase("Read", json!({"file_path":"C:\\a\\memoria\\estado.md"})), "Lee estado.md");
        assert_eq!(frase("Bash", json!({"command":"git status\ngit log","description":""})), "Ejecuta git status");
        assert_eq!(frase("Bash", json!({"command":"x","description":"Compila la app"})), "Ejecuta Compila la app");
        assert_eq!(frase("Monitor", json!({"command":"tail -f x.log"})), "Vigila tail -f x.log");
        assert_eq!(frase("mcp__supabase__run_sql", json!({})), "Usa run sql de supabase");
        assert_eq!(frase("TodoWrite", json!({})), "Apunta los pasos");
        assert_eq!(frase("Edit", json!({"file_path":"a/b.rs","archivos":[{},{},{}]})), "Edita b.rs y 2 más");
    }

    #[test]
    fn recorta_sin_romper_los_acentos() {
        assert_eq!(recorta("ñandú ágil", 5), "ñandú…");
        assert_eq!(recorta("corto", 5), "corto");
    }

    fn dibujo(lineas: &[(Signo, String)]) -> String {
        lineas
            .iter()
            .map(|(s, l)| match s {
                Signo::Igual => format!(" {l}"),
                Signo::Quita => format!("-{l}"),
                Signo::Pone => format!("+{l}"),
                Signo::Salto => "~".into(),
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn compara_linea_a_linea() {
        assert_eq!(dibujo(&compara("a\nb\nc", "a\nx\nc")), " a|-b|+x| c");
        assert_eq!(dibujo(&compara("", "a\nb")), "+a|+b");
        assert_eq!(dibujo(&compara("a\nb\nc\nd", "b\nc\ne\nd")), "-a| b| c|+e| d");
        assert_eq!(dibujo(&compara("igual", "igual")), " igual");
        assert_eq!(dibujo(&compara("a", "")), "-a");
    }

    #[test]
    fn lee_un_parche() {
        let p = "--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n uno\n-dos\n+tres\n@@ -9 +9 @@\n-ñu\n+ñandú\n\\ No newline at end of file";
        assert_eq!(dibujo(&lineas_del_parche(p)), " uno|-dos|+tres|~|-ñu|+ñandú");
    }

    #[test]
    fn de_un_parche_no_se_pierde_ninguna_linea() {
        // Quitar «-- comentario» se escribe «--- comentario», igual que la cabecera de un archivo.
        let p = "--- a/x.sql\n+++ b/x.sql\n@@ -1,2 +1,2 @@\n--- borra todo\n+++ suma\n uno\n";
        assert_eq!(dibujo(&lineas_del_parche(p)), "--- borra todo|+++ suma| uno");
        // Dos archivos seguidos, sin la línea «diff» en medio.
        let p = "--- a\n+++ a\n@@ -1 +1 @@\n-1\n+2\n--- b\n+++ b\n@@ -1 +0,0 @@\n-3\n";
        assert_eq!(dibujo(&lineas_del_parche(p)), "-1|+2|~|-3");
        // Una arroba de verdad dentro de un trozo no es otro trozo.
        assert_eq!(dibujo(&lineas_del_parche("@@ -1,2 +1,2 @@\n-@@ a\n+@@ b\n c\n")), "-@@ a|+@@ b| c");
        // Sin números no se sabe dónde acaba: dentro no se salta nada.
        assert_eq!(dibujo(&lineas_del_parche("@@ fn x()\n--- a\n+b\n@@\n-c")), "--- a|+b|~|-c");
        // Y lo que no se reconoce, se enseña.
        assert_eq!(dibujo(&lineas_del_parche("Binary files a and b differ")), " Binary files a and b differ");
    }

    #[test]
    fn saca_el_cambio_de_un_archivo() {
        let uno = |nombre, entrada: Value| cambios(nombre, &entrada).pop().unwrap();
        let c = uno("Edit", json!({"file_path":"a.rs","old_string":"1","new_string":"2"}));
        assert_eq!((c.ruta.as_str(), c.cuenta()), ("a.rs", (1, 1)));
        assert_eq!(uno("Write", json!({"file_path":"a.rs","content":"1\n2"})).cuenta(), (2, 0));
        assert!(cambios("Read", &json!({"file_path":"a.rs"})).is_empty());
        // Anunciado sin decir todavía qué cambia.
        assert!(cambios("Edit", &json!({"file_path":"a.rs"})).is_empty());
        // Vaciar un archivo es un cambio, aunque no haya ninguna línea que enseñar.
        assert_eq!(uno("Write", json!({"file_path":"a.rs","content":""})).como, Como::Reescribe);
        let varios = json!({"file_path":"a.rs","edits":[{"old_string":"1","new_string":"2"},{"old_string":"3","new_string":""}]});
        assert_eq!(dibujo(&uno("MultiEdit", varios).lineas), "-1|+2|~|-3");
    }

    #[test]
    fn varios_archivos_a_la_vez_salen_todos() {
        let c = cambios("Edit", &json!({"file_path":"a.rs","archivos":[
            {"ruta":"a.rs","clase":"cambia","parche":"@@ -1 +1 @@\n-1\n+2"},
            {"ruta":"b.rs","clase":"nuevo","parche":"uno\ndos\n"},
            {"ruta":"c.rs","clase":"borra","parche":"- lista\n+ otra\n"},
            {"ruta":"d.rs","a":"e.rs","clase":"cambia","parche":""},
            {"ruta":"f.rs","clase":"cambia","antes":"1\n2","ahora":"1\n3"},
        ]}));
        let visto: Vec<_> = c.iter().map(|c| (c.ruta.as_str(), c.como, dibujo(&c.lineas))).collect();
        assert_eq!(visto, [
            ("a.rs", Como::Cambia, "-1|+2".to_string()),
            ("b.rs", Como::Nuevo, "+uno|+dos".into()),
            // Lo de un archivo que se borra es su texto tal cual, no un parche.
            ("c.rs", Como::Borra, "-- lista|-+ otra".into()),
            ("d.rs → e.rs", Como::Cambia, "".into()),
            ("f.rs", Como::Cambia, " 1|-2|+3".into()),
        ]);
    }

    #[test]
    fn escribir_encima_ensena_lo_que_se_pierde() {
        let casa = std::env::temp_dir().join(format!("lup-escribe-{}", std::process::id()));
        std::fs::create_dir_all(&casa).unwrap();
        std::fs::write(casa.join("lista.txt"), "pan\r\nleche\r\nhuevos\r\n").unwrap();
        std::fs::write(casa.join("foto.bin"), [0xff, 0xfe, 0x00]).unwrap();
        let mira = |ruta: &str, content: &str| {
            let c = cambios_de_verdad("Write", &json!({"file_path":ruta,"content":content}), &casa).pop().unwrap();
            (c.como, dibujo(&c.lineas))
        };
        assert_eq!(mira("lista.txt", "pan\nqueso\nhuevos\n"), (Como::Cambia, " pan|-leche|+queso| huevos".into()));
        assert_eq!(mira("lista.txt", ""), (Como::Cambia, "-pan|-leche|-huevos".into()));
        assert_eq!(mira("lista.txt", "pan\nleche\nhuevos\n"), (Como::SoloFinales, "".into()));
        assert_eq!(mira("lista.txt", "pan\r\nleche\r\nhuevos\r\n"), (Como::Igual, "".into()));
        assert_eq!(mira("otra.txt", "sal"), (Como::Nuevo, "+sal".into()));
        // Lo que no es texto no se puede comparar, y se dice.
        assert_eq!(mira("foto.bin", "x"), (Como::Reescribe, "+x".into()));
        std::fs::remove_dir_all(&casa).ok();
    }

    #[test]
    fn deja_solo_lo_que_cambia_y_lo_de_al_lado() {
        let antes: Vec<String> = (1..=12).map(|n| n.to_string()).collect();
        let mut ahora = antes.clone();
        ahora[2] = "x".into();
        ahora[9] = "y".into();
        let lineas = resume(compara(&antes.join("\n"), &ahora.join("\n")), 1);
        assert_eq!(dibujo(&lineas), " 2|-3|+x| 4|~| 9|-10|+y| 11");
        assert!(resume(compara("a\nb", "a\nb"), 3).is_empty());
    }

    #[test]
    fn de_lo_que_no_se_conoce_se_ensena_todo() {
        let e = json!({"query":"drop table x","project":"casa","nota":null,"hondo":{"a":1},"varias":"uno\ndos"});
        assert_eq!(entera(&e, &[]), "busca: drop table x\nproject: casa\nhondo:\n{\n  \"a\": 1\n}\nvarias:\nuno\ndos");
        assert_eq!(entera(&json!({"file_path":"C:\\a.txt"}), &[]), "C:\\a.txt");
        assert_eq!(entera(&json!({"clave":"valor"}), &[]), "clave: valor");
        assert_eq!(entera(&json!({"description":"hola","path":"src"}), &["description"]), "src");
        assert_eq!(entera(&Value::Null, &[]), "");
    }

    #[test]
    fn avisa_de_lo_que_acompana_a_una_orden() {
        let e = json!({"command":"npm start","description":"Arranca","timeout":5000,"run_in_background":true,
            "dangerouslyDisableSandbox":false,"nueva":7});
        assert_eq!(ademas(&e), ["Se queda trabajando de fondo.", "nueva: 7"]);
        assert_eq!(ademas(&json!({"file_path":"a","old_string":"1","new_string":"2","replace_all":true})), ["En todos los sitios donde aparece."]);
    }

    #[test]
    fn lo_que_se_esconde_sale_con_su_codigo() {
        assert_eq!(a_la_vista("rm \u{202e}gpj.x"), "rm ⟨U+202E⟩gpj.x");
        assert_eq!(a_la_vista("a\u{200b}b\u{7}\r\nc\rd\te"), "a⟨U+200B⟩b⟨U+0007⟩\nc⟨U+000D⟩d\te");
        // Los emoji compuestos y los acentos se quedan como están.
        assert_eq!(a_la_vista("ñandú 👩\u{200d}💻"), "ñandú 👩\u{200d}💻");
    }
}
