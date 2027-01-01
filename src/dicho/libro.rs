// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El archivo de una conversación, leído de atrás adelante y por trozos. Solo se queda con lo que se dijo, que es
//! poquísimo: en uno de más de un giga no llega a dos megas.

use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::trozo::limpio;
use crate::charla::Pieza;
use crate::flotante::llano;
use crate::historial::{Dicho, dichos, segundos};

/// Algo que se dijo.
#[derive(Debug, Clone, PartialEq)]
pub struct Frase {
    pub es_tuya: bool,
    /// Segundos desde 1970.
    pub cuando: u64,
    /// En qué byte del archivo empieza su línea, si es de Claude.
    pub byte: Option<u64>,
    pub texto: Arc<str>,
    /// Lo mismo sin tildes ni mayúsculas, letra a letra.
    pub llano: Box<str>,
}

impl Frase {
    fn nueva(es_tuya: bool, texto: &str, cuando: u64, byte: Option<u64>) -> Self {
        let texto = limpio(texto);
        Self { es_tuya, cuando, byte, llano: llano(&texto).into(), texto: texto.into() }
    }
}

/// En qué líneas de un archivo se dijo algo. Es lo que se guarda de una vez para otra: dónde está, no lo que dice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mapa {
    acaba: u64,
    queda: u64,
    tope: u64,
    /// En qué byte empieza cada una, cuántos ocupa y de cuándo es, de la más nueva a la más vieja.
    lineas: Vec<(u64, u64, u64)>,
}

pub struct Libro {
    /// Lo que medía el archivo y cuándo había cambiado la última vez que se miró.
    largo: u64,
    cambio: SystemTime,
    /// En qué byte acaba su última línea entera. Se sabe al leer el primer trozo.
    acaba: Option<u64>,
    /// Queda por leer desde el principio hasta aquí.
    queda: u64,
    /// Las líneas en las que se dijo algo, de la más nueva a la más vieja, y cuántas de ellas están ya en `frases`.
    lineas: Vec<(u64, u64, u64)>,
    leidas: usize,
    /// De la más nueva a la más vieja.
    pub frases: Vec<Frase>,
    /// Lo que queda por leer no es más nuevo que esto.
    tope: u64,
    /// Lo que ya se había leído antes de que el archivo creciera.
    antes: Option<Box<Libro>>,
    /// Cómo se llama la conversación, si se ha tenido que mirar.
    pub titulo: Option<String>,
}

impl Libro {
    pub fn nuevo(largo: u64, cambio: SystemTime) -> Self {
        let tope = cambio.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (lineas, frases) = (vec![], vec![]);
        Self { largo, cambio, acaba: None, queda: largo, lineas, leidas: 0, frases, tope, antes: None, titulo: None }
    }

    /// Uno del que ya se sabe por dónde mirar.
    pub fn con_mapa(mapa: Mapa) -> Self {
        let Mapa { acaba, queda, tope, lineas } = mapa;
        Self { acaba: Some(acaba), queda, tope, lineas, ..Self::nuevo(acaba, UNIX_EPOCH) }
    }

    pub fn mapa(&self) -> Option<Mapa> {
        if let Some(antes) = &self.antes {
            return antes.mapa();
        }
        // Lo que tiene por leer aún no es más nuevo que lo último que se sabe.
        Some(Mapa { acaba: self.acaba?, queda: self.queda, tope: self.tope, lineas: self.lineas.clone() })
    }

    /// El mismo, si el archivo sigue igual. Si le han añadido algo, uno que lee lo nuevo y luego sigue por donde
    /// iba este.
    pub fn al_dia(self, largo: u64, cambio: SystemTime) -> Self {
        if largo == self.largo {
            return self;
        }
        let nuevo = Self::nuevo(largo, cambio);
        match self.acaba {
            Some(acaba) if largo > acaba => Self { antes: Some(Box::new(self)), ..nuevo },
            _ => nuevo,
        }
    }

    /// Las charlas que guarda Lup se escriben enteras cada vez: si ha cambiado, se empieza de nuevo.
    pub fn entero_al_dia(self, largo: u64, cambio: SystemTime) -> Self {
        if (largo, cambio) == (self.largo, self.cambio) { self } else { Self::nuevo(largo, cambio) }
    }

    fn suelo(&self) -> u64 {
        self.antes.as_ref().and_then(|antes| antes.acaba).unwrap_or(0)
    }

