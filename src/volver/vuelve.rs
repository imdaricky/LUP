// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que va a pasar al volver y, si la persona dice que sí, hacerlo: primero una copia de cómo está todo, luego Claude
//! devuelve los suyos y al final se mira en el disco que de verdad han vuelto.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::copia::{self, Copia};
use super::programa::{AQuien, NoVuelve};
use super::punto::{Tocado, mismo, sin_vuelta};
use crate::motor::herramienta::{Cambio, Como, Signo, compara, resume};

/// Las líneas que se dejan sin cambiar alrededor de cada cambio, al enseñarlo.
const ALREDEDOR: usize = 3;
/// De ahí para arriba no se compara línea a línea.
const CABE: usize = 3 << 20;

/// Un archivo que volvería.
#[derive(Debug, Clone, PartialEq)]
pub struct Archivo {
    pub ruta: PathBuf,
    /// Lo que le pasaría al volver.
    pub cambio: Cambio,
    /// Ha cambiado después de que Claude lo tocara: ese trabajo se perdería.
    pub otra_mano: bool,
    /// Cómo estaba al mirarlo. Si cambia antes de que la persona diga que sí, hay que mirarlo otra vez.
    huella: Option<u64>,
    /// Cómo tiene que quedar, si se sabe.
    era: Era,
}

#[derive(Debug, Clone, PartialEq)]
enum Era {
    NoSeSabe,
    NoEstaba,
    Estaba(Vec<u8>),
}

impl Archivo {
    /// Lo deja como estaba, con la copia que guardó Claude.
    fn vuelve(&self) -> Result<(), String> {
        let como = match &self.era {
            Era::Estaba(era) => Some(era.as_slice()),
            Era::NoEstaba => None,
            Era::NoSeSabe => return Ok(()),
        };
        copia::deja(&self.ruta, como).map_err(|error| format!("{} no se deja escribir: {error}.", self.ruta.display()))
    }
}

#[cfg(test)]
impl Archivo {
    pub fn de_mentira(ruta: &str, otra_mano: bool) -> Self {
        let cambio = Cambio { ruta: ruta.into(), como: Como::Cambia, lineas: vec![] };
        Self { ruta: ruta.into(), cambio, otra_mano, huella: None, era: Era::NoSeSabe }
    }
}

fn huella(bytes: &Option<Vec<u8>>) -> Option<u64> {
    bytes.as_ref().map(|bytes| {
        let mut huella = DefaultHasher::new();
        bytes.hash(&mut huella);
        huella.finish()
    })
}

/// Los archivos que volverían, cada uno con sus líneas. `copias` es la carpeta donde Claude guarda cómo estaban.
pub fn que_volveria(a_quien: &AQuien, tocados: &[Tocado], copias: &Path) -> Result<Vec<Archivo>, NoVuelve> {
    let rutas = a_quien.que_volveria()?;
    rutas.into_iter().map(|ruta| mira(ruta, tocados, copias)).collect()
}

