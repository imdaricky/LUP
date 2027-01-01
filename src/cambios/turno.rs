// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que ha cambiado una IA desde que se le escribió por última vez.
//!
//! Se juntan dos maneras de saberlo, porque ninguna basta. Al empezar se hace un retrato de la carpeta, que después dice
//! qué ha cambiado de verdad, también con una orden, pero no quién. Y sus pasos de editar dicen qué archivos ha tocado
//! ella, pero no lo que hace con órdenes. Con las dos: lo que cambia y consta que es suyo, y aparte, lo que ha cambiado
//! mientras tanto sin que conste.

use std::path::{Path, PathBuf};

use gpui_kit::{App, BorrowAppContext as _, Global};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::copias::{self, Comparada, Grande, Retrato};
use crate::guardado::{Lectura, escribe_json, lee_json};
use crate::idioma::t;
use crate::motor::Suceso;
use crate::motor::herramienta::{self, Clase};
use crate::motor::{Aparte, texto};
use crate::piezas::ahora;
use crate::repo::{self, Tocado};

/// Desde que se le escribe a una IA hasta que acaba.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Turno {
    pub hilo: u64,
    /// La carpeta en la que trabaja, y la de arriba del repositorio.
    pub carpeta: PathBuf,
    pub raiz: Option<PathBuf>,
    /// Ya se ha hecho el retrato de cómo estaba todo, o se ha visto que no se puede.
    #[serde(skip, default = "ya")]
    pub listo: bool,
    /// El retrato, si se ha podido hacer.
    foto: Option<String>,
    grandes: Vec<Grande>,
    /// Los archivos que dice que cambia, con la ruta entera y «/».
    tocados: Vec<String>,
    pub empezo: u64,
    pub acabo: Option<u64>,
    /// Cuando se acabó el retrato ya se había puesto. Si había tocado algún archivo, el retrato no vale y no se guarda; si
    /// solo había lanzado una orden, se guarda, pero puede faltar lo que cambiara con ella.
    pub tarde: bool,
    /// Ha lanzado órdenes, y no se sabe qué hacen.
    pub ordenes: bool,
}

/// Los que se leen del disco no están a medias.
fn ya() -> bool {
    true
}

/// Los últimos de cada chat. Van en su propio archivo, que se puede perder sin que pase nada.
#[derive(Default)]
pub struct Turnos {
    archivo: PathBuf,
    turnos: Vec<Turno>,
}

impl Global for Turnos {}

/// Los de chats que no se tocan desde hace mucho no sirven: git ya habrá limpiado su retrato.
const CUANTOS: usize = 60;

/// Con «/» y sin mirar las mayúsculas, que para Windows es lo mismo.
fn para_comparar(ruta: &str) -> String {
    ruta.replace('\\', "/").to_lowercase()
}

/// Lo que ha cambiado en un turno, para decirlo en una línea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cuenta {
    archivos: usize,
    /// Las líneas que pone y quita. `None`: no se guardó cómo estaba.
    lineas: Option<(usize, usize)>,
    /// Los que han cambiado mientras tanto sin que conste quién.
    otros: usize,
}

impl Cuenta {
    pub fn en_corto(&self) -> String {
        let lineas = self.lineas.filter(|lineas| *lineas != (0, 0));
        let lineas = lineas.map_or(String::new(), |(pone, quita)| format!(", +{pone} −{quita}"));
        match (self.archivos, self.otros) {
            (0, otros) => t!("Mientras tanto {}{lineas}", if otros == 1 { t!("ha cambiado 1 archivo").into() } else { t!("han cambiado {otros} archivos") }),
            (suyos, 0) => format!("{}{lineas}", super::archivos(suyos)),
            (suyos, otros) => t!("{}{lineas}, y {otros} más sin que conste quién", super::archivos(suyos)),
        }
    }
}

impl Turno {
    /// Los archivos que dice que ha cambiado, con la ruta entera y «/».
    pub fn tocados(&self) -> &[String] {
        &self.tocados
    }

    /// Cuánto ha cambiado. `None`: nada, o no se sabe.
    pub fn cuenta(&self) -> Option<Cuenta> {
        let con_retrato = self.compara();
        let comparada = match &con_retrato {
            Some(comparada) => comparada.clone(),
            None => copias::desde(self.raiz.as_ref()?, "HEAD").ok()?,
        };
        let (suyos, otros): (Vec<_>, Vec<_>) = comparada.foto.tocados.iter().partition(|tocado| self.es_suyo(tocado));
        // Sin órdenes de por medio, lo demás no ha podido ser ella. Y sin retrato, puede ser de hace días.
        let otros = if self.ordenes && con_retrato.is_some() { otros } else { vec![] };
        let de_quien = if suyos.is_empty() { &otros } else { &suyos };
        let lineas = de_quien.iter().filter_map(|tocado| comparada.cuentas.get(&tocado.ruta));
        let lineas = lineas.fold((0, 0), |(pone, quita), (p, q)| (pone + p, quita + q));
        let hay = !suyos.is_empty() || !otros.is_empty();
        hay.then(|| Cuenta { archivos: suyos.len(), lineas: con_retrato.is_some().then_some(lineas), otros: otros.len() })
    }