    /// Los bytes que faltan por leer.
    pub fn falta(&self) -> u64 {
        let sabidas: u64 = self.lineas[self.leidas..].iter().map(|(_, largo, _)| largo).sum();
        sabidas + self.queda - self.suelo() + self.antes.as_ref().map_or(0, |antes| antes.falta())
    }

    /// De cuándo es lo siguiente, después de las que ya se han visto, y si ya está leído.
    pub fn siguiente(&self, vistas: usize) -> Option<(u64, bool)> {
        if let Some(frase) = self.frases.get(vistas) {
            return Some((frase.cuando, true));
        }
        let sin_leer = self.lineas.get(self.leidas).map_or(self.tope, |(_, _, cuando)| *cuando);
        (self.falta() > 0).then_some((sin_leer, false))
    }

    /// Lee el trozo que toca, de atrás adelante. Devuelve los bytes que ha tenido que mirar sin saber qué había.
    pub fn lee(&mut self, ruta: &Path, trozo: u64) -> io::Result<u64> {
        if self.leidas < self.lineas.len() {
            return self.lee_las_sabidas(ruta, trozo).map(|()| 0);
        }
        let quedaba = self.queda;
        self.lee_a_ciegas(ruta, trozo)?;
        Ok(quedaba.saturating_sub(self.queda))
    }

    fn lee_las_sabidas(&mut self, ruta: &Path, trozo: u64) -> io::Result<()> {
        let mut archivo = File::open(ruta)?;
        let mut leido = 0;
        while let Some(&(byte, largo, cuando)) = self.lineas.get(self.leidas).filter(|_| leido < trozo) {
            let mut linea = vec![0; largo as usize];
            archivo.seek(SeekFrom::Start(byte))?;
            archivo.read_exact(&mut linea)?;
            if self.apunta(&como_texto(linea), byte, Some(cuando)).is_none() {
                // El archivo es otro: lo que se sabía no vale.
                return Err(io::ErrorKind::InvalidData.into());
            }
            self.leidas += 1;
            leido += largo;
        }
        Ok(())
    }

    fn lee_a_ciegas(&mut self, ruta: &Path, trozo: u64) -> io::Result<()> {
        let suelo = self.suelo();
        let mut archivo = File::open(ruta)?;
        let mut cuanto = trozo;
        let (desde, corte, texto) = loop {
            let desde = self.queda.saturating_sub(cuanto).max(suelo);
            archivo.seek(SeekFrom::Start(desde))?;
            let mut bruto = vec![0; (self.queda - desde) as usize];
            archivo.read_exact(&mut bruto)?;
            if self.acaba.is_none() {
                // Una línea sin acabar está a medio escribir: se queda para otra vez.
                let fin = bruto.iter().rposition(|byte| *byte == b'\n').map_or(0, |fin| fin + 1);
                bruto.truncate(fin);
            }
            // La primera está cortada, menos en el suelo. Si no cabe ni una entera, se coge más.
            let corte = match desde == suelo {
                true => 0,
                false => bruto.iter().position(|byte| *byte == b'\n').map_or(bruto.len(), |fin| fin + 1),
            };
            if desde == suelo || corte < bruto.len() {
                self.acaba.get_or_insert(desde + bruto.len() as u64);
                break (desde, corte, como_texto(bruto));
            }
            cuanto *= 2;
        };
        let lineas = &texto[corte..];
        for linea in lineas.rsplit('\n').filter(|linea| puede_ser_dicho(linea)) {
            let byte = desde + (linea.as_ptr().addr() - texto.as_ptr().addr()) as u64;
            if let Some(cuando) = self.apunta(linea, byte, None) {
                self.lineas.push((byte, linea.len() as u64, cuando));
                (self.leidas, self.tope) = (self.lineas.len(), cuando);
            }
        }
        if let Some(hora) = lineas.split('\n').find_map(hora_en_bruto) {
            self.tope = self.tope.min(hora);
        }
        self.queda = desde + corte as u64;
        if self.queda == suelo {
            self.junta_lo_de_antes();
        }
        Ok(())
    }

