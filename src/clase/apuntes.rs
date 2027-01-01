// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se va apuntando en clase: cada orden del terminal con su hora y su resultado, lo que se guarda de lo que
//! dice el profe y las soluciones que se piden. Un archivo por día, en la carpeta de Mr. Lup, y no sale de ahí.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use gpui_kit::{App, Global, UpdateGlobal as _};
use serde::{Deserialize, Serialize};

use super::dia::{Dia, hora};
use super::tapa::tapa;
use super::{Clase, Sitio};
use crate::edicion;
use crate::guardado;

/// De una salida larga se guarda el principio y el final.
const DEL_PRINCIPIO: usize = 120;
const DEL_FINAL: usize = 60;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Que {
    /// Una orden del terminal y lo que salió.
    #[default]
    Orden,
    /// Algo que explicó el profe.
    Explicacion,
    /// Una solución que se pidió.
    Solucion,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Apunte {
    /// El que hace en su día.
    pub id: u64,
    pub que: Que,
    pub hora: String,
    #[serde(deserialize_with = "guardado::si_se_conoce")]
    pub sitio: Option<Sitio>,
    /// En qué máquina: lo que se veía delante de la orden.
    pub en: String,
    pub orden: String,
    pub sale: String,
    /// Va a la nota y, si es una orden, al repaso.
    pub marcado: bool,
}

/// Los de un día. Cada cambio se añade al final del archivo, y de los repetidos vale el último: así apuntar una orden
/// no cuesta más por haber apuntado mil.
pub struct Apuntes {
    carpeta: PathBuf,
    dia: Dia,
    suyos: Vec<Apunte>,
}

impl Global for Apuntes {}

impl Apuntes {
    pub fn abre(carpeta: &Path, cx: &mut App) {
        if edicion::es_mr() {
            cx.set_global(Self::de(carpeta.join("apuntes"), Dia::hoy()));
        }
    }

    fn de(carpeta: PathBuf, dia: Dia) -> Self {
        let suyos = lee(&archivo(&carpeta, dia));
        Self { carpeta, dia, suyos }
    }

    /// Los del día que se está mirando, del primero al último.
    pub fn suyos(cx: &App) -> &[Apunte] {
        cx.try_global::<Self>().map_or(&[], |apuntes| &apuntes.suyos)
    }

    pub fn dia(cx: &App) -> Dia {
        cx.try_global::<Self>().map_or_else(Dia::hoy, |apuntes| apuntes.dia)
    }

    /// Los días que tienen algo, el último primero.
    pub fn dias(cx: &App) -> Vec<Dia> {
        cx.try_global::<Self>().map(|apuntes| dias(&apuntes.carpeta)).unwrap_or_default()
    }

    pub fn mira(dia: Dia, cx: &mut App) {
        if cx.has_global::<Self>() {
            Self::update_global(cx, |apuntes, _| *apuntes = Self::de(apuntes.carpeta.clone(), dia));
        }
    }

    /// Apunta algo, con las claves ya tapadas. De un examen, nada.
    pub fn apunta(mut nuevo: Apunte, cx: &mut App) {
        let puesto = Clase::puesta(cx);
        let apaga = puesto.deja().is_some_and(|deja| deja.publicar == super::Publicar::No);
        if !cx.has_global::<Self>() || apaga || (nuevo.que == Que::Orden && !puesto.apunta()) {
            return;
        }
        nuevo.orden = tapa(&nuevo.orden).0;
        nuevo.sale = tapa(&acorta(&nuevo.sale)).0;
        nuevo.hora = hora();
        nuevo.sitio = puesto.sitio;
        Self::update_global(cx, |apuntes, _| {
            // Pasada la medianoche, al día nuevo.
            let hoy = Dia::hoy();
            if apuntes.dia != hoy {
                *apuntes = Self::de(apuntes.carpeta.clone(), hoy);
            }
            apuntes.pon(nuevo);
        });
    }

    fn pon(&mut self, mut nuevo: Apunte) {
        nuevo.id = self.suyos.last().map_or(1, |ultimo| ultimo.id + 1);
        self.anyade(&nuevo);
        self.suyos.push(nuevo);
    }

    pub fn marca(id: u64, marcado: bool, cx: &mut App) {
        if !cx.has_global::<Self>() {
            return;
        }
        Self::update_global(cx, |apuntes, _| {
            let Some(suyo) = apuntes.suyos.iter_mut().find(|suyo| suyo.id == id) else { return };
            suyo.marcado = marcado;
            let suyo = suyo.clone();
            apuntes.anyade(&suyo);
        });
    }

    /// Quita uno del todo: también del archivo.
    pub fn quita(id: u64, cx: &mut App) {
        if cx.has_global::<Self>() {
            Self::update_global(cx, |apuntes, _| {
                apuntes.suyos.retain(|suyo| suyo.id != id);
                apuntes.escribe_entero();
            });
        }
    }

    /// Borra los de ese día.
    pub fn borra(cx: &mut App) {
        if cx.has_global::<Self>() {
            Self::update_global(cx, |apuntes, _| {
                apuntes.suyos.clear();
                apuntes.escribe_entero();
            });
        }
    }

    fn anyade(&self, uno: &Apunte) {
        let ruta = archivo(&self.carpeta, self.dia);
        let Ok(mut linea) = serde_json::to_vec(uno) else { return };
        linea.push(b'\n');
        // Si no se puede escribir, sigue en la ventana hasta que se cierre: no es para parar la clase.
        fs::create_dir_all(&self.carpeta).ok();
        OpenOptions::new().create(true).append(true).open(ruta).and_then(|mut archivo| archivo.write_all(&linea)).ok();
    }

    fn escribe_entero(&self) {
        let ruta = archivo(&self.carpeta, self.dia);
        if self.suyos.is_empty() {
            fs::remove_file(ruta).ok();
            return;
        }
        let lineas: Vec<String> = self.suyos.iter().filter_map(|uno| serde_json::to_string(uno).ok()).collect();
        let nuevo = ruta.with_extension("nuevo");
        if fs::write(&nuevo, lineas.join("\n") + "\n").is_ok() {
            fs::rename(&nuevo, &ruta).ok();
        }
    }
}

fn archivo(carpeta: &Path, dia: Dia) -> PathBuf {
    carpeta.join(format!("{}.jsonl", dia.corto()))
}

/// Una línea a medias, de un apagón, se salta: las demás siguen valiendo.
fn lee(ruta: &Path) -> Vec<Apunte> {
    let bruto = match fs::read(ruta) {
        Ok(bruto) => bruto,
        Err(error) if error.kind() == ErrorKind::NotFound => return vec![],
        Err(_) => return vec![],
    };
    let mut suyos: Vec<Apunte> = vec![];
    for uno in String::from_utf8_lossy(&bruto).lines().filter_map(|linea| serde_json::from_str::<Apunte>(linea).ok()) {
        match suyos.iter_mut().find(|suyo| suyo.id == uno.id) {
            Some(suyo) => *suyo = uno,
            None => suyos.push(uno),
        }
    }
    suyos
}

fn dias(carpeta: &Path) -> Vec<Dia> {
    let hay = fs::read_dir(carpeta).into_iter().flatten().flatten();
    let nombres = hay.filter_map(|uno| uno.file_name().into_string().ok()).filter(|nombre| nombre.ends_with(".jsonl"));
    let mut dias: Vec<Dia> = nombres.filter_map(|nombre| Dia::de(&nombre)).collect();
    dias.sort_by_key(|dia| std::cmp::Reverse(*dia));
    dias
}

fn acorta(sale: &str) -> String {
    let lineas: Vec<&str> = sale.lines().collect();
    if lineas.len() <= DEL_PRINCIPIO + DEL_FINAL {
        return sale.trim_end().to_string();
    }
    let quita = lineas.len() - DEL_PRINCIPIO - DEL_FINAL;
    format!(
        "{}\n[… {quita} líneas más …]\n{}",
        lineas[..DEL_PRINCIPIO].join("\n"),
        lineas[lineas.len() - DEL_FINAL..].join("\n").trim_end()
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Carpeta(PathBuf);

    impl Carpeta {
        fn nueva(nombre: &str) -> Self {
            let suya = std::env::temp_dir().join(format!("lup-apuntes-{nombre}-{}", std::process::id()));
            fs::remove_dir_all(&suya).ok();
            Self(suya)
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn orden(orden: &str) -> Apunte {
        Apunte { orden: orden.into(), sale: "bien".into(), ..Apunte::default() }
    }

    #[test]
    fn lo_apuntado_vuelve_al_abrir_y_vale_lo_ultimo() {
        let carpeta = Carpeta::nueva("vuelve");
        let mut apuntes = Apuntes::de(carpeta.0.clone(), Dia(20_819));
        apuntes.pon(orden("ls"));
        apuntes.pon(orden("pwd"));
        apuntes.suyos[0].marcado = true;
        apuntes.anyade(&apuntes.suyos[0].clone());
        // Un apagón a mitad de una línea.
        let ruta = archivo(&carpeta.0, Dia(20_819));
        OpenOptions::new().append(true).open(&ruta).unwrap().write_all(b"{\"id\":3,\"ord").unwrap();

        let vuelve = Apuntes::de(carpeta.0.clone(), Dia(20_819));
        assert_eq!(vuelve.suyos, apuntes.suyos);
        assert!(vuelve.suyos[0].marcado && vuelve.suyos.len() == 2);
        assert_eq!(dias(&carpeta.0), [Dia(20_819)]);
    }

    #[test]
    fn lo_que_se_borra_no_se_queda_en_el_disco() {
        let carpeta = Carpeta::nueva("borra");
        let mut apuntes = Apuntes::de(carpeta.0.clone(), Dia(20_819));
        apuntes.pon(orden("cat secreto"));
        apuntes.pon(orden("pwd"));
        apuntes.suyos.remove(0);
        apuntes.escribe_entero();
        let queda = fs::read_to_string(archivo(&carpeta.0, Dia(20_819))).unwrap();
        assert!(!queda.contains("secreto") && queda.contains("pwd"));
        apuntes.suyos.clear();
        apuntes.escribe_entero();
        assert!(dias(&carpeta.0).is_empty());
    }

    #[test]
    fn de_una_salida_larga_se_queda_el_principio_y_el_final() {
        let larga: Vec<String> = (1..=1_000).map(|numero| format!("línea {numero}")).collect();
        let queda = acorta(&larga.join("\n"));
        assert!(queda.starts_with("línea 1\n") && queda.ends_with("línea 1000") && queda.contains("820 líneas más"));
        assert_eq!(acorta("corta\n\n"), "corta");
    }
}
