// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que va a pasar al volver a un mensaje, listo para enseñarlo, y lo que después hay que contarle a la IA: ella no
//! ve lo que se ha dejado de recordar, pero en el disco puede seguir estando.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui_kit::{FocusHandle, Image, ImageFormat};

use super::super::Adjunto;
use super::Que;
use crate::guardado::HiloGuardado;
use crate::historial;
use crate::piezas::ruta_corta;
use crate::volver::copia::Copia;
use crate::volver::programa::{AQuien, NoVuelve};
use crate::volver::punto::{self, Hecho, Punto};
use crate::volver::vuelve::{Archivo, Vuelto, que_volveria};
use crate::volver::{Corte, Tramo};

pub const YA_NO: &str = "Ese mensaje ya no está en lo que guarda Claude: no se puede seguir desde ahí.";
const SIN_COPIAS: &str = "Los archivos se quedan como están: Claude no guarda cómo estaban en ese mensaje.";
const SIN_CAMBIOS: &str = "Desde ese mensaje no ha cambiado ningún archivo con sus herramientas.";

pub struct Plan {
    pub numero: String,
    pub texto: String,
    /// Cuántos mensajes de la persona dejan de estar.
    pub se_van: usize,
    /// En qué conversación está ese mensaje, por dónde se corta y las que hay antes.
    pub sesion: String,
    pub corte: Corte,
    pub antes: Vec<Tramo>,
    pub imagenes: Vec<Adjunto>,
    pub archivos: Vec<Archivo>,
    /// A quién pedir que vuelvan. Sin nadie, no hay archivos que devolver, y se dice por qué.
    pub a_quien: Option<AQuien>,
    pub sin_archivos: Option<String>,
    pub hecho: Hecho,
    /// De los que han cambiado después, los que la persona quiere que vuelvan igualmente.
    pub tambien: HashSet<PathBuf>,
    /// Lo que está desplegado: un archivo, o lo que no se deshace.
    pub abierto: Option<usize>,
    pub ve_lo_hecho: bool,
    pub foco: Option<FocusHandle>,
    pub desde: Option<Instant>,
}

impl Plan {
    /// Para una IA que solo sabe volver en lo hablado.
    pub fn sin_archivos(numero: String, texto: String, se_van: usize, corte: Corte, hilo: &HiloGuardado) -> Self {
        Self {
            numero,
            texto,
            se_van,
            sesion: hilo.sesion.clone().unwrap_or_default(),
            corte,
            antes: hilo.antes.clone(),
            imagenes: vec![],
            archivos: vec![],
            a_quien: None,
            sin_archivos: Some(format!(
                "Los archivos se quedan como están: {} no sabe devolverlos.",
                hilo.ia.nombre()
            )),
            hecho: Hecho::default(),
            tambien: HashSet::new(),
            abierto: None,
            ve_lo_hecho: false,
            foco: None,
            desde: None,
        }
    }

    /// Los que no vuelven: alguien los ha cambiado después, y la persona no ha dicho que sí.
    pub fn se_quedan(&self) -> Vec<PathBuf> {
        let suyos = self.archivos.iter().filter(|archivo| archivo.otra_mano && !self.tambien.contains(&archivo.ruta));
        suyos.map(|archivo| archivo.ruta.clone()).collect()
    }

    pub fn cuantos_vuelven(&self) -> usize {
        self.archivos.len() - self.se_quedan().len()
    }

    /// Lo que la IA tiene que saber antes del mensaje siguiente. Nada, si lo que recuerda cuadra con lo que hay.
    pub fn nota(&self, que: Que, vuelto: &Vuelto, proyecto: &Path) -> Option<String> {
        const MIRA: &str = "Mira cómo está cada archivo antes de cambiarlo.";
        if que == Que::Archivos {
            let cuales = enumera(&vuelto.archivos, proyecto, 20);
            return (!cuales.is_empty()).then(|| {
                format!(
                    "La persona ha devuelto estos archivos a como estaban antes de su mensaje {}: {cuales}. Lo que \
                     recuerdas de ellos ya no vale. {MIRA}",
                    super::en_corto(&self.texto)
                )
            });
        }
        let no_han_vuelto: Vec<PathBuf> =
            self.archivos.iter().map(|archivo| archivo.ruta.clone()).filter(|ruta| !vuelto.archivos.contains(ruta)).collect();
        let mut dice = vec![];
        if !no_han_vuelto.is_empty() {
            dice.push(format!("Estos siguen como quedaron después: {}.", enumera(&no_han_vuelto, proyecto, 20)));
        } else if self.a_quien.is_none() {
            // Sin copias no se sabe cuáles eran.
            dice.push("Los archivos no han vuelto atrás: siguen como quedaron después.".into());
        }
        if !self.hecho.nada() {
            dice.push("Lo que se hizo con órdenes de consola, con agentes o en otros programas sigue hecho.".into());
        }
        (!dice.is_empty()).then(|| {
            format!("La persona ha vuelto a este punto de la conversación y lo que vino después ya no lo ves. {} {MIRA}", dice.join(" "))
        })
    }
}

