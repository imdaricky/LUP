// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo está una carpeta entera en un momento: qué archivos hay y la huella de cada uno.
//!
//! Se hace cada vez que se le escribe a una IA, así que solo se lee lo que ha cambiado desde la anterior. No se entra en
//! lo que se vuelve a bajar o a fabricar solo, ni se pasa al otro lado de un enlace de carpeta.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::os::windows::fs::MetadataExt as _;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ignore::WalkBuilder;

use super::almacen::Almacen;
use crate::guardado::insiste;
use crate::idioma::t;

/// Con más que esto no es un proyecto: es la carpeta personal, o un disco.
const CUANTOS: usize = 40_000;
/// De aquí para arriba, de un archivo solo se apunta que ha cambiado.
const GRANDE: u64 = 32 << 20;
const ENTRE_TODOS: u64 = 768 << 20;
const PACIENCIA: Duration = Duration::from_secs(40);
/// Cuántos se leen a la vez la primera vez.
const A_LA_VEZ: usize = 4;

/// Cada archivo, con «/» y desde la carpeta, y su huella. De los que no se guardan, lo que miden y cuándo se tocaron,
/// con una «~» delante.
pub type Hojas = BTreeMap<String, String>;

/// Si de ese hay con qué devolverlo.
pub fn se_guardo(huella: &str) -> bool {
    !huella.starts_with('~')
}

/// Lo que se sabía de cada archivo la última vez: si mide lo mismo y nadie lo ha tocado, no se vuelve a leer.
#[derive(Debug, Default)]
pub struct Sabido(HashMap<String, Visto>);

#[derive(Debug, Clone, PartialEq)]
struct Visto {
    huella: String,
    ocupa: u64,
    tocado: u64,
}

#[derive(Debug, Default, PartialEq)]
pub struct Foto {
    pub hojas: Hojas,
    /// Los que alguien cambió entre que se pidió la foto y se leyeron, y no se sabe cómo estaban.
    pub dudas: Vec<String>,
}

struct Suelto {
    ruta: String,
    ocupa: u64,
    tocado: u64,
    creado: u64,
    /// Está en la nube y leerlo lo bajaría.
    lejos: bool,
}

pub fn en_nanos(cuando: SystemTime) -> u64 {
    cuando.duration_since(UNIX_EPOCH).map_or(0, |hace| hace.as_nanos() as u64)
}

/// Lo que suele llevar claves: se guarda cifrado.
pub fn es_secreto(ruta: &str) -> bool {
    let nombre = ruta.rsplit('/').next().unwrap_or(ruta).to_lowercase();
    nombre.starts_with(".env")
        || nombre.starts_with("id_")
        || ["secret", "credential", "token", "password", "kubeconfig", ".npmrc", ".netrc"].iter().any(|trozo| nombre.contains(trozo))
        || [".pem", ".key", ".pfx", ".p12", ".kdbx", ".ovpn", ".tfvars"].iter().any(|fin| nombre.ends_with(fin))
}

/// Carpetas que se vuelven a hacer solas, aunque nadie le haya dicho a git que no las mire.
fn se_hace_sola(ruta: &Path) -> bool {
    const NOMBRES: [&str; 12] = [
        ".git", ".hg", ".svn", "node_modules", "__pycache__", ".venv", ".next", ".nuxt", ".gradle", ".tox", ".mypy_cache",
        ".pytest_cache",
    ];
    let nombre = ruta.file_name().unwrap_or_default().to_string_lossy();
    NOMBRES.iter().any(|una| nombre.eq_ignore_ascii_case(una))
        || ruta.join("CACHEDIR.TAG").is_file()
        || ruta.join("pyvenv.cfg").is_file()
}

