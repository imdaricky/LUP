// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El cifrado con el que Lup habla con los móviles, con lo que ya trae Windows (BCrypt): AES-256-GCM para cerrar cada
//! mensaje, HKDF-SHA256 para sacar las claves de cada conexión, y DPAPI para guardarlas.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_AES_GCM_ALG_HANDLE, BCRYPT_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO, BCRYPT_HMAC_SHA256_ALG_HANDLE,
    BCRYPT_KEY_HANDLE, BCRYPT_SHA1_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDecrypt, BCryptDestroyKey, BCryptEncrypt,
    BCryptGenRandom, BCryptGenerateSymmetricKey, BCryptHash, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    CryptUnprotectData,
};

pub const CLAVE: usize = 32;
/// Lo que añade la firma al final de cada mensaje.
pub const FIRMA: usize = 16;
const CUENTA: usize = 12;

pub fn azar<const N: usize>() -> [u8; N] {
    let mut sale = [0; N];
    // SAFETY: escribe N bytes en `sale`, que los tiene.
    let fallo = unsafe { BCryptGenRandom(null_mut(), sale.as_mut_ptr(), N as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    // Un secreto que no es al azar es peor que ninguno.
    assert_eq!(fallo, 0, "Windows no da números al azar");
    sale
}

fn resume<const N: usize>(con: BCRYPT_ALG_HANDLE, clave: &[u8], datos: &[u8]) -> [u8; N] {
    let mut sale = [0; N];
    // SAFETY: los tres trozos viven toda la llamada y van con su tamaño; N es el que da cada cuenta.
    let fallo = unsafe {
        BCryptHash(
            con,
            if clave.is_empty() { null() } else { clave.as_ptr() },
            clave.len() as u32,
            datos.as_ptr(),
            datos.len() as u32,
            sale.as_mut_ptr(),
            N as u32,
        )
    };
    assert_eq!(fallo, 0, "Windows no hace la cuenta");
    sale
}

/// Solo para saludar a un navegador, que lo pide así (RFC 6455). Aquí no protege nada.
pub fn sha1(datos: &[u8]) -> [u8; 20] {
    resume(BCRYPT_SHA1_ALG_HANDLE, &[], datos)
}

#[cfg(test)]
pub fn sha256_en_hex(datos: &[u8]) -> String {
    use windows_sys::Win32::Security::Cryptography::BCRYPT_SHA256_ALG_HANDLE;
    resume::<32>(BCRYPT_SHA256_ALG_HANDLE, &[], datos).iter().map(|b| format!("{b:02x}")).collect()
}

fn firma(clave: &[u8], datos: &[u8]) -> [u8; 32] {
    resume(BCRYPT_HMAC_SHA256_ALG_HANDLE, clave, datos)
}

/// HKDF-SHA256 (RFC 5869).
pub fn deriva<const N: usize>(secreto: &[u8], sal: &[u8], para: &[u8]) -> [u8; N] {
    let raiz = firma(sal, secreto);
    let mut sale = [0; N];
    let mut antes = Vec::new();
    for (i, trozo) in sale.chunks_mut(32).enumerate() {
        antes.extend_from_slice(para);
        antes.push(u8::try_from(i + 1).expect("nadie pide tantas claves"));
        let va = firma(&raiz, &antes);
        trozo.copy_from_slice(&va[..trozo.len()]);
        antes = va.to_vec();
    }
    sale
}

/// Una clave en una sola dirección. Cada mensaje lleva su cuenta, que no viaja: si uno falta, sobra o se repite, el
/// siguiente ya no se abre.
pub struct Cerradura {
    clave: BCRYPT_KEY_HANDLE,
    van: u64,
}

// SAFETY: la clave de BCrypt no es de ningún hilo, y aquí solo la usa quien tiene la cerradura entera.
unsafe impl Send for Cerradura {}

impl Drop for Cerradura {
    fn drop(&mut self) {
        // SAFETY: la clave es de esta cerradura y no se vuelve a usar.
        unsafe { BCryptDestroyKey(self.clave) };
    }
}

impl Cerradura {
    pub fn con(clave: &[u8; CLAVE]) -> Self {
        let mut asa: BCRYPT_KEY_HANDLE = null_mut();
        // SAFETY: Windows copia la clave y pide él la memoria que le hace falta.
        let fallo = unsafe {
            BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &raw mut asa, null_mut(), 0, clave.as_ptr(), CLAVE as u32, 0)
        };
        assert_eq!(fallo, 0, "Windows no prepara la clave");
        Self { clave: asa, van: 0 }
    }

    fn cuenta(&mut self) -> [u8; CUENTA] {
        let mut cuenta = [0; CUENTA];
        cuenta[4..].copy_from_slice(&self.van.to_be_bytes());
        self.van += 1;
        cuenta
    }

    pub fn cierra(&mut self, datos: &[u8]) -> Vec<u8> {
        let cuenta = self.cuenta();
        self.cierra_con(cuenta, &[], datos)
    }

    /// Nada, si no lo cerró quien tiene la otra llave, o si no era el que tocaba.
    pub fn abre(&mut self, cerrado: &[u8]) -> Option<Vec<u8>> {
        let cuenta = self.cuenta();
        self.abre_con(cuenta, &[], cerrado)
    }

    fn cierra_con(&self, mut cuenta: [u8; CUENTA], a_la_vista: &[u8], datos: &[u8]) -> Vec<u8> {
        let mut sale = vec![0; datos.len() + FIRMA];
        let (cuerpo, firma) = sale.split_at_mut(datos.len());
        let como = como(&mut cuenta, a_la_vista, firma.as_mut_ptr());
        let mut escritos = 0;
        // SAFETY: `como` apunta a la cuenta, a lo que va a la vista y a la firma, que viven toda la llamada; `cuerpo` mide
        // lo mismo que `datos`.
        let fallo = unsafe {
            BCryptEncrypt(
                self.clave,
                datos.as_ptr(),
                datos.len() as u32,
                (&raw const como).cast(),
                null_mut(),
                0,
                cuerpo.as_mut_ptr(),
                cuerpo.len() as u32,
                &raw mut escritos,
                0,
            )
        };
        assert_eq!(fallo, 0, "Windows no cierra el mensaje");
        sale
    }

    fn abre_con(&self, mut cuenta: [u8; CUENTA], a_la_vista: &[u8], cerrado: &[u8]) -> Option<Vec<u8>> {
        let (cuerpo, firma) = cerrado.split_at_checked(cerrado.len().checked_sub(FIRMA)?)?;
        let mut firma = firma.to_vec();
        let mut sale = vec![0; cuerpo.len()];
        let como = como(&mut cuenta, a_la_vista, firma.as_mut_ptr());
        let mut escritos = 0;
        // SAFETY: lo mismo que al cerrar; la firma es una copia, y Windows la compara sin dar pistas por el tiempo.
        let fallo = unsafe {
            BCryptDecrypt(
                self.clave,
                cuerpo.as_ptr(),
                cuerpo.len() as u32,
                (&raw const como).cast(),
                null_mut(),
                0,
                sale.as_mut_ptr(),
                sale.len() as u32,
                &raw mut escritos,
                0,
            )
        };
        (fallo == 0).then_some(sale)
    }
}

fn como(cuenta: &mut [u8; CUENTA], a_la_vista: &[u8], firma: *mut u8) -> BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
        dwInfoVersion: 1,
        pbNonce: cuenta.as_mut_ptr(),
        cbNonce: CUENTA as u32,
        // Windows solo lo lee, aunque lo pida como si fuera a escribir.
        pbAuthData: if a_la_vista.is_empty() { null_mut() } else { a_la_vista.as_ptr().cast_mut() },
        cbAuthData: a_la_vista.len() as u32,
        pbTag: firma,
        cbTag: FIRMA as u32,
        ..Default::default()
    }
}

