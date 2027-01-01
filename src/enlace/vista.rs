// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que hay en un chat, dicho para el móvil: en frases, con lo largo recortado y sin claves.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::Arc;

use super::habla::{Chat, Como, Cosa, Detalle, Linea, Parte, Pieza};
use super::secretos::{tapa, toca_un_env};
use super::habla::Cabecera;
use crate::charla::{self, Hecho, Paso};
use crate::idioma::{al_ensenar, di, t};
use crate::motor::herramienta::{self, Signo, a_la_vista, describe, recorta};

/// Las piezas del final que van de entrada, y las que se añaden al pedir más.
pub const UN_RATO: usize = 60;
/// Lo que se enseña de un resultado larguísimo.
const LETRAS_DE_UN_DETALLE: usize = 16_000;
const LINEAS_DE_UN_DETALLE: usize = 600;

const DE_UN_ENV: &str = "Toca un archivo de claves (.env): lo que hay dentro solo se ve en el ordenador.";

fn pieza(de: &charla::Pieza) -> Pieza {
    match de {
        charla::Pieza::Persona { texto, imagenes, cuando, .. } => {
            Pieza::Persona { texto: tapa(texto), imagenes: *imagenes, cuando: *cuando }
        }
        charla::Pieza::Respuesta { texto, acabada, .. } => Pieza::Respuesta { texto: tapa(texto), acabada: *acabada },
        charla::Pieza::Pensado { texto, acabado } => Pieza::Pensado { texto: tapa(texto), acabado: *acabado },
        charla::Pieza::Paso(paso) => Pieza::Paso { frase: frase(paso), como: como(paso), dentro: tiene_algo_dentro(paso) },
        charla::Pieza::Lista(cosas) => Pieza::Lista {
            cosas: cosas.iter().map(|(texto, hecho)| Cosa { texto: tapa(texto), hecho: dicho(*hecho) }).collect(),
        },
        charla::Pieza::Aviso(texto) => Pieza::Aviso { texto: tapa(&al_ensenar(texto)) },
        charla::Pieza::Error(texto) => Pieza::Error { texto: tapa(&al_ensenar(texto)) },
        charla::Pieza::DeNuevo => Pieza::DeNuevo,
        charla::Pieza::Resumido(_) => Pieza::Resumido,
        charla::Pieza::Limpio(_) => Pieza::Aviso { texto: t!("Contexto limpio: sigue con una nota de lo de arriba.").into() },
    }
}

fn dicho(hecho: Hecho) -> &'static str {
    match hecho {
        Hecho::Pendiente => "pendiente",
        Hecho::EnMarcha => "en_marcha",
        Hecho::Hecho => "hecho",
    }
}

fn frase(paso: &Paso) -> String {
    recorta(&tapa(&a_la_vista(&describe(&paso.nombre, &paso.entrada).frase())), 160)
}

fn como(paso: &Paso) -> Como {
    match &paso.resultado {
        None => Como::EnMarcha,
        Some(fin) if fin.es_un_no() => Como::No,
        Some(fin) if fin.error => Como::Mal,
        Some(_) => Como::Bien,
    }
}

fn tiene_algo_dentro(paso: &Paso) -> bool {
    !paso.entrada.is_null() || paso.resultado.as_ref().is_some_and(|fin| !fin.texto.trim().is_empty())
}

/// Con esto basta para saber si una pieza ha cambiado, sin volver a prepararla entera: los textos largos solo crecen.
fn huella(de: &charla::Pieza) -> u64 {
    let mut sale = DefaultHasher::new();
    std::mem::discriminant(de).hash(&mut sale);
    let mut un_texto = |texto: &str| {
        texto.len().hash(&mut sale);
        let bytes = texto.as_bytes();
        bytes[..bytes.len().min(64)].hash(&mut sale);
        bytes[bytes.len().saturating_sub(64)..].hash(&mut sale);
    };
    match de {
        charla::Pieza::Persona { texto, imagenes, .. } => {
            un_texto(texto);
            imagenes.hash(&mut sale);
        }
        charla::Pieza::Respuesta { texto, acabada: ya, .. } | charla::Pieza::Pensado { texto, acabado: ya } => {
            un_texto(texto);
            ya.hash(&mut sale);
        }
        charla::Pieza::Paso(paso) => {
            un_texto(&paso.id);
            un_texto(&frase(paso));
            (como(paso) as u8, tiene_algo_dentro(paso)).hash(&mut sale);
        }
        charla::Pieza::Lista(cosas) => cosas.iter().for_each(|(texto, hecho)| (texto, dicho(*hecho)).hash(&mut sale)),
        charla::Pieza::Aviso(texto) | charla::Pieza::Error(texto) => un_texto(texto),
        charla::Pieza::DeNuevo | charla::Pieza::Resumido(_) | charla::Pieza::Limpio(_) => {}
    }
    sale.finish()
}

