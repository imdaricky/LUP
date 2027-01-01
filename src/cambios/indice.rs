// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo preparado para el próximo guardado, trozo a trozo (lo que git llama «stage»).
//!
//! Hay tres versiones de cada archivo: la guardada, la preparada y la del disco. Lo que se mira es lo que va de la
//! primera a la última, y de cada trozo hay que saber si está preparado. Se cuenta con las líneas del disco, que son las
//! que se ven, y de ahí se pasa a las de lo preparado. A git no se le pide que busque dónde cae cada cosa: en un archivo
//! con líneas repetidas podría ponerla en otro sitio.

use std::ops::Range;
use std::path::Path;

use super::parche::{Trozo, con, lee};
use crate::idioma::t;
use crate::repo::{self, Estado, Preparado, Tocado, en_bruto, literal};

/// Lo que git tiene apuntado de un archivo: de qué clase es y el número de lo que lleva dentro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ficha {
    modo: String,
    numero: String,
}

impl Ficha {
    /// Un acceso a otro sitio o un proyecto con su git no se pueden leer como un archivo.
    pub fn es_archivo(&self) -> bool {
        self.modo.starts_with("100")
    }

    fn lleva(&self, raiz: &Path) -> anyhow::Result<Vec<u8>> {
        en_bruto(raiz, &["cat-file", "blob", &self.numero], b"")
    }
}

/// La ficha de ese archivo en lo preparado, si está.
pub fn ficha(raiz: &Path, ruta: &str) -> anyhow::Result<Option<Ficha>> {
    lee_ficha(&en_bruto(raiz, &["ls-files", "--stage", "-z", "--", &literal(ruta)], b"")?)
}

/// La que tiene en lo último guardado.
pub fn ficha_guardada(raiz: &Path, ruta: &str) -> anyhow::Result<Option<Ficha>> {
    ficha_en(raiz, "HEAD", ruta)
}

/// La que tenía en ese guardado.
pub fn ficha_en(raiz: &Path, guardado: &str, ruta: &str) -> anyhow::Result<Option<Ficha>> {
    if en_bruto(raiz, &["rev-parse", "--quiet", "--verify", guardado], b"").is_err() {
        return Ok(None);
    }
    // «100644 blob 0ff3bbb», un tabulador y la ruta.
    let dicho = en_bruto(raiz, &["ls-tree", "-z", "--full-tree", guardado, "--", ruta], b"")?;
    let dicho = String::from_utf8_lossy(&dicho);
    let mut partes = dicho.split([' ', '\t']);
    Ok(partes.next().filter(|modo| !modo.is_empty()).zip(partes.nth(1)).map(|(modo, numero)| Ficha {
        modo: modo.into(),
        numero: numero.into(),
    }))
}

fn lee_ficha(dicho: &[u8]) -> anyhow::Result<Option<Ficha>> {
    let dicho = String::from_utf8_lossy(dicho);
    let mut fichas = dicho.split('\0').filter(|ficha| !ficha.is_empty());
    let Some(primera) = fichas.next() else { return Ok(None) };
    let mut partes = primera.split([' ', '\t']);
    let mut parte = || partes.next().unwrap_or_default().to_string();
    let (modo, numero, sitio) = (parte(), parte(), parte());
    anyhow::ensure!(sitio == "0" && fichas.next().is_none(), t!("Aquí chocan dos cambios: hay que arreglarlo antes."));
    Ok(Some(Ficha { modo, numero }))
}

/// Deja apuntada esa ficha, o ninguna. La ruta va por la entrada, que admite cualquier nombre.
pub fn apunta(raiz: &Path, ruta: &str, ficha: Option<&Ficha>) -> anyhow::Result<()> {
    let nada = Ficha { modo: "0".into(), numero: "0".repeat(40) };
    let Ficha { modo, numero } = ficha.unwrap_or(&nada);
    ocupado(en_bruto(raiz, &["update-index", "-z", "--index-info"], format!("{modo} {numero} 0\t{ruta}\0").as_bytes()))
}

/// Deja preparado eso como contenido de un archivo que git ya conoce.
pub fn escribe(raiz: &Path, ruta: &str, de_antes: &Ficha, lleva: &[u8]) -> anyhow::Result<Ficha> {
    let numero = en_bruto(raiz, &["hash-object", "-w", "--stdin"], lleva)?;
    let nueva = Ficha { numero: String::from_utf8_lossy(&numero).trim().to_string(), ..de_antes.clone() };
    apunta(raiz, ruta, Some(&nueva))?;
    Ok(nueva)
}

