// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Buscar dentro de lo que se dijo, en todas las conversaciones: las de Lup y las que Claude ya tenía de antes.
//!
//! Va de lo más nuevo a lo más viejo, mezclándolas: siempre sigue por la que puede tener lo más reciente. Lo que
//! se dijo cabe de sobra en la memoria, así que la segunda búsqueda no toca el disco. Y de una vez para otra se
//! guarda en qué líneas está, no lo que dicen: las conversaciones no se quedan guardadas dos veces.

mod libro;
mod trozo;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::guardado::{self, HiloGuardado};
use crate::hilo::Estado;
use crate::historial::{self, Vieja};
use crate::ias::Ia;
use crate::idioma::t;
use libro::{Frase, Libro, Mapa};
pub use trozo::{Trozo, limpio, palabras};

/// Lo que se lee de una vez. Entre un trozo y otro se puede cortar.
const TROZO: u64 = 4 * 1024 * 1024;
/// Lo que se puede volver a leer sin que se note: por menos no se guarda el mapa. Y cada cuánto se guarda en una
/// búsqueda larga, por si se corta.
const POCO: u64 = 16 * 1024 * 1024;
const MUCHO: u64 = 256 * 1024 * 1024;

/// De quién es una conversación: de un hilo de la lista, o de Claude y de nadie más.
#[derive(Debug, Clone, PartialEq)]
pub enum De {
    Hilo(u64),
    Suelta { proyecto: PathBuf, vieja: Vieja },
}

/// Una conversación en la que buscar.
#[derive(Debug, Clone)]
pub struct Fuente {
    pub de: De,
    pub ia: Ia,
    pub estado: Estado,
    /// El de una suelta va vacío: se mira si sale algo en ella.
    pub titulo: String,
    /// Segundos desde 1970 de lo último que pasó.
    pub cuando: u64,
    pub ruta: PathBuf,
}

/// Dónde está un mensaje dentro de su conversación.
#[derive(Debug, Clone, PartialEq)]
pub struct Sitio {
    pub es_tuyo: bool,
    /// Lo que dice, ya limpio.
    pub texto: Arc<str>,
    /// En qué byte de su archivo empieza, si es de Claude.
    pub byte: Option<u64>,
    /// Cuántos iguales hay más abajo: «vale» se dice muchas veces.
    pub iguales: usize,
    /// Por qué parte del mensaje sale lo buscado, de 0 a 1.
    pub parte: f32,
}

#[derive(Debug, Clone)]
pub struct Hallazgo {
    pub fuente: Fuente,
    pub cuando: u64,
    pub trozo: Trozo,
    pub sitio: Sitio,
}

/// Las conversaciones en las que se puede buscar. Mira el disco: no es para la ventana.
pub fn fuentes(hilos: Vec<(HiloGuardado, Estado)>, proyectos: &[PathBuf]) -> Vec<Fuente> {
    let datos = guardado::sitio();
    let mut fuentes: Vec<Fuente> = hilos
        .into_iter()
        .filter(|(hilo, _)| hilo.ia.conversa())
        .filter_map(|(hilo, estado)| {
            let ruta = match hilo.ia {
                Ia::Claude => historial::archivo_de(&hilo.proyecto, hilo.sesion.as_deref()?)?,
                _ => guardado::ruta_charla(&datos, hilo.id),
            };
            Some(Fuente { de: De::Hilo(hilo.id), ia: hilo.ia, estado, titulo: hilo.titulo, cuando: hilo.cuando, ruta })
        })
        .collect();
    let ya: HashSet<String> = fuentes.iter().map(|fuente| cual_es(&fuente.ruta)).collect();
    let archivos = proyectos.iter().flat_map(|proyecto| {
        historial::archivos(proyecto).into_iter().map(move |(cuando, ruta)| (proyecto.as_path(), cuando, ruta))
    });
    fuentes.extend(sueltas(archivos.collect(), ya));
    fuentes
}

/// Las que no son de ningún hilo. Si una está en dos carpetas, la más nueva: la otra se quedó al cambiar de sitio.
fn sueltas(mut archivos: Vec<(&Path, SystemTime, PathBuf)>, mut ya: HashSet<String>) -> Vec<Fuente> {
    archivos.sort_by_key(|(_, cuando, _)| Reverse(*cuando));
    let nuevos = archivos.into_iter().filter(|(.., ruta)| ya.insert(cual_es(ruta)));
    nuevos
        .filter_map(|(proyecto, cuando, ruta)| {
            let id = ruta.file_stem()?.to_string_lossy().into_owned();
            let vieja = Vieja { id, titulo: String::new(), cuando };
            Some(Fuente {
                de: De::Suelta { proyecto: proyecto.to_path_buf(), vieja },
                ia: Ia::Claude,
                estado: Estado::Duerme,
                titulo: String::new(),
                cuando: cuando.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
                ruta,
            })
        })
        .collect()
}

