// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Qué archivos no están como entonces, y de quién es cada cambio.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::foto::{Hojas, se_guardo};

/// Quién ha dejado un archivo como está.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mano {
    /// La IA, y desde entonces nadie más.
    Suya,
    /// Cambió mientras ella trabajaba, y no dijo que fuera ella: una orden de consola, o alguien a la vez.
    Mientras,
    /// Nunca en un turno suyo: la persona, u otro chat.
    Otra,
    /// Lo tocó ella y luego alguien más.
    Despues,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cambiado {
    /// Desde la carpeta, con «/».
    pub ruta: String,
    /// La huella de cómo estaba. Nada, si no estaba.
    pub antes: Option<String>,
    /// La de cómo está ahora. Nada, si ya no está.
    pub ahora: Option<String>,
    pub mano: Mano,
    /// Es el mismo archivo en otro sitio: el que falta allí está aquí, o al revés.
    pub pareja: Option<String>,
}

pub struct Turno<'a> {
    pub antes: Option<Hojas>,
    pub despues: Option<Hojas>,
    pub tocados: &'a [String],
}

/// Para Windows, «A.txt» y «a.txt» son el mismo.
fn por_nombre(hojas: &Hojas) -> BTreeMap<String, (&str, &str)> {
    hojas.iter().map(|(ruta, huella)| (ruta.to_lowercase(), (ruta.as_str(), huella.as_str()))).collect()
}

/// Lo que hay que cambiar para volver a `antes`, lo de la IA primero, y los que no se guardaron. `turnos`: los del chat
/// desde ese mensaje. `ajenos`: los que dicen haber tocado otros chats que trabajaban a la vez, o después.
pub fn que_ha_cambiado(antes: &Hojas, ahora: &Hojas, turnos: &[Turno], ajenos: &[String]) -> (Vec<Cambiado>, Vec<String>) {
    let (habia, hay) = (por_nombre(antes), por_nombre(ahora));
    let turnos: Vec<DeQuien> = turnos.iter().map(DeQuien::de).collect();
    let ajenos: HashSet<String> = ajenos.iter().map(|ruta| ruta.to_lowercase()).collect();
    let (mut cambiados, mut sin_guardar) = (vec![], vec![]);
    let nombres = habia.keys().chain(hay.keys().filter(|clave| !habia.contains_key(*clave)));
    for clave in nombres {
        let (era, es) = (habia.get(clave), hay.get(clave));
        if era.map(|era| era.1) == es.map(|es| es.1) {
            continue;
        }
        let ruta = era.or(es).map_or(clave.as_str(), |uno| uno.0).to_string();
        // Uno que no está guardado no se puede devolver; y borrar uno nuevo que no se ha guardado no tendría vuelta.
        if !era.is_none_or(|era| se_guardo(era.1)) || (era.is_none() && !es.is_none_or(|es| se_guardo(es.1))) {
            sin_guardar.push(ruta);
            continue;
        }
        let mano = match de_quien(clave, es.map(|es| es.1), &turnos) {
            Mano::Mientras if ajenos.contains(clave) => Mano::Otra,
            Mano::Suya if ajenos.contains(clave) => Mano::Despues,
            suya => suya,
        };
        let huella = |uno: Option<&(&str, &str)>| uno.map(|uno| uno.1.to_string());
        cambiados.push(Cambiado { ruta, antes: huella(era), ahora: huella(es), mano, pareja: None });
    }
    empareja(&mut cambiados);
    cambiados.sort_by(|uno, otro| (uno.mano, &uno.ruta).cmp(&(otro.mano, &otro.ruta)));
    (cambiados, sin_guardar)
}

struct DeQuien<'a> {
    antes: Option<BTreeMap<String, (&'a str, &'a str)>>,
    despues: Option<BTreeMap<String, (&'a str, &'a str)>>,
    tocados: Vec<String>,
}

impl<'a> DeQuien<'a> {
    fn de(turno: &'a Turno) -> Self {
        Self {
            antes: turno.antes.as_ref().map(por_nombre),
            despues: turno.despues.as_ref().map(por_nombre),
            tocados: turno.tocados.iter().map(|ruta| ruta.to_lowercase()).collect(),
        }
    }
}

fn de_quien(clave: &str, es: Option<&str>, turnos: &[DeQuien]) -> Mano {
    let en = |foto: &Option<BTreeMap<String, (&str, &str)>>| foto.as_ref().map(|foto| foto.get(clave).map(|uno| uno.1.to_string()));
    let toca = |turno: &&DeQuien| turno.tocados.iter().any(|tocado| tocado == clave);
    let Some(ultimo) = turnos.iter().rposition(|turno| toca(&turno)) else {
        let cambia = turnos.iter().any(|turno| matches!((en(&turno.antes), en(&turno.despues)), (Some(a), Some(b)) if a != b));
        return if cambia { Mano::Mientras } else { Mano::Otra };
    };
    // Si Lup se cerró a mitad de ese turno no hay foto de cómo lo dejó: se da por suyo, que siempre se puede deshacer.
    let luego = en(&turnos[ultimo].despues).is_some_and(|dejo| dejo.as_deref() != es);
    let entre_medias = turnos[..=ultimo]
        .windows(2)
        .any(|dos| matches!((en(&dos[0].despues), en(&dos[1].antes)), (Some(dejo), Some(encontro)) if dejo != encontro));
    if luego || entre_medias { Mano::Despues } else { Mano::Suya }
}