fn recorre(raiz: &Path) -> anyhow::Result<Vec<Suelto>> {
    const EN_LA_NUBE: u32 = 0x1000 | 0x0004_0000 | 0x0040_0000;
    // Lo que se aparte en una carpeta de más arriba solo cuenta si es del mismo repositorio.
    let en_git = raiz.ancestors().any(|carpeta| carpeta.join(".git").exists());
    let mut anda = WalkBuilder::new(raiz);
    anda.hidden(false).ignore(false).follow_links(false).require_git(false).parents(en_git);
    anda.filter_entry(|uno| uno.depth() == 0 || !uno.file_type().is_some_and(|tipo| tipo.is_dir()) || !se_hace_sola(uno.path()));
    let (empezo, mut sueltos) = (Instant::now(), vec![]);
    for uno in anda.build() {
        // Una carpeta que no se deja abrir no quita las demás.
        let Ok(uno) = uno else { continue };
        anyhow::ensure!(empezo.elapsed() < PACIENCIA, t!("En esta carpeta se tarda demasiado en mirar."));
        if !uno.file_type().is_some_and(|tipo| tipo.is_file()) {
            continue;
        }
        let (Ok(datos), Ok(ruta)) = (uno.metadata(), uno.path().strip_prefix(raiz)) else { continue };
        anyhow::ensure!(sueltos.len() < CUANTOS, t!("En esta carpeta hay demasiados archivos."));
        sueltos.push(Suelto {
            // Con un nombre que no se puede escribir bien, al volver se haría otro distinto.
            ruta: match ruta.to_str() {
                Some(ruta) => ruta.replace('\\', "/"),
                None => continue,
            },
            ocupa: datos.len(),
            tocado: datos.modified().map_or(0, en_nanos),
            creado: datos.created().map_or(0, en_nanos),
            lejos: datos.file_attributes() & EN_LA_NUBE != 0,
        });
    }
    Ok(sueltos)
}

/// Hace la foto de la carpeta. `desde` es cuándo se pidió: lo que se haya cambiado después no es «como estaba».
pub fn haz(almacen: &Almacen, raiz: &Path, sabido: &mut Sabido, desde: Option<SystemTime>) -> anyhow::Result<Foto> {
    let (sueltos, habia, desde) = (recorre(raiz)?, !sabido.0.is_empty(), desde.map(en_nanos));
    let mut foto = Foto::default();
    let (mut ahora, mut por_leer) = (HashMap::with_capacity(sueltos.len()), vec![]);
    for suelto in sueltos {
        let Suelto { ruta, ocupa, tocado, .. } = &suelto;
        let antes = sabido.0.get(ruta);
        if desde.is_some_and(|desde| *tocado > desde) {
            match antes {
                Some(antes) => {
                    // Se queda apuntado el de antes: la próxima vez verá que no mide o no dice lo mismo.
                    foto.hojas.insert(ruta.clone(), antes.huella.clone());
                    ahora.insert(ruta.clone(), antes.clone());
                }
                // Nació después: entonces no estaba.
                None if desde.is_some_and(|desde| suelto.creado > desde) => {}
                None => foto.dudas.push(ruta.clone()),
            }
            continue;
        }
        if let Some(antes) = antes.filter(|antes| antes.ocupa == *ocupa && antes.tocado == *tocado) {
            foto.hojas.insert(ruta.clone(), antes.huella.clone());
            ahora.insert(ruta.clone(), antes.clone());
        } else if *ocupa > GRANDE || suelto.lejos {
            let huella = format!("~{ocupa}-{tocado}");
            foto.hojas.insert(ruta.clone(), huella.clone());
            ahora.insert(ruta.clone(), Visto { huella, ocupa: *ocupa, tocado: *tocado });
        } else {
            por_leer.push(suelto);
        }
    }
    let ocupan: u64 = por_leer.iter().map(|uno| uno.ocupa).sum();
    anyhow::ensure!(ocupan <= ENTRE_TODOS, t!("Lo que hay en esta carpeta ocupa demasiado."));
    for (suelto, huella) in lee(almacen, raiz, por_leer, desde)? {
        match huella {
            Some(huella) => {
                foto.hojas.insert(suelto.ruta.clone(), huella.clone());
                ahora.insert(suelto.ruta, Visto { huella, ocupa: suelto.ocupa, tocado: suelto.tocado });
            }
            None if desde.is_some() && !habia => foto.dudas.push(suelto.ruta),
            None => drop(foto.hojas.insert(suelto.ruta, format!("~{}-{}", suelto.ocupa, suelto.tocado))),
        }
    }
    sabido.0 = ahora;
    foto.dudas.sort();
    Ok(foto)
}

