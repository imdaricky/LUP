// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los móviles que pueden entrar: el código de un solo uso con el que se apuntan, y los que ya están apuntados.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};

use super::apreton::{Clave, en_letras};
use super::cifrado;
use crate::guardado::{Lectura, escribe_json, lee_json};

/// Lo que vale un código. Da tiempo a sacar el móvil, no a encontrárselo en una foto.
pub const VALE: Duration = Duration::from_secs(5 * 60);
/// El que no se usa en este tiempo, se olvida.
const SIN_USAR: u64 = 30 * 24 * 60 * 60;
pub const TOPE: usize = 12;
const ARCHIVO: &str = "moviles.json";

#[derive(Clone)]
pub struct Apuntado {
    pub id: String,
    pub nombre: String,
    pub clave: Clave,
    /// Segundos desde 1970 de la última vez que entró.
    pub visto: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Guardado {
    /// El último en el que se escuchó: si es el mismo, la página que tenga abierta un móvil vuelve sola.
    puerto: Option<u16>,
    moviles: Vec<UnoGuardado>,
}

#[derive(Serialize, Deserialize)]
struct UnoGuardado {
    id: String,
    nombre: String,
    /// Cerrada por Windows: solo la abre este usuario en este ordenador.
    clave: String,
    visto: u64,
}

pub struct ParaGuardar {
    ruta: PathBuf,
    guardado: Guardado,
}

impl ParaGuardar {
    pub fn guarda(&self) -> anyhow::Result<()> {
        escribe_json(&self.ruta, &self.guardado)
    }
}

struct Codigo {
    secreto: Clave,
    hasta: Instant,
}

pub struct Moviles {
    carpeta: PathBuf,
    pub puerto: Option<u16>,
    apuntados: Vec<Apuntado>,
    codigo: Option<Codigo>,
}

impl Moviles {
    pub fn abre(carpeta: PathBuf, ahora: u64) -> Self {
        let guardado = match lee_json::<Guardado>(&carpeta.join(ARCHIVO)) {
            Lectura::Bien(guardado) => guardado,
            _ => Guardado::default(),
        };
        let abre = |uno: UnoGuardado| {
            let clave = cifrado::saca(&BASE64_STANDARD.decode(uno.clave).ok()?)?.try_into().ok()?;
            Some(Apuntado { id: uno.id, nombre: uno.nombre, clave, visto: uno.visto })
        };
        let apuntados = guardado.moviles.into_iter().filter(|uno| ahora < uno.visto.saturating_add(SIN_USAR)).filter_map(abre);
        Self { carpeta, puerto: guardado.puerto, apuntados: apuntados.collect(), codigo: None }
    }

    /// Una copia de lo que hay que escribir, para hacerlo sin tener a nadie esperando.
    pub fn para_guardar(&self) -> ParaGuardar {
        let cierra = |uno: &Apuntado| {
            let clave = BASE64_STANDARD.encode(cifrado::guarda(&uno.clave)?);
            Some(UnoGuardado { id: uno.id.clone(), nombre: uno.nombre.clone(), clave, visto: uno.visto })
        };
        let guardado = Guardado { puerto: self.puerto, moviles: self.apuntados.iter().filter_map(cierra).collect() };
        ParaGuardar { ruta: self.carpeta.join(ARCHIVO), guardado }
    }

    pub fn apuntados(&self) -> &[Apuntado] {
        &self.apuntados
    }

    /// Un código nuevo. El de antes, si lo había, deja de valer.
    pub fn saca_codigo(&mut self, ahora: Instant) -> Clave {
        let secreto = cifrado::azar();
        self.codigo = Some(Codigo { secreto, hasta: ahora + VALE });
        secreto
    }

    pub fn tira_el_codigo(&mut self) {
        self.codigo = None;
    }

    /// Cuánto le queda, si hay uno y vale.
    pub fn codigo_vivo(&self, ahora: Instant) -> Option<Duration> {
        self.codigo.as_ref().map(|codigo| codigo.hasta.saturating_duration_since(ahora)).filter(|queda| !queda.is_zero())
    }

    /// Con qué hay que hablarle a quien dice que es ese. Nada, si no puede entrar.
    pub fn secreto(&self, movil: Option<&str>, ahora: Instant, hoy: u64) -> Option<Clave> {
        match movil {
            None => self.codigo_vivo(ahora).and(self.codigo.as_ref()).map(|codigo| codigo.secreto),
            Some(id) => {
                let uno = self.apuntados.iter().find(|uno| uno.id == id)?;
                (hoy < uno.visto.saturating_add(SIN_USAR)).then_some(uno.clave)
            }
        }
    }

