//! Lo que apuntó Claude de un mensaje y de lo que vino después: cómo estaba cada archivo que ha tocado, cómo lo dejó y
//! qué más ha hecho, que ya no se puede deshacer.
//!
//! Lo que vuelve de verdad lo dice él (`programa.rs`). Esto es para poder enseñarlo antes línea a línea, y para saber si
//! alguien más ha tocado esos archivos. Comprobado con la 2.1.356.

use std::fs::File;
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::historial::{es_de_la_charla, escrito_en, segundos};
use crate::motor::herramienta::{describe, primera_linea};
use crate::motor::texto;

#[derive(Debug, Default, PartialEq)]
pub struct Punto {
    /// Lo que va justo antes de ese mensaje. Si es el primero, nada.
    pub hasta: Option<String>,
    /// La última vez que resumió antes de ahí.
    pub resumio: Option<String>,
    /// Las imágenes que llevaba el mensaje.
    pub imagenes: Vec<(String, Vec<u8>)>,
    pub archivos: Vec<Tocado>,
    pub hecho: Hecho,
}

/// Lo que se hizo desde ese mensaje sin pasar por sus herramientas de editar: Claude no guarda cómo estaba nada antes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hecho {
    pub ordenes: Vec<String>,
    pub agentes: Vec<String>,
    /// Lo que ha hecho en otros programas.
    pub fuera: Vec<String>,
    /// Los que ha cambiado sin que se sepa cómo estaban.
    pub archivos: Vec<PathBuf>,
}

impl Hecho {
    /// No ha hecho nada más que, como mucho, cambiar archivos.
    pub fn solo_archivos(&self) -> bool {
        self.ordenes.is_empty() && self.agentes.is_empty() && self.fuera.is_empty()
    }

    pub fn nada(&self) -> bool {
        self.solo_archivos() && self.archivos.is_empty()
    }
}

/// Un archivo que ha cambiado Claude desde ese mensaje.
#[derive(Debug, Clone, PartialEq)]
pub struct Tocado {
    pub ruta: PathBuf,
    /// Cómo se llama la copia de cómo estaba. Sin ninguna, es que no estaba.
    pub copia: Option<String>,
    /// Cómo lo dejó Claude la última vez, si se sabe entero, y cuándo.
    pub dejo: Option<String>,
    /// Lo mismo, hasta el último byte. Lo que no es texto no se puede comparar de otra manera.
    pub exacto: Option<Vec<u8>>,
    /// Lo último que hizo fue borrarlo.
    pub borro: bool,
    pub cuando: Option<u64>,
    /// Entre una vez y otra que lo tocó Claude, alguien más lo cambió.
    pub otra_mano: bool,
    /// El otro sitio, si lo ha movido.
    pub con: Vec<PathBuf>,
    /// Los que se le parecían cuando apareció.
    pub parecidos: Vec<PathBuf>,
}

/// Lee todo lo de ese mensaje. Nada, si no está en ese archivo.
pub fn lee(ruta: &Path, numero: &str) -> Option<Punto> {
    let mut archivo = BufReader::with_capacity(1 << 20, File::open(ruta).ok()?);
    let suyo = format!("\"uuid\":\"{numero}\"");
    let mut punto: Option<Punto> = None;
    let mut resumio = None;
    let (mut linea, mut tocados) = (vec![], Tocados::default());
    while archivo.read_until(b'\n', &mut linea).ok()? > 0 {
        let dicha = String::from_utf8_lossy(&linea);
        // Hasta llegar a él no hace falta entender casi nada, y puede haber un giga delante.
        if punto.is_some() || dicha.contains(&suyo) || dicha.contains("compact_boundary") {
            let fila: Value = serde_json::from_str(&dicha).unwrap_or_default();
            match &mut punto {
                Some(punto) => despues(&fila, punto, &mut tocados),
                None if texto(&fila, "uuid") == numero => {
                    punto = Some(Punto {
                        hasta: fila["parentUuid"].as_str().map(Into::into),
                        resumio: resumio.take(),
                        imagenes: imagenes(escrito_en(&fila)?),
                        ..Punto::default()
                    });
                }
                None if texto(&fila, "subtype") == "compact_boundary" => resumio = fila["uuid"].as_str().map(Into::into),
                None => {}
            }
        }
        linea.clear();
    }
    let mut punto = punto?;
    punto.archivos = tocados.0;
    Some(punto)
}

