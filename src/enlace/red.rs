// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La red de casa: en qué dirección está este ordenador, y si Windows la tiene por pública. Aquí solo se mira.

use std::ffi::{CStr, c_void};
use std::net::Ipv4Addr;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::SysFreeString;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows_sys::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows_sys::core::{GUID, HRESULT};

/// Dónde se escucha: una dirección y hasta dónde llega su red.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Casa {
    pub ip: Ipv4Addr,
    pub largo: u8,
}

impl Casa {
    /// En las pruebas no se abre nada a la red: solo a este mismo ordenador.
    pub fn vale(self) -> bool {
        if cfg!(any(test, feature = "manejo")) { self.ip.is_loopback() } else { es_de_casa(self) }
    }

    pub fn es_de_aqui(self, otro: Ipv4Addr) -> bool {
        let mascara = u32::MAX << (32 - u32::from(self.largo.clamp(8, 32)));
        u32::from(self.ip) & mascara == u32::from(otro) & mascara
    }
}

/// Las que en internet no llevan a ningún sitio. Con una red que lo abarcase todo, «los de la misma red» sería cualquiera.
fn es_de_casa(casa: Casa) -> bool {
    casa.ip.is_private() && (8..=30).contains(&casa.largo)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    DeCasa,
    Publica,
    /// Windows no lo dice. Se trata como pública.
    NoSeSabe,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Red {
    pub casa: Casa,
    pub clase: Clase,
    /// El nombre que le da Windows, que en una wifi es el suyo.
    pub nombre: String,
    /// Para saber si sigue siendo la misma: en dos sitios se puede tener la misma dirección.
    pub cual: String,
}

/// La red en la que está. Nada, si no hay ninguna de casa. Tarda: nunca desde la ventana.
pub fn busca() -> Option<Red> {
    if cfg!(any(test, feature = "manejo")) {
        return de_mentira(std::env::var("LUP_RED").ok().as_deref());
    }
    let (casa, tarjeta) = la_mejor(tarjetas())?;
    let (clase, nombre, cual) = lo_que_dice_windows(&tarjeta).unwrap_or((Clase::NoSeSabe, String::new(), String::new()));
    Some(Red { casa, clase, nombre, cual })
}

fn de_mentira(que: Option<&str>) -> Option<Red> {
    let clase = match que {
        Some("ninguna") => return None,
        Some("publica") => Clase::Publica,
        _ => Clase::DeCasa,
    };
    Some(Red { casa: Casa { ip: Ipv4Addr::LOCALHOST, largo: 8 }, clase, nombre: "Casa".into(), cual: String::new() })
}

struct Tarjeta {
    /// Como la llama Windows por dentro: `{…}`.
    cual: String,
    /// Cable o wifi, encendida.
    de_verdad: bool,
    /// Da a algún sitio: las de las máquinas virtuales, no.
    con_salida: bool,
    /// Cuanto menos, antes la usa Windows.
    turno: u32,
    casas: Vec<Casa>,
}

fn la_mejor(tarjetas: Vec<Tarjeta>) -> Option<(Casa, String)> {
    let mut valen: Vec<_> = tarjetas.into_iter().filter(|una| una.de_verdad && una.con_salida).collect();
    valen.sort_by_key(|una| una.turno);
    valen.into_iter().find_map(|una| Some((*una.casas.iter().find(|casa| es_de_casa(**casa))?, una.cual)))
}

fn tarjetas() -> Vec<Tarjeta> {
    const CABLE: u32 = 6;
    const WIFI: u32 = 71;
    const ENCENDIDA: i32 = 1;
    let como = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    // De 8 en 8 bytes, para que quede alineado. Si no cabe, Windows dice cuánto hace falta.
    let mut sitio = vec![0u64; 4 * 1024];
    for _ in 0..3 {
        let mut mide = (sitio.len() * 8) as u32;
        let primera = sitio.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: `sitio` mide lo que se dice, y Windows solo escribe dentro.
        let fallo = unsafe { GetAdaptersAddresses(u32::from(AF_INET), como, std::ptr::null(), primera, &raw mut mide) };
        match fallo {
            0 => break,
            111 => sitio = vec![0; mide as usize / 8 + 1],
            _ => return vec![],
        }
    }
    let mut salen = vec![];
    let mut esta = sitio.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    // SAFETY: es una lista que Windows acaba de dejar en `sitio`, y cada puntero lleva a otro trozo de ahí o es nulo.
    unsafe {
        // El primero va a ceros si no hay ninguna.
        while let Some(una) = esta.as_ref().filter(|una| !una.AdapterName.is_null()) {
            let mut casas = vec![];
            let mut direccion = una.FirstUnicastAddress;
            while let Some(suya) = direccion.as_ref() {
                let donde = suya.Address.lpSockaddr;
                if !donde.is_null() && (*donde).sa_family == AF_INET {
                    let ip = (*donde.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr;
                    casas.push(Casa { ip: Ipv4Addr::from(u32::from_be(ip)), largo: suya.OnLinkPrefixLength });
                }
                direccion = suya.Next;
            }
            salen.push(Tarjeta {
                cual: CStr::from_ptr(una.AdapterName.cast()).to_string_lossy().into_owned(),
                de_verdad: matches!(una.IfType, CABLE | WIFI) && una.OperStatus == ENCENDIDA,
                con_salida: !una.FirstGatewayAddress.is_null(),
                turno: una.Ipv4Metric,
                casas,
            });
            esta = una.Next;
        }
    }
    salen
}

// ---------------------------------------------------------------------------------------------
// Pública o de casa: lo sabe la lista de redes de Windows, que solo se deja preguntar así

type Puntero = *mut c_void;

struct Suyo(Puntero);

impl Drop for Suyo {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: todo lo que da Windows así empieza por las mismas tres funciones, y la tercera lo suelta.
            unsafe { funcion::<unsafe extern "system" fn(Puntero) -> u32>(self.0, 2)(self.0) };
        }
    }
}