    /// Los archivos que nombra un paso suyo. Un cambio de nombre son dos.
    fn apunta(&mut self, nombre: &str, entrada: &Value) {
        self.ordenes |= herramienta::describe(nombre, entrada).clase == Clase::Orden;
        let cuaderno = Some(texto(entrada, "notebook_path").to_string()).filter(|_| nombre == "NotebookEdit");
        let rutas = herramienta::cambios(nombre, entrada).into_iter().map(|cambio| cambio.ruta).chain(cuaderno);
        for ruta in rutas.flat_map(|ruta| ruta.split(" → ").map(String::from).collect::<Vec<_>>()) {
            let entera = self.carpeta.join(ruta).to_string_lossy().replace('\\', "/");
            if !ruta_vacia(&entera, &self.carpeta) && !self.tocados.contains(&entera) {
                self.tocados.push(entera);
            }
        }
    }

    /// Consta que este archivo lo ha tocado ella.
    pub fn es_suyo(&self, tocado: &Tocado) -> bool {
        let Some(raiz) = &self.raiz else { return false };
        let rutas = std::iter::once(&tocado.ruta).chain(&tocado.antes);
        let rutas: Vec<String> = rutas.map(|ruta| para_comparar(&raiz.join(ruta).to_string_lossy())).collect();
        self.tocados.iter().any(|suyo| rutas.contains(&para_comparar(suyo)))
    }

    /// Los que dice haber tocado y no salen entre estos: los ha dejado igual, git no los sigue o están en otro sitio.
    pub fn no_salen(&self, tocados: &[Tocado]) -> Vec<String> {
        let raiz = self.raiz.as_deref().unwrap_or(&self.carpeta);
        let salen: Vec<String> = tocados
            .iter()
            .flat_map(|tocado| std::iter::once(&tocado.ruta).chain(&tocado.antes))
            .map(|ruta| para_comparar(&raiz.join(ruta).to_string_lossy()))
            .collect();
        let faltan = self.tocados.iter().filter(|suyo| !salen.contains(&para_comparar(suyo)));
        faltan.map(|suyo| crate::piezas::ruta_corta(suyo, raiz)).collect()
    }

    /// El guardado suelto en el que está el retrato.
    pub fn foto(&self) -> Option<&str> {
        self.foto.as_deref()
    }

    /// Lo que ha cambiado desde el retrato. `None`: no lo hay, o git ya lo ha limpiado.
    pub fn compara(&self) -> Option<Comparada> {
        let (raiz, foto) = (self.raiz.as_ref()?, self.foto.as_ref()?);
        let mut comparada = copias::desde(raiz, foto).ok()?;
        // Los grandes no están en el retrato: todos parecerían nuevos, y quitar uno se llevaría el que ya había.
        let es_grande = |ruta: &str| self.grandes.iter().any(|grande| grande.ruta == ruta);
        comparada.foto.tocados.retain(|tocado| !es_grande(&tocado.ruta));
        comparada.cuentas.retain(|ruta, _| !es_grande(ruta));
        let cambiados = self.grandes.iter().filter(|grande| !grande.sigue_igual(raiz));
        comparada.sin_leer.extend(cambiados.map(|grande| grande.ruta.clone()));
        Some(comparada)
    }

    /// Por lo que se nota que ha pasado algo que cambia lo que se ve.
    pub fn por_donde_va(&self) -> (u64, bool, usize, Option<u64>) {
        (self.empezo, self.listo, self.tocados.len(), self.acabo)
    }

    fn retratado(&mut self, raiz: PathBuf, retrato: Option<Retrato>) {
        (self.raiz, self.listo) = (Some(raiz), true);
        self.tarde = retrato.is_some() && (self.ordenes || !self.tocados.is_empty());
        if let Some(Retrato { guardado, grandes }) = retrato.filter(|_| self.tocados.is_empty()) {
            (self.foto, self.grandes) = (Some(guardado), grandes);
        }
    }
}

