// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Quitar lo que ha cambiado, un trozo o un archivo entero, y poder deshacerlo.
//!
//! Se escribe en el archivo de la persona, y a la vez puede haber una IA cambiándolo. Por eso se abre sin dejar que nadie
//! más escriba, se mira que siga siendo el que se veía y solo entonces se toca. Se recuerda cómo estaba todo: el archivo y
//! lo que hubiera preparado.

use std::fs::{File, OpenOptions};
use std::io::{Read as _, Seek as _, Write as _};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

use super::indice::{self, Ficha, Puesto};
use super::parche::{self, Trozo, huella};
use crate::disco::{Clase, porque};
use crate::idioma::{di, t};
use crate::otro_lado;
use crate::repo::{Tocado, en_bruto};

/// Más grande que esto no se recuerda entero, y sin eso no se puede deshacer.
const CABE: u64 = 20 * 1024 * 1024;

pub const HA_CAMBIADO: &str = "El archivo ha cambiado mientras lo mirabas. No se ha tocado nada.";

/// Cómo estaba un archivo antes de quitarle algo, y cómo se ha dejado.
#[derive(Debug, Clone, PartialEq)]
struct Uno {
    ruta: String,
    /// `None`: no estaba.
    antes: Option<Vec<u8>>,
    ahora: Option<Vec<u8>>,
    ficha_antes: Option<Ficha>,
    ficha_ahora: Option<Ficha>,
}

/// Lo que se ha quitado, para poder volver.
#[derive(Debug, Clone, PartialEq)]
pub struct Quitado {
    archivos: Vec<Uno>,
    /// «un trozo de cuentas.js».
    pub que: String,
}

fn abre(ruta: &Path) -> anyhow::Result<File> {
    const LEER: u32 = 1;
    let datos = ruta.symlink_metadata().map_err(|error| no_deja(ruta, error))?;
    anyhow::ensure!(datos.is_file(), t!("«{}» no es un archivo corriente, y aquí no se toca.", nombre(ruta)));
    anyhow::ensure!(datos.len() <= CABE, t!("«{}» es demasiado grande para poder deshacerlo luego.", nombre(ruta)));
    // Mientras está abierto, los demás pueden leerlo y no escribirlo.
    let abierto = OpenOptions::new().read(true).write(true).share_mode(LEER).open(ruta);
    abierto.map_err(|error| no_deja(ruta, error))
}

fn no_deja(ruta: &Path, error: std::io::Error) -> anyhow::Error {
    match error.kind() {
        std::io::ErrorKind::NotFound => anyhow::anyhow!(di(HA_CAMBIADO)),
        _ => anyhow::anyhow!(t!("No se puede tocar «{}». {}", nombre(ruta), porque(error, Clase::de(ruta)))),
    }
}

