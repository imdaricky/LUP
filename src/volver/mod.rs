// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Volver a un punto anterior de un chat, sin la pantalla: por dónde se corta lo hablado, qué archivos vuelven a estar
//! como estaban y cómo se deshace.
//!
//! Nada de esto borra lo hablado: la IA sigue en una conversación aparte y la de antes se queda entera en su archivo.
//! Y de cada archivo que vaya a cambiar se guarda antes una copia.

pub mod antes;
pub mod copia;
pub mod programa;
pub mod punto;
pub mod vuelve;

use std::path::PathBuf;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::charla::Pieza;
use crate::guardado::HiloGuardado;
use crate::largos::Limpieza;
use crate::lleno::Lleno;
use crate::motor::Retoma;

/// Por dónde se corta una conversación al volver atrás o al seguir aparte. Hasta que no se manda algo no hay otra
/// nueva: solo se recuerda por dónde.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Corte {
    /// Lo último que va a recordar la IA. Sin nada, empieza de cero.
    pub hasta: Option<String>,
    /// El primer mensaje que ya no se enseña. Sin ninguno, se enseñan todos.
    pub antes_de: Option<String>,
    /// Si antes de ahí había resumido, dónde fue la última vez: lo de más atrás no se lo lleva la conversación nueva.
    pub resumio: Option<String>,
}

/// Una conversación de la que viene esta, que se guarda para poder seguir leyéndola.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tramo {
    pub sesion: String,
    /// El primer mensaje que ya no se enseña. Sin ninguno, se enseña entera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hasta: Option<String>,
    /// La siguiente no empezó de cero: sigue desde un resumen de esta, y lo lleva al principio.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sigue: bool,
    /// La siguiente empezó con una nota de esta.
    #[serde(default, deserialize_with = "crate::guardado::si_se_conoce", skip_serializing_if = "Option::is_none")]
    pub limpio: Option<Limpieza>,
}

impl Tramo {
    pub fn entero(sesion: &str) -> Self {
        Self { sesion: sesion.into(), hasta: None, sigue: false, limpio: None }
    }
}

/// Un Lup de antes solo recordaba una, y guardaba su nombre a secas.
pub fn los_de_antes<'de, D: Deserializer<'de>>(lee: D) -> Result<Vec<Tramo>, D::Error> {
    Ok(match Value::deserialize(lee)? {
        Value::String(sesion) => vec![Tramo::entero(&sesion)],
        otro => serde_json::from_value(otro).unwrap_or_default(),
    })
}

/// Cómo estaba el chat antes de volver atrás, para poder deshacerlo mientras no se mande nada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vuelta {
    /// El mensaje al que se ha vuelto.
    pub mensaje: String,
    /// Se ha recortado lo hablado. Si no, solo han vuelto los archivos.
    pub hablado: bool,
    /// Cuántos archivos han vuelto, y dónde está la copia de cómo estaban.
    pub archivos: usize,
    pub copia: Option<PathBuf>,
    pub sesion: Option<String>,
    pub corte: Option<Corte>,
    pub antes: Vec<Tramo>,
    pub mudado: Option<String>,
    /// Lo que se puso en el cuadro de escribir, y lo que había. Si no se ha tocado, al deshacer también vuelve.
    #[serde(default)]
    pub cuadro: Option<(String, String)>,
    #[serde(default, deserialize_with = "crate::guardado::si_se_conoce")]
    pub lleno: Option<Lleno>,
}