/// Su nombre, y no dónde está: al cambiar de carpeta, un hilo se lleva su conversación y deja allí la que tenía.
fn cual_es(ruta: &Path) -> String {
    ruta.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Lo que ya se ha leído de cada archivo.
#[derive(Default)]
pub struct Leido {
    /// Dónde se guardan los mapas de una vez para otra, si se guardan.
    mapas: Option<PathBuf>,
    libros: Mutex<Libros>,
}

#[derive(Default)]
struct Libros {
    por_ruta: HashMap<PathBuf, Libro>,
    con_mapas: bool,
    /// Los bytes que se han mirado desde que se guardaron los mapas.
    sin_guardar: u64,
}

impl Leido {
    pub fn en(sitio: &Path) -> Self {
        Self { mapas: Some(sitio.join("lo-dicho.json")), libros: Mutex::default() }
    }

    fn trae_los_mapas(&self, libros: &mut Libros) {
        if std::mem::replace(&mut libros.con_mapas, true) {
            return;
        }
        // Si no están o no se entienden, solo se tarda más.
        let guardados = self.mapas.as_ref().and_then(|ruta| std::fs::read(ruta).ok());
        let mapas: HashMap<PathBuf, Mapa> =
            guardados.and_then(|bruto| serde_json::from_slice(&bruto).ok()).unwrap_or_default();
        libros.por_ruta = mapas.into_iter().map(|(ruta, mapa)| (ruta, Libro::con_mapa(mapa))).collect();
    }

    fn guarda_los_mapas(&self, libros: &mut Libros) {
        let Some(ruta) = &self.mapas else { return };
        let de_claude = |ruta: &&PathBuf| ruta.extension().is_some_and(|fin| fin == "jsonl") && ruta.exists();
        let mapas: HashMap<&PathBuf, Mapa> = libros
            .por_ruta
            .iter()
            .filter(|(ruta, _)| de_claude(ruta))
            .filter_map(|(ruta, libro)| Some((ruta, libro.mapa()?)))
            .collect();
        guardado::escribe_json(ruta, &mapas).ok();
        libros.sin_guardar = 0;
    }
}

/// Una búsqueda en marcha.
pub struct Rastreo {
    leido: Arc<Leido>,
    fuentes: Arc<Vec<Fuente>>,
    palabras: Vec<String>,
    /// De cada fuente, cuántas frases se han visto ya, y de cuándo es la siguiente.
    vistas: Vec<usize>,
    siguientes: Vec<Option<(u64, bool)>>,
    /// Cuántos hallazgos caben aún.
    caben: usize,
    trozo: u64,
    /// Los bytes de todas, y los que faltan por leer.
    total: u64,
    falta: u64,
    sin_leer: usize,
}

/// Cómo va una búsqueda.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Va {
    /// Ha mirado todo lo que hay desde esa hora, y lleva leída esa parte del total, de 0 a 1.
    Por { cuando: u64, parte: f32 },
    /// Ha acabado. `hay_mas`: sale en más sitios de los que se enseñan. `sin_leer`: las que no se han dejado leer.
    Fin { hay_mas: bool, sin_leer: usize },
}

impl Rastreo {
    pub fn nuevo(leido: Arc<Leido>, fuentes: Arc<Vec<Fuente>>, palabras: Vec<String>, caben: usize) -> Self {
        Self::con_trozo(leido, fuentes, palabras, caben, TROZO)
    }

