//! Lo que Lup apunta de cada mensaje a una IA que no guarda cómo estaban los archivos: cómo estaba cada uno antes de que
//! ella lo tocara y cómo lo dejó. De aquí sale lo que vuelve al volver atrás.
//!
//! Lo cuenta ella con cada cambio, y se comprueba con el disco. Si un cambio no empieza donde acabó el anterior, entre
//! medias lo ha tocado otro. Lo que no cuadra no se adivina: ese archivo no vuelve, y se dice.
//!
//! OpenCode 2.6.7 manda casi siempre el archivo entero, antes y después; al escribir uno entero no manda nada, ni en el
//! primero de dos cambios seguidos. Otras mandan solo el trozo, y Codex, un parche. Entre que dice lo que va a hacer y lo
//! hace pasan de dos a cinco milésimas: con mirar el disco entonces no basta. Por eso se vuelve a mirar, con cada mensaje,
//! todo lo que el hilo ya ha leído o tocado.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::copia::{self, Cambiado};
use super::punto::{self, Hecho, Punto, Tocado, mismo, sin_vuelta};
use crate::guardado::{Lectura, escribe_json, lee_json};
use crate::motor::herramienta::{Clase, describe};
use crate::motor::texto;
use crate::piezas::ahora;

const INDICE: &str = "indice.json";
/// Lo mismo que se guardan las copias de haber vuelto.
const UN_MES: Duration = Duration::from_secs(30 * 86_400);
/// De ahí para arriba no se guarda: de ese archivo no se sabrá cómo estaba.
const CABE: usize = 16 << 20;
/// Las herramientas de OpenCode que no hacen nada fuera de la conversación.
const DE_CASA: [&str; 7] = ["todowrite", "todoread", "skill", "question", "plan_exit", "lsp", "external_directory"];

/// Lo que ha pasado desde que se le mandó un mensaje. Al volver atrás también se apunta uno, sin número: así lo que
/// cambia Lup no parece de otro.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Turno {
    numero: Option<String>,
    archivos: Vec<Apunte>,
    hecho: Hecho,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Apunte {
    ruta: PathBuf,
    habia: Guardado,
    dejo: Guardado,
    cuando: u64,
    /// Entre dos cambios suyos de este mismo mensaje, lo tocó otro.
    otra_mano: bool,
    /// Lo tocó otro entre el mensaje anterior y este.
    salto: bool,
    /// Los últimos cambios, si aún no se han podido comprobar.
    #[serde(skip)]
    cadena: Option<Cadena>,
}

/// Unos cambios seguidos de los que solo se sabe qué trozo cambia cada uno. Valen si encajan de punta a punta: desde cómo
/// estaba el archivo hasta cómo está al final, o hasta donde empieza un cambio que sí se sabe entero.
#[derive(Debug, Clone, Default, PartialEq)]
struct Cadena {
    /// Cómo lo había dejado ella en este mismo mensaje, si ya lo había tocado.
    desde: Option<Estado>,
    /// Y si no, cómo podía estar.
    quizas: Vec<Estado>,
    trozos: Vec<Trozo>,
}

/// Quita un texto y pone otro, una vez o en todos los sitios.
#[derive(Debug, Clone, PartialEq)]
struct Trozo {
    antes: String,
    ahora: String,
    todos: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Guardado {
    NoSeSabe,
    NoEstaba,
    /// Está en la carpeta del diario, con este nombre.
    En(String),
}

/// Cómo está un archivo en un momento.
#[derive(Debug, Clone, PartialEq)]
enum Estado {
    NoSeSabe,
    NoEsta,
    Asi(Vec<u8>),
}

/// Lo que se vio en el disco cuando dijo lo que iba a hacer. A veces ya lo había hecho.
struct Pendiente {
    nombre: String,
    entrada: Value,
    vistos: Vec<(PathBuf, Estado)>,
}

pub struct Diario {
    carpeta: PathBuf,
    turnos: Vec<Turno>,
    pendientes: HashMap<String, Pendiente>,
    /// Cómo estaba lo último que se supo de cada archivo que ha leído o tocado. Con cada mensaje se mira otra vez.
    sabidos: Vec<(PathBuf, Estado)>,
}

/// Cuántos se vuelven a mirar con cada mensaje: los últimos.
const SABIDOS: usize = 200;

impl Diario {
    /// El de ese hilo, con lo que ya tuviera. Quita los que nadie toca desde hace un mes.
    pub fn abre(sitio: &Path, hilo: u64) -> Self {
        let todos = sitio.join("puntos");
        for uno in fs::read_dir(&todos).into_iter().flatten().flatten() {
            let indice = uno.path().join(INDICE);
            let viejo = fs::metadata(&indice).and_then(|datos| datos.modified()).is_ok_and(|cuando| {
                SystemTime::now().duration_since(cuando).is_ok_and(|hace| hace > UN_MES)
            });
            if viejo {
                fs::remove_dir_all(uno.path()).ok();
            }
        }
        let carpeta = todos.join(hilo.to_string());
        let turnos = match lee_json(&carpeta.join(INDICE)) {
            Lectura::Bien(turnos) => turnos,
            _ => vec![],
        };
        Self { carpeta, turnos, pendientes: HashMap::new(), sabidos: vec![] }
    }

    /// Donde están guardadas las copias que nombra `punto`.
    pub fn carpeta(&self) -> &Path {
        &self.carpeta
    }

    /// Se le acaba de mandar uno.
    pub fn mensaje(&mut self, numero: &str) {
        if self.turnos.last().is_some_and(|turno| turno.numero.as_deref() == Some(numero)) {
            return;
        }
        self.acaba();
        let tocados = self.turnos.iter().rev().flat_map(|turno| &turno.archivos).map(|uno| uno.ruta.clone());
        let mut rutas: Vec<PathBuf> = vec![];
        for ruta in self.sabidos.drain(..).rev().map(|(ruta, _)| ruta).chain(tocados) {
            if rutas.len() < SABIDOS && !rutas.iter().any(|otra| mismo(otra, &ruta)) {
                rutas.push(ruta);
            }
        }
        self.sabidos = rutas.into_iter().rev().map(|ruta| (ruta.clone(), Estado::de(&ruta))).collect();
        self.turnos.push(Turno { numero: Some(numero.into()), ..Turno::default() });
        self.limpia();
        self.apunta();
    }

    /// Dice lo que va a hacer, o cuenta mejor lo que ya había dicho.
    pub fn va_a(&mut self, id: &str, nombre: &str, entrada: &Value, carpeta: &Path) {
        let suyo = self.pendientes.entry(id.into()).or_insert_with(|| Pendiente {
            nombre: String::new(),
            entrada: Value::Null,
            vistos: vec![],
        });
        (suyo.nombre, suyo.entrada) = (nombre.into(), entrada.clone());
        let clase = describe(nombre, entrada).clase;
        if clase == Clase::Lectura {
            for ruta in los_que_nombra(entrada, carpeta) {
                if let como @ Estado::Asi(_) = Estado::de(&ruta) {
                    self.se_sabe(&ruta, como);
                }
            }
        } else if clase == Clase::Edicion {
            for ruta in los_que_nombra(entrada, carpeta) {
                if !suyo.vistos.iter().any(|(otra, _)| mismo(otra, &ruta)) {
                    let como = Estado::de(&ruta);
                    suyo.vistos.push((ruta, como));
                }
            }
        }
    }

    /// Ha acabado con eso, bien o mal, y lo que ha dicho al acabar.
    pub fn hecho(&mut self, id: &str, error: bool, dicho: &str) {
        let Some(suyo) = self.pendientes.remove(id) else { return };
        self.cierra(suyo, (!error).then_some(dicho));
        self.apunta();
    }

    fn se_sabe(&mut self, ruta: &Path, como: Estado) {
        self.sabidos.retain(|(otra, _)| !mismo(otra, ruta));
        self.sabidos.push((ruta.into(), como));
    }

    fn sabido(&self, ruta: &Path) -> Estado {
        self.sabidos.iter().find(|(otra, _)| mismo(otra, ruta)).map_or(Estado::NoSeSabe, |(_, como)| como.clone())
    }

    /// Ya no va a contar nada más. Lo que se quedó a medias puede haber cambiado algo.
    pub fn acaba(&mut self) {
        let mut quedan: Vec<_> = std::mem::take(&mut self.pendientes).into_iter().collect();
        quedan.sort_by(|uno, otro| uno.0.cmp(&otro.0));
        let habia = !quedan.is_empty();
        quedan.into_iter().for_each(|(_, suyo)| self.cierra(suyo, None));
        if self.comprueba_lo_que_queda() || habia {
            self.apunta();
        }
    }