/// # Safety
/// `de` lo ha dado Windows y sigue vivo, y su función número `n` es una `F`.
unsafe fn funcion<F: Copy>(de: Puntero, n: usize) -> F {
    const { assert!(size_of::<F>() == size_of::<Puntero>()) };
    // SAFETY: lo primero que hay en `de` es la tabla de sus funciones, una detrás de otra.
    unsafe { std::mem::transmute_copy(&*(*de.cast::<*const Puntero>()).add(n)) }
}

fn lo_que_dice_windows(tarjeta: &str) -> Option<(Clase, String, String)> {
    let tarjeta = tarjeta.to_owned();
    // En un hilo propio: el de quien llama puede tener esto preparado de otra manera.
    std::thread::spawn(move || {
        // SAFETY: es un hilo recién hecho, y todo lo que se pide se suelta antes de despedirse.
        unsafe {
            if CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32) < 0 {
                return None;
            }
            let dice = pregunta_por(&tarjeta);
            CoUninitialize();
            dice
        }
    })
    .join()
    .ok()?
}

/// # Safety
/// En un hilo que ya haya llamado a `CoInitializeEx`.
unsafe fn pregunta_por(tarjeta: &str) -> Option<(Clase, String, String)> {
    const LISTA: GUID = GUID::from_u128(0xdcb00c01_570f_4a9b_8d69_199fdba5723b);
    const COMO_LISTA: GUID = GUID::from_u128(0xdcb00000_570f_4a9b_8d69_199fdba5723b);
    type Da = unsafe extern "system" fn(Puntero, *mut Puntero) -> HRESULT;
    type DaUna = unsafe extern "system" fn(Puntero, u32, *mut Puntero, *mut u32) -> HRESULT;
    type DaGuid = unsafe extern "system" fn(Puntero, *mut GUID) -> HRESULT;
    type DaNumero = unsafe extern "system" fn(Puntero, *mut i32) -> HRESULT;
    // Los números son los sitios de cada función en `netlistmgr.h`: tres de IUnknown y cuatro de IDispatch, y las suyas.
    const LAS_CONEXIONES: usize = 9;
    const LA_SIGUIENTE: usize = 8;
    const SU_RED: usize = 7;
    const SU_TARJETA: usize = 12;
    const SU_NOMBRE: usize = 7;
    const CUAL_ES: usize = 11;
    const SU_CLASE: usize = 18;
    // SAFETY: los punteros los da Windows, son de lo que se le pide y viven hasta el final.
    unsafe {
        let mut lista = Suyo(null_mut());
        bien(CoCreateInstance(&LISTA, null_mut(), CLSCTX_ALL, &COMO_LISTA, &mut lista.0))?;
        let mut todas = Suyo(null_mut());
        bien(funcion::<Da>(lista.0, LAS_CONEXIONES)(lista.0, &mut todas.0))?;
        loop {
            let (mut una, mut dadas) = (Suyo(null_mut()), 0);
            bien(funcion::<DaUna>(todas.0, LA_SIGUIENTE)(todas.0, 1, &mut una.0, &mut dadas))?;
            if dadas == 0 || una.0.is_null() {
                return None;
            }
            let mut suya = GUID::from_u128(0);
            bien(funcion::<DaGuid>(una.0, SU_TARJETA)(una.0, &mut suya))?;
            if !en_letras(&suya).eq_ignore_ascii_case(tarjeta) {
                continue;
            }
            let mut red = Suyo(null_mut());
            bien(funcion::<Da>(una.0, SU_RED)(una.0, &mut red.0))?;
            let (mut clase, mut cual, mut nombre) = (0, GUID::from_u128(0), null_mut());
            bien(funcion::<DaNumero>(red.0, SU_CLASE)(red.0, &mut clase))?;
            bien(funcion::<DaGuid>(red.0, CUAL_ES)(red.0, &mut cual))?;
            bien(funcion::<Da>(red.0, SU_NOMBRE)(red.0, &mut nombre))?;
            // 0 es pública; 1, privada, y 2, la de una empresa, que Windows también cuida.
            let clase = if matches!(clase, 1 | 2) { Clase::DeCasa } else { Clase::Publica };
            return Some((clase, coge_el_texto(nombre), en_letras(&cual)));
        }
    }
}