    /// Se queda con lo que se dijo en esa línea, si se dijo algo. Devuelve de cuándo es.
    fn apunta(&mut self, linea: &str, byte: u64, sabida: Option<u64>) -> Option<u64> {
        let fila: Value = serde_json::from_str(linea).ok()?;
        let dichos = dichos(&fila);
        if dichos.is_empty() {
            return None;
        }
        // Van en el orden del archivo, aunque alguna hora no cuadre. La del propio archivo no manda: si lo han
        // copiado, puede ser cualquiera.
        let tope = if self.frases.is_empty() { u64::MAX } else { self.tope };
        let suya = || fila["timestamp"].as_str().and_then(segundos).map_or(self.tope, |hora| hora.min(tope));
        let cuando = sabida.unwrap_or_else(suya);
        let frase = |dicho: &Dicho| Frase::nueva(dicho.es_tuyo, &dicho.texto, cuando, Some(byte));
        self.frases.extend(dichos.iter().rev().map(frase));
        Some(cuando)
    }

    fn junta_lo_de_antes(&mut self) {
        let Some(antes) = self.antes.take() else { return };
        self.frases.extend(antes.frases);
        self.leidas = self.lineas.len() + antes.leidas;
        self.lineas.extend(antes.lineas);
        self.tope = self.tope.min(antes.tope);
        (self.queda, self.antes) = (antes.queda, antes.antes);
    }

    /// Lo que se dijo en una charla de las que guarda Lup. Las de antes no llevan la hora de cada mensaje: se les
    /// pone la del hilo.
    pub fn llena(&mut self, piezas: Vec<Pieza>, del_hilo: u64) {
        let mut hora = del_hilo;
        for pieza in piezas {
            let (es_tuya, texto) = match pieza {
                Pieza::Persona { texto, cuando, .. } => {
                    hora = cuando.unwrap_or(del_hilo);
                    (true, texto)
                }
                Pieza::Respuesta { texto, .. } => (false, texto),
                _ => continue,
            };
            self.frases.push(Frase::nueva(es_tuya, &texto, hora, None));
        }
        self.frases.retain(|frase| !frase.texto.is_empty());
        self.frases.reverse();
        self.queda = 0;
    }
}