/// Guarda lo de dentro de cada uno. Sin huella, los que no se dejan leer o han cambiado mientras se leían. Si no se
/// puede guardar, no hay foto: a medias no sirve.
fn lee(almacen: &Almacen, raiz: &Path, sueltos: Vec<Suelto>, desde: Option<u64>) -> anyhow::Result<Vec<(Suelto, Option<String>)>> {
    let uno = |suelto: &Suelto| -> anyhow::Result<Option<String>> {
        let ruta = crate::disco::entera(raiz, &suelto.ruta);
        let Ok(bytes) = insiste(3, || fs::read(&ruta)) else { return Ok(None) };
        let tocado = fs::metadata(&ruta).and_then(|datos| datos.modified()).map_or(0, en_nanos);
        if desde.is_some() && tocado != suelto.tocado {
            return Ok(None);
        }
        Ok(Some(almacen.guarda(&bytes, es_secreto(&suelto.ruta))?))
    };
    if sueltos.len() < A_LA_VEZ * 4 {
        return sueltos.into_iter().map(|suelto| uno(&suelto).map(|huella| (suelto, huella))).collect();
    }
    let cada = sueltos.len().div_ceil(A_LA_VEZ);
    let huellas: Vec<anyhow::Result<Vec<Option<String>>>> = std::thread::scope(|hilos| {
        let van: Vec<_> = sueltos.chunks(cada).map(|trozo| hilos.spawn(|| trozo.iter().map(uno).collect())).collect();
        van.into_iter().map(|hilo| hilo.join().unwrap_or_else(|_| Err(anyhow::anyhow!(t!("No se ha podido leer."))))).collect()
    });
    let mut todas = Vec::with_capacity(sueltos.len());
    for trozo in huellas {
        todas.extend(trozo?);
    }
    Ok(sueltos.into_iter().zip(todas).collect())
}

// ---------------------------------------------------------------------------------------------
// En el disco

/// Una lista de hojas es una cosa más del almacén: dos fotos iguales son la misma.
pub fn guarda(almacen: &Almacen, hojas: &Hojas) -> std::io::Result<String> {
    let mut dice = String::with_capacity(hojas.len() * 100);
    for (ruta, huella) in hojas {
        let _ = writeln!(dice, "{huella} {ruta}");
    }
    almacen.guarda(dice.as_bytes(), false)
}

pub fn saca(almacen: &Almacen, cual: &str) -> std::io::Result<Hojas> {
    let bytes = almacen.saca(cual)?;
    let dice = String::from_utf8_lossy(&bytes);
    Ok(dice.lines().filter_map(|linea| linea.split_once(' ')).map(|(huella, ruta)| (ruta.into(), huella.into())).collect())
}

impl Sabido {
    /// Solo sirve para ir más deprisa: si no se entiende, se lee todo otra vez.
    pub fn abre(ruta: &Path) -> Self {
        let dice = fs::read_to_string(ruta).unwrap_or_default();
        let uno = |linea: &str| {
            let mut trozos = linea.splitn(4, ' ');
            let huella = trozos.next()?.to_string();
            let (ocupa, tocado) = (trozos.next()?.parse().ok()?, trozos.next()?.parse().ok()?);
            Some((trozos.next()?.to_string(), Visto { huella, ocupa, tocado }))
        };
        // Lo que ya no está guardado hay que volver a leerlo, y eso lo sabe quien limpia.
        Self(dice.lines().filter_map(uno).collect())
    }

    pub fn guarda(&self, ruta: &Path) -> std::io::Result<()> {
        let mut dice = String::with_capacity(self.0.len() * 120);
        for (ruta, Visto { huella, ocupa, tocado }) in &self.0 {
            let _ = writeln!(dice, "{huella} {ocupa} {tocado} {ruta}");
        }
        let nuevo = ruta.with_extension("nuevo");
        fs::write(&nuevo, dice)?;
        fs::rename(nuevo, ruta)
    }

