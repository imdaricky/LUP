// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las filas de la lista de cambios: cada archivo, sus trozos, sus líneas y los comentarios que van entre ellas.
//!
//! La lista solo dibuja lo que se ve, así que un cambio enorme no cuesta más que uno pequeño. Al volver a mirar lo que
//! hay, se cambian solo las filas que son otras: lo que se está leyendo no se mueve de su sitio.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use super::comentarios::Comentario;
use super::leer::Parche;
use crate::idioma::di;
use crate::repo::Tocado;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fila {
    /// Un letrero encima de varios archivos.
    Grupo(&'static str),
    Archivo(usize),
    /// Lo que se dice de un archivo cuando no hay líneas que enseñar.
    Dicho(usize, String),
    Trozo(usize, usize),
    Linea(usize, usize, usize),
    Comentario(u64),
    /// Donde se está escribiendo uno.
    Escribe,
    /// El aire de debajo de un archivo abierto.
    Fin(usize),
}

/// Un archivo de la lista, con lo que hace falta para sacar sus filas.
pub struct Uno<'a> {
    pub tocado: &'a Tocado,
    /// El letrero que lleva encima, si empieza un grupo.
    pub grupo: Option<&'static str>,
    pub abierto: bool,
    /// `None`: aún se está leyendo.
    pub parche: Option<&'a Rc<Parche>>,
}

pub const SIN_ARCHIVO: &str = "Comentarios de archivos que no salen aquí";

/// `escribe` es el que se está escribiendo: si ya estaba, va en su lugar. De los archivos que no salen, solo se enseñan
/// los que están sin mandar: los demás ya han servido.
pub fn arma(archivos: &[Uno], comentarios: &[Comentario], escribe: Option<&Comentario>) -> Vec<Fila> {
    let mut filas = vec![];
    let fila_de = |uno: &Comentario| match escribe {
        Some(escribe) if uno.numero == escribe.numero => Fila::Escribe,
        _ => Fila::Comentario(uno.numero),
    };
    // El nuevo aún no está entre los demás.
    let nuevo = escribe.filter(|escribe| !comentarios.iter().any(|uno| uno.numero == escribe.numero));
    let todos: Vec<&Comentario> = comentarios.iter().chain(nuevo).collect();
    for (ix, uno) in archivos.iter().enumerate() {
        filas.extend(uno.grupo.map(Fila::Grupo));
        filas.push(Fila::Archivo(ix));
        if !uno.abierto {
            continue;
        }
        let suyos = || todos.iter().filter(|comentario| comentario.ruta == uno.tocado.ruta);
        let Some(parche) = uno.parche else {
            filas.extend([Fila::Dicho(ix, String::new()), Fila::Fin(ix)]);
            continue;
        };
        let sitios: Vec<_> = suyos().map(|comentario| (comentario.sitio(&parche.trozos), fila_de(comentario))).collect();
        filas.extend(parche.sin_lineas.iter().map(|porque| Fila::Dicho(ix, porque.clone())));
        // Los de líneas que ya no se ven, al principio.
        filas.extend(sitios.iter().filter(|(sitio, _)| sitio.is_none()).map(|(_, fila)| fila.clone()));
        for (cual, trozo) in parche.trozos.iter().enumerate() {
            filas.push(Fila::Trozo(ix, cual));
            for linea in 0..trozo.lineas.len() {
                filas.push(Fila::Linea(ix, cual, linea));
                let aqui = sitios.iter().filter(|(sitio, _)| sitio.is_some_and(|s| (s.trozo, s.linea) == (cual, linea)));
                filas.extend(aqui.map(|(_, fila)| fila.clone()));
            }
        }
        filas.push(Fila::Fin(ix));
    }
    let falta = |uno: &&&Comentario| uno.mandado.is_none() && !archivos.iter().any(|archivo| archivo.tocado.ruta == uno.ruta);
    let sueltos = todos.iter().filter(falta);
    let sueltos: Vec<Fila> = sueltos.map(|uno| fila_de(uno)).collect();
    if !sueltos.is_empty() {
        filas.push(Fila::Grupo(di(SIN_ARCHIVO)));
        filas.extend(sueltos);
    }
    filas
}

