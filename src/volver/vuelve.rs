// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que va a pasar al volver y, si la persona dice que sí, hacerlo: primero una copia de cómo está todo, luego vuelven
//! los archivos y al final se mira en el disco que de verdad han vuelto.
//!
//! Los devuelve Lup, con lo que guardó al empezar el turno (`crate::puntos`). De un chat de antes de que lo guardara, si es
//! de Claude, los devuelve Claude.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::copia::{self, Copia};
use super::programa::{AQuien, NoVuelve};
use super::punto::{Tocado, mismo, sin_vuelta};
use crate::idioma::{di, t};
use crate::motor::herramienta::{Cambio, Como, Signo, compara, resume};
use crate::puntos::{Almacen, Mano, Mirado, huella};

/// Las líneas que se dejan sin cambiar alrededor de cada cambio, al enseñarlo.
const ALREDEDOR: usize = 3;
/// De ahí para arriba no se compara línea a línea.
const CABE: usize = 3 << 20;
/// Lo que se compara entre todos: con muchos, los últimos se enseñan sin sus líneas.
const ENTRE_TODOS: usize = 8 << 20;

/// Quién tiene cómo estaban.
#[derive(Debug, Clone)]
pub enum Quien {
    /// De entonces no hay nada de Lup: lo sabe Claude.
    Claude(AQuien),
    /// Lup, con la carpeta en la que lo guardó.
    Lup(PathBuf),
}

/// Un archivo que volvería.
#[derive(Debug, Clone, PartialEq)]
pub struct Archivo {
    pub ruta: PathBuf,
    /// Lo que le pasaría al volver.
    pub cambio: Cambio,
    /// Quién lo ha dejado como está.
    pub mano: Mano,
    /// Es el mismo archivo en otro sitio, y van los dos juntos.
    pub pareja: Option<PathBuf>,
    /// Cómo estaba al mirarlo. Si cambia antes de que la persona diga que sí, hay que mirarlo otra vez.
    huella: Option<String>,
    /// Cómo tiene que quedar, si se sabe.
    era: Era,
}

#[derive(Debug, Clone, PartialEq)]
enum Era {
    NoSeSabe,
    NoEstaba,
    Estaba(Vec<u8>),
    /// Está en lo que guarda Lup, con esa huella: no se trae hasta que hace falta.
    Guardado(Almacen, String),
}

impl Archivo {
    /// Lo deja como estaba.
    fn vuelve(&self) -> Result<(), String> {
        let falla = |error: std::io::Error| t!("{} no se deja escribir: {error}.", self.ruta.display());
        match &self.era {
            Era::Estaba(era) => copia::deja(&self.ruta, Some(era)).map_err(falla),
            Era::NoEstaba => copia::deja(&self.ruta, None).map_err(falla),
            Era::NoSeSabe => Ok(()),
            Era::Guardado(almacen, cual) => {
                let era = almacen.saca(cual);
                let era = era.map_err(|error| t!("Ya no está guardado cómo estaba {}: {error}.", self.ruta.display()))?;
                copia::deja(&self.ruta, Some(&era)).map_err(falla)
            }
        }
    }

    /// De los dos que son el mismo en otro sitio, el que se ha quedado donde no estaba: con el otro basta para decirlo.
    pub fn es_la_sombra(&self) -> bool {
        self.pareja.is_some() && self.cambio.como == Como::Borra
    }
}

#[cfg(test)]
impl Archivo {
    pub fn de_mentira(ruta: &str, mano: Mano) -> Self {
        let cambio = Cambio { ruta: ruta.into(), como: Como::Cambia, lineas: vec![] };
        Self { ruta: ruta.into(), cambio, mano, pareja: None, huella: None, era: Era::NoSeSabe }
    }
}

fn la_de(bytes: &Option<Vec<u8>>) -> Option<String> {
    bytes.as_deref().map(huella)
}

