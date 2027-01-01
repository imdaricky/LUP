// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los comentarios de una revisión: dónde están, qué dicen y cómo se le cuentan a una IA.
//!
//! De cada uno se guarda el trozo que se estaba mirando, y no solo el número de la línea: al rato la IA ha seguido
//! escribiendo y la línea 12 es otra. Con el trozo se encuentra dónde ha ido a parar y, si ya no está, se sabe decir.

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use gpui_kit::{App, BorrowAppContext as _, Global};
use serde::{Deserialize, Serialize};

use super::parche::{Linea, Trozo};
use crate::guardado::{Lectura, escribe_json, lee_json};
use crate::idioma::t;
use crate::motor::herramienta::Signo;
use crate::piezas::ahora;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comentario {
    pub numero: u64,
    /// El repositorio y, desde él y con «/», el archivo.
    pub raiz: PathBuf,
    pub ruta: String,
    /// Las líneas, desde 1. Son las de ahora, menos si todas se han quitado: entonces, las de antes.
    pub desde: usize,
    pub hasta: usize,
    #[serde(default)]
    pub quitadas: bool,
    /// Lo que había, cada línea con su signo delante, como en un parche.
    pub trozo: Vec<String>,
    pub texto: String,
    /// Cuándo se ha mandado, si se ha mandado.
    #[serde(default)]
    pub mandado: Option<u64>,
}

/// Dónde cae un comentario en lo que se está viendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sitio {
    pub trozo: usize,
    /// La última de sus líneas: el comentario va debajo.
    pub linea: usize,
    /// Lo comentado sigue diciendo lo mismo.
    pub igual: bool,
}

/// Una línea con su signo, como se guarda.
fn con_su_signo(linea: &Linea) -> String {
    let signo = match linea.signo {
        Signo::Pone => '+',
        Signo::Quita => '-',
        _ => ' ',
    };
    format!("{signo}{}", linea.se_lee())
}

/// La misma línea, aunque una vista la dé por nueva y otra no: depende de con qué se compare. Una quitada, no: no está.
fn es_la_misma(guardada: &str, linea: &Linea) -> bool {
    let quitada = linea.signo == Signo::Quita;
    guardada.starts_with('-') == quitada && guardada.get(1..) == Some(linea.se_lee().as_str())
}

impl Comentario {
    /// Sobre unas líneas de un trozo.
    pub fn sobre(raiz: &Path, ruta: &str, trozo: &Trozo, cuales: RangeInclusive<usize>, texto: String) -> Self {
        let lineas = &trozo.lineas[cuales];
        let quitadas = lineas.iter().all(|linea| linea.signo == Signo::Quita);
        let numeros = || lineas.iter().filter_map(|linea| if quitadas { linea.antes } else { linea.ahora });
        Self {
            numero: 0,
            raiz: raiz.to_path_buf(),
            ruta: ruta.to_string(),
            desde: numeros().min().unwrap_or(1),
            hasta: numeros().max().unwrap_or(1),
            quitadas,
            trozo: lineas.iter().map(con_su_signo).collect(),
            texto,
            mandado: None,
        }
    }

    /// Dónde está ahora lo comentado. Si ya no está igual, donde caiga su línea; si tampoco se ve, `None`.
    pub fn sitio(&self, trozos: &[Trozo]) -> Option<Sitio> {
        let numero = |linea: &Linea| if self.quitadas { linea.antes } else { linea.ahora };
        let lejos = |linea: &Linea| numero(linea).map_or(usize::MAX, |numero| numero.abs_diff(self.hasta));
        let mut igual: Option<(usize, Sitio)> = None;
        let mut cerca: Option<(usize, Sitio)> = None;
        for (cual, trozo) in trozos.iter().enumerate() {
            for (ix, linea) in trozo.lineas.iter().enumerate() {
                let sitio = |igual| Sitio { trozo: cual, linea: ix, igual };
                let lejos = lejos(linea);
                // En la última comentada: hacia atrás tienen que estar las demás, seguidas.
                let suyas = (ix + 1).checked_sub(self.trozo.len()).map(|desde| &trozo.lineas[desde..=ix]);
                let casan = suyas.is_some_and(|suyas| {
                    !suyas.is_empty() && std::iter::zip(&self.trozo, suyas).all(|(guardada, una)| es_la_misma(guardada, una))
                });
                if casan && igual.is_none_or(|(antes, _)| lejos < antes) {
                    igual = Some((lejos, sitio(true)));
                }
                if lejos == 0 && cerca.is_none() {
                    cerca = Some((lejos, sitio(false)));
                }
            }
        }
        igual.or(cerca).map(|(_, sitio)| sitio)
    }

