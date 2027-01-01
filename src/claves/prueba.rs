// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Probar»: mirar si una clave vale sin gastar nada, traer de paso los modelos que da y decir en llano qué ha pasado.

use std::time::Duration;

use super::clave::Clave;
use super::conocidos::Comprueba;
use super::direccion::Direccion;
use super::lista::{self, Suyo};
use super::proveedor::Proveedor;
use super::red::{Fallo, Peticion, Respuesta, pide};

const PACIENCIA: Duration = Duration::from_secs(20);
/// La de OpenRouter, que es la más larga, pasa de un mega.
const TOPE: usize = 16 << 20;
/// Los que sirve OpenRouter sin que nadie guarde nada. Es pública.
const SIN_GUARDAR: &str = "https://openrouter.ai/api/v1/endpoints/zdr";

/// Lo que ha salido de probar.
#[derive(Debug, Clone, PartialEq)]
pub struct Probado {
    pub dice: String,
    /// Los que ha dicho que tiene, si ha llegado a decirlo.
    pub modelos: Vec<Suyo>,
}

/// `Err` es que con esa clave no se puede usar, y por qué.
pub fn prueba(proveedor: &Proveedor, clave: Option<&Clave>) -> Result<Probado, String> {
    let Some(direccion) = proveedor.direccion() else {
        let dice = "OpenCode sabe usarlo, pero Lup no sabe probarlo: si la clave vale, se verá al empezar un hilo.";
        return Ok(Probado { dice: dice.into(), modelos: vec![] });
    };
    let quien = direccion.servidor.clone();
    let falla = |fallo: Fallo| fallo.dicho(&quien);
    let en_casa = direccion.es_de_casa();
    let trae = pide(&la_lista(proveedor, &direccion, clave)).map_err(|fallo| match fallo {
        Fallo::NoLlega if en_casa => format!("En {quien}:{} no contesta nadie. ¿Está abierto?", direccion.puerto),
        otro => falla(otro),
    })?;
    juzga(trae.estado, &quien)?;
    let Some(mut modelos) = lista::entiende(&trae.json()) else {
        return Err(format!("{quien} contesta, pero no como se esperaba. Mira si la dirección es la compatible con OpenAI."));
    };
    let segura = match proveedor.conocido().map(|uno| uno.comprueba) {
        Some(Comprueba::ConLaLista | Comprueba::NoHaceFalta) => true,
        Some(Comprueba::En(donde)) => {
            let donde = Direccion::de(donde).expect("las de Lup valen");
            juzga(pide(&con_clave(donde, clave)).map_err(falla)?.estado, &quien)?;
            true
        }
        Some(Comprueba::ConUnaVacia) => {
            vale_en_una_vacia(&direccion, clave, &quien)?;
            true
        }
        // De los demás no se sabe si la lista la da a cualquiera: se le pide otra vez, sin clave.
        None if clave.is_some() => {
            let sin = pide(&la_lista(proveedor, &direccion, None)).map_err(falla)?;
            matches!(sin.estado, 401 | 403) || distingue_la_clave(&direccion, clave, &quien)?
        }
        None => true,
    };
    if proveedor.id == "openrouter"
        && let Ok(trae) = pide(&con_clave(Direccion::de(SIN_GUARDAR).expect("vale"), None))
    {
        lista::marca_los_que_no_guardan(&mut modelos, &trae.json());
    }
    Ok(Probado { dice: lo_que_ha_salido(modelos.len(), segura, clave.is_some()), modelos })
}

fn lo_que_ha_salido(cuantos: usize, segura: bool, con_clave: bool) -> String {
    let hay = match cuantos {
        0 => "No dice qué modelos tiene.".into(),
        1 => "Hay un modelo.".to_string(),
        _ => format!("Hay {} modelos.", crate::piezas::con_puntos(cuantos as u64)),
    };
    match (con_clave, segura) {
        (true, true) => format!("La clave vale. {hay}"),
        (true, false) => format!("Contesta. {hay} No dice si la clave vale: se verá al usarla."),
        (false, _) => format!("Contesta. {hay}"),
    }
}

