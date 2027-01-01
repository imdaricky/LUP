// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La copia de Lup de las conversaciones que guarda Claude: él las borra a los treinta días. Con ella se pueden seguir
//! leyendo, y se pueden reabrir enteras, porque vuelven al sitio donde él las busca.
//!
//! Lo de las demás IA ya lo guarda Lup (`guardado::guarda_charla`).

mod trozos;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use crate::guardado::{self, HiloGuardado};
use crate::historial;
use crate::ias::Ia;
use crate::idioma::t;
use crate::papelera;

/// Las que se están copiando ahora: una larguísima puede tardar más de un turno, y no hace falta otra detrás.
static EN_ELLO: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// Dos chats pueden venir de la misma conversación, y abrirse a la vez.
static REPONIENDO: Mutex<()> = Mutex::new(());

fn carpeta(sitio: &Path) -> PathBuf {
    sitio.join("conversaciones")
}

/// Nada, si eso no es el nombre de una conversación: acabaría fuera de la carpeta.
fn copia_de(sitio: &Path, sesion: &str) -> Option<PathBuf> {
    let vale = !sesion.is_empty() && sesion.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    vale.then(|| carpeta(sitio).join(format!("{sesion}.copia")))
}

/// Pone al día las copias de todo lo que hace falta para leer ese chat. Devuelve por qué no ha podido, si no ha podido.
pub fn guarda(sitio: &Path, hilo: &HiloGuardado) -> Result<(), String> {
    guarda_desde(sitio, hilo, &|sesion| historial::archivo_de(&hilo.proyecto, sesion))
}

fn guarda_desde(sitio: &Path, hilo: &HiloGuardado, donde: &dyn Fn(&str) -> Option<PathBuf>) -> Result<(), String> {
    if hilo.ia != Ia::Claude {
        return Ok(());
    }
    let mut falla = Ok(());
    for sesion in hilo.sesiones() {
        let (Some(copia), Some(original)) = (copia_de(sitio, &sesion), donde(&sesion)) else { continue };
        if !EN_ELLO.lock().unwrap_or_else(PoisonError::into_inner).insert(sesion.clone()) {
            continue;
        }
        if let Err(error) = trozos::pon_al_dia(&original, &copia) {
            falla = Err(error.to_string());
        }
        EN_ELLO.lock().unwrap_or_else(PoisonError::into_inner).remove(&sesion);
    }
    falla
}

/// Cómo ha ido al buscar lo que Claude ya no tenía.
#[derive(Debug, Default, PartialEq)]
pub struct Repuesto {
    /// La conversación de ahora estaba borrada y ha vuelto.
    pub la_de_ahora: bool,
    /// O alguna de las de antes, que solo son para leer.
    pub otras: usize,
    /// Por qué no ha vuelto alguna que tenía su copia.
    pub falla: Option<String>,
}

/// Lo que Claude haya borrado de ese chat vuelve a su sitio. Lo que sigue ahí no se toca.
pub fn repone(sitio: &Path, hilo: &HiloGuardado) -> Repuesto {
    repone_en(sitio, hilo, &|sesion| historial::donde_iria(&hilo.proyecto, sesion))
}

fn repone_en(sitio: &Path, hilo: &HiloGuardado, donde: &dyn Fn(&str) -> Option<PathBuf>) -> Repuesto {
    let mut fin = Repuesto::default();
    if hilo.ia != Ia::Claude {
        return fin;
    }
    let falta = |sesion: &str| {
        let (copia, original) = (copia_de(sitio, sesion)?, donde(sesion)?);
        (copia.is_file() && !original.exists()).then_some((copia, original))
    };
    for sesion in hilo.sesiones().into_iter().filter(|sesion| falta(sesion).is_some()) {
        let _uno_a_uno = REPONIENDO.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((copia, original)) = falta(&sesion) else { continue };
        match trozos::saca(&copia, &original) {
            Ok(()) if hilo.sesion.as_ref() == Some(&sesion) => fin.la_de_ahora = true,
            Ok(()) => fin.otras += 1,
            Err(error) => fin.falla = Some(error.to_string()),
        }
    }
    fin
}

