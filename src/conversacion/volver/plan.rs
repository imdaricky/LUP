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
use crate::idioma::{di, t};
use crate::piezas::ruta_corta;
use crate::puntos::{Mano, Mirado};
use crate::volver::copia::Copia;
use crate::volver::programa::{AQuien, NoVuelve};
use crate::volver::punto::{self, Hecho, Punto, Tocado};
use crate::volver::vuelve::{Archivo, Quien, Vuelto, los_de_lup, los_que_faltan, que_volveria};
use crate::volver::{Corte, Tramo};

pub const YA_NO: &str = "Ese mensaje ya no está en lo que guarda Claude: no se puede seguir desde ahí.";
const SIN_COPIAS: &str = "Los archivos se quedan como están: Claude no guarda cómo estaban en ese mensaje.";
const SIN_CAMBIOS: &str = "Desde ese mensaje no ha cambiado ningún archivo con sus herramientas.";
const TODO_IGUAL: &str = "Desde ese mensaje no ha cambiado ningún archivo de la carpeta.";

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
    /// Quién los devuelve. Sin nadie, no hay archivos que devolver, y se dice por qué.
    pub quien: Option<Quien>,
    pub sin_archivos: Option<String>,
    /// Han cambiado y no hay copia de cómo estaban.
    pub sin_copia: Vec<String>,
    pub hecho: Hecho,
    /// Los que cambiaron mientras trabajaba y no consta de quién son vuelven también: lanzó órdenes, y no había nadie más.
    pub mientras_vuelven: bool,
    /// Los que la persona quiere al revés de como venían: que vuelvan, o que se queden.
    pub al_reves: HashSet<PathBuf>,
    /// Lo que está desplegado: un archivo, un grupo, lo que no se deshace.
    pub abierto: Option<usize>,
    pub ve_mientras: bool,
    pub ve_ajenos: bool,
    pub ve_lo_hecho: bool,
    /// Lo que se intentó desde ese mensaje, y si hay que contárselo.
    pub intentado: Option<String>,
    pub se_lo_cuenta: bool,
    pub foco: Option<FocusHandle>,
    pub desde: Option<Instant>,
}

impl Plan {
    /// Solo con lo hablado: lo de los archivos se mira después.
    pub fn de_lo_hablado(numero: String, texto: String, se_van: usize, corte: Corte, hilo: &HiloGuardado) -> Self {
        Self {
            numero,
            texto,
            se_van,
            sesion: hilo.sesion.clone().unwrap_or_default(),
            corte,
            antes: hilo.antes.clone(),
            imagenes: vec![],
            archivos: vec![],
            quien: None,
            sin_archivos: None,
            sin_copia: vec![],
            hecho: Hecho::default(),
            mientras_vuelven: false,
            al_reves: HashSet::new(),
            abierto: None,
            ve_mientras: false,
            ve_ajenos: false,
            ve_lo_hecho: false,
            intentado: None,
            se_lo_cuenta: false,
            foco: None,
            desde: None,
        }
    }

    /// Lo que hay de ese mensaje en lo que guarda Lup. `tocados`: los que dice Claude, con sus copias, por si alguno falta.
    pub fn con_lo_de_lup(&mut self, mirado: &Mirado, tocados: &[Tocado], copias: &Path, hilo: &HiloGuardado) {
        let (mut archivos, mut no) = los_de_lup(mirado);
        let faltan = los_que_faltan(tocados, &archivos, copias);
        let proyecto = &mirado.raiz;
        no.retain(|ruta| !faltan.iter().any(|uno| punto::mismo(&uno.ruta, &crate::disco::entera(proyecto, ruta))));
        archivos.extend(faltan);
        // Lo de ella primero, y al final lo que no consta que sea suyo.
        archivos.sort_by_key(|archivo| archivo.mano);
        self.mientras_vuelven = !mirado.acompanada && !(self.hecho.ordenes.is_empty() && self.hecho.agentes.is_empty());
        self.quien = Some(Quien::Lup(proyecto.clone()));
        self.pon_los_archivos(archivos, di(TODO_IGUAL), hilo);
        self.sin_copia = no;
    }

