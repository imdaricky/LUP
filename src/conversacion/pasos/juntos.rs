// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los pasos seguidos que se parecen: doce lecturas son una sola línea, que se abre. El que está haciendo ahora sí se ve,
//! debajo de esa línea, y al pasar a otra cosa se pliega.

use crate::charla::{Paso, Pieza};
use crate::motor::herramienta::{Clase, describe};
use crate::motor::texto;

use super::imagen::es_imagen;
use super::leido::sitio_de;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Familia {
    /// Leer y buscar en los archivos: casi siempre va mezclado.
    Mira,
    Internet,
    Ordenes,
}

impl Familia {
    fn de(paso: &Paso) -> Option<Self> {
        match describe(&paso.nombre, &paso.entrada).clase {
            // Una imagen se quiere ver, no contar.
            Clase::Lectura if es_imagen(texto(&paso.entrada, "file_path")) => None,
            Clase::Lectura | Clase::Busqueda => Some(Self::Mira),
            Clase::Web => Some(Self::Internet),
            Clase::Orden => Some(Self::Ordenes),
            _ => None,
        }
    }

    /// A partir de cuántos se juntan. Lo que contesta una orden importa más que lo que pone en un archivo.
    fn desde(self) -> usize {
        match self {
            Self::Mira => 2,
            Self::Internet | Self::Ordenes => 3,
        }
    }
}

/// Unos pasos que van juntos: del primero al último, los dos incluidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tanda {
    pub familia: Familia,
    pub primero: usize,
    pub ultimo: usize,
}

/// Las tandas de lo que se ve, puestas al día solo cuando hay algo nuevo.
#[derive(Default)]
pub struct Tandas {
    /// De quién son (de un agente o de lo hablado), cuántas piezas había y cómo se llamaba la última.
    de: Option<(Option<String>, usize, String)>,
    todas: Vec<Tanda>,
}

impl Tandas {
    pub fn al_dia(&mut self, quien: Option<&str>, piezas: &[Pieza]) {
        let ultima = match piezas.last() {
            Some(Pieza::Paso(paso)) => paso.nombre.as_str(),
            _ => "",
        };
        let igual = self.de.as_ref().is_some_and(|(de, cuantas, nombre)| {
            de.as_deref() == quien && *cuantas == piezas.len() && nombre == ultima
        });
        if !igual {
            self.de = Some((quien.map(Into::into), piezas.len(), ultima.into()));
            self.todas = tandas(piezas);
        }
    }

    /// Desde qué pieza van las dos últimas: solo esas pueden cambiar al llegar algo.
    pub fn de_las_ultimas(&self) -> Option<usize> {
        self.todas.iter().rev().take(2).last().map(|tanda| tanda.primero)
    }

    /// En la que va esa pieza, si va en una.
    pub fn la_de(&self, ix: usize) -> Option<Tanda> {
        let cual = self.todas.partition_point(|tanda| tanda.ultimo < ix);
        self.todas.get(cual).copied().filter(|tanda| tanda.primero <= ix)
    }
}

/// Lo que piensa entre un paso y otro no los separa.
fn tandas(piezas: &[Pieza]) -> Vec<Tanda> {
    let mut salen = vec![];
    let mut va: Option<(Tanda, usize)> = None;
    let mut acaba = |va: &mut Option<(Tanda, usize)>| {
        if let Some((tanda, pasos)) = va.take()
            && pasos >= tanda.familia.desde()
        {
            salen.push(tanda);
        }
    };
    for (ix, pieza) in piezas.iter().enumerate() {
        let familia = match pieza {
            Pieza::Pensado { .. } => continue,
            Pieza::Paso(paso) => Familia::de(paso),
            _ => None,
        };
        match (&mut va, familia) {
            (Some((tanda, pasos)), Some(familia)) if tanda.familia == familia => {
                (tanda.ultimo, *pasos) = (ix, *pasos + 1);
            }
            _ => {
                acaba(&mut va);
                va = familia.map(|familia| (Tanda { familia, primero: ix, ultimo: ix }, 1));
            }
        }
    }
    acaba(&mut va);
    salen
}

/// «Lee 3 archivos y busca 2 veces», los nombres de cada cosa y cuántos han salido mal.
pub fn dicho(tanda: Tanda, piezas: &[Pieza]) -> (String, String, usize) {
    let pasos: Vec<&Paso> = piezas[tanda.primero..=tanda.ultimo]
        .iter()
        .filter_map(|pieza| if let Pieza::Paso(paso) = pieza { Some(paso) } else { None })
        .collect();
    let mut nombres: Vec<String> = vec![];
    let (mut unos, mut otros, mut mal) = (0, 0, 0);
    for paso in &pasos {
        let que = describe(&paso.nombre, &paso.entrada);
        mal += usize::from(paso.resultado.as_ref().is_some_and(|fin| fin.error && !fin.es_un_no()));
        let busca = que.clase == Clase::Busqueda || paso.nombre == "WebSearch";
        let nombre = match que.clase {
            Clase::Web if !busca => sitio_de(&que.objeto).unwrap_or(que.objeto),
            _ if busca => format!("«{}»", que.objeto),
            _ => que.objeto,
        };
        // El mismo archivo leído a trozos es un archivo.
        let nuevo = !nombres.contains(&nombre);
        if busca || que.clase == Clase::Orden {
            otros += 1;
        } else if nuevo {
            unos += 1;
        }
        if nuevo && !nombre.trim_matches(['«', '»']).is_empty() {
            nombres.push(nombre);
        }
    }
    let veces = |cuantas: usize| if cuantas == 1 { "una vez".to_string() } else { format!("{cuantas} veces") };
    let cuantos = |cuantos: usize, uno: &str, varios: &str| if cuantos == 1 { uno.to_string() } else { format!("{cuantos} {varios}") };
    let dicho = match (tanda.familia, unos, otros) {
        (Familia::Ordenes, ..) => format!("Ejecuta {otros} órdenes"),
        (Familia::Mira, unos, 0) => format!("Lee {}", cuantos(unos, "un archivo", "archivos")),
        (Familia::Mira, 0, otros) => format!("Busca {}", veces(otros)),
        (Familia::Mira, unos, otros) => format!("Lee {} y busca {}", cuantos(unos, "un archivo", "archivos"), veces(otros)),
        (Familia::Internet, unos, 0) => format!("Abre {}", cuantos(unos, "una página", "páginas")),
        (Familia::Internet, 0, otros) => format!("Busca {} en internet", veces(otros)),
        (Familia::Internet, unos, otros) => {
            format!("Busca {} en internet y abre {}", veces(otros), cuantos(unos, "una página", "páginas"))
        }
    };
    (dicho, nombres.join(", "), mal)
}