/// Los que volverían según lo que guardó Lup, y los que no se pueden devolver.
pub fn los_de_lup(mirado: &Mirado) -> (Vec<Archivo>, Vec<String>) {
    let (mut archivos, mut no) = (vec![], mirado.sin_guardar.clone());
    let mut cabe = ENTRE_TODOS;
    for cambiado in &mirado.cambiados {
        let entera = |ruta: &str| crate::disco::entera(&mirado.raiz, ruta);
        let ruta = entera(&cambiado.ruta);
        if cruza_un_enlace(&ruta, &mirado.raiz) {
            no.push(cambiado.ruta.clone());
            continue;
        }
        let trae = |cual: &Option<String>| match cual {
            Some(cual) => mirado.almacen.saca(cual).map(Some),
            None => Ok(None),
        };
        // Lo que hay ahora está en la carpeta. Si ha cambiado desde que se miró, puede que Lup lo guardara.
        let lo_de_ahora = || match copia::lee(&ruta) {
            Ok(hay) if la_de(&hay) == cambiado.ahora => Ok(hay),
            _ => trae(&cambiado.ahora),
        };
        let solo_se_dice = || match (&cambiado.antes, &cambiado.ahora) {
            (None, _) => (Como::Borra, vec![]),
            (_, None) => (Como::Nuevo, vec![]),
            _ => (Como::Reescribe, vec![]),
        };
        // Uno que solo se ha movido dice lo mismo: no hay líneas que enseñar.
        let compara = cabe > 0 && cambiado.pareja.is_none();
        let (como, lineas) = match (compara.then(lo_de_ahora), compara.then(|| trae(&cambiado.antes))) {
            (Some(Ok(hay)), Some(Ok(era))) => {
                let pesa = |bytes: &Option<Vec<u8>>| bytes.as_ref().map_or(0, Vec::len);
                cabe = cabe.saturating_sub(pesa(&hay) + pesa(&era));
                que_le_pasa(&hay, &era.map_or(Era::NoEstaba, Era::Estaba))
            }
            _ => solo_se_dice(),
        };
        archivos.push(Archivo {
            cambio: Cambio { ruta: ruta.to_string_lossy().into_owned(), como, lineas },
            mano: cambiado.mano,
            pareja: cambiado.pareja.as_deref().map(entera),
            huella: cambiado.ahora.clone(),
            era: cambiado.antes.clone().map_or(Era::NoEstaba, |cual| Era::Guardado(mirado.almacen.clone(), cual)),
            ruta,
        });
    }
    (archivos, no)
}

/// Los que tocó Claude y Lup no guarda: los de fuera de la carpeta, los que git no mira y los muy grandes. De esos tiene
/// copia él.
pub fn los_que_faltan(tocados: &[Tocado], ya: &[Archivo], copias: &Path) -> Vec<Archivo> {
    let faltan = tocados.iter().filter(|uno| !ya.iter().any(|archivo| mismo(&archivo.ruta, &uno.ruta)));
    let mirados = faltan.filter_map(|uno| mira(uno.ruta.clone(), tocados, copias).ok());
    mirados.filter(|archivo| archivo.era != Era::NoSeSabe && !ha_vuelto(archivo)).collect()
}

/// Entre la carpeta y él hay un enlace a otro sitio, o lo es él: al escribirlo se cambiaría lo que hay allí.
fn cruza_un_enlace(ruta: &Path, raiz: &Path) -> bool {
    let suyas = ruta.ancestors().take_while(|una| *una != raiz);
    suyas.filter_map(|una| una.symlink_metadata().ok()).any(|datos| datos.is_symlink())
}

/// Los archivos que volverían, cada uno con sus líneas. `copias` es la carpeta donde Claude guarda cómo estaban.
pub fn que_volveria(a_quien: &AQuien, tocados: &[Tocado], copias: &Path) -> Result<Vec<Archivo>, NoVuelve> {
    let rutas = a_quien.que_volveria()?;
    rutas.into_iter().map(|ruta| mira(ruta, tocados, copias)).collect()
}

