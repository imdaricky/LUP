// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los colores del lenguaje en unas diferencias, y qué cambia dentro de cada línea.
//!
//! El lenguaje no se puede leer desde la mitad de un archivo: una línea suelta puede estar dentro de un comentario que
//! empezó mucho antes. Por eso se lee desde el principio el archivo de ahora, y las líneas quitadas, con lo que se sabía
//! justo antes de ellas.

use std::ops::Range;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

use super::parche::Trozo;
use crate::archivo::tramos;
use crate::motor::herramienta::Signo;

/// Qué parte de una línea y con qué nombre se busca su color en el tema.
pub type Color = (Range<usize>, &'static str);

/// Los que ya trae la librería de las piezas para el código de los mensajes.
static LENGUAJES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// Lo que se le dedica a un archivo: sin colores también se lee.
const TOPE: usize = 600 * 1024;
const PACIENCIA: Duration = Duration::from_millis(2_500);
/// Una línea más larga es de un archivo hecho por un programa.
const LINEA_LARGA: usize = 2_000;

fn lenguaje(ruta: &str) -> Option<&'static SyntaxReference> {
    let nombre = ruta.rsplit('/').next().unwrap_or(ruta);
    let acaba = nombre.rsplit_once('.').map_or("", |(_, acaba)| acaba);
    let vale = |cual: &str| LENGUAJES.find_syntax_by_extension(cual).filter(|_| !cual.is_empty());
    vale(nombre).or_else(|| vale(acaba)).or_else(|| vale(&acaba.to_lowercase())).filter(|hay| hay.name != "Plain Text")
}

/// Por dónde va la lectura de un archivo.
#[derive(Clone)]
struct Lectura {
    estado: ParseState,
    pila: ScopeStack,
}

impl Lectura {
    /// Avanza una línea y dice sus colores. `None`: no se ha entendido, y lo que siga tampoco valdría.
    fn lee(&mut self, linea: &str) -> Option<Vec<Color>> {
        let mut colores: Vec<Color> = vec![];
        let mut va = 0;
        let con_salto = format!("{linea}\n");
        let cambios = self.estado.parse_line(&con_salto, &LENGUAJES).ok()?;
        for (byte, cambio) in cambios {
            pinta(&mut colores, va..byte.min(linea.len()), &self.pila);
            va = byte.min(linea.len());
            self.pila.apply(&cambio).ok()?;
        }
        pinta(&mut colores, va..linea.len(), &self.pila);
        Some(colores)
    }
}

fn pinta(colores: &mut Vec<Color>, cual: Range<usize>, pila: &ScopeStack) {
    let Some(nombre) = pila.as_slice().iter().rev().find_map(|uno| nombre(*uno)).filter(|_| !cual.is_empty()) else {
        return;
    };
    match colores.last_mut() {
        Some((antes, el_mismo)) if antes.end == cual.start && *el_mismo == nombre => antes.end = cual.end,
        _ => colores.push((cual, nombre)),
    }
}

/// Con qué nombre lo conoce el tema. Manda lo de más adentro que tenga uno.
fn nombre(ambito: Scope) -> Option<&'static str> {
    static CONOCIDOS: LazyLock<Vec<(Scope, &'static str)>> = LazyLock::new(|| {
        let de = |(ambito, nombre): (&str, &'static str)| Some((Scope::new(ambito).ok()?, nombre));
        CONOCIDOS_POR_SU_NOMBRE.into_iter().filter_map(de).collect()
    });
    CONOCIDOS.iter().find(|(conocido, _)| conocido.is_prefix_of(ambito)).map(|(_, nombre)| *nombre)
}

/// Del más concreto al más general: vale el primero que case.
const CONOCIDOS_POR_SU_NOMBRE: [(&str, &str); 22] = [
    ("comment", "comment"),
    ("constant.character.escape", "string.escape"),
    ("string.regexp", "string.regex"),
    ("string", "string"),
    ("constant.numeric", "number"),
    ("constant.language", "boolean"),
    ("constant", "constant"),
    ("support.constant", "constant"),
    ("keyword.operator", "operator"),
    ("keyword", "keyword"),
    ("storage.modifier", "keyword"),
    ("storage.type", "keyword"),
    ("entity.name.function", "function"),
    ("support.function", "function"),
    ("variable.function", "function"),
    ("entity.name.tag", "tag"),
    ("entity.other.attribute-name", "attribute"),
    ("entity.name.section", "title"),
    ("markup.heading", "title"),
    ("entity.name", "type"),
    ("support.type", "type"),
    ("variable.language", "variable.special"),
];

