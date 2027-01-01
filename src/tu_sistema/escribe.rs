// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Leer y escribir los archivos de la persona sin estropearlos.
//!
//! No son de Lup: los comparte con sus IA, que pueden estar escribiéndolos a la vez. Por eso se cambia lo justo, sobre
//! lo que hay en ese momento, y si algo no cuadra no se toca nada y se dice.

use std::fs::{self, File};
use std::io::{ErrorKind, Write as _};
use std::path::Path;
use std::sync::Mutex;

use crate::archivo::en_llano;
use crate::guardado::insiste;
use crate::idioma::t;
use crate::piezas::nombre_de;

/// Ninguno de estos archivos llega a tanto: lo que pase no es de los nuestros, y se deja en paz.
const DEMASIADO: u64 = 20_000_000;

/// Por qué no se ha escrito. Ya dicho como se enseña.
#[derive(Debug, Clone, PartialEq)]
pub enum Pega {
    /// Alguien lo ha tocado desde que se leyó.
    HaCambiado(String),
    /// No se entiende: escribir encima sería peor.
    Roto(String),
    Otra(String),
}

impl Pega {
    pub fn dicha(&self) -> &str {
        match self {
            Pega::HaCambiado(dicho) | Pega::Roto(dicho) | Pega::Otra(dicho) => dicho,
        }
    }

    pub fn roto(ruta: &Path, linea: usize) -> Self {
        Pega::Roto(t!("{} está mal escrito (línea {linea}). No lo toco: ábrelo y arréglalo.", nombre_de(ruta)))
    }

    fn ha_cambiado(ruta: &Path) -> Self {
        Pega::HaCambiado(t!(
            "{} ha cambiado mientras tanto. No he escrito nada: míralo y repite.",
            nombre_de(ruta)
        ))
    }
}

/// Lo que tiene, tal cual. `None` es que no existe.
pub fn lee(ruta: &Path) -> Result<Option<String>, Pega> {
    match fs::metadata(ruta) {
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => return Ok(None),
        Ok(datos) if datos.len() > DEMASIADO => {
            return Err(Pega::Otra(t!("{} es demasiado grande.", nombre_de(ruta))));
        }
        _ => {}
    }
    let bruto = match insiste(3, || fs::read(ruta)) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Pega::Otra(format!("{}: {}", nombre_de(ruta), en_llano(&error.into())))),
        Ok(bruto) => bruto,
    };
    match String::from_utf8(bruto) {
        Ok(texto) => Ok(Some(texto)),
        Err(_) => {
            Err(Pega::Roto(t!("{} no está escrito como texto normal (UTF-8). No lo toco.", nombre_de(ruta))))
        }
    }
}

/// Cambia lo que haya ahora en el archivo, exista o no. Si `cambio` devuelve lo mismo, no se escribe.
pub fn cambia(ruta: &Path, cambio: impl Fn(&str) -> Result<String, Pega>) -> Result<(), Pega> {
    let antes = lee(ruta)?;
    let despues = cambio(antes.as_deref().unwrap_or_default())?;
    if antes.as_deref() == Some(despues.as_str()) {
        return Ok(());
    }
    pon(ruta, antes.as_deref(), &despues)
}

/// Como `cambia`, pero solo si sigue como se vio. Para lo que la persona ha decidido mirando lo que había.
pub fn cambia_lo_visto(ruta: &Path, visto: Option<&str>, despues: &str) -> Result<(), Pega> {
    pon(ruta, visto, despues)
}

/// Solo si aún no existe.
pub fn crea(ruta: &Path, texto: &str) -> Result<(), Pega> {
    if lee(ruta)?.is_some() {
        return Err(Pega::HaCambiado(t!("{} ya existe: no lo piso.", nombre_de(ruta))));
    }
    pon(ruta, None, texto)
}

/// Entero en un archivo aparte, en el disco de verdad, y luego el uno por el otro.
fn pon(ruta: &Path, antes: Option<&str>, despues: &str) -> Result<(), Pega> {
    crate::confianza::al_cambiarlo_ella(ruta, || pon_de_verdad(ruta, antes, despues))
}