    fn con_trozo(
        leido: Arc<Leido>,
        fuentes: Arc<Vec<Fuente>>,
        palabras: Vec<String>,
        caben: usize,
        trozo: u64,
    ) -> Self {
        let mut este = Self {
            vistas: vec![0; fuentes.len()],
            siguientes: vec![],
            leido: leido.clone(),
            fuentes,
            palabras,
            caben,
            trozo,
            total: 0,
            falta: 0,
            sin_leer: 0,
        };
        let mut libros = leido.libros.lock().unwrap();
        leido.trae_los_mapas(&mut libros);
        let libros = &mut libros.por_ruta;
        for fuente in este.fuentes.iter() {
            let (mut largo, mut siguiente) = (0, None);
            // La que no está es que aún no ha hablado, o que ya no existe.
            if let Ok(datos) = std::fs::metadata(&fuente.ruta) {
                let cambio = datos.modified().unwrap_or(UNIX_EPOCH);
                let libro = match (libros.remove(&fuente.ruta), fuente.ia) {
                    (None, _) => Libro::nuevo(datos.len(), cambio),
                    (Some(libro), Ia::Claude) => libro.al_dia(datos.len(), cambio),
                    (Some(libro), _) => libro.entero_al_dia(datos.len(), cambio),
                };
                (largo, siguiente) = (datos.len(), libro.siguiente(0));
                este.falta += libro.falta();
                libros.insert(fuente.ruta.clone(), libro);
            }
            este.total += largo;
            este.siguientes.push(siguiente);
        }
        este
    }

    /// Sigue hasta que haya que esperar al disco una vez. Devuelve lo que ha salido y cómo va.
    pub fn sigue(&mut self) -> (Vec<Hallazgo>, Va) {
        let leido = self.leido.clone();
        let mut libros = leido.libros.lock().unwrap();
        let (hallados, va) = self.sigue_con(&mut libros);
        let aguanta = if matches!(va, Va::Fin { .. }) { POCO } else { MUCHO };
        if libros.sin_guardar >= aguanta {
            leido.guarda_los_mapas(&mut libros);
        }
        (hallados, va)
    }

    fn sigue_con(&mut self, libros: &mut Libros) -> (Vec<Hallazgo>, Va) {
        let mut hallados = vec![];
        loop {
            let toca = self.siguientes.iter().enumerate().filter_map(|(ix, siguiente)| Some(((*siguiente)?, ix)));
            let Some(((_, leida), ix)) = toca.max() else {
                return (hallados, Va::Fin { hay_mas: false, sin_leer: self.sin_leer });
            };
            let fuente = &self.fuentes[ix];
            let Some(libro) = libros.por_ruta.get_mut(&fuente.ruta) else {
                self.siguientes[ix] = None;
                continue;
            };
            if leida {
                let cual = self.vistas[ix];
                self.vistas[ix] += 1;
                // Otra búsqueda ha visto que el archivo ha cambiado, y el libro ya no es el que se estaba leyendo.
                let Some(frase) = libro.frases.get(cual) else {
                    self.siguientes[ix] = None;
                    continue;
                };
                if self.palabras.iter().all(|palabra| frase.llano.contains(palabra.as_str())) {
                    if self.caben == 0 {
                        return (hallados, Va::Fin { hay_mas: true, sin_leer: self.sin_leer });
                    }
                    self.caben -= 1;
                    hallados.push(hallazgo(fuente, libro, cual, &self.palabras));
                }
                self.siguientes[ix] = libro.siguiente(self.vistas[ix]);
                continue;
            }
            let faltaba = libro.falta();
            match lee(fuente, libro, self.trozo) {
                Ok(a_ciegas) => {
                    libros.sin_guardar += a_ciegas;
                    self.falta = self.falta.saturating_sub(faltaba - libro.falta());
                    self.siguientes[ix] = libro.siguiente(self.vistas[ix]);
                }
                Err(_) => {
                    self.falta = self.falta.saturating_sub(faltaba);
                    self.sin_leer += 1;
                    self.siguientes[ix] = None;
                    libros.por_ruta.remove(&fuente.ruta);
                }
            }
            let cuando = self.siguientes.iter().flatten().map(|(cuando, _)| *cuando).max();
            if let Some(cuando) = cuando {
                let parte = 1. - self.falta as f32 / self.total.max(1) as f32;
                return (hallados, Va::Por { cuando, parte });
            }
        }
    }
}

fn lee(fuente: &Fuente, libro: &mut Libro, trozo: u64) -> io::Result<u64> {
    if fuente.ia == Ia::Claude {
        return libro.lee(&fuente.ruta, trozo);
    }
    libro.llena(guardado::mira_charla(&fuente.ruta)?, fuente.cuando);
    Ok(0)
}

