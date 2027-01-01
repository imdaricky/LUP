// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Mandar algo a la papelera de Windows, y a ningún otro sitio.
//!
//! Donde no hay papelera (una unidad de red, un disco de quitar y poner, o si se ha apagado), lo que hace Windows es
//! borrar del todo. Por eso, antes de que toque nada, se le pregunta cómo lo va a borrar: si no es a la papelera, se
//! para. Y si no puede llevárselo entero, tampoco se lleva una parte.

use std::cell::Cell;
use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{E_ABORT, E_ACCESSDENIED, E_NOINTERFACE, HWND, S_OK};
use windows_sys::Win32::Storage::FileSystem::{GetVolumeNameForVolumeMountPointW, GetVolumePathNameW};
use windows_sys::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::Shell::{
    COPYENGINE_E_ACCESS_DENIED_DEST, COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_SHARING_VIOLATION_DEST,
    COPYENGINE_E_SHARING_VIOLATION_SRC,
    FOF_ALLOWUNDO, FOF_NO_CONNECTED_ELEMENTS, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING,
    FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation, SHCreateItemFromParsingName,
    TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows_sys::core::{GUID, HRESULT};

use crate::disco::{Clase, porque};
use crate::idioma::t;
use crate::otro_lado;

/// `raiz` es la carpeta que se está mirando: lo que solo se ve en ella por un enlace no se borra. `ocupa` es lo que mide;
/// `ventana`, la de Lup, por si Windows tiene algo que preguntar. Si no ha podido ser, por qué: entonces no se ha borrado
/// nada.
pub fn manda(raiz: &Path, ruta: &Path, ocupa: u64, ventana: isize) -> Result<(), String> {
    if let Some(carpeta) = otro_lado::enlace_hasta(raiz, ruta) {
        return Err(otro_lado::pega(&ruta.to_string_lossy(), &carpeta));
    }
    if cfg!(feature = "manejo") {
        return aparta(ruta).map_err(|error| error.to_string());
    }
    let clase = Clase::de(ruta);
    if ruta.symlink_metadata().is_ok_and(|datos| datos.is_symlink()) {
        return Err(t!("Es un acceso a otro sitio, y no se sabe qué haría Windows con lo que hay allí. Bórralo desde el \
                    Explorador.")
            .into());
    }
    match cabe_en_la_suya(ruta) {
        Some(0) => return Err(t!("La papelera de este disco está apagada en Windows, y se borraría del todo.").into()),
        Some(cabe) if ocupa > cabe => return Err(t!("No cabe en la papelera de Windows, y se borraría del todo.").into()),
        _ => {}
    }
    // Windows pide que esto se haga en un hilo preparado para ello, y los que presta gpui no lo están.
    std::thread::scope(|a_la_vez| {
        let recicla = a_la_vez.spawn(|| recicla(ruta, ventana));
        recicla.join().unwrap_or(Err(Fallo::Otro(E_ABORT)))
    })
    .map_err(|fallo| match fallo {
        Fallo::SinPapelera => {
            t!("Aquí no hay papelera, como pasa en las unidades de red, y se borraría del todo.").to_string()
        }
        Fallo::Otro(codigo) => match de_windows(codigo) {
            Some(error) => porque(error, clase),
            None => t!("Windows no ha querido, y solo dice este código: {codigo:#010x}."),
        },
    })
}

/// En las pruebas va a una carpeta: la papelera es de quien está usando el ordenador.
fn aparta(ruta: &Path) -> io::Result<()> {
    let papelera = crate::guardado::sitio().join("papelera");
    std::fs::create_dir_all(&papelera)?;
    std::fs::rename(ruta, papelera.join(ruta.file_name().unwrap_or_default()))
}

/// Lo que cabe en la papelera de ese disco, en bytes, si Windows lo tiene apuntado. Cero: está apagada.
fn cabe_en_la_suya(ruta: &Path) -> Option<u64> {
    let mut disco = [0u16; 261];
    let mut volumen = [0u16; 64];
    let ruta = acabado_en_cero(ruta);
    // SAFETY: los textos acaban en cero, y de los huecos se dice lo que miden.
    let hallado = unsafe {
        GetVolumePathNameW(ruta.as_ptr(), disco.as_mut_ptr(), disco.len() as u32) != 0
            && GetVolumeNameForVolumeMountPointW(disco.as_ptr(), volumen.as_mut_ptr(), volumen.len() as u32) != 0
    };
    // «\\?\Volume{…}\»
    let volumen = String::from_utf16_lossy(&volumen);
    let cual = volumen.get(volumen.find('{')?..=volumen.find('}')?).filter(|_| hallado)?;
    let clave = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{cual}");
    if numero_del_registro(&clave, "NukeOnDelete").is_some_and(|apagada| apagada != 0) {
        return Some(0);
    }
    // Lo apunta en megas.
    numero_del_registro(&clave, "MaxCapacity").map(|megas| u64::from(megas) << 20)
}

fn numero_del_registro(clave: &str, nombre: &str) -> Option<u32> {
    let [clave, nombre] = [clave, nombre].map(|texto| texto.encode_utf16().chain([0]).collect::<Vec<u16>>());
    let (mut numero, mut mide) = (0u32, 4u32);
    // SAFETY: los textos acaban en cero, y solo se piden números, que caben en `numero`.
    let fallo = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            clave.as_ptr(),
            nombre.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut numero).cast(),
            &raw mut mide,
        )
    };
    (fallo == 0).then_some(numero)
}