fn nombre(ruta: &Path) -> String {
    ruta.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn lee(archivo: &mut File) -> std::io::Result<Vec<u8>> {
    let mut dentro = vec![];
    archivo.read_to_end(&mut dentro)?;
    Ok(dentro)
}

fn escribe(archivo: &mut File, lleva: &[u8]) -> std::io::Result<()> {
    archivo.rewind()?;
    archivo.write_all(lleva)?;
    archivo.set_len(lleva.len() as u64)?;
    archivo.sync_all()
}

/// El archivo del disco, si está.
fn en_el_disco(ruta: &Path) -> anyhow::Result<Option<Vec<u8>>> {
    if ruta.symlink_metadata().is_err() {
        return Ok(None);
    }
    Ok(Some(lee(&mut abre(ruta)?)?))
}

/// Deja un trozo como estaba antes. `vista` es la huella del archivo cuando se leyó lo que se está mirando.
pub fn quita_trozo(raiz: &Path, tocado: &Tocado, trozo: &Trozo, vista: u64) -> anyhow::Result<Quitado> {
    otro_lado::comprueba(raiz, &tocado.ruta)?;
    let ruta = raiz.join(&tocado.ruta);
    let puesto = Puesto::de(raiz, tocado)?;
    // Lo que haya preparado de ese trozo se guardaría luego aunque ya no esté en el archivo. Se piensa antes de tocar
    // nada: si no se puede con las dos cosas, no se hace ninguna.
    let preparado = match puesto.cuanto(trozo) {
        Some(_) => Some((puesto.su_ficha()?.clone(), puesto.como_antes(raiz, trozo)?)),
        None => None,
    };
    let mut archivo = abre(&ruta)?;
    let antes = lee(&mut archivo)?;
    anyhow::ensure!(huella(&antes) == vista, di(HA_CAMBIADO));
    let ahora = parche::sin(&antes, &[trozo]).ok_or_else(|| anyhow::anyhow!(di(HA_CAMBIADO)))?;
    let ficha_antes = indice::ficha(raiz, &tocado.ruta)?;
    let ficha_ahora = match preparado {
        Some((ficha, lleva)) => Some(indice::escribe(raiz, &tocado.ruta, &ficha, &lleva)?),
        None => ficha_antes.clone(),
    };
    if let Err(error) = escribe(&mut archivo, &ahora) {
        indice::apunta(raiz, &tocado.ruta, ficha_antes.as_ref()).ok();
        return Err(no_deja(&ruta, error));
    }
    let uno = Uno { ruta: tocado.ruta.clone(), antes: Some(antes), ahora: Some(ahora), ficha_antes, ficha_ahora };
    Ok(Quitado { archivos: vec![uno], que: t!("un trozo de {}", nombre(&ruta)) })
}

/// Deja un archivo como estaba en ese guardado, que casi siempre es el último («HEAD»). Uno que entonces no estaba se va a
/// la papelera, que es lo que hace `tira`. Lo que hubiera preparado de él se saca.
pub fn quita_archivo(
    raiz: &Path,
    tocado: &Tocado,
    guardado: &str,
    vista: u64,
    tira: impl Fn(&Path, u64) -> Result<(), String>,
) -> anyhow::Result<Quitado> {
    if let Some(pega) = tocado.pega() {
        anyhow::bail!(pega);
    }
    let mut archivos = vec![];
    for ruta in std::iter::once(&tocado.ruta).chain(&tocado.antes) {
        otro_lado::comprueba(raiz, ruta)?;
        let entera = raiz.join(ruta);
        let antes = en_el_disco(&entera)?;
        let es_el_visto = antes.as_ref().map_or(0, |dentro| huella(dentro)) == vista;
        anyhow::ensure!(es_el_visto || *ruta != tocado.ruta, di(HA_CAMBIADO));
        // Donde estaba antes de cambiar de nombre puede haber ya otra cosa.
        anyhow::ensure!(*ruta == tocado.ruta || antes.is_none(), t!("Donde estaba antes, en «{ruta}», ahora hay otro archivo."));
        let (ficha_ahora, entonces) = (indice::ficha_guardada(raiz, ruta)?, indice::ficha_en(raiz, guardado, ruta)?);
        let corriente = [&ficha_ahora, &entonces].into_iter().flatten().all(Ficha::es_archivo);
        anyhow::ensure!(corriente, t!("«{ruta}» no es un archivo corriente, y aquí no se toca."));
        let ahora = match entonces {
            // Con los finales de línea y lo demás que git le pone al sacarlo.
            Some(_) => Some(en_bruto(raiz, &["cat-file", "--filters", &format!("{guardado}:{ruta}")], b"")?),
            None => None,
        };
        let ficha_antes = indice::ficha(raiz, ruta)?;
        archivos.push(Uno { ruta: ruta.clone(), antes, ahora, ficha_antes, ficha_ahora });
    }
    for uno in &archivos {
        pon(raiz, uno, true, &tira)?;
    }
    Ok(Quitado { archivos, que: t!("lo que cambiaba en {}", nombre(Path::new(&tocado.ruta))) })
}

/// Pone un archivo como quedó (`quita`) o como estaba, si nadie lo ha tocado desde entonces.
fn pon(raiz: &Path, uno: &Uno, quita: bool, tira: &impl Fn(&Path, u64) -> Result<(), String>) -> anyhow::Result<()> {
    // Otra vez, justo antes de tocarlo: entre quitar y deshacer, una carpeta puede haber pasado a ser un enlace.
    otro_lado::comprueba(raiz, &uno.ruta)?;
    let ruta = raiz.join(&uno.ruta);
    let (hay, queda, ficha) = match quita {
        true => (&uno.antes, &uno.ahora, &uno.ficha_ahora),
        false => (&uno.ahora, &uno.antes, &uno.ficha_antes),
    };
    match (hay, queda) {
        (Some(hay), Some(queda)) => {
            let mut archivo = abre(&ruta)?;
            anyhow::ensure!(lee(&mut archivo)? == *hay, di(HA_CAMBIADO));
            escribe(&mut archivo, queda).map_err(|error| no_deja(&ruta, error))?;
        }
        (Some(hay), None) => {
            anyhow::ensure!(en_el_disco(&ruta)?.as_ref() == Some(hay), di(HA_CAMBIADO));
            tira(&ruta, hay.len() as u64).map_err(|porque| anyhow::anyhow!(porque))?;
        }
        (None, Some(queda)) => {
            if let Some(carpeta) = ruta.parent() {
                std::fs::create_dir_all(carpeta)?;
            }
            // Si entretanto ha aparecido otro con ese nombre, no se pisa.
            let nuevo = OpenOptions::new().write(true).create_new(true).open(&ruta);
            let mut nuevo = nuevo.map_err(|error| match error.kind() {
                std::io::ErrorKind::AlreadyExists => anyhow::anyhow!(di(HA_CAMBIADO)),
                _ => no_deja(&ruta, error),
            })?;
            nuevo.write_all(queda).map_err(|error| no_deja(&ruta, error))?;
        }
        (None, None) => {}
    }
    indice::apunta(raiz, &uno.ruta, ficha.as_ref())
}

/// Vuelve a poner lo quitado. Si algo ha cambiado desde entonces, no toca nada.
pub fn deshaz(raiz: &Path, quitado: &Quitado, tira: impl Fn(&Path, u64) -> Result<(), String>) -> anyhow::Result<()> {
    for uno in &quitado.archivos {
        otro_lado::comprueba(raiz, &uno.ruta)?;
        let igual = en_el_disco(&raiz.join(&uno.ruta))? == uno.ahora && indice::ficha(raiz, &uno.ruta)? == uno.ficha_ahora;
        anyhow::ensure!(igual, t!("«{}» ha cambiado desde entonces, así que no se ha tocado.", uno.ruta));
    }
    quitado.archivos.iter().try_for_each(|uno| pon(raiz, uno, false, &tira))
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{deshaz, quita_archivo, quita_trozo};
    use crate::cambios::indice::{Puesto, prepara, prepara_entero};
    use crate::cambios::leer::huella_en as huella_de;
    use crate::cambios::parche::{Trozo, lee};
    use crate::repo::pruebas::{Carpeta, enlaza, guarda_todo, pendiente, pon, repo_de_usar_y_tirar, tocado};
    use crate::repo::{self, Estado, Preparado, Tocado, en_bruto};

    fn borra(ruta: &Path, _: u64) -> Result<(), String> {
        std::fs::remove_file(ruta).map_err(|error| error.to_string())
    }

    fn trozos(base: &Path, tocado: &Tocado) -> Vec<Trozo> {
        lee(&repo::parche(base, tocado).unwrap())
    }

    fn largo(cambia: &[(usize, &str)]) -> String {
        let linea = |n| cambia.iter().find(|(cual, _)| *cual == n).map_or_else(|| format!("línea {n}"), |(_, otra)| otra.to_string());
        (1..=30).map(|n| linea(n) + "\r\n").collect()
    }

    fn lee_disco(base: &Path, ruta: &str) -> String {
        std::fs::read_to_string(base.join(ruta)).unwrap()
    }

    #[test]
    fn se_quita_un_trozo_y_se_vuelve_a_poner() {
        let base = repo_de_usar_y_tirar("quita");
        let ruta = "carpeta/ñandú ágil.txt";
        pon(&base, ruta, &largo(&[]));
        guarda_todo(&base, "base");
        let cambiado = largo(&[(3, "tres"), (25, "veinticinco")]);
        pon(&base, ruta, &cambiado);
        let archivo = tocado(ruta, Estado::Cambiado);
        let vista = huella_de(&base, ruta);
        let quitado = quita_trozo(&base, &archivo, &trozos(&base, &archivo)[0], vista).unwrap();
        assert_eq!(lee_disco(&base, ruta), largo(&[(25, "veinticinco")]));
        assert_eq!(quitado.que, "un trozo de ñandú ágil.txt");
        deshaz(&base, &quitado, borra).unwrap();
        assert_eq!(lee_disco(&base, ruta), cambiado);
        // Dos veces no: ya no está como se dejó.
        assert!(deshaz(&base, &quitado, borra).unwrap_err().to_string().contains("ha cambiado desde entonces"));
        assert_eq!(lee_disco(&base, ruta), cambiado);
    }

    #[test]
    fn si_ha_cambiado_mientras_se_miraba_no_se_toca() {
        let base = repo_de_usar_y_tirar("quita-cambiado");
        pon(&base, "a.txt", &largo(&[]));
        guarda_todo(&base, "base");
        pon(&base, "a.txt", &largo(&[(3, "tres")]));
        let archivo = tocado("a.txt", Estado::Cambiado);
        let (vista, visto) = (huella_de(&base, "a.txt"), trozos(&base, &archivo));
        let otra = largo(&[(3, "tres"), (28, "y esto lo acaba de escribir una IA")]);
        pon(&base, "a.txt", &otra);
        let error = quita_trozo(&base, &archivo, &visto[0], vista).unwrap_err().to_string();
        assert!(error.contains("mientras lo mirabas"), "{error}");
        assert!(quita_archivo(&base, &archivo, "HEAD", vista, borra).unwrap_err().to_string().contains("mientras lo mirabas"));
        assert_eq!(lee_disco(&base, "a.txt"), otra);
        // Y si ya no está, tampoco.
        std::fs::remove_file(base.join("a.txt")).unwrap();
        assert!(quita_trozo(&base, &archivo, &visto[0], vista).unwrap_err().to_string().contains("mientras lo mirabas"));
    }

    /// Para git, lo que se ve por un enlace es del proyecto. Quitarlo sería borrar o cambiar lo de otra carpeta.
    #[test]
    fn lo_que_esta_al_otro_lado_de_un_enlace_no_se_toca() {
        let (base, fuera) = (repo_de_usar_y_tirar("quita-enlace"), Carpeta::nueva("quita-enlace-fuera"));
        pon(&base, "web/pan.txt", &largo(&[]));
        guarda_todo(&base, "base");
        // La carpeta pasa a ser un enlace a otra, que tiene uno con el mismo nombre.
        let suyo = largo(&[(3, "tres")]);
        pon(&fuera, "pan.txt", &suyo);
        pon(&fuera, "nuevo.txt", "mío\n");
        std::fs::remove_dir_all(base.join("web")).unwrap();
        enlaza(&base.join("web"), &fuera);
        let cambiado = tocado("web/pan.txt", Estado::Cambiado);
        let vista = huella_de(&base, "web/pan.txt");
        for error in [
            quita_trozo(&base, &cambiado, &trozos(&base, &cambiado)[0], vista).unwrap_err(),
            quita_archivo(&base, &cambiado, "HEAD", vista, borra).unwrap_err(),
            quita_archivo(&base, &tocado("web/nuevo.txt", Estado::Nuevo), "HEAD", huella_de(&base, "web/nuevo.txt"), borra).unwrap_err(),
        ] {
            assert!(error.to_string().contains("es un enlace a otra carpeta"), "{error}");
        }
        assert_eq!(lee_disco(&fuera, "pan.txt"), suyo);
        assert_eq!(lee_disco(&fuera, "nuevo.txt"), "mío\n");
    }

    /// Y si la carpeta se cambia por un enlace después de quitar algo, deshacerlo tampoco escribe allí.
    #[test]
    fn deshacer_tampoco_pasa_por_un_enlace() {
        let (base, fuera) = (repo_de_usar_y_tirar("quita-enlace-deshaz"), Carpeta::nueva("quita-enlace-deshaz-fuera"));
        pon(&base, "pan.txt", "uno\n");
        guarda_todo(&base, "base");
        pon(&base, "web/nuevo.txt", "mío\n");
        let quitado = quita_archivo(&base, &tocado("web/nuevo.txt", Estado::Nuevo), "HEAD", huella_de(&base, "web/nuevo.txt"), borra).unwrap();
        std::fs::remove_dir_all(base.join("web")).ok();
        enlaza(&base.join("web"), &fuera);
        assert!(deshaz(&base, &quitado, borra).unwrap_err().to_string().contains("es un enlace a otra carpeta"));
        assert!(!fuera.join("nuevo.txt").exists());
    }

    /// Si no, al guardar se guardaría algo que en el archivo ya no está.
    #[test]
    fn lo_que_estaba_preparado_tambien_se_quita_y_vuelve() {
        let base = repo_de_usar_y_tirar("quita-preparado");
        pon(&base, "a.txt", &largo(&[]));
        guarda_todo(&base, "base");
        pon(&base, "a.txt", &largo(&[(3, "tres"), (25, "veinticinco")]));
        let archivo = tocado("a.txt", Estado::Cambiado);
        let los_dos = trozos(&base, &archivo);
        los_dos.iter().for_each(|trozo| prepara(&base, &archivo, trozo).unwrap());
        let quitado = quita_trozo(&base, &archivo, &los_dos[0], huella_de(&base, "a.txt")).unwrap();
        // Queda preparado el otro, y nada más.
        assert_eq!(pendiente(&base), ["M  a.txt"]);
        let puesto = Puesto::de(&base, &archivo).unwrap();
        let quedan = trozos(&base, &archivo);
        assert_eq!(quedan.iter().map(|trozo| puesto.cuanto(trozo)).collect::<Vec<_>>(), [Some(Preparado::Todo)]);
        deshaz(&base, &quitado, borra).unwrap();
        assert_eq!((pendiente(&base), trozos(&base, &archivo)), (vec!["M  a.txt".into()], los_dos));
    }

    #[test]
    fn un_archivo_entero_vuelve_a_lo_ultimo_guardado() {
        let base = repo_de_usar_y_tirar("quita-entero");
        for ruta in ["borrado.txt", "cambiado.txt", "viejo.txt"] {
            pon(&base, ruta, &format!("{ruta}\r\n{}sin final", largo(&[])));
        }
        guarda_todo(&base, "base");
        let de_antes = |ruta: &str| format!("{ruta}\r\n{}sin final", largo(&[]));
        std::fs::remove_file(base.join("borrado.txt")).unwrap();
        pon(&base, "cambiado.txt", "todo distinto\n");
        prepara_entero(&base, &tocado("cambiado.txt", Estado::Cambiado)).unwrap();
        en_bruto(&base, &["mv", "viejo.txt", "nuevo nombre.txt"], b"").unwrap();
        pon(&base, "nuevo nombre.txt", &(de_antes("viejo.txt") + " y algo más"));
        pon(&base, "suelto/recién hecho.txt", "nuevo\n");
        let todos = repo::mira(&base).unwrap().tocados;
        assert_eq!(todos.len(), 4);
        let como_estaba = pendiente(&base);
        for archivo in &todos {
            let quitado = quita_archivo(&base, archivo, "HEAD", huella_de(&base, &archivo.ruta), borra).unwrap();
            assert!(!repo::mira(&base).unwrap().tocados.contains(archivo), "{archivo:?}");
            deshaz(&base, &quitado, borra).unwrap();
            assert_eq!(pendiente(&base), como_estaba, "{archivo:?}");
        }
        for archivo in &todos {
            quita_archivo(&base, archivo, "HEAD", huella_de(&base, &archivo.ruta), borra).unwrap();
        }
        assert_eq!(pendiente(&base), Vec::<String>::new());
        assert_eq!(lee_disco(&base, "viejo.txt"), de_antes("viejo.txt"));
        assert!(!base.join("nuevo nombre.txt").exists() && !base.join("suelto/recién hecho.txt").exists());
    }

    #[test]
    fn se_puede_volver_a_como_estaba_al_escribirle_y_no_a_lo_ultimo_guardado() {
        let base = repo_de_usar_y_tirar("quita-lo-suyo");
        pon(&base, "a.txt", "uno\n");
        guarda_todo(&base, "base");
        pon(&base, "a.txt", "uno\nlo mío\n");
        pon(&base, "mío.txt", "sin guardar\n");
        let entonces = crate::copias::retrata(&base).unwrap().guardado;
        pon(&base, "a.txt", "lo suyo\n");
        pon(&base, "suyo.txt", "suyo\n");
        std::fs::remove_file(base.join("mío.txt")).unwrap();
        for (ruta, estado) in [("a.txt", Estado::Cambiado), ("suyo.txt", Estado::Nuevo), ("mío.txt", Estado::Borrado)] {
            quita_archivo(&base, &tocado(ruta, estado), &entonces, huella_de(&base, ruta), borra).unwrap();
        }
        assert_eq!((lee_disco(&base, "a.txt"), lee_disco(&base, "mío.txt")), ("uno\nlo mío\n".into(), "sin guardar\n".into()));
        assert_eq!(pendiente(&base), [" M a.txt", "?? mío.txt"]);
    }

    #[test]
    fn si_no_hay_papelera_el_nuevo_no_se_borra() {
        let base = repo_de_usar_y_tirar("quita-nuevo");
        pon(&base, "nuevo.txt", "nuevo\n");
        let archivo = tocado("nuevo.txt", Estado::Nuevo);
        let no = |_: &Path, _: u64| Err("Aquí no hay papelera".to_string());
        assert!(quita_archivo(&base, &archivo, "HEAD", huella_de(&base, "nuevo.txt"), no).unwrap_err().to_string().contains("papelera"));
        assert_eq!(pendiente(&base), ["?? nuevo.txt"]);
    }

    #[test]
    fn con_los_finales_que_cambia_git_el_archivo_se_queda_con_los_suyos() {
        let base = repo_de_usar_y_tirar("quita-autocrlf");
        en_bruto(&base, &["config", "core.autocrlf", "true"], b"").unwrap();
        pon(&base, "a.txt", &largo(&[]));
        guarda_todo(&base, "base");
        pon(&base, "a.txt", &largo(&[(3, "tres")]));
        let archivo = tocado("a.txt", Estado::Cambiado);
        quita_trozo(&base, &archivo, &trozos(&base, &archivo)[0], huella_de(&base, "a.txt")).unwrap();
        assert_eq!(lee_disco(&base, "a.txt"), largo(&[]));
        assert_eq!(pendiente(&base), Vec::<String>::new());
        pon(&base, "a.txt", "otra cosa\r\n");
        quita_archivo(&base, &archivo, "HEAD", huella_de(&base, "a.txt"), borra).unwrap();
        assert_eq!(lee_disco(&base, "a.txt"), largo(&[]));
    }
}