fn mira(ruta: PathBuf, tocados: &[Tocado], copias: &Path) -> Result<Archivo, NoVuelve> {
    let hay = copia::lee(&ruta).map_err(|error| NoVuelve::Falla(t!("No se deja leer {}: {error}", ruta.display())))?;
    let tocado = tocados.iter().find(|uno| mismo(&uno.ruta, &ruta));
    let era = match tocado.map(|uno| &uno.copia) {
        None => Era::NoSeSabe,
        Some(None) => Era::NoEstaba,
        Some(Some(nombre)) => std::fs::read(copias.join(nombre)).map_or(Era::NoSeSabe, Era::Estaba),
    };
    let tarde = tocado.and_then(|uno| uno.cuando).is_some_and(|cuando| cambiado(&ruta) > cuando + 2);
    let despues = tocado.is_some_and(|uno| {
        uno.otra_mano
            || match (&uno.dejo, &hay) {
                (Some(dejo), Some(hay)) => sin_vuelta(&String::from_utf8_lossy(hay)) != *dejo,
                // Lo borró después alguien: no se pisa nada, pero hay que decirlo.
                (_, None) => true,
                // No se sabe cómo lo dejó Claude, pero sí cuándo.
                (None, Some(_)) => tarde,
            }
    });
    let (como, lineas) = que_le_pasa(&hay, &era);
    let cambio = Cambio { ruta: ruta.to_string_lossy().into_owned(), como, lineas };
    let mano = if despues { Mano::Despues } else { Mano::Suya };
    Ok(Archivo { cambio, mano, pareja: None, huella: la_de(&hay), era, ruta })
}

/// Los segundos desde 1970 en que se escribió por última vez.
fn cambiado(ruta: &Path) -> u64 {
    let cuando = std::fs::metadata(ruta).and_then(|datos| datos.modified()).ok();
    cuando.and_then(|cuando| cuando.duration_since(UNIX_EPOCH).ok()).map_or(0, |hace| hace.as_secs())
}

fn que_le_pasa(hay: &Option<Vec<u8>>, era: &Era) -> (Como, Vec<(Signo, String)>) {
    let texto = |bytes: &Vec<u8>| (bytes.len() <= CABE).then(|| std::str::from_utf8(bytes).ok().map(sin_vuelta))?;
    match (hay, era) {
        (_, Era::NoSeSabe | Era::Guardado(..)) => (Como::Reescribe, vec![]),
        (hay, Era::NoEstaba) => {
            let hay = hay.as_ref().and_then(texto);
            (Como::Borra, hay.map(|hay| compara(&hay, "")).unwrap_or_default())
        }
        (None, Era::Estaba(era)) => (Como::Nuevo, texto(era).map(|era| compara("", &era)).unwrap_or_default()),
        (Some(hay), Era::Estaba(era)) => match (texto(hay), texto(era)) {
            (Some(hay), Some(era)) => {
                let lineas = resume(compara(&hay, &era), ALREDEDOR);
                (if lineas.is_empty() { Como::SoloFinales } else { Como::Cambia }, lineas)
            }
            _ => (Como::Reescribe, vec![]),
        },
    }
}

/// Lo que ha pasado al volver.
#[derive(Debug, Default, PartialEq)]
pub struct Vuelto {
    pub archivos: Vec<PathBuf>,
    /// Los que tenían que volver y no han vuelto.
    pub no: Vec<PathBuf>,
    pub copia: PathBuf,
}

/// Los devuelve, menos los de `se_quedan`. Si algo falla antes de empezar no se ha tocado nada, y si falla a medias se
/// deja como estaba.
pub fn vuelve(quien: &Quien, vistos: &[Archivo], se_quedan: &[PathBuf], copias: PathBuf) -> Result<Vuelto, String> {
    match quien {
        Quien::Claude(a_quien) => con_claude(a_quien, vistos, se_quedan, copias),
        Quien::Lup(raiz) => con_lup(raiz, vistos, se_quedan, copias),
    }
}

const OTRA_VEZ: &str = "Los archivos han cambiado mientras lo mirabas. No se ha tocado nada: míralo otra vez.";

fn sin_cambiar(visto: &Archivo) -> bool {
    copia::lee(&visto.ruta).is_ok_and(|hay| la_de(&hay) == visto.huella)
}

fn haz_la_copia(copias: PathBuf, rutas: &[PathBuf]) -> Result<Copia, String> {
    Copia::haz(copias, rutas)
        .map_err(|error| t!("No se ha tocado nada: antes hay que guardar cómo está todo, y no se ha podido. {error}"))
}