fn ruta_vacia(entera: &str, carpeta: &Path) -> bool {
    para_comparar(entera).trim_end_matches('/') == para_comparar(&carpeta.to_string_lossy()).trim_end_matches('/')
}

impl Turnos {
    pub fn abre(sitio: &Path) -> Self {
        let archivo = sitio.join("turnos.json");
        // Si no se entiende, se empieza de nuevo: solo se pierde qué hizo cada una la última vez.
        let mut turnos: Vec<Turno> = match lee_json(&archivo) {
            Lectura::Bien(turnos) => turnos,
            _ => vec![],
        };
        // Al cerrarse Lup a mitad de uno, ahí se acabó.
        turnos.iter_mut().for_each(|turno| turno.acabo = turno.acabo.or(Some(turno.empezo)));
        Self { archivo, turnos }
    }

    pub fn del(hilo: u64, cx: &App) -> Option<&Turno> {
        cx.try_global::<Self>()?.turnos.iter().find(|turno| turno.hilo == hilo)
    }

    /// Los de un repositorio, el último delante.
    pub fn de(raiz: &Path, cx: &App) -> Vec<Turno> {
        let todos = cx.try_global::<Self>().map_or(&[][..], |este| &este.turnos);
        let suyo = |turno: &&Turno| turno.raiz.as_deref() == Some(raiz);
        let mut suyos: Vec<Turno> = todos.iter().filter(suyo).cloned().collect();
        suyos.sort_by_key(|turno| std::cmp::Reverse(turno.empezo));
        suyos
    }

    /// Se le acaba de escribir. El retrato va aparte: el mensaje sale sin esperarlo.
    pub fn empieza(hilo: u64, carpeta: PathBuf, cx: &mut App) {
        let empezo = ahora();
        cx.default_global::<Self>();
        cx.update_global::<Self, _>(|este, _| {
            let el_de_antes = este.turnos.extract_if(.., |turno| turno.hilo == hilo).last();
            // La carpeta de arriba es la misma, y así se sabe de qué repositorio es sin esperar.
            let raiz = el_de_antes.filter(|turno| turno.carpeta == carpeta).and_then(|turno| turno.raiz);
            este.turnos.push(Turno { hilo, carpeta: carpeta.clone(), raiz, empezo, ..Turno::default() });
            let sobran = este.turnos.len().saturating_sub(CUANTOS);
            este.turnos.drain(..sobran);
        });
        let retrata = cx.background_executor().spawn(async move {
            let raiz = repo::raiz(&carpeta).ok()?;
            let retrato = copias::retrata(&raiz).ok();
            Some((raiz, retrato))
        });
        cx.spawn(async move |cx| {
            let retratado = retrata.await;
            cx.update(|cx| {
                Self::cambia(hilo, cx, |turno| match retratado {
                    _ if turno.empezo != empezo || turno.listo => {}
                    Some((raiz, retrato)) => turno.retratado(raiz, retrato),
                    None => turno.listo = true,
                });
                Self::guarda(cx);
            });
        })
        .detach();
    }

    /// Lo que va haciendo ella, o alguien a quien se lo ha encargado.
    pub fn hace(hilo: u64, suceso: &Suceso, cx: &mut App) {
        let hecho = match suceso {
            Suceso::Aparte { que: Aparte::Hace(suceso), .. } => suceso,
            otro => otro,
        };
        if let Suceso::Herramienta { nombre, entrada, .. } = hecho {
            Self::cambia(hilo, cx, |turno| turno.apunta(nombre, entrada));
        }
    }

    pub fn acaba(hilo: u64, cx: &mut App) {
        Self::cambia(hilo, cx, |turno| turno.acabo = Some(ahora()));
        Self::guarda(cx);
    }

    fn cambia(hilo: u64, cx: &mut App, haz: impl FnOnce(&mut Turno)) {
        if cx.has_global::<Self>() {
            cx.update_global::<Self, _>(|este, _| {
                if let Some(turno) = este.turnos.iter_mut().find(|turno| turno.hilo == hilo) {
                    haz(turno);
                }
            });
        }
    }

    fn guarda(cx: &mut App) {
        let Some(este) = cx.try_global::<Self>().filter(|este| !este.archivo.as_os_str().is_empty()) else { return };
        let (archivo, turnos) = (este.archivo.clone(), este.turnos.clone());
        cx.background_executor().spawn(async move { escribe_json(&archivo, &turnos).ok() }).detach();
    }
}

#[cfg(test)]
mod pruebas {
    use std::path::PathBuf;

    use serde_json::json;

    use super::Turno;
    use crate::copias::retrata;
    use crate::repo::pruebas::{guarda_todo, pon, repo_de_usar_y_tirar, tocado};
    use crate::repo::{Estado, Tocado};