/// Un chat preparado para el móvil, que se va poniendo al día sin volver a empezar.
#[derive(Default)]
pub struct Preparado {
    desde: Option<usize>,
    piezas: Vec<(u64, Arc<Pieza>)>,
}

impl Preparado {
    /// `quieren` es desde qué pieza lo pide el que más quiere ver.
    pub fn al_dia(&mut self, cabecera: Cabecera, piezas: &[charla::Pieza], quieren: Option<usize>) -> Chat {
        let del_final = piezas.len().saturating_sub(UN_RATO);
        if self.piezas.is_empty() {
            // Uno que estaba dormido llega vacío, y lo hablado un poco después: ese principio no lo ha pedido nadie.
            self.desde = None;
        }
        let desde = [self.desde, quieren].into_iter().flatten().min().unwrap_or(del_final).min(del_final);
        if let Some(antes) = self.desde.filter(|antes| *antes != desde) {
            // Se conservan las que ya estaban, cada una en su sitio.
            let faltan = antes.saturating_sub(desde);
            let hechas = std::mem::take(&mut self.piezas);
            self.piezas = piezas[desde..(desde + faltan).min(piezas.len())].iter().map(|una| (huella(una), Arc::new(pieza(una)))).collect();
            self.piezas.extend(hechas);
        }
        self.desde = Some(desde);
        let hay = &piezas[desde..];
        self.piezas.truncate(hay.len());
        for (i, una) in hay.iter().enumerate() {
            let suya = huella(una);
            match self.piezas.get_mut(i) {
                Some((antes, _)) if *antes == suya => {}
                Some(sitio) => *sitio = (suya, Arc::new(pieza(una))),
                None => self.piezas.push((suya, Arc::new(pieza(una)))),
            }
        }
        Chat { cabecera: Arc::new(cabecera), desde, piezas: self.piezas.iter().map(|(_, pieza)| pieza.clone()).collect() }
    }
}

pub fn signo(de: Signo) -> char {
    match de {
        Signo::Igual => ' ',
        Signo::Quita => '-',
        Signo::Pone => '+',
        Signo::Salto => '·',
    }
}

/// Lo que hay dentro de un paso, para quien lo toca.
pub fn detalle(hilo: u64, numero: usize, de: Option<&charla::Pieza>) -> Detalle {
    let mut partes = vec![];
    let mut pon = |titulo: &str, texto: String, lineas: Vec<Linea>| {
        if !texto.trim().is_empty() || !lineas.is_empty() {
            partes.push(Parte { titulo: titulo.into(), lineas, texto });
        }
    };
    if let Some(charla::Pieza::Paso(paso)) = de {
        if toca_un_env(&paso.entrada) {
            pon("", di(DE_UN_ENV).into(), vec![]);
            return Detalle { hilo: hilo.to_string(), pieza: numero, partes };
        }
        let cambios = herramienta::cambios(&paso.nombre, &paso.entrada);
        match herramienta::orden_entera(&paso.nombre, &paso.entrada) {
            Some(orden) => pon(t!("Orden"), corta(&orden), vec![]),
            None if cambios.is_empty() => pon(t!("Qué pide"), corta(&herramienta::entera(&paso.entrada, &[])), vec![]),
            None => {}
        }
        for cambio in cambios {
            let mut lineas: Vec<Linea> = cambio.lineas.iter().take(LINEAS_DE_UN_DETALLE).map(|(s, texto)| linea(*s, texto)).collect();
            if cambio.lineas.len() > LINEAS_DE_UN_DETALLE {
                lineas.push(linea(Signo::Salto, t!("Sigue en el ordenador")));
            }
            pon(&a_la_vista(&cambio.ruta), String::new(), lineas);
        }
        if let Some(fin) = &paso.resultado {
            pon(if fin.error { t!("Ha fallado") } else { t!("Resultado") }, corta(&fin.texto), vec![]);
        }
    }
    Detalle { hilo: hilo.to_string(), pieza: numero, partes }
}

pub fn linea(de: Signo, texto: &str) -> Linea {
    Linea { signo: signo(de), texto: recorta(&tapa(&a_la_vista(texto)), 500) }
}

