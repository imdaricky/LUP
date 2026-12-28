//! Lo que Lup apunta de cada mensaje a una IA que no guarda cómo estaban los archivos: cómo estaba cada uno antes de que
//! ella lo tocara y cómo lo dejó. De aquí sale lo que vuelve al volver atrás.
//!
//! Lo cuenta ella con cada cambio, y se comprueba con el disco (`diario/cuenta.rs`). Si un cambio no empieza donde acabó
//! el anterior, entre medias lo ha tocado otro. Lo que no cuadra no se adivina: ese archivo no vuelve, y se dice.
//!
//! OpenCode 2.6.7 manda casi siempre el archivo entero, antes y después; al escribir uno entero no manda nada, ni en el
//! primero de dos cambios seguidos. Otras mandan solo el trozo, y Codex, un parche. Entre que dice lo que va a hacer y lo
//! hace pasan de dos a cinco milésimas: con mirar el disco entonces no basta. Por eso se vuelve a mirar, con cada mensaje,
//! todo lo que el hilo ya ha leído o tocado.

mod cuenta;
mod parche;
#[cfg(test)]
mod pruebas;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::copia::Cambiado;
use super::punto::{self, Hecho, Punto, Tocado, mismo, sin_vuelta};
use crate::guardado::{Lectura, escribe_json, lee_json};
use crate::motor::herramienta::{Clase, describe};
use crate::motor::texto;
use crate::piezas::ahora;

pub use cuenta::los_que_nombra;
use cuenta::{Cadena, Cambio, Contado, Deducido, Estado, Pide, Trozo, Visto, consta, contados, deduce, llega_a, los_que_mueve, quiza};

const INDICE: &str = "indice.json";
/// Lo mismo que se guardan las copias de haber vuelto.
const UN_MES: Duration = Duration::from_secs(30 * 86_400);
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
    /// No está probado que todo lo que ha cambiado sea suyo.
    dudoso: bool,
    /// Los últimos cambios, si aún no se han podido comprobar.
    #[serde(skip)]
    cadena: Option<Cadena>,
    #[serde(skip)]
    pide: Option<Pide>,
    /// El otro sitio, si lo ha movido. Los dos vuelven juntos, o no vuelve ninguno.
    #[serde(default)]
    con: Vec<PathBuf>,
    /// Es nuevo, y se parece a estos. Si ya no están, lo que ha hecho es moverlos: copiar y borrar.
    #[serde(default)]
    parecidos: Vec<PathBuf>,
}

impl Apunte {
    fn nuevo(ruta: PathBuf, habia: Guardado, dejo: Guardado) -> Self {
        let (cadena, pide, con, parecidos) = (None, None, vec![], vec![]);
        Self { ruta, habia, dejo, cuando: ahora(), otra_mano: false, salto: false, dudoso: false, cadena, pide, con, parecidos }
    }
}

/// Un paso que ha fallado después de cambiar algo.
struct Fallido {
    ruta: PathBuf,
    habia: Estado,
    dejo: Estado,
}

