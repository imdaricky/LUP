// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El lobo de junto al reloj de Windows: dice cuántas trabajan y cuántas te esperan, y es por donde se vuelve cuando la
//! ventana está cerrada.

/// Lo que se ha pulsado en él.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pide {
    Abre,
    Sale,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cuantas {
    pub trabajan: usize,
    pub esperan: usize,
}

impl Cuantas {
    /// «2 trabajando, 1 te espera».
    pub fn dicho(self) -> String {
        let trabajan = match self.trabajan {
            0 => None,
            cuantas => Some(t!("{cuantas} trabajando")),
        };
        let esperan = match self.esperan {
            0 => None,
            1 => Some(t!("1 te espera").to_string()),
            cuantas => Some(t!("{cuantas} te esperan")),
        };
        let partes: Vec<String> = trabajan.into_iter().chain(esperan).collect();
        if partes.is_empty() { t!("Nadie está trabajando").into() } else { partes.join(", ") }
    }

    fn al_salir(self) -> String {
        match self.trabajan + self.esperan {
            0 => t!("Salir").into(),
            1 => t!("Salir (se pararía 1)").into(),
            cuantas => t!("Salir (se pararían {cuantas})"),
        }
    }
}

#[cfg(windows)]
pub use de_windows::Bandeja;
use crate::idioma::t;

