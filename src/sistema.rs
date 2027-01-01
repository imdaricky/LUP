// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo poco que hay que pedirle directamente a Windows.

use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::AsRawHandle as _;
use std::os::windows::process::{ChildExt as _, CommandExt as _};
use std::path::Path;
use std::process::{Child, Command};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE, STILL_ACTIVE, SYSTEMTIME,
};
use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, GetExitCodeProcess, GetProcessTimes, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, ResumeThread, TerminateProcess,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IDRETRY, IsIconic, IsWindowVisible, MB_ICONINFORMATION, MB_RETRYCANCEL, MB_SETFOREGROUND, MessageBoxW, SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SetForegroundWindow, SetWindowPos, ShowWindow, ShowWindowAsync, SystemParametersInfoW,
};

/// Si en Windows están quitados los «Efectos de animación».
pub fn sin_animaciones() -> bool {
    let mut si: i32 = 1;
    // SAFETY: con SPI_GETCLIENTAREAANIMATION escribe un BOOL donde se le dice, y `si` lo es.
    let bien = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut si).cast(), 0) };
    bien != 0 && si == 0
}

/// Unos segundos desde 1970, pasados a la hora de este ordenador. Si Windows no lo dice, se quedan como están.
pub fn de_aqui(segundos: u64) -> u64 {
    /// Windows cuenta desde 1601, de diez millones en diez millones por segundo.
    const DE_1601_A_1970: u64 = 11_644_473_600;
    const POR_SEGUNDO: u64 = 10_000_000;
    let suyo = (segundos + DE_1601_A_1970) * POR_SEGUNDO;
    let (suyo, mut nuestro) = (
        FILETIME { dwLowDateTime: suyo as u32, dwHighDateTime: (suyo >> 32) as u32 },
        FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
    );
    // SAFETY: las dos son nuestras y viven hasta que contesta.
    if unsafe { FileTimeToLocalFileTime(&raw const suyo, &raw mut nuestro) } == 0 {
        return segundos;
    }
    let nuestro = (u64::from(nuestro.dwHighDateTime) << 32) | u64::from(nuestro.dwLowDateTime);
    (nuestro / POR_SEGUNDO).saturating_sub(DE_1601_A_1970)
}

/// Trae delante el Lup que ya está abierto.
pub fn trae_el_abierto(titulo: &str) -> bool {
    // Con el tipo de ventana además del título: el Explorador abierto en una carpeta «Lup» se llama igual.
    let [tipo, titulo] = ["Zed::Window", titulo].map(|t| t.encode_utf16().chain([0]).collect::<Vec<u16>>());
    // SAFETY: los dos textos acaban en cero y viven toda la llamada; una ventana que ya no está se ignora.
    unsafe {
        let ventana = FindWindowW(tipo.as_ptr(), titulo.as_ptr());
        if ventana.is_null() {
            return false;
        }
        // Puede estar cerrada a la vista, con las IA trabajando.
        if IsWindowVisible(ventana) == 0 {
            ShowWindow(ventana, SW_SHOW);
        }
        if IsIconic(ventana) != 0 {
            ShowWindow(ventana, SW_RESTORE);
        }
        SetForegroundWindow(ventana) != 0
    }
}

/// Un aviso de Windows, para cuando aún no hay ventana donde decirlo. Si se quiere volver a probar.
pub fn avisa_y_reintenta(titulo: &str, dice: &str) -> bool {
    let [titulo, dice] = [titulo, dice].map(|t| t.encode_utf16().chain([0]).collect::<Vec<u16>>());
    // SAFETY: los dos textos acaban en cero y viven toda la llamada, que no vuelve hasta que se contesta.
    let dicho = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            dice.as_ptr(),
            titulo.as_ptr(),
            MB_RETRYCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND,
        )
    };
    dicho == IDRETRY
}

/// Con lo que Windows llama a una ventana. Cero, si no tiene.
pub fn asa(ventana: &gpui_kit::Window) -> isize {
    match HasWindowHandle::window_handle(ventana).map(|asa| asa.as_raw()) {
        Ok(RawWindowHandle::Win32(asa)) => asa.hwnd.get(),
        _ => 0,
    }
}

