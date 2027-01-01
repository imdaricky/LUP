// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo justo de TOML, que es como escriben sus ajustes Codex y Grok: leerlo, y poner o quitar un apartado entero sin
//! tocar una letra de los demás.
//!
//! Lo que se escribe de otra manera (en una línea, o con puntos) se lee, pero no se quita: se dice y se abre el archivo.

use super::escribe::{linea_de, salto};
use super::json::Roto;

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Texto(String),
    Lista(Vec<Valor>),
    Tabla(Vec<(Vec<String>, Valor)>),
    /// Un número, una fecha, sí o no: tal como está escrito.
    Suelto(String),
}

impl Valor {
    pub fn texto(&self) -> Option<&str> {
        if let Valor::Texto(texto) = self { Some(texto) } else { None }
    }

    pub fn lista(&self) -> &[Valor] {
        if let Valor::Lista(lista) = self { lista } else { &[] }
    }

    pub fn es(&self, palabra: &str) -> bool {
        matches!(self, Valor::Suelto(suyo) if suyo == palabra)
    }

    fn en(&self, camino: &[String]) -> Option<&Valor> {
        if camino.is_empty() {
            return Some(self);
        }
        let Valor::Tabla(pares) = self else { return None };
        pares.iter().find_map(|(clave, valor)| valor.en(camino.strip_prefix(clave.as_slice())?))
    }
}

/// Un `clave = valor`, con su camino entero y el sitio del valor.
#[derive(Debug, Clone, PartialEq)]
struct Puesto {
    camino: Vec<String>,
    valor: Valor,
    de: usize,
    a: usize,
    /// En qué apartado está escrito. `None`, antes del primero.
    en: Option<usize>,
}

/// La línea de un `[apartado]`.
#[derive(Debug, Clone, PartialEq)]
struct Cabecera {
    camino: Vec<String>,
    de: usize,
    a: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Toml {
    puestos: Vec<Puesto>,
    cabeceras: Vec<Cabecera>,
}

/// Por qué no se ha podido cambiar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum No {
    Roto(Roto),
    /// Está, pero escrito de una manera que no se sabe quitar sin riesgo.
    DeOtraManera,
}

impl From<Roto> for No {
    fn from(roto: Roto) -> Self {
        No::Roto(roto)
    }
}

fn duena(camino: &[&str]) -> Vec<String> {
    camino.iter().map(|parte| parte.to_string()).collect()
}

impl Toml {
    pub fn en(&self, camino: &[&str]) -> Option<&Valor> {
        let camino = duena(camino);
        self.puestos.iter().find_map(|uno| uno.valor.en(camino.strip_prefix(uno.camino.as_slice())?))
    }

    pub fn texto_en(&self, camino: &[&str]) -> Option<&str> {
        self.en(camino)?.texto()
    }

    /// Los nombres que cuelgan de ahí, en el orden en que salen: de `mcp_servers`, sus conexiones.
    pub fn dentro_de(&self, camino: &[&str]) -> Vec<String> {
        let raiz = duena(camino);
        let mut nombres: Vec<String> = vec![];
        let mut apunta = |camino: &[String]| {
            if let Some(nombre) = camino.strip_prefix(raiz.as_slice()).and_then(|resto| resto.first())
                && !nombres.contains(nombre)
            {
                nombres.push(nombre.clone());
            }
        };
        let mut sitios: Vec<(usize, Vec<String>)> =
            self.cabeceras.iter().map(|una| (una.de, una.camino.clone())).collect();
        for uno in &self.puestos {
            sitios.push((uno.de, uno.camino.clone()));
            if let Valor::Tabla(pares) = &uno.valor {
                sitios.extend(pares.iter().map(|(clave, _)| (uno.de, [uno.camino.clone(), clave.clone()].concat())));
            }
        }
        sitios.sort_by_key(|(de, _)| *de);
        sitios.iter().for_each(|(_, camino)| apunta(camino));
        nombres
    }
}

// ---------------------------------------------------------------------------------------------
// Leer

struct Lector<'a> {
    texto: &'a str,
    va: usize,
}