/// Uno que ya no está y otro nuevo que dice lo mismo: se ha movido. Solo si no hay duda de cuál es cuál.
fn empareja(cambiados: &mut [Cambiado]) {
    let mut faltan: HashMap<String, Vec<usize>> = HashMap::new();
    let mut nuevos: HashMap<String, Vec<usize>> = HashMap::new();
    for (ix, uno) in cambiados.iter().enumerate() {
        match (&uno.antes, &uno.ahora) {
            (Some(era), None) => faltan.entry(era.clone()).or_default().push(ix),
            (None, Some(es)) => nuevos.entry(es.clone()).or_default().push(ix),
            _ => {}
        }
    }
    for (huella, falta) in faltan {
        if let ([falta], Some([nuevo])) = (falta.as_slice(), nuevos.get(&huella).map(Vec::as_slice)) {
            let (de, a) = (cambiados[*falta].ruta.clone(), cambiados[*nuevo].ruta.clone());
            // Los dos son el mismo cambio: si uno es de ella, el otro también.
            let mano = cambiados[*falta].mano.min(cambiados[*nuevo].mano);
            (cambiados[*falta].pareja, cambiados[*falta].mano) = (Some(a), mano);
            (cambiados[*nuevo].pareja, cambiados[*nuevo].mano) = (Some(de), mano);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hojas(pares: &[(&str, &str)]) -> Hojas {
        pares.iter().map(|(ruta, huella)| (ruta.to_string(), huella.to_string())).collect()
    }

    fn rutas(cambiados: &[Cambiado]) -> Vec<(&str, Option<&str>)> {
        cambiados.iter().map(|uno| (uno.ruta.as_str(), uno.antes.as_deref())).collect()
    }

    #[test]
    fn un_cambio_de_mayusculas_no_borra_nada() {
        let (cambiados, _) = que_ha_cambiado(&hojas(&[("Leeme.md", "1")]), &hojas(&[("LEEME.md", "1")]), &[], &[]);
        assert_eq!(cambiados, []);
        let (cambiados, _) = que_ha_cambiado(&hojas(&[("Leeme.md", "1")]), &hojas(&[("LEEME.md", "2")]), &[], &[]);
        assert_eq!(rutas(&cambiados), [("Leeme.md", Some("1"))]);
    }

    #[test]
    fn lo_que_no_se_guardo_ni_se_devuelve_ni_se_borra() {
        let antes = hojas(&[("video.mp4", "~10-1"), ("quieto.bin", "~5-1"), ("era.txt", "1")]);
        let ahora = hojas(&[("video.mp4", "~11-2"), ("quieto.bin", "~5-1"), ("nuevo.iso", "~99-3"), ("era.txt", "~50-2")]);
        let (cambiados, sin_guardar) = que_ha_cambiado(&antes, &ahora, &[], &[]);
        assert_eq!((rutas(&cambiados), sin_guardar), (vec![("era.txt", Some("1"))], vec!["video.mp4".into(), "nuevo.iso".into()]));
    }

    #[test]
    fn si_otro_chat_dice_que_lo_ha_tocado_no_es_solo_de_ella() {
        let (antes, ahora) = (hojas(&[("a", "1"), ("b", "1"), ("c", "1")]), hojas(&[("a", "2"), ("b", "2"), ("c", "2")]));
        let (tocados, ajenos) = (["a".to_string(), "c".into()], ["A".to_string(), "b".into()]);
        let turno = Turno { antes: Some(antes.clone()), despues: Some(ahora.clone()), tocados: &tocados };
        let (cambiados, _) = que_ha_cambiado(&antes, &ahora, &[turno], &ajenos);
        let manos: Vec<_> = cambiados.iter().map(|uno| (uno.ruta.as_str(), uno.mano)).collect();
        assert_eq!(manos, [("c", Mano::Suya), ("b", Mano::Otra), ("a", Mano::Despues)]);
    }

    #[test]
    fn uno_movido_son_dos_cambios_que_van_juntos() {
        let (antes, ahora) = (hojas(&[("a.rs", "1"), ("x", "7"), ("y", "7")]), hojas(&[("src/a.rs", "1"), ("z", "7")]));
        let tocados = ["src/a.rs".to_string()];
        let turno = Turno { antes: Some(antes.clone()), despues: Some(ahora.clone()), tocados: &tocados };
        let (cambiados, _) = que_ha_cambiado(&antes, &ahora, &[turno], &[]);
        let de = |ruta: &str| cambiados.iter().find(|uno| uno.ruta == ruta).map(|uno| (uno.mano, uno.pareja.as_deref())).unwrap();
        assert_eq!((de("a.rs"), de("src/a.rs")), ((Mano::Suya, Some("src/a.rs")), (Mano::Suya, Some("a.rs"))));
        // Con dos iguales que faltan no se sabe cuál es el que se ha movido.
        assert_eq!((de("x"), de("z")), ((Mano::Mientras, None), (Mano::Mientras, None)));
    }
}
