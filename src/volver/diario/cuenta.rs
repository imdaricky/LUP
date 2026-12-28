//! Lo que cuenta la IA de cada cambio, y qué se puede creer: cómo estaba el archivo y cómo lo ha dejado.
//!
//! La regla es que sin una prueba de que lo ha cambiado ella, es de otro; y sin una prueba de cómo estaba, no se sabe.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::super::copia;
use super::super::punto::{mismo, sin_vuelta};
use super::parche::deshaz_el_parche;
use crate::motor::texto;

/// De ahí para arriba no se guarda: de ese archivo no se sabrá cómo estaba.
const CABE: u64 = 16 << 20;

/// Cómo está un archivo en un momento.
#[derive(Debug, Clone, PartialEq)]
pub enum Estado {
    NoSeSabe,
    NoEsta,
    Asi(Vec<u8>),
}

/// Lo que se vio en el disco cuando dijo lo que iba a hacer. A veces ya lo había hecho.
#[derive(Debug, Clone)]
pub struct Visto {
    pub ruta: PathBuf,
    pub como: Estado,
    /// Se miró justo antes de darle permiso: seguro que aún no lo había tocado.
    pub seguro: bool,
    /// Lo que hay ahora ya existía antes de mandarle el mensaje, según Windows: no lo ha creado ella. Se equivoca si alguien lo
    /// borró hace menos de quince segundos: al crearlo otra vez, Windows le pone la fecha de antes.
    pub ya_existia: bool,
}

impl Visto {
    pub fn ahora(ruta: PathBuf, seguro: bool) -> Self {
        Self { como: Estado::de(&ruta), ruta, seguro, ya_existia: false }
    }
}

/// Quita un texto y pone otro, una vez o en todos los sitios.
#[derive(Debug, Clone, PartialEq)]
pub struct Trozo {
    pub antes: String,
    pub ahora: String,
    pub todos: bool,
    /// Puede que sea el archivo entero, y no un trozo: no se ha podido comprobar.
    pub entero: bool,
}

/// Unos cambios seguidos de los que solo se sabe qué trozo cambia cada uno. Valen si encajan de punta a punta: desde cómo
/// estaba el archivo hasta cómo está al final, o hasta donde empieza un cambio que sí se sabe entero.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cadena {
    /// Cómo lo había dejado ella en este mismo mensaje, si ya lo había tocado.
    pub desde: Option<Estado>,
    /// Y si no, cómo podía estar. Delante, lo más de fiar.
    pub quizas: Vec<Estado>,
    pub trozos: Vec<Trozo>,
}

/// Lo que falta por saber y puede estar en el retrato que se hace de la carpeta al mandar el mensaje.
#[derive(Debug, Clone, PartialEq)]
pub enum Pide {
    /// Dice que no estaba, y nadie lo ha visto.
    SiEstaba,
    ComoEstaba,
    /// Si con eso encajan estos cambios, que acaban así.
    SiEncaja(Cadena, Estado),
}

/// Un cambio, como lo cuenta ella.
pub struct Contado {
    pub ruta: PathBuf,
    pub como: Dicho,
}

pub enum Dicho {
    /// Todo el archivo, antes y después; o solo el trozo, que no lo dice. Sin lo de antes, es que no estaba.
    Entero { antes: Option<String>, ahora: String },
    Trozo(Trozo),
    /// Lo escribe entero. De cómo estaba, como mucho, dice si estaba.
    Escribe { ahora: String, estaba: Option<bool> },
    /// Lo borra, y no dice qué ponía.
    Borra,
    /// Lo cambia de sitio tal como está.
    SoloMueve,
    /// Lo que cuenta no cuadra con lo que hay: alguien más lo ha tocado.
    NoCuadra,
}

pub enum Deducido {
    Cierto(Cambio),
    /// Solo se sabe el trozo que cambia.
    Solo(Trozo),
}

/// Cómo estaba justo antes y cómo lo ha dejado.
pub struct Cambio {
    pub habia: Estado,
    pub dejo: Estado,
    pub pide: Option<Pide>,
    /// Puede haber de otro en lo que hay.
    pub dudoso: bool,
}

impl Cambio {
    pub fn seguro(habia: Estado, dejo: Estado) -> Self {
        Self { habia, dejo, pide: None, dudoso: false }
    }

    /// Lo ha cambiado, y no se sabe ni cómo estaba ni si es todo suyo.
    pub fn a_ciegas(dejo: Estado) -> Self {
        Self { habia: Estado::NoSeSabe, dejo, pide: Some(Pide::ComoEstaba), dudoso: true }
    }
}

