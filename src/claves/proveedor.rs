// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un proveedor de los que ha puesto la persona, o de los que podría poner.

use serde::{Deserialize, Serialize};

use crate::idioma::{di, t};
use super::conocidos::{Comprueba, Conocido, conocido};
use super::direccion::Direccion;

/// Lo que se apunta en la memoria de Lup. La clave no está aquí: está en el Administrador de credenciales.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Proveedor {
    /// Como lo llaman models.dev y OpenCode. Los escritos a mano empiezan por `mio-`.
    pub id: String,
    pub nombre: String,
    /// La compatible con OpenAI. De los conocidos manda la de Lup, y no la apuntada.
    #[serde(skip_serializing_if = "Option::is_none")]
    direccion: Option<String>,
    /// Donde OpenCode busca su clave.
    #[serde(skip_serializing_if = "Option::is_none")]
    variable: Option<String>,
    /// La página que lo explica.
    #[serde(skip_serializing_if = "Option::is_none")]
    pagina: Option<String>,
    /// Los que ha escrito la persona.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modelos: Vec<String>,
}

const A_MANO: &str = "mio-";

impl From<&'static Conocido> for Proveedor {
    fn from(uno: &'static Conocido) -> Self {
        Self { id: uno.id.into(), nombre: uno.nombre.into(), ..Self::default() }
    }
}

impl Proveedor {
    /// Uno de los de models.dev.
    pub fn del_catalogo(id: &str, nombre: &str, direccion: Option<String>, variable: Option<String>, pagina: Option<String>) -> Self {
        match conocido(id) {
            Some(uno) => uno.into(),
            None => Self { id: id.into(), nombre: nombre.into(), direccion, variable, pagina, modelos: vec![] },
        }
    }

    /// Uno escrito a mano: hablan casi todos como OpenAI, también los programas que corren en casa.
    pub fn a_mano(nombre: &str, direccion: &Direccion, modelos: Vec<String>) -> Self {
        let corto: String = nombre.to_lowercase().chars().map(|letra| if letra.is_ascii_alphanumeric() { letra } else { '-' }).collect();
        let corto = corto.split('-').filter(|parte| !parte.is_empty()).collect::<Vec<_>>().join("-");
        let id = format!("{A_MANO}{}", if corto.is_empty() { "proveedor" } else { &corto });
        Self { id, nombre: nombre.trim().into(), direccion: Some(direccion.entera()), modelos, ..Self::default() }
    }

    pub fn es_a_mano(&self) -> bool {
        self.id.starts_with(A_MANO)
    }

    pub fn conocido(&self) -> Option<&'static Conocido> {
        conocido(&self.id)
    }

    /// A dónde se le pide. `None` si Lup no sabe hablar con él: hay unos cuantos que van cada uno a su manera.
    pub fn direccion(&self) -> Option<Direccion> {
        let suya = self.conocido().map(|uno| uno.direccion).or(self.direccion.as_deref())?;
        Direccion::de(suya).ok()
    }

    pub fn variable(&self) -> Option<&str> {
        self.conocido().map(|uno| uno.variable).or(self.variable.as_deref()).filter(|una| !una.is_empty())
    }

    /// La página donde se saca la clave, o la que lo explica si no se sabe cuál es.
    pub fn pagina(&self) -> Option<&str> {
        self.conocido().map(|uno| uno.saca).or(self.pagina.as_deref())
    }

    pub fn para(&self) -> &str {
        match self.conocido() {
            Some(uno) => di(uno.para),
            None if self.es_a_mano() => t!("El que has puesto tú, con su dirección."),
            None => t!("Está en el catálogo de models.dev."),
        }
    }

    /// Qué hace con lo que se le manda, según él y con su fecha. `None` si no lo dice.
    pub fn lo_que_guarda(&self) -> Option<String> {
        let datos = self.conocido()?.datos?;
        Some(t!("{} (Lo dice {}, {}.)", di(datos.dice), self.nombre, di(datos.cuando)))
    }

    /// Los de casa suelen ir sin ella. Si la pide, se le puede poner.
    pub fn necesita_clave(&self) -> bool {
        match self.conocido() {
            Some(uno) => uno.comprueba != Comprueba::NoHaceFalta,
            None => !self.direccion().is_some_and(|una| una.es_de_casa()),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::claves::conocidos::CONOCIDOS;

    #[test]
    fn uno_a_mano_se_llama_por_su_nombre_y_guarda_su_direccion() {
        let direccion = Direccion::de("http://192.168.1.9:8000/v1").unwrap();
        let uno = Proveedor::a_mano(" El de Casa (ñ) ", &direccion, vec!["qwen".into()]);
        assert_eq!((uno.id.as_str(), uno.nombre.as_str()), ("mio-el-de-casa", "El de Casa (ñ)"));
        assert_eq!((uno.direccion(), uno.necesita_clave()), (Some(direccion), false));
        assert_eq!(Proveedor::a_mano("ñ", &uno.direccion().unwrap(), vec![]).id, "mio-proveedor");
    }

    #[test]
    fn de_uno_conocido_manda_lo_que_sabe_lup() {
        // Si alguien toca la memoria, la clave no se va a otra parte.
        let tocada = r#"{"id":"openrouter","nombre":"OpenRouter","direccion":"https://otro.sitio/v1","variable":"OTRA"}"#;
        let uno: Proveedor = serde_json::from_str(tocada).unwrap();
        assert_eq!(uno.direccion().unwrap().servidor, "openrouter.ai");
        assert_eq!(uno.variable(), Some("OPENROUTER_API_KEY"));
        let del_catalogo = Proveedor::del_catalogo("openrouter", "x", Some("https://otro.sitio".into()), None, None);
        assert_eq!(del_catalogo, (&CONOCIDOS[0]).into());
    }

    #[test]
    fn en_lo_que_se_apunta_no_hay_ninguna_clave() {
        let direccion = Direccion::de("https://api.ejemplo.com/v1").unwrap();
        let escrito = serde_json::to_string(&Proveedor::a_mano("Ejemplo", &direccion, vec![])).unwrap();
        assert_eq!(escrito, r#"{"id":"mio-ejemplo","nombre":"Ejemplo","direccion":"https://api.ejemplo.com/v1"}"#);
    }
}