fn mira(ruta: PathBuf, tocados: &[Tocado], copias: &Path) -> Result<Archivo, NoVuelve> {
    let hay = copia::lee(&ruta).map_err(|error| NoVuelve::Falla(format!("No se deja leer {}: {error}", ruta.display())))?;
    let tocado = tocados.iter().find(|uno| mismo(&uno.ruta, &ruta));
    let era = match tocado.map(|uno| &uno.copia) {
        None => Era::NoSeSabe,
        Some(None) => Era::NoEstaba,
        Some(Some(nombre)) => std::fs::read(copias.join(nombre)).map_or(Era::NoSeSabe, Era::Estaba),
    };
    let tarde = tocado.and_then(|uno| uno.cuando).is_some_and(|cuando| cambiado(&ruta) > cuando + 2);
    let otra_mano = tocado.is_some_and(|uno| {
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
    Ok(Archivo { cambio, otra_mano, huella: huella(&hay), era, ruta })
}

/// Los segundos desde 1970 en que se escribió por última vez.
fn cambiado(ruta: &Path) -> u64 {
    let cuando = std::fs::metadata(ruta).and_then(|datos| datos.modified()).ok();
    cuando.and_then(|cuando| cuando.duration_since(UNIX_EPOCH).ok()).map_or(0, |hace| hace.as_secs())
}

fn que_le_pasa(hay: &Option<Vec<u8>>, era: &Era) -> (Como, Vec<(Signo, String)>) {
    let texto = |bytes: &Vec<u8>| (bytes.len() <= CABE).then(|| std::str::from_utf8(bytes).ok().map(sin_vuelta))?;
    match (hay, era) {
        (_, Era::NoSeSabe) => (Como::Reescribe, vec![]),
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
pub fn vuelve(a_quien: &AQuien, vistos: &[Archivo], se_quedan: &[PathBuf], copias: PathBuf) -> Result<Vuelto, String> {
    const OTRA_VEZ: &str = "Los archivos han cambiado mientras lo mirabas. No se ha tocado nada: míralo otra vez.";
    let en_claro = |no: NoVuelve| match no {
        NoVuelve::SinCopias => "Claude ya no tiene las copias de esos archivos. No se ha tocado nada.".to_string(),
        NoVuelve::Falla(porque) => porque,
    };
    let ahora = a_quien.que_volveria().map_err(en_claro)?;
    let los_mismos = ahora.len() == vistos.len() && ahora.iter().all(|ruta| vistos.iter().any(|visto| visto.ruta == *ruta));
    let sin_cambiar = |visto: &Archivo| copia::lee(&visto.ruta).is_ok_and(|hay| huella(&hay) == visto.huella);
    if !los_mismos || !vistos.iter().all(sin_cambiar) {
        return Err(OTRA_VEZ.into());
    }
    let mut copia = Copia::haz(copias, &ahora)
        .map_err(|error| format!("No se ha tocado nada: antes hay que guardar cómo está todo, y no se ha podido. {error}"))?;
    // Claude los devuelve todos. Si alguno se tiene que quedar se hace aquí, uno a uno, para no tocarlo ni un momento.
    let van: Vec<&Archivo> = vistos.iter().filter(|visto| !se_quedan.contains(&visto.ruta)).collect();
    let aqui = !se_quedan.is_empty() && van.iter().all(|visto| visto.era != Era::NoSeSabe);
    let hecho = if aqui { van.iter().try_for_each(|visto| visto.vuelve()) } else { a_quien.que_vuelvan().map_err(en_claro) };
    let repone = |rutas: &mut dyn Iterator<Item = &PathBuf>| -> Vec<PathBuf> {
        rutas.filter(|ruta| copia.repone(ruta).is_err()).cloned().collect()
    };
    if let Err(porque) = hecho {
        let mal = repone(&mut ahora.iter());
        let como_queda = if mal.is_empty() { "Todo sigue como estaba.".into() } else { donde_esta(&copia) };
        return Err(format!("{porque} {como_queda}"));
    }
    if !aqui && !repone(&mut se_quedan.iter()).is_empty() {
        return Err(format!("Un archivo que se tenía que quedar como estaba no se ha dejado escribir. {}", donde_esta(&copia)));
    }
    let (archivos, no): (Vec<_>, Vec<_>) = van.into_iter().partition(|visto| ha_vuelto(visto));
    let rutas = |vistos: Vec<&Archivo>| vistos.into_iter().map(|visto| visto.ruta.clone()).collect::<Vec<_>>();
    let vuelto = Vuelto { archivos: rutas(archivos), no: rutas(no), copia: copia.carpeta().into() };
    copia
        .han_vuelto(&vuelto.archivos)
        .map_err(|error| format!("Han vuelto, pero no se podrá deshacer desde aquí. {} {error}", donde_esta(&copia)))?;
    Ok(vuelto)
}

fn donde_esta(copia: &Copia) -> String {
    format!("Cómo estaba está guardado en {}", copia.carpeta().display())
}

fn ha_vuelto(visto: &Archivo) -> bool {
    let Ok(hay) = copia::lee(&visto.ruta) else { return false };
    match &visto.era {
        Era::NoEstaba => hay.is_none(),
        Era::Estaba(era) => hay.as_ref() == Some(era),
        Era::NoSeSabe => huella(&hay) != visto.huella,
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
        assert_eq!((visto.cambio.como, visto.cambio.cuenta(), visto.otra_mano), (Como::Cambia, (1, 1), false));
        assert_eq!(visto.cambio.lineas[1], (Signo::Quita, "DOS".into()));
        // Alguien le ha añadido algo después.
        let carta = pon("carta.md", "uno\nDOS\ny a mano\n");
        assert!(mira(&carta, Some("c@v1"), Some("uno\nDOS\n")).otra_mano);
        // Que Windows le haya puesto sus finales de línea no es que lo haya tocado nadie.
        let carta = pon("carta.md", "uno\r\nDOS\r\n");
        assert!(!mira(&carta, Some("c@v1"), Some("uno\nDOS\n")).otra_mano);
        let nuevo = pon("nuevo.rs", "a\nb\n");
        assert_eq!(mira(&nuevo, None, Some("a\nb\n")).cambio.como, Como::Borra);
        assert_eq!(mira(&nuevo, None, Some("a\nb\n")).cambio.cuenta(), (0, 2));
        let borrado = casa.sitio().join("ya no está.md");
        let visto = mira(&borrado, Some("c@v1"), Some("x"));
        assert_eq!((visto.cambio.como, visto.cambio.cuenta(), visto.otra_mano), (Como::Nuevo, (2, 0), true));
        // Sin saber cómo estaba se dice que vuelve, y ya está.
        assert_eq!(mira(&nuevo, Some("no está"), None).cambio.como, Como::Reescribe);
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
