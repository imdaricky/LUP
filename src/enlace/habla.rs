// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se dicen el móvil y Lup, ya sin cifrar. El móvil no manda nunca el estado de nada: dice qué mira y qué quiere, y
//! Lup le cuenta cómo está todo.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use crate::idioma::t;

/// Un mensaje largo de verdad cabe de sobra; más, es otra cosa.
const LETRAS: usize = 20_000;
const LETRAS_DE_UN_PORQUE: usize = 2_000;
const LETRAS_DE_UN_NOMBRE: usize = 40;
const LETRAS_DE_UN_ID: usize = 80;
const PREGUNTAS: usize = 20;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "que", rename_all = "snake_case")]
pub enum Dice {
    /// Lo primero, siempre. Con cómo se llama ese móvil.
    Hola { nombre: String },
    Latido,
    /// El hilo que tiene delante, y desde qué pieza lo quiere. Sin hilo, vuelve a la lista.
    Mira { hilo: Option<String>, desde: Option<usize> },
    /// Lo que hay dentro de un paso.
    Detalle { hilo: String, pieza: usize },
    /// Con una seña que no se repite: si no le llega el acuse, la manda otra vez, y solo se hace una.
    Orden { sena: String, orden: Orden },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "hace", rename_all = "snake_case")]
pub enum Orden {
    /// Con `ya`, deja lo que esté haciendo.
    Escribe { hilo: String, texto: String, ya: bool },
    Para { hilo: String },
    /// Una vez. «Siempre» no se puede desde el móvil.
    Permite { hilo: String, permiso: String },
    Niega { hilo: String, permiso: String, porque: String },
    Responde { hilo: String, permiso: String, respuestas: Vec<Elegido> },
    Empieza { carpeta: String, ia: String, texto: String },
}

/// Lo contestado a una pregunta: las opciones por su número o, si no hay ninguna, lo escrito.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Elegido {
    pub opciones: Vec<usize>,
    pub escrito: String,
}

fn cabe(texto: &str, tope: usize) -> bool {
    texto.len() <= tope * 4 && texto.chars().count() <= tope
}

fn es_un_id(texto: &str) -> bool {
    !texto.is_empty() && texto.len() <= LETRAS_DE_UN_ID && !texto.chars().any(char::is_control)
}

impl Dice {
    /// Nada, si no se entiende o si algo no mide lo que tiene que medir.
    pub fn lee(datos: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(datos).ok().filter(Self::vale)
    }

    fn vale(&self) -> bool {
        match self {
            Dice::Hola { .. } | Dice::Latido => true,
            Dice::Mira { hilo, .. } => hilo.as_deref().is_none_or(es_un_id),
            Dice::Detalle { hilo, .. } => es_un_id(hilo),
            Dice::Orden { sena, orden } => es_un_id(sena) && orden.vale(),
        }
    }
}

impl Orden {
    fn vale(&self) -> bool {
        match self {
            Orden::Escribe { hilo, texto, .. } => es_un_id(hilo) && cabe(texto, LETRAS) && !texto.trim().is_empty(),
            Orden::Para { hilo } => es_un_id(hilo),
            Orden::Permite { hilo, permiso } => es_un_id(hilo) && !permiso.is_empty() && cabe(permiso, 400),
            Orden::Niega { hilo, permiso, porque } => es_un_id(hilo) && cabe(permiso, 400) && cabe(porque, LETRAS_DE_UN_PORQUE),
            Orden::Responde { hilo, permiso, respuestas } => {
                let bien = |una: &Elegido| una.opciones.len() <= 50 && cabe(&una.escrito, LETRAS_DE_UN_PORQUE);
                es_un_id(hilo) && cabe(permiso, 400) && respuestas.len() <= PREGUNTAS && respuestas.iter().all(bien)
            }
            Orden::Empieza { carpeta, ia, texto } => {
                es_un_id(carpeta) && es_un_id(ia) && cabe(texto, LETRAS) && !texto.trim().is_empty()
            }
        }
    }
}

