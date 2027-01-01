// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se ve de Lup en Discord: «Coding with Claude», cuántos hilos hay en marcha, desde cuándo y un botón para
//! instalarlo. Nunca dice en qué carpeta ni de qué va: eso lo leería cualquiera en el perfil. Va siempre en inglés, se
//! use Lup en el idioma que se use: lo leen los demás.
//!
//! Se habla con el Discord que esté abierto en este ordenador, por su tubería, sin cuenta ni contraseña. Si no está
//! abierto, se vuelve a probar de rato en rato. Al cerrarse Lup, Discord lo quita solo.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::edicion;
use crate::idioma::t;

/// El número de «Lup» en discord.com/developers. No es un secreto: va en todos los programas que salen en Discord.
/// Vacío, no se le dice nada.
const APLICACION: &str = "1586582548190990429";
/// A dónde lleva el botón. Vacío, no hay botón.
const INSTALAR: &str = "https://github.com/imdaricky/lup";
/// Donde están los lobos que se mueven, dos por edición. Discord no deja subirle dibujos con movimiento, pero sí enseñar
/// uno que esté en internet: son los de `repartir/discord`. Se queda con cada uno por su dirección, así que un dibujo
/// nuevo necesita un nombre nuevo; los de antes se dejan, que los usan las versiones de antes.
const DIBUJOS: &str = "https://raw.githubusercontent.com/imdaricky/lup/main/discord";

/// Discord deja cambiarlo cinco veces cada veinte segundos.
const ENTRE_CAMBIOS: Duration = Duration::from_secs(4);
/// Cada cuánto se repite, por si Discord se ha abierto o se ha reiniciado mientras tanto.
const SE_REPITE: Duration = Duration::from_secs(45);
/// Lo que contesta no pasa de unos cientos de letras.
const LO_MAS_LARGO: usize = 1 << 20;

/// Lo que se cuenta.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Estoy {
    /// Las IA de los hilos abiertos, sin repetir.
    pub con: Vec<&'static str>,
    /// Los hilos que están trabajando.
    pub en_marcha: usize,
}

/// Con quién se habla. Al soltarlo, se deja de ver.
pub struct Discord(Sender<Option<Estoy>>);

impl Discord {
    pub fn se_puede() -> bool {
        !APLICACION.is_empty()
    }

    /// Las ventanas de las pruebas no salen en el perfil de nadie.
    pub fn abre() -> Option<Self> {
        if !Self::se_puede() || cfg!(feature = "manejo") {
            return None;
        }
        let (manda, llega) = channel();
        let desde = ahora();
        std::thread::Builder::new().name("discord".into()).spawn(move || cuenta(&llega, desde)).ok()?;
        Some(Self(manda))
    }

    /// `None` lo quita del perfil.
    pub fn di(&self, estoy: Option<Estoy>) {
        self.0.send(estoy).ok();
    }
}

fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |va| va.as_millis() as u64)
}

