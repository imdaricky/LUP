// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El sonido de cuando alguien te necesita: el de los avisos de Windows, con el volumen que la persona les tenga puesto.

#[cfg(windows)]
pub fn suena() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBeep(cual: u32) -> i32;
    }
    const DE_AVISO: u32 = 0x40;
    // Las pruebas de la ventana se hacen con la persona delante del ordenador.
    if cfg!(any(test, feature = "manejo")) {
        return;
    }
    // SAFETY: solo recibe cuál de los sonidos es, y no espera a que acabe.
    unsafe { MessageBeep(DE_AVISO) };
}

#[cfg(not(windows))]
pub fn suena() {}
