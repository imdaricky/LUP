//! Lo que va a pasar al volver a un mensaje, listo para enseñarlo, y lo que después hay que contarle a la IA: ella no
//! ve lo que se ha dejado de recordar, pero en el disco puede seguir estando.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui_kit::{FocusHandle, Image, ImageFormat};

use super::super::Adjunto;
use super::Que;
use crate::charla::{Paso, Pieza};
use crate::guardado::HiloGuardado;
use crate::historial;
use crate::motor::herramienta::{Clase, describe};
use crate::piezas::ruta_corta;
use crate::volver::copia::Copia;
use crate::volver::diario::los_que_nombra;
use crate::volver::programa::{AQuien, NoVuelve};
use crate::volver::punto::{self, Hecho, Punto, mismo};
use crate::volver::vuelve::{Archivo, Quien, Vuelto, los_de_lup, que_volveria};
use crate::volver::{Corte, Tramo};

pub const YA_NO: &str = "Ese mensaje ya no está en lo que guarda Claude: no se puede seguir desde ahí.";
const SIN_COPIAS: &str = "Los archivos se quedan como están: Claude no guarda cómo estaban en ese mensaje.";
const SIN_APUNTAR: &str = "Los archivos se quedan como están: Lup no tiene apuntado cómo estaban en ese mensaje.";
const YA_ESTAN: &str = "Los archivos ya están como entonces.";
const NO_SE_SABE: &str = "Los archivos se quedan como están: no se sabe cómo estaban en ese mensaje.";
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
    /// Quién los devuelve. Sin nadie, no hay archivos que devolver, y se dice por qué.
    pub quien: Option<Quien>,
    pub sin_archivos: Option<String>,
    pub hecho: Hecho,
    /// La IA no sabe olvidar solo el final: empieza otra conversación, y lo de antes se le cuenta por escrito.
    pub se_le_cuenta: bool,
    /// De los que han cambiado después, los que la persona quiere que vuelvan igualmente.
    pub tambien: HashSet<PathBuf>,
    /// Lo que está desplegado: un archivo, o lo que no se deshace.
    pub abierto: Option<usize>,
    pub ve_lo_hecho: bool,
    pub foco: Option<FocusHandle>,
    pub desde: Option<Instant>,
}

