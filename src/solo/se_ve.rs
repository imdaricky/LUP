// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que Lup le escribe a la IA por su cuenta es largo, y en el chat sale en una frase. Claude guarda lo largo: al volver
//! a leer la conversación hay que dejarlo otra vez como se veía.

use crate::idioma::{di, en_los_dos};

/// Cómo empieza lo que lee ella, y lo que se ve.
type Dicho = (&'static str, &'static str);

pub const SE_CORTO: Dicho = ("Lup se cerró y te cortó a mitad.", "Sigue por donde ibas.");
pub const YA_HAY_PLAN: Dicho =
    ("Se acabó el plan a mitad y ya se ha reiniciado.", "Lup: ya hay plan otra vez, sigue por donde ibas.");
pub const ESPERA_AL_PLAN: Dicho = ("Se acabó el plan a mitad.", "Lup: sigue por donde ibas en cuanto haya plan.");
pub const SIGUE: Dicho =
    ("No hay nadie delante: este mensaje lo manda Lup. Sigue con el objetivo hasta cumplirlo.", "Lup: sigue hasta acabarlo.");
pub const COMPRUEBA: Dicho =
    ("No hay nadie delante: este mensaje lo manda Lup. Comprueba otra vez, desde cero,", "Lup: compruébalo otra vez, desde cero.");

/// Con esto empieza el mensaje en el que se le deja un encargo.
pub const ME_VOY: &str = "Me voy: ";
/// Lo que va detrás del objetivo.
pub const SE_ACABA: &str = "Se da por acabado cuando la última línea de la respuesta sea";

/// Lo que se veía de lo que tiene guardado. Nada, si no es de Lup.
pub fn como_se_veia(guardado: &str) -> Option<String> {
    if let Some((antes, _)) = en_los_dos(SE_ACABA).into_iter().find_map(|acaba| guardado.split_once(acaba)) {
        // Las órdenes las guarda partidas: el nombre y, aparte, lo que va detrás.
        let (_, objetivo) = antes.rsplit_once("<command-args>").or_else(|| antes.split_once("/goal "))?;
        return Some(format!("{}{}", di(ME_VOY), objetivo.trim()));
    }
    let suyo = guardado.rsplit_once("</system-reminder>").map_or(guardado, |(_, suyo)| suyo).trim_start();
    let todos = [SE_CORTO, YA_HAY_PLAN, ESPERA_AL_PLAN, SIGUE, COMPRUEBA];
    todos.iter().find(|(empieza, _)| en_los_dos(empieza).iter().any(|uno| suyo.starts_with(uno))).map(|(_, se_ve)| di(se_ve).to_string())
}

#[cfg(test)]
mod pruebas {
    use super::{SE_CORTO, como_se_veia};
    use crate::ias::Ia;
    use crate::solo::encargo::{Encargo, Toca};

    #[test]
    fn lo_que_guarda_claude_vuelve_a_salir_como_se_veia() {
        let encargo = Encargo::nuevo("Que pasen las pruebas".into(), "default".into(), 1);
        let manda = encargo.empieza(Ia::Claude);
        let partida = format!("<command-name>/goal</command-name>\n<command-args>{}</command-args>", &manda["/goal ".len()..]);
        for guardado in [&manda, &partida] {
            assert_eq!(como_se_veia(guardado).as_deref(), Some("Me voy: Que pasen las pruebas"));
        }
        for toca in [Toca::Sigue, Toca::Comprueba] {
            let (se_ve, lee) = encargo.mensaje(&toca).unwrap();
            assert_eq!(como_se_veia(&lee).as_deref(), Some(se_ve));
        }
        let con_nota = format!("<system-reminder>\nEstás en otra carpeta.\n</system-reminder>\n\n{} Mira cómo ha quedado.", SE_CORTO.0);
        assert_eq!(como_se_veia(&con_nota).as_deref(), Some("Sigue por donde ibas."));
        for otra in ["hola", "/goal algo mío", "Se acabó el pan"] {
            assert_eq!(como_se_veia(otra), None, "{otra}");
        }
    }
}
