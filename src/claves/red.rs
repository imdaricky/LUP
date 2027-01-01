// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una petición por internet, con lo que ya trae Windows (WinHTTP): sin una librería más para esto.
//!
//! No sigue a donde le manden (una clave solo va a quien se la ha pedido), no guarda galletas y tiene tope de tiempo y
//! de tamaño. Tarda: nunca en el hilo de la ventana.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;

use crate::idioma::t;
use super::direccion::Direccion;

/// Lo que se espera a que alguien coja el teléfono.
const A_QUE_CONTESTE: i32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallo {
    /// No hay internet, o ese servidor no existe o no está.
    NoLlega,
    Tarda,
    /// Dice ser quien no es: a ese no se le manda una clave.
    NoSeFia,
    /// No se acaba nunca.
    Enorme,
}

impl Fallo {
    /// `quien` es a quien se llamaba.
    pub fn dicho(self, quien: &str) -> String {
        match self {
            Self::NoLlega => t!("No consigo llegar a {quien}. Mira si hay internet y si la dirección es esa."),
            Self::Tarda => t!("{quien} tarda demasiado en contestar."),
            Self::NoSeFia => t!("{quien} no demuestra ser quien dice, así que no le he mandado nada."),
            Self::Enorme => t!("Lo que manda {quien} no se acaba nunca. Lo he dejado."),
        }
    }
}

pub struct Peticion {
    pub a: Direccion,
    /// Lo que lleva dentro una clave se queda aquí, y esto no se deja imprimir.
    pub cabeceras: Vec<(&'static str, String)>,
    /// Con algo que mandar es una petición de las que se escriben, y va en JSON.
    pub cuerpo: Option<String>,
    pub paciencia: Duration,
    /// Lo más que se le deja contestar, en bytes.
    pub tope: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Respuesta {
    pub estado: u16,
    pub cuerpo: Vec<u8>,
}

impl Respuesta {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.cuerpo).unwrap_or_default()
    }
}

/// Algo que WinHTTP ha abierto y hay que cerrar.
struct Asa(*mut c_void);

impl Asa {
    fn nueva(abierta: *mut c_void) -> Result<Self, Fallo> {
        if abierta.is_null() { Err(que_ha_pasado()) } else { Ok(Self(abierta)) }
    }

    fn pon(&self, opcion: u32, valor: u32) {
        // SAFETY: el asa sigue abierta y las opciones que se ponen aquí son todas un número de cuatro bytes. Si alguna no
        // la conoce este Windows, se queda como viene.
        unsafe { WinHttpSetOption(self.0, opcion, (&raw const valor).cast(), size_of::<u32>() as u32) };
    }
}