const HONDO: usize = 50;

pub fn lee(texto: &str) -> Result<Toml, Roto> {
    let mut lector = Lector { texto, va: if texto.starts_with('\u{feff}') { 3 } else { 0 } };
    lector.todo().ok_or_else(|| Roto(linea_de(texto, lector.va)))
}

impl Lector<'_> {
    fn todo(&mut self) -> Option<Toml> {
        let mut todo = Toml::default();
        loop {
            self.hueco(true);
            let Some(letra) = self.mira() else { return Some(todo) };
            if letra == b'[' {
                let de = self.va;
                let de_lista = self.texto[de..].starts_with("[[");
                self.va += 1 + usize::from(de_lista);
                let camino = self.clave()?;
                let cierra = if de_lista { "]]" } else { "]" };
                if !self.texto[self.va..].starts_with(cierra) {
                    return None;
                }
                self.va += cierra.len();
                self.acaba_la_linea()?;
                todo.cabeceras.push(Cabecera { camino, de, a: self.va });
                continue;
            }
            let clave = self.clave()?;
            if !self.come(b'=') {
                return None;
            }
            self.hueco(false);
            let de = self.va;
            let valor = self.valor(0)?;
            let a = self.va;
            self.acaba_la_linea()?;
            let en = todo.cabeceras.len().checked_sub(1);
            let camino = [en.map(|en| todo.cabeceras[en].camino.clone()).unwrap_or_default(), clave].concat();
            todo.puestos.push(Puesto { camino, valor, de, a, en });
        }
    }

    fn mira(&self) -> Option<u8> {
        self.texto.as_bytes().get(self.va).copied()
    }

    fn come(&mut self, letra: u8) -> bool {
        let esta = self.mira() == Some(letra);
        self.va += usize::from(esta);
        esta
    }

    /// Espacios y, si se puede cambiar de línea, también saltos y comentarios.
    fn hueco(&mut self, de_linea: bool) {
        loop {
            match self.mira() {
                Some(b' ' | b'\t') => self.va += 1,
                Some(b'\r' | b'\n') if de_linea => self.va += 1,
                Some(b'#') if de_linea => self.hasta_el_salto(),
                _ => return,
            }
        }
    }

    fn hasta_el_salto(&mut self) {
        self.va = self.texto[self.va..].find('\n').map_or(self.texto.len(), |ix| self.va + ix);
    }

    /// Detrás de algo solo puede haber un comentario.
    fn acaba_la_linea(&mut self) -> Option<()> {
        self.hueco(false);
        match self.mira() {
            Some(b'#') => self.hasta_el_salto(),
            None | Some(b'\r' | b'\n') => {}
            Some(_) => return None,
        }
        Some(())
    }

    /// `una.dos."tres cuatro"`.
    fn clave(&mut self) -> Option<Vec<String>> {
        let mut partes = vec![];
        loop {
            self.hueco(false);
            partes.push(match self.mira()? {
                b'"' | b'\'' => self.cadena()?,
                _ => {
                    let resto = &self.texto[self.va..];
                    let cuanto =
                        resto.find(|letra: char| !letra.is_ascii_alphanumeric() && letra != '_' && letra != '-');
                    let suelta = &resto[..cuanto.unwrap_or(resto.len())];
                    if suelta.is_empty() {
                        return None;
                    }
                    self.va += suelta.len();
                    suelta.to_string()
                }
            });
            self.hueco(false);
            if !self.come(b'.') {
                return Some(partes);
            }
        }
    }

    fn valor(&mut self, hondo: usize) -> Option<Valor> {
        if hondo > HONDO {
            return None;
        }
        match self.mira()? {
            b'"' | b'\'' => self.cadena().map(Valor::Texto),
            b'[' => {
                self.va += 1;
                let mut cosas = vec![];
                loop {
                    self.hueco(true);
                    if self.come(b']') {
                        return Some(Valor::Lista(cosas));
                    }
                    cosas.push(self.valor(hondo + 1)?);
                    self.hueco(true);
                    if !self.come(b',') && self.mira()? != b']' {
                        return None;
                    }
                }
            }
            b'{' => {
                self.va += 1;
                let mut pares = vec![];
                loop {
                    self.hueco(true);
                    if self.come(b'}') {
                        return Some(Valor::Tabla(pares));
                    }
                    let clave = self.clave()?;
                    if !self.come(b'=') {
                        return None;
                    }
                    self.hueco(false);
                    pares.push((clave, self.valor(hondo + 1)?));
                    self.hueco(true);
                    if !self.come(b',') && self.mira()? != b'}' {
                        return None;
                    }
                }
            }
            _ => {
                let resto = &self.texto[self.va..];
                let cuanto = resto.find(|letra: char| !letra.is_ascii_alphanumeric() && !"+-.:_".contains(letra));
                let suelto = &resto[..cuanto.unwrap_or(resto.len())];
                let vale = matches!(suelto, "true" | "false" | "inf" | "nan" | "+inf" | "-inf" | "+nan" | "-nan")
                    || suelto.trim_start_matches(['+', '-']).starts_with(|letra: char| letra.is_ascii_digit());
                self.va += suelto.len();
                vale.then(|| Valor::Suelto(suelto.into()))
            }
        }
    }

    /// De las cuatro maneras: `"…"`, `'…'` y, con tres comillas, de varias líneas.
    fn cadena(&mut self) -> Option<String> {
        let resto = &self.texto[self.va..];
        for comillas in ["\"\"\"", "'''"] {
            if let Some(dentro) = resto.strip_prefix(comillas) {
                let con_barras = comillas == "\"\"\"";
                let mut fin = 0;
                loop {
                    let trozo = &dentro[fin..];
                    if trozo.starts_with(comillas) {
                        break;
                    }
                    let letra = trozo.chars().next()?;
                    fin += letra.len_utf8();
                    if con_barras && letra == '\\' {
                        fin += dentro[fin..].chars().next()?.len_utf8();
                    }
                }
                // Pueden acabar en cuatro o cinco comillas: las de más son del texto.
                while dentro[fin + 3..].starts_with(&comillas[..1]) {
                    fin += 1;
                }
                self.va += fin + 6;
                let limpio =
                    dentro[..fin].strip_prefix("\r\n").or(dentro[..fin].strip_prefix('\n')).unwrap_or(&dentro[..fin]);
                return if con_barras { sin_barras(limpio) } else { Some(limpio.into()) };
            }
        }
        let comilla = resto.chars().next()?;
        let mut fin = 1;
        loop {
            let letra = resto[fin..].chars().next().filter(|letra| *letra != '\n')?;
            if letra == comilla {
                break;
            }
            fin += letra.len_utf8();
            if letra == '\\' && comilla == '"' {
                fin += resto[fin..].chars().next()?.len_utf8();
            }
        }
        self.va += fin + 1;
        if comilla == '"' { sin_barras(&resto[1..fin]) } else { Some(resto[1..fin].into()) }
    }
}

