// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una clave de pago, que no se deja imprimir: ni en un error, ni en un registro, ni por descuido.

use std::fmt;
use crate::idioma::t;

/// Lo que se enseña de ella para reconocerla.
const SE_VEN: usize = 4;
/// Con menos letras que esto, enseñar cuatro sería enseñar demasiado.
const CORTA: usize = 12;

#[derive(Clone, PartialEq, Eq)]
pub struct Clave(String);

impl Clave {
    /// Sin los espacios y saltos de línea que se cuelan al pegarla. `None` si no queda nada, o si lleva dentro algo que
    /// no puede ir en una petición: con un salto de línea en medio se podría colar otra cabecera.
    pub fn nueva(escrita: &str) -> Option<Self> {
        let limpia = escrita.trim();
        let vale = !limpia.is_empty() && limpia.bytes().all(|letra| letra.is_ascii_graphic());
        vale.then(|| Self(limpia.to_string()))
    }

    /// La clave entera. Solo para dársela a quien la usa.
    pub fn entera(&self) -> &str {
        &self.0
    }

    /// «••••1234».
    pub fn tapada(&self) -> String {
        if self.0.len() < CORTA {
            return "••••".into();
        }
        format!("••••{}", &self.0[self.0.len() - SE_VEN..])
    }
}

impl fmt::Debug for Clave {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(t!("«clave tapada»"))
    }
}

impl Drop for Clave {
    /// Que no se quede escrita en la memoria del ordenador cuando ya no hace falta.
    fn drop(&mut self) {
        // SAFETY: son sus propios bytes, y poner ceros deja un texto que sigue siendo válido.
        for letra in unsafe { self.0.as_bytes_mut() } {
            // SAFETY: `letra` es un byte suyo, y así el compilador no se salta la escritura.
            unsafe { std::ptr::write_volatile(letra, 0) };
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::Clave;

    #[test]
    fn al_imprimirla_no_se_lee_nada_de_ella() {
        let clave = Clave::nueva("sk-inventada-de-prueba-9876").unwrap();
        let dentro_de_algo = format!("{:?} {:#?}", clave, vec![Some(clave.clone())]);
        assert!(!dentro_de_algo.contains("9876") && !dentro_de_algo.contains("sk-"), "{dentro_de_algo}");
        assert_eq!(clave.tapada(), "••••9876");
    }

    #[test]
    fn de_una_corta_no_se_ensena_ni_el_final() {
        assert_eq!(Clave::nueva("corta123").unwrap().tapada(), "••••");
    }

    #[test]
    fn se_limpia_al_pegarla_y_no_deja_pasar_nada_raro() {
        assert_eq!(Clave::nueva("  sk-uno \r\n").unwrap().entera(), "sk-uno");
        for mala in ["", "   ", "sk-uno\r\nX-Otra: si", "con espacio", "eñe"] {
            assert_eq!(Clave::nueva(mala), None, "{mala:?}");
        }
    }
}