/// Mientras una IA guarda, git no deja que nadie más toque lo preparado.
fn ocupado(dicho: anyhow::Result<Vec<u8>>) -> anyhow::Result<()> {
    match dicho {
        Err(error) if error.to_string().contains("index.lock") => {
            anyhow::bail!(t!("Git está con otra cosa en esta carpeta. Prueba otra vez en un momento."))
        }
        otro => otro.map(drop),
    }
}

/// Lo que hay preparado de un archivo, para saber qué trozos lo están.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Puesto {
    ficha: Option<Ficha>,
    /// De lo guardado a lo preparado, y de lo preparado al disco. Sin líneas de alrededor.
    hay: Vec<Trozo>,
    faltan: Vec<Trozo>,
}

impl Puesto {
    pub fn de(raiz: &Path, tocado: &Tocado) -> anyhow::Result<Self> {
        let compara = |con: &[&str], rutas: &[String]| {
            let rutas: Vec<&str> = rutas.iter().map(String::as_str).collect();
            let orden = ["diff", "--no-ext-diff", "--no-textconv", "-U0", "--inter-hunk-context=0", "--find-renames=1%"];
            en_bruto(raiz, &[&orden[..], con, &["--"], &rutas].concat(), b"").map(|parche| lee(&parche))
        };
        let suya = [literal(&tocado.ruta)];
        let las_dos: Vec<String> = tocado.antes.iter().map(|antes| literal(antes)).chain(suya.clone()).collect();
        Ok(Self {
            ficha: ficha(raiz, &tocado.ruta)?,
            hay: compara(&["--cached"], &las_dos)?,
            faltan: compara(&[], &suya)?,
        })
    }

    /// Qué líneas de lo preparado son esas del disco. `None`: lo preparado no casa con lo que se ve.
    fn sitio(&self, region: &Range<usize>) -> Option<Range<usize>> {
        let (mut corre, mut crece) = (0isize, 0isize);
        for falta in &self.faltan {
            let cambia = falta.antes.len() as isize - falta.ahora.len() as isize;
            if dentro(&falta.ahora, region) {
                crece += cambia;
            } else if falta.ahora.end <= region.start {
                corre += cambia;
            } else if falta.ahora.start < region.end {
                return None;
            }
        }
        let desde = region.start.checked_add_signed(corre)?;
        Some(desde..desde.checked_add_signed(region.len() as isize + crece)?)
    }

    /// Cuánto hay preparado de un trozo de los que se ven.
    pub fn cuanto(&self, trozo: &Trozo) -> Option<Preparado> {
        let sitio = self.sitio(&trozo.ahora)?;
        self.hay.iter().any(|hay| dentro(&hay.ahora, &sitio)).then(|| {
            let falta = self.faltan.iter().any(|falta| dentro(&falta.ahora, &trozo.ahora));
            if falta { Preparado::Parte } else { Preparado::Todo }
        })
    }

    /// Lo preparado, con ese trozo tal como está en el disco.
    pub fn con(&self, raiz: &Path, trozo: &Trozo) -> anyhow::Result<Vec<u8>> {
        let ficha = self.su_ficha()?;
        self.sitio(&trozo.ahora).ok_or_else(no_casa)?;
        let suyos: Vec<&Trozo> = self.faltan.iter().filter(|falta| dentro(&falta.ahora, &trozo.ahora)).collect();
        con(&ficha.lleva(raiz)?, &suyos).ok_or_else(no_casa)
    }

    /// Lo preparado, con ese trozo como estaba en lo guardado.
    pub fn sin(&self, raiz: &Path, trozo: &Trozo) -> anyhow::Result<Vec<u8>> {
        let sitio = self.sitio(&trozo.ahora).ok_or_else(no_casa)?;
        let suyos: Vec<Trozo> = self.hay.iter().filter(|hay| dentro(&hay.ahora, &sitio)).map(al_reves).collect();
        con(&self.su_ficha()?.lleva(raiz)?, &suyos.iter().collect::<Vec<_>>()).ok_or_else(no_casa)
    }

    /// Lo preparado, con ese trozo como era antes de lo que se mira, que puede no ser lo último guardado.
    pub fn como_antes(&self, raiz: &Path, trozo: &Trozo) -> anyhow::Result<Vec<u8>> {
        let sitio = self.sitio(&trozo.ahora).ok_or_else(no_casa)?;
        super::parche::como_antes(&self.su_ficha()?.lleva(raiz)?, sitio, trozo).ok_or_else(no_casa)
    }