/// Lo que se le dice a la IA de un hilo que sale de la mitad de otro.
pub const SIGUE_APARTE: &str = "Esta conversación sigue otra desde aquí, y aquella ha seguido por su lado en la misma \
     carpeta. Los archivos pueden no estar como los recuerdas: míralos antes de cambiarlos.";

fn enumera(rutas: &[PathBuf], proyecto: &Path, tope: usize) -> String {
    let nombres: Vec<String> = rutas.iter().map(|ruta| ruta_corta(&ruta.to_string_lossy(), proyecto)).collect();
    match nombres.len() {
        0 => String::new(),
        1 => nombres[0].clone(),
        n if n > tope => format!("{} y {} más", nombres[..tope].join(", "), n - tope),
        n => format!("{} y {}", nombres[..n - 1].join(", "), nombres[n - 1]),
    }
}

/// Para una frase: «carta.md, pan.rs y 4 más».
pub fn nombres(rutas: &[PathBuf], proyecto: &Path) -> String {
    enumera(rutas, proyecto, 3)
}

/// En cuál de sus conversaciones está ese mensaje, las que hay antes de esa, y lo que apuntó Claude de él.
pub fn donde_esta(hilo: &HiloGuardado, numero: &str) -> Option<(String, Vec<Tramo>, Punto)> {
    let mira = |sesion: &str| punto::lee(&historial::archivo_de(&hilo.proyecto, sesion)?, numero);
    if let Some(sesion) = &hilo.sesion
        && let Some(punto) = mira(sesion)
    {
        return Some((sesion.clone(), hilo.antes.clone(), punto));
    }
    hilo.antes.iter().enumerate().rev().find_map(|(ix, tramo)| {
        Some((tramo.sesion.clone(), hilo.antes[..ix].to_vec(), mira(&tramo.sesion)?))
    })
}

/// Las que llevaba un mensaje, otra vez en el cuadro.
pub fn adjuntos(imagenes: &[(String, Vec<u8>)]) -> Vec<Adjunto> {
    let lista = imagenes.iter().filter_map(|(tipo, bytes)| {
        Adjunto::de_imagen(&Image::from_bytes(ImageFormat::from_mime_type(tipo)?, bytes.clone()))
    });
    lista.collect()
}