/// El nombre que dice un móvil sale en la pantalla del ordenador: en una línea, corto y sin letras invisibles.
pub fn nombre_limpio(dicho: &str) -> String {
    let limpio: String = dicho.chars().filter(|c| c.is_alphanumeric() || " .,-_'’()+".contains(*c)).collect();
    let junto = limpio.split_whitespace().collect::<Vec<_>>().join(" ");
    let corto: String = junto.chars().take(LETRAS_DE_UN_NOMBRE).collect();
    if corto.trim().is_empty() { t!("Móvil").into() } else { corto.trim().into() }
}

/// Lo que dice Lup.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "que", rename_all = "snake_case")]
pub enum Cuenta {
    Hola {
        /// Cambia cada vez que se enciende: lo que quedara a medias de antes, a lo mejor llegó.
        arranque: String,
        ordenador: String,
        /// La primera vez: quién es desde ahora, y su clave.
        #[serde(skip_serializing_if = "Option::is_none")]
        quien: Option<Quien>,
    },
    Latido,
    Lista(Arc<Lista>),
    Chat(Cambios),
    /// Ese hilo ya no está.
    NoEsta { hilo: String },
    Detalle(Detalle),
    Acuse(Acuse),
    /// Lup corta, y por qué.
    Adios { porque: Porque },
}

