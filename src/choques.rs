// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Antes de juntar una copia con la carpeta de verdad: qué otros chats han tocado los mismos archivos.
//!
//! Que los toquen los dos no quiere decir que choquen. Eso lo dice git al juntarlos, y entonces no se mueve nada.

use std::collections::BTreeSet;

use crate::cambios::Turno;
use crate::copias::{self, Copia};
use crate::repo::{self, Tocado};

/// Otro chat, y los archivos que ha tocado también esta copia.
#[derive(Debug, Clone, PartialEq)]
pub struct Choque {
    pub chat: String,
    pub archivos: Vec<String>,
}

/// Con quién se puede pisar: una copia que aún no se ha juntado, o un chat que trabaja en la carpeta de verdad.
pub enum Otro {
    EnSuCopia(Box<Copia>),
    EnLaCarpeta(Box<Turno>),
}

/// Lee de los discos y pregunta a git: va fuera del hilo de la pantalla.
pub fn busca(copia: &Copia, otros: Vec<(String, Otro)>) -> Vec<Choque> {
    let Ok(suya) = copias::mira(copia) else { return vec![] };
    let suyas = rutas(&suya.foto.tocados);
    // Lo que ya está guardado en git no es de nadie en especial.
    let sin_guardar = repo::mira(&copia.proyecto).map(|foto| foto.tocados).unwrap_or_default();
    let choques = otros.into_iter().filter_map(|(chat, otro)| {
        let tocados = match otro {
            Otro::EnSuCopia(otra) => copias::mira(&otra).map(|comparada| comparada.foto.tocados).unwrap_or_default(),
            Otro::EnLaCarpeta(turno) => sin_guardar.iter().filter(|tocado| turno.es_suyo(tocado)).cloned().collect(),
        };
        let archivos: Vec<String> = rutas(&tocados).intersection(&suyas).cloned().collect();
        (!archivos.is_empty()).then_some(Choque { chat, archivos })
    });
    choques.collect()
}

/// Con los nombres de antes también: cambiar uno de sitio es tocarlo en los dos.
fn rutas(tocados: &[Tocado]) -> BTreeSet<String> {
    tocados.iter().flat_map(|tocado| std::iter::once(&tocado.ruta).chain(&tocado.antes)).cloned().collect()
}

#[cfg(test)]
mod pruebas {
    use super::{Choque, rutas};
    use crate::repo::Estado;
    use crate::repo::pruebas::tocado;

    #[test]
    fn solo_cuenta_lo_que_han_tocado_los_dos() {
        let (uno, otro) = ([tocado("carta.md", Estado::Cambiado), tocado("web/a.js", Estado::Nuevo)], [tocado("carta.md", Estado::Borrado)]);
        let comunes: Vec<String> = rutas(&uno).intersection(&rutas(&otro)).cloned().collect();
        assert_eq!(Choque { chat: "x".into(), archivos: comunes }.archivos, ["carta.md"]);
    }
}