    /// `dicho` es lo que ha contestado su herramienta. Nada, si no ha acabado bien.
    fn cierra(&mut self, suyo: Pendiente, dicho: Option<&str>) {
        let Pendiente { nombre, entrada, vistos } = suyo;
        if describe(&nombre, &entrada).clase != Clase::Edicion {
            if let Some(turno) = self.turnos.last_mut() {
                apunta_lo_demas(&nombre, &entrada, &mut turno.hecho);
            }
            return;
        }
        let cuenta: Vec<Contado> = dicho.map(|dicho| contados(&entrada, &vistos, dicho)).unwrap_or_default();
        let mut quedan: Vec<(PathBuf, Estado)> =
            vistos.iter().filter(|(ruta, _)| !cuenta.iter().any(|uno| mismo(&uno.ruta, ruta))).cloned().collect();
        // Uno que ya no está, junto a otro del que sí cuenta el cambio: lo ha movido, y lo que cuenta es de los dos.
        let falta_otro = quedan.iter().any(|(ruta, _)| Estado::de(ruta) == Estado::NoEsta);
        let movido = match (&cuenta[..], &quedan[..]) {
            ([uno], [(_, Estado::NoEsta)]) if falta_otro && uno.dice_como_estaba() => quedan.pop().map(|(de, _)| de),
            _ => None,
        };
        for uno in cuenta {
            let hay = Estado::de(&uno.ruta);
            let visto = vistos.iter().find(|(ruta, _)| mismo(ruta, &uno.ruta)).map_or(Estado::NoSeSabe, |(_, como)| como.clone());
            match deduce(&uno.como, &visto, &hay, &self.sabido(&uno.ruta), falta_otro) {
                Deducido::Cierto(habia, dejo) => {
                    if let Some(de) = &movido {
                        self.toca(de.clone(), habia, Estado::NoEsta);
                        self.toca(uno.ruta, Estado::NoEsta, dejo);
                    } else {
                        self.toca(uno.ruta, habia, dejo);
                    }
                }
                Deducido::Solo(trozo) => self.encadena(uno.ruta, trozo, visto, hay),
            }
        }
        for (ruta, visto) in quedan {
            let hay = Estado::de(&ruta);
            if !visto.a_medias_de(&hay) {
                self.toca(ruta, visto, hay);
            } else if dicho.is_some() || visto != hay {
                // O no lo ha cambiado, o cuando se miró ya lo había hecho, o estaba en ello.
                self.toca(ruta, Estado::NoSeSabe, hay);
            }
        }
    }

    /// Dónde está lo apuntado de ese archivo en este mensaje.
    fn en_este(&self, ruta: &Path) -> Option<usize> {
        self.turnos.last()?.archivos.iter().position(|uno| mismo(&uno.ruta, ruta))
    }

    fn este(&mut self, ix: usize) -> Option<&mut Apunte> {
        self.turnos.last_mut()?.archivos.get_mut(ix)
    }

    /// Consta que ha cambiado ese archivo, y cómo estaba justo antes.
    fn toca(&mut self, ruta: PathBuf, habia: Estado, dejo: Estado) {
        self.se_sabe(&ruta, dejo.clone());
        let queda = self.guarda(&dejo);
        let Some(ix) = self.en_este(&ruta) else {
            let salto = self.como_lo_dejo(&ruta).is_some_and(|previo| !previo.igual(&habia));
            let habia = self.guarda(&habia);
            let apunte = Apunte { ruta, habia, dejo: queda, cuando: ahora(), otra_mano: false, salto, cadena: None };
            return self.turnos.last_mut().into_iter().for_each(|turno| turno.archivos.push(apunte.clone()));
        };
        // Lo que quedaba por comprobar acaba donde empieza este.
        let sigue = self.comprueba(ix, &habia) || self.como_lo_dejo(&ruta).is_some_and(|previo| previo.igual(&habia));
        if let Some(apunte) = self.este(ix) {
            (apunte.dejo, apunte.cuando) = (queda, ahora());
            apunte.otra_mano |= !sigue;
        }
    }

    /// Consta que ha cambiado ese trozo, pero no cómo estaba el archivo.
    fn encadena(&mut self, ruta: PathBuf, trozo: Trozo, visto: Estado, hay: Estado) {
        let quizas = vec![self.sabido(&ruta), visto];
        let queda = self.guarda(&hay);
        let ix = self.en_este(&ruta);
        let desde = ix.and_then(|_| self.como_lo_dejo(&ruta));
        match ix.and_then(|ix| self.este(ix)) {
            Some(apunte) => {
                (apunte.dejo, apunte.cuando) = (queda, ahora());
                let cadena = apunte.cadena.get_or_insert_with(|| Cadena { desde, ..Cadena::default() });
                cadena.trozos.push(trozo);
            }
            None => {
                let cadena = Some(Cadena { desde: None, quizas, trozos: vec![trozo] });
                let habia = Guardado::NoSeSabe;
                let apunte = Apunte { ruta, habia, dejo: queda, cuando: ahora(), otra_mano: false, salto: false, cadena };
                self.turnos.last_mut().into_iter().for_each(|turno| turno.archivos.push(apunte.clone()));
            }
        }
    }

    /// Los cambios sin comprobar de ese archivo tienen que acabar así. Devuelve si había y encajan.
    fn comprueba(&mut self, ix: usize, acaban: &Estado) -> bool {
        let Some(apunte) = self.este(ix) else { return false };
        let Some(cadena) = apunte.cadena.take() else { return false };
        let ruta = apunte.ruta.clone();
        if let Some(desde) = &cadena.desde {
            let encajan = cadena.hace(desde).is_some_and(|sale| sale.igual(acaban))
                || cadena.deshace(acaban).is_some_and(|sale| sale.igual(desde));
            self.este(ix).into_iter().for_each(|apunte| apunte.otra_mano |= !encajan);
            return encajan;
        }
        let vale = |como: &&Estado| cadena.hace(como).is_some_and(|sale| sale.igual(acaban));
        let Some(habia) = cadena.quizas.iter().find(vale).cloned().or_else(|| cadena.deshace(acaban)) else { return false };
        let anterior = self.turnos.iter().rev().skip(1).flat_map(|turno| &turno.archivos).find(|uno| mismo(&uno.ruta, &ruta));
        let salto = anterior.is_some_and(|uno| !self.abre_guardado(&uno.dejo).igual(&habia));
        let guardado = self.guarda(&habia);
        self.este(ix).into_iter().for_each(|apunte| (apunte.habia, apunte.salto) = (guardado.clone(), salto));
        true
    }

    /// Lo que siga sin comprobar tiene que acabar como están ahora los archivos. Devuelve si había algo.
    fn comprueba_lo_que_queda(&mut self) -> bool {
        let quedan = self.turnos.last().into_iter().flat_map(|turno| turno.archivos.iter().enumerate());
        let quedan: Vec<(usize, Guardado)> =
            quedan.filter(|(_, uno)| uno.cadena.is_some()).map(|(ix, uno)| (ix, uno.dejo.clone())).collect();
        for (ix, dejo) in &quedan {
            let acaban = self.abre_guardado(dejo);
            self.comprueba(*ix, &acaban);
        }
        !quedan.is_empty()
    }

    /// Los de ese mensaje que aún no se sabe cómo estaban, buscados en el retrato que se hizo al mandarlo.
    pub fn con_el_retrato(&mut self, numero: &str, busca: impl Fn(&Path) -> Option<Vec<u8>>) {
        let Some(turno) = self.turnos.iter().position(|turno| turno.numero.as_deref() == Some(numero)) else { return };
        let faltan = self.turnos[turno].archivos.iter().enumerate();
        let faltan: Vec<(usize, PathBuf)> =
            faltan.filter(|(_, uno)| uno.habia == Guardado::NoSeSabe).map(|(ix, uno)| (ix, uno.ruta.clone())).collect();
        let mut hay = false;
        for (ix, ruta) in faltan {
            let Some(habia) = busca(&ruta).map(Estado::Asi) else { continue };
            let anterior = self.turnos[..turno].iter().rev().flat_map(|turno| &turno.archivos).find(|uno| mismo(&uno.ruta, &ruta));
            let salto = anterior.is_some_and(|uno| !self.abre_guardado(&uno.dejo).igual(&habia));
            let guardado = self.guarda(&habia);
            let apunte = &mut self.turnos[turno].archivos[ix];
            (apunte.habia, apunte.salto, hay) = (guardado, salto, true);
        }
        if hay {
            self.apunta();
        }
    }