    pub fn su_ficha(&self) -> anyhow::Result<&Ficha> {
        self.ficha.as_ref().filter(|ficha| ficha.es_archivo()).ok_or_else(no_casa)
    }
}

/// Un borrado no tiene líneas: está justo delante de una.
fn dentro(cual: &Range<usize>, region: &Range<usize>) -> bool {
    cual.start >= region.start && cual.end <= region.end
}

/// Lo que iba de una versión a otra, para volver.
fn al_reves(trozo: &Trozo) -> Trozo {
    use crate::motor::herramienta::Signo;
    let lineas = trozo.lineas.iter().cloned().map(|mut linea| {
        linea.signo = match linea.signo {
            Signo::Pone => Signo::Quita,
            Signo::Quita => Signo::Pone,
            igual => igual,
        };
        (linea.antes, linea.ahora) = (linea.ahora, linea.antes);
        linea
    });
    Trozo { antes: trozo.ahora.clone(), ahora: trozo.antes.clone(), donde: String::new(), lineas: lineas.collect() }
}

fn no_casa() -> anyhow::Error {
    anyhow::anyhow!(
        t!("Lo que hay preparado de este archivo no casa con lo que tiene ahora: prepáralo entero, o sácalo entero, y \
         luego elige por trozos."
    ))
}

/// Pone ese trozo en el próximo guardado.
pub fn prepara(raiz: &Path, tocado: &Tocado, trozo: &Trozo) -> anyhow::Result<()> {
    let puesto = Puesto::de(raiz, tocado)?;
    // De uno que git no conoce solo hay un trozo: todo.
    let Some(ficha) = &puesto.ficha else { return prepara_entero(raiz, tocado) };
    let lleva = puesto.con(raiz, trozo)?;
    escribe(raiz, &tocado.ruta, ficha, &lleva).map(drop)
}

/// Lo quita del próximo guardado. En el disco se queda.
pub fn saca(raiz: &Path, tocado: &Tocado, trozo: &Trozo) -> anyhow::Result<()> {
    let puesto = Puesto::de(raiz, tocado)?;
    if tocado.antes.is_none() && ficha_guardada(raiz, &tocado.ruta)?.is_none() {
        return saca_entero(raiz, tocado);
    }
    let lleva = puesto.sin(raiz, trozo)?;
    escribe(raiz, &tocado.ruta, puesto.su_ficha()?, &lleva).map(drop)
}

pub fn prepara_entero(raiz: &Path, tocado: &Tocado) -> anyhow::Result<()> {
    if let Some(pega) = tocado.pega() {
        anyhow::bail!(pega);
    }
    // Un borrado que ya está preparado no lo encontraría.
    if tocado.estado == Estado::Borrado && ficha(raiz, &tocado.ruta)?.is_none() {
        return Ok(());
    }
    ocupado(en_bruto(raiz, &["add", "--all", "--", &literal(&tocado.ruta)], b""))
}

