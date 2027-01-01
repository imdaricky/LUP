// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Si lo que queda del plan llega hasta que se reinicie, al ritmo que se lleva. Es una cuenta sencilla y a la vista: lo
//! gastado desde que empezó esa ventana, repartido por igual en lo que falta.

use crate::idioma::{di, en_ingles, t};
use crate::motor::Limite;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Llega {
    /// Acaba de empezar: con tan poco no se puede decir nada.
    Pronto,
    /// Llega, y al reiniciarse se habrá gastado esto, de 0 a 1.
    Si(f32),
    /// Se acaba antes, en ese momento.
    No { se_acaba: u64 },
    Acabado,
}

const HORA: u64 = 3_600;
const DIA: u64 = 24 * HORA;
/// De qué parte de la ventana para abajo es pronto.
const PRONTO: u64 = 20;
/// Desde cuánto se dice que llega justo.
const JUSTO: f32 = 0.9;

/// Nada si no se sabe cuándo se reinicia, o si ya lo ha hecho.
pub fn llega(limite: &Limite, ahora: u64) -> Option<Llega> {
    let falta = u64::try_from(limite.renueva).ok()?.checked_sub(ahora).filter(|falta| *falta > 0 && limite.dura > 0)?;
    if limite.usado >= 1. {
        return Some(Llega::Acabado);
    }
    let lleva = limite.dura.saturating_sub(falta);
    if lleva < limite.dura / PRONTO {
        return Some(Llega::Pronto);
    }
    let usado = f64::from(limite.usado.max(0.));
    let al_final = usado * limite.dura as f64 / lleva as f64;
    if al_final <= 1. {
        return Some(Llega::Si(al_final as f32));
    }
    let queda = (1. - usado) * lleva as f64 / usado;
    Some(Llega::No { se_acaba: ahora + queda.round() as u64 })
}

impl Llega {
    /// Para el lateral, en dos palabras.
    pub fn corto(self) -> &'static str {
        match self {
            Self::Pronto => "",
            Self::Si(JUSTO..) => t!("Te llega justo"),
            Self::Si(_) => t!("Te llega"),
            Self::No { .. } => t!("No te llega"),
            Self::Acabado => t!("Se ha acabado"),
        }
    }

    /// `de_aqui` pasa unos segundos a la hora de este ordenador.
    pub fn largo(self, reinicia: u64, de_aqui: impl Fn(u64) -> u64, ahora: u64) -> String {
        match self {
            Self::Pronto => t!("Aún es pronto para saber si te llega.").into(),
            Self::Si(al_final) => {
                let justo = if al_final >= JUSTO { t!(" justo") } else { "" };
                t!("A este ritmo te llega{justo}: acabarías en el {} %.", (al_final * 100.).round())
            }
            Self::No { se_acaba } => t!(
                "A este ritmo no te llega: se acaba {}, {} antes.",
                momento(de_aqui(se_acaba), de_aqui(ahora)),
                rato(reinicia.saturating_sub(se_acaba)),
            ),
            Self::Acabado => t!("Se ha acabado.").into(),
        }
    }
}

/// «hoy a las 23:40», «el jueves a las 9:00». Los dos, con la hora de aquí.
pub fn momento(cuando: u64, ahora: u64) -> String {
    // El 1 de enero de 1970 fue jueves.
    const DIAS: [&str; 7] = ["jueves", "viernes", "sábado", "domingo", "lunes", "martes", "miércoles"];
    let (dia, hoy) = (cuando / DIA, ahora / DIA);
    let (hora, minuto) = (cuando % DIA / HORA, cuando % HORA / 60);
    let a_las = match hora {
        _ if en_ingles() => format!("at {hora}:{minuto:02}"),
        1 => format!("a la 1:{minuto:02}"),
        _ => format!("a las {hora}:{minuto:02}"),
    };
    match dia.saturating_sub(hoy) {
        0 => t!("hoy {a_las}"),
        1 => t!("mañana {a_las}"),
        2..=6 => t!("el {} {a_las}", di(DIAS[(dia % 7) as usize])),
        _ => fecha(dia),
    }
}

/// «el 3 de enero», de los días que han pasado desde 1970.
pub fn fecha(dia: u64) -> String {
    const MESES: [&str; 12] = [
        "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre",
        "diciembre",
    ];
    // Los años se cuentan desde marzo: así el día de más de los bisiestos cae al final. Son 146.097 días cada 400 años.
    let resto = (dia + 719_468) % 146_097;
    let anyo = (resto - resto / 1_460 + resto / 36_524 - resto / 146_096) / 365;
    let del_anyo = resto - (365 * anyo + anyo / 4 - anyo / 100);
    let mes = (5 * del_anyo + 2) / 153;
    t!("el {} de {}", del_anyo - (153 * mes + 2) / 5 + 1, di(MESES[((mes + 2) % 12) as usize]))
}