/// Lo último que se dijo en una conversación: desde ahí sigue otra que la quiera entera. Y dónde resumió, si resumió.
pub fn el_ultimo(ruta: &Path) -> Option<(String, Option<String>)> {
    let (mut ultimo, mut resumio) = (None, None);
    let archivo = BufReader::with_capacity(1 << 20, File::open(ruta).ok()?);
    for linea in archivo.split(b'\n') {
        let linea = linea.ok()?;
        let Ok(fila) = serde_json::from_slice::<Value>(&linea) else { continue };
        let numero = || fila["uuid"].as_str().map(String::from);
        match texto(&fila, "type") {
            "assistant" | "user" if es_de_la_charla(&fila) => ultimo = numero().or(ultimo),
            "system" if texto(&fila, "subtype") == "compact_boundary" => (ultimo, resumio) = (numero(), numero()),
            _ => {}
        }
    }
    Some((ultimo?, resumio))
}

#[derive(Default)]
struct Tocados(Vec<Tocado>);

impl Tocados {
    fn de(&mut self, ruta: &Path) -> Option<&mut Tocado> {
        self.0.iter_mut().find(|uno| mismo(&uno.ruta, ruta))
    }

    /// La primera copia que hay desde el mensaje es la de cómo estaba entonces.
    fn copia(&mut self, nombre: &str, copia: &Value) {
        // La ruta va contada desde la carpeta del proyecto, y al lado, en qué carpeta está de verdad.
        let nombre = Path::new(nombre);
        let ruta = match (copia["realParentDir"].as_str(), nombre.file_name()) {
            (Some(carpeta), Some(suyo)) => Path::new(carpeta).join(suyo),
            _ => nombre.to_path_buf(),
        };
        if self.de(&ruta).is_none() {
            let copia = copia["backupFileName"].as_str().map(Into::into);
            self.0.push(Tocado { ruta, copia, dejo: None, exacto: None, borro: false, cuando: None, otra_mano: false, con: vec![], parecidos: vec![] });
        }
    }

    /// Claude lo ha cambiado: cómo estaba justo antes y cómo lo ha dejado.
    fn cambia(&mut self, hecho: &Value, cuando: Option<u64>) {
        let ruta = Path::new(texto(hecho, "filePath"));
        let habia = hecho["originalFile"].as_str().map(sin_vuelta);
        let queda = hecho["content"].as_str().map(sin_vuelta).or_else(|| {
            let (de, a) = (hecho["oldString"].as_str()?, hecho["newString"].as_str()?);
            let (habia, de, a) = (habia.as_deref()?, sin_vuelta(de), sin_vuelta(a));
            // Sin nada que buscar es que el archivo estaba vacío.
            Some(match (de.is_empty(), hecho["replaceAll"] == true) {
                (true, _) => a,
                (_, true) => habia.replace(&de, &a),
                _ => habia.replacen(&de, &a, 1),
            })
        });
        if let Some(uno) = self.de(ruta) {
            uno.otra_mano |= matches!((&uno.dejo, &habia), (Some(dejo), Some(habia)) if dejo != habia);
            (uno.dejo, uno.cuando) = (queda, cuando);
        }
    }
}

/// Windows no distingue mayúsculas, y las barras van a veces de un lado y a veces del otro.
pub fn mismo(una: &Path, otra: &Path) -> bool {
    let igual = |ruta: &Path| ruta.to_string_lossy().replace('/', "\\").to_lowercase();
    igual(una) == igual(otra)
}

/// Claude lee y compara los archivos con los finales de línea de una sola clase.
pub fn sin_vuelta(texto: &str) -> String {
    texto.trim_start_matches('\u{feff}').replace("\r\n", "\n")
}