impl HiloGuardado {
    /// Con qué conversación sigue la IA, si es que sigue alguna.
    pub fn retoma(&self) -> Option<Retoma<'_>> {
        let sesion = self.sesion.as_deref()?;
        match &self.corte {
            None => Some(Retoma { sesion, hasta: None }),
            Some(corte) => Some(Retoma { sesion, hasta: Some(corte.hasta.as_deref()?) }),
        }
    }

    /// La IA dice en qué conversación está. Si ha salido de cortar una que había resumido, no se ha llevado lo de antes
    /// de ese resumen: para leerlo hay que saber de cuál viene.
    pub fn esta_en(&mut self, sesion: String) {
        let venia = self.sesion.replace(sesion);
        let Some(Corte { hasta: Some(_), resumio: Some(resumio), .. }) = self.corte.take() else { return };
        let ya_esta = self.antes.last().is_some_and(|tramo| tramo.hasta.as_ref() == Some(&resumio));
        if let Some(sesion) = venia.filter(|_| !ya_esta) {
            self.antes.push(Tramo { hasta: Some(resumio), sigue: true, ..Tramo::entero(&sesion) });
        }
    }

    /// Empieza de cero. Lo hablado se sigue pudiendo leer.
    pub fn empieza_otra(&mut self) {
        let corte = self.corte.take();
        if let Some(sesion) = self.sesion.take() {
            self.antes.push(Tramo { hasta: corte.and_then(|corte| corte.antes_de), ..Tramo::entero(&sesion) });
        }
    }

    /// Todas las conversaciones que hacen falta para leerlo entero, también si se deshace el haber vuelto.
    pub fn sesiones(&self) -> Vec<String> {
        let suyas = |sesion: &Option<String>, antes: &[Tramo]| {
            antes.iter().map(|tramo| tramo.sesion.clone()).chain(sesion.clone()).collect::<Vec<_>>()
        };
        let mut todas = suyas(&self.sesion, &self.antes);
        for vuelta in &self.vueltas {
            todas.extend(suyas(&vuelta.sesion, &vuelta.antes));
        }
        todas.sort();
        todas.dedup();
        todas
    }

    /// Lo que hace falta para deshacer lo que se le vaya a hacer ahora.
    pub fn como_estaba(&self, mensaje: String) -> Vuelta {
        Vuelta {
            mensaje,
            hablado: false,
            archivos: 0,
            copia: None,
            sesion: self.sesion.clone(),
            corte: self.corte.clone(),
            antes: self.antes.clone(),
            mudado: self.mudado.clone(),
            cuadro: None,
            lleno: self.lleno,
        }
    }

    /// Lo deja como antes de la última vez que se volvió.
    pub fn deshaz(&mut self) -> Option<Vuelta> {
        let vuelta = self.vueltas.pop()?;
        (self.sesion, self.corte) = (vuelta.sesion.clone(), vuelta.corte.clone());
        (self.antes, self.mudado, self.lleno) = (vuelta.antes.clone(), vuelta.mudado.clone(), vuelta.lleno);
        Some(vuelta)
    }
}

/// Hasta dónde puede recordar una IA que solo sabe volver a un turno entero (Codex), si se corta en ese mensaje.
#[derive(Debug, PartialEq)]
pub enum TurnoDeAntes {
    /// Es el primero: no queda nada que recordar.
    Ninguno,
    Este(String),
    /// Se habló con un Lup que no lo apuntaba.
    NoSeSabe,
}