#[derive(Debug, Clone, Serialize)]
pub struct Quien {
    pub movil: String,
    pub clave: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Porque {
    Apagado,
    Quitado,
    /// Ha entrado el mismo móvil por otro lado demasiadas veces.
    Repetido,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Acuse {
    pub sena: String,
    pub bien: bool,
    /// Por qué no.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dicho: String,
    /// El hilo nuevo, si lo que se pedía era empezar uno.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hilo: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Lista {
    pub hilos: Vec<Hilo>,
    pub carpetas: Vec<Carpeta>,
    pub ias: Vec<Conectada>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hilo {
    pub id: String,
    pub titulo: String,
    pub ia: String,
    pub carpeta: String,
    pub estado: &'static str,
    /// Lo que pasa, en dos palabras.
    pub dicho: String,
    pub cuando: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Carpeta {
    pub id: String,
    pub nombre: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Conectada {
    pub id: String,
    pub nombre: String,
}

/// Un chat tal y como está. Cada pieza va aparte para no volver a mandar las que no cambian.
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub cabecera: Arc<Cabecera>,
    /// Qué número tiene la primera de las que van.
    pub desde: usize,
    pub piezas: Vec<Arc<Pieza>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Cabecera {
    pub titulo: String,
    pub ia: String,
    pub carpeta: String,
    pub estado: &'static str,
    pub dicho: String,
    pub trabaja: bool,
    pub cargando: bool,
    /// Está en «No pregunta nada»: lo que se le pida, lo hace sin consultar.
    pub no_pregunta: bool,
    /// Se paga por uso, con una clave, y no con el plan.
    pub por_uso: bool,
    /// Lo que se le ha escrito y aún no ha leído.
    pub cola: Vec<String>,
    /// Por qué no se le puede escribir ahora.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_se_puede: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permiso: Option<Permiso>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "es", rename_all = "snake_case")]
pub enum Pieza {
    Persona {
        texto: String,
        imagenes: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        cuando: Option<u64>,
    },
    Respuesta { texto: String, acabada: bool },
    Pensado { texto: String, acabado: bool },
    Paso { frase: String, como: Como, dentro: bool },
    Lista { cosas: Vec<Cosa> },
    Aviso { texto: String },
    Error { texto: String },
    DeNuevo,
    Resumido,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Como {
    EnMarcha,
    Bien,
    Mal,
    /// No se le ha dejado.
    No,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cosa {
    pub texto: String,
    pub hecho: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Permiso {
    pub id: String,
    pub titulo: String,
    /// Aún se está mirando qué cambia: no se puede decir que sí a ciegas.
    pub mirando: bool,
    /// Lo que dice la IA de para qué lo quiere.
    pub explica: Vec<String>,
    pub avisos: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archivo: Option<String>,
    pub lineas: Vec<Linea>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub texto: String,
    /// No cabe todo: hay que mirarlo en el ordenador.
    pub cortado: bool,
    /// Su plan, con formato.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub preguntas: Vec<Pregunta>,
    /// Por qué desde el móvil no se puede decir que sí.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solo_en_el_ordenador: Option<&'static str>,
    pub si: String,
    pub no: String,
    /// Le llega por qué se le dice que no.
    pub oye_el_porque: bool,
    /// Los que esperan detrás.
    pub quedan: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Linea {
    /// «+», «-», « » o «@», que es el nombre de un archivo.
    pub signo: char,
    pub texto: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pregunta {
    pub texto: String,
    pub varias: bool,
    pub opciones: Vec<Opcion>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Opcion {
    pub nombre: String,
    pub detalle: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Detalle {
    pub hilo: String,
    pub pieza: usize,
    pub partes: Vec<Parte>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Parte {
    pub titulo: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lineas: Vec<Linea>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub texto: String,
}

// ---------------------------------------------------------------------------------------------
// Lo que cambia

/// Lo que hay que decirle a un móvil para que su chat se quede como el de aquí.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cambios {
    pub hilo: String,
    /// Lo que tuviera de este chat ya no vale: van todas.
    pub entero: bool,
    pub desde: usize,
    pub cuantas: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cabecera: Option<Arc<Cabecera>>,
    pub piezas: Vec<Cambio>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cambio {
    pub n: usize,
    /// Solo lo que se le ha añadido al final de su texto: una respuesta larga no se manda entera a cada palabra.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sigue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pieza: Option<Arc<Pieza>>,
}

impl Cambios {
    /// De lo que ya tiene (nada, si no tiene nada) a lo que hay. Nada, si está al día.
    pub fn entre(hilo: &str, tiene: Option<&Chat>, hay: &Chat) -> Option<Self> {
        let tiene = tiene.filter(|tiene| tiene.desde == hay.desde && tiene.piezas.len() <= hay.piezas.len());
        let antes = |i: usize| tiene.and_then(|tiene| tiene.piezas.get(i));
        let piezas = hay.piezas.iter().enumerate().filter_map(|(i, pieza)| {
            let n = hay.desde + i;
            match antes(i) {
                Some(antes) if Arc::ptr_eq(antes, pieza) || antes == pieza => None,
                Some(antes) => Some(match lo_que_sigue(antes, pieza) {
                    Some(sigue) => Cambio { n, sigue: Some(sigue), pieza: None },
                    None => Cambio { n, sigue: None, pieza: Some(pieza.clone()) },
                }),
                None => Some(Cambio { n, sigue: None, pieza: Some(pieza.clone()) }),
            }
        });
        let cambios = Self {
            hilo: hilo.into(),
            entero: tiene.is_none(),
            desde: hay.desde,
            cuantas: hay.piezas.len(),
            cabecera: Some(hay.cabecera.clone()).filter(|cabecera| tiene.is_none_or(|tiene| tiene.cabecera != *cabecera)),
            piezas: piezas.collect(),
        };
        (cambios.entero || cambios.cabecera.is_some() || !cambios.piezas.is_empty()).then_some(cambios)
    }
}

fn lo_que_sigue(antes: &Pieza, ahora: &Pieza) -> Option<String> {
    match (antes, ahora) {
        (Pieza::Respuesta { texto: antes, acabada: false }, Pieza::Respuesta { texto, acabada: false })
        | (Pieza::Pensado { texto: antes, acabado: false }, Pieza::Pensado { texto, acabado: false }) => {
            texto.strip_prefix(antes.as_str()).map(Into::into)
        }
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lee(texto: &str) -> Option<Dice> {
        Dice::lee(texto.as_bytes())
    }

    #[test]
    fn se_entiende_lo_que_manda_la_pagina() {
        assert_eq!(lee(r#"{"que":"latido"}"#), Some(Dice::Latido));
        assert_eq!(lee(r#"{"que":"mira","hilo":null}"#), Some(Dice::Mira { hilo: None, desde: None }));
        assert_eq!(
            lee(r#"{"que":"orden","sena":"a1","orden":{"hace":"escribe","hilo":"7","texto":"hola","ya":false}}"#),
            Some(Dice::Orden { sena: "a1".into(), orden: Orden::Escribe { hilo: "7".into(), texto: "hola".into(), ya: false } })
        );
    }

    #[test]
    fn lo_que_no_existe_no_se_puede_pedir() {
        for raro in [
            "",
            "null",
            r#"{"que":"todo"}"#,
            r#"{"que":"orden","sena":"a","orden":{"hace":"modo","hilo":"7","modo":"bypassPermissions"}}"#,
            r#"{"que":"orden","sena":"a","orden":{"hace":"permite_siempre","hilo":"7","permiso":"p"}}"#,
            r#"{"que":"orden","sena":"","orden":{"hace":"para","hilo":"7"}}"#,
            r#"{"que":"mira","hilo":7}"#,
        ] {
            assert_eq!(lee(raro), None, "{raro}");
        }
    }

    #[test]
    fn lo_que_no_cabe_no_pasa() {
        let escribe = |texto: &str| {
            let orden = serde_json::json!({"hace": "escribe", "hilo": "7", "texto": texto, "ya": false});
            lee(&serde_json::json!({"que": "orden", "sena": "a", "orden": orden}).to_string()).is_some()
        };
        assert!(escribe(&"ñ".repeat(LETRAS)));
        assert!(!escribe(&"ñ".repeat(LETRAS + 1)));
        assert!(!escribe("  \n "));
        let muchas = vec![serde_json::json!({"opciones": [], "escrito": ""}); PREGUNTAS + 1];
        let orden = serde_json::json!({"hace": "responde", "hilo": "7", "permiso": "p", "respuestas": muchas});
        assert!(lee(&serde_json::json!({"que": "orden", "sena": "a", "orden": orden}).to_string()).is_none());
    }

    #[test]
    fn el_nombre_de_un_movil_no_puede_disfrazarse() {
        assert_eq!(nombre_limpio("iPhone de R."), "iPhone de R.");
        assert_eq!(nombre_limpio("iPhone\n\u{202e}  <b>malo</b>"), "iPhone bmalob");
        assert_eq!(nombre_limpio(" \u{200b} "), "Móvil");
        assert_eq!(nombre_limpio(&"a".repeat(500)).len(), LETRAS_DE_UN_NOMBRE);
    }

    fn chat(desde: usize, piezas: &[Arc<Pieza>]) -> Chat {
        Chat { cabecera: Arc::default(), desde, piezas: piezas.to_vec() }
    }

    fn dice(texto: &str, acabada: bool) -> Arc<Pieza> {
        Arc::new(Pieza::Respuesta { texto: texto.into(), acabada })
    }

    #[test]
    fn solo_viaja_lo_que_cambia() {
        let (una, dos) = (dice("uno", true), dice("dos", false));
        let antes = chat(3, &[una.clone(), dos.clone()]);
        assert_eq!(Cambios::entre("7", Some(&antes), &antes), None);

        let entero = Cambios::entre("7", None, &antes).unwrap();
        assert!(entero.entero && entero.cabecera.is_some());
        assert_eq!(entero.piezas.iter().map(|p| p.n).collect::<Vec<_>>(), [3, 4]);

        // Crece la última y llega otra.
        let ahora = chat(3, &[una, dice("dos y medio", false), dice("tres", false)]);
        let cambios = Cambios::entre("7", Some(&antes), &ahora).unwrap();
        assert!(!cambios.entero && cambios.cabecera.is_none());
        assert_eq!((cambios.piezas[0].n, cambios.piezas[0].sigue.as_deref()), (4, Some(" y medio")));
        assert_eq!((cambios.piezas[1].n, cambios.piezas[1].sigue.as_deref()), (5, None));
    }

    #[test]
    fn si_lo_de_antes_ya_no_vale_va_entero() {
        let antes = chat(3, &[dice("uno", true), dice("dos", true)]);
        assert!(Cambios::entre("7", Some(&antes), &chat(0, &antes.piezas)).unwrap().entero, "empieza en otra");
        assert!(Cambios::entre("7", Some(&antes), &chat(3, &antes.piezas[..1])).unwrap().entero, "hay menos");
        let otra = Cambios::entre("7", Some(&antes), &chat(3, &[dice("otra", true), antes.piezas[1].clone()])).unwrap();
        assert_eq!((otra.piezas.len(), otra.piezas[0].sigue.is_none()), (1, true));
    }
}