    /// Cómo quedó la última vez que consta. Nada, si nunca lo ha tocado.
    fn como_lo_dejo(&self, ruta: &Path) -> Option<Estado> {
        let apuntes = self.turnos.iter().rev().flat_map(|turno| &turno.archivos);
        Some(self.abre_guardado(&apuntes.into_iter().find(|uno| mismo(&uno.ruta, ruta))?.dejo))
    }

    fn abre_guardado(&self, guardado: &Guardado) -> Estado {
        match guardado {
            Guardado::NoSeSabe => Estado::NoSeSabe,
            Guardado::NoEstaba => Estado::NoEsta,
            Guardado::En(nombre) => fs::read(self.carpeta.join(nombre)).map_or(Estado::NoSeSabe, Estado::Asi),
        }
    }

    fn guarda(&self, como: &Estado) -> Guardado {
        match como {
            Estado::NoSeSabe => Guardado::NoSeSabe,
            Estado::NoEsta => Guardado::NoEstaba,
            Estado::Asi(bytes) => {
                let nombre = uuid::Uuid::new_v4().simple().to_string();
                let guardado = fs::create_dir_all(&self.carpeta).and_then(|()| fs::write(self.carpeta.join(&nombre), bytes));
                guardado.map_or(Guardado::NoSeSabe, |()| Guardado::En(nombre))
            }
        }
    }

    fn apunta(&mut self) {
        // Si no se deja escribir, al volver a abrir Lup no constará: `Plan` lo compara con lo hablado.
        if escribe_json(&self.carpeta.join(INDICE), &self.turnos).is_ok() {
            self.limpia();
        }
    }

    /// Lo que guardó y ya no nombra nadie.
    fn limpia(&self) {
        let apuntes = || self.turnos.iter().flat_map(|turno| &turno.archivos).flat_map(|uno| [&uno.habia, &uno.dejo]);
        for uno in fs::read_dir(&self.carpeta).into_iter().flatten().flatten() {
            let nombre = uno.file_name().to_string_lossy().into_owned();
            let suyo = uuid::Uuid::try_parse(&nombre).is_ok();
            if suyo && !apuntes().any(|guardado| matches!(guardado, Guardado::En(otro) if *otro == nombre)) {
                fs::remove_file(uno.path()).ok();
            }
        }
    }

    /// Lup ha devuelto estos archivos: cómo estaban y cómo han quedado.
    pub fn han_vuelto(&mut self, archivos: Vec<Cambiado>) {
        let estado = |bytes: Option<Vec<u8>>| bytes.map_or(Estado::NoEsta, Estado::Asi);
        let apuntes = archivos.into_iter().map(|(ruta, habia, dejo)| Apunte {
            ruta,
            habia: self.guarda(&estado(habia)),
            dejo: self.guarda(&estado(dejo)),
            cuando: ahora(),
            otra_mano: false,
            salto: false,
            cadena: None,
        });
        let turno = Turno { archivos: apuntes.collect(), ..Turno::default() };
        self.turnos.push(turno);
        self.apunta();
    }

    /// Se ha deshecho el haber vuelto. Si lo último no es eso, no hay nada que quitar.
    pub fn deshecha(&mut self) {
        if self.turnos.last().is_some_and(|turno| turno.numero.is_none()) {
            self.turnos.pop();
            self.apunta();
        }
    }

    /// El hilo trabaja ahora en otra carpeta: lo apuntado era de la otra, y ahí ya no hay que tocar nada.
    pub fn olvida(&mut self) {
        (self.turnos, self.pendientes, self.sabidos) = (vec![], HashMap::new(), vec![]);
        self.apunta();
    }

    /// Todo lo que consta desde ese mensaje. Nada, si de él no hay nada apuntado.
    pub fn punto(&mut self, numero: &str) -> Option<Punto> {
        if self.comprueba_lo_que_queda() {
            self.apunta();
        }
        let desde = self.turnos.iter().position(|turno| turno.numero.as_deref() == Some(numero))?;
        let mut punto = Punto::default();
        // Los que no se sabe cómo estaban van también aquí, para no volver a mirarlos en los mensajes siguientes.
        let mut sin_saber: Vec<PathBuf> = vec![];
        for turno in &self.turnos[desde..] {
            punto.hecho.ordenes.extend(turno.hecho.ordenes.iter().cloned());
            punto.hecho.agentes.extend(turno.hecho.agentes.iter().cloned());
            punto.hecho.fuera.extend(turno.hecho.fuera.iter().cloned());
            for uno in &turno.archivos {
                if sin_saber.iter().any(|ruta| mismo(ruta, &uno.ruta)) {
                    continue;
                }
                let (dejo, borro) = match &uno.dejo {
                    Guardado::En(nombre) => {
                        let bytes = fs::read(self.carpeta.join(nombre)).ok();
                        (bytes.map(|bytes| sin_vuelta(&String::from_utf8_lossy(&bytes))), false)
                    }
                    Guardado::NoEstaba => (None, true),
                    Guardado::NoSeSabe => (None, false),
                };
                // Sin saber cómo lo dejó no se puede saber si es de otro lo que hay.
                let otra_mano = uno.otra_mano || (dejo.is_none() && !borro);
                if let Some(ya) = punto.archivos.iter_mut().find(|ya| mismo(&ya.ruta, &uno.ruta)) {
                    ya.otra_mano |= otra_mano || uno.salto;
                    (ya.dejo, ya.borro, ya.cuando) = (dejo, borro, Some(uno.cuando));
                    continue;
                }
                let copia = match &uno.habia {
                    Guardado::En(nombre) if self.carpeta.join(nombre).is_file() => Some(nombre.clone()),
                    Guardado::NoEstaba => None,
                    _ => {
                        sin_saber.push(uno.ruta.clone());
                        continue;
                    }
                };
                punto.archivos.push(Tocado { ruta: uno.ruta.clone(), copia, dejo, borro, cuando: Some(uno.cuando), otra_mano });
            }
        }
        punto.hecho.archivos = sin_saber;
        Some(punto)
    }
}

impl Estado {
    /// Cómo está ahora mismo en el disco.
    fn de(ruta: &Path) -> Self {
        match copia::lee(ruta) {
            Ok(None) => Self::NoEsta,
            Ok(Some(bytes)) if bytes.len() <= CABE => Self::Asi(bytes),
            _ => Self::NoSeSabe,
        }
    }

    /// Pone lo mismo, sin mirar los finales de línea. De lo que no se sabe no se puede decir.
    fn igual(&self, otro: &Self) -> bool {
        match (self, otro) {
            (Self::NoEsta, Self::NoEsta) => true,
            (Self::Asi(uno), Self::Asi(otro)) => uno == otro || String::from_utf8(otro.clone()).is_ok_and(|otro| dice(uno, &otro)),
            _ => false,
        }
    }

    /// Puede ser lo que hay, a medio escribir: quien escribe un archivo primero lo vacía y luego lo llena. O lo mismo.
    fn a_medias_de(&self, hay: &Self) -> bool {
        match (self, hay) {
            (Self::Asi(visto), Self::Asi(hay)) => hay.starts_with(visto),
            _ => self == hay,
        }
    }

    fn dice(&self, texto: &str) -> bool {
        matches!(self, Self::Asi(bytes) if dice(bytes, texto))
    }
}

fn dice(bytes: &[u8], texto: &str) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|suyo| sin_vuelta(suyo) == sin_vuelta(texto))
}

impl Cadena {
    fn hace(&self, desde: &Estado) -> Option<Estado> {
        self.trozos.iter().try_fold(desde.clone(), |como, trozo| trozo.hace(&como))
    }

    fn deshace(&self, acaban: &Estado) -> Option<Estado> {
        self.trozos.iter().rev().try_fold(acaban.clone(), |como, trozo| trozo.deshace(&como))
    }
}