impl Repuesto {
    /// Lo que se le dice a la persona. Nada, si no hacía falta.
    pub fn dicho(&self) -> Option<String> {
        if let Some(porque) = &self.falla {
            return Some(t!("Claude ya no tiene esta conversación, y la copia de Lup no se ha podido leer: {porque}."));
        }
        if self.la_de_ahora {
            return Some(t!("Claude ya había borrado esta conversación. Lup tenía su copia y la ha puesto en su sitio, entera.").into());
        }
        (self.otras > 0).then(|| t!("Claude ya había borrado lo más antiguo de este chat. Lup tenía su copia y ha vuelto.").into())
    }
}

/// Todo lo que es solo de ese chat: las copias que no use ningún otro y, si no es de Claude, lo que se habló.
fn lo_suyo(sitio: &Path, hilo: &HiloGuardado, los_demas: &[HiloGuardado]) -> Vec<PathBuf> {
    let de_otros: BTreeSet<String> = los_demas.iter().filter(|otro| otro.id != hilo.id).flat_map(HiloGuardado::sesiones).collect();
    let copias = hilo.sesiones().into_iter().filter(|sesion| !de_otros.contains(sesion));
    let copias = copias.filter_map(|sesion| copia_de(sitio, &sesion)).flat_map(|copia| [trozos::la_de_antes(&copia), copia]);
    copias.chain([guardado::ruta_charla(sitio, hilo.id)]).filter(|ruta| ruta.is_file()).collect()
}

fn a_la_papelera(rutas: &[PathBuf], ventana: isize) -> Result<(), String> {
    let mut falla = Ok(());
    for ruta in rutas {
        let ocupa = fs::metadata(ruta).map_or(0, |datos| datos.len());
        if let Err(porque) = papelera::manda(ruta.parent().unwrap_or(ruta), ruta, ocupa, ventana) {
            falla = Err(porque);
        }
    }
    falla
}

/// El chat se ha quitado de Lup: lo suyo va a la papelera de Windows.
pub fn quita(sitio: &Path, hilo: &HiloGuardado, los_demas: &[HiloGuardado], ventana: isize) -> Result<(), String> {
    a_la_papelera(&lo_suyo(sitio, hilo, los_demas), ventana)
}

fn todas(sitio: &Path) -> Vec<PathBuf> {
    fs::read_dir(carpeta(sitio)).into_iter().flatten().flatten().map(|una| una.path()).filter(|ruta| ruta.is_file()).collect()
}

/// Cuántas copias hay y lo que ocupan.
pub fn cuanto_hay(sitio: &Path) -> (usize, u64) {
    let todas = todas(sitio);
    (todas.len(), todas.iter().filter_map(|ruta| fs::metadata(ruta).ok()).map(|datos| datos.len()).sum())
}