/// Lo que dice el retrato de un archivo.
pub enum DelRetrato {
    /// No está ahí: o no estaba, o git no lo sigue.
    NoConsta,
    /// Estaba, y no se sabe cómo exactamente.
    SinClaro,
    Asi(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Guardado {
    NoSeSabe,
    NoEstaba,
    /// Está en la carpeta del diario, con este nombre.
    En(String),
}

/// Algo que ha dicho que va a hacer.
struct Pendiente {
    nombre: String,
    entrada: Value,
    carpeta: PathBuf,
    vistos: Vec<Visto>,
}

/// Cómo ha acabado un paso.
enum Fin<'a> {
    /// Con lo que ha contestado su herramienta.
    Bien(&'a str),
    Mal,
    /// Se paró a medias: no se sabe si llegó a hacerlo.
    Cortado,
}

/// Cómo estaban unos archivos al darle permiso para tocarlos.
pub struct Mirados(Vec<Visto>);

impl Mirados {
    pub fn de(entrada: &Value, carpeta: &Path) -> Self {
        let rutas = los_que_nombra(entrada, carpeta).into_iter();
        Self(rutas.map(|ruta| Visto::ahora(ruta, true)).collect())
    }
}

pub struct Diario {
    carpeta: PathBuf,
    turnos: Vec<Turno>,
    pendientes: HashMap<String, Pendiente>,
    fallidos: Vec<Fallido>,
    /// Cuándo se mandó el último mensaje.
    empezo: Option<SystemTime>,
    /// Los pasos a los que la persona ha dicho que no.
    negados: HashSet<String>,
    /// Cómo estaba lo último que se supo de cada archivo que ha leído o tocado. Con cada mensaje se mira otra vez.
    sabidos: Vec<(PathBuf, Estado)>,
    /// Los que se sabía cómo estaban, y ya no están.
    idos: Vec<(PathBuf, Estado)>,
}

/// Cuántos se vuelven a mirar con cada mensaje, los últimos, y cuánto pueden ocupar entre todos.
const SABIDOS: usize = 200;
const ENTRE_TODOS: usize = 64 << 20;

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
        Self { carpeta, turnos, pendientes: HashMap::new(), fallidos: vec![], empezo: None, negados: HashSet::new(), sabidos: vec![], idos: vec![] }
    }

    /// Donde están guardadas las copias que nombra `punto`.
    pub fn carpeta(&self) -> &Path {
        &self.carpeta
    }

    // -----------------------------------------------------------------------------------------
    // Lo que va pasando

    /// Se le acaba de mandar uno.
    pub fn mensaje(&mut self, numero: &str) {
        if self.turnos.last().is_some_and(|turno| turno.numero.as_deref() == Some(numero)) {
            return;
        }
        self.acaba();
        self.negados.clear();
        self.empezo = Some(SystemTime::now());
        self.mira_lo_sabido();
        self.turnos.push(Turno { numero: Some(numero.into()), ..Turno::default() });
        self.apunta();
    }

    /// Dice lo que va a hacer, o cuenta mejor lo que ya había dicho.
    pub fn va_a(&mut self, id: &str, nombre: &str, entrada: &Value, carpeta: &Path) {
        if self.negados.contains(id) {
            return;
        }
        let clase = describe(nombre, entrada).clase;
        if clase == Clase::Lectura {
            for ruta in los_que_nombra(entrada, carpeta) {
                // Que no esté también es saber cómo estaba.
                let como = Estado::de(&ruta);
                if como != Estado::NoSeSabe {
                    self.se_sabe(&ruta, como);
                }
            }
        }
        let suyo = self.pendientes.entry(id.into()).or_insert_with(|| Pendiente {
            nombre: String::new(),
            entrada: Value::Null,
            carpeta: carpeta.into(),
            vistos: vec![],
        });
        (suyo.nombre, suyo.entrada) = (nombre.into(), entrada.clone());
        if clase == Clase::Edicion {
            for ruta in los_que_nombra(entrada, carpeta) {
                if !suyo.vistos.iter().any(|visto| mismo(&visto.ruta, &ruta)) {
                    suyo.vistos.push(Visto::ahora(ruta, false));
                }
            }
        }
    }

    /// La persona le ha dejado hacerlo. Mientras se lo pensaba, el archivo ha podido cambiar: vale cómo estaba al decir que sí.
    pub fn permitido(&mut self, id: &str, mirados: Mirados) {
        let Some(suyo) = self.pendientes.get_mut(id) else { return };
        for mirado in mirados.0 {
            suyo.vistos.retain(|visto| !mismo(&visto.ruta, &mirado.ruta));
            suyo.vistos.push(mirado);
        }
    }

    /// La persona le ha dicho que no: ni lo ha hecho ni lo va a hacer.
    pub fn negado(&mut self, id: &str) {
        self.pendientes.remove(id);
        self.negados.insert(id.into());
    }

    /// Ha acabado con eso, bien o mal, y lo que ha dicho al acabar.
    pub fn hecho(&mut self, id: &str, error: bool, dicho: &str) {
        let Some(suyo) = self.pendientes.remove(id) else { return };
        self.cierra(suyo, if error { Fin::Mal } else { Fin::Bien(dicho) });
        // Ahora mismo, y no al final: alguien puede poner otro donde estaba.
        self.une_lo_copiado_y_borrado();
        self.apunta();
    }

