// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuándo se reinicia el plan y si merece la pena esperarlo. A Claude no hay que volver a probarle: sabe esperar él.

use crate::motor::Limite;

/// Más allá no se espera: la persona habrá vuelto, y el encargo igual ya no tiene sentido.
pub const COMO_MUCHO: u64 = 6 * 3_600;
/// A la hora en punto todavía puede decir que no.
pub const DE_MAS: u64 = 60;
/// Lo que se le pone a Claude para que, al acabarse el plan, espere él y siga en el mismo turno.
pub const ESPERA_EL: [(&str, &str); 2] =
    [("CLAUDE_CODE_RETRY_WATCHDOG", "1"), ("CLAUDE_CODE_RETRY_WATCHDOG_MAX_USAGE_LIMIT_WAIT_MS", "21600000")];

/// Si lo que ha fallado es que ya no queda plan. Cada marca lo dice a su manera, y siempre en inglés.
pub fn se_ha_acabado(error: &str) -> bool {
    let error = error.to_lowercase();
    let de_plan = ["usage limit", "session limit", "weekly limit", "5-hour limit", "opus limit", "sonnet limit", "usage_limit"];
    de_plan.iter().any(|una| error.contains(una))
}

/// A qué hora se puede seguir. Nada si no se sabe, o si falta demasiado.
pub fn cuando(limites: &[Limite], ahora: u64) -> Option<u64> {
    let gastados = limites.iter().filter(|uno| uno.usado >= 0.99);
    // Hasta que no se reinicien todos los gastados no hay nada que hacer.
    let ultimo = gastados.map(|uno| u64::try_from(uno.renueva).unwrap_or(0)).max()?;
    a_tiempo(ultimo, ahora)
}

pub fn a_tiempo(renueva: u64, ahora: u64) -> Option<u64> {
    (renueva > ahora && renueva - ahora <= COMO_MUCHO).then_some(renueva)
}

/// «15:04», en la hora de este ordenador.
pub fn a_las(segundos: u64) -> String {
    let de_dia = crate::sistema::de_aqui(segundos) % 86_400;
    format!("{}:{:02}", de_dia / 3_600, de_dia / 60 % 60)
}

#[cfg(test)]
mod pruebas {
    use super::{COMO_MUCHO, cuando, se_ha_acabado};
    use crate::motor::Limite;

    fn limite(usado: f32, renueva: i64) -> Limite {
        Limite { nombre: "5 horas", usado, renueva, dura: 18_000 }
    }

    #[test]
    fn se_espera_al_que_mas_tarda_de_los_gastados_y_no_mas_de_seis_horas() {
        let ahora = 1_000_000;
        assert_eq!(cuando(&[limite(1., 1_003_600), limite(0.4, 1_500_000)], ahora), Some(1_003_600));
        assert_eq!(cuando(&[limite(1., 1_003_600), limite(1., 1_007_200)], ahora), Some(1_007_200));
        // Si el de la semana también está gastado, que se reinicie el otro no sirve.
        assert_eq!(cuando(&[limite(1., 1_003_600), limite(1., 1_500_000)], ahora), None);
        assert_eq!(cuando(&[limite(1., (ahora + COMO_MUCHO + 1) as i64)], ahora), None);
        // Ya ha pasado, o no lo ha dicho: no es eso.
        assert_eq!((cuando(&[limite(1., 999_000)], ahora), cuando(&[limite(1., 0)], ahora)), (None, None));
        assert_eq!((cuando(&[limite(0.5, 1_003_600)], ahora), cuando(&[], ahora)), (None, None));
    }

    #[test]
    fn se_distingue_quedarse_sin_plan_de_cualquier_otro_error() {
        for si in ["You've hit your usage limit. Try again at 3:45 PM.", "You've hit your session limit · resets 3pm", "You've hit your weekly limit"] {
            assert!(se_ha_acabado(si), "{si}");
        }
        for no in ["429 Too Many Requests", "stream disconnected", "rate limit exceeded, retrying", ""] {
            assert!(!se_ha_acabado(no), "{no}");
        }
    }
}