    fn pon_los_archivos(&mut self, mut archivos: Vec<Archivo>, ninguno: &str, hilo: &HiloGuardado) {
        // Lo que cambió al volver otra vez, hace un momento, no lo ha cambiado nadie.
        let dejados: Vec<Copia> = hilo.vueltas.iter().rev().filter_map(|vuelta| Copia::abre(vuelta.copia.as_ref()?)).collect();
        for archivo in archivos.iter_mut().filter(|archivo| matches!(archivo.mano, Mano::Despues | Mano::Otra)) {
            if dejados.iter().find_map(|copia| copia.sigue_igual(&archivo.ruta)) == Some(true) {
                archivo.mano = Mano::Suya;
            }
        }
        self.sin_archivos = archivos.is_empty().then(|| ninguno.into());
        self.archivos = archivos;
    }

    pub fn vuelve(&self, archivo: &Archivo) -> bool {
        let de_suyo = match archivo.mano {
            Mano::Suya => true,
            Mano::Mientras => self.mientras_vuelven,
            Mano::Despues | Mano::Otra => false,
        };
        de_suyo != self.al_reves.contains(&archivo.ruta)
    }

    /// Cambia de idea con esos. Uno que se ha movido va siempre con su pareja.
    pub fn al_contrario(&mut self, rutas: Vec<PathBuf>) {
        let parejas = self.archivos.iter().filter(|archivo| rutas.contains(&archivo.ruta)).filter_map(|archivo| archivo.pareja.clone());
        let todas: HashSet<PathBuf> = parejas.chain(rutas.iter().cloned()).collect();
        for ruta in todas {
            if !self.al_reves.remove(&ruta) {
                self.al_reves.insert(ruta);
            }
        }
    }

    /// Los que no vuelven: no consta que los cambiara ella, o alguien los ha cambiado después.
    pub fn se_quedan(&self) -> Vec<PathBuf> {
        self.archivos.iter().filter(|archivo| !self.vuelve(archivo)).map(|archivo| archivo.ruta.clone()).collect()
    }

    /// Uno que se ha movido cuenta una vez.
    pub fn cuantos_vuelven(&self) -> usize {
        self.archivos.iter().filter(|archivo| self.vuelve(archivo) && !archivo.es_la_sombra()).count()
    }

    pub fn cuantos_son(&self, rutas: &[PathBuf]) -> usize {
        rutas.len() - self.archivos.iter().filter(|archivo| archivo.es_la_sombra() && rutas.contains(&archivo.ruta)).count()
    }