    /// Ya no va a contar nada más. Lo que se quedó a medias puede haber cambiado algo.
    pub fn acaba(&mut self) {
        let mut quedan: Vec<_> = std::mem::take(&mut self.pendientes).into_iter().collect();
        quedan.sort_by(|uno, otro| uno.0.cmp(&otro.0));
        let habia = !quedan.is_empty();
        quedan.into_iter().for_each(|(_, suyo)| self.cierra(suyo, Fin::Cortado));
        // Lo que cambió antes de fallar no se ha vuelto a tocar: consta, y que puede no ser todo suyo.
        for Fallido { ruta, habia, dejo } in std::mem::take(&mut self.fallidos) {
            if self.en_este(&ruta).is_none() {
                self.toca(ruta, Cambio { dudoso: true, ..Cambio::seguro(habia, dejo) }, None);
            }
        }
        let ha_movido = self.une_lo_copiado_y_borrado();
        if self.comprueba_lo_que_queda() || habia || ha_movido {
            self.apunta();
        }
    }

    /// Muchas mueven un archivo escribiéndolo en otro sitio y borrando el de antes, a veces con una orden. Para volver son el
    /// mismo: quitar el nuevo sin devolver el otro sería perderlo.
    fn une_lo_copiado_y_borrado(&mut self) -> bool {
        let nuevos = self.turnos.iter().flat_map(|turno| &turno.archivos).filter(|uno| !uno.parecidos.is_empty());
        let pares: Vec<(PathBuf, PathBuf)> =
            nuevos.flat_map(|uno| uno.parecidos.iter().map(|de| (de.clone(), uno.ruta.clone()))).collect();
        let mut hay = false;
        for (de, a) in pares {
            if Estado::de(&de) != Estado::NoEsta || !Estado::de(&a).esta() {
                continue;
            }
            hay = true;
            // Queda dicho para siempre: donde estaba puede aparecer luego otro.
            for uno in self.turnos.iter_mut().flat_map(|turno| &mut turno.archivos).filter(|uno| mismo(&uno.ruta, &a)) {
                let suyos = uno.parecidos.extract_if(.., |otro| mismo(otro, &de)).count();
                uno.con.extend((suyos > 0).then(|| de.clone()));
            }
            // Si lo borró con su herramienta ya consta. Si fue con una orden, se sabe porque estaba y ya no está.
            let habia = self.sabido(&de);
            if habia.esta() {
                self.toca(de, Cambio::seguro(habia, Estado::NoEsta), Some(&a));
            }
        }
        hay
    }

    /// Los que se parecen a uno que acaba de aparecer.
    fn los_que_se_parecen(&self, ruta: &Path, dejo: &Estado) -> Vec<PathBuf> {
        let otros = self.sabidos.iter().chain(&self.idos).filter(|(otra, como)| !mismo(otra, ruta) && dejo.se_parece_a(como));
        otros.map(|(otra, _)| otra.clone()).collect()
    }

    fn se_sabe(&mut self, ruta: &Path, como: Estado) {
        self.sabidos.retain(|(otra, _)| !mismo(otra, ruta));
        self.sabidos.push((ruta.into(), como));
    }

    fn sabido(&self, ruta: &Path) -> Estado {
        self.sabidos.iter().find(|(otra, _)| mismo(otra, ruta)).map_or(Estado::NoSeSabe, |(_, como)| como.clone())
    }

    fn mira_lo_sabido(&mut self) {
        self.idos = self.sabidos.iter().filter(|(ruta, como)| como.esta() && Estado::de(ruta) == Estado::NoEsta).cloned().collect();
        let tocados = self.turnos.iter().rev().flat_map(|turno| &turno.archivos).map(|uno| uno.ruta.clone());
        let (mut sabidos, mut ocupan): (Vec<(PathBuf, Estado)>, _) = (vec![], 0);
        for ruta in self.sabidos.drain(..).rev().map(|(ruta, _)| ruta).chain(tocados) {
            if sabidos.len() >= SABIDOS || ocupan >= ENTRE_TODOS {
                break;
            }
            if !sabidos.iter().any(|(otra, _)| mismo(otra, &ruta)) {
                let como = Estado::de(&ruta);
                ocupan += como.ocupa();
                sabidos.push((ruta, como));
            }
        }
        sabidos.reverse();
        self.sabidos = sabidos;
    }

