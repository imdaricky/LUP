// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! En qué sitio se está y qué deja ese sitio: cada uno tiene sus normas, y aquí se apaga solo lo que no toca.

use serde::{Deserialize, Serialize};
use crate::idioma::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sitio {
    /// La máquina virtual de uno, VulnHub o DockerLabs.
    Mia,
    TryHackMe,
    HackTheBox,
    Ctf,
    Examen,
}

/// Lo que dejan las bases de un CTF. Hasta que se marca, nada.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bases {
    pub explica: bool,
    pub con_manos: bool,
}

/// Hasta dónde explica la IA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Explica {
    Todo,
    /// Cómo funcionan las cosas, sin las respuestas de la sala.
    Conceptos,
    /// Cómo se escribe una orden, sin decir cuál toca.
    Sintaxis,
    Nada,
}

/// Lo que se puede hacer con lo que se apunta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Publicar {
    Si,
    CuandoLaRetiren,
    AlAcabar,
    /// Ni se apunta.
    No,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deja {
    /// Un chat que puede leer, escribir y ejecutar.
    pub con_manos: bool,
    pub explica: Explica,
    /// Mandarle al profe algo del terminal con un botón. Donde no, lo copia y lo pega la persona.
    pub lee_la_terminal: bool,
    pub publicar: Publicar,
}

impl Sitio {
    pub const TODOS: [Sitio; 5] = [Sitio::Mia, Sitio::TryHackMe, Sitio::HackTheBox, Sitio::Ctf, Sitio::Examen];

    pub fn nombre(self) -> &'static str {
        match self {
            Sitio::Mia => t!("Mi máquina"),
            Sitio::TryHackMe => "TryHackMe",
            Sitio::HackTheBox => "Hack The Box",
            Sitio::Ctf => "CTF",
            Sitio::Examen => t!("Examen"),
        }
    }

    /// Cuál es, o qué pasa en él.
    pub fn explicado(self) -> &'static str {
        match self {
            Sitio::Mia => t!("Tu máquina virtual, VulnHub o DockerLabs. Puedes usarlo todo."),
            Sitio::TryHackMe => t!("La IA explica, pero no te da las respuestas. Mira si la sala lo prohíbe."),
            Sitio::HackTheBox => t!("La IA solo te dice cómo se escribe una orden."),
            Sitio::Ctf => t!("Depende de sus bases. Marca lo que dejan."),
            Sitio::Examen => t!("No contesta ninguna IA, tampoco una de este ordenador."),
        }
    }

    pub fn deja(self, bases: Bases) -> Deja {
        let solo_explica = |explica| Deja { con_manos: false, explica, lee_la_terminal: false, publicar: Publicar::CuandoLaRetiren };
        match self {
            Sitio::Mia => Deja { con_manos: true, explica: Explica::Todo, lee_la_terminal: true, publicar: Publicar::Si },
            Sitio::TryHackMe => solo_explica(Explica::Conceptos),
            Sitio::HackTheBox => solo_explica(Explica::Sintaxis),
            Sitio::Ctf => Deja {
                con_manos: bases.con_manos,
                explica: if bases.explica || bases.con_manos { Explica::Todo } else { Explica::Nada },
                lee_la_terminal: bases.explica || bases.con_manos,
                publicar: Publicar::AlAcabar,
            },
            Sitio::Examen => Deja { con_manos: false, explica: Explica::Nada, lee_la_terminal: false, publicar: Publicar::No },
        }
    }
}

impl Deja {
    /// Lo que hace aquí la IA, en una línea.
    pub fn dicho(self) -> &'static str {
        match self.explica {
            _ if self.con_manos => t!("la IA explica y, con tu permiso, hace"),
            Explica::Todo => t!("la IA solo explica"),
            Explica::Conceptos => t!("la IA explica, sin darte respuestas"),
            Explica::Sintaxis => t!("la IA solo dice cómo se escribe una orden"),
            Explica::Nada => t!("sin IA"),
        }
    }
}

impl Publicar {
    /// Para la cabecera de una nota.
    pub fn dicho(self) -> &'static str {
        match self {
            Publicar::Si => t!("Es tuya: puedes enseñarla."),
            Publicar::CuandoLaRetiren => t!("Privada: no la publiques hasta que retiren la máquina."),
            Publicar::AlAcabar => t!("Privada: no la publiques hasta que acabe el CTF."),
            Publicar::No => t!("De un examen no se guarda nada."),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_sitio_apaga_lo_que_no_toca() {
        let deja = |sitio: Sitio| sitio.deja(Bases::default());
        assert!(deja(Sitio::Mia).con_manos && deja(Sitio::Mia).explica == Explica::Todo);
        for sitio in [Sitio::TryHackMe, Sitio::HackTheBox, Sitio::Ctf, Sitio::Examen] {
            assert!(!deja(sitio).con_manos && !deja(sitio).lee_la_terminal, "{sitio:?}");
        }
        assert_eq!(deja(Sitio::TryHackMe).explica, Explica::Conceptos);
        assert_eq!(deja(Sitio::HackTheBox).explica, Explica::Sintaxis);
        assert_eq!((deja(Sitio::Examen).explica, deja(Sitio::Examen).publicar), (Explica::Nada, Publicar::No));
    }

    #[test]
    fn en_un_ctf_mandan_sus_bases_y_sin_marcar_nada_no_hay_ia() {
        let deja = |explica, con_manos| Sitio::Ctf.deja(Bases { explica, con_manos });
        assert_eq!(deja(false, false).explica, Explica::Nada);
        assert!(deja(true, false).explica == Explica::Todo && !deja(true, false).con_manos);
        assert!(deja(false, true).con_manos && deja(false, true).explica == Explica::Todo);
        // Lo marcado en un CTF no se lleva a otro sitio.
        assert!(!Sitio::HackTheBox.deja(Bases { explica: true, con_manos: true }).con_manos);
    }
}
