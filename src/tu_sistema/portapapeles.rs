// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Copiar una clave sin que Windows la apunte en su historial (Windows + V) ni la mande a los otros ordenadores.

use std::ptr;

use anyhow::{Result, ensure};
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use crate::idioma::t;

/// Lo que miran Windows y los programas que guardan lo copiado, con lo que hay que decirles: que no.
/// https://learn.microsoft.com/windows/win32/dataxchg/clipboard-formats#cloud-clipboard-and-clipboard-history-formats
const NO_LO_GUARDES: [&str; 3] =
    ["ExcludeClipboardContentFromMonitorProcessing", "CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"];
/// `CF_UNICODETEXT`.
const TEXTO: u32 = 13;

/// Se cierra pase lo que pase: abierto, nadie más puede copiar.
struct Abierto;

impl Drop for Abierto {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

fn deja(clase: u32, dentro: &[u16]) -> Result<()> {
    let ocupa = std::mem::size_of_val(dentro);
    unsafe {
        let hueco = GlobalAlloc(GMEM_MOVEABLE, ocupa);
        ensure!(!hueco.is_null(), t!("no hay memoria"));
        let a = GlobalLock(hueco).cast::<u16>();
        if !a.is_null() {
            ptr::copy_nonoverlapping(dentro.as_ptr(), a, dentro.len());
            GlobalUnlock(hueco);
        }
        // Si lo acepta, desde ahí es suyo; si no, hay que soltarlo.
        if a.is_null() || SetClipboardData(clase, hueco).is_null() {
            GlobalFree(hueco);
            return Err(std::io::Error::last_os_error().into());
        }
    }
    Ok(())
}

pub fn copia(texto: &str) -> Result<()> {
    if cfg!(feature = "manejo") {
        // En las fotos va a un archivo, como lo demás que se copia: el portapapeles es de quien usa el ordenador.
        return Ok(std::fs::write(crate::guardado::sitio().join("copiado.txt"), texto)?);
    }
    let letras: Vec<u16> = texto.encode_utf16().chain([0]).collect();
    unsafe {
        ensure!(OpenClipboard(GetActiveWindow()) != 0, t!("otro programa lo está usando"));
        let _abierto = Abierto;
        ensure!(EmptyClipboard() != 0, t!("no se deja vaciar"));
        // Los avisos, antes que el texto: si alguno falla, la clave no llega a salir.
        for nombre in NO_LO_GUARDES {
            let suyo: Vec<u16> = nombre.encode_utf16().chain([0]).collect();
            deja(RegisterClipboardFormatW(suyo.as_ptr()), &[0, 0])?;
        }
        deja(TEXTO, &letras)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use windows_sys::Win32::System::DataExchange::{GetClipboardData, IsClipboardFormatAvailable};
    use windows_sys::Win32::System::StationsAndDesktops::{CreateWindowStationW, SetProcessWindowStation};

    /// En un puesto aparte, con su propio portapapeles: el de la persona no se toca. Cambia de puesto a todo el
    /// programa, así que va sola: `lup-….exe tu_sistema::portapapeles --ignored`.
    #[test]
    #[ignore = "cambia de puesto a todo el programa: se lanza sola"]
    fn se_copia_y_se_dice_que_no_se_guarde() {
        unsafe {
            const TODO: u32 = 0x37F;
            let puesto = CreateWindowStationW(ptr::null(), 0, TODO, ptr::null());
            assert!(!puesto.is_null() && SetProcessWindowStation(puesto) != 0, "{}", std::io::Error::last_os_error());
            copia("clave ñ").unwrap();
            assert!(OpenClipboard(ptr::null_mut()) != 0);
            let _abierto = Abierto;
            for nombre in NO_LO_GUARDES {
                let suyo: Vec<u16> = nombre.encode_utf16().chain([0]).collect();
                assert!(IsClipboardFormatAvailable(RegisterClipboardFormatW(suyo.as_ptr())) != 0, "{nombre}");
            }
            let a = GlobalLock(GetClipboardData(TEXTO)).cast::<u16>();
            let letras: Vec<u16> = (0..).map(|n| *a.add(n)).take_while(|letra| *letra != 0).collect();
            assert_eq!(String::from_utf16_lossy(&letras), "clave ñ");
        }
    }
}