fn pon_de_verdad(ruta: &Path, antes: Option<&str>, despues: &str) -> Result<(), Pega> {
    static TURNO: Mutex<()> = Mutex::new(());
    let _turno = TURNO.lock().unwrap_or_else(|roto| roto.into_inner());
    let falla = |error: std::io::Error| Pega::Otra(format!("{}: {}", nombre_de(ruta), en_llano(&error.into())));
    // Si es un enlace a otro sitio, se escribe allí: cambiarlo por un archivo rompería el enlace.
    let suyo = fs::canonicalize(ruta).unwrap_or_else(|_| ruta.to_path_buf());
    if fs::metadata(&suyo).is_ok_and(|datos| datos.permissions().readonly()) {
        return Err(Pega::Otra(t!("{} está protegido contra escritura.", nombre_de(ruta))));
    }
    if let Some(carpeta) = suyo.parent() {
        fs::create_dir_all(carpeta).map_err(falla)?;
    }
    let mut nombre = suyo.file_name().unwrap_or_default().to_os_string();
    nombre.push(format!(".lup-{}", std::process::id()));
    let aparte = suyo.with_file_name(nombre);
    let escrito = insiste(5, || File::create(&aparte)).and_then(|mut archivo| {
        archivo.write_all(despues.as_bytes())?;
        archivo.sync_all()
    });
    // Justo antes de cambiarlo, por si ha entrado alguien.
    let hecho = escrito.map_err(falla).and_then(|()| match lee(&suyo)?.as_deref() == antes {
        true => insiste(5, || fs::rename(&aparte, &suyo)).map_err(falla),
        false => Err(Pega::ha_cambiado(ruta)),
    });
    if hecho.is_err() {
        fs::remove_file(&aparte).ok();
    }
    hecho
}

/// Cómo acaba las líneas ese texto. Si no tiene ninguna, como casi todo hoy: con una sola letra.
pub fn salto(texto: &str) -> &'static str {
    if texto.contains("\r\n") { "\r\n" } else { "\n" }
}

/// En qué línea cae esa letra, contando desde 1.
pub fn linea_de(texto: &str, letra: usize) -> usize {
    texto.as_bytes()[..letra.min(texto.len())].iter().filter(|letra| **letra == b'\n').count() + 1
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::Carpeta;

    #[test]
    fn se_escribe_entero_y_no_deja_restos() {
        let casa = Carpeta::nueva("escribe-entero");
        let ruta = casa.join("dentro/de/otra/CLAUDE.md");
        crea(&ruta, "hola\r\n").unwrap();
        cambia(&ruta, |antes| Ok(format!("{antes}y adiós\r\n"))).unwrap();
        assert_eq!(fs::read_to_string(&ruta).unwrap(), "hola\r\ny adiós\r\n");
        assert_eq!(fs::read_dir(ruta.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn lo_que_ha_cambiado_mientras_tanto_no_se_pisa() {
        let casa = Carpeta::nueva("escribe-pisa");
        let ruta = casa.join("ajustes.json");
        fs::write(&ruta, "uno").unwrap();
        // Alguien escribe entre que se lee y se cambia.
        let pega = cambia(&ruta, |antes| {
            fs::write(&ruta, "dos").unwrap();
            Ok(antes.replace("uno", "tres"))
        });
        assert!(matches!(pega, Err(Pega::HaCambiado(_))), "{pega:?}");
        assert!(matches!(cambia_lo_visto(&ruta, Some("uno"), "tres"), Err(Pega::HaCambiado(_))));
        assert!(matches!(cambia_lo_visto(&ruta, None, "tres"), Err(Pega::HaCambiado(_))));
        assert_eq!(fs::read_to_string(&ruta).unwrap(), "dos");
        assert_eq!(fs::read_dir(&*casa).unwrap().count(), 1);
        cambia_lo_visto(&ruta, Some("dos"), "tres").unwrap();
        assert_eq!(fs::read_to_string(&ruta).unwrap(), "tres");
    }

    #[test]
    fn lo_que_ya_existe_no_se_vuelve_a_crear() {
        let casa = Carpeta::nueva("escribe-crea");
        let ruta = casa.join("AGENTS.md");
        fs::write(&ruta, "lo mío").unwrap();
        assert!(crea(&ruta, "plantilla").is_err());
        assert_eq!(fs::read_to_string(&ruta).unwrap(), "lo mío");
    }

    #[test]
    fn lo_que_no_es_texto_ni_se_toca() {
        let casa = Carpeta::nueva("escribe-raro");
        let ruta = casa.join("raro.json");
        fs::write(&ruta, [0xFF, 0xFE, 0x41, 0x00]).unwrap();
        assert!(matches!(cambia(&ruta, |_| Ok("{}".into())), Err(Pega::Roto(_))));
        assert_eq!(fs::read(&ruta).unwrap(), [0xFF, 0xFE, 0x41, 0x00]);
        assert_eq!(lee(&casa.join("no-esta")).unwrap(), None);
    }

    #[test]
    fn si_no_se_puede_escribir_se_dice_y_queda_lo_de_antes() {
        let casa = Carpeta::nueva("escribe-protegido");
        let ruta = casa.join("config.toml");
        fs::write(&ruta, "a = 1").unwrap();
        let mut permisos = fs::metadata(&ruta).unwrap().permissions();
        permisos.set_readonly(true);
        fs::set_permissions(&ruta, permisos.clone()).unwrap();
        let pega = cambia(&ruta, |_| Ok("a = 2".into())).unwrap_err();
        assert!(pega.dicha().contains("protegido"), "{pega:?}");
        assert_eq!(fs::read_to_string(&ruta).unwrap(), "a = 1");
        #[allow(clippy::permissions_set_readonly_false)]
        permisos.set_readonly(false);
        fs::set_permissions(&ruta, permisos).unwrap();
    }
}