    // -----------------------------------------------------------------------------------------
    // Qué ha cambiado

    fn cierra(&mut self, suyo: Pendiente, fin: Fin) {
        let Pendiente { nombre, entrada, carpeta, vistos } = suyo;
        if describe(&nombre, &entrada).clase != Clase::Edicion {
            if let Some(turno) = self.turnos.last_mut() {
                apunta_lo_demas(&nombre, &entrada, &mut turno.hecho);
            }
            return;
        }
        // Al principio pudo nombrar otra cosa, o un título: cuentan los que nombra al final.
        let nombrados = los_que_nombra(&entrada, &carpeta);
        let vistos: Vec<Visto> = vistos.into_iter().filter(|visto| nombrados.iter().any(|ruta| mismo(ruta, &visto.ruta))).collect();
        let mueve = los_que_mueve(&entrada, &carpeta);
        let mut quedan = vistos.clone();
        for uno in contados(&entrada, &vistos, if let Fin::Bien(dicho) = fin { dicho } else { "" }) {
            let de = mueve.iter().find(|(_, a)| mismo(a, &uno.ruta)).map(|(de, _)| de);
            let visto_de = |ruta: &Path| vistos.iter().find(|visto| mismo(&visto.ruta, ruta)).cloned();
            let Some(visto) = visto_de(de.unwrap_or(&uno.ruta)) else { continue };
            // Si no ha acabado bien, solo si lo que hay es lo que iba a dejar.
            if !matches!(fin, Fin::Bien(_)) {
                let (hay, sabido) = (Estado::de(&uno.ruta), self.sabido(de.unwrap_or(&uno.ruta)));
                if !consta(&uno.como, &visto, &sabido, &hay, matches!(fin, Fin::Mal)) {
                    if matches!(fin, Fin::Cortado) && self.en_este(&uno.ruta).is_none() && quiza(&uno.como, &visto, &sabido, &hay) {
                        quedan.retain(|otro| !mismo(&otro.ruta, &uno.ruta));
                        self.toca(uno.ruta, Cambio::a_ciegas(hay), None);
                    }
                    continue;
                }
            }
            quedan.retain(|otro| !mismo(&otro.ruta, &uno.ruta) && !de.is_some_and(|de| mismo(&otro.ruta, de)));
            self.cuenta(uno, de, visto, &visto_de);
        }
        for Visto { ruta, como, seguro, .. } in quedan {
            let hay = Estado::de(&ruta);
            let ya_consta = self.en_este(&ruta).is_some() && self.como_lo_dejo(&ruta).is_some_and(|dejo| dejo.igual(&hay));
            match fin {
                // Lo ha cambiado, y no cuenta cómo.
                Fin::Bien(_) if como != hay && (seguro || !como.a_medias_de(&hay)) => self.toca(ruta, Cambio::seguro(como, hay), None),
                // O no lo ha cambiado, o cuando se miró ya lo había hecho, o estaba en ello.
                Fin::Bien(_) if hay != Estado::NoEsta || como != hay => self.toca(ruta, Cambio::a_ciegas(hay), None),
                Fin::Cortado if como != hay && !ya_consta => self.toca(ruta, Cambio::a_ciegas(hay), None),
                // Tenía permiso, y algo ha cambiado: ha podido fallar a la mitad.
                Fin::Mal if seguro && como != hay && !ya_consta => self.fallidos.push(Fallido { ruta, habia: como, dejo: hay }),
                // Lo que haya cambiado no ha sido ella.
                _ => {}
            }
        }
    }