/// Por lo que se reconoce una fila aunque cambie de número: lo que dice.
pub fn llaves(filas: &[Fila], archivos: &[Uno]) -> Vec<u64> {
    let llave = |fila: &Fila| {
        let mut suma = DefaultHasher::new();
        std::mem::discriminant(fila).hash(&mut suma);
        let mut del_archivo = |ix: usize| {
            archivos[ix].tocado.ruta.hash(&mut suma);
        };
        match fila {
            Fila::Grupo(letrero) => letrero.hash(&mut suma),
            Fila::Archivo(ix) | Fila::Fin(ix) => del_archivo(*ix),
            Fila::Dicho(ix, dicho) => {
                del_archivo(*ix);
                dicho.hash(&mut suma);
            }
            Fila::Trozo(ix, trozo) => {
                del_archivo(*ix);
                if let Some(parche) = archivos[*ix].parche {
                    parche.trozos[*trozo].lineas.iter().for_each(|linea| linea.texto.hash(&mut suma));
                }
            }
            Fila::Linea(ix, trozo, linea) => {
                del_archivo(*ix);
                if let Some(parche) = archivos[*ix].parche {
                    let linea = &parche.trozos[*trozo].lineas[*linea];
                    (linea.signo as u8, &linea.texto).hash(&mut suma);
                }
            }
            Fila::Comentario(numero) => numero.hash(&mut suma),
            Fila::Escribe => {}
        }
        suma.finish()
    };
    filas.iter().map(llave).collect()
}

/// Cuáles de las de antes se van y cuántas entran en su sitio. `None`: son las mismas.
pub fn cambian(antes: &[u64], ahora: &[u64]) -> Option<(Range<usize>, usize)> {
    let cabeza = antes.iter().zip(ahora).take_while(|(una, otra)| una == otra).count();
    let (a, b) = (&antes[cabeza..], &ahora[cabeza..]);
    let cola = a.iter().rev().zip(b.iter().rev()).take_while(|(una, otra)| una == otra).count();
    let (quita, pone) = (a.len() - cola, b.len() - cola);
    (quita + pone > 0).then_some((cabeza..cabeza + quita, pone))
}

/// Dónde ha ido a parar la que estaba arriba del todo. Si ella ya no está, vale la primera de debajo que siga.
pub fn sigue(antes: &[u64], ahora: &[u64], arriba: usize) -> Option<usize> {
    const MIRA: usize = 60;
    antes.iter().enumerate().skip(arriba).take(MIRA).find_map(|(ix, llave)| {
        let iguales = ahora.iter().enumerate().filter(|(_, otra)| *otra == llave).map(|(donde, _)| donde);
        let cerca = iguales.min_by_key(|donde| donde.abs_diff(ix))?;
        Some(cerca.saturating_sub(ix - arriba))
    })
}

/// El trozo siguiente a una fila, o el anterior. Se para también en un archivo cerrado que no se haya dado por visto,
/// para abrirlo.
pub fn siguiente(filas: &[Fila], desde: Option<usize>, abajo: bool, por_abrir: impl Fn(usize) -> bool) -> Option<usize> {
    let vale = |ix: &usize| match &filas[*ix] {
        Fila::Trozo(..) => true,
        Fila::Archivo(archivo) => por_abrir(*archivo),
        _ => false,
    };
    match (abajo, desde) {
        (true, None) => (0..filas.len()).find(vale),
        (true, Some(desde)) => (desde + 1..filas.len()).find(vale),
        (false, None) => None,
        (false, Some(desde)) => (0..desde.min(filas.len())).rev().find(vale),
    }
}

