// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que contestan las herramientas, entendido: los sitios de una búsqueda, dónde ha salido algo, las líneas de un
//! archivo y cómo ha acabado una orden. Todo es de fuera: lo que no se entienda se enseña tal cual, sin adivinar.

use serde_json::Value;

/// Una página que ha salido al buscar en internet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pagina {
    pub titulo: String,
    pub direccion: String,
    pub sitio: String,
}

/// Un archivo en el que ha salido lo que se buscaba, y cuántas veces si se sabe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hallado {
    pub ruta: String,
    pub veces: Option<usize>,
}

const TITULO: usize = 140;

/// Las páginas de una búsqueda. Claude las da en «Links: […]», una o varias veces.
pub fn paginas(dicho: &str) -> Vec<Pagina> {
    let mut salen: Vec<Pagina> = vec![];
    for lista in dicho.lines().filter_map(|linea| linea.trim().strip_prefix("Links:")) {
        // Puede venir algo detrás: se lee solo la lista.
        let Some(Ok(Value::Array(enlaces))) = serde_json::Deserializer::from_str(lista).into_iter().next() else { continue };
        for enlace in &enlaces {
            let direccion = enlace["url"].as_str().unwrap_or_default().trim();
            let Some(sitio) = sitio_de(direccion) else { continue };
            if salen.iter().any(|otra| otra.direccion == direccion) {
                continue;
            }
            let titulo: String = enlace["title"].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
            let titulo = if titulo.is_empty() { direccion.to_string() } else { titulo.chars().take(TITULO).collect() };
            salen.push(Pagina { titulo, direccion: direccion.into(), sitio });
        }
    }
    salen
}

/// Si no vienen en su lista, las que se nombren en lo que ha contestado: «[El pan](https://…)» o la dirección a secas.
pub fn nombradas(dicho: &str) -> Vec<Pagina> {
    let mut salen: Vec<Pagina> = vec![];
    let mut va = 0;
    while let Some(desde) = dicho[va..].find("http").map(|sitio| va + sitio) {
        let acaba = |letra: char| letra.is_whitespace() || ")]>\"'`".contains(letra);
        let largo = dicho[desde..].find(acaba).unwrap_or(dicho.len() - desde);
        va = desde + largo.max(4);
        let direccion = dicho[desde..desde + largo].trim_end_matches(['.', ',', ';', ':']);
        let Some(sitio) = sitio_de(direccion).filter(|_| salen.iter().all(|otra| otra.direccion != direccion)) else { continue };
        let titulo = dicho[..desde].strip_suffix("](").and_then(|antes| antes.rsplit_once('[')).map(|(_, titulo)| titulo.trim());
        let titulo = titulo.filter(|titulo| !titulo.is_empty() && !titulo.contains('\n')).unwrap_or(direccion);
        salen.push(Pagina { titulo: titulo.chars().take(TITULO).collect(), direccion: direccion.into(), sitio });
    }
    salen
}

/// «www.example.com» de «https://www.example.com/uno?dos». Solo de las direcciones de páginas.
pub fn sitio_de(direccion: &str) -> Option<String> {
    let resto = direccion.strip_prefix("https://").or_else(|| direccion.strip_prefix("http://"))?;
    let donde = resto.split(['/', '?', '#', '\\']).next()?;
    // Lo de delante de la arroba no es el sitio: hay quien lo usa para que parezca otro.
    let donde = donde.rsplit('@').next()?.trim_start_matches("www.");
    let bien = !donde.is_empty() && !donde.contains(char::is_whitespace);
    bien.then(|| donde.to_lowercase())
}

/// En qué archivos ha salido. `como` es la forma en que se pidió («content», «count» o ninguna). `None`: no se entiende.
pub fn hallados(dicho: &str, como: &str, en: &str) -> Option<Vec<Hallado>> {
    let mut salen: Vec<Hallado> = vec![];
    for linea in dicho.lines().map(str::trim_end).filter(|linea| !es_del_programa(linea)) {
        let (ruta, veces) = match como {
            "content" => match con_su_linea(linea) {
                Some(ruta) => (if ruta.is_empty() { en } else { ruta }, Some(1)),
                None => continue,
            },
            "count" => {
                let (ruta, veces) = linea.rsplit_once(':')?;
                (ruta, Some(veces.trim().parse().ok()?))
            }
            // Otras IA dicen también la línea sin que se les pida: «carta.md:42», con o sin lo que pone en ella.
            _ => match con_su_linea(linea).or_else(|| con_su_numero(linea)).filter(|ruta| parece_ruta(ruta)) {
                Some(ruta) => (ruta, Some(1)),
                None if parece_ruta(linea) => (linea, None),
                None => return None,
            },
        };
        match salen.iter_mut().find(|otro| otro.ruta == ruta) {
            Some(otro) => otro.veces = otro.veces.zip(veces).map(|(antes, mas)| antes + mas),
            None => salen.push(Hallado { ruta: ruta.into(), veces }),
        }
    }
    Some(salen)
}

