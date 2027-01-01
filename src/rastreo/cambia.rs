// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cambiar en muchos archivos de una vez lo que se ha encontrado, y poder volver atrás.
//!
//! Aquí un fallo estropea el trabajo de alguien. Por eso un archivo solo se toca si pone lo mismo que cuando se buscó,
//! y para volver atrás se guarda cómo estaba, byte a byte.

use std::path::{Path, PathBuf};

use super::busca::{Hallado, huella};
use super::patron::Plantilla;
use crate::archivo::{en_llano, entiende};
use crate::disco::es_la_misma;
use crate::otro_lado::enlace_de_paso;

/// Uno que se ha cambiado: cómo estaba y cómo se dejó.
pub struct Hecho {
    pub ruta: String,
    antes: Vec<u8>,
    ahora: Vec<u8>,
}

#[derive(Default)]
pub struct Cambiado {
    pub hechos: Vec<Hecho>,
    /// Cuántos sitios, entre todos.
    pub veces: usize,
    pub sin_tocar: Vec<(String, Motivo)>,
}

/// Por qué no se ha tocado un archivo.
#[derive(Debug, Clone, PartialEq)]
pub enum Motivo {
    SinGuardar,
    YaNoEsIgual,
    /// La carpeta que lleva a otro sitio.
    PorUnEnlace(String),
    NoSeDeja(String),
}

/// Cambia todo eso. `sin_guardar`: los que están abiertos con algo a medias, que no se tocan.
pub fn cambia(raiz: &Path, hallados: &[Hallado], por: &Plantilla, sin_guardar: &[PathBuf]) -> Cambiado {
    let mut cambiado = Cambiado::default();
    for hallado in hallados {
        let ruta = raiz.join(&hallado.ruta);
        let a_medias = esta_en(&ruta, sin_guardar);
        let hecho = if a_medias {
            Err(Motivo::SinGuardar)
        } else {
            al_alcance(raiz, &hallado.ruta).and_then(|()| cambia_uno(&ruta, hallado, por))
        };
        match hecho {
            Ok((antes, ahora)) => {
                cambiado.veces += hallado.lineas.iter().map(|linea| linea.sitios.len()).sum::<usize>();
                cambiado.hechos.push(Hecho { ruta: hallado.ruta.clone(), antes, ahora });
            }
            Err(motivo) => cambiado.sin_tocar.push((hallado.ruta.clone(), motivo)),
        }
    }
    cambiado
}

/// Por un enlace de carpeta se llega a otro sitio del ordenador, y ahí no se cambia nada.
fn al_alcance(raiz: &Path, ruta: &str) -> Result<(), Motivo> {
    enlace_de_paso(raiz, ruta).map_or(Ok(()), |carpeta| Err(Motivo::PorUnEnlace(carpeta)))
}

/// Sin mirar las mayúsculas: git puede llamarlo todavía como antes de cambiarle el nombre.
fn esta_en(ruta: &Path, sin_guardar: &[PathBuf]) -> bool {
    sin_guardar.iter().any(|abierto| es_la_misma(abierto, ruta))
}

fn cambia_uno(ruta: &Path, hallado: &Hallado, por: &Plantilla) -> Result<(Vec<u8>, Vec<u8>), Motivo> {
    let no_se_deja = |error: anyhow::Error| Motivo::NoSeDeja(en_llano(&error));
    let antes = std::fs::read(ruta).map_err(|error| no_se_deja(error.into()))?;
    let leido = entiende(antes.clone(), None).map_err(no_se_deja)?;
    if huella(&leido.texto) != hallado.huella {
        return Err(Motivo::YaNoEsIgual);
    }
    let escrito = std::str::from_utf8(&antes).map_err(|error| no_se_deja(error.into()))?;
    let ahora = con_los_cambios(escrito, &leido.salto(), hallado, por).into_bytes();
    // Se vuelve a mirar justo antes de escribir, por si en este rato lo ha cambiado alguien.
    if std::fs::read(ruta).ok().as_ref() != Some(&antes) {
        return Err(Motivo::YaNoEsIgual);
    }
    if let Err(error) = std::fs::write(ruta, &ahora) {
        // Si se ha quedado a medio escribir (sin sitio en el disco, por ejemplo), se deja como estaba.
        if std::fs::read(ruta).is_ok_and(|queda| queda != antes) {
            std::fs::write(ruta, &antes).ok();
        }
        return Err(no_se_deja(error.into()));
    }
    Ok((antes, ahora))
}