fn con_lup(raiz: &Path, vistos: &[Archivo], se_quedan: &[PathBuf], copias: PathBuf) -> Result<Vuelto, String> {
    let mut van: Vec<&Archivo> = vistos.iter().filter(|visto| !se_quedan.contains(&visto.ruta)).collect();
    if !van.iter().all(|visto| sin_cambiar(visto)) {
        return Err(di(OTRA_VEZ).into());
    }
    if let Some(uno) = van.iter().find(|visto| visto.ruta.starts_with(raiz) && cruza_un_enlace(&visto.ruta, raiz)) {
        return Err(t!("{} está ahora detrás de un enlace a otra carpeta. No se ha tocado nada.", uno.ruta.display()));
    }
    let rutas: Vec<PathBuf> = van.iter().map(|visto| visto.ruta.clone()).collect();
    let copia = haz_la_copia(copias, &rutas)?.sin_dejar_vacias(raiz);
    // Primero los que se quitan: puede que donde había un archivo haya ahora una carpeta.
    van.sort_by_key(|visto| visto.era != Era::NoEstaba);
    let hecho = van.iter().try_for_each(|visto| {
        visto.vuelve()?;
        if visto.era == Era::NoEstaba {
            copia::quita_las_vacias(&visto.ruta, raiz);
        }
        Ok(())
    });
    acaba(hecho, &rutas, van, copia)
}

fn con_claude(a_quien: &AQuien, vistos: &[Archivo], se_quedan: &[PathBuf], copias: PathBuf) -> Result<Vuelto, String> {
    let en_claro = |no: NoVuelve| match no {
        NoVuelve::SinCopias => t!("Claude ya no tiene las copias de esos archivos. No se ha tocado nada.").to_string(),
        NoVuelve::Falla(porque) => porque,
    };
    let ahora = a_quien.que_volveria().map_err(en_claro)?;
    let los_mismos = ahora.len() == vistos.len() && ahora.iter().all(|ruta| vistos.iter().any(|visto| visto.ruta == *ruta));
    if !los_mismos || !vistos.iter().all(sin_cambiar) {
        return Err(di(OTRA_VEZ).into());
    }
    let copia = haz_la_copia(copias, &ahora)?;
    // Claude los devuelve todos. Si alguno se tiene que quedar se hace aquí, uno a uno, para no tocarlo ni un momento.
    let van: Vec<&Archivo> = vistos.iter().filter(|visto| !se_quedan.contains(&visto.ruta)).collect();
    let aqui = !se_quedan.is_empty() && van.iter().all(|visto| visto.era != Era::NoSeSabe);
    let hecho = if aqui { van.iter().try_for_each(|visto| visto.vuelve()) } else { a_quien.que_vuelvan().map_err(en_claro) };
    if hecho.is_ok() && !aqui && !copia.repone(se_quedan).is_empty() {
        return Err(t!("Un archivo que se tenía que quedar como estaba no se ha dejado escribir. {}", donde_esta(&copia)));
    }
    acaba(hecho, &ahora, van, copia)
}

/// Si ha salido mal, todo como estaba. Si no, se mira cuáles han vuelto y se apunta cómo han quedado, para deshacerlo.
fn acaba(hecho: Result<(), String>, rutas: &[PathBuf], van: Vec<&Archivo>, mut copia: Copia) -> Result<Vuelto, String> {
    if let Err(porque) = hecho {
        let como_queda = if copia.repone(rutas).is_empty() { t!("Todo sigue como estaba.").into() } else { donde_esta(&copia) };
        return Err(format!("{porque} {como_queda}"));
    }
    let (archivos, no): (Vec<_>, Vec<_>) = van.into_iter().partition(|visto| ha_vuelto(visto));
    let rutas = |vistos: Vec<&Archivo>| vistos.into_iter().map(|visto| visto.ruta.clone()).collect::<Vec<_>>();
    let vuelto = Vuelto { archivos: rutas(archivos), no: rutas(no), copia: copia.carpeta().into() };
    copia
        .han_vuelto(&vuelto.archivos)
        .map_err(|error| t!("Han vuelto, pero no se podrá deshacer desde aquí. {} {error}", donde_esta(&copia)))?;
    Ok(vuelto)
}

fn donde_esta(copia: &Copia) -> String {
    t!("Cómo estaba está guardado en {}", copia.carpeta().display())
}