/// Lo que dice ese número, si es que no va.
fn juzga(estado: u16, quien: &str) -> Result<(), String> {
    Err(match estado {
        200..=299 => return Ok(()),
        // Google contesta 400 a una clave que no conoce.
        400 | 401 | 403 => format!("{quien} no acepta esa clave. Mira que esté entera y que siga activa en su página."),
        402 => "La clave vale, pero la cuenta no tiene saldo.".into(),
        404 | 405 => format!("En esa dirección de {quien} no hay nada. Mira si le falta algo, como «/v1»."),
        429 => format!("{quien} dice que ya has pedido demasiado por ahora. Prueba en un rato."),
        300..=399 => format!("{quien} manda a otra dirección, y ahí no se lleva tu clave. Pon la definitiva."),
        500.. => format!("{quien} está fallando por su lado. Prueba en un rato."),
        otro => format!("{quien} ha contestado algo que no se entiende ({otro})."),
    })
}

/// Una petición sin nada dentro no llega a ningún modelo ni gasta. Si la rechaza por la clave, no vale; si la rechaza por
/// venir vacía, la clave ya la ha dado por buena.
fn una_vacia(direccion: &Direccion, clave: Option<&Clave>) -> Result<Respuesta, Fallo> {
    pide(&Peticion { cuerpo: Some("{}".into()), ..con_clave(direccion.con("/chat/completions"), clave) })
}

fn vale_en_una_vacia(direccion: &Direccion, clave: Option<&Clave>, quien: &str) -> Result<(), String> {
    match una_vacia(direccion, clave).map_err(|fallo| fallo.dicho(quien))?.estado {
        400 | 404 | 415 | 422 => Ok(()),
        otro => juzga(otro, quien),
    }
}

/// Si sin clave la rechaza de otra manera que con ella, es que la ha mirado.
fn distingue_la_clave(direccion: &Direccion, clave: Option<&Clave>, quien: &str) -> Result<bool, String> {
    let sin = una_vacia(direccion, None).map_err(|fallo| fallo.dicho(quien))?.estado;
    if !matches!(sin, 401 | 403) {
        return Ok(false);
    }
    vale_en_una_vacia(direccion, clave, quien).map(|()| true)
}

/// La petición más barata que hay: qué modelos tiene.
fn la_lista(proveedor: &Proveedor, direccion: &Direccion, clave: Option<&Clave>) -> Peticion {
    match proveedor.id.as_str() {
        "google" => {
            let donde = Direccion::de("https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000").expect("vale");
            let cabeceras = clave.map(|clave| ("x-goog-api-key", clave.entera().to_string())).into_iter().collect();
            Peticion { cabeceras, ..con_clave(donde, None) }
        }
        "anthropic" => {
            let suya = clave.map(|clave| ("x-api-key", clave.entera().to_string()));
            let cabeceras = suya.into_iter().chain([("anthropic-version", "2023-06-01".to_string())]).collect();
            Peticion { cabeceras, ..con_clave(direccion.con("/models?limit=1000"), None) }
        }
        _ => con_clave(direccion.con("/models"), clave),
    }
}