/// Se cambia sobre lo que hay en el disco, y no sobre el texto ya preparado para verse: así todo lo demás se queda como
/// estaba hasta el último byte, aunque cada línea acabe a su manera. `salto`: cómo acaban las líneas que se añadan.
fn con_los_cambios(escrito: &str, salto: &str, hallado: &Hallado, por: &Plantilla) -> String {
    let (marca, texto) = escrito.split_at(if escrito.starts_with('\u{feff}') { 3 } else { 0 });
    let mut nuevo = String::with_capacity(escrito.len()) + marca;
    let mut cambios = hallado.lineas.iter().peekable();
    for (ix, linea) in texto.split_inclusive('\n').enumerate() {
        let mut va = 0;
        if let Some(cambio) = cambios.next_if(|cambio| cambio.numero == ix + 1) {
            for sitio in &cambio.sitios {
                nuevo += &linea[va..sitio.rango.start];
                nuevo += &por.para(sitio, |rango| &linea[rango]).replace('\n', salto);
                va = sitio.rango.end;
            }
        }
        nuevo += &linea[va..];
    }
    nuevo
}

/// Deja cada archivo como estaba, si nadie lo ha tocado desde entonces. Devuelve los que no.
pub fn vuelve_atras(raiz: &Path, hechos: &[Hecho], sin_guardar: &[PathBuf]) -> Vec<(String, Motivo)> {
    let uno = |hecho: &Hecho| -> Result<(), Motivo> {
        let ruta = raiz.join(&hecho.ruta);
        if esta_en(&ruta, sin_guardar) {
            return Err(Motivo::SinGuardar);
        }
        al_alcance(raiz, &hecho.ruta)?;
        let queda = std::fs::read(&ruta).map_err(|error| Motivo::NoSeDeja(en_llano(&error.into())))?;
        if queda != hecho.ahora {
            return Err(Motivo::YaNoEsIgual);
        }
        std::fs::write(&ruta, &hecho.antes).map_err(|error| Motivo::NoSeDeja(en_llano(&error.into())))
    };
    hechos.iter().filter_map(|hecho| Some((hecho.ruta.clone(), uno(hecho).err()?))).collect()
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{Cambiado, Motivo, cambia, vuelve_atras};
    use crate::rastreo::busca::Hallado;
    use crate::rastreo::busca::pruebas::{a_secas, todo};
    use crate::rastreo::patron::{Pide, Plantilla};
    use crate::repo::pruebas::{Carpeta, enlaza, pon};

    fn lee(carpeta: &Path, ruta: &str) -> String {
        String::from_utf8(std::fs::read(carpeta.join(ruta)).unwrap()).unwrap()
    }

    fn halla(carpeta: &Path, texto: &str) -> Vec<Hallado> {
        todo(carpeta, &a_secas(texto), &[]).hallados
    }

    fn por(carpeta: &Path, hallados: &[Hallado], nuevo: &str) -> Cambiado {
        cambia(carpeta, hallados, &Plantilla::de(nuevo, false), &[])
    }

    #[test]
    fn cambia_en_todos_y_vuelve_atras_byte_a_byte() {
        let carpeta = Carpeta::nueva("cambia");
        let antes = [
            ("a.rs", "pan y pan\nñu 🥖 PAN\n"),
            // De Windows, con su marca al principio y sin salto al final.
            ("b.txt", "\u{feff}uno\r\nel pan\r\ndos pan"),
            // Con los finales mezclados, cada línea sigue con el suyo.
            ("c.txt", "pan\r\nun pan\notro pan\r\r\nfin\n"),
            ("d.txt", "aquí no hay\r\n"),
        ];
        antes.iter().for_each(|(ruta, texto)| pon(&carpeta, ruta, texto));
        let hecho = por(&carpeta, &halla(&carpeta, "pan"), "bollería");
        assert_eq!((hecho.veces, hecho.hechos.len(), hecho.sin_tocar.len()), (8, 3, 0));
        assert_eq!(lee(&carpeta, "a.rs"), "bollería y bollería\nñu 🥖 bollería\n");
        assert_eq!(lee(&carpeta, "b.txt"), "\u{feff}uno\r\nel bollería\r\ndos bollería");
        assert_eq!(lee(&carpeta, "c.txt"), "bollería\r\nun bollería\notro bollería\r\r\nfin\n");
        assert_eq!(lee(&carpeta, "d.txt"), "aquí no hay\r\n");

        assert_eq!(vuelve_atras(&carpeta, &hecho.hechos, &[]), []);
        antes.iter().for_each(|(ruta, texto)| assert_eq!(lee(&carpeta, ruta), *texto, "{ruta}"));
    }

    #[test]
    fn lo_que_se_quita_de_la_lista_no_se_cambia() {
        let carpeta = Carpeta::nueva("cambia-quita");
        pon(&carpeta, "a.txt", "pan 1\npan 2\npan 3\n");
        pon(&carpeta, "b.txt", "pan\n");
        let mut hallados = halla(&carpeta, "pan");
        hallados[0].lineas.remove(1);
        hallados.remove(1);
        assert_eq!(por(&carpeta, &hallados, "té").veces, 2);
        assert_eq!(lee(&carpeta, "a.txt"), "té 1\npan 2\nté 3\n");
        assert_eq!(lee(&carpeta, "b.txt"), "pan\n");
    }

    #[test]
    fn si_ha_cambiado_desde_que_se_busco_no_se_toca() {
        let carpeta = Carpeta::nueva("cambia-tarde");
        for ruta in ["a.txt", "b.txt", "c.txt", "d.txt"] {
            pon(&carpeta, ruta, "pan\n");
        }
        let hallados = halla(&carpeta, "pan");
        pon(&carpeta, "a.txt", "otra cosa con pan\n");
        std::fs::remove_file(carpeta.join("b.txt")).unwrap();
        std::fs::write(carpeta.join("c.txt"), b"pan\0").unwrap();
        let hecho = por(&carpeta, &hallados, "té");
        assert_eq!(hecho.hechos.iter().map(|hecho| hecho.ruta.as_str()).collect::<Vec<_>>(), ["d.txt"]);
        assert_eq!(lee(&carpeta, "a.txt"), "otra cosa con pan\n");
        assert_eq!(lee(&carpeta, "c.txt"), "pan\0");
        assert!(!carpeta.join("b.txt").exists());
        assert_eq!(hecho.sin_tocar[0], ("a.txt".into(), Motivo::YaNoEsIgual));
        assert!(matches!(hecho.sin_tocar[1].1, Motivo::NoSeDeja(_)));
        assert!(matches!(hecho.sin_tocar[2].1, Motivo::NoSeDeja(_)));
    }

    #[test]
    fn por_un_enlace_de_carpeta_ni_se_busca_ni_se_cambia() {
        let (carpeta, fuera) = (Carpeta::nueva("cambia-enlace"), Carpeta::nueva("cambia-enlace-fuera"));
        pon(&carpeta, "a.txt", "pan\n");
        pon(&carpeta, "web/b.txt", "pan\n");
        pon(&fuera, "b.txt", "pan\n");
        let hallados = halla(&carpeta, "pan");
        assert_eq!(hallados.len(), 2);
        // Entre buscar y cambiar, la carpeta pasa a llevar a otro sitio con un archivo igual.
        std::fs::remove_dir_all(carpeta.join("web")).unwrap();
        enlaza(&carpeta.join("web"), &fuera);
        let hecho = por(&carpeta, &hallados, "té");
        assert_eq!((hecho.veces, hecho.sin_tocar), (1, vec![("web/b.txt".into(), Motivo::PorUnEnlace("web".into()))]));
        assert_eq!((lee(&carpeta, "a.txt"), lee(&fuera, "b.txt")), ("té\n".into(), "pan\n".into()));
        pon(&carpeta, "a.txt", "pan\n");
        assert_eq!(halla(&carpeta, "pan").iter().map(|uno| uno.ruta.as_str()).collect::<Vec<_>>(), ["a.txt"]);
    }

    #[test]
    fn uno_abierto_sin_guardar_no_se_pisa() {
        let carpeta = Carpeta::nueva("cambia-abierto");
        pon(&carpeta, "src/a.txt", "pan\n");
        // Como lo llama ahora Windows, que no es como lo sigue llamando git.
        let abierto = [carpeta.join("src").join("A.txt")];
        let hecho = cambia(&carpeta, &halla(&carpeta, "pan"), &Plantilla::de("té", false), &abierto);
        assert_eq!(hecho.sin_tocar, [("src/a.txt".into(), Motivo::SinGuardar)]);
        assert_eq!(lee(&carpeta, "src/a.txt"), "pan\n");
    }

    #[test]
    fn uno_que_no_se_deja_escribir_se_queda_como_estaba() {
        let carpeta = Carpeta::nueva("cambia-solo-lectura");
        pon(&carpeta, "a.txt", "pan\n");
        pon(&carpeta, "b.txt", "pan\n");
        let permisos = |solo_leer| {
            let mut suyos = std::fs::metadata(carpeta.join("a.txt")).unwrap().permissions();
            suyos.set_readonly(solo_leer);
            std::fs::set_permissions(carpeta.join("a.txt"), suyos).unwrap();
        };
        let hallados = halla(&carpeta, "pan");
        permisos(true);
        let hecho = por(&carpeta, &hallados, "té");
        permisos(false);
        assert_eq!(hecho.sin_tocar, [("a.txt".into(), Motivo::NoSeDeja("Windows no da permiso.".into()))]);
        assert_eq!((lee(&carpeta, "a.txt"), lee(&carpeta, "b.txt")), ("pan\n".into(), "té\n".into()));
    }

    #[test]
    fn deshacer_no_pisa_lo_que_se_haya_hecho_despues() {
        let carpeta = Carpeta::nueva("cambia-deshace");
        for ruta in ["a.txt", "b.txt", "c.txt"] {
            pon(&carpeta, ruta, "pan\n");
        }
        let hecho = por(&carpeta, &halla(&carpeta, "pan"), "té");
        pon(&carpeta, "a.txt", "té con leche\n");
        let abierto = [carpeta.join("b.txt")];
        let quedan = vuelve_atras(&carpeta, &hecho.hechos, &abierto);
        assert_eq!(quedan, [("a.txt".into(), Motivo::YaNoEsIgual), ("b.txt".into(), Motivo::SinGuardar)]);
        assert_eq!(
            ["a.txt", "b.txt", "c.txt"].map(|ruta| lee(&carpeta, ruta)),
            ["té con leche\n", "té\n", "pan\n"].map(String::from),
        );
    }

    #[test]
    fn con_una_expresion_se_cambia_lo_que_se_ensenaba() {
        let carpeta = Carpeta::nueva("cambia-expresion");
        pon(&carpeta, "a.txt", "uno(pan, 3)\r\n  dos(ñu, 12) y dos(🥖, 1)\r\n");
        let pide = Pide { expresion: true, ..a_secas(r"\w+\((\S+), (\d+)\)") };
        let hallados = todo(&carpeta, &pide, &[]).hallados;
        let hecho = cambia(&carpeta, &hallados, &Plantilla::de("$2 de $1\\n", true), &[]);
        assert_eq!(hecho.veces, 3);
        // El salto que se pone es como los del archivo.
        assert_eq!(lee(&carpeta, "a.txt"), "3 de pan\r\n\r\n  12 de ñu\r\n y 1 de 🥖\r\n\r\n");
        assert_eq!(vuelve_atras(&carpeta, &hecho.hechos, &[]), []);
        assert_eq!(lee(&carpeta, "a.txt"), "uno(pan, 3)\r\n  dos(ñu, 12) y dos(🥖, 1)\r\n");
    }
}