impl Plan {
    /// Con lo hablado. Los archivos vienen después, si se sabe cómo estaban.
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
            quien: None,
            sin_archivos: Some(format!(
                "Los archivos se quedan como están: {} no sabe devolverlos.",
                hilo.ia.nombre()
            )),
            hecho: Hecho::default(),
            se_le_cuenta: false,
            tambien: HashSet::new(),
            abierto: None,
            ve_lo_hecho: false,
            foco: None,
            desde: None,
        }
    }

    /// Con lo que Lup ha ido apuntando. `piezas` es lo hablado desde ese mensaje: si ahí consta un archivo que en lo
    /// apuntado no está, es que no se pudo apuntar, y hay que decirlo.
    pub fn con_lo_apuntado(self, punto: Option<Punto>, copias: &Path, piezas: &[Pieza], proyecto: &Path) -> Self {
        let Some(punto) = punto else { return Self { sin_archivos: Some(SIN_APUNTAR.into()), ..self } };
        let mut hecho = punto.hecho;
        let (archivos, no) = los_de_lup(&punto.archivos, &hecho.archivos, copias);
        hecho.archivos = no;
        for ruta in los_que_ha_cambiado(piezas, proyecto) {
            let consta = punto.archivos.iter().map(|uno| &uno.ruta).chain(&hecho.archivos).any(|otra| mismo(otra, &ruta));
            if !consta {
                hecho.archivos.push(ruta);
            }
        }
        let sin_archivos = match (archivos.is_empty(), punto.archivos.is_empty(), hecho.archivos.is_empty()) {
            (false, ..) => None,
            (_, _, false) => Some(NO_SE_SABE),
            (_, false, _) => Some(YA_ESTAN),
            _ => Some(SIN_CAMBIOS),
        };
        Self { archivos, hecho, quien: Some(Quien::Lup), sin_archivos: sin_archivos.map(Into::into), ..self }
    }

    /// Que ese vuelva también, o que se quede, con los otros sitios por los que ha pasado.
    pub fn cambia_de_idea(&mut self, ruta: &Path) {
        let con = self.archivos.iter().find(|archivo| archivo.ruta == ruta).map(|archivo| archivo.con.clone()).unwrap_or_default();
        let vuelve = !self.tambien.contains(ruta);
        let juntos = self.archivos.iter().map(|archivo| &archivo.ruta).filter(|otra| *otra == ruta || con.iter().any(|con| mismo(con, otra)));
        for uno in juntos.cloned().collect::<Vec<_>>() {
            if vuelve { self.tambien.insert(uno) } else { self.tambien.remove(&uno) };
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
        let suyos = self.archivos.iter().map(|archivo| &archivo.ruta).chain(&self.hecho.archivos);
        let no_han_vuelto: Vec<PathBuf> = suyos.filter(|ruta| !vuelto.archivos.contains(ruta)).cloned().collect();
        let mut dice = vec![];
        if !no_han_vuelto.is_empty() {
            dice.push(format!("Estos siguen como quedaron después: {}.", enumera(&no_han_vuelto, proyecto, 20)));
        } else if self.quien.is_none() {
            // Sin copias no se sabe cuáles eran.
            dice.push("Los archivos no han vuelto atrás: siguen como quedaron después.".into());
        }
        if !self.hecho.solo_archivos() {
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

/// Los que dice haber cambiado, y le ha salido bien.
fn los_que_ha_cambiado(piezas: &[Pieza], proyecto: &Path) -> Vec<PathBuf> {
    let suyos = piezas.iter().filter_map(|pieza| match pieza {
        Pieza::Paso(paso) if paso.resultado.as_ref().is_some_and(|fin| !fin.error) => Some(paso),
        _ => None,
    });
    let edita = suyos.filter(|paso| describe(&paso.nombre, &paso.entrada).clase == Clase::Edicion);
    // Alguna dice un título donde va el archivo: eso no está en el disco. De los que cuenta uno a uno no hay duda.
    let de_verdad = |paso: &Paso, ruta: &PathBuf| paso.entrada["archivos"].is_array() || ruta.is_file();
    edita.flat_map(|paso| los_que_nombra(&paso.entrada, proyecto).into_iter().filter(|ruta| de_verdad(paso, ruta))).collect()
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
            plan.quien = Some(Quien::Claude(a_quien));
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
        plan.quien = Some(Quien::Lup);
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
        // Los dos sitios de uno que se ha movido van juntos.
        plan.archivos.iter_mut().for_each(|archivo| archivo.otra_mano = true);
        plan.archivos[0].con = vec!["c:\\pan\\B.md".into()];
        plan.tambien.clear();
        plan.cambia_de_idea(Path::new("C:\\pan\\a.md"));
        assert_eq!(plan.cuantos_vuelven(), 2);
        plan.cambia_de_idea(Path::new("C:\\pan\\a.md"));
        assert_eq!(plan.cuantos_vuelven(), 0);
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
        (plan.archivos, plan.quien) = (vec![], None);
        assert!(plan.nota(Que::Hablado, &vuelto(&[]), proyecto).unwrap().contains("Los archivos no han vuelto atrás"));
    }

    #[test]
    fn lo_que_no_se_pudo_apuntar_se_dice() {
        let casa = crate::volver::antes::pruebas::Casa::nueva("plan");
        let proyecto = casa.sitio();
        ["a.md", "no quiso.md"].iter().for_each(|nombre| std::fs::write(proyecto.join(nombre), "x").unwrap());
        let paso = |ruta: &str, error| {
            Pieza::Paso(crate::charla::Paso {
                id: ruta.into(),
                nombre: "Edit".into(),
                entrada: json!({"file_path": ruta}),
                resultado: Some(crate::charla::Fin { texto: String::new(), error }),
                ayudante: vec![],
            })
        };
        let piezas = [paso("a.md", false), paso("no quiso.md", true), paso("Edita a.md", false)];
        let con = |punto| plan().con_lo_apuntado(punto, Path::new("no está"), &piezas, proyecto);
        let sin_nada = con(None);
        assert!(sin_nada.archivos.is_empty() || sin_nada.quien.is_some());
        assert_eq!(sin_nada.sin_archivos.as_deref(), Some(SIN_APUNTAR));
        // Hay algo apuntado de ese mensaje, pero no ese archivo.
        let coja = con(Some(Punto::default()));
        assert_eq!((coja.hecho.archivos.as_slice(), coja.sin_archivos.as_deref()), (&[proyecto.join("a.md")][..], Some(NO_SE_SABE)));
        assert!(coja.nota(Que::Hablado, &vuelto(&[]), proyecto).unwrap().contains("siguen como quedaron después: a.md."));
        let nada = plan().con_lo_apuntado(Some(Punto::default()), Path::new("no está"), &[], proyecto);
        assert_eq!(nada.sin_archivos.as_deref(), Some(SIN_CAMBIOS));
    }

    #[test]
    fn de_muchos_archivos_se_nombran_unos_pocos() {
        let rutas: Vec<PathBuf> = (1..=5).map(|n| format!("C:\\pan\\{n}.md").into()).collect();
        let dice = |cuantos: usize| nombres(&rutas[..cuantos], Path::new("C:\\pan"));
        assert_eq!([dice(1), dice(2), dice(5)], ["1.md", "1.md y 2.md", "1.md, 2.md, 3.md y 2 más"]);
    }
}