/// «2 h 10 min», «4 días».
pub fn rato(falta: u64) -> String {
    let (horas, minutos) = (falta / HORA, falta % HORA / 60);
    match falta {
        0..HORA => format!("{} min", minutos + 1),
        _ if horas < 10 && minutos > 0 => format!("{horas} h {minutos} min"),
        _ if horas < 48 => format!("{horas} h"),
        _ => t!("{} días", falta / DIA),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const H: u64 = HORA;
    /// Domingo 27 de diciembre de 2026, a las 21:00.
    const AHORA: u64 = 1_798_405_200;

    fn limite(usado: f32, dura: u64, falta: u64) -> Limite {
        Limite { nombre: "Semana", usado, renueva: (AHORA + falta) as i64, dura }
    }

    #[test]
    fn reparte_lo_gastado_por_igual_en_lo_que_falta() {
        // Media ventana y un cuarto gastado: acabará en la mitad.
        assert_eq!(llega(&limite(0.25, 4 * H, 2 * H), AHORA), Some(Llega::Si(0.5)));
        // Media ventana y tres cuartos gastados: lo que queda da para 40 minutos.
        assert_eq!(llega(&limite(0.75, 4 * H, 2 * H), AHORA), Some(Llega::No { se_acaba: AHORA + 2_400 }));
        assert_eq!(llega(&limite(1., 4 * H, 2 * H), AHORA), Some(Llega::Acabado));
        assert_eq!(llega(&limite(0., 4 * H, 2 * H), AHORA), Some(Llega::Si(0.)));
    }

    #[test]
    fn no_dice_nada_si_no_lo_sabe_ni_se_precipita() {
        // Acabada de empezar, con un trozo gastado de golpe.
        assert_eq!(llega(&limite(0.1, 5 * H, 5 * H - 600), AHORA), Some(Llega::Pronto));
        // Su reloj y el de aquí no van iguales.
        assert_eq!(llega(&limite(0.1, 5 * H, 5 * H + 60), AHORA), Some(Llega::Pronto));
        // Ya se ha reiniciado, no se sabe cuándo lo hace o no se sabe cuánto dura.
        assert_eq!(llega(&limite(0.9, 5 * H, 0), AHORA), None);
        assert_eq!(llega(&Limite { renueva: 0, ..limite(0.9, 5 * H, H) }, AHORA), None);
        assert_eq!(llega(&limite(0.9, 0, H), AHORA), None);
    }

    #[test]
    fn lo_cuenta_como_se_habla() {
        let dice = |cual: Llega, falta: u64| cual.largo(AHORA + falta, |hora| hora, AHORA);
        assert_eq!(dice(Llega::Si(0.72), DIA), "A este ritmo te llega: acabarías en el 72 %.");
        assert_eq!(dice(Llega::Si(0.95), DIA), "A este ritmo te llega justo: acabarías en el 95 %.");
        assert_eq!(
            dice(Llega::No { se_acaba: AHORA + 2_400 }, 2 * H),
            "A este ritmo no te llega: se acaba hoy a las 21:40, 1 h 20 min antes."
        );
        assert_eq!(dice(Llega::Pronto, H), "Aún es pronto para saber si te llega.");
        assert_eq!(dice(Llega::Acabado, H), "Se ha acabado.");
        let cortos = [Llega::Si(0.5), Llega::Si(0.95), Llega::No { se_acaba: 1 }, Llega::Acabado, Llega::Pronto];
        assert_eq!(cortos.map(Llega::corto), ["Te llega", "Te llega justo", "No te llega", "Se ha acabado", ""]);
    }

    #[test]
    fn el_dia_y_la_hora_como_los_diria_alguien() {
        let en = |falta: u64| momento(AHORA + falta, AHORA);
        assert_eq!(en(40 * 60), "hoy a las 21:40");
        assert_eq!(en(4 * H + 300), "mañana a la 1:05");
        assert_eq!(en(12 * H), "mañana a las 9:00");
        assert_eq!(en(DIA + 12 * H), "el martes a las 9:00");
        assert_eq!(en(6 * DIA), "el sábado a las 21:00");
        assert_eq!(en(7 * DIA), "el 3 de enero");
    }

    #[test]
    fn lo_que_falta_con_los_minutos_cuando_importan() {
        let dichos = [30, 12 * 60, H, 2 * H + 600, 12 * H, 47 * H, 4 * DIA + 5].map(rato);
        assert_eq!(dichos, ["1 min", "13 min", "1 h", "2 h 10 min", "12 h", "47 h", "4 días"]);
    }
}
