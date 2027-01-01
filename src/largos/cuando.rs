// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuándo conviene limpiar. También cuesta: hay que escribir la nota y volver a leer los archivos. Por eso, mientras la IA
//! tiene aún guardado lo leído y no aprieta, se espera; y no se hace dos veces seguidas.

use std::time::Duration;

/// Desde la mitad de lo que le cabe.
pub const DESDE: u8 = 50;
/// Aquí ya no se espera a nada: poco después la resumiría ella, o no le cabría más.
pub const APRIETA: u8 = 75;
/// Lo que tiene que haber crecido desde que se limpió o resumió para que limpiar otra vez sirva de algo.
const CRECE: u8 = 25;
/// Lo que se calla después de un «ahora no».
const SE_CALLA: u8 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toca {
    No,
    /// Ya va largo, pero sale más barato seguir mientras le dure lo que tiene guardado.
    Espera,
    Ya,
}

/// Lo que se recuerda de un chat para no pedirlo dos veces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Medida {
    /// Lo que llevaba recién limpiado o resumido.
    base: u8,
    /// Acaba de limpiarse o de resumirse: lo próximo que diga es eso.
    recien: bool,
    /// La persona ha dicho que ahora no: hasta aquí no se le vuelve a decir.
    no_hasta: u8,
}

impl Medida {
    pub fn lleva(&mut self, tanto: u8) {
        // Vacío aún no ha leído ni sus instrucciones.
        if self.recien && tanto > 0 {
            *self = Self { base: tanto, recien: false, no_hasta: 0 };
        }
    }

    /// Se ha limpiado, o ha resumido ella sola.
    pub fn de_nuevo(&mut self) {
        self.recien = true;
    }

    pub fn ahora_no(&mut self, tanto: u8) {
        self.no_hasta = tanto.saturating_add(SE_CALLA);
    }

    pub fn toca(&self, tanto: u8, caliente: bool) -> Toca {
        if self.recien || tanto < DESDE || tanto < self.base.saturating_add(CRECE) || tanto < self.no_hasta {
            Toca::No
        } else if caliente && tanto < APRIETA {
            Toca::Espera
        } else {
            Toca::Ya
        }
    }
}

/// Cuánto falta para que convenga limpiar sin que nadie le escriba: un poco antes de que se le olvide lo que tiene
/// guardado, que es cuando escribir la nota aún sale barato.
pub fn antes_de_enfriarse(dura: Duration, hace: Duration) -> Duration {
    (dura * 9 / 10).saturating_sub(hace)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn desde_la_mitad_y_si_no_aprieta_se_espera_a_que_se_enfrie() {
        let medida = Medida::default();
        assert_eq!([0, 49].map(|tanto| medida.toca(tanto, false)), [Toca::No, Toca::No]);
        assert_eq!([50, 74, 75, 100].map(|tanto| medida.toca(tanto, true)), [Toca::Espera, Toca::Espera, Toca::Ya, Toca::Ya]);
        assert_eq!(medida.toca(50, false), Toca::Ya);
    }

    #[test]
    fn recien_limpiado_o_resumido_no_se_hace_otra_vez() {
        let mut medida = Medida::default();
        medida.de_nuevo();
        assert_eq!(medida.toca(90, false), Toca::No, "aún no ha dicho con cuánto se ha quedado");
        medida.lleva(0);
        medida.lleva(40);
        // Con lo suyo ya va por el cuarenta: limpiar al cincuenta no quitaría casi nada.
        assert_eq!([50, 64, 65].map(|tanto| medida.toca(tanto, false)), [Toca::No, Toca::No, Toca::Ya]);
        medida.lleva(70);
        assert_eq!(medida.toca(70, false), Toca::Ya, "solo cuenta lo primero que dice");
    }

    #[test]
    fn tras_un_ahora_no_se_calla_un_rato() {
        let mut medida = Medida::default();
        medida.ahora_no(52);
        assert_eq!([52, 66, 67].map(|tanto| medida.toca(tanto, false)), [Toca::No, Toca::No, Toca::Ya]);
    }

    #[test]
    fn limpia_solo_poco_antes_de_que_se_le_olvide() {
        let minutos = |cuantos: u64| Duration::from_secs(cuantos * 60);
        assert_eq!(antes_de_enfriarse(minutos(60), Duration::ZERO), minutos(54));
        assert_eq!(antes_de_enfriarse(minutos(60), minutos(50)), minutos(4));
        assert_eq!(antes_de_enfriarse(minutos(5), minutos(9)), Duration::ZERO);
    }
}