/// Lo que añade la herramienta de su cosecha: cuántos hay, que faltan, el corte entre un trozo y otro.
fn es_del_programa(linea: &str) -> bool {
    let linea = linea.trim();
    linea.is_empty()
        || linea == "--"
        || ["No files found", "No matches found", "[Showing results", "(Results are"].iter().any(|dice| linea.starts_with(dice))
        || linea.strip_prefix("Found ").is_some_and(|resto| resto.starts_with(|letra: char| letra.is_ascii_digit()))
}

fn parece_ruta(linea: &str) -> bool {
    linea.len() < 400 && !linea.contains(": ") && linea.contains(['/', '\\', '.'])
}

/// De «src/a.rs:12:let x», la ruta. Vacía si solo lleva el número, y nada si es una línea de alrededor.
fn con_su_linea(linea: &str) -> Option<&str> {
    // Los dos puntos de «C:\» no separan nada.
    let disco = if linea.as_bytes().get(1) == Some(&b':') && linea.as_bytes()[0].is_ascii_alphabetic() { 2 } else { 0 };
    let numero = |texto: &str| !texto.is_empty() && texto.bytes().all(|byte| byte.is_ascii_digit());
    let (primero, resto) = linea.get(disco..)?.split_once(':')?;
    if disco == 0 && numero(primero) {
        return Some("");
    }
    let (segundo, _) = resto.split_once(':')?;
    numero(segundo).then(|| &linea[..disco + primero.len()])
}

/// Las líneas de un archivo leído, sin el número que les pone la herramienta, y cuál es la primera. `None`: no los lleva.
pub fn numeradas(dicho: &str) -> Option<(usize, Vec<&str>)> {
    // Detrás puede traer una nota para la IA, que no es del archivo.
    let dicho = dicho.split("\n\n<system-reminder>").next().unwrap_or(dicho);
    let mut primera = None;
    let mut lineas = vec![];
    for linea in dicho.lines() {
        let (numero, texto) = linea.split_once(['\t', '→'])?;
        let numero: usize = numero.trim_start().parse().ok()?;
        if numero != *primera.get_or_insert(numero) + lineas.len() {
            // Lo de en medio se ha quitado por largo: hasta ahí se sabe qué línea es.
            break;
        }
        lineas.push(texto);
    }
    primera.map(|primera| (primera, lineas))
}

/// Lo que ha dicho una orden, sin la línea que añade el programa cuando falla, y con qué número ha acabado.
pub fn como_acabo(dicho: &str) -> (Option<i32>, &str) {
    let dicho = dicho.trim_matches('\n').trim_end();
    let primera = dicho.lines().next().unwrap_or_default();
    match primera.strip_prefix("Exit code ").and_then(|numero| numero.trim().parse().ok()) {
        Some(numero) => (Some(numero), dicho[primera.len()..].trim_start_matches(['\r', '\n'])),
        None => (None, dicho),
    }
}

/// Las últimas líneas con algo escrito, y cuántas hay en total.
pub fn las_ultimas(dicho: &str, cuantas: usize) -> (Vec<&str>, usize) {
    let todas: Vec<&str> = dicho.lines().collect();
    let desde = todas.len().saturating_sub(cuantas);
    (todas[desde..].to_vec(), todas.len())
}

