// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los archivos y las carpetas de un proyecto, preparados para buscar en todos a cada letra.

use std::collections::HashSet;

use gpui_kit::assets::IconName;

use crate::flotante::llano;

#[derive(Default)]
pub struct Indice {
    /// Las carpetas, acabadas en «/», y después los archivos.
    rutas: Vec<String>,
    /// Las mismas sin mayúsculas ni acentos y todas seguidas: mirarlas enteras es una pasada de memoria.
    llanas: Vec<u8>,
    sitios: Vec<Sitio>,
}

/// Por dónde cae una ruta en `llanas`.
struct Sitio {
    desde: usize,
    nombre: usize,
    /// Sin la barra del final, si es una carpeta.
    hasta: usize,
    /// Qué letras lleva, para descartarla sin leerla.
    letras: u64,
}

/// Cómo casa una ruta con lo que se busca, de mejor a peor.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Casa {
    Empieza,
    EmpiezaPalabra,
    Nombre,
    Ruta,
    Salteada,
}

impl Indice {
    /// A partir de los archivos, que vienen con la ruta desde el proyecto. Una carpeta con su propio git
    /// llega como uno más, acabada en «/»: de ella no se sabe qué hay dentro.
    pub fn de(archivos: &[String]) -> Self {
        let carpetas: HashSet<&str> =
            archivos.iter().flat_map(|ruta| ruta.match_indices('/').map(|(ix, _)| &ruta[..=ix])).collect();
        // Las que solo se distinguen en un acento van en el orden en que lleguen, y el de un conjunto cambia cada vez.
        let mut carpetas: Vec<&str> = carpetas.into_iter().collect();
        carpetas.sort_unstable();
        let sueltos = archivos.iter().map(String::as_str).filter(|ruta| !ruta.ends_with('/'));
        let mut rutas: Vec<String> = carpetas.into_iter().chain(sueltos).map(String::from).collect();
        // Lo que empieza por un punto es de los programas: detrás de lo demás.
        rutas.sort_by_cached_key(|ruta| (!ruta.ends_with('/'), nombre_de(ruta).starts_with('.'), llano(ruta)));
        let (mut llanas, mut sitios) = (vec![], Vec::with_capacity(rutas.len()));
        for ruta in &rutas {
            let desde = llanas.len();
            llanas.extend(llano(ruta.trim_end_matches('/')).into_bytes());
            let suya = &llanas[desde..];
            let nombre = suya.iter().rposition(|letra| *letra == b'/').map_or(desde, |ix| desde + ix + 1);
            sitios.push(Sitio { desde, nombre, hasta: llanas.len(), letras: letras(suya) });
        }
        Self { rutas, llanas, sitios }
    }

    pub fn vacio(&self) -> bool {
        self.rutas.is_empty()
    }

    /// La carpeta que se ha escrito, como se llama de verdad. La del proyecto es «».
    pub fn carpeta(&self, dicha: &str) -> Option<&str> {
        if dicha.is_empty() {
            return Some("");
        }
        let dicha = dicha.trim_end_matches('/');
        let llana = llano(dicha).into_bytes();
        let suyas = self.sitios.iter().zip(&self.rutas).filter(|(sitio, ruta)| {
            ruta.ends_with('/') && self.llanas[sitio.desde..sitio.hasta] == llana
        });
        // Antes la que se llama tal cual que la que solo se distingue en un acento.
        suyas.map(|(_, ruta)| ruta.as_str()).min_by_key(|ruta| ruta.trim_end_matches('/') != dicha)
    }