fn acabado_en_cero(ruta: &Path) -> Vec<u16> {
    ruta.as_os_str().encode_wide().chain([0]).collect()
}

/// El fallo de Windows que lleva dentro, si es uno de los de siempre.
fn de_windows(codigo: HRESULT) -> Option<io::Error> {
    match codigo {
        // El que copia y borra tiene los suyos para «sin permiso» y para «cogido por otro programa».
        COPYENGINE_E_ACCESS_DENIED_SRC | COPYENGINE_E_ACCESS_DENIED_DEST => Some(5),
        COPYENGINE_E_SHARING_VIOLATION_SRC | COPYENGINE_E_SHARING_VIOLATION_DEST => Some(32),
        _ => (codigo as u32 >> 16 == 0x8007).then_some(codigo & 0xFFFF),
    }
    .map(io::Error::from_raw_os_error)
}

// ---------------------------------------------------------------------------------------------
// Lo que habla con Windows

type Puntero = *mut c_void;

#[derive(Debug)]
enum Fallo {
    SinPapelera,
    Otro(HRESULT),
}

fn bien(codigo: HRESULT) -> Result<(), Fallo> {
    if codigo < 0 { Err(Fallo::Otro(codigo)) } else { Ok(()) }
}

fn recicla(ruta: &Path, ventana: isize) -> Result<(), Fallo> {
    // SAFETY: es un hilo recién hecho, y todo lo que se pide se suelta antes de despedirse.
    unsafe {
        bien(CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32))?;
        let hecho = recicla_ya(ruta, ventana);
        CoUninitialize();
        hecho
    }
}