pub fn turno_de_antes(piezas: &[Pieza], ix: usize) -> TurnoDeAntes {
    let de_ahora = piezas[..ix].iter().rev().take_while(|pieza| **pieza != Pieza::DeNuevo);
    let mut habia = false;
    for pieza in de_ahora {
        if let Pieza::Persona { numero, .. } = pieza {
            habia = true;
            // Los que no lo llevan se escribieron a mitad de un turno, que es el del que sí.
            if let Some(numero) = numero {
                return TurnoDeAntes::Este(numero.clone());
            }
        }
    }
    if habia { TurnoDeAntes::NoSeSabe } else { TurnoDeAntes::Ninguno }
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::*;

    fn persona(numero: Option<&str>) -> Pieza {
        Pieza::Persona { texto: "hola".into(), imagenes: 0, cuando: None, numero: numero.map(Into::into) }
    }

    fn hilo(mas: Value) -> HiloGuardado {
        let mut hilo = json!({"id": 7, "ia": "Claude", "proyecto": "C:\\pan", "titulo": "Carta", "modo": "", "cuando": 0});
        hilo.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone());
        serde_json::from_value(hilo).unwrap()
    }

    #[test]
    fn al_cortar_sigue_en_otra_que_solo_recuerda_hasta_ahi() {
        let mut hilo = hilo(json!({"sesion": "a"}));
        assert_eq!(hilo.retoma(), Some(Retoma { sesion: "a", hasta: None }));
        hilo.corte = Some(Corte { hasta: Some("m3".into()), antes_de: Some("m4".into()), resumio: Some("r".into()) });
        assert_eq!(hilo.retoma(), Some(Retoma { sesion: "a", hasta: Some("m3") }));
        let de_antes = [Tramo { hasta: Some("r".into()), sigue: true, ..Tramo::entero("a") }];
        hilo.esta_en("b".into());
        assert_eq!((hilo.sesion.as_deref(), &hilo.corte, &hilo.antes[..]), (Some("b"), &None, &de_antes[..]));
        // Si se vuelve otra vez sin que haya vuelto a resumir, lo de antes del resumen ya se sabe dónde está.
        hilo.corte = Some(Corte { hasta: Some("m3".into()), antes_de: None, resumio: Some("r".into()) });
        hilo.esta_en("c".into());
        assert_eq!((hilo.sesion.as_deref(), &hilo.antes[..]), (Some("c"), &de_antes[..]));
        // Cortar en el primer mensaje es empezar de cero.
        hilo.corte = Some(Corte { antes_de: Some("m1".into()), ..Corte::default() });
        assert_eq!(hilo.retoma(), None);
    }

    #[test]
    fn se_recuerdan_todas_las_veces_que_se_ha_empezado_de_nuevo() {
        // Un Lup de antes solo guardaba el nombre de una.
        let mut hilo = hilo(json!({"sesion": "b", "anterior": "a"}));
        assert_eq!(hilo.antes, [Tramo::entero("a")]);
        hilo.empieza_otra();
        hilo.empieza_otra();
        assert_eq!((hilo.retoma(), hilo.antes.len()), (None, 2));
        hilo.esta_en("c".into());
        assert_eq!(hilo.sesiones(), ["a", "b", "c"]);
        let vuelve: HiloGuardado = serde_json::from_str(&serde_json::to_string(&hilo).unwrap()).unwrap();
        assert_eq!(vuelve, hilo);
    }

    #[test]
    fn deshacer_lo_deja_como_estaba_y_de_una_en_una() {
        let mut hilo = hilo(json!({"sesion": "a", "mudado": "nota"}));
        let al_principio = hilo.clone();
        for numero in ["m5", "m2"] {
            let vuelta = Vuelta { hablado: true, ..hilo.como_estaba("hola".into()) };
            hilo.vueltas.push(vuelta);
            hilo.corte = Some(Corte { antes_de: Some(numero.into()), ..Corte::default() });
            hilo.mudado = None;
        }
        assert!(hilo.deshaz().is_some());
        assert_eq!(hilo.corte.as_ref().and_then(|corte| corte.antes_de.as_deref()), Some("m5"));
        assert!(hilo.deshaz().is_some());
        assert_eq!((&hilo, hilo.clone().deshaz()), (&al_principio, None));
    }

    #[test]
    fn el_turno_de_antes_es_el_del_ultimo_mensaje_que_empezo_uno() {
        use TurnoDeAntes::*;
        let respuesta = || Pieza::Respuesta { texto: "Vale".into(), acabada: true, cuando: None };
        let de = |piezas: &[Pieza]| turno_de_antes(piezas, piezas.len() - 1);
        assert_eq!(de(&[persona(Some("t1"))]), Ninguno);
        assert_eq!(de(&[persona(Some("t1")), respuesta(), persona(Some("t2"))]), Este("t1".into()));
        // Uno escrito con la IA trabajando no empezó ninguno.
        assert_eq!(de(&[persona(Some("t1")), persona(None), respuesta(), persona(Some("t2"))]), Este("t1".into()));
        assert_eq!(de(&[persona(None), respuesta(), persona(Some("t2"))]), NoSeSabe);
        // Lo de antes de empezar de nuevo es de otra conversación.
        assert_eq!(de(&[persona(Some("t1")), Pieza::DeNuevo, persona(Some("t2"))]), Ninguno);
    }
}