/// Cierra la ventana solo a la vista: el programa sigue. Sin esperar a que lo haga, que puede ser la que está atendiendo.
pub fn esconde(asa: isize) {
    // SAFETY: si la ventana ya no está, Windows no hace nada.
    unsafe { ShowWindowAsync(asa as _, SW_HIDE) };
}

pub fn ensena(asa: isize) {
    // SAFETY: si la ventana ya no está, Windows no hace nada.
    unsafe { ShowWindowAsync(asa as _, SW_SHOW) };
}

/// Para las pruebas: enseña la ventana en ese sitio (izquierda, arriba, ancho y alto), aunque quede
/// fuera de la pantalla, y sin ponerla delante. El motor gráfico no deja abrirla ahí directamente.
pub fn aparta(asa: isize, [x, y, ancho, alto]: [i32; 4]) {
    // SAFETY: si la ventana ya no está, Windows no hace nada.
    unsafe {
        SetWindowPos(
            asa as _,
            std::ptr::null_mut(),
            x,
            y,
            ancho,
            alto,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
        );
    }
}

/// Uno o varios programas y todo lo que hayan abierto, para poder cerrarlos a la vez.
pub struct Atadura(HANDLE);

// SAFETY: es un identificador del sistema: no apunta a memoria nuestra y vale en cualquier hilo.
unsafe impl Send for Atadura {}
unsafe impl Sync for Atadura {}

impl Drop for Atadura {
    fn drop(&mut self) {
        // SAFETY: es suyo y nadie más lo cierra.
        unsafe { CloseHandle(self.0) };
    }
}

impl Atadura {
    /// `hasta_soltarla` es que se cierran solos en cuanto se suelta, aunque sea porque Lup se ha cerrado de golpe.
    fn nueva(hasta_soltarla: bool) -> Self {
        Self::con(hasta_soltarla, JOB_OBJECT_LIMIT_BREAKAWAY_OK)
    }

    /// Lo que abra el programa va por libre.
    fn solo_a_el(hasta_soltarla: bool) -> Self {
        Self::con(hasta_soltarla, JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK)
    }

    fn con(hasta_soltarla: bool, deja: u32) -> Self {
        let cierra = if hasta_soltarla { JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE } else { 0 };
        // SAFETY: sin nombre ni permisos especiales; la estructura es la que pide esa llamada.
        unsafe {
            let atadura = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut limites: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            // Sin este permiso, a un programa que pide ir por libre Windows no le deja ni abrirse.
            limites.BasicLimitInformation.LimitFlags = cierra | deja;
            SetInformationJobObject(
                atadura,
                JobObjectExtendedLimitInformation,
                (&raw const limites).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            Self(atadura)
        }
    }

    /// Abre un programa atado aquí. Devuelve también una atadura solo para él.
    fn abre(&self, orden: &mut Command, suya: Atadura) -> std::io::Result<(Child, Atadura)> {
        // Nace parado y echa a andar cuando ya está atado: lo que abriera antes se quedaría suelto.
        let mut hijo = orden.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED).spawn()?;
        // SAFETY: los identificadores del programa y de su hilo viven lo que `hijo`.
        let anda = unsafe {
            AssignProcessToJobObject(self.0, hijo.as_raw_handle());
            AssignProcessToJobObject(suya.0, hijo.as_raw_handle());
            ResumeThread(hijo.main_thread_handle().as_raw_handle()) != u32::MAX
        };
        if anda {
            return Ok((hijo, suya));
        }
        let error = std::io::Error::last_os_error();
        hijo.kill().ok();
        Err(error)
    }