impl Drop for Asa {
    fn drop(&mut self) {
        // SAFETY: es suya, y solo se cierra aquí.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn que_ha_pasado() -> Fallo {
    // SAFETY: solo pregunta por el último fallo de este hilo.
    match unsafe { GetLastError() } {
        ERROR_WINHTTP_TIMEOUT => Fallo::Tarda,
        ERROR_WINHTTP_SECURE_FAILURE
        | ERROR_WINHTTP_SECURE_CERT_CN_INVALID
        | ERROR_WINHTTP_SECURE_CERT_DATE_INVALID
        | ERROR_WINHTTP_SECURE_CERT_REVOKED
        | ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE => Fallo::NoSeFia,
        _ => Fallo::NoLlega,
    }
}

fn ancho(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}

fn bien(si: i32) -> Result<(), Fallo> {
    if si == 0 { Err(que_ha_pasado()) } else { Ok(()) }
}

/// En las fotos nadie sale a internet: todo va al servidor de mentira, que sabe a quién se llamaba por lo que va delante
/// de la ruta. Si no lo hay, es como no tener internet.
#[cfg(feature = "manejo")]
pub fn pide(peticion: &Peticion) -> Result<Respuesta, Fallo> {
    let mentira = std::env::var("LUP_INTERNET").map_err(|_| Fallo::NoLlega)?;
    let a = &peticion.a;
    let suya = Direccion::de(&mentira).map_err(|_| Fallo::NoLlega)?;
    llama(&Peticion {
        a: suya.con(&format!("/{}{}", a.servidor, a.ruta)),
        cabeceras: peticion.cabeceras.clone(),
        cuerpo: peticion.cuerpo.clone(),
        paciencia: peticion.paciencia,
        tope: peticion.tope,
    })
}

#[cfg(not(feature = "manejo"))]
pub fn pide(peticion: &Peticion) -> Result<Respuesta, Fallo> {
    llama(peticion)
}

fn llama(peticion: &Peticion) -> Result<Respuesta, Fallo> {
    /// Que venga comprimido, si quiere: gzip y deflate.
    const COMPRIMIDO: u32 = 3;
    let hasta = Instant::now() + peticion.paciencia;
    let a = &peticion.a;
    // A lo de casa se va derecho; a internet, por donde salga la persona.
    let por_donde = if a.es_de_casa() { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY };
    let (quien, servidor, ruta) = (ancho("Lup"), ancho(a.servidor.trim_matches(['[', ']'])), ancho(&a.ruta));
    let verbo = ancho(if peticion.cuerpo.is_some() { "POST" } else { "GET" });
    let nada = std::ptr::null();
    // SAFETY: todos los textos acaban en cero y viven hasta el final de la función, y cada asa se comprueba al abrirla y
    // se suelta después de las que cuelgan de ella.
    let (_sesion, _conexion, abierta) = unsafe {
        let sesion = Asa::nueva(WinHttpOpen(quien.as_ptr(), por_donde, nada, nada, 0))?;
        sesion.pon(WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3);
        let espera = i32::try_from(peticion.paciencia.as_millis()).unwrap_or(i32::MAX);
        bien(WinHttpSetTimeouts(sesion.0, A_QUE_CONTESTE, A_QUE_CONTESTE, espera, espera))?;
        let conexion = Asa::nueva(WinHttpConnect(sesion.0, servidor.as_ptr(), a.puerto, 0))?;
        let cifrada = if a.cifrada { WINHTTP_FLAG_SECURE } else { 0 };
        let abierta =
            Asa::nueva(WinHttpOpenRequest(conexion.0, verbo.as_ptr(), ruta.as_ptr(), nada, nada, std::ptr::null(), cifrada))?;
        (sesion, conexion, abierta)
    };
    abierta.pon(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER);
    // Sin esto, a quien pidiera un nombre se le podría contestar con el de la sesión de Windows.
    abierta.pon(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION);
    abierta.pon(WINHTTP_OPTION_DECOMPRESSION, COMPRIMIDO);

    let mut cabeceras: String = peticion.cabeceras.iter().map(|(nombre, valor)| format!("{nombre}: {valor}\r\n")).collect();
    if peticion.cuerpo.is_some() {
        cabeceras.push_str("Content-Type: application/json\r\n");
    }
    cabeceras.push_str("Accept: application/json\r\n");
    let cabeceras = ancho(&cabeceras);
    let cuerpo = peticion.cuerpo.as_deref().unwrap_or_default().as_bytes();
    let mide = u32::try_from(cuerpo.len()).map_err(|_| Fallo::Enorme)?;
    // SAFETY: las cabeceras miden lo que se dice, sin contar el cero del final, y tanto ellas como el cuerpo viven hasta
    // que se ha recibido la contestación.
    unsafe {
        let largo = (cabeceras.len() - 1) as u32;
        bien(WinHttpSendRequest(abierta.0, cabeceras.as_ptr(), largo, cuerpo.as_ptr().cast(), mide, mide, 0))?;
        bien(WinHttpReceiveResponse(abierta.0, std::ptr::null_mut()))?;
    }
    let (mut estado, mut ocupa) = (0_u32, size_of::<u32>() as u32);
    // SAFETY: pide el número, y escribe cuatro bytes donde hay sitio para cuatro.
    bien(unsafe {
        let que = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        WinHttpQueryHeaders(abierta.0, que, nada, (&raw mut estado).cast(), &raw mut ocupa, std::ptr::null_mut())
    })?;

    let (mut dicho, mut trozo) = (vec![], vec![0_u8; 64 * 1024]);
    loop {
        let mut leido = 0_u32;
        // SAFETY: escribe como mucho lo que mide el trozo, y dice cuánto.
        bien(unsafe { WinHttpReadData(abierta.0, trozo.as_mut_ptr().cast(), trozo.len() as u32, &raw mut leido) })?;
        if leido == 0 {
            return Ok(Respuesta { estado: estado as u16, cuerpo: dicho });
        }
        dicho.extend_from_slice(&trozo[..leido as usize]);
        if dicho.len() > peticion.tope {
            return Err(Fallo::Enorme);
        }
        if Instant::now() > hasta {
            return Err(Fallo::Tarda);
        }
    }
}

/// Un servidor en este ordenador que contesta lo que se le diga, para no llamar a nadie de verdad.
#[cfg(test)]
pub mod de_mentira {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};