    fn turno(raiz: &str) -> Turno {
        Turno { hilo: 1, carpeta: PathBuf::from(raiz), raiz: Some(PathBuf::from(raiz)), ..Turno::default() }
    }

    #[test]
    fn se_apunta_lo_que_dicen_sus_pasos() {
        let mut turno = turno(r"C:\pan");
        turno.apunta("Read", &json!({"file_path": r"C:\pan\leido.js"}));
        turno.apunta("Edit", &json!({"file_path": r"C:\pan\src\Uno.js", "old_string": "a", "new_string": "b"}));
        turno.apunta("Write", &json!({"file_path": "dos.js", "content": "x"}));
        turno.apunta("Edit", &json!({"archivos": [{"ruta": "tres.js", "a": "cuatro.js", "clase": "cambia", "parche": ""}]}));
        assert!(!turno.ordenes);
        turno.apunta("Bash", &json!({"command": "sed -i s/a/b/ cinco.js"}));
        assert!(turno.ordenes);
        assert!(turno.es_suyo(&tocado("src/uno.js", Estado::Cambiado)), "sin mirar las mayúsculas");
        assert!(turno.es_suyo(&tocado("dos.js", Estado::Nuevo)));
        let movido = Tocado { ruta: "cuatro.js".into(), estado: Estado::Movido, antes: Some("tres.js".into()) };
        assert!(turno.es_suyo(&movido));
        assert!(!turno.es_suyo(&tocado("cinco.js", Estado::Cambiado)) && !turno.es_suyo(&tocado("leido.js", Estado::Cambiado)));
        assert_eq!(turno.no_salen(&[movido, tocado("dos.js", Estado::Nuevo)]), ["src/Uno.js"]);
    }

    #[test]
    fn desde_el_retrato_sale_lo_suyo_y_lo_que_no_consta() {
        let base = repo_de_usar_y_tirar("turno");
        pon(&base, "a.txt", "a\n");
        guarda_todo(&base, "base");
        pon(&base, "mío.txt", "de antes\n");
        let mut turno = turno(&base.to_string_lossy());
        assert!(turno.compara().is_none(), "sin retrato no se sabe");
        turno.retratado(base.to_path_buf(), Some(retrata(&base).unwrap()));
        assert!(turno.foto().is_some() && !turno.tarde);
        turno.apunta("Write", &json!({"file_path": base.join("a.txt").to_string_lossy(), "content": "b\n"}));
        pon(&base, "a.txt", "b\n");
        pon(&base, "con una orden.txt", "x\n");
        let tocados = turno.compara().unwrap().foto.tocados;
        let vistos: Vec<(&str, bool)> = tocados.iter().map(|uno| (uno.ruta.as_str(), turno.es_suyo(uno))).collect();
        assert_eq!(vistos, [("a.txt", true), ("con una orden.txt", false)]);
        // Sin órdenes, lo otro no ha podido ser ella.
        assert_eq!(turno.cuenta().unwrap().en_corto(), "1 archivo, +1 −1");
        turno.apunta("Bash", &json!({"command": "echo x > 'con una orden.txt'"}));
        assert_eq!(turno.cuenta().unwrap().en_corto(), "1 archivo, +1 −1, y 1 más sin que conste quién");
        turno.tocados.clear();
        assert_eq!(turno.cuenta().unwrap().en_corto(), "Mientras tanto han cambiado 2 archivos, +2 −1");
        turno.foto = None;
        assert_eq!(turno.cuenta(), None, "sin retrato no se le echa la culpa de lo que ya estaba");
    }

    #[test]
    fn si_el_retrato_llega_tarde_se_sabe() {
        let mut turno = turno(r"C:\pan");
        let retrato = || Some(crate::copias::Retrato { guardado: "0f".into(), grandes: vec![] });
        let raiz = || PathBuf::from(r"C:\pan");
        turno.apunta("Bash", &json!({"command": "npm test"}));
        turno.retratado(raiz(), None);
        assert!(!turno.tarde && turno.foto().is_none(), "sin retrato no hay ni pronto ni tarde");
        turno.retratado(raiz(), retrato());
        assert!(turno.tarde && turno.foto().is_some(), "con solo una orden, lo más seguro es que valga");
        let mut otro = super::Turno { foto: None, ..turno };
        otro.apunta("Write", &json!({"file_path": "a", "content": "x"}));
        otro.retratado(raiz(), retrato());
        assert!(otro.tarde && otro.foto().is_none(), "ese retrato ya tiene dentro lo que ha cambiado");
    }
}