fn sin_barras(escrito: &str) -> Option<String> {
    let mut dicho = String::new();
    let mut letras = escrito.chars();
    while let Some(letra) = letras.next() {
        if letra != '\\' {
            dicho.push(letra);
            continue;
        }
        let cifras = match letras.next()? {
            'n' => {
                dicho.push('\n');
                continue;
            }
            't' => {
                dicho.push('\t');
                continue;
            }
            'r' => {
                dicho.push('\r');
                continue;
            }
            'b' => {
                dicho.push('\u{8}');
                continue;
            }
            'f' => {
                dicho.push('\u{c}');
                continue;
            }
            'e' => {
                dicho.push('\u{1b}');
                continue;
            }
            suya @ ('"' | '\\') => {
                dicho.push(suya);
                continue;
            }
            'x' => 2,
            'u' => 4,
            'U' => 8,
            // Una barra al final de la línea la junta con la siguiente.
            hueco if hueco.is_whitespace() => {
                let resto = letras.as_str().trim_start().to_string();
                return Some(dicho + &sin_barras(&resto)?);
            }
            _ => return None,
        };
        let numero: String = letras.by_ref().take(cifras).collect();
        dicho.push(char::from_u32(u32::from_str_radix(&numero, 16).ok()?)?);
    }
    Some(dicho)
}