impl Estado {
    /// Cómo está ahora mismo en el disco.
    pub fn de(ruta: &Path) -> Self {
        match fs::metadata(ruta) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Self::NoEsta,
            Ok(datos) if datos.is_file() && datos.len() <= CABE => {}
            _ => return Self::NoSeSabe,
        }
        match copia::lee(ruta) {
            Ok(None) => Self::NoEsta,
            Ok(Some(bytes)) => Self::Asi(bytes),
            Err(_) => Self::NoSeSabe,
        }
    }

    pub fn ocupa(&self) -> usize {
        if let Self::Asi(bytes) = self { bytes.len() } else { 0 }
    }

    /// Pone lo mismo, sin mirar los finales de línea. De lo que no se sabe no se puede decir.
    pub fn igual(&self, otro: &Self) -> bool {
        match (self, otro) {
            (Self::NoEsta, Self::NoEsta) => true,
            (Self::Asi(uno), Self::Asi(otro)) => uno == otro || std::str::from_utf8(otro).is_ok_and(|otro| dice(uno, otro)),
            _ => false,
        }
    }

    /// Puede ser lo que hay, a medio escribir: quien escribe un archivo primero lo vacía y luego lo llena. O lo mismo.
    pub fn a_medias_de(&self, hay: &Self) -> bool {
        match (self, hay) {
            (Self::Asi(visto), Self::Asi(hay)) => hay.starts_with(visto),
            _ => self == hay,
        }
    }

    fn dice(&self, texto: &str) -> bool {
        matches!(self, Self::Asi(bytes) if dice(bytes, texto))
    }

    /// Lleva lo mismo, o casi: puede ser el mismo archivo en otro sitio, con algo cambiado.
    pub fn se_parece_a(&self, otro: &Self) -> bool {
        let (Self::Asi(uno), Self::Asi(dos)) = (self, otro) else { return false };
        if uno.is_empty() || dos.is_empty() {
            return false;
        }
        let (Some(uno), Some(dos)) = (self.texto(), otro.texto()) else { return uno == dos };
        let lineas = |texto: &str| -> HashSet<String> { texto.lines().map(|linea| linea.trim().to_string()).filter(|linea| !linea.is_empty()).collect() };
        let (de_uno, de_dos) = (lineas(&uno), lineas(&dos));
        let comunes = de_uno.intersection(&de_dos).count();
        sin_vuelta(&uno) == sin_vuelta(&dos) || (comunes > 0 && comunes * 2 >= de_uno.len().min(de_dos.len()))
    }

    pub fn esta(&self) -> bool {
        matches!(self, Self::Asi(_))
    }

    fn lleva(&self, dicho: &str) -> bool {
        self.texto().is_some_and(|texto| sin_vuelta(&texto).contains(&sin_vuelta(dicho)))
    }

    fn texto(&self) -> Option<String> {
        match self {
            Self::Asi(bytes) => String::from_utf8(bytes.clone()).ok(),
            _ => None,
        }
    }
}

fn dice(bytes: &[u8], texto: &str) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|suyo| sin_vuelta(suyo) == sin_vuelta(texto))
}

impl Visto {
    /// Se vio antes de que lo tocara: así estaba.
    fn a_tiempo(&self, hay: &Estado, ahora: Option<&str>) -> bool {
        let no_es_lo_suyo = || !self.como.a_medias_de(hay) && !ahora.is_some_and(|ahora| self.como.dice(ahora));
        self.como.esta() && (self.seguro || no_es_lo_suyo())
    }
}

impl Trozo {
    /// Con los finales de línea del archivo: ella puede decirlos de la otra clase.
    fn como_en(&self, hay: &str) -> (String, String) {
        let a_su_manera = |dicho: &str| {
            if hay.contains("\r\n") && !dicho.contains('\r') { dicho.replace('\n', "\r\n") } else { dicho.into() }
        };
        if hay.contains(&self.antes) && !self.antes.is_empty() {
            return (self.antes.clone(), self.ahora.clone());
        }
        (a_su_manera(&self.antes), a_su_manera(&self.ahora))
    }

    /// Cómo queda el archivo con este cambio. Nada, si ahí no se puede hacer.
    fn hace(&self, como: &Estado) -> Option<Estado> {
        let hay = como.texto()?;
        let (antes, ahora) = self.como_en(&hay);
        if antes.is_empty() || !hay.contains(&antes) {
            return None;
        }
        let queda = if self.todos { hay.replace(&antes, &ahora) } else { hay.replacen(&antes, &ahora, 1) };
        Some(Estado::Asi(queda.into_bytes()))
    }
}