/// Lo mira todo sin tocar nada. Tarda lo que tarda Claude en abrirse: medio segundo.
pub fn piensa(hilo: &HiloGuardado, numero: &str, texto: String, se_van: usize, claude: PathBuf) -> Result<Plan, String> {
    let (sesion, antes, punto) = donde_esta(hilo, numero).ok_or(YA_NO)?;
    let corte = Corte { hasta: punto.hasta.clone(), antes_de: Some(numero.into()), resumio: punto.resumio.clone() };
    let mut plan = Plan {
        antes,
        imagenes: adjuntos(&punto.imagenes),
        hecho: punto.hecho,
        sin_archivos: None,
        sesion: sesion.clone(),
        ..Plan::sin_archivos(numero.into(), texto, se_van, corte, hilo)
    };
    if hilo.sesion.as_ref() != Some(&sesion) {
        // Lo de después está en otra conversación: Claude solo devolvería lo que tocó en esta.
        plan.sin_archivos = Some(SIN_COPIAS.into());
        return Ok(plan);
    }
    let copias = historial::copias_de(&sesion).unwrap_or_default();
    let a_quien = AQuien { claude, proyecto: hilo.proyecto.clone(), sesion, numero: numero.into() };
    match que_volveria(&a_quien, &punto.archivos, &copias) {
        Ok(archivos) => {
            // Lo que cambió al volver otra vez, hace un momento, no lo ha cambiado nadie.
            let dejados: Vec<Copia> = hilo.vueltas.iter().rev().filter_map(|vuelta| Copia::abre(vuelta.copia.as_ref()?)).collect();
            plan.archivos = archivos;
            for archivo in &mut plan.archivos {
                archivo.otra_mano &= !dejados.iter().find_map(|copia| copia.sigue_igual(&archivo.ruta)).unwrap_or(false);
            }
            plan.sin_archivos = plan.archivos.is_empty().then(|| SIN_CAMBIOS.into());
            plan.a_quien = Some(a_quien);
        }
        Err(NoVuelve::SinCopias) => plan.sin_archivos = Some(SIN_COPIAS.into()),
        Err(NoVuelve::Falla(porque)) => {
            plan.sin_archivos = Some(format!("Los archivos se quedan como están: no se han podido mirar. {porque}"));
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::*;

    fn plan() -> Plan {
        let hilo = json!({"id": 7, "ia": "Claude", "proyecto": "C:\\pan", "titulo": "Carta", "modo": "", "cuando": 0});
        let hilo = serde_json::from_value(hilo).unwrap();
        let mut plan = Plan::sin_archivos("m1".into(), "Haz pan".into(), 1, Corte::default(), &hilo);
        plan.archivos = ["a.md", "b.md"].map(|nombre| Archivo::de_mentira(&format!("C:\\pan\\{nombre}"), nombre == "b.md")).into();
        plan.a_quien = Some(AQuien { claude: "".into(), proyecto: "C:\\pan".into(), sesion: "a".into(), numero: "m1".into() });
        plan
    }

    fn vuelto(nombres: &[&str]) -> Vuelto {
        Vuelto { archivos: nombres.iter().map(|nombre| format!("C:\\pan\\{nombre}").into()).collect(), ..Vuelto::default() }
    }

    #[test]
    fn lo_que_ha_cambiado_la_persona_se_queda_si_no_dice_otra_cosa() {
        let mut plan = plan();
        assert_eq!((plan.se_quedan(), plan.cuantos_vuelven()), (vec![PathBuf::from("C:\\pan\\b.md")], 1));
        plan.tambien.insert("C:\\pan\\b.md".into());
        assert_eq!((plan.se_quedan(), plan.cuantos_vuelven()), (vec![], 2));
    }

    #[test]
    fn a_la_ia_se_le_cuenta_lo_que_no_cuadra_con_lo_que_recuerda() {
        let (mut plan, proyecto) = (plan(), Path::new("C:\\pan"));
        // Todo ha vuelto: no hay nada que contar.
        assert_eq!(plan.nota(Que::Todo, &vuelto(&["a.md", "b.md"]), proyecto), None);
        let nota = plan.nota(Que::Todo, &vuelto(&["a.md"]), proyecto).unwrap();
        assert!(nota.contains("siguen como quedaron después: b.md."), "{nota}");
        let nota = plan.nota(Que::Hablado, &vuelto(&[]), proyecto).unwrap();
        assert!(nota.contains("después: a.md y b.md."), "{nota}");
        let nota = plan.nota(Que::Archivos, &vuelto(&["a.md"]), proyecto).unwrap();
        assert!(nota.contains("antes de su mensaje «Haz pan»: a.md."), "{nota}");
        assert_eq!(plan.nota(Que::Archivos, &vuelto(&[]), proyecto), None);
        plan.hecho.ordenes.push("npm i".into());
        assert!(plan.nota(Que::Todo, &vuelto(&["a.md", "b.md"]), proyecto).unwrap().contains("órdenes de consola"));
        // Sin saber cuáles eran, se dice que ninguno ha vuelto.
        (plan.archivos, plan.a_quien) = (vec![], None);
        assert!(plan.nota(Que::Hablado, &vuelto(&[]), proyecto).unwrap().contains("Los archivos no han vuelto atrás"));
    }

    #[test]
    fn de_muchos_archivos_se_nombran_unos_pocos() {
        let rutas: Vec<PathBuf> = (1..=5).map(|n| format!("C:\\pan\\{n}.md").into()).collect();
        let dice = |cuantos: usize| nombres(&rutas[..cuantos], Path::new("C:\\pan"));
        assert_eq!([dice(1), dice(2), dice(5)], ["1.md", "1.md y 2.md", "1.md, 2.md, 3.md y 2 más"]);
    }
}
