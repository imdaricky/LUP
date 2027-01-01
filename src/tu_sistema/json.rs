// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cambiar un JSON por el texto: se quita o se pone una cosa y lo demás queda letra por letra como estaba.
//!
//! Leerlo entero y volverlo a escribir perdería el orden, la forma de escribirlo y los comentarios, que algunas IA
//! admiten. Los comentarios y la coma de más se dan por buenos: si están ahí, es que su programa los entiende.

use serde_json::Value;

use super::escribe::{linea_de, salto};

/// Un valor y su sitio en el texto.
#[derive(Debug, Clone, PartialEq)]
pub struct Nodo {
    pub de: usize,
    pub a: usize,
    pub que: Que,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Que {
    Objeto(Vec<Miembro>),
    Lista(Vec<Nodo>),
    Texto(String),
    /// Un número, sí o no, o nada: tal como está escrito.
    Suelto(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Miembro {
    pub de: usize,
    pub clave: String,
    pub valor: Nodo,
}

/// En qué línea deja de entenderse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Roto(pub usize);

impl Nodo {
    /// Lo que cuelga de ahí, bajando por esas claves. Si una está repetida vale la última, como en todas partes.
    pub fn en(&self, camino: &[&str]) -> Option<&Nodo> {
        let Some((clave, resto)) = camino.split_first() else { return Some(self) };
        let Que::Objeto(miembros) = &self.que else { return None };
        miembros.iter().rev().find(|uno| uno.clave == *clave)?.valor.en(resto)
    }

    pub fn miembros(&self) -> &[Miembro] {
        if let Que::Objeto(miembros) = &self.que { miembros } else { &[] }
    }

    pub fn lista(&self) -> &[Nodo] {
        if let Que::Lista(lista) = &self.que { lista } else { &[] }
    }

    pub fn texto(&self) -> Option<&str> {
        if let Que::Texto(texto) = &self.que { Some(texto) } else { None }
    }

    pub fn texto_en(&self, clave: &str) -> Option<&str> {
        self.en(&[clave])?.texto()
    }

    pub fn es(&self, palabra: &str) -> bool {
        matches!(&self.que, Que::Suelto(suyo) if suyo == palabra)
    }
}

/// Lo que se pone nuevo, en el orden en que se quiere ver escrito.
#[derive(Debug, Clone, PartialEq)]
pub enum Nuevo {
    Objeto(Vec<(String, Nuevo)>),
    Lista(Vec<Nuevo>),
    Valor(Value),
}

impl From<&str> for Nuevo {
    fn from(texto: &str) -> Self {
        Nuevo::Valor(texto.into())
    }
}

impl Nuevo {
    fn escrito(&self, sangria: &str, unidad: &str, salto: &str) -> String {
        let dentro = format!("{sangria}{unidad}");
        match self {
            Nuevo::Valor(valor) => valor.to_string(),
            // Las listas, seguidas: son argumentos de una orden y así se leen como se escribirían.
            Nuevo::Lista(cosas) => {
                format!(
                    "[{}]",
                    cosas.iter().map(|una| una.escrito(&dentro, unidad, salto)).collect::<Vec<_>>().join(", ")
                )
            }
            Nuevo::Objeto(cosas) if cosas.is_empty() => "{}".into(),
            Nuevo::Objeto(cosas) => {
                let lineas: Vec<String> = cosas
                    .iter()
                    .map(|(clave, valor)| {
                        format!("{dentro}{}: {}", Value::from(clave.as_str()), valor.escrito(&dentro, unidad, salto))
                    })
                    .collect();
                format!("{{{salto}{}{salto}{sangria}}}", lineas.join(&format!(",{salto}")))
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Leer

struct Lector<'a> {
    texto: &'a str,
    va: usize,
}

/// Más hondo que esto no lo escribe nadie, y así un archivo hecho a mala idea no tumba el programa.
const HONDO: usize = 100;

pub fn lee(texto: &str) -> Result<Nodo, Roto> {
    let mut lector = Lector { texto, va: if texto.starts_with('\u{feff}') { 3 } else { 0 } };
    lector.todo().ok_or_else(|| Roto(linea_de(texto, lector.va)))
}

impl Lector<'_> {
    fn todo(&mut self) -> Option<Nodo> {
        self.hueco()?;
        let nodo = self.valor(0)?;
        self.hueco()?;
        (self.va == self.texto.len()).then_some(nodo)
    }

    fn mira(&self) -> Option<u8> {
        self.texto.as_bytes().get(self.va).copied()
    }

    fn come(&mut self, letra: u8) -> bool {
        let esta = self.mira() == Some(letra);
        self.va += usize::from(esta);
        esta
    }

    /// Espacios y comentarios. `None` es un comentario que no se cierra.
    fn hueco(&mut self) -> Option<()> {
        loop {
            let resto = &self.texto[self.va..];
            if let Some(b' ' | b'\t' | b'\r' | b'\n') = self.mira() {
                self.va += 1;
            } else if resto.starts_with("//") {
                self.va += resto.find('\n').unwrap_or(resto.len());
            } else if resto.starts_with("/*") {
                self.va += resto.find("*/")? + 2;
            } else {
                return Some(());
            }
        }
    }

    fn valor(&mut self, hondo: usize) -> Option<Nodo> {
        if hondo > HONDO {
            return None;
        }
        let de = self.va;
        let que = match self.mira()? {
            b'{' => self.objeto(hondo)?,
            b'[' => self.lista(hondo)?,
            b'"' => Que::Texto(self.cadena()?),
            _ => {
                let resto = &self.texto[de..];
                let cuanto = resto.find(|letra: char| !letra.is_ascii_alphanumeric() && !"+-.".contains(letra));
                let suelto = &resto[..cuanto.unwrap_or(resto.len())];
                serde_json::from_str::<Value>(suelto).ok()?;
                self.va += suelto.len();
                Que::Suelto(suelto.into())
            }
        };
        Some(Nodo { de, a: self.va, que })
    }

    fn cadena(&mut self) -> Option<String> {
        let de = self.va;
        let letras = self.texto.as_bytes();
        let mut va = de + 1;
        loop {
            match letras.get(va)? {
                b'"' => break,
                b'\\' => va += 2,
                b'\n' => {
                    self.va = va;
                    return None;
                }
                _ => va += 1,
            }
        }
        let dicho = serde_json::from_str(self.texto.get(de..=va)?).ok()?;
        self.va = va + 1;
        Some(dicho)
    }

    fn objeto(&mut self, hondo: usize) -> Option<Que> {
        self.va += 1;
        let mut miembros = vec![];
        loop {
            self.hueco()?;
            if self.come(b'}') {
                return Some(Que::Objeto(miembros));
            }
            let de = self.va;
            if self.mira()? != b'"' {
                return None;
            }
            let clave = self.cadena()?;
            self.hueco()?;
            if !self.come(b':') {
                return None;
            }
            self.hueco()?;
            miembros.push(Miembro { de, clave, valor: self.valor(hondo + 1)? });
            self.hueco()?;
            if !self.come(b',') && self.mira()? != b'}' {
                return None;
            }
        }
    }

    fn lista(&mut self, hondo: usize) -> Option<Que> {
        self.va += 1;
        let mut cosas = vec![];
        loop {
            self.hueco()?;
            if self.come(b']') {
                return Some(Que::Lista(cosas));
            }
            cosas.push(self.valor(hondo + 1)?);
            self.hueco()?;
            if !self.come(b',') && self.mira()? != b']' {
                return None;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Cambiar

/// Dónde empieza y acaba cada cosa que hay dentro.
fn trozos(caja: &Nodo) -> Vec<(usize, usize)> {
    match &caja.que {
        Que::Objeto(miembros) => miembros.iter().map(|uno| (uno.de, uno.valor.a)).collect(),
        Que::Lista(cosas) => cosas.iter().map(|una| (una.de, una.a)).collect(),
        _ => vec![],
    }
}

/// La coma que hay detrás de esa letra, saltándose espacios y comentarios.
fn coma_tras(texto: &str, desde: usize) -> Option<usize> {
    let mut lector = Lector { texto, va: desde };
    lector.hueco()?;
    (lector.mira() == Some(b',')).then_some(lector.va)
}

fn principio_de_linea(texto: &str, letra: usize) -> usize {
    texto[..letra].rfind('\n').map_or(0, |ix| ix + 1)
}

/// Dónde acaba la línea (sin su salto), si hasta ahí solo hay espacios o un comentario.
fn fin_si_no_hay_mas(texto: &str, desde: usize) -> Option<usize> {
    let fin = texto[desde..].find('\n').map_or(texto.len(), |ix| desde + ix);
    let resto = texto[desde..fin].trim();
    let comentario = resto.starts_with("//") || (resto.starts_with("/*") && resto.find("*/") == Some(resto.len() - 2));
    (resto.is_empty() || comentario).then_some(fin)
}

fn sangria_de(texto: &str, letra: usize) -> &str {
    let linea = &texto[principio_de_linea(texto, letra)..letra];
    &linea[..linea.len() - linea.trim_start_matches([' ', '\t']).len()]
}

/// Con qué se mete cada nivel en ese archivo. Dos espacios, si no se puede saber.
fn unidad(texto: &str) -> String {
    texto
        .lines()
        .map(|linea| &linea[..linea.len() - linea.trim_start_matches([' ', '\t']).len()])
        .find(|sangria| !sangria.is_empty())
        .map_or_else(|| "  ".into(), |sangria| if sangria.starts_with('\t') { "\t".into() } else { sangria.into() })
}

/// Quita la que hace `cual` de esa caja, con su coma y, si está sola en su línea, con la línea.
fn quita_de(texto: &str, caja: &Nodo, cual: usize) -> String {
    let trozos = trozos(caja);
    let (de, a) = trozos[cual];
    let coma = coma_tras(texto, a);
    let hasta = coma.map_or(a, |coma| coma + 1);
    let linea = principio_de_linea(texto, de);
    let sola = texto[linea..de].trim().is_empty() && linea > caja.de;
    let (desde, hasta) = match fin_si_no_hay_mas(texto, hasta).filter(|_| sola) {
        Some(fin) => (linea, (fin + 1).min(texto.len())),
        None => match trozos.get(cual + 1) {
            Some((siguiente, _)) if texto[hasta..*siguiente].trim().is_empty() => (de, *siguiente),
            Some(_) => (de, hasta),
            // La última de una línea seguida: se va con el espacio que la separaba.
            None => (texto[..de].trim_end_matches([' ', '\t']).len().max(caja.de + 1), hasta),
        },
    };
    let mut queda = texto.to_string();
    queda.replace_range(desde..hasta, "");
    // Si era la última y no llevaba coma, a la de antes le sobra la suya.
    if coma.is_none()
        && cual > 0
        && let Some(sobra) = coma_tras(texto, trozos[cual - 1].1)
    {
        queda.replace_range(sobra..=sobra, "");
    }
    queda
}

/// Lo pone detrás de lo último que haya en esa caja, con su misma sangría.
fn anade_a(texto: &str, caja: &Nodo, escribe: impl Fn(&str, &str) -> String) -> String {
    let (unidad, salto) = (unidad(texto), salto(texto));
    let Some((primera, _)) = trozos(caja).first().copied() else {
        let fuera = sangria_de(texto, caja.de).to_string();
        let dentro = format!("{fuera}{unidad}");
        let vacia = texto[caja.de + 1..caja.a - 1].trim().is_empty();
        let nuevo = escribe(&dentro, &unidad);
        return match vacia {
            true => format!("{}{salto}{dentro}{nuevo}{salto}{fuera}{}", &texto[..=caja.de], &texto[caja.a - 1..]),
            // Dentro solo hay un comentario: se deja, detrás.
            false => format!("{}{salto}{dentro}{nuevo}{}", &texto[..=caja.de], &texto[caja.de + 1..]),
        };
    };
    let ultima = trozos(caja).last().map_or(caja.de + 1, |(_, a)| *a);
    let seguida = !texto[caja.de..primera].contains('\n');
    let coma = coma_tras(texto, ultima);
    if seguida {
        let nuevo = escribe(sangria_de(texto, caja.de), &unidad);
        let (corte, con) = coma.map_or((ultima, format!(", {nuevo}")), |coma| (coma + 1, format!(" {nuevo}")));
        return format!("{}{con}{}", &texto[..corte], &texto[corte..]);
    }
    let sangria = sangria_de(texto, primera).to_string();
    let nuevo = escribe(&sangria, &unidad);
    // El comentario que acompaña a lo último se queda con él.
    let tras = coma.map_or(ultima, |coma| coma + 1);
    let corte =
        fin_si_no_hay_mas(texto, tras).map_or(tras, |fin| if texto[..fin].ends_with('\r') { fin - 1 } else { fin });
    match coma {
        Some(_) => format!("{}{salto}{sangria}{nuevo},{}", &texto[..corte], &texto[corte..]),
        None => format!("{},{}{salto}{sangria}{nuevo}{}", &texto[..ultima], &texto[ultima..corte], &texto[corte..]),
    }
}

/// Un archivo vacío vale como un objeto vacío.
fn base(texto: &str) -> String {
    if texto.trim_matches(['\u{feff}', ' ', '\t', '\r', '\n']).is_empty() { "{}\n".into() } else { texto.into() }
}

/// Pone ese valor en `camino`, creando lo que falte por medio. Si ya había algo ahí, lo cambia.
pub fn pon(texto: &str, camino: &[&str], valor: &Nuevo) -> Result<String, Roto> {
    let texto = base(texto);
    let todo = lee(&texto)?;
    // Hasta dónde hay camino hecho.
    let hecho = (0..=camino.len()).rev().find(|n| todo.en(&camino[..*n]).is_some()).unwrap_or(0);
    let caja = todo.en(&camino[..hecho]).ok_or(Roto(1))?;
    let nuevo = if hecho == camino.len() {
        let escrito = valor.escrito(sangria_de(&texto, caja.de), &unidad(&texto), salto(&texto));
        format!("{}{escrito}{}", &texto[..caja.de], &texto[caja.a..])
    } else {
        // Algo que no es un objeto donde debería haber uno: no se sabe qué quería decir.
        if !matches!(caja.que, Que::Objeto(_)) {
            return Err(Roto(linea_de(&texto, caja.de)));
        }
        let entero = camino[hecho + 1..]
            .iter()
            .rev()
            .fold(valor.clone(), |dentro, clave| Nuevo::Objeto(vec![(clave.to_string(), dentro)]));
        let clave = Value::from(camino[hecho]);
        anade_a(&texto, caja, |sangria, unidad| format!("{clave}: {}", entero.escrito(sangria, unidad, salto(&texto))))
    };
    repasada(nuevo)
}

/// Añade una cosa a la lista de `camino`; si no hay lista, la hace.
pub fn anade(texto: &str, camino: &[&str], valor: &Nuevo) -> Result<String, Roto> {
    let entero = base(texto);
    let todo = lee(&entero)?;
    match todo.en(camino) {
        Some(caja) if matches!(caja.que, Que::Lista(_)) => {
            repasada(anade_a(&entero, caja, |sangria, unidad| valor.escrito(sangria, unidad, salto(&entero))))
        }
        Some(otra) => Err(Roto(linea_de(&entero, otra.de))),
        None => pon(&entero, camino, &Nuevo::Lista(vec![valor.clone()])),
    }
}

/// Quita la clave en la que acaba `camino`, todas las veces que esté. Si no está, lo deja igual.
pub fn quita(texto: &str, camino: &[&str]) -> Result<String, Roto> {
    let Some((clave, caja)) = camino.split_last() else { return Ok(texto.into()) };
    quita_las(texto, caja, |caja| caja.miembros().iter().position(|uno| uno.clave == *clave))
}

/// Quita de la lista de `camino` lo que cumpla eso.
pub fn quita_de_la_lista(texto: &str, camino: &[&str], cual: impl Fn(&Nodo) -> bool) -> Result<String, Roto> {
    quita_las(texto, camino, |caja| caja.lista().iter().position(&cual))
}

fn quita_las(texto: &str, camino: &[&str], cual: impl Fn(&Nodo) -> Option<usize>) -> Result<String, Roto> {
    let mut texto = texto.to_string();
    if texto.trim().is_empty() {
        return Ok(texto);
    }
    loop {
        let todo = lee(&texto)?;
        let Some((caja, cual)) = todo.en(camino).and_then(|caja| Some((caja, cual(caja)?))) else { return Ok(texto) };
        texto = repasada(quita_de(&texto, caja, cual))?;
    }
}

/// Lo que se va a escribir tiene que seguir entendiéndose. Es una red: si algún día falla, no se escribe.
fn repasada(texto: String) -> Result<String, Roto> {
    lee(&texto).map(|_| texto)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AJUSTES: &str = r#"{
  "model": "opus",
  "rara": 1.50e3,
  "permissions": {
    "allow": [
      "Bash(npm test)", // la de siempre
      "Read(src/**)",
      "WebSearch"
    ],
    "deny": ["Read(.env)", "Bash(rm *)"]
  },
  "hooks": {}
}
"#;

    fn textos(texto: &str, camino: &[&str]) -> Vec<String> {
        let todo = lee(texto).unwrap();
        todo.en(camino).unwrap().lista().iter().map(|uno| uno.texto().unwrap().to_string()).collect()
    }

    #[test]
    fn quitar_una_no_toca_lo_demas() {
        let sin = |regla: &str| {
            let sin = quita_de_la_lista(AJUSTES, &["permissions", "allow"], |una| una.texto() == Some(regla)).unwrap();
            quita_de_la_lista(&sin, &["permissions", "deny"], |una| una.texto() == Some(regla)).unwrap()
        };
        assert_eq!(sin("Read(src/**)"), AJUSTES.replace("      \"Read(src/**)\",\n", ""));
        assert_eq!(sin("Bash(npm test)"), AJUSTES.replace("      \"Bash(npm test)\", // la de siempre\n", ""));
        // La última se lleva la coma de la de antes.
        assert_eq!(sin("WebSearch"), AJUSTES.replace("\"Read(src/**)\",\n      \"WebSearch\"", "\"Read(src/**)\""));
        assert_eq!(sin("Read(.env)"), AJUSTES.replace("\"Read(.env)\", ", ""));
        assert_eq!(sin("Bash(rm *)"), AJUSTES.replace(", \"Bash(rm *)\"", ""));
        assert_eq!(sin("la que no está"), AJUSTES);
    }

    #[test]
    fn se_puede_quitar_todo_y_volver_a_poner() {
        let mut texto = AJUSTES.to_string();
        for _ in 0..3 {
            let primera = textos(&texto, &["permissions", "allow"])[0].clone();
            texto = quita_de_la_lista(&texto, &["permissions", "allow"], |una| una.texto() == Some(&primera)).unwrap();
        }
        assert!(textos(&texto, &["permissions", "allow"]).is_empty());
        let texto = anade(&texto, &["permissions", "allow"], &"Bash(git status)".into()).unwrap();
        assert_eq!(textos(&texto, &["permissions", "allow"]), ["Bash(git status)"]);
        assert!(texto.contains("\"rara\": 1.50e3"));
    }

    #[test]
    fn anadir_sigue_la_forma_de_lo_que_hay() {
        let texto = anade(AJUSTES, &["permissions", "allow"], &"Bash(ls *)".into()).unwrap();
        assert_eq!(texto, AJUSTES.replace("\"WebSearch\"", "\"WebSearch\",\n      \"Bash(ls *)\""));
        let texto = anade(AJUSTES, &["permissions", "deny"], &"Bash(ls *)".into()).unwrap();
        assert_eq!(texto, AJUSTES.replace("\"Bash(rm *)\"", "\"Bash(rm *)\", \"Bash(ls *)\""));
        let texto = anade(AJUSTES, &["permissions", "ask"], &"Edit".into()).unwrap();
        assert_eq!(textos(&texto, &["permissions", "ask"]), ["Edit"]);
        // El comentario de lo último se queda con lo último.
        let texto = anade("[\r\n\t1 // uno\r\n]", &[], &"dos".into()).unwrap();
        assert_eq!(texto, "[\r\n\t1, // uno\r\n\t\"dos\"\r\n]");
        // Y la coma del final, si la gastan, se respeta.
        let texto = anade("[\n  1,\n]", &[], &"dos".into()).unwrap();
        assert_eq!(texto, "[\n  1,\n  \"dos\",\n]");
    }

    #[test]
    fn se_ponen_cosas_enteras_haciendo_el_camino() {
        let panes = Nuevo::Objeto(vec![
            ("command".into(), "npx".into()),
            ("args".into(), Nuevo::Lista(vec!["-y".into(), "panes".into()])),
        ]);
        let texto = pon("", &["mcpServers", "panes"], &panes).unwrap();
        let espera = "{\n  \"mcpServers\": {\n    \"panes\": {\n      \"command\": \"npx\",\n      \"args\": [\"-y\", \"panes\"]\n    }\n  }\n}\n";
        assert_eq!(texto, espera);
        // Otra, en el mismo sitio, y quitando la primera queda como si se hubiera empezado por la segunda.
        let dos = pon(&texto, &["mcpServers", "otra"], &panes).unwrap();
        assert_eq!(quita(&dos, &["mcpServers", "panes"]).unwrap(), espera.replace("\"panes\": {", "\"otra\": {"));
        // Cambiar un valor no mueve nada más.
        let cambiado = pon(AJUSTES, &["model"], &"haiku".into()).unwrap();
        assert_eq!(cambiado, AJUSTES.replace("\"opus\"", "\"haiku\""));
    }

    #[test]
    fn los_comentarios_y_los_finales_de_linea_se_quedan() {
        let texto = "\u{feff}// lo mío\r\n{\r\n    \"a\": 1, /* uno */\r\n    // sobre b\r\n    \"b\": { \"c\": [1, 2, ] },\r\n}\r\n";
        assert_eq!(quita(texto, &["a"]).unwrap(), texto.replace("    \"a\": 1, /* uno */\r\n", ""));
        assert_eq!(quita("[1, /* dos */ 2]", &[]).unwrap(), "[1, /* dos */ 2]");
        assert_eq!(quita_de_la_lista("[1, /* dos */ 2]", &[], |una| una.es("1")).unwrap(), "[ /* dos */ 2]");
        let con = pon(texto, &["d"], &"x".into()).unwrap();
        assert_eq!(con, texto.replace("] },\r\n", "] },\r\n    \"d\": \"x\",\r\n"));
        assert_eq!(quita(&con, &["d"]).unwrap(), texto);
    }

    #[test]
    fn uno_roto_dice_la_linea_y_no_se_toca() {
        for (roto, linea) in [
            ("{\n  \"a\": 1\n  \"b\": 2\n}", 3),
            ("{\n  \"a\": \"sin cerrar\n}", 2),
            ("{\n  \"a\": [1, 2\n}", 3),
            ("{} sobra", 1),
            ("{\n a: 1 }", 2),
            ("{ /* sin fin", 1),
            ("{ \"a\": tru }", 1),
        ] {
            assert_eq!(lee(roto), Err(Roto(linea)), "{roto}");
            assert!(pon(roto, &["x"], &"y".into()).is_err());
            assert!(quita(roto, &["a"]).is_err());
        }
        assert!(lee(&"[".repeat(5_000)).is_err());
        // Donde tenía que haber un objeto hay otra cosa: no se pisa.
        assert!(pon("{\"permissions\": 3}", &["permissions", "allow"], &"x".into()).is_err());
        assert!(anade("{\"permissions\": {\"allow\": \"x\"}}", &["permissions", "allow"], &"x".into()).is_err());
    }

    #[test]
    fn lo_repetido_vale_lo_ultimo_y_se_quita_entero() {
        let texto = "{\"a\": 1, \"b\": 2, \"a\": 3}";
        assert!(lee(texto).unwrap().en(&["a"]).unwrap().es("3"));
        assert_eq!(quita(texto, &["a"]).unwrap(), "{\"b\": 2}");
    }

    #[test]
    fn las_letras_raras_se_leen_bien() {
        let todo = lee(r#"{"ñu": "a\"b\\ \u00e9 €", "n": -1.5e-3, "si": true, "nada": null}"#).unwrap();
        assert_eq!(todo.texto_en("ñu"), Some("a\"b\\ é €"));
        assert!(todo.en(&["si"]).unwrap().es("true"));
    }
}