fn cuenta(llega: &Receiver<Option<Estoy>>, desde: u64) {
    let mut tuberia: Option<File> = None;
    let mut dicho: Option<Option<Estoy>> = None;
    let mut toca = Instant::now();
    let Ok(mut quiere) = llega.recv() else { return };
    loop {
        // Si han llegado varios mientras se esperaba, cuenta el último.
        std::thread::sleep(toca.saturating_duration_since(Instant::now()));
        while let Ok(otro) = llega.try_recv() {
            quiere = otro;
        }
        if dicho.as_ref() != Some(&quiere) {
            if tuberia.is_none() {
                tuberia = conecta();
            }
            let va = tuberia.as_mut().map(|tuberia| pon(tuberia, quiere.as_ref(), desde));
            match va {
                Some(Ok(())) => dicho = Some(quiere.clone()),
                _ => (tuberia, dicho) = (None, None),
            }
            toca = Instant::now() + ENTRE_CAMBIOS;
        }
        match llega.recv_timeout(SE_REPITE) {
            Ok(otro) => quiere = otro,
            Err(RecvTimeoutError::Timeout) => dicho = None,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Puede haber varias, si hay más de un Discord abierto: vale la primera que conteste.
fn conecta() -> Option<File> {
    (0..10).find_map(|cual| {
        let ruta = format!(r"\\.\pipe\discord-ipc-{cual}");
        let mut tuberia = OpenOptions::new().read(true).write(true).open(ruta).ok()?;
        saluda(&mut tuberia).ok()?;
        Some(tuberia)
    })
}

const SALUDO: u32 = 0;
const RECADO: u32 = 1;
const LATE: u32 = 3;
const LATIDO: u32 = 4;

fn saluda(tuberia: &mut (impl Read + Write)) -> io::Result<()> {
    tuberia.write_all(&trama(SALUDO, &json!({ "v": 1, "client_id": APLICACION })))?;
    contesta(tuberia).map(drop)
}

fn pon(tuberia: &mut (impl Read + Write), estoy: Option<&Estoy>, desde: u64) -> io::Result<()> {
    tuberia.write_all(&recado(estoy, desde))?;
    contesta(tuberia).map(drop)
}

fn recado(estoy: Option<&Estoy>, desde: u64) -> Vec<u8> {
    let recado = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": estoy.map(|estoy| actividad(estoy, desde, INSTALAR)) },
        "nonce": ahora().to_string(),
    });
    trama(RECADO, &recado)
}

/// Lo que dice Discord, saltándose sus latidos. Si se despide o se queja, es un fallo.
fn contesta(tuberia: &mut (impl Read + Write)) -> io::Result<Value> {
    loop {
        match lee(tuberia)? {
            (LATE, cuerpo) => tuberia.write_all(&trama(LATIDO, &cuerpo))?,
            (RECADO, cuerpo) if cuerpo["evt"] != "ERROR" => return Ok(cuerpo),
            (_, cuerpo) => return Err(io::Error::other(cuerpo.to_string())),
        }
    }
}

/// Una trama: qué es y cuánto mide, los dos en cuatro bytes, y detrás el cuerpo.
fn trama(que: u32, cuerpo: &Value) -> Vec<u8> {
    let cuerpo = cuerpo.to_string().into_bytes();
    let mut trama = Vec::with_capacity(8 + cuerpo.len());
    trama.extend(que.to_le_bytes());
    trama.extend((cuerpo.len() as u32).to_le_bytes());
    trama.extend(cuerpo);
    trama
}

fn lee(tuberia: &mut impl Read) -> io::Result<(u32, Value)> {
    let mut cabeza = [0; 8];
    tuberia.read_exact(&mut cabeza)?;
    let [que, largo] = [0, 4].map(|en| u32::from_le_bytes(std::array::from_fn(|ix| cabeza[en + ix])));
    if largo as usize > LO_MAS_LARGO {
        return Err(io::Error::other(t!("demasiado largo")));
    }
    let mut cuerpo = vec![0; largo as usize];
    tuberia.read_exact(&mut cuerpo)?;
    Ok((que, serde_json::from_slice(&cuerpo)?))
}

fn actividad(estoy: &Estoy, desde: u64, instalar: &str) -> Value {
    let mut actividad = json!({
        // «Jugando»: es el único de los que deja Discord que también usan los programas.
        "type": 0,
        // Las dos ediciones van con la misma aplicación de Discord: sin esto, Mr. Lup saldría como «LUP».
        "name": edicion::nombre(),
        // En la lista de amigos, la frase en lugar del nombre a secas.
        "status_display_type": 2,
        "details": con_quien(&estoy.con),
        "state": en_que(estoy.en_marcha),
        "timestamps": { "start": desde },
        "assets": { "large_image": dibujo(estoy.en_marcha), "large_text": que_es() },
    });
    if !instalar.is_empty() {
        actividad["assets"]["large_url"] = instalar.into();
        actividad["buttons"] = json!([{ "label": format!("Get {}", edicion::nombre()), "url": instalar }]);
    }
    actividad
}

/// Con algo en marcha hace viento; si no, la noche está en calma.
fn dibujo(en_marcha: usize) -> String {
    let quien = if edicion::es_mr() { "mrlup" } else { "lup" };
    format!("{DIBUJOS}/{quien}-{}.gif", if en_marcha == 0 { "piensa" } else { "trabaja" })
}

fn que_es() -> &'static str {
    if edicion::es_mr() { "Mr. Lup: learn cybersecurity with an AI" } else { "Lup: all your AIs in one app" }
}

fn con_quien(ias: &[&str]) -> String {
    let hace = if edicion::es_mr() { "Learning" } else { "Coding" };
    match ias {
        [] => hace.into(),
        [una] => format!("{hace} with {una}"),
        [primeras @ .., ultima] => format!("{hace} with {} and {ultima}", primeras.join(", ")),
    }
}

fn en_que(en_marcha: usize) -> String {
    match en_marcha {
        0 => "Thinking about what's next".into(),
        1 => "One chat running".into(),
        varios => format!("{varios} chats running"),
    }
}

#[cfg(test)]
mod pruebas {
    use std::io::{self, Cursor, Read, Write};

    use serde_json::json;

    use super::{
        Estoy, LATE, LATIDO, RECADO, actividad, ahora, con_quien, conecta, contesta, en_que, lee, pon, recado, trama,
    };

    /// Un Discord de mentira: lo que va a contestar y lo que se le ha dicho.
    struct DeMentira {
        contesta: Cursor<Vec<u8>>,
        dicho: Vec<u8>,
    }

    impl DeMentira {
        fn que_dice(tramas: &[Vec<u8>]) -> Self {
            Self { contesta: Cursor::new(tramas.concat()), dicho: vec![] }
        }
    }

    impl Read for DeMentira {
        fn read(&mut self, donde: &mut [u8]) -> io::Result<usize> {
            self.contesta.read(donde)
        }
    }