    /// Los cierra sin darles tiempo a nada.
    pub fn corta(&self) {
        // SAFETY: es suya y sigue sin soltar.
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

/// Abre un programa atado a este: al cerrarse Lup, aunque sea de golpe, se cierran él y lo que haya abierto. Con la
/// atadura que devuelve se pueden cerrar antes.
pub fn abre_atado(orden: &mut Command) -> std::io::Result<(Child, Atadura)> {
    static TODOS: OnceLock<Atadura> = OnceLock::new();
    TODOS.get_or_init(|| Atadura::nueva(true)).abre(orden, Atadura::nueva(false))
}

/// Lo mismo, pero lo que abra él no se cierra con Lup ni con él: al entrar con una cuenta es el navegador de la
/// persona, con todas sus pestañas.
pub fn abre_solo(orden: &mut Command) -> std::io::Result<(Child, Atadura)> {
    static SOLOS: OnceLock<Atadura> = OnceLock::new();
    SOLOS.get_or_init(|| Atadura::solo_a_el(true)).abre(orden, Atadura::solo_a_el(false))
}

/// Cierra un proceso, sin darle tiempo a nada.
pub fn cierra(pid: u32) {
    // SAFETY: el identificador se cierra aquí mismo; si ya no está, Windows no da ninguno.
    unsafe {
        let proceso = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !proceso.is_null() {
            TerminateProcess(proceso, 1);
            CloseHandle(proceso);
        }
    }
}

/// Cuándo arrancó ese proceso, como lo cuenta Windows, si sigue en marcha.
pub fn nacio(numero: u32) -> Option<u64> {
    // SAFETY: el identificador se cierra aquí mismo y los números que se rellenan son de esta función.
    unsafe {
        let proceso = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, numero);
        if proceso.is_null() {
            return None;
        }
        let (mut salida, mut horas) = (0, [FILETIME::default(); 4]);
        let [nace, muere, nucleo, suyo] = &mut horas;
        let bien = GetExitCodeProcess(proceso, &mut salida) != 0
            && GetProcessTimes(proceso, nace, muere, nucleo, suyo) != 0;
        CloseHandle(proceso);
        (bien && salida == STILL_ACTIVE as u32)
            .then_some(u64::from(horas[0].dwHighDateTime) << 32 | u64::from(horas[0].dwLowDateTime))
    }
}

/// Un proceso que ha abierto otro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hijo {
    pub pid: u32,
    /// El nombre del archivo, con su `.exe`.
    pub programa: String,
}

/// Los procesos que ha abierto ese y siguen en marcha, del más viejo al más nuevo. Los que hayan
/// abierto ellos no salen: se pregunta por cada uno.
pub fn hijos(pid: u32) -> Vec<Hijo> {
    los_de(pid, procesos(), nacio)
}

/// Todos los que hay ahora mismo, cada uno con el número del que lo abrió.
fn procesos() -> Vec<(u32, Hijo)> {
    let mut todos = vec![];
    // SAFETY: la foto se cierra aquí mismo y la ficha, que dice cuánto mide, es de esta función.
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if foto == INVALID_HANDLE_VALUE {
            return todos;
        }
        let mut ficha = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut hay = Process32FirstW(foto, &mut ficha) != 0;
        while hay {
            let nombre = ficha.szExeFile.split(|letra| *letra == 0).next().unwrap_or_default();
            let programa = String::from_utf16_lossy(nombre);
            todos.push((ficha.th32ParentProcessID, Hijo { pid: ficha.th32ProcessID, programa }));
            hay = Process32NextW(foto, &mut ficha) != 0;
        }
        CloseHandle(foto);
    }
    todos
}

/// Lo mismo en números: cada proceso detrás del que lo abrió.
pub fn de_quien_es_cada_uno() -> Vec<(u32, u32)> {
    procesos().into_iter().map(|(de, hijo)| (de, hijo.pid)).collect()
}

/// Windows reutiliza los números y no corrige el del padre cuando este acaba: quien nació antes que
/// su supuesto padre es de otro que se llamaba igual.
fn los_de(padre: u32, procesos: Vec<(u32, Hijo)>, nacio: impl Fn(u32) -> Option<u64>) -> Vec<Hijo> {
    let Some(el_padre) = nacio(padre) else { return vec![] };
    let mut suyos: Vec<(u64, Hijo)> = procesos
        .into_iter()
        .filter(|(de, _)| *de == padre)
        .filter_map(|(_, hijo)| Some((nacio(hijo.pid).filter(|suyo| *suyo >= el_padre)?, hijo)))
        .collect();
    suyos.sort_by_key(|(cuando, _)| *cuando);
    suyos.into_iter().map(|(_, hijo)| hijo).collect()
}

/// La fecha y la hora del reloj de la persona, para el nombre de un archivo: «2026-12-26-194512».
pub fn fecha_y_hora() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(hora: *mut SYSTEMTIME);
    }
    let mut hora = SYSTEMTIME::default();
    // SAFETY: solo rellena la estructura que se le da.
    unsafe { GetLocalTime(&mut hora) };
    let SYSTEMTIME { wYear, wMonth, wDay, wHour, wMinute, wSecond, .. } = hora;
    format!("{wYear}-{wMonth:02}-{wDay:02}-{wHour:02}{wMinute:02}{wSecond:02}")
}