/// De qué archivo es una fila: el último que haya empezado por encima.
pub fn su_archivo(filas: &[Fila], ix: usize) -> Option<usize> {
    let hasta = (ix + 1).min(filas.len());
    filas[..hasta].iter().rev().find_map(|fila| match fila {
        Fila::Archivo(archivo) => Some(Some(*archivo)),
        Fila::Grupo(_) => Some(None),
        _ => None,
    })?
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;
    use std::rc::Rc;

    use super::{Fila, SIN_ARCHIVO, Uno, arma, cambian, llaves, siguiente, sigue, su_archivo};
    use crate::cambios::comentarios::Comentario;
    use crate::cambios::leer::Parche;
    use crate::cambios::parche::{Trozo, lee};
    use crate::repo::pruebas::tocado;
    use crate::repo::{Estado, Tocado};

    const PARCHE: &str = "@@ -1,2 +1,2 @@\n uno\n-dos\n+tres\n@@ -9,1 +9,2 @@\n nueve\n+diez\n";

    fn parche(texto: &str) -> Rc<Parche> {
        let trozos = lee(texto.as_bytes());
        let preparados = vec![None; trozos.len()];
        Rc::new(Parche::con(trozos, preparados, 0))
    }

    fn sobre(ruta: &str, trozo: &Trozo, linea: usize, numero: u64) -> Comentario {
        Comentario { numero, ..Comentario::sobre(Path::new("x"), ruta, trozo, linea..=linea, "ojo".into()) }
    }

    fn uno<'a>(tocado: &'a Tocado, parche: Option<&'a Rc<Parche>>) -> Uno<'a> {
        Uno { tocado, grupo: None, abierto: parche.is_some(), parche }
    }

    #[test]
    fn cada_comentario_va_debajo_de_su_linea() {
        let (a, b, suyo) = (tocado("a.js", Estado::Cambiado), tocado("b.js", Estado::Nuevo), parche(PARCHE));
        let trozos = lee(PARCHE.as_bytes());
        let otro = lee(b"@@ -40,1 +40,1 @@\n-ya\n+no\n");
        let mandado = Comentario { mandado: Some(1), ..sobre("c.js", &trozos[0], 0, 4) };
        let comentarios =
            [sobre("a.js", &trozos[0], 1, 1), sobre("a.js", &otro[0], 0, 2), sobre("c.js", &trozos[0], 0, 3), mandado];
        let escribe = sobre("a.js", &trozos[1], 1, 0);
        let archivos = [uno(&a, Some(&suyo)), uno(&b, None)];
        let filas = arma(&archivos, &comentarios, Some(&escribe));
        assert_eq!(filas, [
            Fila::Archivo(0),
            Fila::Comentario(2),
            Fila::Trozo(0, 0),
            Fila::Linea(0, 0, 0),
            Fila::Linea(0, 0, 1),
            Fila::Comentario(1),
            Fila::Linea(0, 0, 2),
            Fila::Trozo(0, 1),
            Fila::Linea(0, 1, 0),
            Fila::Linea(0, 1, 1),
            Fila::Escribe,
            Fila::Fin(0),
            Fila::Archivo(1),
            Fila::Grupo(SIN_ARCHIVO),
            Fila::Comentario(3),
        ]);
        // Al cambiar uno que ya estaba, el cuadro va en su lugar.
        let filas = arma(&archivos, &comentarios, Some(&comentarios[0]));
        assert_eq!(filas[5], Fila::Escribe);
        assert_eq!(filas.iter().filter(|fila| **fila == Fila::Escribe).count(), 1);
        assert_eq!((su_archivo(&filas, 5), su_archivo(&filas, 0), su_archivo(&filas, filas.len() - 1)), (Some(0), Some(0), None));
    }

    #[test]
    fn al_volver_a_mirar_solo_cambian_las_filas_que_son_otras() {
        let a = tocado("a.js", Estado::Cambiado);
        let filas = |texto: &str| {
            let suyo = parche(texto);
            let archivos = [uno(&a, Some(&suyo))];
            llaves(&arma(&archivos, &[], None), &archivos)
        };
        let antes = filas(PARCHE);
        assert_eq!(cambian(&antes, &filas(PARCHE)), None);
        // Lo mismo tres líneas más abajo sigue siendo lo mismo.
        assert_eq!(cambian(&antes, &filas(&PARCHE.replace("+9,2", "+12,2"))), None);
        let ahora = filas("@@ -0,0 +1,1 @@\n+cero\n@@ -1,2 +2,2 @@\n uno\n-dos\n+tres\n@@ -9,1 +10,2 @@\n nueve\n+diez\n");
        assert_eq!(cambian(&antes, &ahora), Some((1..1, 2)));
        // La que estaba arriba sigue arriba, aunque haya más por encima.
        assert_eq!(sigue(&antes, &ahora, 6), Some(8));
        assert_eq!(sigue(&antes, &ahora, 0), Some(0));
    }

    #[test]
    fn si_la_de_arriba_ya_no_esta_vale_la_de_debajo() {
        assert_eq!(sigue(&[1, 2, 3, 4], &[9, 9, 1, 3, 4], 1), Some(2));
        assert_eq!(sigue(&[1, 2], &[3], 0), None);
        // Con varias iguales, la más cercana a donde estaba.
        assert_eq!(sigue(&[7, 1, 7, 2, 7], &[7, 1, 7, 2, 7], 2), Some(2));
    }

    #[test]
    fn se_pasa_de_un_trozo_a_otro_y_se_entra_en_los_cerrados() {
        let filas = [
            Fila::Archivo(0),
            Fila::Trozo(0, 0),
            Fila::Linea(0, 0, 0),
            Fila::Archivo(1),
            Fila::Archivo(2),
            Fila::Trozo(2, 0),
        ];
        let por_abrir = |archivo| archivo == 1;
        assert_eq!(siguiente(&filas, None, true, por_abrir), Some(1));
        assert_eq!(siguiente(&filas, Some(1), true, por_abrir), Some(3));
        assert_eq!(siguiente(&filas, Some(1), true, |_| false), Some(5));
        assert_eq!(siguiente(&filas, Some(5), true, por_abrir), None);
        assert_eq!(siguiente(&filas, Some(5), false, por_abrir), Some(3));
        assert_eq!(siguiente(&filas, Some(3), false, por_abrir), Some(1));
        assert_eq!(siguiente(&filas, None, false, por_abrir), None);
    }
}