/// # Safety
/// En un hilo que ya haya llamado a `CoInitializeEx`.
unsafe fn recicla_ya(ruta: &Path, ventana: isize) -> Result<(), Fallo> {
    const OPERACION: GUID = GUID::from_u128(0x947aab5f_0a5c_4c13_b4d6_4bf7836fc9f8);
    const COSA: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
    // Sin preguntas ni ventanas, menos una: la de que algo se vaya a borrar del todo. «Sin conectados» es para que con
    // «carta.html» no se vaya también una carpeta que se llame «carta_archivos».
    let como = FOF_ALLOWUNDO
        | FOFX_RECYCLEONDELETE
        | FOF_WANTNUKEWARNING
        | FOF_NOCONFIRMATION
        | FOF_NOERRORUI
        | FOF_SILENT
        | FOF_NO_CONNECTED_ELEMENTS
        | FOFX_EARLYFAILURE;
    let vigia = Vigia { tabla: &VIGIA, visto: Cell::new(false), sin_papelera: Cell::new(false), fallo: Cell::new(S_OK) };
    // SAFETY: los punteros los da Windows, son de lo que se le pide y viven hasta el final. El vigía también: Windows
    // lo suelta al soltarse la operación, que se suelta antes.
    unsafe {
        let mut cosa = Suyo(null_mut());
        let ruta = acabado_en_cero(ruta);
        bien(SHCreateItemFromParsingName(ruta.as_ptr(), null_mut(), &COSA, &mut cosa.0))?;
        let mut operacion = Suyo(null_mut());
        bien(CoCreateInstance(&FileOperation, null_mut(), CLSCTX_ALL, &OPERACION, &mut operacion.0))?;
        let (este, hace) = (operacion.0, &**operacion.0.cast::<*const Operacion>());
        bien((hace.pon_como)(este, como))?;
        bien((hace.pon_ventana)(este, ventana as HWND))?;
        bien((hace.borra)(este, cosa.0, (&raw const vigia).cast_mut().cast()))?;
        let hecho = (hace.hazlo)(este);
        let mut a_medias = 0;
        (hace.se_ha_parado)(este, &mut a_medias);
        if vigia.sin_papelera.get() {
            return Err(Fallo::SinPapelera);
        }
        bien(vigia.fallo.get())?;
        bien(hecho)?;
        bien(if a_medias != 0 { E_ABORT } else { S_OK })
    }
}

/// Algo que ha dado Windows y hay que devolver.
struct Suyo(Puntero);

impl Drop for Suyo {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: todo lo que da Windows así empieza por las mismas tres funciones, y la tercera lo suelta.
            unsafe { ((**self.0.cast::<*const [unsafe extern "system" fn(Puntero) -> u32; 3]>())[2])(self.0) };
        }
    }
}

/// Las funciones de «IFileOperation», en su orden. De las que no se usan solo se guarda el sitio.
#[repr(C)]
struct Operacion {
    _de_todos: [usize; 3],
    _avisos: [usize; 2],
    pon_como: unsafe extern "system" fn(Puntero, u32) -> HRESULT,
    _progreso: [usize; 3],
    pon_ventana: unsafe extern "system" fn(Puntero, HWND) -> HRESULT,
    _lo_demas: [usize; 8],
    borra: unsafe extern "system" fn(Puntero, Puntero, Puntero) -> HRESULT,
    _varios: [usize; 2],
    hazlo: unsafe extern "system" fn(Puntero) -> HRESULT,
    se_ha_parado: unsafe extern "system" fn(Puntero, *mut i32) -> HRESULT,
}

/// Mira cada cosa antes de que se borre y puede pararlo todo («IFileOperationProgressSink»).
#[repr(C)]
struct Vigia {
    tabla: *const TablaVigia,
    visto: Cell<bool>,
    sin_papelera: Cell<bool>,
    fallo: Cell<HRESULT>,
}

unsafe extern "system" fn antes_de_borrar(este: Puntero, como: u32, _: Puntero) -> HRESULT {
    // SAFETY: Windows lo llama con el vigía que se le ha dado, que sigue vivo.
    let este = unsafe { &*este.cast::<Vigia>() };
    if este.visto.replace(true) {
        // Solo se ha pedido una cosa. Si va a por otra es que no ha podido con la carpeta y la va a vaciar.
        if este.fallo.get() == S_OK {
            este.fallo.set(E_ACCESSDENIED);
        }
        return E_ABORT;
    }
    let a_la_papelera = como & TSF_DELETE_RECYCLE_IF_POSSIBLE as u32 != 0;
    este.sin_papelera.set(!a_la_papelera);
    if a_la_papelera { S_OK } else { E_ABORT }
}