fn corta(texto: &str) -> String {
    recorta(&tapa(&a_la_vista(texto)), LETRAS_DE_UN_DETALLE)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::charla::Fin;
    use serde_json::{Value, json};

    fn paso(nombre: &str, entrada: Value, resultado: Option<&str>) -> charla::Pieza {
        let resultado = resultado.map(|texto| Fin { texto: texto.into(), error: false });
        charla::Pieza::Paso(Paso { id: "1".into(), nombre: nombre.into(), entrada, resultado, ayudante: vec![] })
    }

    fn avisos(cuantos: usize) -> Vec<charla::Pieza> {
        (0..cuantos).map(|i| charla::Pieza::Aviso(format!("aviso {i}"))).collect()
    }

    #[test]
    fn un_env_no_se_ve_ni_por_dentro_ni_de_resultado() {
        let lee = paso("Read", json!({"file_path": "C:/pan/.env"}), Some("CLAVE=horno"));
        let sale = serde_json::to_string(&detalle(7, 0, Some(&lee))).unwrap();
        assert!(!sale.contains("horno") && sale.contains("solo se ve en el ordenador"), "{sale}");
        let otra = paso("Bash", json!({"command": "npm test"}), Some("API_TOKEN=abcdef123456\n12 bien"));
        let sale = serde_json::to_string(&detalle(7, 0, Some(&otra))).unwrap();
        assert!(!sale.contains("abcdef123456") && sale.contains("12 bien") && sale.contains("npm test"), "{sale}");
    }

    #[test]
    fn donde_se_ha_resumido_se_dice_sin_mandar_el_resumen() {
        let sale = serde_json::to_string(&pieza(&charla::Pieza::Resumido("La carta de la panadería".into()))).unwrap();
        assert_eq!(sale, r#"{"es":"resumido"}"#);
    }

    #[test]
    fn lo_que_se_disfraza_se_ve() {
        let orden = paso("Bash", json!({"command": "echo hola\u{202e}"}), None);
        assert!(serde_json::to_string(&detalle(7, 0, Some(&orden))).unwrap().contains("U+202E"));
    }

    #[test]
    fn solo_se_vuelve_a_preparar_lo_que_cambia() {
        let mut piezas = avisos(100);
        let mut preparado = Preparado::default();
        let antes = preparado.al_dia(Cabecera::default(), &piezas, None);
        assert_eq!((antes.desde, antes.piezas.len()), (40, UN_RATO));
        piezas.push(charla::Pieza::Respuesta { texto: "Ya".into(), acabada: false, cuando: None });
        let ahora = preparado.al_dia(Cabecera::default(), &piezas, None);
        // No se corre: lo que ya se está leyendo no cambia de sitio.
        assert_eq!((ahora.desde, ahora.piezas.len()), (40, UN_RATO + 1));
        assert!(antes.piezas.iter().zip(&ahora.piezas).all(|(a, b)| Arc::ptr_eq(a, b)));
    }

    #[test]
    fn se_puede_pedir_lo_de_mas_arriba() {
        let piezas = avisos(100);
        let mut preparado = Preparado::default();
        let antes = preparado.al_dia(Cabecera::default(), &piezas, None);
        let mas = preparado.al_dia(Cabecera::default(), &piezas, Some(10));
        assert_eq!((mas.desde, mas.piezas.len()), (10, 90));
        assert_eq!(*mas.piezas[0], Pieza::Aviso { texto: "aviso 10".into() });
        assert!(antes.piezas.iter().zip(&mas.piezas[30..]).all(|(a, b)| Arc::ptr_eq(a, b)));
        // Pedir una que no hay no rompe nada.
        assert_eq!(preparado.al_dia(Cabecera::default(), &piezas, Some(5_000)).desde, 10);
    }

    #[test]
    fn uno_dormido_llega_vacio_y_luego_solo_trae_el_final() {
        let mut preparado = Preparado::default();
        assert_eq!(preparado.al_dia(Cabecera::default(), &[], None).desde, 0);
        assert_eq!(preparado.al_dia(Cabecera::default(), &avisos(100), None).desde, 40);
    }

    #[test]
    fn si_se_vacia_o_llega_lo_de_antes_se_pone_al_dia() {
        let mut preparado = Preparado::default();
        preparado.al_dia(Cabecera::default(), &avisos(100), None);
        let vacio = preparado.al_dia(Cabecera::default(), &[], None);
        assert_eq!((vacio.desde, vacio.piezas.len()), (0, 0));
        let mut piezas = vec![charla::Pieza::DeNuevo];
        piezas.extend(avisos(3));
        let ahora = preparado.al_dia(Cabecera::default(), &piezas, None);
        assert_eq!((ahora.piezas.len(), ahora.piezas[0].as_ref()), (4, &Pieza::DeNuevo));
    }
}