/// Para el disco: solo lo abre este usuario de Windows, en este ordenador.
pub fn guarda(datos: &[u8]) -> Option<Vec<u8>> {
    dpapi(datos, |entra, sale| {
        // SAFETY: `entra` y `sale` viven toda la llamada; lo demás, que no hace falta, va vacío.
        unsafe { CryptProtectData(entra, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, sale) }
    })
}

pub fn saca(guardado: &[u8]) -> Option<Vec<u8>> {
    dpapi(guardado, |entra, sale| {
        // SAFETY: igual que al guardar.
        unsafe { CryptUnprotectData(entra, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, sale) }
    })
}

fn dpapi(datos: &[u8], hace: impl FnOnce(*const CRYPT_INTEGER_BLOB, *mut CRYPT_INTEGER_BLOB) -> i32) -> Option<Vec<u8>> {
    let entra = CRYPT_INTEGER_BLOB { cbData: u32::try_from(datos.len()).ok()?, pbData: datos.as_ptr().cast_mut() };
    let mut sale = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    if hace(&raw const entra, &raw mut sale) == 0 || sale.pbData.is_null() {
        return None;
    }
    // SAFETY: Windows acaba de dejar ahí `cbData` bytes, y hay que devolvérselos con LocalFree.
    unsafe {
        let copia = std::slice::from_raw_parts(sale.pbData, sale.cbData as usize).to_vec();
        LocalFree(sale.pbData.cast());
        Some(copia)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hex(texto: &str) -> Vec<u8> {
        (0..texto.len()).step_by(2).map(|i| u8::from_str_radix(&texto[i..i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn cierra_como_los_ejemplos_de_nist() {
        // Los casos 13, 14 y 16 de «The Galois/Counter Mode of Operation», los que usa NIST para AES-256.
        let ceros = Cerradura::con(&[0; 32]);
        assert_eq!(ceros.cierra_con([0; 12], &[], &[]), hex("530f8afbc74536b9a963b4f1c4cb738b"));
        assert_eq!(
            ceros.cierra_con([0; 12], &[], &[0; 16]),
            hex("cea7403d4d606b6e074ec5d3baf39d18d0d1c8a799996bf0265b98b5d48ab919")
        );
        let clave = hex("feffe9928665731c6d6a8f9467308308feffe9928665731c6d6a8f9467308308");
        let con = Cerradura::con(&clave.try_into().unwrap());
        let cuenta: [u8; 12] = hex("cafebabefacedbaddecaf888").try_into().unwrap();
        let vista = hex("feedfacedeadbeeffeedfacedeadbeefabaddad2");
        let claro = hex(
            "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39",
        );
        let cerrado = hex(
            "522dc1f099567d07f47f37a32a84427d643a8cdcbfe5c0c97598a2bd2555d1aa8cb08e48590dbb3da7b08b1056828838c5f61e6393ba7a0abcc9f66276fc6ece0f4e1768cddf8853bb2d551b",
        );
        assert_eq!(con.cierra_con(cuenta, &vista, &claro), cerrado);
        assert_eq!(con.abre_con(cuenta, &vista, &cerrado), Some(claro));
        assert_eq!(con.abre_con(cuenta, &[], &cerrado), None);
    }

    #[test]
    fn firma_como_el_rfc_4231() {
        assert_eq!(firma(&[0x0b; 20], b"Hi There").to_vec(), hex("b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"));
        assert_eq!(
            firma(b"Jefe", b"what do ya want for nothing?").to_vec(),
            hex("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843")
        );
    }

    #[test]
    fn saca_las_claves_como_el_rfc_5869() {
        let sal: Vec<u8> = (0..=0x0c).collect();
        let para: Vec<u8> = (0xf0..=0xf9).collect();
        let sale: [u8; 42] = deriva(&[0x0b; 22], &sal, &para);
        assert_eq!(sale.to_vec(), hex("3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"));
        // El caso 3: sin sal y sin para qué.
        let sale: [u8; 42] = deriva(&[0x0b; 22], &[], &[]);
        assert_eq!(sale.to_vec(), hex("8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8"));
    }

    #[test]
    fn el_saludo_del_navegador_sale_como_en_el_rfc_6455() {
        use base64::Engine as _;
        let junto = b"dGhlIHNhbXBsZSBub25jZQ==258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
        assert_eq!(base64::prelude::BASE64_STANDARD.encode(sha1(junto)), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn lo_tocado_lo_repetido_y_lo_cambiado_de_orden_no_se_abre() {
        let clave = azar();
        let mensajes = |n: usize| {
            let mut manda = Cerradura::con(&clave);
            (0..n).map(|i| manda.cierra(format!("orden {i}").as_bytes())).collect::<Vec<_>>()
        };
        let van = mensajes(3);

        let mut recibe = Cerradura::con(&clave);
        assert_eq!(recibe.abre(&van[0]).as_deref(), Some(&b"orden 0"[..]));
        assert_eq!(recibe.abre(&van[0]), None, "repetido");

        let mut recibe = Cerradura::con(&clave);
        assert_eq!(recibe.abre(&van[1]), None, "antes de tiempo");

        for i in 0..van[0].len() {
            let mut tocado = van[0].clone();
            tocado[i] ^= 1;
            assert_eq!(Cerradura::con(&clave).abre(&tocado), None, "tocado en el {i}");
        }
        assert_eq!(Cerradura::con(&azar()).abre(&van[0]), None, "con otra clave");
        assert_eq!(Cerradura::con(&clave).abre(&van[0][..10]), None, "cortado");
        assert_eq!(Cerradura::con(&clave).abre(&[]), None, "vacío");
    }

    #[test]
    fn lo_guardado_no_se_lee_a_simple_vista_y_vuelve_igual() {
        let secreto = azar::<32>();
        let guardado = guarda(&secreto).unwrap();
        assert!(!guardado.windows(32).any(|w| w == secreto));
        assert_eq!(saca(&guardado).unwrap(), secreto);
        assert_eq!(saca(b"cualquier cosa"), None);
    }
}