/// Los colores de cada línea de cada trozo. `ahora` es el archivo entero como está; vacío, si ya no está.
pub fn de_un_parche(ruta: &str, ahora: &[u8], trozos: &[Trozo]) -> Vec<Vec<Vec<Color>>> {
    let mut todos: Vec<Vec<Vec<Color>>> = trozos.iter().map(|trozo| vec![vec![]; trozo.lineas.len()]).collect();
    let Some(lenguaje) = lenguaje(ruta).filter(|_| ahora.len() <= TOPE) else { return todos };
    let empezo = Instant::now();
    let ahora = String::from_utf8_lossy(ahora);
    let mut lineas = ahora.lines();
    let mut van = 0;
    let mut nueva = Lectura { estado: ParseState::new(lenguaje), pila: ScopeStack::new() };
    for (trozo, colores) in trozos.iter().zip(&mut todos) {
        // Lo que hay entre trozo y trozo se lee también, aunque no se enseñe.
        for linea in lineas.by_ref().take(trozo.ahora.start.saturating_sub(van)) {
            if linea.len() > LINEA_LARGA || empezo.elapsed() > PACIENCIA || nueva.lee(linea).is_none() {
                return todos;
            }
        }
        let mut vieja = nueva.clone();
        for (linea, suyos) in trozo.lineas.iter().zip(colores) {
            let texto = linea.se_lee();
            if texto.len() > LINEA_LARGA || empezo.elapsed() > PACIENCIA {
                return todos;
            }
            let cual = if linea.signo == Signo::Quita { &mut vieja } else { &mut nueva };
            let Some(leidos) = cual.lee(&texto) else { return todos };
            *suyos = leidos;
            if linea.signo == Signo::Igual {
                vieja = nueva.clone();
            }
        }
        lineas.by_ref().take(trozo.ahora.len()).for_each(drop);
        van = trozo.ahora.end;
    }
    todos
}

/// Las palabras, los huecos y cada signo suelto.
fn palabras(linea: &str) -> Vec<&str> {
    let clase = |letra: char| match letra {
        letra if letra.is_alphanumeric() || letra == '_' => 0,
        letra if letra.is_whitespace() => 1,
        _ => 2,
    };
    let mut palabras = vec![];
    let mut desde = 0;
    let mut antes = None;
    for (byte, letra) in linea.char_indices() {
        let suya = clase(letra);
        if antes.is_some_and(|antes| antes != suya || suya == 2) {
            palabras.push(&linea[desde..byte]);
            desde = byte;
        }
        antes = Some(suya);
    }
    if desde < linea.len() {
        palabras.push(&linea[desde..]);
    }
    palabras
}

/// Lo que cambia de una línea a la que va en su lugar, en una y en otra. Si se parecen poco no se señala nada: pintar
/// casi toda la línea no dice qué ha cambiado.
fn entre(antes: &str, ahora: &str) -> Option<[Vec<Range<usize>>; 2]> {
    if antes.len().max(ahora.len()) > LINEA_LARGA {
        return None;
    }
    let (una, otra) = (palabras(antes), palabras(ahora));
    let tramos = tramos(&una, &otra);
    let pesa = |palabras: &[&str]| palabras.iter().map(|palabra| palabra.trim().len()).sum::<usize>();
    let cambian = |de: &[&str], cuales: &mut dyn Iterator<Item = Range<usize>>| cuales.map(|cual| pesa(&de[cual])).sum::<usize>();
    let quedan = pesa(&una) - cambian(&una, &mut tramos.iter().map(|(quita, _)| quita.clone()));
    if quedan * 5 < pesa(&una).max(pesa(&otra)) * 2 {
        return None;
    }
    let en_bytes = |de: &[&str], cuales: &mut dyn Iterator<Item = Range<usize>>| {
        let byte = |palabra: usize| de[..palabra].iter().map(|una| una.len()).sum::<usize>();
        let linea: String = de.concat();
        let mut sale: Vec<Range<usize>> = vec![];
        for cual in cuales.filter(|cual| !cual.is_empty()) {
            let cual = byte(cual.start)..byte(cual.end);
            match sale.last_mut() {
                // Con solo un hueco entre dos, se leen mejor como uno.
                Some(ultimo) if linea[ultimo.end..cual.start].trim().is_empty() => ultimo.end = cual.end,
                _ => sale.push(cual),
            }
        }
        sale
    };
    let viejos = en_bytes(&una, &mut tramos.iter().map(|(quita, _)| quita.clone()));
    let nuevos = en_bytes(&otra, &mut tramos.iter().map(|(_, pone)| pone.clone()));
    Some([viejos, nuevos])
}