    /// El mismo, con los números que tienen ahora sus líneas en el archivo, y si siguen diciendo lo mismo. Entretanto la
    /// IA puede haber escrito por encima.
    pub fn al_dia(&self, disco: &str) -> (Self, bool) {
        let suyas: Vec<&str> = self.trozo.iter().filter(|linea| !linea.starts_with('-')).filter_map(|linea| linea.get(1..)).collect();
        if suyas.is_empty() {
            return (self.clone(), true);
        }
        let lineas: Vec<&str> = disco.lines().collect();
        let casan = lineas.windows(suyas.len()).enumerate().filter(|(_, hay)| **hay == suyas).map(|(ix, _)| ix + 1);
        match casan.min_by_key(|desde| desde.abs_diff(self.desde)) {
            Some(desde) => (Self { desde, hasta: desde + suyas.len() - 1, ..self.clone() }, true),
            None => (self.clone(), false),
        }
    }

    /// «línea 12», «líneas 12 a 15», y si ya no están.
    pub fn donde(&self) -> String {
        let cuales = match self.desde == self.hasta {
            true => t!("línea {}", self.desde),
            false => t!("líneas {} a {}", self.desde, self.hasta),
        };
        match (self.quitadas, self.desde == self.hasta) {
            (false, _) => cuales,
            (true, true) => t!("{cuales} de antes, ya quitada"),
            (true, false) => t!("{cuales} de antes, ya quitadas"),
        }
    }
}

/// Más líneas que estas no ayudan a encontrar el sitio: la IA puede abrir el archivo.
const TOPE_DEL_TROZO: usize = 30;

/// Los comentarios juntos, para una IA que trabaja en esa carpeta. Con palabras y no con un formato: lo tiene que
/// entender cualquiera. `cambiadas` son los números de los que ya no están sobre lo mismo.
pub fn para_la_ia(comentarios: &[Comentario], carpeta: &Path, cambiadas: &[u64]) -> String {
    let principio = match comentarios.len() {
        1 => t!("He repasado los cambios y tengo un comentario."),
        _ => t!("He repasado los cambios y tengo unos comentarios. Atiéndelos todos."),
    };
    let mut dicho = t!("{principio} Si pregunto algo, contéstame sin cambiar nada por eso.\n");
    for (ix, uno) in comentarios.iter().enumerate() {
        let entera = uno.raiz.join(&uno.ruta);
        let ruta = entera.strip_prefix(carpeta).map_or_else(|_| entera.display().to_string(), |corta| corta.display().to_string());
        let ruta = ruta.replace('\\', "/");
        let cambiada = if cambiadas.contains(&uno.numero) { t!(" (desde que lo escribí, ahí ha cambiado algo)") } else { "" };
        let numero = if comentarios.len() > 1 { format!("{}. ", ix + 1) } else { String::new() };
        dicho.push_str(&format!("\n{numero}{ruta}, {}{cambiada}:\n", uno.donde()));
        // Una valla más larga que cualquiera de las que lleve el trozo.
        let comillas = uno.trozo.iter().map(|linea| linea.chars().skip(1).take_while(|letra| *letra == '`').count());
        let valla = "`".repeat(comillas.max().unwrap_or(0).max(2) + 1);
        let sobran = uno.trozo.len().saturating_sub(TOPE_DEL_TROZO);
        dicho.push_str(&format!("{valla}diff\n{}\n", uno.trozo[..uno.trozo.len() - sobran].join("\n")));
        if sobran > 0 {
            dicho.push_str(&t!("(y {sobran} líneas más)\n"));
        }
        dicho.push_str(&format!("{valla}\n{}\n", uno.texto.trim()));
    }
    dicho
}

/// Un archivo dado por visto, mientras siga siendo el mismo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Visto {
    raiz: PathBuf,
    ruta: String,
    huella: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Dentro {
    comentarios: Vec<Comentario>,
    vistos: Vec<Visto>,
}