    /// Contesta una vez con cada una, en orden: el estado y el cuerpo. Devuelve su dirección y lo que le han pedido.
    pub fn servidor(contesta: Vec<(u16, &'static str)>) -> (String, Receiver<String>) {
        let oye = TcpListener::bind("127.0.0.1:0").unwrap();
        let direccion = format!("http://{}", oye.local_addr().unwrap());
        let (avisa, pedido) = channel();
        std::thread::spawn(move || {
            for (estado, cuerpo) in contesta {
                let Ok((mut llama, _)) = oye.accept() else { return };
                let (mut leido, mut trozo) = (vec![], [0; 4096]);
                loop {
                    let cuantos = llama.read(&mut trozo).unwrap_or(0);
                    leido.extend_from_slice(&trozo[..cuantos]);
                    let texto = String::from_utf8_lossy(&leido);
                    let entero = texto.split_once("\r\n\r\n").is_some_and(|(cabeza, dentro)| {
                        let largo = cabeza.lines().find_map(|linea| linea.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok());
                        dentro.len() >= largo.unwrap_or(0)
                    });
                    if entero || cuantos == 0 {
                        break;
                    }
                }
                avisa.send(String::from_utf8_lossy(&leido).into_owned()).ok();
                let mas = if (300..400).contains(&estado) { "Location: http://127.0.0.1:9/otro\r\n" } else { "" };
                write!(llama, "HTTP/1.1 {estado} X\r\nContent-Length: {}\r\nConnection: close\r\n{mas}\r\n{cuerpo}", cuerpo.len()).ok();
            }
        });
        (direccion, pedido)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn a(direccion: &str) -> Peticion {
        let a = Direccion::de(direccion).unwrap();
        Peticion { a, cabeceras: vec![], cuerpo: None, paciencia: Duration::from_secs(5), tope: 1_000 }
    }

    #[test]
    fn pregunta_y_trae_lo_que_le_contestan() {
        let (direccion, pedido) = de_mentira::servidor(vec![(200, r#"{"data":[]}"#), (401, "no")]);
        let pide_modelos = |mas| Peticion { cabeceras: vec![("Authorization", "Bearer inventada".into())], cuerpo: mas, ..a(&format!("{direccion}/v1/models?a=b")) };
        let trae = pide(&pide_modelos(None)).unwrap();
        assert_eq!((trae.estado, trae.json()["data"].is_array()), (200, true));
        let dicho = pedido.recv().unwrap();
        assert!(dicho.starts_with("GET /v1/models?a=b HTTP/1.1\r\n") && dicho.contains("Authorization: Bearer inventada\r\n"), "{dicho}");
        let trae = pide(&pide_modelos(Some("{\"ñ\":1}".into()))).unwrap();
        assert_eq!((trae.estado, trae.cuerpo.as_slice()), (401, b"no".as_slice()));
        let dicho = pedido.recv().unwrap();
        assert!(dicho.starts_with("POST ") && dicho.ends_with("\r\n\r\n{\"ñ\":1}"), "{dicho}");
    }

    #[test]
    fn no_sigue_a_donde_le_manden_con_la_clave() {
        let (direccion, _pedido) = de_mentira::servidor(vec![(302, "")]);
        assert_eq!(pide(&a(&direccion)).unwrap().estado, 302);
    }

    #[test]
    fn si_no_hay_nadie_o_manda_de_mas_lo_dice() {
        let vacio = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert_eq!(pide(&a(&format!("http://{vacio}"))), Err(Fallo::NoLlega));
        let (direccion, _pedido) = de_mentira::servidor(vec![(200, "mucho más de lo que se le deja")]);
        assert_eq!(pide(&Peticion { tope: 5, ..a(&direccion) }), Err(Fallo::Enorme));
    }

    /// `prueba.sh claves por_internet_de_verdad --ignored`: solo pregunta algo público, sin clave ninguna.
    #[test]
    #[ignore = "sale a internet"]
    fn por_internet_de_verdad() {
        let trae = pide(&Peticion { tope: 32 << 20, paciencia: Duration::from_secs(60), ..a("https://models.dev/api.json") }).unwrap();
        assert_eq!(trae.estado, 200);
        assert!(trae.json()["openrouter"]["models"].is_object());
        assert_eq!(pide(&a("https://api.openai.com/v1/models")).unwrap().estado, 401);
        assert_eq!(pide(&a("https://expired.badssl.com/")), Err(Fallo::NoSeFia));
    }
}