    /// Apunta un cambio del que cuenta algo. Si lo ha traído de otro sitio, son dos.
    fn cuenta(&mut self, uno: Contado, de: Option<&PathBuf>, mut visto: Visto, visto_de: &dyn Fn(&Path) -> Option<Visto>) {
        let hay = Estado::de(&uno.ruta);
        let sabido = self.sabido(de.unwrap_or(&uno.ruta));
        // Al mover un archivo se lleva la fecha: ahí no dice nada.
        visto.ya_existia = de.is_none() && self.ya_existia(&uno.ruta);
        match (deduce(&uno.como, &visto, &hay, &sabido), de) {
            (Deducido::Cierto(cambio), None) => self.toca(uno.ruta, cambio, None),
            (Deducido::Solo(trozo), None) => self.encadena(uno.ruta, trozo, visto.como, hay),
            (deducido, Some(de)) => {
                let mut origen = match deducido {
                    Deducido::Cierto(cambio) => cambio,
                    Deducido::Solo(_) => Cambio::a_ciegas(hay.clone()),
                };
                let dejo = std::mem::replace(&mut origen.dejo, Estado::NoEsta);
                self.toca(de.clone(), origen, Some(&uno.ruta));
                // En el sitio nuevo puede que ya hubiera otro.
                let Some(alli) = visto_de(&uno.ruta) else { return };
                let cambio = llega_a(&alli, &hay, &self.sabido(&uno.ruta), dejo);
                self.toca(uno.ruta, cambio, Some(de));
            }
        }
    }

    /// Lo que hay ahí se creó antes de mandar el mensaje. Con dos segundos de margen, que no todos los discos afinan más.
    fn ya_existia(&self, ruta: &Path) -> bool {
        let creado = fs::metadata(ruta).and_then(|datos| datos.created()).ok();
        creado.zip(self.empezo).is_some_and(|(creado, empezo)| creado + Duration::from_secs(2) < empezo)
    }

    /// Dónde está lo apuntado de ese archivo en este mensaje.
    fn en_este(&self, ruta: &Path) -> Option<usize> {
        self.turnos.last()?.archivos.iter().position(|uno| mismo(&uno.ruta, ruta))
    }

    fn este(&mut self, ix: usize) -> Option<&mut Apunte> {
        self.turnos.last_mut()?.archivos.get_mut(ix)
    }

    /// Consta que ha cambiado ese archivo. `con` es el otro sitio, si lo ha movido.
    fn toca(&mut self, ruta: PathBuf, cambio: Cambio, con: Option<&PathBuf>) {
        let Cambio { mut habia, dejo, pide, mut dudoso } = cambio;
        let parecidos = if habia.esta() { vec![] } else { self.los_que_se_parecen(&ruta, &dejo) };
        if habia.esta() && dejo == Estado::NoEsta {
            self.idos.push((ruta.clone(), habia.clone()));
        }
        self.se_sabe(&ruta, dejo.clone());
        // Si empieza donde se quedó uno que falló a medias, estaba como antes de aquel.
        if let Some(ix) = self.fallidos.iter().position(|fallido| mismo(&fallido.ruta, &ruta)) {
            let fallido = self.fallidos.remove(ix);
            if self.en_este(&ruta).is_none() && fallido.dejo.igual(&habia) {
                (habia, dudoso) = (fallido.habia, true);
            }
        }
        self.ya_no_vale_lo_visto(&ruta, &dejo);
        let queda = self.guarda(&dejo);
        let Some(ix) = self.en_este(&ruta) else {
            let salto = self.no_sigue(self.turnos.len(), &ruta, &habia);
            let habia = self.guarda(&habia);
            let con = con.cloned().into_iter().collect();
            let apunte = Apunte { salto, dudoso, pide, con, parecidos, ..Apunte::nuevo(ruta, habia, queda) };
            return self.turnos.last_mut().into_iter().for_each(|turno| turno.archivos.push(apunte.clone()));
        };
        // Lo que quedaba por comprobar acaba donde empieza este.
        let sigue = match self.comprueba(ix, &habia) {
            Some(encaja) => encaja,
            None => self.como_lo_dejo(&ruta).is_some_and(|previo| previo.igual(&habia)),
        };
        if let Some(apunte) = self.este(ix) {
            (apunte.dejo, apunte.cuando) = (queda, ahora());
            apunte.otra_mano |= !sigue || dudoso;
            apunte.con.extend(con.cloned());
            apunte.parecidos.extend(parecidos);
        }
    }

