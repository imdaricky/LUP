// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La clase de Mr. Lup: aprender ciberseguridad en máquinas propias o permitidas. La IA explica y la persona hace; nada
//! de aquí ataca ni ejecuta nada. En Lup no se ve.

pub mod apuntes;
pub mod chuleta;
mod dia;
pub mod elige;
pub mod explica;
pub mod laboratorio;
pub mod nota;
pub mod panel;
pub mod profe;
pub mod puerta;
pub mod repaso;
mod sitio;
mod tapa;
mod vueltas;

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, Global, Task, UpdateGlobal as _};
use serde::{Deserialize, Serialize};

use crate::edicion;
use crate::guardado::{self, Lectura};
use crate::piezas::ahora;
use dia::Dia;
pub use laboratorio::Laboratorio;
use puerta::{Pide, Puerta};
pub use sitio::{Bases, Deja, Explica, Publicar, Sitio};
pub use vueltas::Vueltas;

/// El modo de un chat que solo explica, entre los de «cuánta mano le das».
pub const MODO: &str = "clase";

/// Lo que dura un rato sin red.
pub const SIN_RED: u64 = 20 * 60;

/// Lo que se elige de la clase y se queda para la próxima vez.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Puesto {
    /// Hasta que se dice, no se abre ninguna IA.
    #[serde(deserialize_with = "guardado::si_se_conoce")]
    pub sitio: Option<Sitio>,
    /// El día que se dijo: al siguiente se pregunta otra vez, que puede ser otro.
    pub dicho: Option<Dia>,
    pub bases: Bases,
    /// Hasta cuándo se está sin red. Al volver a abrir Lup, se sigue.
    pub sin_red: u64,
    /// La persona ha parado los apuntes del terminal.
    pub sin_apuntar: bool,
    /// Dónde quiere las notas.
    pub notas: Option<PathBuf>,
    pub laboratorios: Vec<Laboratorio>,
}

impl Puesto {
    pub fn deja(&self) -> Option<Deja> {
        self.sitio.map(|sitio| sitio.deja(self.bases))
    }

    /// Los minutos que quedan sin red, si se está.
    pub fn quedan(&self) -> Option<u64> {
        let falta = self.sin_red.saturating_sub(ahora());
        (falta > 0).then(|| falta.div_ceil(60))
    }

    /// Si lo que pase en el terminal se guarda. De un examen no se guarda nada, aunque no esté parado, y sin saber dónde se
    /// está, tampoco: podría serlo.
    pub fn apunta(&self) -> bool {
        !self.sin_apuntar && self.deja().is_some_and(|deja| deja.publicar != Publicar::No)
    }

    /// Como estaba, si es de hoy. De otro día queda todo menos el sitio: seguir con el de ayer podría ser saltarse las
    /// normas del de hoy.
    fn de_hoy(self, hoy: Dia) -> Self {
        if self.dicho == Some(hoy) { self } else { Self { sitio: None, bases: Bases::default(), ..self } }
    }

    fn puerta(&self, vigila: bool) -> Puerta {
        Puerta { vigila, sitio: self.sitio, bases: self.bases, sin_red: self.sin_red }
    }
}

pub struct Clase {
    puesto: Puesto,
    /// Dónde se guarda.
    carpeta: PathBuf,
    /// Mientras se está sin red, avisa de lo que queda y de que ha acabado.
    reloj: Task<()>,
}

impl Global for Clase {}

impl Clase {
    /// Antes de abrir la ventana: así la puerta está puesta antes de que nadie pueda llamar a una IA.
    pub fn abre(sitio: &Path, cx: &mut App) {
        if !edicion::es_mr() {
            return;
        }
        let carpeta = sitio.join("clase");
        // Si no se entiende lo que había, se empieza sin sitio, que es con todo cerrado.
        let puesto = match guardado::lee_json::<Puesto>(&carpeta.join("clase.json")) {
            Lectura::Bien(puesto) => puesto.de_hoy(Dia::hoy()),
            _ => Puesto::default(),
        };
        puerta::pon(puesto.puerta(true));
        apuntes::Apuntes::abre(&carpeta, cx);
        repaso::Repaso::abre(&carpeta, cx);
        cx.set_global(Self { puesto, carpeta, reloj: Task::ready(()) });
        Self::da_cuerda(cx);
    }