    /// Lo que la IA tiene que saber antes del mensaje siguiente. Nada, si lo que recuerda cuadra con lo que hay.
    pub fn nota(&self, que: Que, vuelto: &Vuelto, proyecto: &Path) -> Option<String> {
        const MIRA: &str = "Mira cómo está cada archivo antes de cambiarlo.";
        if que == Que::Archivos {
            let cuales = enumera(&vuelto.archivos, proyecto, 20);
            return (!cuales.is_empty()).then(|| {
                t!(
                    "La persona ha devuelto estos archivos a como estaban antes de su mensaje {}: {cuales}. Lo que \
                     recuerdas de ellos ya no vale. {MIRA}",
                    super::en_corto(&self.texto),
                    MIRA = di(MIRA)
                )
            });
        }
        let suyos = self.archivos.iter().map(|archivo| archivo.ruta.clone());
        let sin_copia = self.sin_copia.iter().map(|ruta| crate::disco::entera(proyecto, ruta));
        let no_han_vuelto: Vec<PathBuf> = suyos.filter(|ruta| !vuelto.archivos.contains(ruta)).chain(sin_copia).collect();
        let mut dice = vec![];
        if !no_han_vuelto.is_empty() {
            dice.push(t!("Estos siguen como quedaron después: {}.", enumera(&no_han_vuelto, proyecto, 20)));
        } else if self.quien.is_none() {
            // Sin copias no se sabe cuáles eran.
            dice.push(t!("Los archivos no han vuelto atrás: siguen como quedaron después.").into());
        }
        if !self.hecho.nada() {
            let donde = if matches!(self.quien, Some(Quien::Lup(_))) { t!(" fuera de la carpeta") } else { "" };
            dice.push(t!("Lo que se hizo{donde} con órdenes de consola, con agentes o en otros programas sigue hecho."));
        }
        let aviso = (!dice.is_empty()).then(|| {
            t!("La persona ha vuelto a este punto de la conversación y lo que vino después ya no lo ves. {} {MIRA}", dice.join(" "), MIRA = di(MIRA))
        });
        super::juntas([aviso, self.intentado.clone().filter(|_| self.se_lo_cuenta)])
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
        n if n > tope => t!("{} y {} más", nombres[..tope].join(", "), n - tope),
        n => t!("{} y {}", nombres[..n - 1].join(", "), nombres[n - 1]),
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

/// Las copias que guardó Lup de ese mensaje, o por qué no las hay.
pub type LoDeLup = Result<Mirado, String>;

/// Lo de los archivos, con una IA que no los guarda.
pub fn con_archivos(mut plan: Plan, hilo: &HiloGuardado, de_lup: LoDeLup) -> Plan {
    match de_lup {
        Ok(mirado) => plan.con_lo_de_lup(&mirado, &[], Path::new(""), hilo),
        Err(porque) => plan.sin_archivos = Some(t!("Los archivos se quedan como están. {porque}")),
    }
    plan
}

/// Lo mismo con Claude. Lo mira todo sin tocar nada. Si lo de los archivos lo tiene que decir él, tarda lo que tarda en
/// abrirse: medio segundo.
pub fn piensa(hilo: &HiloGuardado, numero: &str, texto: String, se_van: usize, claude: PathBuf, de_lup: LoDeLup) -> Result<Plan, String> {
    let (sesion, antes, punto) = donde_esta(hilo, numero).ok_or(di(YA_NO))?;
    let corte = Corte { hasta: punto.hasta.clone(), antes_de: Some(numero.into()), resumio: punto.resumio.clone() };
    let mut plan = Plan {
        antes,
        imagenes: adjuntos(&punto.imagenes),
        hecho: punto.hecho,
        sin_archivos: None,
        sesion: sesion.clone(),
        ..Plan::de_lo_hablado(numero.into(), texto, se_van, corte, hilo)
    };
    let copias = historial::copias_de(&sesion).unwrap_or_default();
    if let Ok(mirado) = de_lup {
        plan.con_lo_de_lup(&mirado, &punto.archivos, &copias, hilo);
        return Ok(plan);
    }
    if hilo.sesion.as_ref() != Some(&sesion) {
        // Lo de después está en otra conversación: Claude solo devolvería lo que tocó en esta.
        plan.sin_archivos = Some(di(SIN_COPIAS).into());
        return Ok(plan);
    }
    let a_quien = AQuien { claude, proyecto: hilo.proyecto.clone(), sesion, numero: numero.into() };
    match que_volveria(&a_quien, &punto.archivos, &copias) {
        Ok(archivos) => {
            plan.pon_los_archivos(archivos, di(SIN_CAMBIOS), hilo);
            plan.quien = Some(Quien::Claude(a_quien));
        }
        Err(NoVuelve::SinCopias) => plan.sin_archivos = Some(di(SIN_COPIAS).into()),
        Err(NoVuelve::Falla(porque)) => {
            plan.sin_archivos = Some(t!("Los archivos se quedan como están: no se han podido mirar. {porque}"));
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
        let mut plan = Plan::de_lo_hablado("m1".into(), "Haz pan".into(), 1, Corte::default(), &hilo);
        let suyo = |nombre: &str, mano| Archivo::de_mentira(&format!("C:\\pan\\{nombre}"), mano);
        plan.archivos = vec![suyo("a.md", Mano::Suya), suyo("b.md", Mano::Despues)];
        plan.quien = Some(Quien::Lup("C:\\pan".into()));
        plan
    }

    fn vuelto(nombres: &[&str]) -> Vuelto {
        Vuelto { archivos: nombres.iter().map(|nombre| format!("C:\\pan\\{nombre}").into()).collect(), ..Vuelto::default() }
    }

    #[test]
    fn lo_que_ha_cambiado_la_persona_se_queda_si_no_dice_otra_cosa() {
        let mut plan = plan();
        assert_eq!((plan.se_quedan(), plan.cuantos_vuelven()), (vec![PathBuf::from("C:\\pan\\b.md")], 1));
        plan.al_contrario(vec!["C:\\pan\\b.md".into()]);
        assert_eq!((plan.se_quedan(), plan.cuantos_vuelven()), (vec![], 2));
    }

    #[test]
    fn lo_que_no_consta_vuelve_si_lanzo_ordenes_y_los_movidos_van_juntos() {
        let mut plan = plan();
        let suyo = |nombre: &str, mano, pareja: Option<&str>| {
            let mut uno = Archivo::de_mentira(&format!("C:\\pan\\{nombre}"), mano);
            uno.pareja = pareja.map(|otro| format!("C:\\pan\\{otro}").into());
            uno
        };
        let (falta, mut nuevo) = (suyo("uno.md", Mano::Mientras, Some("otro/uno.md")), suyo("otro/uno.md", Mano::Mientras, Some("uno.md")));
        nuevo.cambio.como = crate::motor::herramienta::Como::Borra;
        plan.archivos = vec![falta, nuevo, suyo("c.md", Mano::Otra, None)];
        assert_eq!(plan.cuantos_vuelven(), 0);
        plan.mientras_vuelven = true;
        assert_eq!((plan.cuantos_vuelven(), plan.se_quedan()), (1, vec![PathBuf::from("C:\\pan\\c.md")]));
        plan.al_contrario(vec!["C:\\pan\\uno.md".into()]);
        assert_eq!((plan.cuantos_vuelven(), plan.se_quedan().len()), (0, 3));
        plan.al_contrario(vec!["C:\\pan\\uno.md".into(), "C:\\pan\\otro/uno.md".into()]);
        assert_eq!(plan.cuantos_vuelven(), 1);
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
        assert!(plan.nota(Que::Todo, &vuelto(&["a.md", "b.md"]), proyecto).unwrap().contains("fuera de la carpeta con órdenes"));
        // Lo que se intentó solo se cuenta si la persona lo ha pedido.
        plan.hecho = Hecho::default();
        plan.intentado = Some("Falló: cargo test".into());
        assert_eq!(plan.nota(Que::Todo, &vuelto(&["a.md", "b.md"]), proyecto), None);
        plan.se_lo_cuenta = true;
        assert_eq!(plan.nota(Que::Todo, &vuelto(&["a.md", "b.md"]), proyecto), plan.intentado);
        plan.se_lo_cuenta = false;
        // Sin saber cuáles eran, se dice que ninguno ha vuelto.
        (plan.archivos, plan.quien) = (vec![], None);
        assert!(plan.nota(Que::Hablado, &vuelto(&[]), proyecto).unwrap().contains("Los archivos no han vuelto atrás"));
    }

    #[test]
    fn de_muchos_archivos_se_nombran_unos_pocos() {
        let rutas: Vec<PathBuf> = (1..=5).map(|n| format!("C:\\pan\\{n}.md").into()).collect();
        let dice = |cuantos: usize| nombres(&rutas[..cuantos], Path::new("C:\\pan"));
        assert_eq!([dice(1), dice(2), dice(5)], ["1.md", "1.md y 2.md", "1.md, 2.md, 3.md y 2 más"]);
    }
}
