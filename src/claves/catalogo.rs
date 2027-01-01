// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Todos los proveedores que conoce models.dev (MIT), que son los mismos que conoce OpenCode. Se piden solo cuando la
//! persona busca uno o mira la lista de modelos, sin mandar nada suyo, y se guardan unos días.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::conocidos::conocido;
use super::direccion::Direccion;
use super::lista::Suyo;
use super::proveedor::Proveedor;
use super::red::{Peticion, pide};
use crate::guardado::{self, Lectura};
use crate::idioma::t;
use crate::motor::texto;
use crate::piezas::ahora;

const DONDE: &str = "https://models.dev/api.json";
/// Hoy ocupa 7,5 MB.
const TOPE: usize = 40 << 20;
const PACIENCIA: Duration = Duration::from_secs(60);
const UNA_SEMANA: u64 = 7 * 24 * 60 * 60;

/// Los que en el catálogo vienen sin dirección, pero la tienen y habla como la de OpenAI. Comprobado el 27 de diciembre
/// de 2026 pidiéndoles su lista.
const LAS_QUE_FALTAN: [(&str, &str); 2] =
    [("cerebras", "https://api.cerebras.ai/v1"), ("deepinfra", "https://api.deepinfra.com/v1/openai")];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hallado {
    pub proveedor: Proveedor,
    /// Cuántos modelos tiene.
    pub modelos: usize,
    /// No le vale con una clave: quiere también una región, un número de cuenta o una dirección propia.
    pub pide_mas: bool,
    /// Lo que cuestan, que casi ninguno lo dice al darlos.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub precios: BTreeMap<String, (f64, f64)>,
    /// Cuántas fichas caben en cada uno.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sitios: BTreeMap<String, u64>,
}