fn hallazgo(fuente: &Fuente, libro: &mut Libro, cual: usize, palabras: &[String]) -> Hallazgo {
    let mut fuente = fuente.clone();
    if let De::Suelta { vieja, .. } = &mut fuente.de {
        let mira = || historial::titulo_de(&fuente.ruta).unwrap_or_else(|| t!("Una conversación sin nombre").into());
        fuente.titulo = libro.titulo.get_or_insert_with(mira).clone();
        vieja.titulo = fuente.titulo.clone();
    }
    let frase = &libro.frases[cual];
    let trozo = Trozo::de(&frase.texto, &frase.llano, palabras);
    let igual = |otra: &&Frase| otra.es_tuya == frase.es_tuya && otra.texto == frase.texto;
    Hallazgo {
        fuente,
        cuando: frase.cuando,
        sitio: Sitio {
            es_tuyo: frase.es_tuya,
            texto: frase.texto.clone(),
            byte: frase.byte,
            iguales: libro.frases[..cual].iter().filter(igual).count(),
            parte: trozo.parte,
        },
        trozo,
    }
}

#[cfg(test)]
mod pruebas {
    use std::fs;
    use std::time::Duration;

    use serde_json::json;

    use super::*;

    /// Una carpeta de usar y tirar.
    struct Carpeta(PathBuf);

    impl Carpeta {
        fn nueva(nombre: &str) -> Self {
            let carpeta = std::env::temp_dir().join(format!("lup-dicho-{nombre}-{}", std::process::id()));
            fs::create_dir_all(&carpeta).unwrap();
            Self(carpeta)
        }