    /// Después de limpiar, se olvida de lo que ya no está.
    pub fn solo(&mut self, hacen_falta: &std::collections::HashSet<String>) {
        self.0.retain(|_, visto| !se_guardo(&visto.huella) || hacen_falta.contains(&visto.huella));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repo::pruebas::{Carpeta, pon};

    fn rutas(foto: &Foto) -> Vec<&str> {
        foto.hojas.keys().map(String::as_str).collect()
    }

    #[test]
    fn salen_los_de_la_persona_y_no_los_que_se_hacen_solos() {
        let (datos, obra) = (Carpeta::nueva("foto-datos"), Carpeta::nueva("foto"));
        for ruta in ["a.txt", "src/ñandú (1).rs", ".env", "node_modules/x/y.js", "fabrica/b.o", "apartado.log", ".git/config"] {
            pon(&obra, ruta, ruta);
        }
        pon(&obra, "fabrica/CACHEDIR.TAG", "Signature: 8a477f597d28d172789f06886806bc55");
        pon(&obra, ".gitignore", "*.log\n");
        let (almacen, mut sabido) = (Almacen::de(&datos, &obra), Sabido::default());
        let foto = haz(&almacen, &obra, &mut sabido, None).unwrap();
        assert_eq!(rutas(&foto), [".env", ".gitignore", "a.txt", "src/ñandú (1).rs"]);
        assert_eq!(almacen.saca(&foto.hojas["a.txt"]).unwrap(), b"a.txt");
        // Igual que estaba, es la misma; y se guarda y se lee igual.
        let otra = haz(&almacen, &obra, &mut sabido, None).unwrap();
        assert_eq!(guarda(&almacen, &foto.hojas).unwrap(), guarda(&almacen, &otra.hojas).unwrap());
        assert_eq!(saca(&almacen, &guarda(&almacen, &foto.hojas).unwrap()).unwrap(), foto.hojas);
        sabido.guarda(&datos.join("sabido")).unwrap();
        assert_eq!(Sabido::abre(&datos.join("sabido")).0, sabido.0);
    }

    #[test]
    fn lo_que_cambia_mientras_se_hace_la_foto_no_cuenta_como_estaba() {
        let (datos, obra) = (Carpeta::nueva("foto-tarde-datos"), Carpeta::nueva("foto-tarde"));
        pon(&obra, "viejo.txt", "como estaba");
        pon(&obra, "quieto.txt", "quieto");
        let almacen = Almacen::de(&datos, &obra);
        std::thread::sleep(Duration::from_millis(30));
        let desde = SystemTime::now();
        std::thread::sleep(Duration::from_millis(30));
        pon(&obra, "viejo.txt", "ya lo ha tocado");
        pon(&obra, "nuevo.txt", "de después");
        // La primera vez no hay con qué comparar: del que ya estaba no se sabe qué ponía.
        let foto = haz(&almacen, &obra, &mut Sabido::default(), Some(desde)).unwrap();
        assert_eq!((rutas(&foto), foto.dudas.clone()), (vec!["quieto.txt"], vec!["viejo.txt".to_string()]));
        // Habiendo otra de antes, sí.
        let mut sabido = Sabido::default();
        haz(&almacen, &obra, &mut sabido, None).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        let desde = SystemTime::now();
        std::thread::sleep(Duration::from_millis(30));
        pon(&obra, "viejo.txt", "y otra vez");
        let foto = haz(&almacen, &obra, &mut sabido, Some(desde)).unwrap();
        assert_eq!(almacen.saca(&foto.hojas["viejo.txt"]).unwrap(), "ya lo ha tocado".as_bytes());
        // Y la siguiente ya ve lo que pone ahora.
        let foto = haz(&almacen, &obra, &mut sabido, None).unwrap();
        assert_eq!(almacen.saca(&foto.hojas["viejo.txt"]).unwrap(), b"y otra vez");
    }

    #[test]
    fn no_se_pasa_al_otro_lado_de_un_enlace() {
        let (datos, obra, fuera) = (Carpeta::nueva("foto-enlace-datos"), Carpeta::nueva("foto-enlace"), Carpeta::nueva("foto-fuera"));
        pon(&obra, "a.txt", "a");
        pon(&fuera, "suyo.txt", "de otro sitio");
        crate::repo::pruebas::enlaza(&obra.join("acceso"), &fuera);
        let foto = haz(&Almacen::de(&datos, &obra), &obra, &mut Sabido::default(), None).unwrap();
        assert_eq!(rutas(&foto), ["a.txt"]);
    }

    #[test]
    fn lo_que_lleva_claves_se_reconoce() {
        for si in [".env", "sub/.env.local", "claves/servidor.pem", "id_ed25519", "mi-token.txt", "credentials.json"] {
            assert!(es_secreto(si), "{si}");
        }
        assert!(!es_secreto("src/main.rs") && !es_secreto("secretos/leeme.md"));
    }
}
