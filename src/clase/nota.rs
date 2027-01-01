// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La nota de una clase: lo marcado en los apuntes, en un archivo de texto que se abre con cualquier cosa.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use crate::idioma::t;
use super::apuntes::{Apunte, Que};
use super::dia::Dia;
use super::explica::{Clase as Trocea, explica};
use super::profe::copiado;
use super::sitio::{Publicar, Sitio};

/// Lo marcado, como nota. Nada, si no se ha marcado nada que se pueda guardar.
pub fn escrita(dia: Dia, suyos: &[Apunte]) -> Option<String> {
    let marcados: Vec<&Apunte> = suyos.iter().filter(|uno| uno.marcado && publicar(uno.sitio) != Publicar::No).collect();
    if marcados.is_empty() {
        return None;
    }
    let mut nota = format!("# Clase del {}\n", dia.dicho());
    // Con que una sola sea privada, lo es toda.
    let mut normas: Vec<&str> = vec![];
    for norma in [Publicar::CuandoLaRetiren, Publicar::AlAcabar] {
        if marcados.iter().any(|uno| publicar(uno.sitio) == norma) {
            normas.push(norma.dicho());
        }
    }
    if normas.is_empty() {
        normas.push(Publicar::Si.dicho());
    }
    nota.push_str(&format!("\n{}\n", normas.join(" ")));
    for uno in marcados {
        let donde = uno.sitio.map(|sitio| format!(" · {}", sitio.nombre())).unwrap_or_default();
        match uno.que {
            Que::Orden => {
                nota.push_str(&format!("\n## `{}`\n\n{}{donde}\n\n", uno.orden.replace('`', "'"), uno.hora));
                for trozo in explica(&uno.orden).iter().filter(|trozo| trozo.clase != Trocea::NoSe) {
                    nota.push_str(&format!("- `{}`: {}\n", trozo.texto.replace('`', "'"), trozo.dice));
                }
                if !uno.sale.trim().is_empty() {
                    nota.push_str(&t!("\nLo que salió:\n\n{}\n", copiado(&uno.sale)));
                }
            }
            Que::Explicacion | Que::Solucion => {
                let titulo = if uno.que == Que::Solucion { t!("Solución que pedí") } else { t!("Lo que explicó el profe") };
                nota.push_str(&format!("\n## {titulo}\n\n{}{donde}\n\n{}\n", uno.hora, uno.sale.trim()));
            }
        }
    }
    Some(nota)
}

fn publicar(sitio: Option<Sitio>) -> Publicar {
    // Sin saber dónde era, privada.
    sitio.map_or(Publicar::CuandoLaRetiren, |sitio| sitio.deja(Default::default()).publicar)
}

/// La guarda con un nombre que no esté cogido: en una nota se puede haber escrito algo a mano.
pub fn guarda(carpeta: &Path, dia: Dia, nota: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(carpeta)?;
    for vez in 1.. {
        let mas = if vez == 1 { String::new() } else { format!(" ({vez})") };
        let ruta = carpeta.join(t!("Clase {}{mas}.md", dia.corto()));
        match OpenOptions::new().write(true).create_new(true).open(&ruta) {
            Ok(mut archivo) => return archivo.write_all(nota.as_bytes()).map(|()| ruta),
            Err(error) if error.kind() == ErrorKind::AlreadyExists && vez < 100 => {}
            Err(error) => return Err(error),
        }
    }
    unreachable!("se sale antes")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn orden(sitio: Option<Sitio>, orden: &str, marcado: bool) -> Apunte {
        Apunte { sitio, orden: orden.into(), sale: "total 4\n```".into(), hora: "19:45".into(), marcado, ..Apunte::default() }
    }

    #[test]
    fn va_lo_marcado_con_su_explicacion() {
        let suyos = [
            orden(Some(Sitio::Mia), "ls -la", true),
            orden(Some(Sitio::Mia), "pwd", false),
            Apunte { que: Que::Explicacion, sale: "Una tubería junta dos órdenes.".into(), ..orden(Some(Sitio::Mia), "", true) },
        ];
        let nota = escrita(Dia(20_819), &suyos).unwrap();
        assert!(nota.starts_with("# Clase del 1 de enero de 2027\n\nEs tuya"), "{nota}");
        assert!(nota.contains("## `ls -la`") && nota.contains("- `ls`: ") && nota.contains("Una tubería junta"));
        assert!(!nota.contains("pwd") && nota.contains("````\ntotal 4"), "{nota}");
        assert_eq!(escrita(Dia(0), &suyos[1..2]), None);
    }

    #[test]
    fn la_de_una_maquina_activa_dice_que_es_privada() {
        let suyos = [orden(Some(Sitio::Mia), "ls", true), orden(Some(Sitio::HackTheBox), "pwd", true)];
        let nota = escrita(Dia(0), &suyos).unwrap();
        assert!(nota.contains("no la publiques hasta que retiren") && !nota.contains("puedes enseñarla"));
        assert!(escrita(Dia(0), &[orden(Some(Sitio::Ctf), "ls", true)]).unwrap().contains("hasta que acabe el CTF"));
        assert_eq!(escrita(Dia(0), &[orden(Some(Sitio::Examen), "ls", true)]), None);
    }

    #[test]
    fn no_escribe_encima_de_otra() {
        let carpeta = std::env::temp_dir().join(format!("lup-nota-{}", std::process::id()));
        fs::remove_dir_all(&carpeta).ok();
        let una = guarda(&carpeta, Dia(20_819), "una").unwrap();
        let otra = guarda(&carpeta, Dia(20_819), "otra").unwrap();
        assert!(una.ends_with("Clase 2027-01-01.md") && otra.ends_with("Clase 2027-01-01 (2).md"));
        assert_eq!(fs::read_to_string(una).unwrap(), "una");
        fs::remove_dir_all(carpeta).ok();
    }
}