impl Cadena {
    /// Desde ahí, estos cambios llevan justo hasta ahí. Si hay algo más, es de otro.
    ///
    /// No basta con deshacerlos: OpenCode encuentra el texto aunque las comillas o los espacios no sean los mismos, y lo que
    /// dice que quitó puede no ser lo que había.
    pub fn encaja(&self, desde: &Estado, acaban: &Estado) -> bool {
        let sale = self.trozos.iter().try_fold(desde.clone(), |como, trozo| trozo.hace(&como));
        sale.is_some_and(|sale| sale.igual(acaban))
    }

    /// Lo que cuenta de cada uno empieza justo donde acabó el anterior, y el último acaba así: eran archivos enteros.
    pub fn desde_donde(&self, acaban: &Estado) -> Option<Estado> {
        let (primero, ultimo) = (self.trozos.first()?, self.trozos.last()?);
        let seguidos = self.trozos.windows(2).all(|dos| dos[0].ahora == dos[1].antes);
        let enteros = self.trozos.iter().all(|trozo| trozo.entero && !trozo.antes.is_empty());
        let vale = enteros && seguidos && acaban.dice(&ultimo.ahora);
        vale.then(|| con_lo_suyo(&primero.antes, &ultimo.ahora, acaban)).filter(Estado::esta)
    }
}

/// Lo que cuenta de los archivos que ha cambiado. `respuesta` es lo que ha dicho su herramienta al acabar.
pub fn contados(entrada: &Value, vistos: &[Visto], respuesta: &str) -> Vec<Contado> {
    let suelto = |de: &Value, clave: &str| de[clave].as_str().map(String::from);
    let Some(archivos) = entrada["archivos"].as_array() else {
        // No ha contado cómo queda. Se sabe lo que iba a hacer.
        let como = match (suelto(entrada, "old_string"), suelto(entrada, "new_string"), suelto(entrada, "content")) {
            (Some(antes), Some(ahora), _) => Dicho::Trozo(Trozo { antes, ahora, todos: entrada["replace_all"] == true, entero: false }),
            // Así lo dice OpenCode.
            (_, _, Some(ahora)) => {
                let estaba = [("Created file", false), ("Wrote file", true)].into_iter().find(|(dicho, _)| respuesta.starts_with(dicho));
                Dicho::Escribe { ahora, estaba: estaba.map(|(_, estaba)| estaba) }
            }
            _ => return vec![],
        };
        return vistos.first().map(|visto| Contado { ruta: visto.ruta.clone(), como }).into_iter().collect();
    };
    // De los que no cuenta nada sale de lo que se vio.
    let suyos = archivos.iter().filter_map(|archivo| {
        let dicha = Path::new(Some(texto(archivo, "a")).filter(|a| !a.is_empty()).unwrap_or(texto(archivo, "ruta")));
        // Con la ruta entera, que ya se hizo al mirarlo.
        let ruta = vistos.iter().map(|visto| &visto.ruta).find(|ruta| mismo(ruta, &en_limpio(dicha)) || ruta.ends_with(en_limpio(dicha)))?;
        let como = match (suelto(archivo, "ahora"), suelto(archivo, "parche")) {
            (Some(ahora), _) => Dicho::Entero { antes: suelto(archivo, "antes"), ahora },
            // Codex: el texto de los nuevos y de los que borra, y un parche de los que cambia.
            (None, Some(parche)) => match texto(archivo, "clase") {
                "nuevo" => Dicho::Entero { antes: None, ahora: parche },
                "borra" => Dicho::Entero { antes: Some(parche), ahora: String::new() },
                _ if parche.trim().is_empty() && !texto(archivo, "a").is_empty() => Dicho::SoloMueve,
                _ => {
                    let hay = Estado::de(ruta).texto();
                    let antes = hay.as_deref().and_then(|hay| deshaz_el_parche(&parche, hay));
                    antes.zip(hay).map_or(Dicho::NoCuadra, |(antes, ahora)| Dicho::Entero { antes: Some(antes), ahora })
                }
            },
            _ if texto(archivo, "clase") == "borra" => Dicho::Borra,
            _ => return None,
        };
        Some(Contado { ruta: ruta.clone(), como })
    });
    suyos.collect()
}

