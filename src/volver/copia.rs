//! La copia de cómo estaban los archivos justo antes de volver atrás. Es lo que deja deshacerlo, y de donde salen los
//! que la persona ha pedido que se queden como están.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::guardado::{escribe_json, insiste};
use crate::piezas::ahora;

/// Lo que se guardan. Una que se deshace, o que ya nadie va a deshacer, no hace falta más.
const UN_MES: Duration = Duration::from_secs(30 * 86_400);
const INDICE: &str = "indice.json";
/// Lo hablado, si la IA no lo guarda ella: va en la misma carpeta.
pub const HABLADO: &str = "hablado.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Copia {
    #[serde(skip)]
    carpeta: PathBuf,
    archivos: Vec<Copiado>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Copiado {
    ruta: PathBuf,
    /// Cómo se llama aquí dentro. Sin nombre, es que no estaba.
    antes: Option<String>,
    /// Cómo quedó al volver: si luego ha cambiado, al deshacer no se pisa.
    despues: Option<String>,
}

/// Un archivo, cómo estaba y cómo ha quedado. Sin nada, es que no está.
pub type Cambiado = (PathBuf, Option<Vec<u8>>, Option<Vec<u8>>);

/// Cómo ha ido al deshacer.
#[derive(Debug, Default, PartialEq)]
pub struct Deshecho {
    pub archivos: usize,
    /// Los que han cambiado después de volver: se quedan como están.
    pub tocados: Vec<PathBuf>,
    /// Los que Windows no ha dejado escribir.
    pub no: Vec<PathBuf>,
}

impl Copia {
    /// Guarda cómo está ahora cada uno. O todos o ninguno: si uno falla, no se puede seguir.
    pub fn haz(carpeta: PathBuf, rutas: &[PathBuf]) -> anyhow::Result<Self> {
        fs::create_dir_all(&carpeta)?;
        let archivos: io::Result<Vec<Copiado>> = rutas
            .iter()
            .enumerate()
            .map(|(ix, ruta)| {
                let nombre = format!("{ix}-antes");
                let habia = lee(ruta)?;
                if let Some(habia) = &habia {
                    fs::write(carpeta.join(&nombre), habia)?;
                }
                Ok(Copiado { ruta: ruta.clone(), antes: habia.map(|_| nombre), despues: None })
            })
            .collect();
        let copia = Self { carpeta, archivos: archivos? };
        copia.apunta()?;
        Ok(copia)
    }

    pub fn abre(carpeta: &Path) -> Option<Self> {
        let copia: Self = serde_json::from_slice(&fs::read(carpeta.join(INDICE)).ok()?).ok()?;
        Some(Self { carpeta: carpeta.into(), ..copia })
    }

    pub fn carpeta(&self) -> &Path {
        &self.carpeta
    }

    fn apunta(&self) -> anyhow::Result<()> {
        escribe_json(&self.carpeta.join(INDICE), self)
    }

    fn dentro(&self, nombre: &Option<String>) -> io::Result<Option<Vec<u8>>> {
        nombre.as_ref().map(|nombre| fs::read(self.carpeta.join(nombre))).transpose()
    }

    /// Si ese archivo sigue como quedó al volver. Nada, si no es de los que volvieron.
    pub fn sigue_igual(&self, ruta: &Path) -> Option<bool> {
        let suyo = self.archivos.iter().find(|uno| uno.ruta == ruta)?;
        Some(matches!((lee(ruta), self.dentro(&suyo.despues)), (Ok(hay), Ok(quedo)) if hay == quedo))
    }

    /// Deja ese archivo como estaba.
    pub fn repone(&self, ruta: &Path) -> io::Result<()> {
        let Some(suyo) = self.archivos.iter().find(|uno| uno.ruta == ruta) else { return Ok(()) };
        deja(ruta, self.dentro(&suyo.antes)?.as_deref())
    }

    /// Ya han vuelto esos: se apunta cómo han quedado. De los demás no hay nada que deshacer.
    pub fn han_vuelto(&mut self, rutas: &[PathBuf]) -> anyhow::Result<()> {
        self.archivos.retain(|uno| rutas.contains(&uno.ruta));
        for (ix, uno) in self.archivos.iter_mut().enumerate() {
            let nombre = format!("{ix}-despues");
            uno.despues = match lee(&uno.ruta)? {
                Some(queda) => {
                    fs::write(self.carpeta.join(&nombre), queda)?;
                    Some(nombre)
                }
                None => None,
            };
        }
        self.apunta()
    }

    /// Lo que cambió al volver: cómo estaba cada uno y cómo quedó.
    pub fn lo_vuelto(&self) -> Vec<Cambiado> {
        let suyos = self.archivos.iter().filter_map(|uno| {
            Some((uno.ruta.clone(), self.dentro(&uno.antes).ok()?, self.dentro(&uno.despues).ok()?))
        });
        suyos.collect()
    }

    /// Los devuelve a como estaban antes de volver, menos los que hayan cambiado desde entonces.
    pub fn deshace(&self) -> Deshecho {
        let mut fin = Deshecho::default();
        for uno in &self.archivos {
            if self.sigue_igual(&uno.ruta) != Some(true) {
                fin.tocados.push(uno.ruta.clone());
            } else if self.dentro(&uno.antes).and_then(|habia| deja(&uno.ruta, habia.as_deref())).is_ok() {
                fin.archivos += 1;
            } else {
                fin.no.push(uno.ruta.clone());
            }
        }
        fin
    }
}