/// Lo que le queda libre al disco de esa carpeta, aunque ella aún no exista.
pub fn libre(carpeta: &Path) -> Option<u64> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(carpeta: *const u16, para_mi: *mut u64, total: *mut u64, libre: *mut u64) -> i32;
    }
    let la_que_hay = carpeta.ancestors().find(|carpeta| carpeta.is_dir())?;
    let ruta: Vec<u16> = la_que_hay.as_os_str().encode_wide().chain([0]).collect();
    let mut libre = 0;
    let nada = std::ptr::null_mut();
    // SAFETY: la ruta acaba en cero y vive toda la llamada; lo que no se pide va vacío, como dice Windows.
    let bien = unsafe { GetDiskFreeSpaceExW(ruta.as_ptr(), &raw mut libre, nada, nada) };
    (bien != 0).then_some(libre)
}

/// Mientras haya uno, el ordenador no se duerme solo. La pantalla sí se apaga.
pub struct Despierto;

static DESPIERTOS: AtomicUsize = AtomicUsize::new(0);

impl Despierto {
    pub fn nuevo() -> Self {
        if DESPIERTOS.fetch_add(1, Ordering::Relaxed) == 0 {
            que_no_se_duerma(true);
        }
        Self
    }
}

impl Drop for Despierto {
    fn drop(&mut self) {
        if DESPIERTOS.fetch_sub(1, Ordering::Relaxed) == 1 {
            que_no_se_duerma(false);
        }
    }
}

/// Vale para el hilo que lo pide y mientras viva: aquí, siempre el de la ventana.
fn que_no_se_duerma(si: bool) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(como: u32) -> u32;
    }
    const DESDE_AHORA: u32 = 0x8000_0000;
    const EL_SISTEMA: u32 = 1;
    // SAFETY: solo recibe unas marcas.
    unsafe { SetThreadExecutionState(if si { DESDE_AHORA | EL_SISTEMA } else { DESDE_AHORA }) };
}

#[cfg(test)]
mod pruebas {
    use std::process::{Child, Stdio};
    use std::time::Duration;

    use super::*;

    #[test]
    fn la_hora_de_aqui_es_la_que_dice_windows() {
        let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let de_dia = de_aqui(ahora) % 86_400;
        // «2026-12-27-214005»
        let dicha = fecha_y_hora();
        let hora: u64 = dicha[dicha.len() - 6..].parse().unwrap();
        let dicha = hora / 10_000 * 3_600 + hora / 100 % 100 * 60 + hora % 100;
        // Entre una y otra puede haber cambiado el segundo, y a medianoche, el día.
        assert!((dicha + 86_400 - de_dia) % 86_400 <= 2, "{dicha} y {de_dia}");
    }

    fn hasta_que(se_cumple: impl Fn() -> bool) -> bool {
        (0..100).any(|_| se_cumple() || { std::thread::sleep(Duration::from_millis(50)); false })
    }