    impl Write for DeMentira {
        fn write(&mut self, que: &[u8]) -> io::Result<usize> {
            self.dicho.write(que)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn una_trama_lleva_que_es_y_cuanto_mide_y_se_vuelve_a_leer() {
        let cuerpo = json!({ "v": 1 });
        let bytes = trama(0, &cuerpo);
        assert_eq!(bytes[..8], [0, 0, 0, 0, 7, 0, 0, 0]);
        assert_eq!(lee(&mut Cursor::new(bytes)).unwrap(), (0, cuerpo));
    }

    #[test]
    fn no_se_traga_algo_desmedido_ni_a_medias() {
        assert!(lee(&mut Cursor::new([1, 0, 0, 0, 255, 255, 255, 255])).is_err());
        assert!(lee(&mut Cursor::new([1, 0, 0, 0, 9, 0, 0, 0, b'{'])).is_err());
    }

    #[test]
    fn contesta_a_los_latidos_y_sigue_esperando_lo_suyo() {
        let mut discord = DeMentira::que_dice(&[trama(LATE, &json!({ "a": 1 })), trama(RECADO, &json!({ "evt": null }))]);
        assert!(contesta(&mut discord).is_ok());
        assert_eq!(discord.dicho, trama(LATIDO, &json!({ "a": 1 })));
    }

    #[test]
    fn si_se_queja_o_se_despide_es_un_fallo() {
        for queja in [trama(RECADO, &json!({ "evt": "ERROR" })), trama(2, &json!({ "code": 4000 }))] {
            assert!(contesta(&mut DeMentira::que_dice(&[queja])).is_err());
        }
    }

    #[test]
    fn para_quitarlo_se_manda_vacio() {
        let mut discord = DeMentira::que_dice(&[trama(RECADO, &json!({}))]);
        pon(&mut discord, None, 5).unwrap();
        let (que, recado) = lee(&mut Cursor::new(discord.dicho)).unwrap();
        assert_eq!((que, &recado["cmd"]), (RECADO, &json!("SET_ACTIVITY")));
        assert!(recado["args"]["activity"].is_null() && recado["args"]["pid"].is_u64());
    }

    #[test]
    fn el_boton_solo_sale_si_hay_a_donde_ir_y_cabe_en_lo_que_deja_discord() {
        let estoy = Estoy { con: vec!["Claude"], en_marcha: 2 };
        assert!(actividad(&estoy, 5, "").get("buttons").is_none());
        assert_eq!(actividad(&estoy, 5, "")["name"], "Lup");
        let con = actividad(&estoy, 5, "https://github.com/");
        let boton = &con["buttons"][0];
        assert!((1..=32).contains(&boton["label"].as_str().unwrap().chars().count()));
        assert_eq!((&con["details"], &con["state"]), (&json!("Coding with Claude"), &json!("2 chats running")));
    }

    /// Sale unos segundos en el perfil de quien la pasa: `compilar.sh test de_verdad -- --ignored --nocapture`.
    #[test]
    #[ignore = "habla con el Discord que esté abierto"]
    fn el_discord_de_verdad_lo_acepta() {
        let mut discord = conecta().expect("no hay ningún Discord abierto que conteste");
        let estoy = Estoy { con: vec!["Claude"], en_marcha: 1 };
        discord.write_all(&recado(Some(&estoy), ahora())).unwrap();
        let dice = contesta(&mut discord).unwrap();
        println!("{:#}", dice["data"]);
        assert_eq!(dice["data"]["details"], "Coding with Claude");
        std::thread::sleep(std::time::Duration::from_secs(8));
        pon(&mut discord, None, 0).unwrap();
    }

    #[test]
    fn el_lobo_se_mueve_segun_haya_algo_en_marcha_y_al_tocarlo_lleva_a_instalar() {
        let dibujo = |en_marcha, instalar| actividad(&Estoy { con: vec![], en_marcha }, 5, instalar)["assets"].clone();
        let [quieto, uno, varios] = [0, 1, 3].map(|cuantos| dibujo(cuantos, "https://github.com/"));
        assert!(quieto["large_image"].as_str().unwrap().ends_with("/lup-piensa.gif"));
        assert!(uno["large_image"].as_str().unwrap().ends_with("/lup-trabaja.gif"));
        assert_eq!((&uno, &uno["large_url"]), (&varios, &json!("https://github.com/")));
        assert!(dibujo(1, "").get("large_url").is_none());
    }

    #[test]
    fn dice_con_quien_y_cuantos_hilos() {
        assert_eq!(con_quien(&[]), "Coding");
        assert_eq!(con_quien(&["Claude", "Copilot"]), "Coding with Claude and Copilot");
        assert_eq!(con_quien(&["Claude", "Codex", "Copilot"]), "Coding with Claude, Codex and Copilot");
        assert_eq!([0, 1, 3].map(en_que), ["Thinking about what's next", "One chat running", "3 chats running"]);
    }
}