/// Los archivos de los que habla un paso suyo.
pub fn los_que_nombra(entrada: &Value, carpeta: &Path) -> Vec<PathBuf> {
    let archivos = entrada["archivos"].as_array().filter(|archivos| !archivos.is_empty());
    let de_la_lista = archivos.into_iter().flatten().flat_map(|archivo| [texto(archivo, "ruta"), texto(archivo, "a")]);
    let sitios = entrada["sitios"].as_array().into_iter().flatten().filter_map(Value::as_str);
    // Con la lista delante, el suelto sobra: puede ser solo el título de lo que hace.
    let sueltos = ["file_path", "notebook_path"].map(|clave| texto(entrada, clave)).into_iter().filter(|_| archivos.is_none());
    // Mientras no dice cuál, el nombre es el de la herramienta: eso no es un archivo.
    let todos = sueltos.chain(de_la_lista).chain(sitios).filter(|ruta| !ruta.is_empty() && !matches!(*ruta, "edit" | "write" | "patch"));
    let mut rutas: Vec<PathBuf> = vec![];
    for ruta in todos.map(|ruta| en_limpio(&carpeta.join(ruta))).chain(los_que_mueve(entrada, carpeta).into_iter().flat_map(|(de, a)| [de, a])) {
        if !rutas.iter().any(|otra| mismo(otra, &ruta)) {
            rutas.push(ruta);
        }
    }
    rutas
}

/// Los que cambia de sitio: de dónde y a dónde.
pub fn los_que_mueve(entrada: &Value, carpeta: &Path) -> Vec<(PathBuf, PathBuf)> {
    let entera = |ruta: &str| en_limpio(&carpeta.join(ruta));
    let de_la_lista = entrada["archivos"].as_array().into_iter().flatten().map(|archivo| (texto(archivo, "ruta"), texto(archivo, "a")));
    let aparte = entrada["movidos"].as_array().into_iter().flatten().map(|movido| (texto(movido, "de"), texto(movido, "a")));
    let todos = de_la_lista.chain(aparte).filter(|(de, a)| !de.is_empty() && !a.is_empty());
    todos.map(|(de, a)| (entera(de), entera(a))).filter(|(de, a)| !mismo(de, a)).collect()
}

/// «C:\obra\.\sub\..\a.md» es «C:\obra\a.md».
fn en_limpio(ruta: &Path) -> PathBuf {
    let mut limpia = PathBuf::new();
    for parte in ruta.components() {
        match parte {
            Component::CurDir => {}
            Component::ParentDir if matches!(limpia.components().next_back(), Some(Component::Normal(_))) => {
                limpia.pop();
            }
            otra => limpia.push(otra),
        }
    }
    limpia
}

/// Si lo que hay es lo que ella dice que iba a dejar, y antes no estaba así. Para cuando no ha llegado a decir que lo ha hecho.
/// Si ha dicho que no ha podido, hay que saber que antes estaba de otra manera: puede haberlo cambiado la persona igual.
pub fn consta(dicho: &Dicho, visto: &Visto, sabido: &Estado, hay: &Estado, ha_fallado: bool) -> bool {
    let de_antes = [Some(&visto.como), (!visto.seguro).then_some(sabido)].into_iter().flatten();
    let de_antes: Vec<&Estado> = de_antes.filter(|como| **como != Estado::NoSeSabe && *como != hay).collect();
    let igual_que_antes = de_antes.is_empty() && (ha_fallado || visto.seguro || sabido == hay);
    let queda = |ahora: &str| {
        let borrado = ahora.is_empty() && *hay == Estado::NoEsta;
        // Que esté vacío no prueba nada, si no se sabe que antes no lo estaba.
        !igual_que_antes && (borrado || (hay.dice(ahora) && !(ahora.is_empty() && de_antes.is_empty())))
    };
    match dicho {
        Dicho::Entero { ahora, .. } | Dicho::Escribe { ahora, .. } => queda(ahora),
        Dicho::Trozo(trozo) => de_antes.iter().any(|como| trozo.hace(como).is_some_and(|sale| sale.igual(hay))),
        Dicho::Borra => *hay == Estado::NoEsta && de_antes.iter().any(|como| como.esta()),
        Dicho::SoloMueve => hay.esta() && [&visto.como, sabido].contains(&hay),
        Dicho::NoCuadra => false,
    }
}