fn bien(codigo: HRESULT) -> Option<()> {
    (codigo >= 0).then_some(())
}

/// # Safety
/// `texto` es un BSTR que ha dado Windows, o nulo. Aquí se le devuelve.
unsafe fn coge_el_texto(texto: Puntero) -> String {
    if texto.is_null() {
        return String::new();
    }
    // SAFETY: un BSTR acaba en cero, y es de quien lo recibe.
    unsafe {
        let letras = texto.cast::<u16>();
        let largo = (0..256).take_while(|i| *letras.add(*i) != 0).count();
        let dice = String::from_utf16_lossy(std::slice::from_raw_parts(letras, largo));
        SysFreeString(letras);
        dice
    }
}

fn en_letras(g: &GUID) -> String {
    let d = g.data4;
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn casa(ip: [u8; 4], largo: u8) -> Casa {
        Casa { ip: ip.into(), largo }
    }

    #[test]
    fn solo_las_direcciones_de_casa_y_nunca_todas() {
        for (ip, largo) in [([192, 168, 1, 20], 24), ([10, 0, 0, 4], 8), ([172, 16, 5, 1], 12)] {
            assert!(es_de_casa(casa(ip, largo)), "{ip:?}");
        }
        for (ip, largo) in [
            ([0, 0, 0, 0], 0),
            ([8, 8, 8, 8], 24),
            ([127, 0, 0, 1], 8),
            ([169, 254, 1, 1], 16),
            ([100, 64, 0, 1], 10),
            ([172, 32, 0, 1], 12),
            ([192, 168, 1, 20], 0),
            ([192, 168, 1, 20], 32),
        ] {
            assert!(!es_de_casa(casa(ip, largo)), "{ip:?}/{largo}");
        }
    }

    #[test]
    fn los_de_otra_red_no_son_de_aqui() {
        let casa = casa([192, 168, 1, 20], 24);
        assert!(casa.es_de_aqui([192, 168, 1, 77].into()) && casa.es_de_aqui(casa.ip));
        assert!(!casa.es_de_aqui([192, 168, 2, 77].into()) && !casa.es_de_aqui([8, 8, 8, 8].into()));
    }

    #[test]
    fn en_las_pruebas_no_se_abre_nada_a_la_red() {
        assert!(!casa([192, 168, 1, 20], 24).vale());
        assert!(busca().unwrap().casa.vale());
        assert!(super::super::servidor::Servidor::enciende(
            casa([192, 168, 1, 20], 24),
            String::new(),
            super::super::moviles::Moviles::abre(super::super::moviles::pruebas::carpeta(), 0)
        )
        .is_err());
    }

    #[test]
    fn se_elige_la_que_da_a_algun_sitio() {
        let tarjeta = |cual: &str, de_verdad, con_salida, turno, ip| Tarjeta {
            cual: cual.into(),
            de_verdad,
            con_salida,
            turno,
            casas: vec![casa([169, 254, 0, 9], 16), casa(ip, 24)],
        };
        let hay = vec![
            tarjeta("virtual", true, false, 1, [172, 20, 0, 1]),
            tarjeta("vpn", false, true, 2, [10, 8, 0, 2]),
            tarjeta("wifi", true, true, 50, [192, 168, 1, 20]),
            tarjeta("cable", true, true, 25, [192, 168, 1, 21]),
        ];
        assert_eq!(la_mejor(hay), Some((casa([192, 168, 1, 21], 24), "cable".into())));
        assert_eq!(la_mejor(vec![tarjeta("internet", true, true, 1, [80, 1, 2, 3])]), None);
    }

    /// Solo mira: ni escucha ni cambia nada. Lo que salga depende del ordenador, así que solo se comprueba que tenga sentido.
    #[test]
    fn windows_contesta_por_la_red_de_este_ordenador() {
        let Some((casa, tarjeta)) = la_mejor(tarjetas()) else { return };
        assert!(es_de_casa(casa), "{casa:?}");
        assert!(tarjeta.starts_with('{') && tarjeta.ends_with('}'));
        let (_, _, cual) = lo_que_dice_windows(&tarjeta).expect("Windows conoce la red en la que está");
        assert_eq!(cual.len(), 38);
    }
}
