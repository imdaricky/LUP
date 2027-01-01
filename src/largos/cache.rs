// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que la IA no ha tenido que leer de cero. Con cada mensaje vuelve a leer la conversación entera; si la última vez
//! fue hace poco, casi todo lo tiene aún guardado y le cuesta una décima parte. Solo lo dicen algunas.

use std::time::Duration;

use serde_json::Value;

use crate::ias::Ia;

/// Si guarda lo leído pero no dice cuánto le dura.
const LO_CORRIENTE: Duration = Duration::from_secs(5 * 60);
const LA_DE_CODEX: Duration = Duration::from_secs(10 * 60);
const UNA_HORA: Duration = Duration::from_secs(60 * 60);

/// De lo que ha leído, cuánto tenía ya.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cache {
    tenia: u64,
    todo: u64,
    /// Cuánto le dura lo que acaba de guardar, si lo dice.
    dura: Option<Duration>,
}

impl Cache {
    /// Sin haber leído nada no hay nada que decir.
    fn nueva(tenia: u64, todo: u64, dura: Option<Duration>) -> Option<Self> {
        (todo > 0).then_some(Self { tenia: tenia.min(todo), todo, dura })
    }

    /// Lo que dice Claude en cada respuesta: lo leído sin más, lo que ha guardado y lo que ya tenía van por separado.
    pub fn de_claude(gasto: &Value) -> Option<Self> {
        let cuanto = |cual: &str| gasto[cual].as_u64();
        let tenia = cuanto("cache_read_input_tokens")?;
        let todo = tenia + cuanto("cache_creation_input_tokens").unwrap_or(0) + cuanto("input_tokens").unwrap_or(0);
        let ha_guardado = |cual: &str| gasto["cache_creation"][cual].as_u64().is_some_and(|cuanto| cuanto > 0);
        let dura = if ha_guardado("ephemeral_1h_input_tokens") {
            Some(UNA_HORA)
        } else {
            ha_guardado("ephemeral_5m_input_tokens").then_some(LO_CORRIENTE)
        };
        Self::nueva(tenia, todo, dura)
    }

    /// Codex dice todo lo que ha leído y, de eso, lo que ya tenía.
    pub fn de_codex(ultima: &Value) -> Option<Self> {
        Self::nueva(ultima["cachedInputTokens"].as_u64()?, ultima["inputTokens"].as_u64()?, None)
    }

    /// Las de la lengua común lo dicen, si lo dicen, al acabar el turno. Unas cuentan lo que ya tenían dentro de lo leído
    /// y otras aparte: con el total se sabe.
    pub fn de_la_comun(gasto: &Value) -> Option<Self> {
        let cuanto = |cual: &str| gasto[cual].as_u64().unwrap_or(0);
        let tenia = gasto["cachedReadTokens"].as_u64()?;
        let sin_lo_escrito = cuanto("totalTokens").saturating_sub(cuanto("outputTokens") + cuanto("thoughtTokens"));
        Self::nueva(tenia, sin_lo_escrito.max(cuanto("inputTokens")).max(tenia), None)
    }

    /// En un turno lee muchas veces: se cuentan todas. Lo que dura es lo último que haya dicho.
    pub fn con(self, otra: Self) -> Self {
        Self { tenia: self.tenia + otra.tenia, todo: self.todo + otra.todo, dura: otra.dura.or(self.dura) }
    }

    /// Empieza otro turno: de este solo queda lo que le dura.
    pub fn y_luego(self, otra: Self) -> Self {
        Self { dura: otra.dura.or(self.dura), ..otra }
    }

    /// Hacia abajo: un 100 % solo es si no ha leído nada nuevo.
    pub fn tanto(&self) -> u64 {
        (self.tenia * 100).checked_div(self.todo).unwrap_or(0)
    }
}

/// Cuánto le dura lo que ha leído. `None` es que no se sabe ni si lo guarda.
pub fn cuanto_dura(ia: Ia, dicho: Option<Cache>) -> Option<Duration> {
    match (ia, dicho) {
        (Ia::Claude, dicho) => Some(dicho.and_then(|cache| cache.dura).unwrap_or(LO_CORRIENTE)),
        (Ia::Codex, _) => Some(LA_DE_CODEX),
        (_, dicho) => dicho.map(|cache| cache.dura.unwrap_or(LO_CORRIENTE)),
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::*;

    #[test]
    fn claude_dice_lo_que_ya_tenia_y_cuanto_le_dura() {
        let gasto = json!({"input_tokens": 2, "cache_creation_input_tokens": 566, "cache_read_input_tokens": 35_441, "output_tokens": 1,
            "cache_creation": {"ephemeral_5m_input_tokens": 0, "ephemeral_1h_input_tokens": 566}});
        let cache = Cache::de_claude(&gasto).unwrap();
        assert_eq!((cache.tanto(), cache.dura), (98, Some(UNA_HORA)));
        // La primera vez no tenía nada, y eso también se sabe.
        let primera = Cache::de_claude(&json!({"input_tokens": 10, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 90})).unwrap();
        assert_eq!((primera.tanto(), primera.dura), (0, None));
        // Entre las dos, lo de todo el turno; y de lo que dura se queda con lo último que se sabe.
        assert_eq!((cache.con(primera).tanto(), cache.con(primera).dura), (98, Some(UNA_HORA)));
    }

    #[test]
    fn si_no_lo_dice_no_se_inventa() {
        for gasto in [json!(null), json!({"input_tokens": 30_000, "output_tokens": 10}), json!({"cache_read_input_tokens": 0})] {
            assert_eq!(Cache::de_claude(&gasto), None, "{gasto}");
        }
        assert_eq!(Cache::de_codex(&json!({"inputTokens": 100})), None);
        assert_eq!(Cache::de_la_comun(&json!({"inputTokens": 100, "totalTokens": 120})), None);
        assert_eq!(cuanto_dura(Ia::OpenCode, None), None);
    }

    #[test]
    fn cada_una_lo_cuenta_a_su_manera() {
        let codex = json!({"totalTokens": 1_100, "inputTokens": 1_000, "cachedInputTokens": 930, "outputTokens": 100});
        assert_eq!(Cache::de_codex(&codex).unwrap().tanto(), 93);
        // Lo que ya tenía, aparte de lo leído o dentro.
        let aparte = json!({"totalTokens": 1_100, "inputTokens": 70, "cachedReadTokens": 930, "outputTokens": 60, "thoughtTokens": 40});
        let dentro = json!({"totalTokens": 1_100, "inputTokens": 1_000, "cachedReadTokens": 930, "outputTokens": 100});
        for gasto in [aparte, dentro] {
            assert_eq!(Cache::de_la_comun(&gasto).unwrap().tanto(), 93, "{gasto}");
        }
    }
}