impl Trozo {
    /// Con los finales de línea del archivo: ella puede decirlos de la otra clase.
    fn como_en(&self, hay: &str) -> (String, String) {
        let a_su_manera = |dicho: &str| {
            if hay.contains("\r\n") && !dicho.contains('\r') && !hay.contains(dicho) { dicho.replace('\n', "\r\n") } else { dicho.into() }
        };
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

    /// Cómo estaba sin él. Solo si lo que puso sale una vez: si no, no se sabe dónde fue.
    fn deshace(&self, como: &Estado) -> Option<Estado> {
        let hay = como.texto()?;
        let (antes, ahora) = self.como_en(&hay);
        let se_sabe = !ahora.is_empty() && hay.matches(&ahora).count() == 1 && !antes.contains('\u{fffd}');
        se_sabe.then(|| Estado::Asi(hay.replacen(&ahora, &antes, 1).into_bytes()))
    }
}

/// Un cambio, como lo cuenta ella.
struct Contado {
    ruta: PathBuf,
    como: Dicho,
}

enum Dicho {
    /// Todo el archivo, antes y después; o solo el trozo, que no lo dice. Sin lo de antes, es que no estaba.
    Entero { antes: Option<String>, ahora: String },
    Trozo(Trozo),
    /// Lo escribe entero. De cómo estaba, como mucho, dice que no estaba.
    Escribe { ahora: String, no_estaba: bool },
}

impl Contado {
    fn dice_como_estaba(&self) -> bool {
        matches!(self.como, Dicho::Entero { antes: Some(_), .. })
    }
}

fn contados(entrada: &Value, vistos: &[(PathBuf, Estado)], dicho: &str) -> Vec<Contado> {
    let suelto = |de: &Value, clave: &str| de[clave].as_str().map(String::from);
    let Some(archivos) = entrada["archivos"].as_array() else {
        // No ha contado cómo queda. Se sabe lo que iba a hacer.
        let como = match (suelto(entrada, "old_string"), suelto(entrada, "new_string"), suelto(entrada, "content")) {
            (Some(antes), Some(ahora), _) => Dicho::Trozo(Trozo { antes, ahora, todos: entrada["replace_all"] == true }),
            // Así lo dice OpenCode. Si estaba, dice «Wrote file».
            (_, _, Some(ahora)) => Dicho::Escribe { ahora, no_estaba: dicho.starts_with("Created file") },
            _ => return vec![],
        };
        return vistos.first().map(|(ruta, _)| Contado { ruta: ruta.clone(), como }).into_iter().collect();
    };
    // De los que no cuenta nada, o no cuadra, sale de lo que se vio.
    let suyos = archivos.iter().filter_map(|archivo| {
        let dicha = Path::new(Some(texto(archivo, "a")).filter(|a| !a.is_empty()).unwrap_or(texto(archivo, "ruta")));
        // Con la ruta entera, que ya se hizo al mirarlo.
        let ruta = vistos.iter().map(|(ruta, _)| ruta).find(|ruta| mismo(ruta, dicha) || ruta.ends_with(dicha))?;
        let (antes, ahora) = match (suelto(archivo, "ahora"), suelto(archivo, "parche")) {
            (Some(ahora), _) => (suelto(archivo, "antes"), ahora),
            // Codex: el texto de los nuevos y de los que borra, y un parche de los que cambia.
            (None, Some(parche)) => match texto(archivo, "clase") {
                "nuevo" => (None, parche),
                "borra" => (Some(parche), String::new()),
                _ => {
                    let hay = Estado::de(ruta).texto()?;
                    (Some(deshaz_el_parche(&parche, &hay)?), hay)
                }
            },
            _ => return None,
        };
        Some(Contado { ruta: ruta.clone(), como: Dicho::Entero { antes, ahora } })
    });
    suyos.collect()
}

/// Los archivos de los que habla un paso suyo.
pub fn los_que_nombra(entrada: &Value, carpeta: &Path) -> Vec<PathBuf> {
    let de_la_lista = entrada["archivos"].as_array().into_iter().flatten().flat_map(|archivo| [texto(archivo, "ruta"), texto(archivo, "a")]);
    let sitios = entrada["sitios"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let sueltos = ["file_path", "notebook_path"].map(|clave| texto(entrada, clave));
    // Mientras no dice cuál, el nombre es el de la herramienta: eso no es un archivo.
    let todos = de_la_lista.chain(sitios).chain(sueltos).filter(|ruta| !ruta.is_empty() && !matches!(*ruta, "edit" | "write" | "patch"));
    todos.map(|ruta| carpeta.join(ruta)).collect()
}

enum Deducido {
    /// Cómo estaba y cómo lo ha dejado. Puede que lo primero no se sepa.
    Cierto(Estado, Estado),
    /// Solo se sabe el trozo que cambia.
    Solo(Trozo),
}

/// Con lo que cuenta, lo que se vio al anunciarlo, lo que hay al acabar y lo último que se sabía de ese archivo.
fn deduce(dicho: &Dicho, visto: &Estado, hay: &Estado, sabido: &Estado, falta_otro: bool) -> Deducido {
    use Deducido::{Cierto, Solo};
    // Si se vio antes de que lo tocara, así estaba.
    let a_tiempo = |ahora: &str| matches!(visto, Estado::Asi(_)) && !visto.a_medias_de(hay) && !visto.dice(ahora);
    let queda = |ahora: &str| if hay.dice(ahora) { hay.clone() } else { con_lo_suyo(ahora, hay) };
    match dicho {
        // Dice que es nuevo. Si se vio que ya estaba, vuelve a lo que se vio.
        Dicho::Entero { antes: None, ahora } => Cierto(if a_tiempo(ahora) { visto.clone() } else { Estado::NoEsta }, hay.clone()),
        Dicho::Entero { antes: Some(antes), ahora } => {
            // Si dice cómo estaba, es que estaba: no se vio porque lo estaba cambiando por otro, o porque lo ha traído de
            // otro sitio.
            if *visto == Estado::NoEsta && *hay != Estado::NoEsta && (falta_otro || antes.is_empty()) {
                return Cierto(Estado::NoEsta, hay.clone());
            }
            let borrado = *hay == Estado::NoEsta && ahora.is_empty();
            if borrado || hay.dice(ahora) || visto.dice(antes) || sabido.dice(antes) {
                // Lo que se vio lleva hasta el último byte. Si no se llegó a ver, se rehace con lo que cuenta.
                let de_verdad = [visto, sabido].into_iter().find(|como| como.dice(antes)).cloned();
                return Cierto(de_verdad.unwrap_or_else(|| con_lo_suyo(antes, hay)), if borrado { Estado::NoEsta } else { queda(ahora) });
            }
            deduce(&Dicho::Trozo(Trozo { antes: antes.clone(), ahora: ahora.clone(), todos: false }), visto, hay, sabido, falta_otro)
        }
        Dicho::Trozo(trozo) => match trozo.hace(visto) {
            // Si lo nuevo lleva dentro lo viejo, lo que se vio puede ser ya lo suyo.
            Some(sale) if a_tiempo("") && !(trozo.ahora.contains(&trozo.antes) && visto.lleva(&trozo.ahora)) => {
                Cierto(visto.clone(), if sale.igual(hay) { hay.clone() } else { sale })
            }
            _ => Solo(trozo.clone()),
        },
        Dicho::Escribe { ahora, no_estaba } => {
            let habia = if a_tiempo(ahora) {
                visto.clone()
            } else if *no_estaba || *visto == Estado::NoEsta {
                Estado::NoEsta
            } else {
                sabido.clone()
            };
            Cierto(habia, queda(ahora))
        }
    }
}

impl Estado {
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

/// Lo que ella cuenta, con la marca que lleva el archivo al principio, que no la dice. Si no era texto, no se sabe.
fn con_lo_suyo(texto: &str, hay: &Estado) -> Estado {
    const MARCA: &str = "\u{feff}";
    if texto.contains('\u{fffd}') {
        return Estado::NoSeSabe;
    }
    let la_lleva = matches!(hay, Estado::Asi(bytes) if bytes.starts_with(MARCA.as_bytes()));
    let marca = if la_lleva && !texto.starts_with(MARCA) { MARCA } else { "" };
    Estado::Asi(format!("{marca}{texto}").into_bytes())
}

/// Cómo estaba un archivo antes de un parche, con lo que hay ahora.
///
/// O cuadra todo, línea a línea y en su sitio, o nada: media vuelta atrás sería peor que ninguna.
fn deshaz_el_parche(parche: &str, hay: &str) -> Option<String> {
    let suelta = |linea: &str| linea.trim_end_matches('\n').trim_end_matches('\r').to_string();
    let mut lineas: Vec<String> = hay.split_inclusive('\n').map(String::from).collect();
    let final_ = if hay.contains("\r\n") { "\r\n" } else { "\n" };
    let trozos = trozos_de(parche)?;
    // Del último al primero: así no se mueve el sitio de los que faltan.
    for trozo in trozos.iter().rev() {
        let mut va = trozo.desde;
        for linea in &trozo.lineas {
            let esta = || lineas.get(va).is_some_and(|hay| suelta(hay) == suelta(&linea.texto) && hay.ends_with('\n') != linea.sin_final);
            match linea.signo {
                ' ' if esta() => va += 1,
                '+' if esta() => {
                    lineas.remove(va);
                }
                '-' => {
                    let final_ = if linea.sin_final { "" } else { final_ };
                    lineas.insert(va, format!("{}{final_}", suelta(&linea.texto)));
                    va += 1;
                }
                _ => return None,
            }
        }
    }
    Some(lineas.concat())
}

struct DeParche {
    /// En qué línea de lo de ahora empieza, contando desde cero.
    desde: usize,
    lineas: Vec<Linea>,
}

struct Linea {
    signo: char,
    texto: String,
    /// Es la última del archivo, y no acaba en salto de línea.
    sin_final: bool,
}

/// Los trozos de un parche de los de siempre. Nada, si no tiene ninguno o sus números no salen.
fn trozos_de(parche: &str) -> Option<Vec<DeParche>> {
    let mut trozos: Vec<DeParche> = vec![];
    let (mut antes, mut ahora) = (0, 0);
    for linea in parche.split_terminator('\n') {
        if let Some(ultima) = trozos.last_mut().and_then(|trozo| trozo.lineas.last_mut()).filter(|_| linea.starts_with("\\ ")) {
            ultima.sin_final = true;
        } else if (antes, ahora) == (0, 0) {
            // Entre un trozo y otro solo puede haber cabeceras.
            if let Some(numeros) = linea.strip_prefix("@@ ") {
                let mut partes = numeros.split(' ');
                let mut lee = |marca| numeros_de(partes.next()?.strip_prefix(marca)?);
                let ((_, de_antes), (empieza, de_ahora)) = (lee('-')?, lee('+')?);
                (antes, ahora) = (de_antes, de_ahora);
                // Sin ninguna línea, dice la que va delante.
                let desde = if de_ahora == 0 { empieza } else { empieza.checked_sub(1)? };
                trozos.push(DeParche { desde, lineas: vec![] });
            }
        } else {
            // Una vacía es de las que no cambian, sin su espacio delante.
            let signo = linea.chars().next().filter(|letra| *letra != '\r').unwrap_or(' ');
            let texto = linea.strip_prefix(signo).unwrap_or(linea).to_string();
            antes = if signo == '+' { antes } else { antes.checked_sub(1)? };
            ahora = if signo == '-' { ahora } else { ahora.checked_sub(1)? };
            trozos.last_mut()?.lineas.push(Linea { signo, texto, sin_final: false });
        }
    }
    (!trozos.is_empty() && (antes, ahora) == (0, 0)).then_some(trozos)
}

/// «12,3» → (12, 3). Sin la coma es una sola línea.
fn numeros_de(dicho: &str) -> Option<(usize, usize)> {
    let (desde, cuantas) = dicho.split_once(',').unwrap_or((dicho, "1"));
    Some((desde.parse().ok()?, cuantas.parse().ok()?))
}

/// Lo que ha hecho sin pasar por sus herramientas de editar.
fn apunta_lo_demas(nombre: &str, entrada: &Value, hecho: &mut Hecho) {
    match describe(nombre, entrada).clase {
        _ if matches!(nombre, "subagent" | "task") => {
            let encargo = Some(texto(entrada, "description")).filter(|dicho| !dicho.is_empty());
            hecho.agentes.push(encargo.unwrap_or("Un encargo").into());
        }
        Clase::Otra if DE_CASA.contains(&nombre) || nombre.is_empty() => {}
        Clase::Otra => hecho.fuera.push(describe(nombre, entrada).objeto),
        _ => punto::apunta(nombre, entrada, hecho),
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::super::antes::pruebas::Casa;
    use super::*;

    /// Una carpeta de proyecto y un hilo que trabaja en ella.
    struct Obra {
        casa: Casa,
    }

    impl Obra {
        fn nueva(nombre: &str) -> Self {
            Self { casa: Casa::nueva(&format!("diario-{nombre}")) }
        }

        fn ruta(&self, nombre: &str) -> PathBuf {
            self.casa.sitio().join("obra").join(nombre)
        }

        fn pon(&self, nombre: &str, dice: &[u8]) {
            copia::deja(&self.ruta(nombre), Some(dice)).unwrap();
        }

        fn quita(&self, nombre: &str) {
            copia::deja(&self.ruta(nombre), None).unwrap();
        }

        fn hilo(&self, numero: u64) -> Diario {
            Diario::abre(self.casa.sitio(), numero)
        }

        fn sitio(&self) -> PathBuf {
            self.casa.sitio().join("obra")
        }

        /// Lo dice, lo hace y lo cuenta, como OpenCode: el archivo entero, antes y después.
        fn cambia(&self, diario: &mut Diario, id: &str, nombre: &str, queda: &str) {
            let ruta = self.ruta(nombre);
            diario.va_a(id, "Edit", &json!({"file_path": ruta}), &self.sitio());
            let habia = copia::lee(&ruta).unwrap();
            self.pon(nombre, queda.as_bytes());
            let habia = habia.map(|habia| String::from_utf8_lossy(&habia).into_owned());
            self.cuenta(diario, id, nombre, habia.as_deref(), queda);
        }

        fn cuenta(&self, diario: &mut Diario, id: &str, nombre: &str, antes: Option<&str>, ahora: &str) {
            let clase = if antes.is_some() { "cambia" } else { "nuevo" };
            let suyo = json!({"ruta": self.ruta(nombre), "clase": clase, "antes": antes, "ahora": ahora, "parche": ahora});
            diario.va_a(id, "Edit", &json!({"file_path": self.ruta(nombre), "archivos": [suyo]}), &self.sitio());
            diario.hecho(id, false, "");
        }

        /// Cómo estaba ese archivo en ese mensaje, según el diario: `None` si no vuelve.
        fn era(&self, diario: &mut Diario, numero: &str, nombre: &str) -> Option<Option<Vec<u8>>> {
            let punto = diario.punto(numero).unwrap();
            let suyo = punto.archivos.iter().find(|uno| mismo(&uno.ruta, &self.ruta(nombre)))?;
            Some(suyo.copia.as_ref().map(|copia| fs::read(diario.carpeta().join(copia)).unwrap()))
        }

        fn de_otro(&self, diario: &mut Diario, numero: &str, nombre: &str) -> bool {
            let punto = diario.punto(numero).unwrap();
            punto.archivos.iter().find(|uno| mismo(&uno.ruta, &self.ruta(nombre))).unwrap().otra_mano
        }
    }

    #[test]
    fn se_sabe_como_estaba_en_cada_mensaje_hasta_el_ultimo_byte() {
        let obra = Obra::nueva("bytes");
        // Con su marca al principio, y finales de línea de los dos.
        let carta = b"\xef\xbb\xbfuno\r\ndos\ntres\r\n";
        obra.pon("carta.md", carta);
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        obra.cambia(&mut diario, "a", "carta.md", "uno\r\nDOS\r\n");
        obra.cambia(&mut diario, "b", "src/nuevo.rs", "a\n");
        diario.mensaje("m2");
        obra.cambia(&mut diario, "c", "carta.md", "UNO\r\nDOS\r\n");
        // Se cierra Lup y se vuelve a abrir.
        let mut diario = obra.hilo(1);
        assert_eq!(obra.era(&mut diario, "m1", "carta.md"), Some(Some(carta.to_vec())));
        assert_eq!(obra.era(&mut diario, "m1", "src/nuevo.rs"), Some(None));
        assert_eq!(obra.era(&mut diario, "m2", "carta.md"), Some(Some(b"uno\r\nDOS\r\n".to_vec())));
        assert_eq!(obra.era(&mut diario, "m2", "src/nuevo.rs"), None, "desde ese no lo ha tocado");
        assert!(!obra.de_otro(&mut diario, "m1", "carta.md"));
        let carta = &diario.punto("m1").unwrap().archivos[0];
        assert_eq!((carta.dejo.as_deref(), carta.borro), (Some("UNO\nDOS\n"), false));
        assert_eq!(diario.punto("m9"), None);
    }

    #[test]
    fn si_se_mira_tarde_vale_lo_que_ella_cuenta() {
        let obra = Obra::nueva("tarde");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        // Cuando Lup llega a mirar, ya está hecho.
        obra.pon("carta.md", b"\xef\xbb\xbfDOS\r\n");
        obra.cuenta(&mut diario, "a", "carta.md", Some("dos\r\n"), "DOS\r\n");
        assert_eq!(obra.era(&mut diario, "m1", "carta.md"), Some(Some(b"\xef\xbb\xbfdos\r\n".to_vec())));
        obra.pon("nuevo.md", b"a");
        obra.cuenta(&mut diario, "b", "nuevo.md", None, "a");
        assert_eq!(obra.era(&mut diario, "m1", "nuevo.md"), Some(None));
        // Lo que no era texto no se puede rehacer con lo que cuenta.
        obra.pon("foto.bin", b"b");
        obra.cuenta(&mut diario, "c", "foto.bin", Some("\u{fffd}\u{fffd}"), "b");
        assert_eq!(obra.era(&mut diario, "m1", "foto.bin"), None);
        assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("foto.bin")]);
    }

    #[test]
    fn lo_que_cambia_otro_entre_medias_se_nota() {
        let obra = Obra::nueva("otro");
        for nombre in ["a.md", "b.md", "c.md"] {
            obra.pon(nombre, b"uno\n");
        }
        let (mut uno, mut otro) = (obra.hilo(1), obra.hilo(2));
        uno.mensaje("m1");
        otro.mensaje("n1");
        // En el mismo mensaje.
        obra.cambia(&mut uno, "1", "a.md", "uno\ndos\n");
        obra.cambia(&mut otro, "1", "a.md", "uno\ndos\ndel otro\n");
        obra.cambia(&mut uno, "2", "a.md", "uno\ndos\ndel otro\ntres\n");
        // Entre un mensaje y el siguiente.
        obra.cambia(&mut uno, "3", "b.md", "uno\ndos\n");
        obra.pon("b.md", b"uno\ndos\na mano\n");
        uno.mensaje("m2");
        obra.cambia(&mut uno, "4", "b.md", "uno\ndos\na mano\ntres\n");
        obra.cambia(&mut uno, "5", "c.md", "dos\n");
        assert!(obra.de_otro(&mut uno, "m1", "a.md") && obra.de_otro(&mut uno, "m1", "b.md"));
        assert!(!obra.de_otro(&mut uno, "m1", "c.md"));
        // Volviendo solo al segundo, lo del otro se queda: ya estaba.
        assert!(!obra.de_otro(&mut uno, "m2", "b.md"));
        assert_eq!(obra.era(&mut uno, "m2", "b.md"), Some(Some(b"uno\ndos\na mano\n".to_vec())));
        // El otro empezó con lo que había puesto el primero, y ahí vuelve.
        assert_eq!(obra.era(&mut otro, "n1", "a.md"), Some(Some(b"uno\ndos\n".to_vec())));
    }

    #[test]
    fn varios_cambios_seguidos_en_el_mismo_archivo_no_son_de_otro() {
        let obra = Obra::nueva("seguidos");
        obra.pon("a.md", b"3");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        // Los ha hecho todos antes de que Lup mire el primero.
        for (id, antes, ahora) in [("a", "0", "1"), ("b", "1", "2"), ("c", "2", "3")] {
            obra.cuenta(&mut diario, id, "a.md", Some(antes), ahora);
        }
        assert_eq!(obra.era(&mut diario, "m1", "a.md"), Some(Some(b"0".to_vec())));
        assert!(!obra.de_otro(&mut diario, "m1", "a.md"));
    }

    #[test]
    fn con_solo_un_trozo_se_rehace_si_no_hay_duda() {
        let obra = Obra::nueva("trozo");
        let mut diario = obra.hilo(1);
        let trozo = |diario: &mut Diario, id: &str, nombre: &str, antes: &str, ahora: &str| {
            obra.cuenta(diario, id, nombre, Some(antes), ahora);
        };
        diario.mensaje("m1");
        // Se vio antes de que lo cambiara.
        obra.pon("visto.md", b"pan\r\nsal\r\npan\r\n");
        diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("visto.md")}), &obra.sitio());
        obra.pon("visto.md", b"miga\r\nsal\r\nmiga\r\n");
        trozo(&mut diario, "a", "visto.md", "pan", "miga");
        assert_eq!(obra.era(&mut diario, "m1", "visto.md"), Some(Some(b"pan\r\nsal\r\npan\r\n".to_vec())));
        // No se vio, pero lo nuevo sale una sola vez.
        obra.pon("claro.md", b"miga\r\nsal\r\n");
        trozo(&mut diario, "b", "claro.md", "pan", "miga");
        assert_eq!(obra.era(&mut diario, "m1", "claro.md"), Some(Some(b"pan\r\nsal\r\n".to_vec())));
        // Sale dos veces, o lo que hizo fue quitar: no se sabe dónde.
        obra.pon("dudoso.md", b"miga miga");
        trozo(&mut diario, "c", "dudoso.md", "pan", "miga");
        obra.pon("quita.md", b"sal\n");
        trozo(&mut diario, "d", "quita.md", "pan", "");
        let punto = diario.punto("m1").unwrap();
        assert_eq!(punto.hecho.archivos, [obra.ruta("dudoso.md"), obra.ruta("quita.md")]);
        assert_eq!(punto.archivos.len(), 2);
    }

    #[test]
    fn lo_que_borra_vuelve_y_lo_que_mueve_vuelve_a_su_sitio() {
        let obra = Obra::nueva("borra");
        for nombre in ["borrado.md", "movido.md", "tarde.md"] {
            obra.pon(nombre, b"algo\n");
        }
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("borrado.md")}), &obra.sitio());
        obra.quita("borrado.md");
        obra.cuenta(&mut diario, "a", "borrado.md", Some("algo\n"), "");
        assert_eq!(obra.era(&mut diario, "m1", "borrado.md"), Some(Some(b"algo\n".to_vec())));
        assert!(diario.punto("m1").unwrap().archivos[0].borro);
        // Al mover cuenta el cambio en el sitio nuevo, y del de antes solo dice que lo toca.
        let mueve = |diario: &mut Diario, id: &str, de: &str, a: &str, avisa: bool| {
            let sitios = json!([obra.ruta(de), obra.ruta(a)]);
            if avisa {
                diario.va_a(id, "Edit", &json!({"file_path": obra.ruta(de), "sitios": sitios}), &obra.sitio());
            }
            obra.quita(de);
            obra.pon(a, b"ALGO\n");
            let suyo = json!({"ruta": obra.ruta(a), "clase": "cambia", "antes": "algo\n", "ahora": "ALGO\n"});
            diario.va_a(id, "Edit", &json!({"file_path": obra.ruta(a), "archivos": [suyo], "sitios": sitios}), &obra.sitio());
            diario.hecho(id, false, "");
        };
        mueve(&mut diario, "b", "movido.md", "sub/movido.md", true);
        mueve(&mut diario, "c", "tarde.md", "sub/tarde.md", false);
        for (de, a) in [("movido.md", "sub/movido.md"), ("tarde.md", "sub/tarde.md")] {
            assert_eq!(obra.era(&mut diario, "m1", de), Some(Some(b"algo\n".to_vec())), "{de}");
            assert_eq!(obra.era(&mut diario, "m1", a), Some(None), "{a}");
        }
    }

    #[test]
    fn si_dice_que_es_nuevo_y_ya_estaba_no_se_borra() {
        let obra = Obra::nueva("no-era-nuevo");
        obra.pon("carta.md", b"de la persona\n");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        diario.va_a("a", "Write", &json!({"file_path": obra.ruta("carta.md")}), &obra.sitio());
        obra.pon("carta.md", b"suyo\n");
        obra.cuenta(&mut diario, "a", "carta.md", None, "suyo\n");
        // Se vio cómo estaba: es a eso a lo que vuelve.
        assert_eq!(obra.era(&mut diario, "m1", "carta.md"), Some(Some(b"de la persona\n".to_vec())));
    }

    /// Lo que mandó OpenCode 2.6.7 de verdad, con un modelo de mentira. Lup casi siempre mira tarde.
    #[test]
    fn dos_cambios_en_un_paso_y_del_primero_no_cuenta_nada() {
        let obra = Obra::nueva("dos-en-uno");
        let edita = |diario: &mut Diario, id: &str, nombre: &str, antes: &str, ahora: &str| {
            let suyo = json!({"file_path": obra.ruta(nombre), "old_string": antes, "new_string": ahora});
            diario.va_a(id, "Edit", &suyo, &obra.sitio());
        };
        let habia = b"uno\r\ndos\ntres\r\n";
        for (a_tiempo, nombre) in [(false, "tarde.md"), (true, "a tiempo.md")] {
            let mut diario = obra.hilo(if a_tiempo { 1 } else { 2 });
            diario.mensaje("m1");
            obra.pon(nombre, if a_tiempo { habia } else { b"UNO\r\ndos\nTRES\r\n" });
            edita(&mut diario, "a", nombre, "uno", "UNO");
            edita(&mut diario, "b", nombre, "tres", "TRES");
            obra.pon(nombre, b"UNO\r\ndos\nTRES\r\n");
            diario.hecho("a", false, "");
            obra.cuenta(&mut diario, "b", nombre, Some("UNO\r\ndos\ntres\r\n"), "UNO\r\ndos\nTRES\r\n");
            assert_eq!(obra.era(&mut diario, "m1", nombre), Some(Some(habia.to_vec())), "{nombre}");
            assert!(!obra.de_otro(&mut diario, "m1", nombre), "{nombre}");
        }
        // Y si no cuenta nada de ninguno.
        let mut diario = obra.hilo(3);
        diario.mensaje("m1");
        obra.pon("callados.md", b"UNO\r\ndos\nTRES\r\n");
        edita(&mut diario, "a", "callados.md", "uno", "UNO");
        edita(&mut diario, "b", "callados.md", "tres", "TRES");
        diario.hecho("a", false, "");
        diario.hecho("b", false, "");
        assert_eq!(obra.era(&mut diario, "m1", "callados.md"), Some(Some(habia.to_vec())));
        assert!(!obra.de_otro(&mut diario, "m1", "callados.md"));
    }

    #[test]
    fn al_escribir_uno_entero_se_sabe_como_estaba_por_lo_que_ya_se_sabia() {
        let obra = Obra::nueva("escribe");
        let mut diario = obra.hilo(1);
        // Lo escribe antes de que Lup mire, y solo dice si estaba.
        let escribe = |diario: &mut Diario, id: &str, nombre: &str, content: &str, dicho: &str| {
            obra.pon(nombre, content.as_bytes());
            diario.va_a(id, "Write", &json!({"file_path": obra.ruta(nombre), "content": content}), &obra.sitio());
            diario.hecho(id, false, &format!("{dicho} file successfully: {nombre}"));
        };
        for nombre in ["leido.md", "sin leer.md"] {
            obra.pon(nombre, b"\xffde antes");
        }
        diario.mensaje("m1");
        escribe(&mut diario, "a", "nuevo.md", "hola\n", "Created");
        diario.va_a("b", "Read", &json!({"file_path": obra.ruta("leido.md")}), &obra.sitio());
        diario.hecho("b", false, "");
        escribe(&mut diario, "c", "leido.md", "otro\n", "Wrote");
        escribe(&mut diario, "d", "sin leer.md", "otro\n", "Wrote");
        assert_eq!(obra.era(&mut diario, "m1", "nuevo.md"), Some(None));
        assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"\xffde antes".to_vec())));
        assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("sin leer.md")]);
        // Lo que falta puede estar en el retrato de la carpeta. Lo que ya se sabe no se cambia.
        diario.con_el_retrato("m1", |ruta| Some(format!("del retrato: {}", ruta.file_name()?.to_string_lossy()).into_bytes()));
        assert_eq!(obra.era(&mut diario, "m1", "sin leer.md"), Some(Some(b"del retrato: sin leer.md".to_vec())));
        assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"\xffde antes".to_vec())));
        // La persona lo cambia a mano entre mensaje y mensaje, y la IA lo escribe entero encima, sin volver a leerlo.
        obra.pon("leido.md", b"a mano\n");
        diario.mensaje("m2");
        escribe(&mut diario, "e", "leido.md", "suyo\n", "Wrote");
        assert_eq!(obra.era(&mut diario, "m2", "leido.md"), Some(Some(b"a mano\n".to_vec())));
        assert!(obra.de_otro(&mut diario, "m1", "leido.md") && !obra.de_otro(&mut diario, "m2", "leido.md"));
    }

    #[test]
    fn lo_que_no_encaja_de_punta_a_punta_no_vale() {
        let obra = Obra::nueva("no-encaja");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        let edita = |diario: &mut Diario, id: &str, nombre: &str, antes: &str, ahora: &str| {
            let suyo = json!({"file_path": obra.ruta(nombre), "old_string": antes, "new_string": ahora, "replace_all": true});
            diario.va_a(id, "Edit", &suyo, &obra.sitio());
            diario.hecho(id, false, "");
        };
        // Quita todos los «pan»: solo se sabe dónde estaban si se había leído.
        for (id, nombre, leido) in [("a", "leido.md", true), ("b", "no leido.md", false)] {
            obra.pon(nombre, b"pan sal pan");
            if leido {
                diario.va_a("lee", "Read", &json!({"file_path": obra.ruta(nombre)}), &obra.sitio());
            }
            obra.pon(nombre, b" sal ");
            edita(&mut diario, id, nombre, "pan", "");
        }
        assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"pan sal pan".to_vec())));
        assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("no leido.md")]);
        // Otro lo toca entre dos cambios suyos: se sabe cómo estaba, y que no todo es suyo.
        obra.pon("c.md", b"uno\n");
        obra.cambia(&mut diario, "c", "c.md", "dos\n");
        obra.pon("c.md", b"tres\ndel otro\n");
        edita(&mut diario, "d", "c.md", "dos", "tres");
        assert_eq!(obra.era(&mut diario, "m1", "c.md"), Some(Some(b"uno\n".to_vec())));
        assert!(obra.de_otro(&mut diario, "m1", "c.md"));
        // Lo nuevo lleva dentro lo viejo: que lo viejo esté no quiere decir que se mirara a tiempo.
        obra.pon("d.md", b"pan y sal\n");
        edita(&mut diario, "e", "d.md", "pan", "pan y sal");
        assert_eq!(obra.era(&mut diario, "m1", "d.md"), Some(Some(b"pan\n".to_vec())));
    }

    #[test]
    fn un_parche_se_deshace_solo_si_cuadra_linea_a_linea() {
        let hay = "uno\r\nDOS\r\ntres\r\ncuatro\r\nmás\r\ncinco";
        let parche = "@@ -1,3 +1,3 @@\n uno\n-dos\n-y medio\n+DOS\n tres\n@@ -5,2 +4,3 @@\n cuatro\n+más\n cinco\n\\ No newline at end of file\n";
        let malo = |parche: &str, hay: &str| assert_eq!(deshaz_el_parche(parche, hay), None, "{parche}");
        // La cabecera dice tres líneas y trae otras: no es de fiar.
        malo(&parche.replace("-1,3", "-1,2"), hay);
        let parche = parche.replace("-1,3", "-1,4").replace("-5,2", "-5,2");
        assert_eq!(deshaz_el_parche(&parche, hay).as_deref(), Some("uno\r\ndos\r\ny medio\r\ntres\r\ncuatro\r\ncinco"));
        // Alguien ha tocado una línea de las que nombra, o ya no hay tantas.
        malo(&parche, &hay.replace("tres", "3"));
        malo(&parche, "uno\r\nDOS\r\n");
        malo("esto no es un parche", hay);
        malo("", hay);
        // Al principio de un archivo que estaba vacío, y quitando el final de la última línea.
        assert_eq!(deshaz_el_parche("@@ -0,0 +1,2 @@\n+a\n+b\n", "a\nb\n").as_deref(), Some(""));
        assert_eq!(deshaz_el_parche("@@ -1 +0,0 @@\n-a\n", "").as_deref(), Some("a\n"));
        let sin_final = "@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+a\n";
        assert_eq!(deshaz_el_parche(sin_final, "a\n").as_deref(), Some("a"));
        // Quitar «-- nota» se escribe «--- nota».
        assert_eq!(deshaz_el_parche("@@ -1,2 +1 @@\n--- nota\n b\n", "b\n").as_deref(), Some("-- nota\nb\n"));
    }

    #[test]
    fn lo_que_cambia_codex_tambien_vuelve() {
        let obra = Obra::nueva("codex");
        let mut diario = obra.hilo(1);
        diario.mensaje("t1");
        let hace = |diario: &mut Diario, id: &str, archivos: Value| {
            // Lo que cuenta al empezar y al acabar es lo mismo. Aquí ya estaba hecho cuando Lup miró.
            for _ in 0..2 {
                diario.va_a(id, "Edit", &json!({"file_path": archivos[0]["ruta"], "archivos": archivos}), &obra.sitio());
            }
            diario.hecho(id, false, "");
        };
        obra.pon("a.md", b"uno\r\nDOS\r\n");
        obra.pon("nuevo.md", b"hola\n");
        hace(&mut diario, "1", json!([
            {"ruta": obra.ruta("a.md"), "a": "", "clase": "cambia", "parche": "@@ -1,2 +1,2 @@\n uno\n-dos\n+DOS\n"},
            {"ruta": obra.ruta("nuevo.md"), "a": "", "clase": "nuevo", "parche": "hola\n"},
            {"ruta": obra.ruta("borrado.md"), "a": "", "clase": "borra", "parche": "adiós\n"},
        ]));
        obra.pon("sub/b.md", b"DOS\n");
        hace(&mut diario, "2", json!([{"ruta": obra.ruta("b.md"), "a": obra.ruta("sub/b.md"), "clase": "cambia", "parche": "@@ -1 +1 @@\n-dos\n+DOS\n"}]));
        // Este no cuadra con lo que hay: se dice, y no se toca.
        obra.pon("c.md", b"otra cosa\n");
        hace(&mut diario, "3", json!([{"ruta": obra.ruta("c.md"), "a": "", "clase": "cambia", "parche": "@@ -1 +1 @@\n-dos\n+DOS\n"}]));
        for (nombre, era) in [
            ("a.md", Some(&b"uno\r\ndos\r\n"[..])), ("nuevo.md", None), ("borrado.md", Some("adiós\n".as_bytes())), ("b.md", Some(b"dos\n")), ("sub/b.md", None),
        ] {
            assert_eq!(obra.era(&mut diario, "t1", nombre), Some(era.map(<[u8]>::to_vec)), "{nombre}");
        }
        assert_eq!(diario.punto("t1").unwrap().hecho.archivos, [obra.ruta("c.md")]);
        // Codex dice el número de su turno más de una vez.
        diario.mensaje("t1");
        assert_eq!(diario.punto("t1").unwrap().archivos.len(), 5);
    }

    /// Quien escribe un archivo primero lo vacía y luego lo llena: Lup puede mirar justo en medio.
    #[test]
    fn mirar_a_mitad_de_escribir_no_engana() {
        let obra = Obra::nueva("a-mitad");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        let mira = |diario: &mut Diario, id: &str, nombre: &str, a_mitad: &[u8]| {
            obra.pon(nombre, a_mitad);
            diario.va_a(id, "Edit", &json!({"file_path": obra.ruta(nombre)}), &obra.sitio());
            obra.pon(nombre, b"uno\ndos\n");
        };
        for (id, nombre, a_mitad) in [("a", "vacio.md", &b""[..]), ("b", "medio.md", b"uno\n")] {
            mira(&mut diario, id, nombre, a_mitad);
            obra.cuenta(&mut diario, id, nombre, None, "uno\ndos\n");
            assert_eq!(obra.era(&mut diario, "m1", nombre), Some(None), "{nombre}");
        }
        mira(&mut diario, "c", "cambia.md", b"");
        obra.cuenta(&mut diario, "c", "cambia.md", Some("cero\n"), "uno\ndos\n");
        assert_eq!(obra.era(&mut diario, "m1", "cambia.md"), Some(Some(b"cero\n".to_vec())));
        // Sin que cuente nada no hay con qué compararlo: volver ahí lo dejaría vacío.
        mira(&mut diario, "d", "callado.md", b"");
        diario.hecho("d", false, "");
        assert_eq!(obra.era(&mut diario, "m1", "callado.md"), None);
        assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("callado.md")]);
        // Y si al mirar no estaba porque lo estaba cambiando por otro, tampoco se borra.
        diario.va_a("e", "Edit", &json!({"file_path": obra.ruta("cambiado.md")}), &obra.sitio());
        obra.pon("cambiado.md", b"dos\n");
        obra.cuenta(&mut diario, "e", "cambiado.md", Some("uno\n"), "dos\n");
        assert_eq!(obra.era(&mut diario, "m1", "cambiado.md"), Some(Some(b"uno\n".to_vec())));
    }

    #[test]
    fn un_cambio_del_que_no_cuenta_nada_se_dice() {
        let obra = Obra::nueva("no-cuenta");
        obra.pon("visto.md", b"uno");
        obra.pon("no visto.md", b"uno");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("visto.md")}), &obra.sitio());
        obra.pon("visto.md", b"dos");
        diario.hecho("a", false, "");
        obra.pon("no visto.md", b"dos");
        diario.va_a("b", "Edit", &json!({"file_path": obra.ruta("no visto.md")}), &obra.sitio());
        diario.hecho("b", false, "");
        assert_eq!(obra.era(&mut diario, "m1", "visto.md"), Some(Some(b"uno".to_vec())));
        assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("no visto.md")]);
        // Si ha fallado, o la persona ha dicho que no, y todo sigue igual, no ha tocado nada.
        obra.pon("igual.md", b"uno");
        diario.va_a("c", "Edit", &json!({"file_path": obra.ruta("igual.md")}), &obra.sitio());
        diario.hecho("c", true, "");
        assert_eq!(diario.punto("m1").unwrap().hecho.archivos.len(), 1);
    }

    #[test]
    fn si_se_corta_a_medias_lo_que_cambio_consta() {
        let obra = Obra::nueva("a-medias");
        obra.pon("a.md", b"uno");
        obra.pon("quieto.md", b"uno");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("a.md")}), &obra.sitio());
        diario.va_a("b", "Edit", &json!({"file_path": obra.ruta("quieto.md")}), &obra.sitio());
        diario.va_a("c", "Bash", &json!({"command": "npm run pan"}), &obra.sitio());
        obra.pon("a.md", b"dos");
        diario.acaba();
        let punto = diario.punto("m1").unwrap();
        assert_eq!(punto.archivos.len(), 1);
        assert_eq!(obra.era(&mut diario, "m1", "a.md"), Some(Some(b"uno".to_vec())));
        assert_eq!(punto.hecho, Hecho { ordenes: vec!["npm run pan".into()], ..Hecho::default() });
    }

    #[test]
    fn se_apunta_lo_que_no_se_puede_deshacer() {
        let obra = Obra::nueva("hecho");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        for (id, nombre, entrada) in [
            ("a", "Bash", json!({"command": "npm i"})),
            ("b", "subagent", json!({"description": "Mira los precios"})),
            ("c", "supabase_run_sql", json!({})),
            ("d", "todowrite", json!({})),
            ("e", "Read", json!({"file_path": "a.md"})),
        ] {
            diario.va_a(id, nombre, &json!({}), &obra.sitio());
            diario.va_a(id, nombre, &entrada, &obra.sitio());
            diario.hecho(id, false, "");
        }
        assert_eq!(diario.punto("m1").unwrap().hecho, Hecho {
            ordenes: vec!["npm i".into()],
            agentes: vec!["Mira los precios".into()],
            fuera: vec!["supabase_run_sql".into()],
            archivos: vec![],
        });
    }

    #[test]
    fn lo_que_devuelve_lup_no_parece_de_otro() {
        let obra = Obra::nueva("vuelta");
        obra.pon("a.md", b"0");
        let mut diario = obra.hilo(1);
        for (numero, id, queda) in [("m1", "a", "1"), ("m2", "b", "2")] {
            diario.mensaje(numero);
            obra.cambia(&mut diario, id, "a.md", queda);
        }
        // Vuelve al segundo, y sigue por otro lado.
        obra.pon("a.md", b"1");
        diario.han_vuelto(vec![(obra.ruta("a.md"), Some(b"2".to_vec()), Some(b"1".to_vec()))]);
        diario.mensaje("m3");
        obra.cambia(&mut diario, "c", "a.md", "3");
        assert!(!obra.de_otro(&mut diario, "m1", "a.md"));
        assert_eq!(obra.era(&mut diario, "m1", "a.md"), Some(Some(b"0".to_vec())));
        assert_eq!(obra.era(&mut diario, "m3", "a.md"), Some(Some(b"1".to_vec())));
        // Al deshacer el haber vuelto, eso ya no consta.
        obra.pon("a.md", b"1");
        diario.han_vuelto(vec![(obra.ruta("a.md"), Some(b"3".to_vec()), Some(b"1".to_vec()))]);
        diario.deshecha();
        diario.deshecha();
        assert_eq!(diario.punto("m3").unwrap().archivos[0].dejo.as_deref(), Some("3"));
    }

    #[test]
    fn no_se_guarda_lo_que_ya_no_hace_falta() {
        let obra = Obra::nueva("limpio");
        obra.pon("a.md", b"0");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        for n in 1..=6 {
            obra.cambia(&mut diario, &n.to_string(), "a.md", &n.to_string());
        }
        let guardados = fs::read_dir(diario.carpeta()).unwrap().count();
        assert_eq!(guardados, 3, "el índice, cómo estaba y cómo ha quedado");
    }

    #[test]
    fn si_no_se_puede_guardar_como_estaba_no_vuelve() {
        let obra = Obra::nueva("sin-sitio");
        obra.pon("a.md", b"0");
        let mut diario = obra.hilo(1);
        diario.mensaje("m1");
        // Donde iría su carpeta hay un archivo: no se deja escribir nada.
        fs::remove_dir_all(diario.carpeta()).unwrap();
        fs::write(diario.carpeta(), b"").unwrap();
        obra.cambia(&mut diario, "a", "a.md", "1");
        let punto = diario.punto("m1").unwrap();
        assert_eq!((punto.archivos.len(), punto.hecho.archivos), (0, vec![obra.ruta("a.md")]));
    }
}