impl Hallado {
    /// Si tiene ese modelo. De uno del que no se sabe ninguno no se puede decir que no.
    pub fn conoce(&self, modelo: &str) -> bool {
        (self.precios.is_empty() && self.sitios.is_empty()) || self.precios.contains_key(modelo) || self.sitios.contains_key(modelo)
    }
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Guardado {
    cuando: u64,
    hay: Vec<Hallado>,
}

fn ruta(sitio: &Path) -> PathBuf {
    sitio.join("claves").join("catalogo.json")
}

fn lee(sitio: &Path) -> Option<Guardado> {
    match guardado::lee_json::<Guardado>(&ruta(sitio)) {
        Lectura::Bien(guardado) => Some(guardado),
        _ => None,
    }
}

/// El último que se trajo, sea de cuando sea. No lo pide.
pub fn el_guardado(sitio: &Path) -> Vec<Hallado> {
    lee(sitio).map(|guardado| guardado.hay).unwrap_or_default()
}

/// El guardado si es de estos días y, si no, el de internet. Si no se puede llegar, vale el viejo.
pub fn trae(sitio: &Path) -> Result<Vec<Hallado>, String> {
    let guardado = lee(sitio).filter(|guardado| !guardado.hay.is_empty());
    if let Some(guardado) = &guardado
        && ahora().checked_sub(guardado.cuando).is_some_and(|hace| hace < UNA_SEMANA)
        // El que guardó un Lup de antes no decía cuánto cabe.
        && guardado.hay.iter().any(|uno| !uno.sitios.is_empty())
    {
        return Ok(guardado.hay.clone());
    }
    let a = Direccion::de(DONDE).expect("la de Lup vale");
    let trae = pide(&Peticion { a, cabeceras: vec![], cuerpo: None, paciencia: PACIENCIA, tope: TOPE });
    let hay = trae.map_err(|fallo| fallo.dicho("models.dev")).map(|dicho| entiende(&dicho.json()));
    match (hay, guardado) {
        (Ok(hay), _) if !hay.is_empty() => {
            let guardado = Guardado { cuando: ahora(), hay };
            // Si no se puede guardar, se vuelve a pedir la próxima vez.
            guardado::escribe_json(&ruta(sitio), &guardado).ok();
            Ok(guardado.hay)
        }
        (_, Some(viejo)) => Ok(viejo.hay),
        (Ok(_), None) => Err(t!("models.dev ha contestado algo que no se entiende. Prueba en un rato.").into()),
        (Err(dicho), None) => Err(dicho),
    }
}

/// Les pone precio a los que no lo dicen, si se buscó alguna vez en el catálogo. No lo pide.
pub fn pon_precios(sitio: &Path, id: &str, modelos: &mut [Suyo]) {
    if modelos.iter().all(|uno| uno.precio.is_some()) {
        return;
    }
    let Some(suyos) = lee(sitio).and_then(|guardado| guardado.hay.into_iter().find(|uno| uno.proveedor.id == id)) else { return };
    modelos.iter_mut().filter(|uno| uno.precio.is_none()).for_each(|uno| uno.precio = suyos.precios.get(&uno.id).copied());
}

fn parece_de_una_clave(variable: &str) -> bool {
    ["KEY", "TOKEN", "SECRET", "_PAT"].iter().any(|parte| variable.contains(parte)) && !variable.ends_with("KEY_ID")
}

fn uno(id: &str, dice: &Value) -> Option<Hallado> {
    let nombre = texto(dice, "name");
    let variables: Vec<&str> = dice["env"].as_array()?.iter().filter_map(Value::as_str).collect();
    let faltaba = LAS_QUE_FALTAN.iter().find(|(suyo, _)| *suyo == id).map(|(_, direccion)| *direccion);
    let direccion = dice["api"].as_str().or(faltaba);
    if id.is_empty() || nombre.is_empty() {
        return None;
    }
    let con_huecos = direccion.is_some_and(|una| una.contains("${"));
    let pide_mas = con_huecos || !variables.iter().all(|una| parece_de_una_clave(una));
    let pagina = Some(texto(dice, "doc")).filter(|una| Direccion::de(una).is_ok()).map(String::from);
    let precio = |modelo: &Value| Some((modelo["cost"]["input"].as_f64()?, modelo["cost"]["output"].as_f64()?));
    let cabe = |modelo: &Value| modelo["limit"]["context"].as_u64().filter(|cabe| *cabe > 0);
    let modelos = dice["models"].as_object();
    Some(Hallado {
        proveedor: Proveedor::del_catalogo(
            id,
            nombre,
            direccion.filter(|_| !pide_mas).map(String::from),
            variables.first().map(ToString::to_string),
            pagina,
        ),
        modelos: modelos.map_or(0, serde_json::Map::len),
        pide_mas: pide_mas && conocido(id).is_none(),
        precios: modelos.into_iter().flatten().filter_map(|(id, modelo)| Some((id.clone(), precio(modelo)?))).collect(),
        sitios: modelos.into_iter().flatten().filter_map(|(id, modelo)| Some((id.clone(), cabe(modelo)?))).collect(),
    })
}

fn entiende(dice: &Value) -> Vec<Hallado> {
    dice.as_object().into_iter().flatten().filter_map(|(id, dice)| uno(id, dice)).collect()
}

/// Los que casan con lo escrito: primero los que empiezan así, y dentro de eso, los que más modelos tienen.
pub fn busca<'a>(hay: &'a [Hallado], pide: &str) -> Vec<&'a Hallado> {
    let pide = crate::flotante::llano(pide.trim());
    let mut casan: Vec<(bool, &Hallado)> = hay
        .iter()
        .filter_map(|uno| {
            let (nombre, id) = (crate::flotante::llano(&uno.proveedor.nombre), crate::flotante::llano(&uno.proveedor.id));
            (nombre.contains(&pide) || id.contains(&pide)).then_some((nombre.starts_with(&pide) || id.starts_with(&pide), uno))
        })
        .collect();
    casan.sort_by_key(|(empieza, uno)| (!empieza, std::cmp::Reverse(uno.modelos)));
    casan.into_iter().map(|(_, uno)| uno).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    /// Recortado del de verdad, del 27 de diciembre de 2026.
    fn dicho() -> Vec<Hallado> {
        entiende(&json!({
            "azure": {"name": "Azure", "env": ["AZURE_RESOURCE_NAME", "AZURE_API_KEY"], "doc": "https://learn.microsoft.com/azure", "models": {}},
            "cerebras": {"name": "Cerebras", "env": ["CEREBRAS_API_KEY"], "models": {}},
            "infomaniak": {"name": "Infomaniak", "env": ["INFOMANIAK_API_KEY"], "api": "https://api.infomaniak.com/2/ai/${ID}/v1", "models": {}},
            "novita-ai": {"name": "NovitaAI", "env": ["NOVITA_API_KEY"], "api": "https://api.novita.ai/openai", "doc": "https://novita.ai/docs",
                "models": {"pan": {"cost": {"input": 0.1, "output": 0.2}, "limit": {"context": 200_000, "output": 8_000}}, "gratis": {}}},
            "openrouter": {"name": "Otro nombre", "env": ["OTRA"], "api": "https://otro.sitio", "models": {}},
            "roto": {"env": 3},
        }))
    }

    #[test]
    fn de_cada_uno_se_queda_lo_que_hace_falta() {
        let hay = dicho();
        let de = |id: &str| hay.iter().find(|uno| uno.proveedor.id == id).unwrap();
        assert_eq!(hay.len(), 5);
        let novita = de("novita-ai");
        assert_eq!((novita.proveedor.variable(), novita.modelos, novita.pide_mas), (Some("NOVITA_API_KEY"), 2, false));
        assert_eq!(novita.proveedor.direccion().unwrap().entera(), "https://api.novita.ai/openai");
        assert_eq!(novita.precios.get("pan"), Some(&(0.1, 0.2)));
        assert_eq!(novita.sitios.get("pan"), Some(&200_000));
        assert!(novita.conoce("pan") && !novita.conoce("otro") && de("azure").conoce("otro"), "de quien no dice ninguno no se sabe");
        assert!(de("azure").pide_mas && de("infomaniak").pide_mas);
        assert_eq!(de("cerebras").proveedor.direccion().unwrap().servidor, "api.cerebras.ai");
        // De los de la lista corta manda lo que sabe Lup, diga lo que diga el catálogo.
        assert_eq!(de("openrouter").proveedor.direccion().unwrap().servidor, "openrouter.ai");
    }

    #[test]
    fn se_busca_por_como_empieza() {
        let hay = dicho();
        let ids = |pide| busca(&hay, pide).iter().map(|uno| uno.proveedor.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids("Novita"), ["novita-ai"]);
        assert_eq!(ids("in")[0], "infomaniak");
        assert_eq!(ids("nada de esto"), Vec::<String>::new());
    }

    #[test]
    fn el_guardado_sirve_unos_dias_y_da_los_precios() {
        let sitio = std::env::temp_dir().join(format!("lup-catalogo-{}", std::process::id()));
        let guardado = Guardado { cuando: ahora(), hay: dicho() };
        guardado::escribe_json(&ruta(&sitio), &guardado).unwrap();
        // Sin salir a internet: está recién guardado.
        assert_eq!(trae(&sitio), Ok(guardado.hay));
        let mut modelos = [Suyo::llamado("pan"), Suyo { precio: Some((9., 9.)), ..Suyo::llamado("caro") }];
        pon_precios(&sitio, "novita-ai", &mut modelos);
        assert_eq!(modelos.map(|uno| uno.precio), [Some((0.1, 0.2)), Some((9., 9.))]);
        std::fs::remove_dir_all(sitio).ok();
    }
}