fn ha_vuelto(visto: &Archivo) -> bool {
    let Ok(hay) = copia::lee(&visto.ruta) else { return false };
    match &visto.era {
        Era::NoEstaba => hay.is_none(),
        Era::Estaba(era) => hay.as_ref() == Some(era),
        Era::Guardado(_, cual) => la_de(&hay).as_ref() == Some(cual),
        Era::NoSeSabe => la_de(&hay) != visto.huella,
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::antes::pruebas::Casa;
    use super::*;

    fn tocado(ruta: &Path, copia: Option<&str>, dejo: Option<&str>) -> Tocado {
        Tocado { ruta: ruta.into(), copia: copia.map(Into::into), dejo: dejo.map(Into::into), cuando: None, otra_mano: false }
    }

    #[test]
    fn de_cada_archivo_se_dice_que_le_pasaria_linea_a_linea() {
        let casa = Casa::nueva("mira");
        let pon = |nombre: &str, dice: &str| {
            std::fs::write(casa.sitio().join(nombre), dice).unwrap();
            casa.sitio().join(nombre)
        };
        pon("c@v1", "uno\r\ndos\r\n");
        let mira = |ruta: &Path, copia, dejo| mira(ruta.into(), &[tocado(ruta, copia, dejo)], casa.sitio()).unwrap();
        let carta = pon("carta.md", "uno\nDOS\n");
        let visto = mira(&carta, Some("c@v1"), Some("uno\nDOS\n"));
        assert_eq!((visto.cambio.como, visto.cambio.cuenta(), visto.mano), (Como::Cambia, (1, 1), Mano::Suya));
        assert_eq!(visto.cambio.lineas[1], (Signo::Quita, "DOS".into()));
        // Alguien le ha añadido algo después.
        let carta = pon("carta.md", "uno\nDOS\ny a mano\n");
        assert_eq!(mira(&carta, Some("c@v1"), Some("uno\nDOS\n")).mano, Mano::Despues);
        // Que Windows le haya puesto sus finales de línea no es que lo haya tocado nadie.
        let carta = pon("carta.md", "uno\r\nDOS\r\n");
        assert_eq!(mira(&carta, Some("c@v1"), Some("uno\nDOS\n")).mano, Mano::Suya);
        let nuevo = pon("nuevo.rs", "a\nb\n");
        assert_eq!(mira(&nuevo, None, Some("a\nb\n")).cambio.como, Como::Borra);
        assert_eq!(mira(&nuevo, None, Some("a\nb\n")).cambio.cuenta(), (0, 2));
        let borrado = casa.sitio().join("ya no está.md");
        let visto = mira(&borrado, Some("c@v1"), Some("x"));
        assert_eq!((visto.cambio.como, visto.cambio.cuenta(), visto.mano), (Como::Nuevo, (2, 0), Mano::Despues));
        // Sin saber cómo estaba se dice que vuelve, y ya está.
        assert_eq!(mira(&nuevo, Some("no está"), None).cambio.como, Como::Reescribe);
    }

    #[test]
    fn con_lo_que_guardo_lup_vuelven_sin_claude_y_se_deshace() {
        use crate::puntos::Cambiado;
        use crate::repo::pruebas::{enlaza, pon};
        let casa = Casa::nueva("vuelve-lup");
        let raiz = casa.sitio().join("obra");
        let almacen = Almacen::de(casa.sitio(), &raiz);
        // Ahora: «a» es una carpeta nueva, «b» ha cambiado, «d» no está, «e» lo cambió la persona y «f» está tras un enlace.
        for (ruta, dice) in [("a/dentro.txt", "nuevo"), ("b.txt", "uno\nDOS\n"), ("e.txt", "a mano"), ("../fuera/f.txt", "ajeno")] {
            pon(&raiz, ruta, dice);
        }
        enlaza(&raiz.join("enlace"), &casa.sitio().join("fuera"));
        let guarda = |dice: &str| Some(almacen.guarda(dice.as_bytes(), false).unwrap());
        let hay = |ruta: &str| std::fs::read(raiz.join(ruta)).ok().map(|bytes| huella(&bytes));
        let uno = |ruta: &str, antes: Option<String>, mano| Cambiado { ruta: ruta.into(), antes, ahora: hay(ruta), mano, pareja: None };
        let cambiados = vec![
            uno("a", guarda("era un archivo"), Mano::Suya),
            uno("a/dentro.txt", None, Mano::Suya),
            uno("b.txt", guarda("uno\ndos\n"), Mano::Suya),
            uno("c/d.txt", guarda("estaba"), Mano::Mientras),
            uno("e.txt", guarda("antes"), Mano::Otra),
            uno("enlace/f.txt", guarda("no"), Mano::Suya),
        ];
        let mirado = Mirado { almacen, raiz: raiz.clone(), cambiados, sin_guardar: vec!["video.mp4".into()], acompanada: false };
        let (archivos, no) = los_de_lup(&mirado);
        assert_eq!((archivos.len(), no), (5, vec!["video.mp4".into(), "enlace/f.txt".into()]));
        assert_eq!((archivos[2].cambio.como, archivos[2].cambio.cuenta()), (Como::Cambia, (1, 1)));
        let (quien, se_quedan) = (Quien::Lup(raiz.clone()), [raiz.join("e.txt")]);
        let copias = |cual: &str| casa.sitio().join(cual);
        // Si alguno ha cambiado desde que se miró, no se toca nada.
        pon(&raiz, "b.txt", "otra cosa");
        assert_eq!(vuelve(&quien, &archivos, &se_quedan, copias("1")), Err(OTRA_VEZ.into()));
        pon(&raiz, "b.txt", "uno\nDOS\n");
        // Y si uno no se deja, todo sigue como estaba.
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            let _cogido = std::fs::File::options().read(true).share_mode(1).open(raiz.join("b.txt")).unwrap();
            let porque = vuelve(&quien, &archivos, &se_quedan, copias("2")).unwrap_err();
            assert!(porque.ends_with("Todo sigue como estaba."), "{porque}");
        }
        let dice = |ruta: &str| std::fs::read_to_string(raiz.join(ruta)).ok();
        assert_eq!((dice("a/dentro.txt").as_deref(), dice("b.txt").as_deref(), dice("c/d.txt")), (Some("nuevo"), Some("uno\nDOS\n"), None));
        let vuelto = vuelve(&quien, &archivos, &se_quedan, copias("3")).unwrap();
        assert_eq!((vuelto.archivos.len(), &vuelto.no), (4, &vec![]));
        let quedan = ["a", "b.txt", "c/d.txt", "e.txt"].map(&dice);
        assert_eq!(quedan.each_ref().map(Option::as_deref), [Some("era un archivo"), Some("uno\ndos\n"), Some("estaba"), Some("a mano")]);
        assert_eq!(Copia::abre(&vuelto.copia).unwrap().deshace().hechos.len(), 4);
        assert_eq!((dice("a/dentro.txt").as_deref(), dice("b.txt").as_deref()), (Some("nuevo"), Some("uno\nDOS\n")));
        assert!(!raiz.join("c").exists() && std::fs::read_to_string(casa.sitio().join("fuera/f.txt")).unwrap() == "ajeno");
        std::fs::remove_dir(raiz.join("enlace")).unwrap();
    }

    #[test]
    fn lo_de_fuera_de_la_carpeta_lo_tiene_claude() {
        let casa = Casa::nueva("vuelve-fuera");
        let pon = |nombre: &str, dice: &str| {
            std::fs::write(casa.sitio().join(nombre), dice).unwrap();
            casa.sitio().join(nombre)
        };
        pon("f@v1", "antes");
        let (fuera, igual, ya, sin) = (pon("fuera.txt", "ahora"), pon("igual.txt", "antes"), pon("ya.txt", "ahora"), pon("sin.txt", "x"));
        let tocados = [tocado(&fuera, Some("f@v1"), None), tocado(&igual, Some("f@v1"), None), tocado(&ya, Some("f@v1"), None), tocado(&sin, Some("no está"), None)];
        let suyos = [Archivo::de_mentira(&ya.to_string_lossy(), Mano::Suya)];
        let faltan = los_que_faltan(&tocados, &suyos, casa.sitio());
        assert_eq!(faltan.iter().map(|uno| &uno.ruta).collect::<Vec<_>>(), [&fuera]);
    }

    #[test]
    fn se_mira_en_el_disco_si_de_verdad_ha_vuelto() {
        let casa = Casa::nueva("vuelto");
        std::fs::write(casa.sitio().join("c@v1"), "uno\r\n").unwrap();
        let carta = casa.sitio().join("carta.md");
        std::fs::write(&carta, "dos").unwrap();
        let visto = mira(carta.clone(), &[tocado(&carta, Some("c@v1"), None)], casa.sitio()).unwrap();
        assert!(!ha_vuelto(&visto));
        visto.vuelve().unwrap();
        assert!(ha_vuelto(&visto));
        let visto = mira(carta.clone(), &[tocado(&carta, None, None)], casa.sitio()).unwrap();
        assert!(!ha_vuelto(&visto));
        visto.vuelve().unwrap();
        assert!(ha_vuelto(&visto));
    }
}