#[cfg(test)]
mod pruebas {
    use serde_json::{Value, json};

    use super::*;
    use crate::charla::Fin;

    fn paso(nombre: &str, entrada: Value) -> Pieza {
        Pieza::Paso(Paso { id: nombre.into(), nombre: nombre.into(), entrada, resultado: None, ayudante: vec![] })
    }

    fn lee(ruta: &str) -> Pieza {
        paso("Read", json!({"file_path": ruta}))
    }

    fn orden(que: &str) -> Pieza {
        paso("Bash", json!({"command": que}))
    }

    fn piensa() -> Pieza {
        Pieza::Pensado { texto: String::new(), acabado: true }
    }

    fn dice() -> Pieza {
        Pieza::Respuesta { texto: "Voy".into(), acabada: true }
    }

    fn ve(piezas: &[Pieza]) -> Vec<(usize, usize)> {
        tandas(piezas).iter().map(|tanda| (tanda.primero, tanda.ultimo)).collect()
    }

    #[test]
    fn las_lecturas_seguidas_van_juntas_aunque_piense_en_medio() {
        assert_eq!(ve(&[lee("a.rs"), piensa(), paso("Grep", json!({"pattern": "x"})), lee("b.rs"), piensa(), dice()]), [(0, 3)]);
        assert_eq!(ve(&[lee("a.rs"), dice(), lee("b.rs")]), []);
        assert_eq!(ve(&[dice(), orden("a"), orden("b"), lee("a"), lee("b"), lee("c")]), [(3, 5)]);
        assert_eq!(ve(&[orden("a"), orden("b"), orden("c")]), [(0, 2)]);
    }

    #[test]
    fn una_imagen_y_un_cambio_se_ven_siempre() {
        assert_eq!(ve(&[lee("a.rs"), lee("pan.png"), lee("b.rs")]), []);
        let cambia = || paso("Edit", json!({"file_path": "a.rs", "old_string": "a", "new_string": "b"}));
        assert_eq!(ve(&[cambia(), cambia(), cambia(), cambia()]), []);
    }

    #[test]
    fn la_linea_dice_cuantas_cosas_y_cuales() {
        let de = |piezas: &[Pieza]| dicho(tandas(piezas)[0], piezas);
        let busca = |que: &str| paso("Grep", json!({"pattern": que}));
        assert_eq!(de(&[lee("x/a.rs"), lee("b.rs"), lee("x/a.rs")]), ("Lee 2 archivos".into(), "a.rs, b.rs".into(), 0));
        assert_eq!(de(&[lee("a.rs"), busca("pan"), busca("sal")]).0, "Lee un archivo y busca 2 veces");
        let red = [paso("WebSearch", json!({"query": "pan"})), paso("WebFetch", json!({"url": "https://a.es/x"})), paso("WebFetch", json!({"url": "https://b.es"}))];
        assert_eq!(de(&red), ("Busca una vez en internet y abre 2 páginas".into(), "«pan», a.es, b.es".into(), 0));
        let mut ordenes = [orden("uno"), orden("dos"), orden("tres")];
        if let Pieza::Paso(paso) = &mut ordenes[1] {
            paso.resultado = Some(Fin { texto: "Exit code 1".into(), error: true });
        }
        assert_eq!(de(&ordenes), ("Ejecuta 3 órdenes".into(), "uno, dos, tres".into(), 1));
    }

    #[test]
    fn se_sabe_en_cual_va_cada_una_y_se_pone_al_dia_sola() {
        let mut todas = Tandas::default();
        let mut piezas = vec![dice(), lee("a"), lee("b"), dice()];
        todas.al_dia(None, &piezas);
        assert_eq!([0, 1, 2, 3].map(|ix| todas.la_de(ix).map(|tanda| tanda.primero)), [None, Some(1), Some(1), None]);
        piezas.extend([lee("c"), lee("d")]);
        todas.al_dia(None, &piezas);
        assert_eq!(todas.la_de(5).map(|tanda| (tanda.primero, tanda.ultimo)), Some((4, 5)));
        // Lo de un agente es otra lista, aunque tenga las mismas piezas.
        todas.al_dia(Some("a"), &[dice(), dice(), dice(), dice(), dice(), dice()]);
        assert_eq!(todas.la_de(5), None);
    }
}