unsafe extern "system" fn tras_borrar(este: Puntero, _: u32, _: Puntero, fallo: HRESULT, _: Puntero) -> HRESULT {
    // SAFETY: lo mismo que arriba.
    let este = unsafe { &*este.cast::<Vigia>() };
    if fallo < 0 && este.fallo.get() == S_OK {
        este.fallo.set(fallo);
    }
    S_OK
}

unsafe extern "system" fn que_mas_eres(este: Puntero, que: *const GUID, da: *mut Puntero) -> HRESULT {
    // SAFETY: Windows da siempre las dos cosas.
    let (que, da) = unsafe { (&*que, &mut *da) };
    let que = (que.data1, que.data2, que.data3, que.data4);
    let suyo = [0x00000000_0000_0000_c000_000000000046, 0x04b0f1a7_9490_44bc_96e1_4296a31252e2]
        .map(GUID::from_u128)
        .iter()
        .any(|suyo| que == (suyo.data1, suyo.data2, suyo.data3, suyo.data4));
    *da = if suyo { este } else { null_mut() };
    if suyo { S_OK } else { E_NOINTERFACE }
}

/// No se cuenta quién lo tiene: vive más que la operación.
unsafe extern "system" fn sigue_vivo(_: Puntero) -> u32 {
    1
}

/// Un aviso del que no hay nada que decir.
macro_rules! nada {
    ($($recibe:ty),*) => {{
        unsafe extern "system" fn nada(_: Puntero $(, _: $recibe)*) -> HRESULT {
            S_OK
        }
        nada
    }};
}

#[repr(C)]
struct TablaVigia {
    que_mas_eres: unsafe extern "system" fn(Puntero, *const GUID, *mut Puntero) -> HRESULT,
    lo_tienen: [unsafe extern "system" fn(Puntero) -> u32; 2],
    empieza: unsafe extern "system" fn(Puntero) -> HRESULT,
    acaba: unsafe extern "system" fn(Puntero, HRESULT) -> HRESULT,
    antes_de_renombrar: unsafe extern "system" fn(Puntero, u32, Puntero, Puntero) -> HRESULT,
    tras_renombrar: unsafe extern "system" fn(Puntero, u32, Puntero, Puntero, HRESULT, Puntero) -> HRESULT,
    antes_de_mover: unsafe extern "system" fn(Puntero, u32, Puntero, Puntero, Puntero) -> HRESULT,
    tras_mover: unsafe extern "system" fn(Puntero, u32, Puntero, Puntero, Puntero, HRESULT, Puntero) -> HRESULT,
    antes_de_copiar: unsafe extern "system" fn(Puntero, u32, Puntero, Puntero, Puntero) -> HRESULT,
    tras_copiar: unsafe extern "system" fn(Puntero, u32, Puntero, Puntero, Puntero, HRESULT, Puntero) -> HRESULT,
    antes_de_borrar: unsafe extern "system" fn(Puntero, u32, Puntero) -> HRESULT,
    tras_borrar: unsafe extern "system" fn(Puntero, u32, Puntero, HRESULT, Puntero) -> HRESULT,
    antes_de_crear: unsafe extern "system" fn(Puntero, u32, Puntero, Puntero) -> HRESULT,
    tras_crear: unsafe extern "system" fn(Puntero, u32, Puntero, Puntero, Puntero, u32, HRESULT, Puntero) -> HRESULT,
    avanza: unsafe extern "system" fn(Puntero, u32, u32) -> HRESULT,
    relojes: [unsafe extern "system" fn(Puntero) -> HRESULT; 3],
}

