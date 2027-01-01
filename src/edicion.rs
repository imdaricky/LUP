// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las dos ediciones. Por dentro son el mismo programa: los mismos chats, las mismas IA y los mismos arreglos.
//! Cambian la cara, lo que cada una trae de más y dónde guarda lo suyo, para que lo de una no toque lo de la otra.

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edicion {
    /// El de siempre: trabajar con muchas IA a la vez.
    Lup,
    /// El de aprender ciberseguridad.
    MrLup,
}

static CUAL: OnceLock<Edicion> = OnceLock::new();

/// Se dice una vez, al arrancar, y ya no cambia.
pub fn pon(cual: Edicion) {
    CUAL.set(cual).ok();
}

pub fn cual() -> Edicion {
    CUAL.get().copied().unwrap_or(Edicion::Lup)
}

pub fn es_mr() -> bool {
    cual() == Edicion::MrLup
}

impl Edicion {
    /// El nombre que lee la persona.
    pub fn nombre(self) -> &'static str {
        match self {
            Edicion::Lup => "Lup",
            Edicion::MrLup => "Mr. Lup",
        }
    }

    /// Con el que guarda lo suyo: la carpeta, las claves y cómo lo conoce Windows.
    pub fn carpeta(self) -> &'static str {
        match self {
            Edicion::Lup => "Lup",
            Edicion::MrLup => "MrLup",
        }
    }
}

pub fn nombre() -> &'static str {
    cual().nombre()
}

pub fn carpeta() -> &'static str {
    cual().carpeta()
}

#[cfg(test)]
mod pruebas {
    use super::Edicion;

    #[test]
    fn cada_una_guarda_lo_suyo_aparte() {
        assert_ne!(Edicion::Lup.carpeta(), Edicion::MrLup.carpeta());
        // Si cambiara, quien ya usa Lup lo abriría vacío.
        assert_eq!((Edicion::Lup.nombre(), Edicion::Lup.carpeta()), ("Lup", "Lup"));
    }
}