/// Se cortó, y nadie había visto el archivo antes. Si lleva lo que iba a poner, puede que lo haya hecho.
pub fn quiza(dicho: &Dicho, visto: &Visto, sabido: &Estado, hay: &Estado) -> bool {
    let pone = |dicho: &str| !dicho.is_empty() && hay.lleva(dicho);
    let nadie_lo_vio = !visto.seguro && *sabido == Estado::NoSeSabe;
    match dicho {
        Dicho::Trozo(trozo) => nadie_lo_vio && pone(&trozo.ahora),
        Dicho::Entero { ahora, .. } => nadie_lo_vio && pone(ahora),
        _ => false,
    }
}

/// Con lo que cuenta, lo que se vio al anunciarlo, lo que hay al acabar y lo último que se sabía de ese archivo.
pub fn deduce(dicho: &Dicho, visto: &Visto, hay: &Estado, sabido: &Estado) -> Deducido {
    let cierto = |habia: Estado, dejo: Estado| match habia {
        Estado::NoSeSabe => Deducido::Cierto(Cambio::a_ciegas(dejo)),
        habia => Deducido::Cierto(Cambio::seguro(habia, dejo)),
    };
    let queda = |ahora: &str| if hay.dice(ahora) { hay.clone() } else { con_lo_suyo(ahora, ahora, hay) };
    match dicho {
        Dicho::Entero { antes: None, ahora } => Deducido::Cierto(era_nuevo(visto, hay, sabido, ahora, queda(ahora))),
        // Vacío, o es que no estaba. Si lo que hay no es solo lo suyo, puede ser un trozo que ha metido.
        Dicho::Entero { antes: Some(antes), ahora } if antes.is_empty() && !(ahora.is_empty() && *hay == Estado::NoEsta) => match hay.dice(ahora) {
            true if sabido.dice("") || (visto.seguro && visto.como.dice("")) => cierto(Estado::Asi(vec![]), hay.clone()),
            true => Deducido::Cierto(era_nuevo(visto, hay, sabido, ahora, hay.clone())),
            false => no_cuadra(visto, hay, sabido),
        },
        Dicho::Entero { antes: Some(antes), ahora } => {
            let borrado = *hay == Estado::NoEsta && ahora.is_empty();
            if !(borrado || hay.dice(ahora) || visto.como.dice(antes) || sabido.dice(antes)) {
                let trozo = Trozo { antes: antes.clone(), ahora: ahora.clone(), todos: false, entero: true };
                return deduce(&Dicho::Trozo(trozo), visto, hay, sabido);
            }
            let dejo = if borrado { Estado::NoEsta } else { queda(ahora) };
            // Lo que se vio lleva hasta el último byte. Si no se llegó a ver, se rehace con lo que cuenta.
            let de_verdad = [&visto.como, sabido].into_iter().find(|como| como.dice(antes)).cloned();
            let visto = visto.seguro.then(|| visto.como.clone()).filter(Estado::esta);
            cierto(visto.or(de_verdad).unwrap_or_else(|| con_lo_suyo(antes, ahora, hay)), dejo)
        }
        Dicho::Trozo(trozo) => {
            // Si lo nuevo lleva dentro lo viejo, lo que se vio puede ser ya lo suyo.
            let ya_lo_lleva = trozo.ahora.contains(&trozo.antes) && visto.como.lleva(&trozo.ahora);
            match trozo.hace(&visto.como) {
                _ if !visto.a_tiempo(hay, None) || (ya_lo_lleva && !visto.seguro) => Deducido::Solo(trozo.clone()),
                Some(sale) => cierto(visto.como.clone(), if sale.igual(hay) { hay.clone() } else { sale }),
                None if visto.seguro => cierto(visto.como.clone(), hay.clone()),
                None => Deducido::Solo(trozo.clone()),
            }
        }
        Dicho::Escribe { ahora, estaba } => {
            let dejo = queda(ahora);
            if visto.a_tiempo(hay, Some(ahora)) {
                cierto(visto.como.clone(), dejo)
            } else if *estaba == Some(false) || (estaba.is_none() && [&visto.como, sabido].contains(&&Estado::NoEsta)) {
                // Si dice que lo ha creado, su programa ha mirado que no estuviera: vale más que la fecha.
                let visto = Visto { ya_existia: visto.ya_existia && estaba.is_none(), ..visto.clone() };
                Deducido::Cierto(era_nuevo(&visto, hay, sabido, ahora, dejo))
            } else if sabido.esta() {
                Deducido::Cierto(lo_sabido(visto, sabido, ahora, dejo))
            } else {
                // Lo que hay es todo suyo: solo falta saber cómo estaba.
                Deducido::Cierto(Cambio { dudoso: false, ..Cambio::a_ciegas(dejo) })
            }
        }
        Dicho::Borra if visto.como.esta() => cierto(visto.como.clone(), Estado::NoEsta),
        Dicho::Borra if sabido.esta() => cierto(sabido.clone(), Estado::NoEsta),
        Dicho::Borra => Deducido::Cierto(Cambio { dudoso: false, ..Cambio::a_ciegas(Estado::NoEsta) }),
        // Aquí lo que se vio es de donde estaba, y lo que hay, de donde está.
        Dicho::SoloMueve if visto.como.esta() && visto.como != *hay => {
            Deducido::Cierto(Cambio { dudoso: true, ..Cambio::seguro(visto.como.clone(), hay.clone()) })
        }
        Dicho::SoloMueve => cierto(hay.clone(), hay.clone()),
        Dicho::NoCuadra => no_cuadra(visto, hay, sabido),
    }
}

