// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Dónde se guardan las claves: en el Administrador de credenciales de Windows, que las cifra con la sesión de la
//! persona. En los archivos de Lup no hay ninguna.
//!
//! Se leen cada vez que hacen falta y se sueltan: Lup no se las queda.

use super::clave::Clave;

/// Lo que no ha podido hacerse, dicho para la persona.
pub type Fallo = String;

pub fn lee(id: &str) -> Option<Clave> {
    donde::lee(&nombre(id))
}

pub fn guarda(id: &str, clave: &Clave) -> Result<(), Fallo> {
    donde::guarda(&nombre(id), clave)
}

/// Si ya no estaba, bien también.
pub fn quita(id: &str) -> Result<(), Fallo> {
    donde::quita(&nombre(id))
}

/// Con el que sale en el Administrador de credenciales, para que la persona sepa de quién es.
fn nombre(id: &str) -> String {
    format!("{}/clave/{id}", crate::edicion::carpeta())
}

/// Las pruebas no escriben en el de verdad: se quedan con uno suyo.
#[cfg(any(test, feature = "manejo"))]
use de_mentira as donde;
#[cfg(not(any(test, feature = "manejo")))]
use de_windows as donde;

#[cfg_attr(any(test, feature = "manejo"), allow(dead_code))]
mod de_windows {
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME, GetLastError};
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
    };

    use super::{Clave, Fallo};

    fn ancho(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain([0]).collect()
    }

    pub fn lee(nombre: &str) -> Option<Clave> {
        let nombre = ancho(nombre);
        let mut traida: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: el nombre acaba en cero y vive toda la llamada; si va bien, deja en `traida` algo que hay que soltar.
        if unsafe { CredReadW(nombre.as_ptr(), CRED_TYPE_GENERIC, 0, &raw mut traida) } == 0 {
            return None;
        }
        // SAFETY: ha ido bien, así que apunta a una credencial entera, y su contenido mide lo que dice.
        let clave = unsafe {
            let (donde, mide) = ((*traida).CredentialBlob, (*traida).CredentialBlobSize as usize);
            let bytes = if donde.is_null() { &[] } else { std::slice::from_raw_parts(donde, mide) };
            std::str::from_utf8(bytes).ok().and_then(Clave::nueva)
        };
        // SAFETY: es lo que ha dado `CredReadW`, y ya no se usa.
        unsafe { CredFree(traida.cast()) };
        clave
    }

    pub fn guarda(nombre: &str, clave: &Clave) -> Result<(), Fallo> {
        let (mut nombre, mut de_quien) = (ancho(nombre), ancho(crate::edicion::nombre()));
        let bytes = clave.entera().as_bytes();
        let credencial = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: nombre.as_mut_ptr(),
            Comment: std::ptr::null_mut(),
            LastWritten: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_ptr().cast_mut(),
            // Solo en este ordenador: que no viaje a otros con la cuenta de Windows.
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: de_quien.as_mut_ptr(),
        };
        // SAFETY: los textos acaban en cero y todo vive hasta que vuelve; de la clave solo lee.
        if unsafe { CredWriteW(&raw const credencial, 0) } == 0 {
            // SAFETY: solo pregunta por el último fallo de este hilo.
            let porque = std::io::Error::from_raw_os_error(unsafe { GetLastError() } as i32);
            return Err(crate::idioma::t!("Windows no ha querido guardar la clave: {porque}"));
        }
        Ok(())
    }

    pub fn quita(nombre: &str) -> Result<(), Fallo> {
        let nombre = ancho(nombre);
        // SAFETY: el nombre acaba en cero y vive toda la llamada.
        if unsafe { CredDeleteW(nombre.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
            return Ok(());
        }
        // SAFETY: solo pregunta por el último fallo de este hilo.
        match unsafe { GetLastError() } {
            ERROR_NOT_FOUND => Ok(()),
            porque => Err(crate::idioma::t!("Windows no ha querido quitar la clave: {}", std::io::Error::from_raw_os_error(porque as i32))),
        }
    }
}

/// Un archivo en la carpeta de usar y tirar de cada prueba. Así también se ve que siguen al volver a abrir Lup.
#[cfg(any(test, feature = "manejo"))]
mod de_mentira {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::Mutex;

    use super::{Clave, Fallo};
    use crate::guardado;

    static DE_UNA_EN_UNA: Mutex<()> = Mutex::new(());

    /// En las pruebas sueltas no hay carpeta de datos: cada programa tiene el suyo.
    fn archivo() -> PathBuf {
        match std::env::var_os("LUP_DATOS") {
            Some(_) => guardado::sitio().join("almacen-de-mentira.json"),
            None => std::env::temp_dir().join(format!("lup-almacen-{}.json", std::process::id())),
        }
    }

    fn todas() -> BTreeMap<String, String> {
        std::fs::read(archivo()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    fn cambia(como: impl FnOnce(&mut BTreeMap<String, String>)) -> Result<(), Fallo> {
        let _solo_uno = DE_UNA_EN_UNA.lock().unwrap_or_else(|roto| roto.into_inner());
        let mut todas = todas();
        como(&mut todas);
        let escrito = serde_json::to_vec(&todas).expect("textos");
        std::fs::write(archivo(), escrito).map_err(|error| error.to_string())
    }

    pub fn lee(nombre: &str) -> Option<Clave> {
        Clave::nueva(todas().get(nombre)?)
    }

    pub fn guarda(nombre: &str, clave: &Clave) -> Result<(), Fallo> {
        cambia(|todas| drop(todas.insert(nombre.into(), clave.entera().into())))
    }

    pub fn quita(nombre: &str) -> Result<(), Fallo> {
        cambia(|todas| drop(todas.remove(nombre)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_guarda_se_cambia_y_se_quita() {
        let clave = |cual: &str| Clave::nueva(cual).unwrap();
        assert_eq!(lee("prueba-almacen"), None);
        guarda("prueba-almacen", &clave("una-inventada")).unwrap();
        guarda("prueba-almacen", &clave("otra-inventada")).unwrap();
        assert_eq!(lee("prueba-almacen"), Some(clave("otra-inventada")));
        quita("prueba-almacen").unwrap();
        assert_eq!(lee("prueba-almacen"), None);
        // Quitarla dos veces no es un fallo.
        quita("prueba-almacen").unwrap();
    }

    /// `prueba.sh claves en_el_administrador_de_verdad --ignored`
    #[test]
    #[ignore = "escribe en el Administrador de credenciales de Windows, y luego lo quita"]
    fn en_el_administrador_de_verdad_tambien() {
        let nombre = format!("Lup/prueba/{}", std::process::id());
        let clave = Clave::nueva("inventada-para-una-prueba-0000").unwrap();
        let hecho = de_windows::guarda(&nombre, &clave);
        let leida = de_windows::lee(&nombre);
        let quitada = de_windows::quita(&nombre);
        assert_eq!((hecho, leida, quitada), (Ok(()), Some(clave), Ok(())));
        assert_eq!(de_windows::lee(&nombre), None);
        assert_eq!(de_windows::quita(&nombre), Ok(()));
    }
}