/// De «carta.md:42», la ruta.
fn con_su_numero(linea: &str) -> Option<&str> {
    let (ruta, numero) = linea.rsplit_once(':')?;
    (!numero.is_empty() && numero.bytes().all(|byte| byte.is_ascii_digit())).then_some(ruta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_una_busqueda_salen_sus_paginas_con_su_sitio() {
        let dicho = "Web search results for query: \"pan\"\n\nLinks: [{\"title\":\"El  pan\\nde hoy\",\"url\":\"https://www.Example.com/a?b\"},{\"title\":\"\",\"url\":\"http://otro.es\"},{\"title\":\"malo\",\"url\":\"javascript:alert(1)\"}]\n\nY más texto\nLinks: [{\"title\":\"Repe\",\"url\":\"http://otro.es\"}]\n\nREMINDER: nada";
        let pagina = |titulo: &str, direccion: &str, sitio: &str| Pagina { titulo: titulo.into(), direccion: direccion.into(), sitio: sitio.into() };
        assert_eq!(paginas(dicho), [pagina("El pan de hoy", "https://www.Example.com/a?b", "example.com"), pagina("http://otro.es", "http://otro.es", "otro.es")]);
        assert_eq!(paginas("Links: esto no es una lista\nLinks: [1, {}]"), []);
        assert_eq!(paginas("sin enlaces"), []);
    }

    #[test]
    fn sin_lista_salen_las_paginas_que_se_nombran() {
        let dicho = "Según [El pan de hoy](https://www.uno.es/a) y https://dos.es/b, sube. http: nada, httpño ¡y [El pan](https://www.uno.es/a)!\n[](https://tres.es)";
        let salen: Vec<(String, String)> = nombradas(dicho).into_iter().map(|una| (una.titulo, una.sitio)).collect();
        let con = |titulo: &str, sitio: &str| (titulo.to_string(), sitio.to_string());
        assert_eq!(salen, [con("El pan de hoy", "uno.es"), con("https://dos.es/b", "dos.es"), con("https://tres.es", "tres.es")]);
        assert_eq!(nombradas("nada que ver, http"), []);
    }

    #[test]
    fn el_sitio_es_el_de_verdad_aunque_quiera_parecer_otro() {
        assert_eq!(sitio_de("https://google.com@malo.es/x").as_deref(), Some("malo.es"));
        assert_eq!(sitio_de("https://a.es:8080#b").as_deref(), Some("a.es:8080"));
        assert_eq!((sitio_de("file:///C:/x"), sitio_de("https:///x"), sitio_de("")), (None, None, None));
    }

    fn ve(dicho: &str, como: &str) -> Option<Vec<(String, Option<usize>)>> {
        hallados(dicho, como, "en.rs").map(|todos| todos.into_iter().map(|uno| (uno.ruta, uno.veces)).collect())
    }

    #[test]
    fn se_sabe_en_que_archivos_ha_salido_y_cuantas_veces() {
        let con = |ruta: &str, veces| (ruta.to_string(), veces);
        assert_eq!(ve("Found 2 files\nsrc/a.rs\nC:\\pan\\b.rs", ""), Some(vec![con("src/a.rs", None), con("C:\\pan\\b.rs", None)]));
        assert_eq!(
            ve("src/a.rs:3:let x = 1:2;\nsrc/a.rs-4-otra\n--\nC:\\pan\\b.rs:12:uno\nsrc/a.rs:9:dos", "content"),
            Some(vec![con("src/a.rs", Some(2)), con("C:\\pan\\b.rs", Some(1))])
        );
        assert_eq!(ve("3:uno\n9:dos", "content"), Some(vec![con("en.rs", Some(2))]));
        assert_eq!(ve("C:\\a.rs:4\n\nFound 4 total occurrences across 1 file.", "count"), Some(vec![con("C:\\a.rs", Some(4))]));
        assert_eq!(
            ve("index.html:42\nC:\\pan\\a.txt:1\nindex.html:50: abre: a las 8.30", ""),
            Some(vec![con("index.html", Some(2)), con("C:\\pan\\a.txt", Some(1))])
        );
        assert_eq!(ve("No files found", ""), Some(vec![]));
        assert_eq!(ve("Error: no se puede mirar ahí", ""), None);
    }

    #[test]
    fn lo_leido_se_separa_de_sus_numeros() {
        assert_eq!(numeradas("1\tuno\n2\t\tdos\n3\t"), Some((1, vec!["uno", "\tdos", ""])));
        assert_eq!(numeradas("    12→doce\n    13→trece\n\n<system-reminder>\nnota\n</system-reminder>"), Some((12, vec!["doce", "trece"])));
        // Si falta un trozo en medio, solo se numera lo seguido.
        assert_eq!(numeradas("1\tuno\n9\tnueve"), Some((1, vec!["uno"])));
        assert_eq!((numeradas("un texto"), numeradas("")), (None, None));
    }

    #[test]
    fn de_una_orden_que_falla_se_sabe_con_que_numero_y_se_ve_lo_ultimo() {
        assert_eq!(como_acabo("Exit code 101\n\nerror: pan\n"), (Some(101), "error: pan"));
        assert_eq!(como_acabo("Exit code 1"), (Some(1), ""));
        assert_eq!(como_acabo("\nTodo bien\n"), (None, "Todo bien"));
        assert_eq!(las_ultimas("a\nb\nc", 2), (vec!["b", "c"], 3));
        assert_eq!(las_ultimas("", 2), (vec![], 0));
    }
}