    /// Dónde guarda lo suyo.
    pub fn carpeta(cx: &App) -> PathBuf {
        cx.try_global::<Self>().map(|clase| clase.carpeta.clone()).unwrap_or_default()
    }

    pub fn puesta(cx: &App) -> Puesto {
        cx.try_global::<Self>().map(|clase| clase.puesto.clone()).unwrap_or_default()
    }

    /// Cambia algo, lo guarda y se enteran todos. La puerta se cierra antes que nada.
    pub fn cambia(cx: &mut App, como: impl FnOnce(&mut Puesto)) {
        if !cx.has_global::<Self>() {
            return;
        }
        Self::update_global(cx, |clase, _| {
            como(&mut clase.puesto);
            puerta::pon(clase.puesto.puerta(true));
            guardado::escribe_json(&clase.carpeta.join("clase.json"), &clase.puesto).ok();
        });
        Self::da_cuerda(cx);
    }

    pub fn va_a(sitio: Sitio, cx: &mut App) {
        Self::cambia(cx, |puesto| {
            // Las bases son de un CTF: en el siguiente hay que mirarlas otra vez.
            if puesto.sitio != Some(sitio) {
                puesto.bases = Bases::default();
            }
            (puesto.sitio, puesto.dicho) = (Some(sitio), Some(Dia::hoy()));
        });
    }

    fn da_cuerda(cx: &mut App) {
        let sin_red = cx.global::<Self>().puesto.sin_red;
        if sin_red <= ahora() {
            return;
        }
        let reloj = cx.spawn(async move |cx| {
            loop {
                let falta = sin_red.saturating_sub(ahora());
                // Hasta el cambio de minuto, que es lo que se ve.
                let espera = if falta % 60 == 0 { falta.min(60) } else { falta % 60 };
                cx.background_executor().timer(Duration::from_millis(espera * 1_000 + 50)).await;
                // Con decir que ha cambiado basta: cada uno mira lo que queda.
                cx.update(|cx| Self::update_global(cx, |_, _| {}));
                if sin_red <= ahora() {
                    return;
                }
            }
        });
        Self::update_global(cx, |clase, _| clase.reloj = reloj);
    }
}

/// Por qué no se puede abrir aquí esa IA, si no se puede.
pub fn no_deja(pide: Pide) -> Option<String> {
    puerta::cierra(pide)
}

/// Lo que se le pide a la IA con ese modo.
pub fn pide(modo: &str) -> Pide {
    if modo == MODO { Pide::Explica } else { Pide::Manos }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_no_se_entiende_deja_la_puerta_cerrada() {
        let de_otra: Puesto = serde_json::from_str(r#"{"sitio":"Marte","sin_apuntar":true}"#).unwrap();
        assert!(de_otra.sitio.is_none() && de_otra.sin_apuntar);
        assert!(de_otra.puerta(true).cierra(Pide::Explica, 0).is_some());
        assert_eq!(serde_json::from_str::<Puesto>("{}").unwrap(), Puesto::default());
    }

    #[test]
    fn de_un_examen_no_se_apunta_nada() {
        let en = |sitio| Puesto { sitio, ..Puesto::default() };
        assert!(en(Some(Sitio::Mia)).apunta() && en(Some(Sitio::HackTheBox)).apunta());
        assert!(!en(Some(Sitio::Examen)).apunta() && !en(None).apunta());
        assert!(!Puesto { sin_apuntar: true, ..en(Some(Sitio::Mia)) }.apunta());
    }

    #[test]
    fn cada_dia_se_dice_donde_se_esta() {
        let ayer = Puesto { sitio: Some(Sitio::Mia), dicho: Some(Dia(10)), sin_apuntar: true, ..Puesto::default() };
        assert_eq!(ayer.clone().de_hoy(Dia(10)), ayer);
        let hoy = ayer.de_hoy(Dia(11));
        assert!(hoy.sitio.is_none() && hoy.sin_apuntar && hoy.puerta(true).cierra(Pide::Explica, 0).is_some());
    }

    #[test]
    fn un_chat_que_explica_no_es_de_los_que_tocan() {
        assert_eq!((pide(MODO), pide("default"), pide("")), (Pide::Explica, Pide::Manos, Pide::Manos));
    }
}