/// Todas las copias, a la papelera.
pub fn quita_todas(sitio: &Path, ventana: isize) -> Result<(), String> {
    let carpeta = carpeta(sitio);
    if !carpeta.is_dir() {
        return Ok(());
    }
    let (_, ocupa) = cuanto_hay(sitio);
    papelera::manda(sitio, &carpeta, ocupa, ventana)
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::*;
    use crate::volver::Tramo;

    struct Casa(PathBuf);

    impl Casa {
        fn nueva(cual: &str) -> Self {
            let sitio = std::env::temp_dir().join(format!("lup-resguardo-{cual}-{}", std::process::id()));
            fs::remove_dir_all(&sitio).ok();
            fs::create_dir_all(sitio.join("claude")).unwrap();
            Self(sitio)
        }

        fn original(&self, sesion: &str) -> PathBuf {
            self.0.join("claude").join(format!("{sesion}.jsonl"))
        }

        fn guarda(&self, hilo: &HiloGuardado) {
            guarda_desde(&self.0, hilo, &|sesion| Some(self.original(sesion))).unwrap();
        }

        fn repone(&self, hilo: &HiloGuardado) -> Repuesto {
            repone_en(&self.0, hilo, &|sesion| Some(self.original(sesion)))
        }
    }

    impl Drop for Casa {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn hilo(id: u64, ia: Ia, sesion: &str, antes: &[&str]) -> HiloGuardado {
        let hilo = json!({"id": id, "ia": ia, "proyecto": "C:\\pan", "sesion": sesion, "titulo": "", "modo": "", "cuando": 0});
        HiloGuardado { antes: antes.iter().map(|una| Tramo::entero(una)).collect(), ..serde_json::from_value(hilo).unwrap() }
    }

    #[test]
    fn borrada_a_mano_vuelve_entera_con_lo_de_antes() {
        let casa = Casa::nueva("vuelve");
        let suyo = hilo(1, Ia::Claude, "ahora", &["vieja"]);
        for (sesion, dicho) in [("ahora", "hola\nqué tal\n"), ("vieja", "de antes\n")] {
            fs::write(casa.original(sesion), dicho).unwrap();
        }
        casa.guarda(&suyo);
        assert_eq!(casa.repone(&suyo), Repuesto::default(), "no faltaba ninguna");
        fs::remove_file(casa.original("ahora")).unwrap();
        fs::remove_file(casa.original("vieja")).unwrap();
        let repuesto = casa.repone(&suyo);
        assert_eq!(repuesto, Repuesto { la_de_ahora: true, otras: 1, falla: None });
        assert!(repuesto.dicho().unwrap().contains("entera"));
        assert_eq!(fs::read_to_string(casa.original("ahora")).unwrap(), "hola\nqué tal\n");
        assert_eq!(fs::read_to_string(casa.original("vieja")).unwrap(), "de antes\n");
    }

    #[test]
    fn lo_de_las_demas_ias_no_se_copia_y_un_nombre_raro_no_sale_de_la_carpeta() {
        let casa = Casa::nueva("raros");
        for (ia, sesion) in [(Ia::Codex, "suya"), (Ia::Claude, "..\\fuera"), (Ia::Claude, "")] {
            fs::write(casa.0.join("claude").join("suya.jsonl"), "hola").unwrap();
            casa.guarda(&hilo(1, ia, sesion, &[]));
            assert_eq!(cuanto_hay(&casa.0), (0, 0), "{sesion}");
        }
    }

    #[test]
    fn al_quitar_un_chat_se_va_lo_suyo_y_no_lo_que_usa_otro() {
        let casa = Casa::nueva("quita");
        let (uno, otro) = (hilo(1, Ia::Claude, "ahora", &["comun"]), hilo(2, Ia::Claude, "otra", &["comun"]));
        for sesion in ["ahora", "comun", "otra"] {
            fs::write(casa.original(sesion), sesion).unwrap();
        }
        casa.guarda(&uno);
        casa.guarda(&otro);
        let nombres = |rutas: Vec<PathBuf>| rutas.iter().map(|ruta| ruta.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(nombres(lo_suyo(&casa.0, &uno, std::slice::from_ref(&otro))), ["ahora.copia"]);
        assert_eq!(nombres(lo_suyo(&casa.0, &uno, &[])), ["ahora.copia", "comun.copia"]);
        // De las demás IA, lo hablado.
        fs::create_dir_all(casa.0.join("hilos")).unwrap();
        fs::write(casa.0.join("hilos").join("3.json"), "[]").unwrap();
        assert_eq!(nombres(lo_suyo(&casa.0, &hilo(3, Ia::Codex, "x", &[]), &[])), ["3.json"]);
    }
}