/// Nada, si no está.
pub fn lee(ruta: &Path) -> io::Result<Option<Vec<u8>>> {
    match insiste(5, || fs::read(ruta)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Lo deja así. Sin nada, lo quita.
pub fn deja(ruta: &Path, como: Option<&[u8]>) -> io::Result<()> {
    match como {
        Some(como) => {
            if let Some(carpeta) = ruta.parent() {
                fs::create_dir_all(carpeta)?;
            }
            insiste(10, || fs::write(ruta, como))
        }
        None if ruta.exists() => insiste(10, || fs::remove_file(ruta)),
        None => Ok(()),
    }
}

/// Dónde guardar la próxima, dentro de lo de Lup. Quita las suyas que tengan más de un mes.
pub fn sitio_para(sitio: &Path, hilo: u64) -> PathBuf {
    let todas = sitio.join("vueltas");
    for una in fs::read_dir(&todas).into_iter().flatten().flatten() {
        let vieja = una.metadata().and_then(|datos| datos.modified()).is_ok_and(|cuando| {
            SystemTime::now().duration_since(cuando).is_ok_and(|hace| hace > UN_MES)
        });
        // Solo lo que tiene pinta de ser suyo.
        if vieja && [INDICE, HABLADO].iter().any(|suyo| una.path().join(suyo).is_file()) {
            fs::remove_dir_all(una.path()).ok();
        }
    }
    let cuando = ahora();
    (0..).map(|otra| todas.join(format!("{hilo}-{}", cuando + otra))).find(|una| !una.exists()).unwrap_or(todas)
}

#[cfg(test)]
mod pruebas {
    use super::super::antes::pruebas::Casa;
    use super::*;

    #[test]
    fn al_deshacer_todo_queda_como_estaba() {
        let casa = Casa::nueva("copia");
        let [carta, nuevo, borrado, fuera] = ["carta.md", "sub/nuevo.rs", "borrado.txt", "fuera.txt"].map(|uno| casa.sitio().join(uno));
        let pon = |ruta: &Path, dice: &str| deja(ruta, Some(dice.as_bytes())).unwrap();
        let dice = |ruta: &Path| lee(ruta).unwrap().map(|bytes| String::from_utf8(bytes).unwrap());
        for (ruta, que) in [(&carta, "uno\r\ndos"), (&nuevo, "nuevo"), (&fuera, "a mano")] {
            pon(ruta, que);
        }
        let todos = [&carta, &nuevo, &borrado, &fuera].map(Clone::clone);
        let mut copia = Copia::haz(sitio_para(casa.sitio(), 7), &todos).unwrap();
        // Vuelve: uno cambia, otro se quita, otro aparece, y el de la persona se repone.
        pon(&carta, "uno");
        deja(&nuevo, None).unwrap();
        pon(&borrado, "estaba");
        pon(&fuera, "pisado");
        copia.repone(&fuera).unwrap();
        assert_eq!(dice(&fuera).as_deref(), Some("a mano"));
        copia.han_vuelto(&todos[..3]).unwrap();
        // Lo que ha cambiado después de volver no se pisa.
        pon(&fuera, "otra cosa");
        let abierta = Copia::abre(copia.carpeta()).unwrap();
        assert_eq!(abierta, copia);
        let quedo = |ruta: &PathBuf| copia.lo_vuelto().into_iter().find(|uno| uno.0 == *ruta).map(|uno| (uno.1, uno.2));
        assert_eq!(quedo(&nuevo), Some((Some(b"nuevo".to_vec()), None)));
        assert_eq!(quedo(&borrado), Some((None, Some(b"estaba".to_vec()))));
        assert_eq!([&carta, &borrado, &fuera].map(|uno| abierta.sigue_igual(uno)), [Some(true), Some(true), None]);
        assert_eq!(abierta.deshace(), Deshecho { archivos: 3, ..Deshecho::default() });
        assert_eq!([&carta, &nuevo, &borrado, &fuera].map(|uno| dice(uno)), [
            Some("uno\r\ndos".to_string()), Some("nuevo".into()), None, Some("otra cosa".into()),
        ]);
    }

    #[test]
    fn lo_que_ha_cambiado_despues_de_volver_no_se_pisa() {
        let casa = Casa::nueva("copia-tocada");
        let carta = casa.sitio().join("carta.md");
        fs::write(&carta, "antes").unwrap();
        let mut copia = Copia::haz(sitio_para(casa.sitio(), 7), std::slice::from_ref(&carta)).unwrap();
        fs::write(&carta, "vuelto").unwrap();
        copia.han_vuelto(std::slice::from_ref(&carta)).unwrap();
        fs::write(&carta, "la persona ha seguido").unwrap();
        assert_eq!(copia.deshace(), Deshecho { tocados: vec![carta.clone()], ..Deshecho::default() });
        assert_eq!(fs::read_to_string(&carta).unwrap(), "la persona ha seguido");
        // La siguiente no va encima de esta.
        assert_ne!(sitio_para(casa.sitio(), 7), copia.carpeta());
    }

    #[test]
    fn si_uno_no_se_puede_copiar_no_hay_copia() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let casa = Casa::nueva("copia-cogida");
        let carta = casa.sitio().join("carta.md");
        fs::write(&carta, "antes").unwrap();
        let _cogida = fs::File::options().read(true).share_mode(0).open(&carta).unwrap();
        assert!(Copia::haz(sitio_para(casa.sitio(), 7), &[carta]).is_err());
    }
}
