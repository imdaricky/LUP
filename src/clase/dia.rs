// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los días, para el repaso y para el nombre de las notas: los del reloj de la persona, no los de Londres.

use serde::{Deserialize, Serialize};

use crate::idioma::{di, t};
use crate::sistema::fecha_y_hora;

/// Los que han pasado desde 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Dia(pub i64);

const MESES: [&str; 12] =
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

impl Dia {
    pub fn hoy() -> Self {
        Self::de(&fecha_y_hora()).unwrap_or(Self(0))
    }

    /// De «2027-01-31…».
    pub fn de(texto: &str) -> Option<Self> {
        let mut partes = texto.splitn(3, '-').map(|parte| parte.get(..parte.len().min(4)).unwrap_or(parte));
        let (anyo, mes) = (partes.next()?.parse::<i64>().ok()?, partes.next()?.parse::<i64>().ok()?);
        let dia = partes.next()?.get(..2)?.parse::<i64>().ok()?;
        if !(1..=12).contains(&mes) || !(1..=31).contains(&dia) {
            return None;
        }
        // Los años se cuentan desde marzo: así el día de más de los bisiestos cae al final.
        let (anyo, mes) = if mes > 2 { (anyo, mes - 3) } else { (anyo - 1, mes + 9) };
        let del_anyo = (153 * mes + 2) / 5 + dia - 1;
        Some(Self(365 * anyo + anyo.div_euclid(4) - anyo.div_euclid(100) + anyo.div_euclid(400) + del_anyo - 719_468))
    }

    fn partes(self) -> (i64, i64, i64) {
        let dias = self.0 + 719_468;
        let era = dias.div_euclid(146_097);
        let resto = dias.rem_euclid(146_097);
        let anyo = (resto - resto / 1_460 + resto / 36_524 - resto / 146_096) / 365;
        let del_anyo = resto - (365 * anyo + anyo / 4 - anyo / 100);
        let mes = (5 * del_anyo + 2) / 153;
        let dia = del_anyo - (153 * mes + 2) / 5 + 1;
        let (mes, mas) = if mes < 10 { (mes + 3, 0) } else { (mes - 9, 1) };
        (era * 400 + anyo + mas, mes, dia)
    }

    /// «2027-01-31», para el nombre de un archivo.
    pub fn corto(self) -> String {
        let (anyo, mes, dia) = self.partes();
        format!("{anyo}-{mes:02}-{dia:02}")
    }

    /// «31 de enero de 2027».
    pub fn dicho(self) -> String {
        let (anyo, mes, dia) = self.partes();
        t!("{dia} de {} de {anyo}", di(MESES[(mes - 1) as usize]))
    }
}

/// «19:45», ahora.
pub fn hora() -> String {
    let ahora = fecha_y_hora();
    let hora = ahora.rsplit('-').next().unwrap_or_default();
    format!("{}:{}", hora.get(..2).unwrap_or("00"), hora.get(2..4).unwrap_or("00"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_dias_van_y_vuelven() {
        assert_eq!(Dia::de("1970-01-01"), Some(Dia(0)));
        assert_eq!(Dia::de("2027-01-01-194512"), Some(Dia(20_819)));
        for dia in [0, 59, 11_016, 20_819, 21_243, 30_000] {
            assert_eq!(Dia::de(&Dia(dia).corto()), Some(Dia(dia)), "{}", Dia(dia).corto());
        }
        assert_eq!(Dia(20_819).dicho(), "1 de enero de 2027");
        assert_eq!(Dia(Dia::de("2028-02-28").unwrap().0 + 1).corto(), "2028-02-29");
        for no in ["", "hola", "2027-13-01", "2027-01"] {
            assert_eq!(Dia::de(no), None, "{no}");
        }
        assert!(Dia::hoy().0 > 20_000 && hora().len() == 5);
    }
}