fn despues(fila: &Value, punto: &mut Punto, tocados: &mut Tocados) {
    match texto(fila, "type") {
        "file-history-snapshot" => {
            for (nombre, copia) in fila["snapshot"]["trackedFileBackups"].as_object().into_iter().flatten() {
                tocados.copia(nombre, copia);
            }
        }
        "file-history-delta" => tocados.copia(texto(fila, "trackingPath"), &fila["backup"]),
        "user" if fila["toolUseResult"]["filePath"].is_string() => {
            tocados.cambia(&fila["toolUseResult"], segundos(texto(fila, "timestamp")));
        }
        "assistant" if es_de_la_charla(fila) => {
            for paso in fila["message"]["content"].as_array().into_iter().flatten() {
                if texto(paso, "type") == "tool_use" {
                    apunta(texto(paso, "name"), &paso["input"], &mut punto.hecho);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn apunta(nombre: &str, entrada: &Value, hecho: &mut Hecho) {
    let dicho = describe(nombre, entrada);
    match nombre {
        "Bash" | "PowerShell" => {
            // La orden tal cual dice mejor qué ha tocado que la frase con la que la cuenta.
            let orden = primera_linea(texto(entrada, "command"));
            hecho.ordenes.push(if orden.is_empty() { dicho.objeto } else { orden });
        }
        "Agent" | "Task" | "Workflow" => hecho.agentes.push(dicho.objeto),
        _ if nombre.starts_with("mcp__") => hecho.fuera.push(dicho.objeto),
        _ => {}
    }
}

fn imagenes(contenido: &Value) -> Vec<(String, Vec<u8>)> {
    let bloques = contenido.as_array().into_iter().flatten().filter(|bloque| texto(bloque, "type") == "image");
    bloques
        .filter_map(|bloque| {
            let imagen = &bloque["source"];
            let bytes = base64::engine::general_purpose::STANDARD.decode(imagen["data"].as_str()?).ok()?;
            Some((texto(imagen, "media_type").to_string(), bytes))
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::super::antes::pruebas::{Casa, tu};
    use super::*;

    const OBRA: &str = r"C:\obra";

    fn copia(nombre: Option<&str>, carpeta: &str) -> Value {
        json!({"backupFileName": nombre, "version": 1, "realParentDir": carpeta})
    }

    fn foto(numero: &str, copias: Value) -> Value {
        json!({"type": "file-history-snapshot", "messageId": numero, "snapshot": {"trackedFileBackups": copias}})
    }

    fn guarda(nombre: &str, copia: Value) -> Value {
        json!({"type": "file-history-delta", "trackingPath": nombre, "backup": copia})
    }

    fn hace(nombre: &str, entrada: Value) -> Value {
        json!({"type": "assistant", "uuid": "x", "message": {"content": [{"type": "tool_use", "name": nombre, "input": entrada}]}})
    }

    fn hecho(resultado: Value) -> Value {
        json!({"type": "user", "uuid": "y", "timestamp": "2026-12-27T10:15:00.000Z", "toolUseResult": resultado,
            "message": {"content": [{"type": "tool_result", "tool_use_id": "t"}]}})
    }

    fn con_padre(mut fila: Value, padre: &str) -> Value {
        fila["parentUuid"] = json!(padre);
        fila
    }

    /// Con la forma de lo que escribe la 2.1.356, recortada.
    fn conversacion() -> Vec<Value> {
        let edita = |de: &str, a: &str, habia: &str| {
            hecho(json!({"filePath": r"C:\obra\carta.md", "oldString": de, "newString": a, "originalFile": habia, "replaceAll": false}))
        };
        vec![
            tu("m1", "hola"),
            foto("m1", json!({})),
            json!({"type": "system", "subtype": "compact_boundary", "uuid": "r1"}),
            con_padre(tu("m2", "cambia la carta"), "a9"),
            foto("m2", json!({})),
            hace("Edit", json!({})),
            guarda("carta.md", copia(Some("c@v1"), OBRA)),
            edita("dos", "DOS", "uno\ndos\n"),
            guarda("src\\nuevo.rs", copia(None, r"C:\obra\src")),
            hecho(json!({"type": "create", "filePath": r"C:\obra\src\nuevo.rs", "content": "a\r\n", "originalFile": null})),
            con_padre(tu("m3", "y otra cosa"), "a10"),
            foto("m3", json!({"carta.md": copia(Some("c@v2"), OBRA), "src\\nuevo.rs": copia(Some("n@v1"), r"C:\obra\src")})),
            hace("Bash", json!({"command": "npm run pan\necho ya", "description": "Hace pan"})),
            hace("Agent", json!({"description": "Mira los precios"})),
            hace("Read", json!({"file_path": "carta.md"})),
            // Entre medias alguien ha puesto un tres.
            edita("uno", "UNO", "uno\nDOS\ntres\n"),
        ]
    }

    #[test]
    fn se_sabe_como_estaba_cada_archivo_y_como_lo_dejo() {
        let casa = Casa::nueva("punto");
        let ruta = casa.escribe("a", &conversacion());
        let punto = lee(&ruta, "m2").unwrap();
        assert_eq!((punto.hasta.as_deref(), punto.resumio.as_deref()), (Some("a9"), Some("r1")));
        let carta = Tocado {
            ruta: r"C:\obra\carta.md".into(),
            copia: Some("c@v1".into()),
            dejo: Some("UNO\nDOS\ntres\n".into()),
            exacto: None,
            borro: false,
            cuando: segundos("2026-12-27T10:15:00.000Z"),
            otra_mano: true,
            con: vec![],
            parecidos: vec![],
        };
        let nuevo = Tocado {
            ruta: r"C:\obra\src\nuevo.rs".into(),
            copia: None,
            dejo: Some("a\n".into()),
            otra_mano: false,
            ..carta.clone()
        };
        assert_eq!(punto.archivos, [carta, nuevo]);
        assert_eq!(punto.hecho, Hecho {
            ordenes: vec!["npm run pan".into()],
            agentes: vec!["Mira los precios".into()],
            ..Hecho::default()
        });
        // Desde el siguiente mensaje, la carta ya estaba cambiada, y el nuevo ya estaba.
        let punto = lee(&ruta, "m3").unwrap();
        let copias: Vec<_> = punto.archivos.iter().map(|uno| uno.copia.as_deref()).collect();
        assert_eq!(copias, [Some("c@v2"), Some("n@v1")]);
        assert_eq!(punto.archivos[1].dejo, None);
        // El primero no tiene nada delante, y uno que no está no es ninguno.
        assert_eq!(lee(&ruta, "m1").unwrap().hasta, None);
        assert_eq!((lee(&ruta, "m7"), lee(Path::new("no está"), "m1")), (None, None));
    }

    #[test]
    fn las_imagenes_del_mensaje_vuelven_con_el() {
        let casa = Casa::nueva("imagenes");
        let imagen = json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "aG9sYQ=="}});
        let mut fila = tu("m1", "");
        fila["message"]["content"] = json!([imagen, {"type": "text", "text": "mira"}, {"type": "image", "source": {}}]);
        let ruta = casa.escribe("a", &[fila]);
        assert_eq!(lee(&ruta, "m1").unwrap().imagenes, [("image/png".to_string(), b"hola".to_vec())]);
    }

    #[test]
    fn para_seguir_aparte_desde_el_final_se_sabe_cual_fue_lo_ultimo() {
        let casa = Casa::nueva("ultimo");
        let ruta = casa.escribe("a", &conversacion());
        assert_eq!(el_ultimo(&ruta), Some(("y".into(), Some("r1".into()))));
        assert_eq!(el_ultimo(&casa.escribe("b", &[tu("m1", "hola")])), Some(("m1".into(), None)));
        assert_eq!(el_ultimo(&casa.escribe("c", &[])), None);
    }
}