/// Lo que lleva apuntado la persona de sus revisiones. En un archivo aparte de la memoria: así un Lup de antes no lo
/// borra al guardar la suya.
#[derive(Default)]
pub struct Revision {
    archivo: PathBuf,
    dentro: Dentro,
    aviso: Option<String>,
}

impl Global for Revision {}

/// Los vistos de proyectos que no se abren desde hace mucho no sirven de nada: se quedan los últimos.
const VISTOS: usize = 2_000;

impl Revision {
    pub fn abre(sitio: &Path) -> Self {
        let archivo = sitio.join("revision.json");
        let (dentro, aviso) = match lee_json(&archivo) {
            Lectura::Bien(dentro) => (dentro, None),
            Lectura::NoHay => (Dentro::default(), None),
            Lectura::Rota(apartada) => {
                let dicho = t!("Tus comentarios de los cambios no se han podido leer. Lo que había está en");
                (Dentro::default(), Some(format!("{dicho} {}", apartada.display())))
            }
            Lectura::Cogida(error) => {
                (Dentro::default(), Some(t!("Windows no deja leer tus comentarios de los cambios. El motivo: {error}")))
            }
        };
        Self { archivo, dentro, aviso }
    }

    pub fn aviso(&mut self) -> Option<String> {
        self.aviso.take()
    }

    /// Los de un repositorio, por orden: primero por archivo y luego de arriba abajo.
    pub fn de(raiz: &Path, cx: &App) -> Vec<Comentario> {
        let todos = cx.try_global::<Self>().map_or(&[][..], |este| &este.dentro.comentarios);
        let mut suyos: Vec<Comentario> = todos.iter().filter(|uno| uno.raiz == raiz).cloned().collect();
        suyos.sort_by(|uno, otro| (&uno.ruta, uno.desde, uno.numero).cmp(&(&otro.ruta, otro.desde, otro.numero)));
        suyos
    }

    /// Escribe uno nuevo, o cambia el que ya tenía ese número. Devuelve con cuál se queda.
    pub fn pon(comentario: Comentario, cx: &mut App) -> anyhow::Result<u64> {
        Self::con(cx, |dentro| pon(&mut dentro.comentarios, comentario))
    }

    pub fn quita(numeros: &[u64], cx: &mut App) -> anyhow::Result<()> {
        Self::con(cx, |dentro| dentro.comentarios.retain(|uno| !numeros.contains(&uno.numero)))
    }

    pub fn se_han_mandado(numeros: &[u64], cx: &mut App) -> anyhow::Result<()> {
        Self::con(cx, |dentro| {
            let suyos = dentro.comentarios.iter_mut().filter(|uno| numeros.contains(&uno.numero));
            suyos.for_each(|uno| uno.mandado = Some(ahora()));
        })
    }

    /// Los que se han dado por vistos: en qué repositorio, qué archivo y con qué huella.
    pub fn vistos(cx: &App) -> Vec<(PathBuf, String, u64)> {
        let vistos = cx.try_global::<Self>().map_or(&[][..], |este| &este.dentro.vistos);
        vistos.iter().map(|visto| (visto.raiz.clone(), visto.ruta.clone(), visto.huella)).collect()
    }

    /// Lo da por visto con esa huella, o por no visto.
    pub fn pon_visto(raiz: &Path, ruta: &str, huella: Option<u64>, cx: &mut App) -> anyhow::Result<()> {
        Self::con(cx, |dentro| {
            dentro.vistos.retain(|visto| visto.raiz != raiz || visto.ruta != ruta);
            let visto = huella.map(|huella| Visto { raiz: raiz.to_path_buf(), ruta: ruta.to_string(), huella });
            dentro.vistos.extend(visto);
            let sobran = dentro.vistos.len().saturating_sub(VISTOS);
            dentro.vistos.drain(..sobran);
        })
    }

    /// Cambia algo y lo escribe en el momento. Si no se puede escribir se queda aquí mientras Lup siga abierto, y se
    /// dice: perder lo recién escrito sería peor.
    fn con<T>(cx: &mut App, haz: impl FnOnce(&mut Dentro) -> T) -> anyhow::Result<T> {
        cx.default_global::<Self>();
        cx.update_global::<Self, _>(|este, _| {
            let sale = haz(&mut este.dentro);
            match este.archivo.as_os_str().is_empty() {
                true => Ok(sale),
                false => escribe_json(&este.archivo, &este.dentro).map(|()| sale),
            }
        })
    }
}