pub fn saca_entero(raiz: &Path, tocado: &Tocado) -> anyhow::Result<()> {
    for ruta in std::iter::once(&tocado.ruta).chain(&tocado.antes) {
        apunta(raiz, ruta, ficha_guardada(raiz, ruta)?.as_ref())?;
    }
    // Con la ficha puesta a mano, git no sabe si el archivo del disco es el mismo: que lo mire.
    repo::orden(raiz, &["update-index", "-q", "--refresh"]).output().ok();
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{Puesto, prepara, prepara_entero, saca, saca_entero};
    use crate::cambios::parche::{Trozo, lee};
    use crate::repo::pruebas::{Carpeta, guarda_todo, pendiente, pon, repo_de_usar_y_tirar, tocado};
    use crate::repo::{self, Estado, Preparado, Tocado, en_bruto};

    fn texto(cambia: &dyn Fn(usize) -> Option<String>) -> String {
        (1..=40).filter_map(cambia).map(|linea| linea + "\n").collect()
    }

    /// Un archivo con las líneas repetidas de dos en dos, para que buscar parecidos no valga, y tres cambios.
    fn con_tres_cambios(nombre: &str, ruta: &str) -> (Carpeta, Tocado) {
        let base = repo_de_usar_y_tirar(nombre);
        let linea = |n: usize| Some(format!("línea {}", n % 2));
        pon(&base, ruta, &texto(&linea));
        guarda_todo(&base, "base");
        pon(&base, ruta, &texto(&|n| match n {
            5 => Some("cinco\ncinco y medio".into()),
            20 => None,
            35 => Some("treinta y cinco".into()),
            n => linea(n),
        }));
        (base, tocado(ruta, Estado::Cambiado))
    }

    fn trozos(base: &Path, tocado: &Tocado) -> Vec<Trozo> {
        lee(&repo::parche(base, tocado).unwrap())
    }

    fn preparado(base: &Path, ruta: &str) -> String {
        String::from_utf8(en_bruto(base, &["cat-file", "blob", &format!(":{ruta}")], b"").unwrap()).unwrap()
    }

    fn cuantos(base: &Path, tocado: &Tocado) -> Vec<Option<Preparado>> {
        let puesto = Puesto::de(base, tocado).unwrap();
        trozos(base, tocado).iter().map(|trozo| puesto.cuanto(trozo)).collect()
    }

    #[test]
    fn se_prepara_un_trozo_y_los_demas_se_quedan() {
        const TODO: Option<Preparado> = Some(Preparado::Todo);
        let (base, archivo) = con_tres_cambios("prepara", "src/ñandú ágil.txt");
        let los_tres = trozos(&base, &archivo);
        assert_eq!(los_tres.len(), 3);
        assert_eq!(cuantos(&base, &archivo), [None; 3]);
        let disco = std::fs::read(base.join(&archivo.ruta)).unwrap();

        prepara(&base, &archivo, &los_tres[1]).unwrap();
        assert_eq!(cuantos(&base, &archivo), [None, TODO, None]);
        assert_eq!(preparado(&base, &archivo.ruta).lines().count(), 39);
        prepara(&base, &archivo, &los_tres[0]).unwrap();
        assert_eq!(cuantos(&base, &archivo), [TODO, TODO, None]);
        // Los dos cambian cuántas líneas hay: el tercero tiene que caer en su sitio igual.
        prepara(&base, &archivo, &los_tres[2]).unwrap();
        assert_eq!(cuantos(&base, &archivo), [TODO; 3]);
        assert_eq!(preparado(&base, &archivo.ruta).as_bytes(), disco);
        assert_eq!(pendiente(&base), [format!("M  {}", archivo.ruta)]);

        saca(&base, &archivo, &los_tres[0]).unwrap();
        assert_eq!(cuantos(&base, &archivo), [None, TODO, TODO]);
        saca(&base, &archivo, &los_tres[2]).unwrap();
        saca(&base, &archivo, &los_tres[1]).unwrap();
        assert_eq!(cuantos(&base, &archivo), [None; 3]);
        assert_eq!(pendiente(&base), [format!(" M {}", archivo.ruta)]);
        assert_eq!(std::fs::read(base.join(&archivo.ruta)).unwrap(), disco, "el archivo no se toca");
    }

    #[test]
    fn si_se_sigue_cambiando_el_trozo_queda_a_medias() {
        let (base, archivo) = con_tres_cambios("a-medias-trozo", "a.txt");
        prepara(&base, &archivo, &trozos(&base, &archivo)[0]).unwrap();
        let mas = std::fs::read_to_string(base.join("a.txt")).unwrap().replace("cinco y medio", "cinco y tres cuartos");
        pon(&base, "a.txt", &mas);
        assert_eq!(cuantos(&base, &archivo), [Some(Preparado::Parte), None, None]);
        // Preparar otra vez lo pone al día, y sacar lo saca entero.
        prepara(&base, &archivo, &trozos(&base, &archivo)[0]).unwrap();
        assert_eq!(cuantos(&base, &archivo)[0], Some(Preparado::Todo));
        assert!(preparado(&base, "a.txt").contains("tres cuartos"));
        saca(&base, &archivo, &trozos(&base, &archivo)[0]).unwrap();
        assert_eq!(pendiente(&base), [" M a.txt"]);
    }

    #[test]
    fn lo_nuevo_y_lo_borrado_van_enteros() {
        let base = repo_de_usar_y_tirar("enteros");
        // Sin nada guardado todavía, también.
        pon(&base, "primero.txt", "uno\r\ndos");
        let primero = tocado("primero.txt", Estado::Nuevo);
        prepara(&base, &primero, &trozos(&base, &primero)[0]).unwrap();
        assert_eq!((pendiente(&base), preparado(&base, "primero.txt")), (vec!["A  primero.txt".into()], "uno\r\ndos".into()));
        saca(&base, &primero, &trozos(&base, &primero)[0]).unwrap();
        assert_eq!(pendiente(&base), ["?? primero.txt"]);
        guarda_todo(&base, "base");

        std::fs::remove_file(base.join("primero.txt")).unwrap();
        let borrado = tocado("primero.txt", Estado::Borrado);
        prepara_entero(&base, &borrado).unwrap();
        assert_eq!(pendiente(&base), ["D  primero.txt"]);
        prepara_entero(&base, &borrado).unwrap();
        saca_entero(&base, &borrado).unwrap();
        assert_eq!(pendiente(&base), [" D primero.txt"]);
    }

    #[test]
    fn uno_que_ha_cambiado_de_nombre_tambien_va_por_trozos() {
        let (base, _) = con_tres_cambios("nombre-trozos", "viejo.txt");
        let ahora = std::fs::read_to_string(base.join("viejo.txt")).unwrap();
        en_bruto(&base, &["checkout", "--quiet", "--", "viejo.txt"], b"").unwrap();
        en_bruto(&base, &["mv", "viejo.txt", "nuevo.txt"], b"").unwrap();
        pon(&base, "nuevo.txt", &ahora);
        let archivo = Tocado { ruta: "nuevo.txt".into(), estado: Estado::Movido, antes: Some("viejo.txt".into()) };
        assert_eq!(repo::mira(&base).unwrap().tocados, [archivo.clone()]);
        let los_tres = trozos(&base, &archivo);
        prepara(&base, &archivo, &los_tres[2]).unwrap();
        assert_eq!(cuantos(&base, &archivo), [None, None, Some(Preparado::Todo)]);
        saca(&base, &archivo, &los_tres[2]).unwrap();
        assert_eq!(cuantos(&base, &archivo), [None; 3]);
        saca_entero(&base, &archivo).unwrap();
        assert_eq!(pendiente(&base), [" D viejo.txt", "?? nuevo.txt"]);
    }

    /// Lo preparado tiene algo que no está ni en lo guardado ni en el disco, justo entre dos trozos.
    #[test]
    fn si_lo_preparado_no_casa_no_se_toca() {
        let (base, archivo) = con_tres_cambios("no-casa", "a.txt");
        let disco = std::fs::read_to_string(base.join("a.txt")).unwrap();
        let mut lineas: Vec<&str> = disco.lines().collect();
        lineas.splice(6..12, ["otra cosa"]);
        pon(&base, "a.txt", &(lineas.join("\n") + "\n"));
        prepara_entero(&base, &archivo).unwrap();
        pon(&base, "a.txt", &disco);
        let antes = preparado(&base, "a.txt");
        let primero = &trozos(&base, &archivo)[0];
        assert!(prepara(&base, &archivo, primero).unwrap_err().to_string().contains("no casa"));
        assert!(saca(&base, &archivo, primero).unwrap_err().to_string().contains("no casa"));
        assert_eq!(preparado(&base, "a.txt"), antes);
    }

    #[test]
    fn con_los_finales_que_cambia_git_se_prepara_lo_mismo_que_guardaria_el() {
        let (base, archivo) = con_tres_cambios("autocrlf", "a.txt");
        en_bruto(&base, &["config", "core.autocrlf", "true"], b"").unwrap();
        let disco = std::fs::read_to_string(base.join("a.txt")).unwrap().replace('\n', "\r\n");
        pon(&base, "a.txt", &disco);
        let los_tres = trozos(&base, &archivo);
        assert_eq!(los_tres.len(), 3);
        for trozo in &los_tres {
            prepara(&base, &archivo, trozo).unwrap();
        }
        let a_mano = preparado(&base, "a.txt");
        prepara_entero(&base, &archivo).unwrap();
        assert_eq!(a_mano, preparado(&base, "a.txt"));
        assert!(!a_mano.contains('\r'));
    }

    #[test]
    fn si_git_esta_ocupado_se_dice() {
        let (base, archivo) = con_tres_cambios("ocupado", "a.txt");
        std::fs::write(base.join(".git/index.lock"), "").unwrap();
        for dicho in [prepara(&base, &archivo, &trozos(&base, &archivo)[0]), prepara_entero(&base, &archivo)] {
            assert!(dicho.unwrap_err().to_string().contains("Git está con otra cosa"));
        }
    }
}