/// Como lo piden casi todos.
fn con_clave(a: Direccion, clave: Option<&Clave>) -> Peticion {
    let cabeceras = clave.map(|clave| ("Authorization", format!("Bearer {}", clave.entera()))).into_iter().collect();
    Peticion { a, cabeceras, cuerpo: None, paciencia: PACIENCIA, tope: TOPE }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::claves::red::de_mentira::servidor;

    fn el_mio(direccion: &str) -> Proveedor {
        Proveedor::a_mano("mío", &Direccion::de(&format!("{direccion}/v1")).unwrap(), vec![])
    }

    const DOS: &str = r#"{"data":[{"id":"pan"},{"id":"hogaza"}]}"#;

    #[test]
    fn si_la_lista_pide_clave_con_ella_basta() {
        let (direccion, pedido) = servidor(vec![(200, DOS), (401, "")]);
        let clave = Clave::nueva("inventada").unwrap();
        let probado = prueba(&el_mio(&direccion), Some(&clave)).unwrap();
        assert_eq!((probado.dice.as_str(), probado.modelos.len()), ("La clave vale. Hay 2 modelos.", 2));
        assert!(pedido.recv().unwrap().contains("Bearer inventada"));
        assert!(!pedido.recv().unwrap().contains("inventada"), "la segunda va sin ella");
    }

    #[test]
    fn si_la_lista_es_publica_lo_dice_una_peticion_vacia() {
        let clave = Clave::nueva("inventada").unwrap();
        let con = |vacias: [u16; 2]| {
            let (direccion, _pedido) = servidor(vec![(200, DOS), (200, DOS), (vacias[0], ""), (vacias[1], "")]);
            prueba(&el_mio(&direccion), Some(&clave)).map(|probado| probado.dice)
        };
        assert_eq!(con([401, 400]).unwrap(), "La clave vale. Hay 2 modelos.");
        assert!(con([401, 401]).unwrap_err().contains("no acepta esa clave"));
        // Si a todas les dice lo mismo, no se sabe, y se cuenta así.
        assert!(con([400, 400]).unwrap().contains("No dice si la clave vale"));
    }

    #[test]
    fn cada_tropiezo_se_dice_en_llano() {
        let con = |estado| {
            let (direccion, _pedido) = servidor(vec![(estado, "{}")]);
            prueba(&el_mio(&direccion), None).unwrap_err()
        };
        for (estado, dice) in [
            (401, "no acepta esa clave"),
            (402, "no tiene saldo"),
            (404, "no hay nada"),
            (429, "demasiado"),
            (301, "manda a otra dirección"),
            (503, "está fallando"),
            // Contesta, pero no es una lista de modelos.
            (200, "compatible con OpenAI"),
        ] {
            assert!(con(estado).contains(dice), "{estado}: {}", con(estado));
        }
        let vacio = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(prueba(&el_mio(&format!("http://{vacio}")), None).unwrap_err().contains("¿Está abierto?"));
    }

    #[test]
    fn sin_clave_no_se_habla_de_ella() {
        let (direccion, _pedido) = servidor(vec![(200, r#"{"data":[{"id":"pan"}]}"#)]);
        assert_eq!(prueba(&el_mio(&direccion), None).unwrap().dice, "Contesta. Hay un modelo.");
    }

    #[test]
    fn a_cada_uno_se_le_da_la_clave_donde_la_mira() {
        let clave = Clave::nueva("inventada").unwrap();
        let de = |id: &str| {
            let uno: Proveedor = crate::claves::conocidos::conocido(id).unwrap().into();
            la_lista(&uno, &uno.direccion().unwrap(), Some(&clave))
        };
        assert_eq!(de("mistral").cabeceras, [("Authorization", "Bearer inventada".to_string())]);
        assert_eq!(de("mistral").a.entera(), "https://api.mistral.ai/v1/models");
        assert_eq!(de("anthropic").cabeceras[0], ("x-api-key", "inventada".to_string()));
        assert_eq!(de("google").cabeceras, [("x-goog-api-key", "inventada".to_string())]);
        // En la dirección no va nunca: se queda apuntada por el camino.
        assert!(!de("google").a.entera().contains("inventada"));
    }

    /// `prueba.sh claves los_de_verdad_rechazan --ignored`: con una inventada, a ver si contestan lo que se espera.
    #[test]
    #[ignore = "sale a internet y manda una clave inventada"]
    fn los_de_verdad_rechazan_una_inventada() {
        let clave = Clave::nueva("inventada-para-una-prueba-0000").unwrap();
        for uno in &crate::claves::conocidos::CONOCIDOS {
            println!("{:<14} {:?}", uno.id, prueba(&uno.into(), Some(&clave)).map(|probado| probado.dice));
        }
    }
}