#[cfg(windows)]
mod de_windows {
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::thread::JoinHandle;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
        GWLP_WNDPROC, GetCursorPos, GetMessageW, GetSystemMetrics, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR,
        LoadIconW, LoadImageW, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterWindowMessageW,
        SM_CXSMICON, SM_CYSMICON, SetForegroundWindow, SetMenuDefaultItem, SetWindowLongPtrW, TPM_NONOTIFY, TPM_RETURNCMD,
        TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_DESTROY, WM_LBUTTONDBLCLK, WM_NULL, WM_RBUTTONUP,
    };

    use super::{Cuantas, Pide};

    const TOCADO: u32 = WM_APP + 1;
    const HA_CAMBIADO: u32 = WM_APP + 2;
    const ADIOS: u32 = WM_APP + 3;
    const ABRE: usize = 1;
    const SALE: usize = 2;

    /// Mientras exista, el lobo está junto al reloj.
    pub struct Bandeja {
        ventana: isize,
        dice: Arc<Mutex<Cuantas>>,
        puesta: Arc<AtomicBool>,
        hilo: Option<JoinHandle<()>>,
    }

    /// Lo que necesita quien atiende a Windows, que es el hilo que ha hecho la ventana y nadie más.
    struct Suyo {
        nombre: &'static str,
        dice: Arc<Mutex<Cuantas>>,
        puesta: Arc<AtomicBool>,
        avisa: smol::channel::Sender<Pide>,
        icono: HICON,
        /// Con esto dice el Explorador que ha vuelto a empezar y que hay que ponerlo otra vez.
        otra_vez: u32,
    }

    thread_local! {
        static SUYO: RefCell<Option<Suyo>> = const { RefCell::new(None) };
    }

    impl Bandeja {
        /// Nada, si Windows no deja.
        pub fn pon(nombre: &'static str, dice: Cuantas) -> Option<(Self, smol::channel::Receiver<Pide>)> {
            let (avisa, tocan) = smol::channel::unbounded();
            let (dice, puesta) = (Arc::new(Mutex::new(dice)), Arc::new(AtomicBool::new(false)));
            let (lista, espera) = mpsc::channel();
            // En su hilo: con el menú abierto, Windows no vuelve hasta que se elige algo.
            let hilo = std::thread::Builder::new().name("junto-al-reloj".into()).spawn({
                let (dice, puesta) = (dice.clone(), puesta.clone());
                move || atiende(nombre, dice, puesta, avisa, &lista)
            });
            let hilo = hilo.ok()?;
            let ventana = espera.recv().ok().filter(|ventana| *ventana != 0)?;
            Some((Self { ventana, dice, puesta, hilo: Some(hilo) }, tocan))
        }

        pub fn di(&self, cuantas: Cuantas) {
            if std::mem::replace(&mut *self.dice.lock().unwrap(), cuantas) != cuantas {
                // SAFETY: si la ventana ya no está, Windows no hace nada.
                unsafe { PostMessageW(self.ventana as HWND, HA_CAMBIADO, 0, 0) };
            }
        }

        /// Si Windows lo ha puesto de verdad: sin él, esconder la ventana la dejaría sin vuelta.
        pub fn esta(&self) -> bool {
            self.puesta.load(Ordering::Relaxed)
        }
    }

    impl Drop for Bandeja {
        fn drop(&mut self) {
            // SAFETY: si la ventana ya no está, Windows no hace nada.
            unsafe { PostMessageW(self.ventana as HWND, ADIOS, 0, 0) };
            // Hasta que lo quite: si el programa se va antes, el dibujo se queda ahí hasta pasarle el ratón por encima.
            self.hilo.take().map(JoinHandle::join);
        }
    }

    fn ancha(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain([0]).collect()
    }

    fn atiende(
        nombre: &'static str,
        dice: Arc<Mutex<Cuantas>>,
        puesta: Arc<AtomicBool>,
        avisa: smol::channel::Sender<Pide>,
        lista: &mpsc::Sender<isize>,
    ) {
        // Una de las que ya trae Windows, con otro que la atienda: así no hay que apuntar una clase nueva. Y suelta, no de
        // solo mensajes, que a esas el Explorador no les avisa cuando vuelve a empezar.
        // SAFETY: los textos acaban en cero y viven toda la llamada; la ventana, su icono y su hilo son de aquí.
        unsafe {
            let (clase, titulo) = (ancha("Static"), ancha(crate::idioma::t!("Lup junto al reloj")));
            let ventana = CreateWindowExW(
                0, clase.as_ptr(), titulo.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null(),
            );
            if ventana.is_null() {
                lista.send(0).ok();
                return;
            }
            let otra_vez = RegisterWindowMessageW(ancha("TaskbarCreated").as_ptr());
            SUYO.set(Some(Suyo { nombre, dice, puesta, avisa, icono: el_lobo(), otra_vez }));
            SetWindowLongPtrW(ventana, GWLP_WNDPROC, oye as *const () as isize);
            pinta(ventana, NIM_ADD);
            lista.send(ventana as isize).ok();
            let mut mensaje = MSG::default();
            while GetMessageW(&raw mut mensaje, null_mut(), 0, 0) > 0 {
                TranslateMessage(&raw const mensaje);
                DispatchMessageW(&raw const mensaje);
            }
        }
    }

    /// El del propio programa, del tamaño que se usa ahí.
    fn el_lobo() -> HICON {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetModuleHandleW(nombre: *const u16) -> *mut core::ffi::c_void;
        }
        const EL_SUYO: *const u16 = std::ptr::without_provenance(1);
        // SAFETY: sin nombre, es este mismo programa. Un número pequeño en vez de un texto es cómo se nombran sus dibujos.
        unsafe {
            let (ancho, alto) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let suyo = LoadImageW(GetModuleHandleW(null()), EL_SUYO, IMAGE_ICON, ancho, alto, LR_DEFAULTCOLOR);
            if suyo.is_null() { LoadIconW(null_mut(), IDI_APPLICATION) } else { suyo }
        }
    }

    fn pinta(ventana: HWND, como: u32) {
        SUYO.with_borrow(|suyo| {
            let Some(suyo) = suyo else { return };
            let mut ficha = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: ventana,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
                uCallbackMessage: TOCADO,
                hIcon: suyo.icono,
                ..Default::default()
            };
            let dice = ancha(&format!("{}: {}", suyo.nombre, suyo.dice.lock().unwrap().dicho()));
            let cabe = dice.len().min(ficha.szTip.len() - 1);
            ficha.szTip[..cabe].copy_from_slice(&dice[..cabe]);
            // SAFETY: la ficha dice cuánto mide y su texto acaba en cero.
            let bien = unsafe { Shell_NotifyIconW(como, &raw const ficha) } != 0;
            if como != NIM_DELETE {
                suyo.puesta.store(bien, Ordering::Relaxed);
            }
        });
    }

    fn avisa(pide: Pide) {
        SUYO.with_borrow(|suyo| {
            if let Some(suyo) = suyo {
                suyo.avisa.try_send(pide).ok();
            }
        });
    }

    fn el_menu(ventana: HWND) {
        let Some((nombre, cuantas)) = SUYO.with_borrow(|suyo| suyo.as_ref().map(|suyo| (suyo.nombre, *suyo.dice.lock().unwrap())))
        else {
            return;
        };
        // SAFETY: los textos acaban en cero y Windows los copia; el menú se quita aquí mismo.
        let elegido = unsafe {
            let menu = CreatePopupMenu();
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, ancha(&cuantas.dicho()).as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, ABRE, ancha(&crate::idioma::t!("Abrir {nombre}")).as_ptr());
            AppendMenuW(menu, MF_STRING, SALE, ancha(&cuantas.al_salir()).as_ptr());
            SetMenuDefaultItem(menu, ABRE as u32, 0);
            let mut donde = POINT::default();
            GetCursorPos(&raw mut donde);
            // Sin ponerse delante, el menú no se cierra al pulsar en otro sitio. Lo dice Windows, y lo de después también.
            SetForegroundWindow(ventana);
            let como = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
            let elegido = TrackPopupMenu(menu, como, donde.x, donde.y, 0, ventana, null());
            PostMessageW(ventana, WM_NULL, 0, 0);
            DestroyMenu(menu);
            elegido as usize
        };
        match elegido {
            ABRE => avisa(Pide::Abre),
            SALE => avisa(Pide::Sale),
            _ => {}
        }
    }

    unsafe extern "system" fn oye(ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match mensaje {
            TOCADO => match l as u32 {
                WM_LBUTTONDBLCLK => avisa(Pide::Abre),
                WM_RBUTTONUP => el_menu(ventana),
                _ => {}
            },
            HA_CAMBIADO => pinta(ventana, NIM_MODIFY),
            // SAFETY: es la ventana de este hilo.
            ADIOS => unsafe {
                DestroyWindow(ventana);
            },
            WM_DESTROY => {
                pinta(ventana, NIM_DELETE);
                // SAFETY: solo acaba el bucle de este hilo.
                unsafe { PostQuitMessage(0) };
            }
            otro if SUYO.with_borrow(|suyo| suyo.as_ref().is_some_and(|suyo| suyo.otra_vez == otro)) => pinta(ventana, NIM_ADD),
            // SAFETY: lo mismo que ha llegado, tal cual.
            _ => return unsafe { DefWindowProcW(ventana, mensaje, w, l) },
        }
        0
    }
}