// ---------------------------------------------------------------------------------------------
// Cambiar

/// Un texto como se escribe en TOML. Las rutas de Windows, con comilla simple: así no hay que doblar las barras.
pub fn escrito(texto: &str) -> String {
    if texto.contains('\\') && !texto.contains(['\'', '\n', '\r', '\t']) {
        return format!("'{texto}'");
    }
    let mut dicho = String::from("\"");
    for letra in texto.chars() {
        match letra {
            '"' | '\\' => dicho.extend(['\\', letra]),
            '\n' => dicho.push_str("\\n"),
            '\r' => dicho.push_str("\\r"),
            '\t' => dicho.push_str("\\t"),
            rara if rara.is_control() => dicho.push_str(&format!("\\u{:04X}", rara as u32)),
            normal => dicho.push(normal),
        }
    }
    dicho + "\""
}

pub fn escrita(lista: &[String]) -> String {
    format!("[{}]", lista.iter().map(|una| escrito(una)).collect::<Vec<_>>().join(", "))
}

fn nombre_escrito(parte: &str) -> String {
    let sencillo =
        !parte.is_empty() && parte.chars().all(|letra| letra.is_ascii_alphanumeric() || "_-".contains(letra));
    if sencillo { parte.into() } else { escrito(parte) }
}

/// Un apartado nuevo al final, con esas líneas ya escritas.
pub fn anade_apartado(texto: &str, camino: &[&str], pares: &[(&str, String)]) -> Result<String, No> {
    let salto = salto(texto);
    lee(texto)?;
    let mut nuevo = texto.trim_end_matches(['\r', '\n', ' ', '\t']).to_string();
    if !nuevo.trim_start_matches('\u{feff}').is_empty() {
        nuevo += salto;
        nuevo += salto;
    }
    let nombre: Vec<String> = camino.iter().map(|parte| nombre_escrito(parte)).collect();
    nuevo += &format!("[{}]{salto}", nombre.join("."));
    for (clave, valor) in pares {
        nuevo += &format!("{} = {valor}{salto}", nombre_escrito(clave));
    }
    repasado(nuevo)
}

/// Quita el apartado y los que cuelgan de él. Los comentarios de justo encima del siguiente se quedan con el siguiente.
pub fn quita_apartado(texto: &str, camino: &[&str]) -> Result<String, No> {
    let todo = lee(texto)?;
    let camino = duena(camino);
    let es_suyo = |suyo: &[String]| suyo.starts_with(&camino);
    let suyas: Vec<usize> = (0..todo.cabeceras.len()).filter(|n| es_suyo(&todo.cabeceras[*n].camino)).collect();
    // Lo que se le haya puesto desde otro sitio, con puntos o en una línea, no se iría con él.
    let suelto = todo.puestos.iter().any(|uno| {
        let fuera = uno.en.is_none_or(|en| !suyas.contains(&en));
        fuera
            && (es_suyo(&uno.camino)
                || (camino.starts_with(&uno.camino) && uno.valor.en(&camino[uno.camino.len()..]).is_some()))
    });
    if suelto {
        return Err(No::DeOtraManera);
    }
    let mut queda = texto.to_string();
    for n in suyas.into_iter().rev() {
        let de = principio(texto, todo.cabeceras[n].de);
        let a =
            todo.cabeceras.get(n + 1).map_or(texto.len(), |otra| con_sus_comentarios(texto, principio(texto, otra.de)));
        queda.replace_range(de..a.max(de), "");
    }
    if queda.trim_end() != queda && texto.trim_end().len() >= queda.trim_end().len() {
        let fin = queda.trim_end().len();
        let salto = salto(texto);
        queda.truncate(fin);
        if fin > 0 {
            queda += salto;
        }
    }
    repasado(queda)
}

