// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo van de verdad las conexiones de un chat abierto de Claude (los servidores MCP), y volver a conectar, encender o
//! apagar una. Preguntarlo no gasta: lo contesta el programa, no el modelo.
//!
//! Comprobado con el `claude` 2.1.356 en una carpeta vacía (2026-12-27): `mcp_status`, `mcp_reconnect` y `mcp_toggle`.

use serde_json::{Value, json};

use crate::idioma::t;
use super::texto;

/// Cómo empieza el número de estas preguntas, para reconocer sus respuestas.
pub(super) const CONEXION: &str = "lup-conexion";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situacion {
    Conectada,
    Conectando,
    Apagada,
    PideEntrar,
    Falla,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnVivo {
    pub nombre: String,
    pub como: Situacion,
    /// Por qué no va, con sus palabras.
    pub porque: Option<String>,
    /// Cuántas cosas sabe hacer.
    pub herramientas: usize,
    /// De dónde ha salido: un archivo, un complemento o la cuenta de la persona.
    pub de: String,
}

/// Lo que se le puede pedir.
#[derive(Debug, Clone, PartialEq)]
pub enum Pide {
    Como,
    Reconecta(String),
    Enciende(String, bool),
}

impl Pide {
    pub(super) fn en_su_lengua(self) -> Value {
        match self {
            Pide::Como => json!({"subtype": "mcp_status"}),
            Pide::Reconecta(nombre) => json!({"subtype": "mcp_reconnect", "serverName": nombre}),
            Pide::Enciende(nombre, si) => json!({"subtype": "mcp_toggle", "serverName": nombre, "enabled": si}),
        }
    }
}

/// Lo que contesta. Encender, apagar y reconectar solo dicen que ya está: `None`. En cada una viene también su
/// configuración entera, que puede llevar claves: de ahí no se coge nada.
pub(super) fn contesta(respuesta: &Value) -> Option<Result<Vec<EnVivo>, String>> {
    if texto(respuesta, "subtype") == "error" {
        return Some(Err(en_llano(texto(respuesta, "error"))));
    }
    let todas = respuesta["response"]["mcpServers"].as_array()?;
    Some(Ok(todas.iter().filter_map(una).collect()))
}

fn una(dicha: &Value) -> Option<EnVivo> {
    let como = match texto(dicha, "status") {
        "connected" => Situacion::Conectada,
        "pending" => Situacion::Conectando,
        "disabled" => Situacion::Apagada,
        "needs-auth" => Situacion::PideEntrar,
        "failed" => Situacion::Falla,
        _ => return None,
    };
    let porque = Some(texto(dicha, "error")).filter(|dicho| !dicho.is_empty()).map(en_llano);
    let de = [texto(dicha, "scope"), texto(dicha, "source")].into_iter().find(|de| !de.is_empty()).unwrap_or_default();
    Some(EnVivo {
        nombre: Some(texto(dicha, "name")).filter(|nombre| !nombre.is_empty())?.into(),
        como,
        porque,
        herramientas: dicha["tools"].as_array().map_or(0, Vec::len),
        de: de.into(),
    })
}

fn en_llano(dicho: &str) -> String {
    let conocido = [
        ("Connection closed", t!("Se corta nada más conectar.")),
        ("ENOENT", t!("No encuentro ese programa en el ordenador.")),
        ("not found", t!("No encuentro ese programa o esa dirección.")),
        ("timed out", t!("Ha tardado demasiado en contestar.")),
        ("ECONNREFUSED", t!("En esa dirección no contesta nadie.")),
        ("ENOTFOUND", t!("Esa dirección no existe, o no hay internet.")),
        ("401", t!("Pide una clave, o la que tiene no vale.")),
        ("disabled", t!("Está apagada.")),
    ];
    let sabido = conocido.iter().find(|(suyo, _)| dicho.to_lowercase().contains(&suyo.to_lowercase()));
    // Lo que no se conoce, sin lo que pueda llevar detrás: a veces repite la orden, con sus claves.
    sabido.map_or_else(
        || super::herramienta::recorta(dicho.lines().next().unwrap_or_default(), 90),
        |(_, dicho)| dicho.to_string(),
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_entiende_como_esta_cada_una_y_no_se_coge_su_configuracion() {
        // Tal como lo contesta la 2.1.356.
        let dicho = json!({"subtype": "success", "response": {"mcpServers": [
            {"name": "panes", "status": "connected", "scope": "project", "tools": [{"name": "a"}, {"name": "b"}],
                "config": {"command": "npx", "env": {"CLAVE": "sk-secreta"}}},
            {"name": "mapas", "status": "failed", "error": "Connection closed", "scope": "user"},
            {"name": "correo", "status": "needs-auth", "scope": "claudeai"},
            {"name": "otra", "status": "disabled", "source": "local"},
            {"name": "rara", "status": "una nueva"},
        ]}});
        let hay = contesta(&dicho).unwrap().unwrap();
        assert!(!format!("{hay:?}").contains("secreta"));
        let cortas: Vec<_> =
            hay.iter().map(|una| (una.nombre.as_str(), una.como, una.herramientas, una.de.as_str())).collect();
        assert_eq!(
            cortas,
            [
                ("panes", Situacion::Conectada, 2, "project"),
                ("mapas", Situacion::Falla, 0, "user"),
                ("correo", Situacion::PideEntrar, 0, "claudeai"),
                ("otra", Situacion::Apagada, 0, "local"),
            ]
        );
        assert_eq!(hay[1].porque.as_deref(), Some("Se corta nada más conectar."));
    }

    #[test]
    fn lo_demas_solo_dice_que_ya_esta_o_por_que_no() {
        assert_eq!(contesta(&json!({"subtype": "success"})), None);
        let no = contesta(&json!({"subtype": "error", "error": "Connection closed"}));
        assert_eq!(no, Some(Err("Se corta nada más conectar.".into())));
    }
}