#[cfg(not(windows))]
pub struct Bandeja;

#[cfg(not(windows))]
impl Bandeja {
    pub fn pon(_: &'static str, _: Cuantas) -> Option<(Self, smol::channel::Receiver<Pide>)> {
        None
    }

    pub fn di(&self, _: Cuantas) {}

    pub fn esta(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod pruebas {
    use super::Cuantas;

    #[test]
    fn dice_cuantas_trabajan_y_cuantas_esperan() {
        let dice = |trabajan, esperan| Cuantas { trabajan, esperan }.dicho();
        assert_eq!(dice(2, 1), "2 trabajando, 1 te espera");
        assert_eq!((dice(1, 0), dice(0, 2)), ("1 trabajando".into(), "2 te esperan".into()));
        assert_eq!(dice(0, 0), "Nadie está trabajando");
        let al_salir = |trabajan, esperan| Cuantas { trabajan, esperan }.al_salir();
        assert_eq!((al_salir(0, 0), al_salir(1, 0), al_salir(1, 2)), ("Salir".into(), "Salir (se pararía 1)".into(), "Salir (se pararían 3)".into()));
    }

    /// Se pone y se quita de verdad: un momento, y sin tocar nada más.
    #[cfg(windows)]
    #[test]
    fn el_lobo_se_pone_junto_al_reloj_y_se_quita() {
        use super::Bandeja;
        let (bandeja, _tocan) = Bandeja::pon("Lup (prueba)", Cuantas::default()).expect("Windows no deja hacer la ventana");
        bandeja.di(Cuantas { trabajan: 1, esperan: 0 });
        assert!(bandeja.esta(), "Windows no lo ha puesto");
        // Si no acabara su hilo, esto no volvería.
        drop(bandeja);
    }
}