/// Pone una clave en un apartado que ya existe: la cambia si está o, si no, va la primera.
pub fn pon_en(texto: &str, camino: &[&str], clave: &str, valor: &str) -> Result<String, No> {
    let todo = lee(texto)?;
    let entero = duena(&[camino, &[clave]].concat());
    let mut nuevo = texto.to_string();
    if let Some(puesto) = todo.puestos.iter().find(|uno| uno.camino == entero) {
        nuevo.replace_range(puesto.de..puesto.a, valor);
    } else {
        let suyo = duena(camino);
        let cabecera = todo.cabeceras.iter().find(|una| una.camino == suyo).ok_or(No::DeOtraManera)?;
        nuevo.insert_str(cabecera.a, &format!("{}{} = {valor}", salto(texto), nombre_escrito(clave)));
    }
    repasado(nuevo)
}

fn principio(texto: &str, letra: usize) -> usize {
    texto[..letra].rfind('\n').map_or(0, |ix| ix + 1)
}

/// Desde dónde empiezan los comentarios que van pegados encima de esa línea.
fn con_sus_comentarios(texto: &str, mut linea: usize) -> usize {
    while linea > 0 {
        let encima = principio(texto, linea - 1);
        if !texto[encima..linea].trim_start().starts_with('#') {
            break;
        }
        linea = encima;
    }
    linea
}