    /// Lo que hay justo dentro de una carpeta, dicha con su nombre de verdad: primero, las carpetas.
    pub fn dentro<'a>(&'a self, carpeta: &str) -> impl Iterator<Item = &'a str> + use<'a> {
        let (carpeta, suyo) = (carpeta.to_string(), llano(carpeta).len());
        self.sitios.iter().zip(&self.rutas).filter_map(move |(sitio, ruta)| {
            let justo = sitio.nombre - sitio.desde == suyo;
            (justo && ruta.starts_with(&carpeta)).then_some(ruta.as_str())
        })
    }

    /// Las que mejor casan, hasta `cuantas`, a cualquier hondura dentro de una carpeta, dicha con su nombre de verdad.
    pub fn busca(&self, pide: &str, carpeta: &str, cuantas: usize) -> Vec<&str> {
        /// Con tantas que solo llevan las letras sueltas da igual cuáles salgan: hay que escribir más.
        const BASTANTES: usize = 2_000;
        let (pide, suyo) = (llano(pide.trim()).into_bytes(), llano(carpeta).len());
        let sin_huecos: Vec<u8> = pide.iter().copied().filter(|letra| *letra != b' ').collect();
        let suyas = letras(&pide);
        let mut casan: Vec<(Casa, usize, usize)> = vec![];
        let (mut seguidas, mut salteadas) = (0, 0);
        for (ix, sitio) in self.sitios.iter().enumerate().filter(|(_, sitio)| sitio.letras & suyas == suyas) {
            let ruta = &self.llanas[sitio.desde..sitio.hasta];
            if ruta.len() <= suyo || !self.rutas[ix].starts_with(carpeta) {
                continue;
            }
            // De la carpeta en la que se está no se mira el nombre: lo llevan todas.
            let ruta = &ruta[suyo..];
            if let Some(casa) = casa(&pide, ruta, sitio.nombre - sitio.desde - suyo) {
                casan.push((casa, ruta.len(), ix));
                seguidas += 1;
            } else if seguidas < cuantas && salteadas < BASTANTES && van_en_orden(&sin_huecos, ruta) {
                casan.push((Casa::Salteada, ruta.len(), ix));
                salteadas += 1;
            }
        }
        if casan.len() > cuantas {
            casan.select_nth_unstable(cuantas);
            casan.truncate(cuantas);
        }
        casan.sort_unstable();
        casan.into_iter().map(|(_, _, ix)| self.rutas[ix].as_str()).collect()
    }
}

fn nombre_de(ruta: &str) -> &str {
    let entera = ruta.trim_end_matches('/');
    entera.rfind('/').map_or(entera, |ix| &entera[ix + 1..])
}

/// Un bit por letra. Las que no tienen el suyo no cuentan, ni en lo que se busca ni en las rutas.
fn letras(texto: &[u8]) -> u64 {
    texto.iter().fold(0, |letras, letra| {
        letras
            | match letra {
                b'a'..=b'z' => 1 << (letra - b'a'),
                b'0'..=b'9' => 1 << (26 + letra - b'0'),
                b'.' => 1 << 36,
                b'_' => 1 << 37,
                b'-' => 1 << 38,
                b'/' => 1 << 39,
                _ => 0,
            }
    })
}

/// Si lo escrito está seguido, y dónde.
fn casa(pide: &[u8], ruta: &[u8], nombre: usize) -> Option<Casa> {
    let ix = donde(pide, ruta)?;
    let en_el_nombre = if ix < nombre { donde(pide, &ruta[nombre..]) } else { Some(ix - nombre) };
    Some(match en_el_nombre {
        None => Casa::Ruta,
        Some(0) => Casa::Empieza,
        Some(ix) if !ruta[nombre + ix - 1].is_ascii_alphanumeric() => Casa::EmpiezaPalabra,
        Some(_) => Casa::Nombre,
    })
}

fn donde(aguja: &[u8], pajar: &[u8]) -> Option<usize> {
    let primera = aguja.first()?;
    let ultimo = pajar.len().checked_sub(aguja.len())?;
    (0..=ultimo).find(|ix| pajar[*ix] == *primera && pajar[*ix..].starts_with(aguja))
}

/// Si están todas las letras y en su orden, aunque haya otras en medio.
fn van_en_orden(pide: &[u8], ruta: &[u8]) -> bool {
    let mut quedan = pide;
    for letra in ruta {
        match quedan {
            [] => return true,
            [primera, resto @ ..] if primera == letra => quedan = resto,
            _ => {}
        }
    }
    quedan.is_empty()
}

/// El dibujo de un archivo, según lo que es.
pub fn icono(ruta: &str) -> IconName {
    let fin = nombre_de(ruta).rsplit_once('.').map(|(_, fin)| fin.to_lowercase()).unwrap_or_default();
    match fin.as_str() {
        "md" | "txt" | "pdf" | "doc" | "docx" | "odt" | "rtf" => IconName::FileText,
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "ico" | "bmp" | "avif" => IconName::FileImage,
        "csv" | "xls" | "xlsx" | "ods" => IconName::FileSpreadsheet,
        "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "lock" => IconName::FileBraces,
        "ps1" | "cmd" | "bat" | "sh" => IconName::FileTerminal,
        "mp4" | "mov" | "webm" | "mkv" => IconName::FileVideoCamera,
        "mp3" | "wav" | "ogg" | "m4a" | "flac" => IconName::FileMusic,
        "zip" | "rar" | "7z" | "gz" | "tar" => IconName::FileArchive,
        "ttf" | "otf" | "woff" | "woff2" => IconName::FileType,
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "html" | "css" | "scss" | "sql" | "c" | "h"
        | "cpp" | "cs" | "go" | "java" | "kt" | "swift" | "php" | "rb" | "lua" | "vue" | "svelte" => IconName::FileCode,
        _ => IconName::File,
    }
}

#[cfg(test)]
mod pruebas {
    use super::Indice;