fn pon(comentarios: &mut Vec<Comentario>, mut comentario: Comentario) -> u64 {
    if let Some(ya) = comentarios.iter_mut().find(|uno| comentario.numero > 0 && uno.numero == comentario.numero) {
        *ya = comentario;
        return ya.numero;
    }
    comentario.numero = comentarios.iter().map(|uno| uno.numero).max().unwrap_or(0) + 1;
    comentarios.push(comentario);
    comentarios.last().map_or(0, |uno| uno.numero)
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{Comentario, Dentro, Revision, Sitio, para_la_ia, pon};
    use crate::cambios::parche::{Trozo, lee};
    use crate::guardado::escribe_json;
    use crate::repo::pruebas::Carpeta;

    const PARCHE: &[u8] = b"@@ -10,5 +10,6 @@ function cuenta()\n const a = 1\n-const total = 0\n+let total = 0\n+let otra = 0\n \
        for (const x of xs) {\n }\n   return total\n";

    fn trozos(parche: &[u8]) -> Vec<Trozo> {
        lee(parche)
    }

    fn sobre(parche: &[u8], cuales: std::ops::RangeInclusive<usize>, texto: &str) -> Comentario {
        Comentario::sobre(Path::new(r"C:\pan"), "src/cuentas.js", &trozos(parche)[0], cuales, texto.into())
    }

    #[test]
    fn se_apunta_la_linea_y_lo_que_decia() {
        let nueva = sobre(PARCHE, 2..=3, "¿Por qué dos?");
        assert_eq!((nueva.desde, nueva.hasta, nueva.quitadas), (11, 12, false));
        assert_eq!((nueva.trozo.join("|").as_str(), nueva.donde().as_str()), ("+let total = 0|+let otra = 0", "líneas 11 a 12"));
        let quitada = sobre(PARCHE, 1..=1, "Esto hacía falta");
        assert_eq!((quitada.desde, quitada.donde().as_str()), (11, "línea 11 de antes, ya quitada"));
        // De un trozo con de todo, cuentan las que hay ahora.
        assert_eq!(sobre(PARCHE, 1..=2, "x").donde(), "línea 11");
    }

    #[test]
    fn sigue_a_su_linea_aunque_se_mueva() {
        let uno = sobre(PARCHE, 3..=3, "x");
        assert_eq!(uno.sitio(&trozos(PARCHE)), Some(Sitio { trozo: 0, linea: 3, igual: true }));
        let bajada = b"@@ -10,3 +30,5 @@\n const a = 1\n+uno\n+let otra = 0\n b\n+let otra = 0\n@@ -90 +120 @@\n-c\n+let otra = 0\n";
        // De las tres iguales, la que ha quedado más cerca.
        assert_eq!(uno.sitio(&trozos(bajada)), Some(Sitio { trozo: 0, linea: 2, igual: true }));
        // Mirándolo con otra cosa, la misma línea puede no salir como nueva.
        assert!(uno.sitio(&trozos(b"@@ -12 +12 @@\n let otra = 0\n")).unwrap().igual);
        // Pero una quitada no es la misma que otra que está.
        assert!(!uno.sitio(&trozos(b"@@ -12 +12 @@\n-let otra = 0\n+nada\n")).unwrap().igual);
    }

    #[test]
    fn si_la_linea_ya_no_esta_igual_se_sabe() {
        let uno = sobre(PARCHE, 3..=3, "x");
        let cambiada = String::from_utf8_lossy(PARCHE).replace("let otra = 0", "let otra = 1");
        assert_eq!(uno.sitio(&trozos(cambiada.as_bytes())), Some(Sitio { trozo: 0, linea: 3, igual: false }));
        assert_eq!(uno.sitio(&trozos(b"@@ -90 +90 @@\n-a\n+b\n")), None);
        assert_eq!(uno.sitio(&[]), None);
    }

    #[test]
    fn a_la_ia_se_le_cuenta_con_su_archivo_su_linea_y_su_trozo() {
        let mut dos = vec![sobre(PARCHE, 1..=2, "¿Por qué let?\n"), sobre(PARCHE, 1..=1, "Esto hacía falta")];
        (dos[0].numero, dos[1].numero) = (1, 2);
        let dicho = para_la_ia(&dos, Path::new(r"C:\pan"), &[2]);
        let quiere = "He repasado los cambios y tengo unos comentarios. Atiéndelos todos. Si pregunto algo, contéstame sin \
                      cambiar nada por eso.\n\n1. src/cuentas.js, línea 11:\n```diff\n-const total = 0\n+let total = \
                      0\n```\n¿Por qué let?\n\n2. src/cuentas.js, línea 11 de antes, ya quitada (desde que lo escribí, ahí ha \
                      cambiado algo):\n```diff\n-const total = 0\n```\nEsto hacía falta\n";
        assert_eq!(dicho, quiere);
        // Desde otra carpeta, la ruta entera; y uno solo, sin número.
        let solo = para_la_ia(&dos[..1], Path::new(r"C:\otra"), &[]);
        assert!(solo.contains("tengo un comentario.") && solo.contains("\nC:/pan/src/cuentas.js, línea 11:\n"), "{solo}");
    }

    #[test]
    fn un_trozo_con_vallas_no_se_escapa_de_la_suya() {
        let uno = sobre(b"@@ -0,0 +1,2 @@\n+```js\n+````\n", 0..=1, "x");
        assert!(para_la_ia(&[uno], Path::new(r"C:\pan"), &[]).contains("\n`````diff\n+```js\n+````\n`````\nx\n"));
        let largo: String = (0..50).map(|n| format!("+{n}\n")).collect();
        let uno = sobre(format!("@@ -0,0 +1,50 @@\n{largo}").as_bytes(), 0..=49, "x");
        assert!(para_la_ia(&[uno], Path::new(r"C:\pan"), &[]).contains("+29\n(y 20 líneas más)\n```\n"));
    }

    #[test]
    fn se_manda_con_los_numeros_de_ahora() {
        let uno = sobre(b"@@ -4,2 +4,2 @@\n-vieja\n+nueva\n fin\n", 0..=2, "x");
        assert_eq!((uno.desde, uno.hasta), (4, 5));
        let (al_dia, igual) = uno.al_dia("nueva\r\nfin\r\n\r\nuna\r\nmás\r\nnueva\r\nfin\r\n");
        assert_eq!((al_dia.desde, al_dia.hasta, igual), (6, 7, true), "la más cercana a donde estaba");
        let (al_dia, igual) = uno.al_dia("nueva\notra\nfin\n");
        assert_eq!((al_dia.desde, igual), (4, false));
        let quitada = sobre(b"@@ -4,1 +3,0 @@\n-vieja\n", 0..=0, "x");
        assert!(quitada.al_dia("").1, "lo quitado sigue quitado");
    }

    #[test]
    fn cada_uno_tiene_su_numero_y_se_puede_cambiar() {
        let mut todos = vec![];
        assert_eq!(pon(&mut todos, sobre(PARCHE, 2..=2, "uno")), 1);
        assert_eq!(pon(&mut todos, sobre(PARCHE, 3..=3, "dos")), 2);
        let cambiado = Comentario { texto: "uno y medio".into(), ..todos[0].clone() };
        assert_eq!(pon(&mut todos, cambiado), 1);
        assert_eq!(todos.iter().map(|uno| uno.texto.as_str()).collect::<Vec<_>>(), ["uno y medio", "dos"]);
    }

    #[test]
    fn vuelven_al_abrir_lup_otra_vez() {
        let sitio = Carpeta::nueva("revision");
        assert_eq!(Revision::abre(&sitio).dentro, Dentro::default());
        let mut uno = sobre(PARCHE, 2..=2, "Con «comillas» y ñ");
        uno.numero = 7;
        let dentro = Dentro { comentarios: vec![uno], vistos: vec![] };
        escribe_json(&sitio.join("revision.json"), &dentro).unwrap();
        assert_eq!(Revision::abre(&sitio).dentro, dentro);
        std::fs::write(sitio.join("revision.json"), "{a medias").unwrap();
        let mut rota = Revision::abre(&sitio);
        assert!(rota.aviso().unwrap().contains("no se han podido leer") && rota.aviso().is_none());
    }
}