    /// Lo que se vio de ese archivo para otros pasos es de antes de este cambio.
    fn ya_no_vale_lo_visto(&mut self, ruta: &Path, dejo: &Estado) {
        let vistos = self.pendientes.values_mut().flat_map(|suyo| &mut suyo.vistos);
        vistos.filter(|visto| mismo(&visto.ruta, ruta)).for_each(|visto| (visto.como, visto.seguro) = (dejo.clone(), false));
    }

    /// Consta que ha cambiado ese trozo, pero no cómo estaba el archivo.
    fn encadena(&mut self, ruta: PathBuf, trozo: Trozo, visto: Estado, hay: Estado) {
        let quizas = vec![self.sabido(&ruta), visto];
        self.se_sabe(&ruta, hay.clone());
        let queda = self.guarda(&hay);
        self.ya_no_vale_lo_visto(&ruta, &Estado::NoSeSabe);
        let ix = self.en_este(&ruta);
        let desde = ix.and_then(|_| self.como_lo_dejo(&ruta));
        if let Some(apunte) = ix.and_then(|ix| self.este(ix)) {
            (apunte.dejo, apunte.cuando) = (queda, ahora());
            apunte.cadena.get_or_insert_with(|| Cadena { desde, ..Cadena::default() }).trozos.push(trozo);
            return;
        }
        let cadena = Some(Cadena { desde: None, quizas, trozos: vec![trozo] });
        let apunte = Apunte { dudoso: true, cadena, ..Apunte::nuevo(ruta, Guardado::NoSeSabe, queda) };
        self.turnos.last_mut().into_iter().for_each(|turno| turno.archivos.push(apunte.clone()));
    }