    fn indice(archivos: &[&str]) -> Indice {
        Indice::de(&archivos.iter().map(|ruta| ruta.to_string()).collect::<Vec<_>>())
    }

    fn dentro(indice: &Indice, carpeta: &str) -> Vec<String> {
        indice.dentro(carpeta).map(String::from).collect()
    }

    #[test]
    fn las_carpetas_salen_de_las_rutas_y_van_delante() {
        let indice = indice(&["z.md", "src/motor/mod.rs", "src/main.rs", ".gitignore", ".claude/x.md", "LEEME.md"]);
        assert_eq!(dentro(&indice, ""), ["src/", ".claude/", "LEEME.md", "z.md", ".gitignore"]);
        assert_eq!(dentro(&indice, "src/"), ["src/motor/", "src/main.rs"]);
        assert_eq!(dentro(&indice, "src/motor/"), ["src/motor/mod.rs"]);
    }

    #[test]
    fn una_carpeta_con_su_propio_git_es_una_carpeta_y_no_un_archivo() {
        let indice = indice(&["aparte/", "aparte.md"]);
        assert_eq!(dentro(&indice, ""), ["aparte/", "aparte.md"]);
        assert_eq!(indice.carpeta("aparte/"), Some("aparte/"));
        assert!(dentro(&indice, "aparte/").is_empty());
    }

    #[test]
    fn una_carpeta_se_encuentra_aunque_se_escriba_de_otra_forma() {
        let indice = indice(&["Diseño/Página 1.md", "diseño.md"]);
        assert_eq!(indice.carpeta("diseño/"), Some("Diseño/"));
        assert_eq!(indice.carpeta(""), Some(""));
        assert_eq!(indice.carpeta("diseño.md/"), None);
        assert_eq!(indice.carpeta("otra/"), None);
        assert_eq!(dentro(&indice, "Diseño/"), ["Diseño/Página 1.md"]);
    }

    /// Sus nombres no miden lo mismo: cortar las rutas de una por donde acaba la otra partiría una letra.
    #[test]
    fn dos_carpetas_que_se_distinguen_en_un_acento_no_se_mezclan() {
        let (con, sin, otro) = ("Canción/ñu.txt", "Cancion/ñu.txt", "Cancion/uva.txt");
        for archivos in [[con, sin, otro], [otro, sin, con]] {
            let indice = indice(&archivos);
            assert_eq!(dentro(&indice, "Canción/"), ["Canción/ñu.txt"]);
            assert_eq!(dentro(&indice, "Cancion/"), ["Cancion/uva.txt", "Cancion/ñu.txt"]);
            assert_eq!(indice.busca("u", "Canción/", 50), ["Canción/ñu.txt"]);
            // La que se llama tal cual y, si ninguna, siempre la misma.
            assert_eq!(indice.carpeta("Canción/"), Some("Canción/"));
            assert_eq!(indice.carpeta("Cancion/"), Some("Cancion/"));
            assert_eq!(indice.carpeta("cancion/"), Some("Cancion/"));
        }
    }

    #[test]
    fn primero_los_que_se_llaman_asi() {
        let indice = indice(&["tema/otro.rs", "src/mi_tema.rs", "src/tema.rs", "src/untema.rs", "tres/meta.rs"]);
        let mejores = ["tema/", "src/tema.rs", "src/mi_tema.rs", "src/untema.rs", "tema/otro.rs", "tres/meta.rs"];
        assert_eq!(indice.busca("tema", "", 50), mejores);
        assert_eq!(indice.busca("tema", "", 2), ["tema/", "src/tema.rs"]);
        assert_eq!(indice.busca("pagina", "", 50), Vec::<&str>::new());
    }

    #[test]
    fn se_busca_a_cualquier_hondura_dentro_de_una_carpeta() {
        let indice = indice(&["src/a/b/mod.rs", "src/mod.rs", "otra/mod.rs", "src/a/x.rs"]);
        assert_eq!(indice.busca("mod", "src/", 50), ["src/mod.rs", "src/a/b/mod.rs"]);
        // El nombre de la carpeta en la que se está no cuenta: lo llevan todas.
        assert_eq!(indice.busca("src", "src/", 50), Vec::<&str>::new());
        assert_eq!(indice.busca("a/x", "", 50), ["src/a/x.rs"]);
        assert_eq!(indice.busca("PAGINA 1", "", 50), Vec::<&str>::new());
    }

    #[test]
    fn da_igual_mayuscula_que_acento() {
        let indice = indice(&["Diseño/Página 1.md"]);
        assert_eq!(indice.busca("pagina 1", "", 50), ["Diseño/Página 1.md"]);
        assert_eq!(indice.busca("PÁG", "Diseño/", 50), ["Diseño/Página 1.md"]);
    }
}