/// Qué cambia dentro de cada línea de un trozo: la primera que se quita con la primera que se pone, y así.
pub fn por_dentro(trozo: &Trozo) -> Vec<Vec<Range<usize>>> {
    let mut todas = vec![vec![]; trozo.lineas.len()];
    let mut ix = 0;
    while ix < trozo.lineas.len() {
        let seguidas = |desde: usize, signo| trozo.lineas[desde..].iter().take_while(|linea| linea.signo == signo).count();
        let quita = seguidas(ix, Signo::Quita);
        let pone = seguidas(ix + quita, Signo::Pone);
        for cual in 0..quita.min(pone) {
            let (una, otra) = (ix + cual, ix + quita + cual);
            if let Some([viejos, nuevos]) = entre(&trozo.lineas[una].se_lee(), &trozo.lineas[otra].se_lee()) {
                (todas[una], todas[otra]) = (viejos, nuevos);
            }
        }
        ix += (quita + pone).max(1);
    }
    todas
}

#[cfg(test)]
mod pruebas {
    use super::{Color, de_un_parche, entre, por_dentro};
    use crate::cambios::parche::lee;

    fn dichos<'a>(linea: &'a str, colores: &[Color]) -> Vec<(&'a str, &'static str)> {
        colores.iter().map(|(cual, nombre)| (&linea[cual.clone()], *nombre)).collect()
    }

    #[test]
    fn una_linea_suelta_se_pinta_sabiendo_lo_que_hay_mas_arriba() {
        let ahora = "/* uno\ndos\ntres\ncuatro */\nlet a = 1;\n";
        let parche = "@@ -2,4 +2,4 @@\n dos\n-const b = 'x'; */ let c = 2;\n+tres\n cuatro */\n let a = 1;\n";
        let colores = &de_un_parche("a.js", ahora.as_bytes(), &lee(parche.as_bytes()))[0];
        assert_eq!(dichos("dos", &colores[0]), [("dos", "comment")]);
        let quitada = "const b = 'x'; */ let c = 2;";
        assert_eq!(dichos(quitada, &colores[1])[0], ("const b = 'x'; */", "comment"));
        assert!(dichos(quitada, &colores[1]).contains(&("2", "number")), "la quitada sale del comentario por su cuenta");
        assert_eq!(dichos("tres", &colores[2]), [("tres", "comment")]);
        assert!(dichos("let a = 1;", &colores[4]).contains(&("1", "number")));
    }

    #[test]
    fn un_archivo_que_ya_no_esta_tambien_tiene_colores_y_uno_sin_lenguaje_no() {
        let trozos = lee(b"@@ -1,2 +0,0 @@\n-# titulo\n-x = \"hola\"\n");
        let colores = &de_un_parche("carpeta/a.py", b"", &trozos)[0];
        assert_eq!(dichos("# titulo", &colores[0]), [("# titulo", "comment")]);
        assert!(dichos("x = \"hola\"", &colores[1]).contains(&("\"hola\"", "string")));
        assert_eq!(de_un_parche("cosas.xyz", b"", &trozos), [[vec![], vec![]]]);
        assert_eq!(de_un_parche("LICENCIA", b"", &trozos), [[vec![], vec![]]]);
    }

    #[test]
    fn dentro_de_una_linea_se_senala_solo_lo_que_cambia() {
        let [antes, ahora] = entre("  total = suma(precio, 3)", "  total = suma(precio_final, 3)").unwrap();
        assert_eq!((antes, ahora), (vec![15..21], vec![15..27]));
        let [antes, ahora] = entre("si el año acaba", "si el año nuevo acaba").unwrap();
        assert_eq!((antes.len(), &"si el año nuevo acaba"[ahora[0].clone()]), (0, "nuevo "));
        assert!(entre("return 0;", "const todo = lee(ruta);").is_none(), "no se parecen");
        // Dos palabras seguidas con un hueco igual en medio son un solo cambio.
        let [antes, _] = entre("a b c d e f g h i", "a X Y d e f g h i").unwrap();
        assert_eq!(antes, [2..5]);
    }

    #[test]
    fn cada_linea_quitada_va_con_la_que_ocupa_su_sitio() {
        let trozos = lee("@@ -1,4 +1,4 @@\n uno\n-let año = 1;\n-let mes = 2;\n+let año = 5;\n+let mes = 2 + 1;\n fin\n".as_bytes());
        let dentro = por_dentro(&trozos[0]);
        assert_eq!(dentro, [vec![], vec![11..12], vec![], vec![11..12], vec![11..15], vec![]]);
    }
}