fn repasado(texto: String) -> Result<String, No> {
    lee(&texto)?;
    Ok(texto)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AJUSTES: &str = r#"# Lo mío
model = "gpt-6" # el de siempre
notas = """
[mcp_servers.falsa]
no = "es de verdad"
"""

[mcp_servers.panes]
command = "npx"
args = [
  "-y", # sin preguntar
  "panes",
]

[mcp_servers.panes.env]
CLAVE = 'a\b'

# La de los mapas
[mcp_servers."los mapas"]
url = "https://mapas.example.com/mcp"
enabled = false

[tools]
web_search = true
"#;

    #[test]
    fn se_lee_lo_que_hay() {
        let todo = lee(AJUSTES).unwrap();
        assert_eq!(todo.dentro_de(&["mcp_servers"]), ["panes", "los mapas"]);
        assert_eq!(todo.texto_en(&["mcp_servers", "panes", "command"]), Some("npx"));
        let args = todo.en(&["mcp_servers", "panes", "args"]).unwrap().lista();
        assert_eq!(args.iter().filter_map(Valor::texto).collect::<Vec<_>>(), ["-y", "panes"]);
        assert_eq!(todo.texto_en(&["mcp_servers", "panes", "env", "CLAVE"]), Some(r"a\b"));
        assert!(todo.en(&["mcp_servers", "los mapas", "enabled"]).unwrap().es("false"));
        assert_eq!(todo.texto_en(&["notas"]), Some("[mcp_servers.falsa]\nno = \"es de verdad\"\n"));
        assert_eq!(todo.en(&["mcp_servers", "falsa", "no"]), None);
    }

    #[test]
    fn en_una_linea_o_con_puntos_tambien_se_lee() {
        let todo =
            lee("mcp_servers = { a = { command = \"x\" }, b.url = \"y\" }\n[otra]\nz.w = 1979-05-27T07:32:00Z\n")
                .unwrap();
        assert_eq!(todo.dentro_de(&["mcp_servers"]), ["a", "b"]);
        assert_eq!(todo.texto_en(&["mcp_servers", "a", "command"]), Some("x"));
        assert_eq!(todo.texto_en(&["mcp_servers", "b", "url"]), Some("y"));
        assert!(todo.en(&["otra", "z", "w"]).unwrap().es("1979-05-27T07:32:00Z"));
    }

    #[test]
    fn quitar_un_apartado_se_lleva_los_suyos_y_nada_mas() {
        let queda = quita_apartado(AJUSTES, &["mcp_servers", "panes"]).unwrap();
        let (de, a) = (AJUSTES.find("[mcp_servers.panes]").unwrap(), AJUSTES.find("# La de los mapas").unwrap());
        assert_eq!(queda, format!("{}{}", &AJUSTES[..de], &AJUSTES[a..]));
        // La última, con el final del archivo limpio.
        let queda = quita_apartado(AJUSTES, &["tools"]).unwrap();
        assert_eq!(queda, AJUSTES.replace("\n[tools]\nweb_search = true\n", ""));
        assert_eq!(quita_apartado(AJUSTES, &["no", "esta"]).unwrap(), AJUSTES);
    }

    #[test]
    fn lo_que_no_se_sabe_quitar_se_dice() {
        for escrito in [
            "mcp_servers = { a = { command = \"x\" } }",
            "mcp_servers.a.command = \"x\"",
            "[mcp_servers]\na = { command = \"x\" }",
            "[mcp_servers]\na.command = \"x\"",
        ] {
            assert_eq!(quita_apartado(escrito, &["mcp_servers", "a"]), Err(No::DeOtraManera), "{escrito}");
        }
    }

    #[test]
    fn se_anade_al_final_y_se_vuelve_a_leer_igual() {
        let pares =
            [("command", escrito(r"C:\mis cosas\pan.exe")), ("args", escrita(&["-y".into(), "a \"b\"\n".into()]))];
        let con = anade_apartado(AJUSTES, &["mcp_servers", "mi pan"], &pares).unwrap();
        assert!(con.starts_with(AJUSTES), "{con}");
        let todo = lee(&con).unwrap();
        assert_eq!(todo.texto_en(&["mcp_servers", "mi pan", "command"]), Some(r"C:\mis cosas\pan.exe"));
        assert_eq!(todo.en(&["mcp_servers", "mi pan", "args"]).unwrap().lista()[1].texto(), Some("a \"b\"\n"));
        assert_eq!(quita_apartado(&con, &["mcp_servers", "mi pan"]).unwrap(), AJUSTES);
        assert_eq!(anade_apartado("", &["a"], &[("b", "1".into())]).unwrap(), "[a]\nb = 1\n");
        assert_eq!(anade_apartado("x = 1\r\n", &["a"], &[("b", "1".into())]).unwrap(), "x = 1\r\n\r\n[a]\r\nb = 1\r\n");
    }

    #[test]
    fn se_enciende_y_se_apaga_sin_mover_nada() {
        let encendida = pon_en(AJUSTES, &["mcp_servers", "los mapas"], "enabled", "true").unwrap();
        assert_eq!(encendida, AJUSTES.replace("enabled = false", "enabled = true"));
        let apagada = pon_en(AJUSTES, &["mcp_servers", "panes"], "enabled", "false").unwrap();
        assert_eq!(apagada, AJUSTES.replace("[mcp_servers.panes]\n", "[mcp_servers.panes]\nenabled = false\n"));
    }

    #[test]
    fn uno_roto_dice_la_linea_y_no_se_toca() {
        for (roto, linea) in [
            ("a = 1\nb = \"sin cerrar\nc = 2", 2),
            ("a = 1\n[sin cerrar\n", 2),
            ("suelta\n", 1),
            ("a = [1, 2\nb = 3", 2),
            ("a = si", 1),
            ("a = 1 b = 2", 1),
        ] {
            assert_eq!(lee(roto), Err(Roto(linea)), "{roto}");
            assert!(anade_apartado(roto, &["x"], &[]).is_err());
        }
        assert!(lee(&format!("a = {}", "[".repeat(5_000))).is_err());
    }

    #[test]
    fn los_textos_raros_no_lo_tumban() {
        assert_eq!(lee("a = \"\\u00e9 \\\"ñ\\\" €\"").unwrap().texto_en(&["a"]), Some("é \"ñ\" €"));
        assert_eq!(lee("a = '''x''''").unwrap().texto_en(&["a"]), Some("x'"));
        assert_eq!(lee("a = \"\"\"uno \\\n   dos\"\"\"").unwrap().texto_en(&["a"]), Some("uno dos"));
        for raro in ["\"", "'''", "a = \"\\", "a = \"\\u12", "[", "[[", "a.", "= 1", "a = {", "€ = 1"] {
            assert!(lee(raro).is_err(), "{raro}");
        }
    }
}