        /// Una conversación de Claude: quién habla, qué dice y a qué hora.
        fn claude(&self, id: u64, dice: &[(&str, &str, &str)]) -> Fuente {
            let ruta = self.0.join(format!("{id}.jsonl"));
            let lineas = dice.iter().map(|(quien, texto, hora)| {
                let mensaje = json!({"content": [{"type": "text", "text": texto}]});
                let hora = format!("2026-01-10T{hora}:00.000Z");
                format!("{}\n", json!({"type": quien, "message": mensaje, "timestamp": hora}))
            });
            fs::write(&ruta, lineas.collect::<String>()).unwrap();
            fuente(id, Ia::Claude, ruta)
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn fuente(id: u64, ia: Ia, ruta: PathBuf) -> Fuente {
        Fuente { de: De::Hilo(id), ia, estado: Estado::Duerme, titulo: format!("Hilo {id}"), cuando: 0, ruta }
    }

    fn rastreo(leido: &Arc<Leido>, fuentes: &[Fuente], pide: &str, caben: usize) -> Rastreo {
        Rastreo::con_trozo(leido.clone(), Arc::new(fuentes.to_vec()), palabras(pide), caben, 64)
    }

    fn todo(mut rastreo: Rastreo) -> (Vec<String>, Va) {
        let (mut sale, mut antes) = (vec![], 0.);
        loop {
            let (hallados, va) = rastreo.sigue();
            sale.extend(hallados.into_iter().map(|h| format!("{} {}", h.fuente.titulo, h.trozo.texto)));
            match va {
                Va::Por { parte, .. } => {
                    assert!(parte >= antes && parte <= 1., "{antes} {parte}");
                    antes = parte;
                }
                fin => return (sale, fin),
            }
        }
    }

    const FIN: Va = Va::Fin { hay_mas: false, sin_leer: 0 };

    #[test]
    fn salen_de_la_mas_nueva_a_la_mas_vieja_aunque_esten_en_hilos_distintos() {
        let carpeta = Carpeta::nueva("orden");
        let fuentes = [
            carpeta.claude(
                1,
                &[("user", "pan uno", "09:00"), ("assistant", "nada", "09:30"), ("user", "pan cinco", "13:00")],
            ),
            carpeta.claude(2, &[("user", "pan dos", "10:00"), ("assistant", "Pán cuatro", "12:00")]),
            carpeta.claude(3, &[("user", "pan tres", "11:00")]),
        ];
        let leido = Arc::new(Leido::en(&carpeta.0));
        let sale = ["Hilo 1 pan cinco", "Hilo 2 Pán cuatro", "Hilo 3 pan tres", "Hilo 2 pan dos", "Hilo 1 pan uno"];
        let sale = (sale.map(String::from).to_vec(), FIN);
        assert_eq!(todo(rastreo(&leido, &fuentes, "PAN", 9)), sale);
        // Con lo leído, y con los mapas de otro día, salen igual.
        assert_eq!(todo(rastreo(&leido, &fuentes, "pan", 9)), sale);
        leido.guarda_los_mapas(&mut leido.libros.lock().unwrap());
        assert_eq!(todo(rastreo(&Arc::new(Leido::en(&carpeta.0)), &fuentes, "pan", 9)), sale);
        // Con varias palabras tienen que estar todas en el mismo mensaje.
        assert_eq!(todo(rastreo(&leido, &fuentes, "cuatro pan", 9)).0, ["Hilo 2 Pán cuatro"]);
        assert_eq!(todo(rastreo(&leido, &fuentes, "cuatro nada", 9)), (vec![], FIN));
    }

    #[test]
    fn la_segunda_vez_no_se_toca_el_disco() {
        let carpeta = Carpeta::nueva("memoria");
        let fuentes = [carpeta.claude(1, &[("user", "pan uno", "09:00"), ("user", "sal", "09:01")])];
        let leido = Arc::default();
        // Se corta a la mitad, como al cambiar lo escrito: lo leído no se pierde.
        let mut primero = rastreo(&leido, &fuentes, "nada", 9);
        assert!(matches!(primero.sigue().1, Va::Por { .. }));
        assert_eq!(todo(rastreo(&leido, &fuentes, "uno", 9)).0, ["Hilo 1 pan uno"]);
        // Todo sale en la primera pasada: no hay que esperar a nada.
        let (hallados, va) = rastreo(&leido, &fuentes, "sal", 9).sigue();
        assert_eq!((hallados.len(), va), (1, FIN));
    }

    #[test]
    fn al_volver_a_abrir_se_sabe_donde_mirar_y_no_se_guarda_lo_que_se_dijo() {
        let carpeta = Carpeta::nueva("mapas");
        let fuentes = [carpeta.claude(1, &[("user", "un secreto", "09:00"), ("assistant", "guardado", "09:01")])];
        let leido = Arc::new(Leido::en(&carpeta.0));
        todo(rastreo(&leido, &fuentes, "nada", 9));
        assert!(!carpeta.0.join("lo-dicho.json").exists(), "por tan poco no se escribe");
        leido.guarda_los_mapas(&mut leido.libros.lock().unwrap());
        let guardado = fs::read_to_string(carpeta.0.join("lo-dicho.json")).unwrap();
        assert!(guardado.contains("1.jsonl") && !guardado.contains("secreto"), "{guardado}");
        let otra_vez = Arc::new(Leido::en(&carpeta.0));
        assert_eq!(todo(rastreo(&otra_vez, &fuentes, "secreto", 9)), (vec!["Hilo 1 un secreto".to_string()], FIN));
        assert_eq!(otra_vez.libros.lock().unwrap().sin_guardar, 0, "no se ha mirado nada a ciegas");
        // Un mapa estropeado no es un fallo: se empieza de nuevo.
        fs::write(carpeta.0.join("lo-dicho.json"), "{a medias").unwrap();
        assert_eq!(todo(rastreo(&Arc::new(Leido::en(&carpeta.0)), &fuentes, "secreto", 9)).0.len(), 1);
    }

    #[test]
    fn si_no_caben_todos_se_dice() {
        let carpeta = Carpeta::nueva("muchos");
        let tres = [("user", "pan 1", "09:00"), ("user", "pan 2", "09:01"), ("user", "pan 3", "09:02")];
        let fuentes = [carpeta.claude(1, &tres)];
        let (sale, va) = todo(rastreo(&Arc::default(), &fuentes, "pan", 2));
        assert_eq!((sale.len(), va), (2, Va::Fin { hay_mas: true, sin_leer: 0 }));
        assert_eq!(todo(rastreo(&Arc::default(), &fuentes, "pan", 3)).1, FIN);
    }

    #[test]
    fn de_uno_repetido_se_sabe_cual_es() {
        let carpeta = Carpeta::nueva("repetido");
        let dice = [("user", "vale", "09:00"), ("assistant", "vale", "09:01"), ("user", "**vale**", "09:02")];
        let (hallados, _) = {
            let leido = Arc::default();
            let fuentes = [carpeta.claude(1, &dice)];
            todo(rastreo(&leido, &fuentes, "nada", 9));
            rastreo(&leido, &fuentes, "vale", 9).sigue()
        };
        let iguales: Vec<_> = hallados.iter().map(|h| (h.sitio.es_tuyo, h.sitio.iguales)).collect();
        assert_eq!(iguales, [(true, 0), (false, 0), (true, 1)]);
        assert_eq!(hallados[2].sitio.byte, Some(0));
    }

    #[test]
    fn la_que_no_se_deja_leer_se_cuenta_y_la_que_no_esta_no() {
        let carpeta = Carpeta::nueva("rotas");
        let rota = carpeta.0.join("7.json");
        fs::write(&rota, "{a medias").unwrap();
        let fuentes = [
            fuente(7, Ia::Codex, rota.clone()),
            fuente(8, Ia::Codex, carpeta.0.join("8.json")),
            carpeta.claude(1, &[("user", "pan", "09:00")]),
        ];
        let (sale, va) = todo(rastreo(&Arc::default(), &fuentes, "pan", 9));
        assert_eq!((sale, va), (vec!["Hilo 1 pan".to_string()], Va::Fin { hay_mas: false, sin_leer: 1 }));
        // Buscar no la aparta ni la cambia: de eso se encarga quien la abre.
        assert_eq!(fs::read_to_string(rota).unwrap(), "{a medias");
    }

    #[test]
    fn si_el_archivo_crece_y_se_busca_otra_cosa_la_busqueda_de_antes_no_rompe_nada() {
        let carpeta = Carpeta::nueva("crece");
        let fuentes = [carpeta.claude(1, &[("user", "pan uno", "09:00"), ("assistant", "sal", "09:01")])];
        let leido: Arc<Leido> = Arc::default();
        let mut de_antes = Rastreo::con_trozo(leido.clone(), Arc::new(fuentes.to_vec()), palabras("pan"), 9, 100_000);
        assert!(matches!(de_antes.sigue().1, Va::Por { .. }));
        let mas = fs::read_to_string(&fuentes[0].ruta).unwrap().repeat(2);
        fs::write(&fuentes[0].ruta, mas).unwrap();
        let nueva = rastreo(&leido, &fuentes, "pa", 9);
        let (hallados, va) = de_antes.sigue();
        assert_eq!((hallados.len(), va), (0, Va::Fin { hay_mas: false, sin_leer: 0 }));
        assert_eq!(todo(nueva).0.len(), 2);
    }

    #[test]
    fn la_de_un_hilo_no_sale_otra_vez_suelta() {
        let ya = HashSet::from([cual_es(Path::new("c:\\CASA\\Uno.jsonl"))]);
        let archivo = |proyecto, ruta: &str, cuando| {
            (Path::new(proyecto), UNIX_EPOCH + Duration::from_secs(cuando), PathBuf::from(ruta))
        };
        let archivos = vec![
            archivo("C:\\pan", "C:\\casa\\uno.jsonl", 1),
            archivo("C:\\pan", "C:\\casa\\dos.jsonl", 2),
            // La misma carpeta, escrita de otra manera.
            archivo("c:\\pan", "C:\\casa\\DOS.jsonl", 2),
            // La que dejó en la carpeta de antes un hilo que ahora trabaja en otra.
            archivo("C:\\pan", "C:\\casa\\otra carpeta\\uno.jsonl", 9),
        ];
        assert_eq!(cuales(&sueltas(archivos, ya)), [("C:\\pan".into(), "C:\\casa\\dos.jsonl".into())]);
    }

    /// Al cambiar de carpeta se queda allí una copia vieja, sin lo que se habló después.
    #[test]
    fn de_una_que_esta_en_dos_carpetas_sale_la_mas_nueva() {
        let archivo = |proyecto: &'static str, cuando| {
            let ruta = PathBuf::from(format!("{proyecto}\\charla.jsonl"));
            (Path::new(proyecto), UNIX_EPOCH + Duration::from_secs(cuando), ruta)
        };
        let nueva = [("C:\\copia".to_string(), "C:\\copia\\charla.jsonl".to_string())];
        let (vieja, otra) = (archivo("C:\\pan", 1), archivo("C:\\copia", 2));
        for archivos in [vec![vieja.clone(), otra.clone()], vec![otra, vieja]] {
            assert_eq!(cuales(&sueltas(archivos, HashSet::new())), nueva);
        }
    }

    fn cuales(sueltas: &[Fuente]) -> Vec<(String, String)> {
        let una = |fuente: &Fuente| match &fuente.de {
            De::Suelta { proyecto, .. } => (proyecto.display().to_string(), fuente.ruta.display().to_string()),
            De::Hilo(_) => panic!("no es de un hilo"),
        };
        sueltas.iter().map(una).collect()
    }
}
