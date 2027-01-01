// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lup en el móvil: el pequeño servidor que lo enseña en la red de casa. Quién podría hacer qué, y cómo se para, está en
//! `estudio/movil.md`.

mod apreton;
pub mod cifrado;
mod freno;
pub mod habla;
mod http;
mod moviles;
mod pagina;
mod panel;
mod red;
pub mod secretos;
mod servidor;
mod vista;
mod ws;

pub use moviles::Moviles;
pub use panel::{AvisoPanel, Enfoca, PanelMovil, Pide, Va};
pub use red::{Clase, Red, busca};
pub use servidor::{Apunte, Aviso, Servidor};
pub use vista::{Preparado, detalle, linea, signo};