    /// Un programa de verdad, sin ventana, que se queda esperando una tecla.
    fn uno_que_espera() -> Child {
        crate::motor::orden_sin_ventana("cmd".as_ref())
            .args(["/c", "pause"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn un_proceso_acabado_no_sigue_en_marcha() {
        let mio = nacio(std::process::id()).expect("este está en marcha");
        let mut hijo = uno_que_espera();
        let suyo = nacio(hijo.id()).expect("el hijo está en marcha");
        assert!(suyo >= mio);
        hijo.kill().unwrap();
        hijo.wait().unwrap();
        // Windows aún se acuerda de él, porque aquí se guarda su identificador.
        assert_eq!(nacio(hijo.id()), None);
    }

    #[test]
    fn un_hijo_sale_mientras_esta_en_marcha() {
        let mut hijo = uno_que_espera();
        let suyo = Hijo { pid: hijo.id(), programa: "cmd.exe".into() };
        let con_el = hijos(std::process::id());
        hijo.kill().unwrap();
        hijo.wait().unwrap();
        assert!(con_el.contains(&suyo), "{con_el:?}");
        let sin_el = hijos(std::process::id());
        assert!(!sin_el.contains(&suyo), "{sin_el:?}");
    }

    #[test]
    fn al_soltar_la_atadura_se_cierran_el_programa_y_lo_que_ha_abierto() {
        // Como muchas IA: un programa que solo abre a otro.
        let mut orden = crate::motor::orden_sin_ventana("cmd".as_ref());
        orden.args(["/c", "ping", "-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null());
        let atadura = Atadura::nueva(true);
        let (hijo, _suya) = atadura.abre(&mut orden, Atadura::nueva(false)).unwrap();
        let suyo = hijo.id();
        let el_de_detras = || hijos(suyo).into_iter().find(|hijo| hijo.programa.eq_ignore_ascii_case("ping.exe"));
        assert!(hasta_que(|| el_de_detras().is_some()), "no ha llegado a abrir al otro");
        let detras = el_de_detras().unwrap().pid;
        drop(atadura);
        assert!(hasta_que(|| nacio(suyo).is_none()), "sigue el programa");
        assert!(hasta_que(|| nacio(detras).is_none()), "sigue lo que había abierto");
    }

    #[test]
    fn al_entrar_con_una_cuenta_el_navegador_que_se_abre_no_se_cierra_con_lup() {
        let mut orden = crate::motor::orden_sin_ventana("cmd".as_ref());
        orden.args(["/c", "ping", "-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null());
        let solos = Atadura::solo_a_el(true);
        let (hijo, suya) = solos.abre(&mut orden, Atadura::solo_a_el(false)).unwrap();
        let suyo = hijo.id();
        let el_navegador = || hijos(suyo).into_iter().find(|hijo| hijo.programa.eq_ignore_ascii_case("ping.exe"));
        assert!(hasta_que(|| el_navegador().is_some()), "no ha llegado a abrirlo");
        let navegador = el_navegador().unwrap().pid;
        suya.corta();
        drop(solos);
        assert!(hasta_que(|| nacio(suyo).is_none()), "sigue el programa");
        std::thread::sleep(Duration::from_millis(300));
        assert!(nacio(navegador).is_some(), "se ha llevado por delante el navegador");
        cierra(navegador);
        assert!(hasta_que(|| nacio(navegador).is_none()), "no se deja cerrar");
    }

    #[test]
    fn un_numero_reutilizado_no_hereda_los_hijos_de_otro() {
        let proceso = |pid, padre, programa: &str| (padre, Hijo { pid, programa: programa.into() });
        let todos = vec![
            proceso(5, 1, "padre.exe"),
            proceso(9, 5, "el segundo.exe"),
            proceso(7, 5, "el primero.exe"),
            // Nació antes que el 5 de ahora: lo abrió otro que también se llamaba 5.
            proceso(8, 5, "de otro.exe"),
            proceso(6, 5, "ya no está.exe"),
            proceso(4, 7, "nieto.exe"),
        ];
        let nacio = |pid| [(5, 100), (9, 130), (7, 120), (8, 40), (4, 140)].iter().find(|n| n.0 == pid).map(|n| n.1);
        let suyos: Vec<u32> = los_de(5, todos.clone(), nacio).iter().map(|hijo| hijo.pid).collect();
        assert_eq!(suyos, [7, 9]);
        // De uno que ya no está no se sabe cuándo nació: no se le cuenta ninguno.
        assert_eq!(los_de(5, todos, |pid| (pid != 5).then_some(200)), []);
    }

    #[test]
    fn dice_lo_que_queda_libre_en_el_disco() {
        let aqui = std::env::temp_dir();
        assert!(libre(&aqui).unwrap() > 0);
        assert!(libre(&aqui.join("aún no existe").join("ni esta")).unwrap() > 0);
        assert_eq!(libre("Q:/no hay".as_ref()), None);
    }

    #[test]
    fn la_fecha_y_la_hora_valen_para_un_nombre_de_archivo() {
        let ahora = fecha_y_hora();
        let trozos: Vec<u32> = ahora.split('-').filter_map(|trozo| trozo.parse().ok()).collect();
        assert_eq!((ahora.len(), trozos.len()), ("2026-12-26-194512".len(), 4), "{ahora}");
        assert!(trozos[0] >= 2026 && (1..=12).contains(&trozos[1]) && (1..=31).contains(&trozos[2]), "{ahora}");
    }
}
