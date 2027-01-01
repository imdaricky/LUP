// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Con quién hace el lobo lo suyo: el Claude de la persona o un modelo de un proveedor que ha puesto con su clave.

use std::path::PathBuf;

use gpui_kit::App;

use super::{Ayuda, LOS_DE_SIEMPRE, recado};
use crate::clase;
use crate::claves::{self, Claves, Contestado, Elegido, con_coma};
use crate::cuentas::{Cuentas, Situacion};
use crate::guardado;
use crate::ias::{Ia, Instaladas};
use crate::idioma::t;
use crate::modelos;

/// Lo que hace falta para preguntarle, sin la clave: esa se lee de Windows justo al usarla.
#[derive(Debug, Clone)]
pub enum Quien {
    Claude { programa: PathBuf, modelo: String },
    Otro(Box<Elegido>),
}

impl Quien {
    /// Tarda: nunca en el hilo de la ventana.
    pub(super) fn manda(&self, encargo: &str, dice: &str) -> Result<Contestado, String> {
        // El lobo también es una IA: en un examen se calla.
        if let Some(porque) = clase::no_deja(clase::puerta::Pide::Explica) {
            return Err(porque);
        }
        match self {
            Self::Claude { programa, modelo } => {
                recado::manda(programa, &guardado::sitio().join("recados"), modelo, encargo, dice)
            }
            Self::Otro(elegido) => claves::pregunta(elegido, encargo, dice),
        }
    }
}

impl Ayuda {
    /// Con quién iría ahora. Si lo que se eligió ya no está, no se cambia por otro: ni lee los chats quien no se ha
    /// dicho, ni se gasta de donde no se esperaba.
    pub fn quien(cx: &App) -> Result<Quien, String> {
        let ayuda = Self::puesta(cx);
        let Some(elegido) = ayuda.con else {
            let claude = Instaladas::de(Ia::Claude, cx).ok_or(t!("Hace falta Claude para esto, y no está instalado."))?;
            return Ok(Quien::Claude { programa: claude.programa, modelo: ayuda.modelo });
        };
        let nombre = &elegido.proveedor.nombre;
        let puesto = Claves::de(&elegido.proveedor.id, cx).filter(|puesto| puesto.listo());
        let puesto = puesto.ok_or_else(|| t!("Tu clave de {nombre} ya no está. Ponla otra vez, o elige otro modelo en «El lobo te ayuda»."))?;
        // Si ha cambiado de precio desde que se eligió, vale el de ahora.
        let modelo = puesto.modelos.iter().find(|uno| uno.id == elegido.modelo.id).cloned().unwrap_or(elegido.modelo);
        Ok(Quien::Otro(Box::new(Elegido { proveedor: puesto.proveedor.clone(), modelo })))
    }

    pub fn se_puede(cx: &App) -> bool {
        match Self::puesta(cx).con {
            None => Cuentas::como_esta(Ia::Claude, cx) == Situacion::Lista,
            Some(_) => Self::quien(cx).is_ok(),
        }
    }

    /// Lo que se hace sin que nadie esté mirando también dice por qué no ha salido, pero una vez.
    pub fn no_ha_podido(porque: String, cx: &mut App) {
        if Self::puesta(cx).fallo.as_ref() != Some(&porque) {
            Self::cambia(cx, |ayuda| ayuda.fallo = Some(porque));
        }
    }

    /// Con qué modelo va, dicho como se habla.
    pub fn su_modelo(&self) -> String {
        if let Some(elegido) = &self.con {
            return elegido.modelo.nombre.clone();
        }
        let de_siempre = LOS_DE_SIEMPRE.iter().find(|(valor, _)| *valor == self.modelo);
        de_siempre.map_or_else(|| modelos::nombre(&self.modelo, &Default::default()), |(_, nombre)| nombre.to_string())
    }

    /// Quién va a leer lo que se le mande: «Haiku, de tu Claude».
    pub fn de_quien(&self) -> String {
        match &self.con {
            None => t!("{}, de tu Claude", self.su_modelo()),
            Some(elegido) => t!("{}, de {}", self.su_modelo(), elegido.proveedor.nombre),
        }
    }

    /// Lo que costaría algo de esas fichas, si va por uso y se sabe su precio. Casi todo es leer.
    pub(super) fn costaria(&self, fichas: u64) -> Option<String> {
        const DE_ESCRIBIR: f64 = 0.1;
        let (entra, sale) = self.con.as_ref()?.modelo.precio?;
        let por_ficha = (entra * (1. - DE_ESCRIBIR) + sale * DE_ESCRIBIR) / 1_000_000.;
        Some(dinero(fichas as f64 * por_ficha))
    }
}

/// «0,02 $». Nunca parece gratis si no lo es.
pub(super) fn dinero(dolares: f64) -> String {
    if dolares == 0. { t!("gratis").into() } else { format!("{} $", con_coma(dolares)) }
}

#[cfg(test)]
mod pruebas {
    use super::{Ayuda, Elegido, dinero};
    use crate::claves::{Proveedor, Suyo};

    fn con(precio: Option<(f64, f64)>) -> Ayuda {
        let proveedor = Proveedor::del_catalogo("openai", "OpenAI", None, None, None);
        let modelo = Suyo { id: "gpt-6-luna".into(), nombre: "GPT-6 Luna".into(), precio, no_guarda: false };
        Ayuda { con: Some(Elegido { proveedor, modelo }), ..Ayuda::default() }
    }

    #[test]
    fn se_dice_quien_lo_va_a_leer() {
        assert_eq!(Ayuda::default().de_quien(), "Haiku, de tu Claude");
        assert_eq!(Ayuda { modelo: "claude-opus-5-6".into(), ..Ayuda::default() }.su_modelo(), "Opus 5.6");
        assert_eq!(con(None).de_quien(), "GPT-6 Luna, de OpenAI");
    }

    #[test]
    fn se_dice_lo_que_costaria_solo_si_se_sabe() {
        assert_eq!(Ayuda::default().costaria(2_000), None, "con la cuenta no se paga por uso");
        assert_eq!(con(None).costaria(2_000), None);
        assert_eq!(con(Some((0.1, 0.5))).costaria(2_000).unwrap(), "menos de 0,001 $");
        assert_eq!(con(Some((5., 25.))).costaria(2_000).unwrap(), "0,014 $");
        assert_eq!(con(Some((0., 0.))).costaria(2_000).unwrap(), "gratis");
        assert_eq!(dinero(1.5), "1,50 $");
    }

    #[test]
    fn lo_elegido_se_guarda_y_vuelve_igual() {
        let ayuda = con(Some((0.1, 0.5)));
        let vuelve: Ayuda = serde_json::from_str(&serde_json::to_string(&ayuda).unwrap()).unwrap();
        assert_eq!(vuelve, ayuda);
    }
}