static VIGIA: TablaVigia = TablaVigia {
    que_mas_eres,
    lo_tienen: [sigue_vivo; 2],
    empieza: nada!(),
    acaba: nada!(HRESULT),
    antes_de_renombrar: nada!(u32, Puntero, Puntero),
    tras_renombrar: nada!(u32, Puntero, Puntero, HRESULT, Puntero),
    antes_de_mover: nada!(u32, Puntero, Puntero, Puntero),
    tras_mover: nada!(u32, Puntero, Puntero, Puntero, HRESULT, Puntero),
    antes_de_copiar: nada!(u32, Puntero, Puntero, Puntero),
    tras_copiar: nada!(u32, Puntero, Puntero, Puntero, HRESULT, Puntero),
    antes_de_borrar,
    tras_borrar,
    antes_de_crear: nada!(u32, Puntero, Puntero),
    tras_crear: nada!(u32, Puntero, Puntero, Puntero, u32, HRESULT, Puntero),
    avanza: nada!(u32, u32),
    relojes: [nada!(); 3],
};

#[cfg(test)]
mod pruebas {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::path::PathBuf;

    use super::{cabe_en_la_suya, manda};
    use crate::repo::pruebas::{Carpeta, pon};

    #[test]
    fn lo_que_tiene_cogido_otro_programa_no_se_borra_ni_en_parte() {
        let base = Carpeta::nueva("papelera-cogido");
        pon(&base, "suelto.txt", "uno");
        // Dentro no hay nada más: si algo saliera mal, en la papelera de verdad no acabaría nada.
        pon(&base, "web/a.css", "dos");
        let cogidos = ["suelto.txt", "web/a.css"]
            .map(|ruta| OpenOptions::new().read(true).share_mode(1).open(base.join(ruta)).unwrap());
        let dicho = manda(&base, &base.join("suelto.txt"), 3, 0);
        assert_eq!(dicho, Err("Lo está usando otro programa.".into()));
        let dicho = manda(&base, &base.join("web"), 3, 0).unwrap_err();
        assert!(dicho.contains("otro programa"), "{dicho}");
        drop(cogidos);
        assert!(base.join("suelto.txt").is_file() && base.join("web/a.css").is_file());
    }

    #[test]
    fn lo_que_ya_no_esta_no_se_puede_borrar_y_lo_que_no_cabe_no_se_intenta() {
        let base = Carpeta::nueva("papelera-no-esta");
        assert!(manda(&base, &base.join("nada.txt"), 0, 0).unwrap_err().contains("No está en su sitio"));
        pon(&base, "enorme.txt", "uno");
        if cabe_en_la_suya(&base).is_some() {
            assert!(manda(&base, &base.join("enorme.txt"), u64::MAX, 0).is_err());
        }
        assert!(base.join("enorme.txt").is_file());
    }

    /// La carpeta de las pruebas, vista por la red: allí no hay papelera.
    #[test]
    #[ignore = "hace falta que este ordenador se deje ver a sí mismo por la red"]
    fn donde_no_hay_papelera_no_se_borra() {
        let base = Carpeta::nueva("papelera-red");
        pon(&base, "a.txt", "uno");
        let por_la_red = base.join("a.txt").display().to_string().replacen("C:", r"\\localhost\C$", 1);
        assert!(PathBuf::from(&por_la_red).is_file(), "{por_la_red}");
        assert!(manda(&base, &PathBuf::from(por_la_red), 3, 0).unwrap_err().contains("no hay papelera"));
        assert!(base.join("a.txt").is_file());
    }

    #[test]
    #[ignore = "deja un archivo en la papelera de verdad"]
    fn va_a_la_papelera() {
        let base = Carpeta::nueva("papelera");
        pon(&base, "prueba de Lup (se puede vaciar).txt", "Una prueba de Lup.");
        let ruta = base.join("prueba de Lup (se puede vaciar).txt");
        assert_eq!(manda(ruta.parent().unwrap(), &ruta, 19, 0), Ok(()));
        assert!(!ruta.exists());
    }
}