/// Mira la línea en bruto: entender una entera cuesta mucho más, y casi ninguna lleva nada que se haya dicho.
fn puede_ser_dicho(linea: &str) -> bool {
    const DICEN: [&str; 3] = ["user\"", "assistant\"", "attachment\""];
    if let Some(tipo) = linea.strip_prefix(r#"{"type":""#)
        && !DICEN.iter().any(|dice| tipo.starts_with(dice))
    {
        return false;
    }
    // Las que más pesan, con mucho, son las respuestas de los programas. Lo dicen al principio.
    !linea.contains(r#""type":"tool_result""#)
        && (linea.contains(r#""type":"user""#)
            || linea.contains(r#""type":"queued_command""#)
            || (linea.contains(r#""type":"text""#) && linea.contains(r#""type":"assistant""#)))
}

/// La hora de una línea sin entenderla entera. Va por el final, detrás de lo que se dijo.
fn hora_en_bruto(linea: &str) -> Option<u64> {
    const HORA: &str = r#""timestamp":""#;
    linea.starts_with(r#"{"parentUuid""#).then(|| segundos(&linea[linea.rfind(HORA)? + HORA.len()..])).flatten()
}

/// Los bytes que no son de ninguna letra pasan a «?»: así lo demás sigue en su sitio.
fn como_texto(mut bruto: Vec<u8>) -> String {
    loop {
        let error = match String::from_utf8(bruto) {
            Ok(texto) => return texto,
            Err(error) => error,
        };
        let mal = error.utf8_error();
        bruto = error.into_bytes();
        let desde = mal.valid_up_to();
        let hasta = mal.error_len().map_or(bruto.len(), |cuantos| desde + cuantos);
        bruto[desde..hasta].fill(b'?');
    }
}

#[cfg(test)]
mod pruebas {
    use std::io::Write as _;
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;

    pub fn linea(tipo: &str, texto: &str, hora: &str) -> String {
        let contenido = json!([{"type": "text", "text": texto}]);
        // En el orden en que lo escribe Claude: la hora, detrás del mensaje.
        let cuando = format!("2026-01-10T{hora}:00.000Z");
        format!(
            r#"{{"parentUuid":"p","type":"{tipo}","message":{{"content":{contenido}}},"timestamp":"{cuando}"}}{}"#,
            '\n',
        )
    }

    fn ruta(nombre: &str) -> PathBuf {
        std::env::temp_dir().join(format!("lup-libro-{nombre}-{}.jsonl", std::process::id()))
    }

    fn abre(ruta: &Path) -> Libro {
        let datos = std::fs::metadata(ruta).unwrap();
        Libro::nuevo(datos.len(), datos.modified().unwrap())
    }

    fn todo(libro: &mut Libro, ruta: &Path, trozo: u64) -> Vec<(String, u64)> {
        while libro.falta() > 0 {
            libro.lee(ruta, trozo).unwrap();
        }
        libro.frases.iter().map(|frase| (frase.texto.to_string(), frase.byte.unwrap())).collect()
    }

    #[test]
    fn sale_lo_mismo_se_lea_como_se_lea() {
        let ruta = ruta("trozos");
        let lineas = [
            linea("user", "Uno, con eñes: ñññ", "10:00"),
            format!("{}\n", json!({"type": "api-request-blob", "nada": "x".repeat(900)})),
            r#"{"parentUuid":"p","type":"user","message":{"content":[{"type":"tool_result","content":"uno"}]}}"#
                .to_string()
                + "\n",
            linea("assistant", "**Dos**\nlíneas", "10:05"),
            linea("user", "tres", "10:09"),
        ];
        std::fs::write(&ruta, lineas.concat()).unwrap();
        let byte = |cual: usize| lineas[..cual].iter().map(|linea| linea.len() as u64).sum::<u64>();
        let sale = [("tres", byte(4)), ("Dos líneas", byte(3)), ("Uno, con eñes: ñññ", 0)];
        let sale: Vec<(String, u64)> = sale.map(|(texto, byte)| (texto.to_string(), byte)).to_vec();
        for trozo in [1, 7, 60, 200, 1_000, 100_000] {
            let mut libro = abre(&ruta);
            assert_eq!(todo(&mut libro, &ruta, trozo), sale, "de {trozo} en {trozo}");
            assert_eq!(libro.frases[0].cuando - libro.frases[2].cuando, 9 * 60);
            assert_eq!(libro.siguiente(3), None);
        }
        std::fs::remove_file(ruta).ok();
    }

    #[test]
    fn si_el_archivo_crece_solo_se_lee_lo_nuevo() {
        let ruta = ruta("crece");
        std::fs::write(&ruta, linea("user", "uno", "10:00") + &linea("user", "dos", "10:01")).unwrap();
        let mut libro = abre(&ruta);
        libro.lee(&ruta, 10).unwrap();
        assert_eq!(libro.frases.len(), 1, "queda la primera");
        let mas = |texto: &str| {
            let mut archivo = File::options().append(true).open(&ruta).unwrap();
            archivo.write_all(texto.as_bytes()).unwrap();
            archivo.metadata().unwrap().len()
        };
        // La última línea está a medio escribir.
        let tres = linea("user", "tres", "10:02");
        let largo = mas(&(linea("assistant", "y pico", "10:01") + &tres[..40]));
        libro = libro.al_dia(largo, SystemTime::now());
        libro.lee(&ruta, 10_000).unwrap();
        let textos = |libro: &Libro| libro.frases.iter().map(|frase| frase.texto.to_string()).collect::<Vec<_>>();
        assert_eq!(textos(&libro), ["y pico", "dos"]);
        let largo = mas(&tres[40..]);
        libro = libro.al_dia(largo, SystemTime::now());
        todo(&mut libro, &ruta, 10_000);
        assert_eq!(textos(&libro), ["tres", "y pico", "dos", "uno"]);
        // Sin cambios, no se vuelve a leer nada; si es otro más corto, se empieza de cero.
        assert_eq!(libro.falta(), 0);
        libro = libro.al_dia(largo, SystemTime::now());
        assert_eq!(libro.frases.len(), 4);
        assert_eq!(libro.al_dia(10, SystemTime::now()).frases.len(), 0);
        std::fs::remove_file(ruta).ok();
    }

    #[test]
    fn con_el_mapa_solo_se_leen_las_lineas_en_las_que_se_dijo_algo() {
        let ruta = ruta("mapa");
        let relleno = format!("{}\n", json!({"type": "api-request-blob", "nada": "x".repeat(5_000)}));
        let (uno, dos) = (linea("user", "uno", "10:00"), linea("assistant", "dos", "10:01"));
        std::fs::write(&ruta, [&uno, &relleno, &dos, &relleno].map(String::as_str).concat()).unwrap();
        let mut entero = abre(&ruta);
        let sale = todo(&mut entero, &ruta, 1_000);
        // Va y vuelve del disco.
        let mapa: Mapa = serde_json::from_str(&serde_json::to_string(&entero.mapa().unwrap()).unwrap()).unwrap();
        let de_vuelta = || Libro::con_mapa(mapa.clone()).al_dia(entero.largo, entero.cambio);
        assert_eq!(de_vuelta().falta(), (uno.len() + dos.len() - 2) as u64);
        for trozo in [1, 100_000] {
            assert_eq!(todo(&mut de_vuelta(), &ruta, trozo), sale);
        }
        // A medias, lo que falta se sigue leyendo; y lo que se añade después, también.
        let mut medio = abre(&ruta);
        medio.lee(&ruta, 5_500).unwrap();
        assert_eq!(medio.frases.len(), 1);
        let mapa_medio = medio.mapa().unwrap();
        let tres = linea("user", "tres", "10:02");
        File::options().append(true).open(&ruta).unwrap().write_all(tres.as_bytes()).unwrap();
        let mut crecido = Libro::con_mapa(mapa_medio.clone()).al_dia(entero.largo + tres.len() as u64, entero.cambio);
        // Hasta que no se llega a lo de antes, lo que se guarda es lo de antes.
        assert_eq!(crecido.mapa(), Some(mapa_medio));
        let textos: Vec<String> = todo(&mut crecido, &ruta, 1_000).into_iter().map(|(texto, _)| texto).collect();
        assert_eq!(textos, ["tres", "dos", "uno"]);
        assert_eq!(crecido.mapa().unwrap().lineas.len(), 3);
        // Si es otro archivo con el mismo nombre, se nota.
        std::fs::write(&ruta, relleno.repeat(3)).unwrap();
        assert!(Libro::con_mapa(mapa).lee(&ruta, 1_000).is_err());
        std::fs::remove_file(ruta).ok();
    }

    #[test]
    fn un_byte_roto_no_mueve_lo_demas() {
        let ruta = ruta("roto");
        let (rota, buena) = (b"{\"type\":\"user\",\"\xff\xc3\n".as_slice(), linea("user", "sigue aquí", "10:00"));
        std::fs::write(&ruta, [rota, buena.as_bytes()].concat()).unwrap();
        assert_eq!(todo(&mut abre(&ruta), &ruta, 10_000), [("sigue aquí".to_string(), rota.len() as u64)]);
        std::fs::remove_file(ruta).ok();
    }

    #[test]
    fn en_bruto_se_sabe_que_lineas_no_dicen_nada() {
        for dice in [
            &linea("user", "hola", "10:00"),
            &linea("assistant", "hola", "10:00"),
            r#"{"parentUuid":"p","attachment":{"type":"queued_command","prompt":"y"},"type":"attachment"}"#,
        ] {
            assert!(puede_ser_dicho(dice), "{dice}");
        }
        for nada in [
            "",
            r#"{"type":"system","text":"\"type\":\"user\""}"#,
            r#"{"type":"api-request-blob","a":{"type":"user"}}"#,
            r#"{"parentUuid":"p","type":"user","message":{"content":[{"type":"tool_result"}]}}"#,
            r#"{"parentUuid":"p","message":{"content":[{"type":"tool_use","name":"Read"}]},"type":"assistant"}"#,
        ] {
            assert!(!puede_ser_dicho(nada), "{nada}");
        }
        // Quien cuenta en su mensaje cómo es una respuesta de un programa no deja de salir.
        assert!(puede_ser_dicho(&linea("user", r#"lleva "type":"tool_result" dentro"#, "10:00")));
    }

    #[test]
    fn en_una_charla_de_lup_la_respuesta_es_de_cuando_la_pregunta() {
        let persona = |texto: &str, cuando| Pieza::Persona { texto: texto.into(), imagenes: 0, cuando, numero: None };
        let respuesta = |texto: &str| Pieza::Respuesta { texto: texto.into(), acabada: true, cuando: None };
        let mut libro = Libro::nuevo(10, SystemTime::now());
        let aviso = Pieza::Aviso("no".into());
        let piezas = vec![persona("vieja", None), persona("hola", Some(50)), aviso, respuesta("Voy")];
        libro.llena(piezas, 90);
        let sale: Vec<_> = libro.frases.iter().map(|f| (f.es_tuya, &*f.texto, f.cuando)).collect();
        assert_eq!(sale, [(false, "Voy", 50), (true, "hola", 50), (true, "vieja", 90)]);
        assert_eq!(libro.siguiente(3), None);
    }
}