/// Dice que no estaba. Lo que se ha visto manda más: si estaba, borrarlo se llevaría lo de alguien.
fn era_nuevo(visto: &Visto, hay: &Estado, sabido: &Estado, ahora: &str, dejo: Estado) -> Cambio {
    if visto.a_tiempo(hay, Some(ahora)) {
        return Cambio::seguro(visto.como.clone(), dejo);
    }
    let a_medias = matches!(&visto.como, Estado::Asi(bytes) if !bytes.is_empty()) && !visto.como.dice(ahora);
    match (sabido, &visto.como) {
        (Estado::Asi(_), _) => lo_sabido(visto, sabido, ahora, dejo),
        (Estado::NoEsta, _) | (_, Estado::NoEsta) => Cambio::seguro(Estado::NoEsta, dejo),
        _ if a_medias || visto.ya_existia => Cambio::a_ciegas(dejo),
        _ => Cambio { pide: Some(Pide::SiEstaba), ..Cambio::seguro(Estado::NoEsta, dejo) },
    }
}

/// Vale lo último que se supo, si lo que se ha visto no lo desmiente: puede ser lo suyo a medio escribir, o algo de otro que
/// ella ha conservado.
fn lo_sabido(visto: &Visto, sabido: &Estado, ahora: &str, dejo: Estado) -> Cambio {
    let otra_cosa = matches!(&visto.como, Estado::Asi(bytes) if !bytes.is_empty()) && !visto.como.dice(ahora) && !visto.como.igual(sabido);
    Cambio { dudoso: otra_cosa, ..Cambio::seguro(sabido.clone(), dejo) }
}

/// Lo ha traído de otro sitio: aquí es como si fuera nuevo.
pub fn llega_a(visto: &Visto, hay: &Estado, sabido: &Estado, dejo: Estado) -> Cambio {
    era_nuevo(visto, hay, sabido, &dejo.texto().unwrap_or_default(), dejo)
}

/// Alguien más lo ha tocado. Cómo estaba puede saberse igual.
fn no_cuadra(visto: &Visto, hay: &Estado, sabido: &Estado) -> Deducido {
    let habia = [&visto.como, sabido].into_iter().find(|como| como.esta() && (*como != &visto.como || visto.a_tiempo(hay, None)));
    let ciego = Cambio::a_ciegas(hay.clone());
    Deducido::Cierto(habia.map_or(ciego, |habia| Cambio { dudoso: true, ..Cambio::seguro(habia.clone(), hay.clone()) }))
}

/// Lo que ella cuenta, con lo que lleva el archivo y no dice: la marca del principio y, si los dice todos de la otra clase,
/// los finales de línea. Si no era texto, no se sabe.
fn con_lo_suyo(dicho: &str, ahora: &str, hay: &Estado) -> Estado {
    const MARCA: &str = "\u{feff}";
    if dicho.contains('\u{fffd}') {
        return Estado::NoSeSabe;
    }
    let texto = hay.texto().unwrap_or_default();
    let de_windows = texto.contains("\r\n") && !texto.replace("\r\n", "").contains('\n');
    let los_calla = de_windows && ahora.contains('\n') && !ahora.contains('\r') && !dicho.contains('\r');
    let dicho = if los_calla { dicho.replace('\n', "\r\n") } else { dicho.to_string() };
    let marca = if texto.starts_with(MARCA) && !dicho.starts_with(MARCA) { MARCA } else { "" };
    Estado::Asi(format!("{marca}{dicho}").into_bytes())
}