    /// Los cambios sin comprobar de ese archivo tienen que acabar así. Nada, si no había. Si no encajan, ya queda dicho.
    fn comprueba(&mut self, ix: usize, acaban: &Estado) -> Option<bool> {
        let apunte = self.este(ix)?;
        let (cadena, ruta) = (apunte.cadena.take()?, apunte.ruta.clone());
        if let Some(desde) = &cadena.desde {
            let encaja = cadena.encaja(desde, acaban);
            self.este(ix)?.otra_mano |= !encaja;
            return Some(encaja);
        }
        let vale = cadena.quizas.iter().find(|como| cadena.encaja(como, acaban)).cloned().or_else(|| cadena.desde_donde(acaban));
        let encaja = vale.is_some();
        // Aunque no encajen, lo último que se supo es lo mejor que hay: no vuelve si la persona no lo pide.
        let habia = vale.or_else(|| cadena.quizas.first().filter(|como| matches!(como, Estado::Asi(_))).cloned());
        let pide = (!encaja).then(|| Pide::SiEncaja(cadena, acaban.clone()));
        if let Some(habia) = habia {
            self.estaba(self.turnos.len() - 1, ix, &ruta, &habia);
        }
        let apunte = self.este(ix)?;
        (apunte.dudoso, apunte.pide) = (!encaja, pide);
        Some(true)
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

    /// Lo que faltaba por saber de ese mensaje, con el retrato que se hizo de la carpeta al mandarlo.
    pub fn con_el_retrato(&mut self, numero: &str, busca: impl Fn(&Path) -> DelRetrato) {
        let Some(turno) = self.turnos.iter().position(|turno| turno.numero.as_deref() == Some(numero)) else { return };
        let mut hay = false;
        for ix in 0..self.turnos[turno].archivos.len() {
            let apunte = &mut self.turnos[turno].archivos[ix];
            let Some(pide) = apunte.pide.take() else { continue };
            let ruta = apunte.ruta.clone();
            let habia = match busca(&ruta) {
                DelRetrato::Asi(bytes) => Estado::Asi(bytes),
                // Dice que no estaba, y sí: de cómo estaba no se sabe.
                DelRetrato::SinClaro if pide == Pide::SiEstaba => {
                    (apunte.habia, apunte.dudoso, hay) = (Guardado::NoSeSabe, true, true);
                    continue;
                }
                _ => continue,
            };
            hay = true;
            if let Pide::SiEncaja(cadena, acaban) = pide {
                let encaja = cadena.encaja(&habia, &acaban);
                let apunte = &mut self.turnos[turno].archivos[ix];
                apunte.dudoso = !encaja;
                if !encaja && apunte.habia != Guardado::NoSeSabe {
                    continue;
                }
            }
            self.estaba(turno, ix, &ruta, &habia);
        }
        if hay {
            self.apunta();
        }
    }

    /// Ya se sabe cómo estaba ese archivo.
    fn estaba(&mut self, turno: usize, ix: usize, ruta: &Path, habia: &Estado) {
        let (salto, guardado) = (self.no_sigue(turno, ruta, habia), self.guarda(habia));
        let apunte = &mut self.turnos[turno].archivos[ix];
        (apunte.habia, apunte.salto) = (guardado, salto);
    }

    /// Antes de ese turno lo dejó de otra manera: entre medias lo ha tocado alguien.
    fn no_sigue(&self, turno: usize, ruta: &Path, habia: &Estado) -> bool {
        let anterior = self.turnos[..turno].iter().rev().flat_map(|turno| &turno.archivos).find(|uno| mismo(&uno.ruta, ruta));
        anterior.is_some_and(|uno| !self.abre_guardado(&uno.dejo).igual(habia))
    }

    /// Cómo quedó la última vez que consta. Nada, si nunca lo ha tocado.
    fn como_lo_dejo(&self, ruta: &Path) -> Option<Estado> {
        let apuntes = self.turnos.iter().rev().flat_map(|turno| &turno.archivos);
        Some(self.abre_guardado(&apuntes.into_iter().find(|uno| mismo(&uno.ruta, ruta))?.dejo))
    }

    // -----------------------------------------------------------------------------------------
    // En el disco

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

    // -----------------------------------------------------------------------------------------
    // Volver

    /// Lup ha devuelto estos archivos: cómo estaban y cómo han quedado.
    pub fn han_vuelto(&mut self, archivos: Vec<Cambiado>) {
        let estado = |bytes: Option<Vec<u8>>| bytes.map_or(Estado::NoEsta, Estado::Asi);
        let apuntes = archivos.into_iter().map(|(ruta, habia, dejo)| {
            let suyos = self.turnos.iter().flat_map(|turno| &turno.archivos).filter(|uno| mismo(&uno.ruta, &ruta));
            let con = suyos.flat_map(|uno| uno.con.clone()).collect();
            Apunte { con, ..Apunte::nuevo(ruta, self.guarda(&estado(habia)), self.guarda(&estado(dejo))) }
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
        (self.turnos, self.pendientes, self.sabidos, self.fallidos) = (vec![], HashMap::new(), vec![], vec![]);
        self.idos.clear();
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
                let (exacto, borro) = match self.abre_guardado(&uno.dejo) {
                    Estado::Asi(bytes) => (Some(bytes), false),
                    Estado::NoEsta => (None, true),
                    Estado::NoSeSabe => (None, false),
                };
                let dejo = exacto.as_ref().map(|bytes| sin_vuelta(&String::from_utf8_lossy(bytes)));
                // Sin saber cómo lo dejó no se puede saber si es de otro lo que hay.
                let otra_mano = uno.otra_mano || uno.dudoso || (dejo.is_none() && !borro);
                if let Some(ya) = punto.archivos.iter_mut().find(|ya| mismo(&ya.ruta, &uno.ruta)) {
                    ya.otra_mano |= otra_mano || uno.salto;
                    (ya.dejo, ya.exacto, ya.borro, ya.cuando) = (dejo, exacto, borro, Some(uno.cuando));
                    ya.con.extend(uno.con.iter().cloned());
                    ya.parecidos.extend(uno.parecidos.iter().cloned());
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
                let (ruta, cuando) = (uno.ruta.clone(), Some(uno.cuando));
                punto.archivos.push(Tocado { ruta, copia, dejo, exacto, borro, cuando, otra_mano, con: uno.con.clone(), parecidos: uno.parecidos.clone() });
            }
        }
        punto.hecho.archivos = sin_saber;
        Some(punto)
    }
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