    /// Ya ha demostrado que tenía el código: se apunta con una clave suya, y el código muere. Nada, si entretanto se ha
    /// usado o ha caducado, o si ya no caben.
    pub fn apunta(&mut self, con: &Clave, nombre: &str, ahora: Instant, hoy: u64) -> Option<Apuntado> {
        let vale = self.codigo_vivo(ahora).is_some() && self.codigo.as_ref().is_some_and(|codigo| codigo.secreto == *con);
        if !vale || self.apuntados.len() >= TOPE {
            return None;
        }
        self.codigo = None;
        let igual = |nombre: &str| self.apuntados.iter().any(|uno| uno.nombre == nombre);
        let nombre = (1..)
            .map(|n| if n == 1 { nombre.to_string() } else { format!("{nombre} {n}") })
            .find(|nombre| !igual(nombre))
            .unwrap_or_default();
        let uno = Apuntado { id: en_letras(&cifrado::azar::<12>()), nombre, clave: cifrado::azar(), visto: hoy };
        self.apuntados.push(uno.clone());
        Some(uno)
    }

    pub fn ha_entrado(&mut self, movil: &str, hoy: u64) {
        if let Some(uno) = self.apuntados.iter_mut().find(|uno| uno.id == movil) {
            uno.visto = hoy;
        }
    }

    pub fn quita(&mut self, movil: &str) {
        self.apuntados.retain(|uno| uno.id != movil);
    }
}

#[cfg(test)]
pub mod pruebas {
    use super::*;

    pub fn carpeta() -> PathBuf {
        let carpeta = std::env::temp_dir().join(format!("lup-moviles-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&carpeta).unwrap();
        carpeta
    }

    const DIA: u64 = 24 * 60 * 60;

    #[test]
    fn el_codigo_vale_para_uno_y_un_rato() {
        let (mut moviles, ahora) = (Moviles::abre(carpeta(), 0), Instant::now());
        assert!(moviles.secreto(None, ahora, 0).is_none(), "sin código no entra nadie");
        let codigo = moviles.saca_codigo(ahora);
        assert_eq!(moviles.secreto(None, ahora, 0), Some(codigo));
        assert!(moviles.apunta(&codigo, "iPhone", ahora, 0).is_some());
        assert!(moviles.secreto(None, ahora, 0).is_none(), "ya se ha usado");
        assert!(moviles.apunta(&codigo, "Otro", ahora, 0).is_none(), "dos a la vez con el mismo");

        let codigo = moviles.saca_codigo(ahora);
        let tarde = ahora + VALE;
        assert!(moviles.secreto(None, tarde, 0).is_none() && moviles.apunta(&codigo, "Otro", tarde, 0).is_none());

        let codigo = moviles.saca_codigo(ahora);
        let nuevo = moviles.saca_codigo(ahora);
        assert!(moviles.apunta(&codigo, "Otro", ahora, 0).is_none(), "el de antes ya no vale");
        assert!(moviles.apunta(&nuevo, "Otro", ahora, 0).is_some());
    }

    #[test]
    fn cada_uno_tiene_su_clave_y_se_quita_por_separado() {
        let (mut moviles, ahora) = (Moviles::abre(carpeta(), 0), Instant::now());
        let apunta = |moviles: &mut Moviles| {
            let codigo = moviles.saca_codigo(ahora);
            moviles.apunta(&codigo, "iPhone", ahora, 0).unwrap()
        };
        let (uno, dos) = (apunta(&mut moviles), apunta(&mut moviles));
        assert_eq!((uno.nombre.as_str(), dos.nombre.as_str()), ("iPhone", "iPhone 2"));
        assert!(uno.id != dos.id && uno.clave != dos.clave);
        moviles.quita(&uno.id);
        assert!(moviles.secreto(Some(&uno.id), ahora, 0).is_none());
        assert_eq!(moviles.secreto(Some(&dos.id), ahora, 0), Some(dos.clave));
        for _ in 1..TOPE {
            apunta(&mut moviles);
        }
        let codigo = moviles.saca_codigo(ahora);
        assert!(moviles.apunta(&codigo, "Uno más", ahora, 0).is_none());
    }

    #[test]
    fn se_acuerda_de_ellos_sin_dejar_la_clave_a_la_vista() {
        let (carpeta, ahora) = (carpeta(), Instant::now());
        let mut moviles = Moviles::abre(carpeta.clone(), 0);
        let codigo = moviles.saca_codigo(ahora);
        let uno = moviles.apunta(&codigo, "iPhone", ahora, 10 * DIA).unwrap();
        moviles.puerto = Some(47_620);
        moviles.para_guardar().guarda().unwrap();

        let escrito = std::fs::read_to_string(carpeta.join(ARCHIVO)).unwrap();
        assert!(escrito.contains("iPhone"));
        assert!(!escrito.contains(&en_letras(&uno.clave)) && !escrito.contains(&BASE64_STANDARD.encode(uno.clave)));

        let vuelve = Moviles::abre(carpeta.clone(), 39 * DIA);
        assert_eq!((vuelve.puerto, vuelve.secreto(Some(&uno.id), ahora, 39 * DIA)), (Some(47_620), Some(uno.clave)));
        assert!(vuelve.secreto(None, ahora, 0).is_none(), "el código no se guarda");
        assert!(vuelve.secreto(Some(&uno.id), ahora, 40 * DIA).is_none(), "un mes sin entrar");
        assert!(Moviles::abre(carpeta.clone(), 40 * DIA).apuntados().is_empty());

        std::fs::write(carpeta.join(ARCHIVO), "esto no es nada").unwrap();
        assert!(Moviles::abre(carpeta, 0).apuntados().is_empty());
    }
}
