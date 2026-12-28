use serde_json::json;

use super::super::antes::pruebas::Casa;
use super::super::copia;
use super::super::vuelve::{Quien, los_de_lup, vuelve};
use super::*;

/// Una carpeta de proyecto y un hilo que trabaja en ella.
struct Obra {
    casa: Casa,
}

impl Obra {
    fn nueva(nombre: &str) -> Self {
        Self { casa: Casa::nueva(&format!("diario-{nombre}")) }
    }

    fn ruta(&self, nombre: &str) -> PathBuf {
        self.casa.sitio().join("obra").join(nombre)
    }

    fn pon(&self, nombre: &str, dice: &[u8]) {
        copia::deja(&self.ruta(nombre), Some(dice)).unwrap();
    }

    fn quita(&self, nombre: &str) {
        copia::deja(&self.ruta(nombre), None).unwrap();
    }

    fn hilo(&self, numero: u64) -> Diario {
        Diario::abre(self.casa.sitio(), numero)
    }

    fn sitio(&self) -> PathBuf {
        self.casa.sitio().join("obra")
    }

    /// Lo dice, lo hace y lo cuenta, como OpenCode: el archivo entero, antes y después.
    fn cambia(&self, diario: &mut Diario, id: &str, nombre: &str, queda: &str) {
        let ruta = self.ruta(nombre);
        diario.va_a(id, "Edit", &json!({"file_path": ruta}), &self.sitio());
        let habia = copia::lee(&ruta).unwrap();
        self.pon(nombre, queda.as_bytes());
        let habia = habia.map(|habia| String::from_utf8_lossy(&habia).into_owned());
        self.cuenta(diario, id, nombre, habia.as_deref(), queda);
    }

    fn cuenta(&self, diario: &mut Diario, id: &str, nombre: &str, antes: Option<&str>, ahora: &str) {
        let clase = if antes.is_some() { "cambia" } else { "nuevo" };
        let suyo = json!({"ruta": self.ruta(nombre), "clase": clase, "antes": antes, "ahora": ahora, "parche": ahora});
        diario.va_a(id, "Edit", &json!({"file_path": self.ruta(nombre), "archivos": [suyo]}), &self.sitio());
        diario.hecho(id, false, "");
    }

    fn lee(&self, diario: &mut Diario, nombre: &str) {
        diario.va_a("lee", "Read", &json!({"file_path": self.ruta(nombre)}), &self.sitio());
        diario.hecho("lee", false, "");
    }

    /// Vuelve como lo haría la persona sin mirar mucho: lo que sale marcado se queda. Devuelve los que han vuelto.
    fn vuelve(&self, diario: &mut Diario, numero: &str) -> Vec<PathBuf> {
        let punto = diario.punto(numero).unwrap();
        let (vistos, _) = los_de_lup(&punto.archivos, &punto.hecho.archivos, diario.carpeta());
        let se_quedan: Vec<PathBuf> = vistos.iter().filter(|uno| uno.otra_mano).map(|uno| uno.ruta.clone()).collect();
        if vistos.len() == se_quedan.len() {
            return vec![];
        }
        let sitio = copia::sitio_para(self.casa.sitio(), 1);
        let vuelto = vuelve(&Quien::Lup, &vistos, &se_quedan, sitio).unwrap();
        assert_eq!(vuelto.no, [] as [PathBuf; 0]);
        diario.han_vuelto(copia::Copia::abre(&vuelto.copia).unwrap().lo_vuelto());
        vuelto.archivos
    }

    fn hay(&self, nombre: &str) -> Option<String> {
        copia::lee(&self.ruta(nombre)).unwrap().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Cómo estaba ese archivo en ese mensaje, según el diario: `None` si no vuelve.
    fn era(&self, diario: &mut Diario, numero: &str, nombre: &str) -> Option<Option<Vec<u8>>> {
        let punto = diario.punto(numero).unwrap();
        let suyo = punto.archivos.iter().find(|uno| mismo(&uno.ruta, &self.ruta(nombre)))?;
        Some(suyo.copia.as_ref().map(|copia| fs::read(diario.carpeta().join(copia)).unwrap()))
    }

    fn de_otro(&self, diario: &mut Diario, numero: &str, nombre: &str) -> bool {
        let punto = diario.punto(numero).unwrap();
        punto.archivos.iter().find(|uno| mismo(&uno.ruta, &self.ruta(nombre))).unwrap().otra_mano
    }
}

#[test]
fn se_sabe_como_estaba_en_cada_mensaje_hasta_el_ultimo_byte() {
    let obra = Obra::nueva("bytes");
    // Con su marca al principio, y finales de línea de los dos.
    let carta = b"\xef\xbb\xbfuno\r\ndos\ntres\r\n";
    obra.pon("carta.md", carta);
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    obra.cambia(&mut diario, "a", "carta.md", "uno\r\nDOS\r\n");
    obra.cambia(&mut diario, "b", "src/nuevo.rs", "a\n");
    diario.mensaje("m2");
    obra.cambia(&mut diario, "c", "carta.md", "UNO\r\nDOS\r\n");
    // Se cierra Lup y se vuelve a abrir.
    let mut diario = obra.hilo(1);
    assert_eq!(obra.era(&mut diario, "m1", "carta.md"), Some(Some(carta.to_vec())));
    assert_eq!(obra.era(&mut diario, "m1", "src/nuevo.rs"), Some(None));
    assert_eq!(obra.era(&mut diario, "m2", "carta.md"), Some(Some(b"uno\r\nDOS\r\n".to_vec())));
    assert_eq!(obra.era(&mut diario, "m2", "src/nuevo.rs"), None, "desde ese no lo ha tocado");
    assert!(!obra.de_otro(&mut diario, "m1", "carta.md"));
    let carta = &diario.punto("m1").unwrap().archivos[0];
    assert_eq!((carta.dejo.as_deref(), carta.borro), (Some("UNO\nDOS\n"), false));
    assert_eq!(diario.punto("m9"), None);
}

#[test]
fn si_se_mira_tarde_vale_lo_que_ella_cuenta() {
    let obra = Obra::nueva("tarde");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    // Cuando Lup llega a mirar, ya está hecho.
    obra.pon("carta.md", b"\xef\xbb\xbfDOS\r\n");
    obra.cuenta(&mut diario, "a", "carta.md", Some("dos\r\n"), "DOS\r\n");
    assert_eq!(obra.era(&mut diario, "m1", "carta.md"), Some(Some(b"\xef\xbb\xbfdos\r\n".to_vec())));
    obra.pon("nuevo.md", b"a");
    obra.cuenta(&mut diario, "b", "nuevo.md", None, "a");
    assert_eq!(obra.era(&mut diario, "m1", "nuevo.md"), Some(None));
    // Lo que no era texto no se puede rehacer con lo que cuenta.
    obra.pon("foto.bin", b"b");
    obra.cuenta(&mut diario, "c", "foto.bin", Some("\u{fffd}\u{fffd}"), "b");
    assert_eq!(obra.era(&mut diario, "m1", "foto.bin"), None);
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("foto.bin")]);
}

#[test]
fn lo_que_cambia_otro_entre_medias_se_nota() {
    let obra = Obra::nueva("otro");
    for nombre in ["a.md", "b.md", "c.md"] {
        obra.pon(nombre, b"uno\n");
    }
    let (mut uno, mut otro) = (obra.hilo(1), obra.hilo(2));
    uno.mensaje("m1");
    otro.mensaje("n1");
    // En el mismo mensaje.
    obra.cambia(&mut uno, "1", "a.md", "uno\ndos\n");
    obra.cambia(&mut otro, "1", "a.md", "uno\ndos\ndel otro\n");
    obra.cambia(&mut uno, "2", "a.md", "uno\ndos\ndel otro\ntres\n");
    // Entre un mensaje y el siguiente.
    obra.cambia(&mut uno, "3", "b.md", "uno\ndos\n");
    obra.pon("b.md", b"uno\ndos\na mano\n");
    uno.mensaje("m2");
    obra.cambia(&mut uno, "4", "b.md", "uno\ndos\na mano\ntres\n");
    obra.cambia(&mut uno, "5", "c.md", "dos\n");
    assert!(obra.de_otro(&mut uno, "m1", "a.md") && obra.de_otro(&mut uno, "m1", "b.md"));
    assert!(!obra.de_otro(&mut uno, "m1", "c.md"));
    // Volviendo solo al segundo, lo del otro se queda: ya estaba.
    assert!(!obra.de_otro(&mut uno, "m2", "b.md"));
    assert_eq!(obra.era(&mut uno, "m2", "b.md"), Some(Some(b"uno\ndos\na mano\n".to_vec())));
    // El otro empezó con lo que había puesto el primero, y ahí vuelve.
    assert_eq!(obra.era(&mut otro, "n1", "a.md"), Some(Some(b"uno\ndos\n".to_vec())));
}

#[test]
fn varios_cambios_seguidos_en_el_mismo_archivo_no_son_de_otro() {
    let obra = Obra::nueva("seguidos");
    obra.pon("a.md", b"3");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    // Los ha hecho todos antes de que Lup mire el primero.
    for (id, antes, ahora) in [("a", "0", "1"), ("b", "1", "2"), ("c", "2", "3")] {
        obra.cuenta(&mut diario, id, "a.md", Some(antes), ahora);
    }
    assert_eq!(obra.era(&mut diario, "m1", "a.md"), Some(Some(b"0".to_vec())));
    assert!(!obra.de_otro(&mut diario, "m1", "a.md"));
}

#[test]
fn con_solo_un_trozo_vuelve_si_se_sabia_como_estaba() {
    let obra = Obra::nueva("trozo");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    // Se vio antes de que lo cambiara.
    obra.pon("visto.md", b"pan\r\nsal\r\npan\r\n");
    diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("visto.md")}), &obra.sitio());
    obra.pon("visto.md", b"miga\r\nsal\r\npan\r\n");
    obra.cuenta(&mut diario, "a", "visto.md", Some("pan"), "miga");
    assert_eq!(obra.era(&mut diario, "m1", "visto.md"), Some(Some(b"pan\r\nsal\r\npan\r\n".to_vec())));
    // Lo había leído.
    obra.pon("leido.md", b"pan \nsal\n");
    obra.lee(&mut diario, "leido.md");
    obra.pon("leido.md", b"miga \nsal\n");
    obra.cuenta(&mut diario, "b", "leido.md", Some("pan"), "miga");
    assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"pan \nsal\n".to_vec())));
    // Ni lo uno ni lo otro: lo que dice que quitó puede no ser lo que había, letra por letra.
    obra.pon("sin ver.md", b"miga\nsal\n");
    obra.cuenta(&mut diario, "c", "sin ver.md", Some("pan"), "miga");
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("sin ver.md")]);
    // En el retrato sí está, y encaja.
    let mut diario = obra.hilo(2);
    diario.mensaje("m1");
    obra.cuenta(&mut diario, "c", "sin ver.md", Some("pan"), "miga");
    diario.acaba();
    diario.con_el_retrato("m1", |_| DelRetrato::Asi(b"pan\nsal\n".to_vec()));
    assert_eq!(obra.era(&mut diario, "m1", "sin ver.md"), Some(Some(b"pan\nsal\n".to_vec())));
    assert!(!obra.de_otro(&mut diario, "m1", "sin ver.md"));
}

#[test]
fn lo_que_borra_vuelve_y_lo_que_mueve_vuelve_a_su_sitio() {
    let obra = Obra::nueva("borra");
    for nombre in ["borrado.md", "movido.md", "tarde.md"] {
        obra.pon(nombre, b"algo\n");
    }
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("borrado.md")}), &obra.sitio());
    obra.quita("borrado.md");
    obra.cuenta(&mut diario, "a", "borrado.md", Some("algo\n"), "");
    assert_eq!(obra.era(&mut diario, "m1", "borrado.md"), Some(Some(b"algo\n".to_vec())));
    assert!(diario.punto("m1").unwrap().archivos[0].borro);
    // Al mover cuenta el cambio en el sitio nuevo, y del de antes solo dice que lo toca.
    let mueve = |diario: &mut Diario, id: &str, de: &str, a: &str, avisa: bool| {
        let (sitios, movidos) = (json!([obra.ruta(de), obra.ruta(a)]), json!([{"de": de, "a": a}]));
        if avisa {
            diario.va_a(id, "Edit", &json!({"file_path": obra.ruta(de), "sitios": sitios, "movidos": movidos}), &obra.sitio());
        }
        obra.quita(de);
        obra.pon(a, b"ALGO\n");
        let suyo = json!({"ruta": obra.ruta(a), "clase": "cambia", "antes": "algo\n", "ahora": "ALGO\n"});
        diario.va_a(id, "Edit", &json!({"file_path": obra.ruta(a), "archivos": [suyo], "sitios": sitios, "movidos": movidos}), &obra.sitio());
        diario.hecho(id, false, "");
    };
    mueve(&mut diario, "b", "movido.md", "sub/movido.md", true);
    mueve(&mut diario, "c", "tarde.md", "sub/tarde.md", false);
    for (de, a) in [("movido.md", "sub/movido.md"), ("tarde.md", "sub/tarde.md")] {
        assert_eq!(obra.era(&mut diario, "m1", de), Some(Some(b"algo\n".to_vec())), "{de}");
        assert_eq!(obra.era(&mut diario, "m1", a), Some(None), "{a}");
    }
}

#[test]
fn si_dice_que_es_nuevo_y_ya_estaba_no_se_borra() {
    let obra = Obra::nueva("no-era-nuevo");
    obra.pon("carta.md", b"de la persona\n");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    diario.va_a("a", "Write", &json!({"file_path": obra.ruta("carta.md")}), &obra.sitio());
    obra.pon("carta.md", b"suyo\n");
    obra.cuenta(&mut diario, "a", "carta.md", None, "suyo\n");
    // Se vio cómo estaba: es a eso a lo que vuelve.
    assert_eq!(obra.era(&mut diario, "m1", "carta.md"), Some(Some(b"de la persona\n".to_vec())));
}

/// Lo que mandó OpenCode 2.6.7 de verdad, con un modelo de mentira. Lup casi siempre mira tarde.
#[test]
fn dos_cambios_en_un_paso_y_del_primero_no_cuenta_nada() {
    let obra = Obra::nueva("dos-en-uno");
    let edita = |diario: &mut Diario, id: &str, nombre: &str, antes: &str, ahora: &str| {
        let suyo = json!({"file_path": obra.ruta(nombre), "old_string": antes, "new_string": ahora});
        diario.va_a(id, "Edit", &suyo, &obra.sitio());
    };
    let habia = b"uno\r\ndos\ntres\r\n";
    for (a_tiempo, nombre) in [(false, "tarde.md"), (true, "a tiempo.md")] {
        let mut diario = obra.hilo(if a_tiempo { 1 } else { 2 });
        diario.mensaje("m1");
        obra.pon(nombre, habia);
        if !a_tiempo {
            obra.lee(&mut diario, nombre);
            obra.pon(nombre, b"UNO\r\ndos\nTRES\r\n");
        }
        edita(&mut diario, "a", nombre, "uno", "UNO");
        edita(&mut diario, "b", nombre, "tres", "TRES");
        obra.pon(nombre, b"UNO\r\ndos\nTRES\r\n");
        diario.hecho("a", false, "");
        obra.cuenta(&mut diario, "b", nombre, Some("UNO\r\ndos\ntres\r\n"), "UNO\r\ndos\nTRES\r\n");
        assert_eq!(obra.era(&mut diario, "m1", nombre), Some(Some(habia.to_vec())), "{nombre}");
        assert!(!obra.de_otro(&mut diario, "m1", nombre), "{nombre}");
    }
    // Y si no cuenta nada de ninguno.
    let mut diario = obra.hilo(3);
    diario.mensaje("m1");
    obra.pon("callados.md", habia);
    obra.lee(&mut diario, "callados.md");
    obra.pon("callados.md", b"UNO\r\ndos\nTRES\r\n");
    edita(&mut diario, "a", "callados.md", "uno", "UNO");
    edita(&mut diario, "b", "callados.md", "tres", "TRES");
    diario.hecho("a", false, "");
    diario.hecho("b", false, "");
    assert_eq!(obra.era(&mut diario, "m1", "callados.md"), Some(Some(habia.to_vec())));
    assert!(!obra.de_otro(&mut diario, "m1", "callados.md"));
}

#[test]
fn al_escribir_uno_entero_se_sabe_como_estaba_por_lo_que_ya_se_sabia() {
    let obra = Obra::nueva("escribe");
    let mut diario = obra.hilo(1);
    // Lo escribe antes de que Lup mire, y solo dice si estaba.
    let escribe = |diario: &mut Diario, id: &str, nombre: &str, content: &str, dicho: &str| {
        obra.pon(nombre, content.as_bytes());
        diario.va_a(id, "Write", &json!({"file_path": obra.ruta(nombre), "content": content}), &obra.sitio());
        diario.hecho(id, false, &format!("{dicho} file successfully: {nombre}"));
    };
    for nombre in ["leido.md", "sin leer.md"] {
        obra.pon(nombre, b"\xffde antes");
    }
    diario.mensaje("m1");
    escribe(&mut diario, "a", "nuevo.md", "hola\n", "Created");
    diario.va_a("b", "Read", &json!({"file_path": obra.ruta("leido.md")}), &obra.sitio());
    diario.hecho("b", false, "");
    escribe(&mut diario, "c", "leido.md", "otro\n", "Wrote");
    escribe(&mut diario, "d", "sin leer.md", "otro\n", "Wrote");
    assert_eq!(obra.era(&mut diario, "m1", "nuevo.md"), Some(None));
    assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"\xffde antes".to_vec())));
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("sin leer.md")]);
    // Lo que falta puede estar en el retrato de la carpeta. Lo que ya se sabe no se cambia.
    diario.con_el_retrato("m1", |ruta| DelRetrato::Asi(format!("del retrato: {}", ruta.file_name().unwrap().to_string_lossy()).into_bytes()));
    assert_eq!(obra.era(&mut diario, "m1", "sin leer.md"), Some(Some(b"del retrato: sin leer.md".to_vec())));
    assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"\xffde antes".to_vec())));
    // La persona lo cambia a mano entre mensaje y mensaje, y la IA lo escribe entero encima, sin volver a leerlo.
    obra.pon("leido.md", b"a mano\n");
    diario.mensaje("m2");
    escribe(&mut diario, "e", "leido.md", "suyo\n", "Wrote");
    assert_eq!(obra.era(&mut diario, "m2", "leido.md"), Some(Some(b"a mano\n".to_vec())));
    assert!(obra.de_otro(&mut diario, "m1", "leido.md") && !obra.de_otro(&mut diario, "m2", "leido.md"));
}

#[test]
fn lo_que_no_encaja_de_punta_a_punta_se_queda() {
    let obra = Obra::nueva("no-encaja");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    let edita = |diario: &mut Diario, id: &str, nombre: &str, antes: &str, ahora: &str| {
        let suyo = json!({"file_path": obra.ruta(nombre), "old_string": antes, "new_string": ahora, "replace_all": true});
        diario.va_a(id, "Edit", &suyo, &obra.sitio());
        diario.hecho(id, false, "");
    };
    // Quita todos los «pan»: solo se sabe dónde estaban si se había leído.
    for (id, nombre, leido) in [("a", "leido.md", true), ("b", "no leido.md", false)] {
        obra.pon(nombre, b"pan sal pan");
        if leido {
            obra.lee(&mut diario, nombre);
        }
        obra.pon(nombre, b" sal ");
        edita(&mut diario, id, nombre, "pan", "");
    }
    assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"pan sal pan".to_vec())));
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("no leido.md")]);
    // Otro lo toca entre dos cambios suyos: se sabe cómo estaba, y que no todo es suyo.
    obra.pon("c.md", b"uno\n");
    obra.cambia(&mut diario, "c", "c.md", "dos\n");
    obra.pon("c.md", b"tres\ndel otro\n");
    edita(&mut diario, "d", "c.md", "dos", "tres");
    assert_eq!(obra.era(&mut diario, "m1", "c.md"), Some(Some(b"uno\n".to_vec())));
    assert!(obra.de_otro(&mut diario, "m1", "c.md"));
    // La persona añade algo después de que lo leyera, y ella solo quita: volver se llevaría lo de la persona.
    obra.pon("d.md", b"pan\nsal\n");
    obra.lee(&mut diario, "d.md");
    obra.pon("d.md", b"sal\nde la persona\n");
    edita(&mut diario, "e", "d.md", "pan\n", "");
    assert!(obra.de_otro(&mut diario, "m1", "d.md"));
    diario.con_el_retrato("m1", |_| DelRetrato::Asi(b"pan\nsal\n".to_vec()));
    assert!(obra.de_otro(&mut diario, "m1", "d.md"), "con el retrato tampoco encaja");
    // OpenCode encuentra el texto aunque los espacios no sean los mismos: lo que dice que quitó no es lo que había.
    obra.pon("e.md", b"pan  \nsal\n");
    obra.lee(&mut diario, "e.md");
    obra.pon("e.md", b"miga\nsal\n");
    edita(&mut diario, "f", "e.md", "pan\n", "miga\n");
    assert_eq!(obra.era(&mut diario, "m1", "e.md"), Some(Some(b"pan  \nsal\n".to_vec())));
    assert!(obra.de_otro(&mut diario, "m1", "e.md"));
}

/// Mientras la persona se piensa si le deja, el archivo puede cambiar. Ese cambio no es de la IA.
#[test]
fn lo_que_cambia_mientras_espera_permiso_es_de_quien_lo_cambia() {
    let obra = Obra::nueva("permiso");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    let pide = |diario: &mut Diario, id: &str, nombre: &str| {
        obra.pon(nombre, b"uno\n");
        diario.va_a(id, "Edit", &json!({"file_path": obra.ruta(nombre)}), &obra.sitio());
        // La persona, mientras tanto. Uno entero y otro solo por el final.
        obra.pon(nombre, if id == "a" { b"a mano\n" } else { b"uno\na mano\n" });
    };
    for (id, nombre) in [("a", "no.md"), ("b", "tampoco.md")] {
        pide(&mut diario, id, nombre);
        diario.negado(id);
        // Aún puede contar algo más antes de darse por enterada.
        diario.va_a(id, "Edit", &json!({"file_path": obra.ruta(nombre)}), &obra.sitio());
        diario.hecho(id, true, "");
    }
    // Falla sin que nadie le haya dicho que no.
    pide(&mut diario, "f", "falla.md");
    diario.hecho("f", true, "");
    diario.acaba();
    diario.con_el_retrato("m1", |_| DelRetrato::Asi(b"uno\n".to_vec()));
    let punto = diario.punto("m1").unwrap();
    assert_eq!((punto.archivos, punto.hecho), (vec![], Hecho::default()));
    // Le dice que sí: estaba como lo dejó la persona.
    pide(&mut diario, "s", "si.md");
    diario.permitido("s", Mirados::de(&json!({"file_path": obra.ruta("si.md")}), &obra.sitio()));
    obra.pon("si.md", b"UNO\na mano\n");
    obra.cuenta(&mut diario, "s", "si.md", Some("uno\na mano\n"), "UNO\na mano\n");
    assert_eq!(obra.era(&mut diario, "m1", "si.md"), Some(Some(b"uno\na mano\n".to_vec())));
    // No estaba al pedirlo, y la persona lo crea antes de decir que sí.
    diario.va_a("d", "Write", &json!({"file_path": obra.ruta("creado.md"), "content": "suyo\n"}), &obra.sitio());
    obra.pon("creado.md", b"de la persona\n");
    diario.permitido("d", Mirados::de(&json!({"file_path": obra.ruta("creado.md")}), &obra.sitio()));
    obra.pon("creado.md", b"suyo\n");
    diario.hecho("d", false, "Wrote file successfully: creado.md");
    assert_eq!(obra.era(&mut diario, "m1", "creado.md"), Some(Some(b"de la persona\n".to_vec())));
    // Una orden a la que se le dice que no tampoco se ha hecho.
    diario.va_a("e", "Bash", &json!({"command": "rm -rf ."}), &obra.sitio());
    diario.negado("e");
    diario.hecho("e", true, "");
    assert_eq!(diario.punto("m1").unwrap().hecho, Hecho::default());
}

#[test]
fn un_titulo_no_es_un_archivo_que_se_haya_movido() {
    let obra = Obra::nueva("titulo");
    obra.pon("a.md", b"uno\n");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    // Al anunciarlo solo dice un título, y Lup lo pone donde iría el archivo.
    diario.va_a("a", "Edit", &json!({"file_path": "Edita a.md"}), &obra.sitio());
    obra.pon("a.md", b"dos\n");
    obra.cuenta(&mut diario, "a", "a.md", Some("uno\n"), "dos\n");
    assert_eq!(obra.vuelve(&mut diario, "m1"), [obra.ruta("a.md")]);
    assert_eq!((obra.hay("a.md").as_deref(), obra.hay("Edita a.md")), (Some("uno\n"), None));
    // Y si no llega a decir cuál, no hay nada que apuntar.
    diario.mensaje("m2");
    diario.va_a("b", "Edit", &json!({"file_path": "Edita otra cosa"}), &obra.sitio());
    diario.hecho("b", false, "");
    assert_eq!(diario.punto("m2").unwrap(), Punto::default());
}

#[test]
fn si_dice_que_es_nuevo_y_se_sabe_que_estaba_no_se_borra() {
    let obra = Obra::nueva("nuevo-sabido");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    // Lo había leído, y Lup mira tarde.
    obra.pon("leido.md", b"de la persona\n");
    obra.lee(&mut diario, "leido.md");
    obra.pon("leido.md", b"suyo\n");
    obra.cuenta(&mut diario, "a", "leido.md", None, "suyo\n");
    assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"de la persona\n".to_vec())));
    // Se vio algo que podía ser lo suyo a medio escribir, o no.
    obra.pon("alargado.md", b"de la persona\n");
    diario.va_a("b", "Edit", &json!({"file_path": obra.ruta("alargado.md")}), &obra.sitio());
    obra.pon("alargado.md", b"de la persona\ny suyo\n");
    obra.cuenta(&mut diario, "b", "alargado.md", None, "de la persona\ny suyo\n");
    assert_eq!(obra.era(&mut diario, "m1", "alargado.md"), None);
    // Nadie lo ha visto: se le cree, menos si en el retrato estaba.
    for nombre in ["estaba.md", "no estaba.md", "sin claro.md"] {
        obra.pon(nombre, b"suyo\n");
        obra.cuenta(&mut diario, nombre, nombre, None, "suyo\n");
    }
    diario.con_el_retrato("m1", |ruta| match ruta.file_name().unwrap().to_str().unwrap() {
        "estaba.md" => DelRetrato::Asi(b"del retrato\n".to_vec()),
        "sin claro.md" => DelRetrato::SinClaro,
        _ => DelRetrato::NoConsta,
    });
    assert_eq!(obra.era(&mut diario, "m1", "estaba.md"), Some(Some(b"del retrato\n".to_vec())));
    assert_eq!(obra.era(&mut diario, "m1", "no estaba.md"), Some(None));
    assert_eq!(obra.era(&mut diario, "m1", "sin claro.md"), None, "estaba, y no se sabe cómo: no se borra");
    // Sin retrato, lo desmiente la fecha en que se creó.
    obra.pon("viejo.md", b"suyo\n");
    let hace_un_rato = SystemTime::now() - Duration::from_secs(60);
    let archivo = fs::File::options().write(true).open(obra.ruta("viejo.md")).unwrap();
    archivo.set_times(std::os::windows::fs::FileTimesExt::set_created(fs::FileTimes::new(), hace_un_rato)).unwrap();
    obra.cuenta(&mut diario, "v", "viejo.md", None, "suyo\n");
    assert_eq!(obra.era(&mut diario, "m1", "viejo.md"), None);
    // Menos si su programa dice que lo ha creado: lo ha mirado él, y la fecha puede ser la de uno que se acaba de borrar.
    diario.mensaje("m2");
    obra.pon("creado.md", b"suyo\n");
    let archivo = fs::File::options().write(true).open(obra.ruta("creado.md")).unwrap();
    archivo.set_times(std::os::windows::fs::FileTimesExt::set_created(fs::FileTimes::new(), hace_un_rato)).unwrap();
    diario.va_a("w", "Write", &json!({"file_path": obra.ruta("creado.md"), "content": "suyo\n"}), &obra.sitio());
    diario.hecho("w", false, "Created file successfully: creado.md");
    assert_eq!(obra.era(&mut diario, "m2", "creado.md"), Some(None));
}

/// Quitarlo del sitio nuevo sin devolverlo al de antes sería perderlo.
#[test]
fn los_dos_sitios_de_un_archivo_movido_vuelven_juntos_o_ninguno() {
    let obra = Obra::nueva("juntos");
    let mueve = |diario: &mut Diario, id: &str, de: &str, a: &str, clase: &str| {
        let texto = obra.hay(de).unwrap();
        let mut suyo = json!({"ruta": obra.ruta(de), "a": obra.ruta(a), "clase": "cambia", "parche": clase});
        let mut dicho = json!({"file_path": obra.ruta(de)});
        if clase == "opencode" {
            suyo = json!({"ruta": obra.ruta(a), "clase": "cambia", "antes": texto, "ahora": texto});
            dicho = json!({"file_path": obra.ruta(a), "sitios": [obra.ruta(de), obra.ruta(a)], "movidos": [{"de": de, "a": a}]});
        }
        dicho["archivos"] = json!([suyo]);
        diario.va_a(id, "Edit", &dicho, &obra.sitio());
        fs::rename(obra.ruta(de), obra.ruta(a)).unwrap();
        diario.va_a(id, "Edit", &dicho, &obra.sitio());
        diario.hecho(id, false, "");
    };
    // Codex cuenta el cambio de nombre a secas con un parche vacío.
    for (hilo, clase) in [(1, "opencode"), (2, "")] {
        let mut diario = obra.hilo(hilo);
        obra.pon("a.md", b"uno\n");
        diario.mensaje("m1");
        obra.cambia(&mut diario, "1", "a.md", "dos\n");
        // La persona añade algo, y luego ella lo mueve con eso dentro.
        obra.pon("a.md", b"dos\nde la persona\n");
        diario.mensaje("m2");
        mueve(&mut diario, "2", "a.md", "b.md", clase);
        mueve(&mut diario, "3", "b.md", "c.md", clase);
        assert_eq!(obra.vuelve(&mut diario, "m1"), [] as [PathBuf; 0], "{clase}");
        assert_eq!(obra.hay("c.md").as_deref(), Some("dos\nde la persona\n"));
        // Desde el segundo no hay nada de otro: vuelven todos.
        assert_eq!(obra.vuelve(&mut diario, "m2").len(), 2, "{clase}");
        assert_eq!((obra.hay("a.md").as_deref(), obra.hay("b.md"), obra.hay("c.md")), (Some("dos\nde la persona\n"), None, None));
        obra.quita("a.md");
    }
    // Lo crea ella, la persona añade algo y ella lo mueve: donde estaba ya no hay nada que hacer, pero en el nuevo va lo de
    // la persona.
    let mut diario = obra.hilo(4);
    diario.mensaje("m1");
    obra.cambia(&mut diario, "1", "a.md", "uno\n");
    obra.pon("a.md", b"uno\nde la persona\n");
    mueve(&mut diario, "2", "a.md", "b.md", "opencode");
    assert_eq!(obra.vuelve(&mut diario, "m1"), [] as [PathBuf; 0]);
    assert_eq!(obra.hay("b.md").as_deref(), Some("uno\nde la persona\n"));
    // De donde estaba no se sabe nada: el nuevo tampoco se quita.
    let mut diario = obra.hilo(3);
    diario.mensaje("m1");
    obra.pon("b.md", b"otra cosa\n");
    let suyo = json!({"ruta": obra.ruta("a.md"), "a": obra.ruta("b.md"), "clase": "cambia", "parche": "@@ -1 +1 @@\n-uno\n+dos\n"});
    diario.va_a("1", "Edit", &json!({"file_path": obra.ruta("a.md"), "archivos": [suyo]}), &obra.sitio());
    diario.hecho("1", false, "");
    assert_eq!(obra.vuelve(&mut diario, "m1"), [] as [PathBuf; 0]);
    assert_eq!(obra.hay("b.md").as_deref(), Some("otra cosa\n"));
}

/// Muchas no mueven: escriben el archivo en otro sitio y borran el de antes.
#[test]
fn copiar_y_borrar_es_mover() {
    let obra = Obra::nueva("copiar-y-borrar");
    let texto = "uno\ndos\ntres\n";
    let copia = |diario: &mut Diario, queda: &str| {
        diario.va_a("w", "Write", &json!({"file_path": obra.ruta("b.md"), "content": queda}), &obra.sitio());
        obra.pon("b.md", queda.as_bytes());
        diario.hecho("w", false, "Created file successfully: b.md");
    };
    let borra = |diario: &mut Diario, con_su_herramienta: bool| {
        if con_su_herramienta {
            let dicho = json!({"file_path": obra.ruta("a.md"), "archivos": [{"ruta": obra.ruta("a.md"), "clase": "borra"}]});
            diario.va_a("d", "Edit", &dicho, &obra.sitio());
        } else {
            diario.va_a("d", "Bash", &json!({"command": "rm a.md"}), &obra.sitio());
        }
        obra.quita("a.md");
        diario.hecho("d", false, "");
    };
    let mut hilo = 0;
    for con_su_herramienta in [true, false] {
        for borra_antes in [true, false] {
            for queda in [texto.to_string(), texto.replace("dos", "DOS")] {
                for (lo_edita, algo_de_otro) in [(true, true), (true, false), (false, false)] {
                    let caso = format!("herramienta {con_su_herramienta}, antes {borra_antes}, edita {lo_edita}, de otro {algo_de_otro}: {queda:?}");
                    hilo += 1;
                    let mut diario = obra.hilo(hilo);
                    let al_principio = if lo_edita { "uno\ntres\n" } else { texto };
                    obra.pon("a.md", al_principio.as_bytes());
                    diario.mensaje("m1");
                    if lo_edita {
                        obra.cambia(&mut diario, "e", "a.md", texto);
                    }
                    let suyo = if algo_de_otro { "de la persona\n" } else { "" };
                    obra.pon("a.md", format!("{texto}{suyo}").as_bytes());
                    diario.mensaje("m2");
                    obra.lee(&mut diario, "a.md");
                    if borra_antes {
                        borra(&mut diario, con_su_herramienta);
                    }
                    copia(&mut diario, &format!("{queda}{suyo}"));
                    if !borra_antes {
                        borra(&mut diario, con_su_herramienta);
                    }
                    diario.acaba();
                    if algo_de_otro {
                        // Lo de la persona solo está en el nuevo: no se quita.
                        assert_eq!(obra.vuelve(&mut diario, "m1"), [] as [PathBuf; 0], "{caso}");
                        assert_eq!(obra.hay("b.md"), Some(format!("{queda}{suyo}")), "{caso}");
                        // Volviendo solo a antes de moverlo, sí: el de antes vuelve con lo de la persona.
                        obra.vuelve(&mut diario, "m2");
                        assert_eq!((obra.hay("a.md"), obra.hay("b.md")), (Some(format!("{texto}{suyo}")), None), "{caso}");
                    } else {
                        obra.vuelve(&mut diario, "m1");
                        assert_eq!((obra.hay("a.md").as_deref(), obra.hay("b.md")), (Some(al_principio), None), "{caso}");
                    }
                    obra.quita("b.md");
                }
            }
        }
    }
    // Una copia de verdad, con el de antes en su sitio, no ata a nadie.
    let mut diario = obra.hilo(100);
    obra.pon("a.md", texto.as_bytes());
    diario.mensaje("m1");
    obra.lee(&mut diario, "a.md");
    copia(&mut diario, texto);
    diario.acaba();
    assert_eq!(obra.vuelve(&mut diario, "m1"), [obra.ruta("b.md")]);
    assert_eq!(obra.hay("a.md").as_deref(), Some(texto));
}

/// Codex no ha podido, porque la persona ya había hecho ese mismo cambio.
#[test]
fn si_falla_y_nadie_sabe_como_estaba_no_es_suyo() {
    let obra = Obra::nueva("ya-estaba");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    obra.pon("a.md", b"DOS\n");
    let suyo = json!({"ruta": obra.ruta("a.md"), "a": "", "clase": "cambia", "parche": "@@ -1 +1 @@\n-dos\n+DOS\n"});
    diario.va_a("1", "Edit", &json!({"file_path": obra.ruta("a.md"), "archivos": [suyo]}), &obra.sitio());
    diario.hecho("1", true, "");
    diario.acaba();
    assert_eq!(diario.punto("m1").unwrap(), Punto::default());
}

#[test]
fn lo_que_borra_sin_decir_que_ponia_consta() {
    let obra = Obra::nueva("borra-callada");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    let borra = |diario: &mut Diario, nombre: &str| {
        let dicho = json!({"file_path": obra.ruta(nombre), "archivos": [{"ruta": obra.ruta(nombre), "clase": "borra"}]});
        obra.quita(nombre);
        diario.va_a(nombre, "Edit", &dicho, &obra.sitio());
        diario.hecho(nombre, false, "");
    };
    obra.pon("leido.md", b"uno\n");
    obra.lee(&mut diario, "leido.md");
    borra(&mut diario, "leido.md");
    borra(&mut diario, "en el retrato.md");
    borra(&mut diario, "sin saber.md");
    diario.con_el_retrato("m1", |ruta| if ruta.ends_with("en el retrato.md") { DelRetrato::Asi(b"dos\n".to_vec()) } else { DelRetrato::NoConsta });
    assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"uno\n".to_vec())));
    assert_eq!(obra.era(&mut diario, "m1", "en el retrato.md"), Some(Some(b"dos\n".to_vec())));
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("sin saber.md")]);
    assert_eq!(obra.vuelve(&mut diario, "m1").len(), 2);
}

#[test]
fn lo_que_cambio_antes_de_cortarse_o_fallar_consta() {
    let obra = Obra::nueva("a-la-mitad");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    let edita = |nombre: &str| json!({"file_path": obra.ruta(nombre), "old_string": "uno", "new_string": "dos"});
    // Lo escribe, y se corta antes de decirlo. Uno lo había leído, y el otro no.
    obra.pon("leido.md", b"uno\n");
    obra.lee(&mut diario, "leido.md");
    for nombre in ["leido.md", "sin leer.md"] {
        obra.pon(nombre, b"dos\n");
        diario.va_a(nombre, "Edit", &edita(nombre), &obra.sitio());
    }
    diario.acaba();
    assert_eq!(obra.era(&mut diario, "m1", "leido.md"), Some(Some(b"uno\n".to_vec())));
    assert!(!obra.de_otro(&mut diario, "m1", "leido.md"));
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("sin leer.md")]);
    // Con permiso, cambia uno y falla. Luego lo vuelve a tocar: no estaba como lo dejó al fallar.
    obra.pon("falla.md", b"cero\n");
    diario.va_a("f", "Edit", &json!({"file_path": obra.ruta("falla.md")}), &obra.sitio());
    diario.permitido("f", Mirados::de(&json!({"file_path": obra.ruta("falla.md")}), &obra.sitio()));
    obra.pon("falla.md", b"a medias\n");
    diario.hecho("f", true, "");
    obra.cambia(&mut diario, "g", "falla.md", "entero\n");
    assert_eq!(obra.era(&mut diario, "m1", "falla.md"), Some(Some(b"cero\n".to_vec())));
    assert!(obra.de_otro(&mut diario, "m1", "falla.md"));
}

/// Sin preguntar nada, a los dos se les dice que sí antes de que haga el primero.
#[test]
fn dos_permisos_seguidos_para_el_mismo_archivo_no_parecen_de_otro() {
    let obra = Obra::nueva("dos-permisos");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    obra.pon("a.md", b"uno\ndos\n");
    let paso = |antes: &str, ahora: &str| json!({"file_path": obra.ruta("a.md"), "old_string": antes, "new_string": ahora});
    for (id, dicho) in [("1", paso("uno", "UNO")), ("2", paso("dos", "DOS"))] {
        diario.va_a(id, "Edit", &dicho, &obra.sitio());
        diario.permitido(id, Mirados::de(&dicho, &obra.sitio()));
    }
    obra.pon("a.md", b"UNO\nDOS\n");
    diario.hecho("1", false, "");
    diario.hecho("2", false, "");
    assert!(!obra.de_otro(&mut diario, "m1", "a.md"));
    assert_eq!(obra.era(&mut diario, "m1", "a.md"), Some(Some(b"uno\ndos\n".to_vec())));
}

#[test]
fn otras_maneras_de_contarlo() {
    let obra = Obra::nueva("maneras");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    // Uno nuevo, con un texto vacío delante en vez de nada.
    obra.pon("nuevo.md", b"hola\n");
    obra.cuenta(&mut diario, "a", "nuevo.md", Some(""), "hola\n");
    assert_eq!(obra.era(&mut diario, "m1", "nuevo.md"), Some(None));
    // Lo cuenta con los finales de línea de Linux, y el archivo los tiene de Windows.
    obra.pon("de windows.md", b"UNO\r\ndos\r\n");
    obra.cuenta(&mut diario, "b", "de windows.md", Some("uno\ndos\n"), "UNO\ndos\n");
    assert_eq!(obra.era(&mut diario, "m1", "de windows.md"), Some(Some(b"uno\r\ndos\r\n".to_vec())));
    // El mismo archivo, dicho de dos maneras.
    obra.pon("mismo.md", b"uno\n");
    for (id, dicha, antes, ahora) in [("c", "./mismo.md", "uno\n", "dos\n"), ("d", "sub/../MISMO.md", "dos\n", "tres\n")] {
        obra.pon("mismo.md", ahora.as_bytes());
        let suyo = json!({"ruta": dicha, "clase": "cambia", "antes": antes, "ahora": ahora});
        diario.va_a(id, "Edit", &json!({"file_path": dicha, "archivos": [suyo]}), &obra.sitio());
        diario.hecho(id, false, "");
    }
    assert_eq!(obra.era(&mut diario, "m1", "mismo.md"), Some(Some(b"uno\n".to_vec())));
    assert_eq!(diario.punto("m1").unwrap().archivos.len(), 3);
    // Dos cambios en un paso, y el segundo falla: el archivo solo lo ha tocado ella.
    obra.pon("dos.md", b"uno\n");
    diario.va_a("e", "Edit", &json!({"file_path": obra.ruta("dos.md")}), &obra.sitio());
    diario.va_a("f", "Edit", &json!({"file_path": obra.ruta("dos.md")}), &obra.sitio());
    obra.pon("dos.md", b"dos\n");
    diario.hecho("f", true, "");
    obra.cuenta(&mut diario, "e", "dos.md", Some("uno\n"), "dos\n");
    assert!(!obra.de_otro(&mut diario, "m1", "dos.md"));
    // Mueve uno y cambia otro a la vez, y Lup mira tarde.
    obra.pon("b.md", b"UNO\n");
    obra.pon("c.md", b"DOS\n");
    let (b, c) = (obra.ruta("b.md"), obra.ruta("c.md"));
    let archivos = json!([{"ruta": b, "clase": "cambia", "antes": "uno\n", "ahora": "UNO\n"}, {"ruta": c, "clase": "cambia", "antes": "dos\n", "ahora": "DOS\n"}]);
    let dicho = json!({"file_path": b, "archivos": archivos, "sitios": [obra.ruta("a.md"), b, c], "movidos": [{"de": "a.md", "a": "b.md"}]});
    diario.va_a("g", "Edit", &dicho, &obra.sitio());
    diario.hecho("g", false, "");
    let era = |diario: &mut Diario, nombre: &str| obra.era(diario, "m1", nombre).unwrap();
    assert_eq!((era(&mut diario, "a.md"), era(&mut diario, "b.md"), era(&mut diario, "c.md")), (Some(b"uno\n".to_vec()), None, Some(b"dos\n".to_vec())));
}

#[test]
fn en_lo_que_no_es_texto_tambien_se_nota_lo_de_otro() {
    let obra = Obra::nueva("no-es-texto");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    // «año» y luego «aáo», como los escribía Windows antes: leídos como texto de ahora salen igual.
    obra.pon("viejo.txt", b"x");
    diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("viejo.txt")}), &obra.sitio());
    obra.pon("viejo.txt", b"a\xf1o");
    diario.hecho("a", false, "");
    obra.pon("viejo.txt", b"a\xe1o");
    assert_eq!(obra.vuelve(&mut diario, "m1"), [] as [PathBuf; 0]);
    obra.pon("viejo.txt", b"a\xf1o");
    assert_eq!(obra.vuelve(&mut diario, "m1"), [obra.ruta("viejo.txt")]);
    assert_eq!(obra.hay("viejo.txt").as_deref(), Some("x"));
}

/// Números que parecen al azar y son siempre los mismos: si algo falla, se puede repetir.
struct Azar(u64);

impl Azar {
    fn de(&mut self, cuantos: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % cuantos as u64) as usize
    }

    fn si(&mut self, uno_de_cada: usize) -> bool {
        self.de(uno_de_cada) == 0
    }
}

/// Una IA y alguien más que mete líneas cuando quiere, en una carpeta con tres archivos.
struct Historia {
    obra: Obra,
    azar: Azar,
    diario: Diario,
    a_solas: bool,
    paso: usize,
    ajenas: usize,
    /// Los que ha cambiado sin que haya manera de saberlo.
    sin_prueba: HashSet<usize>,
    contada: String,
}

type Foto = [Option<String>; 3];

const NOMBRES: [&str; 3] = ["a.md", "b.md", "c.md"];

impl Historia {
    fn nueva(semilla: u64) -> Self {
        let mut azar = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let obra = Obra::nueva(&format!("azar-{semilla}"));
        if !azar.si(4) {
            obra.pon("a.md", b"principio\nmedio\nfinal\n");
        }
        let (diario, a_solas) = (obra.hilo(1), azar.si(3));
        Self { obra, azar, diario, a_solas, paso: 0, ajenas: 0, sin_prueba: HashSet::new(), contada: String::new() }
    }

    fn di(&mut self, que: String) {
        self.contada += &format!("\n  {que}");
    }

    fn foto(&self) -> Foto {
        NOMBRES.map(|nombre| self.obra.hay(nombre))
    }

    fn otro_mete(&mut self) {
        if self.a_solas {
            return;
        }
        let nombre = NOMBRES[self.azar.de(3)];
        self.ajenas += 1;
        let (habia, suya) = (self.obra.hay(nombre).unwrap_or_default(), format!("ajena {}\n", self.ajenas));
        let queda = if self.azar.si(2) { habia + &suya } else { suya + &habia };
        self.obra.pon(nombre, queda.as_bytes());
        self.di(format!("otro mete «ajena {}» en {nombre}: {queda:?}", self.ajenas));
    }

    fn dice(&mut self, id: &str, nombre: &str, entrada: &Value) {
        self.diario.va_a(id, nombre, entrada, &self.obra.sitio());
    }

    fn un_paso(&mut self) {
        self.paso += 1;
        let (cual, id) = (self.azar.de(3), format!("p{}", self.paso));
        let hay = self.obra.hay(NOMBRES[cual]);
        match self.azar.de(9) {
            8 if hay.is_some() => {
                if let Some(a) = (0..3).find(|a| self.obra.hay(NOMBRES[*a]).is_none()) {
                    self.copia_y_borra(&id, cual, a);
                }
            }
            0 if hay.is_some() => self.borra(&id, cual),
            1 if hay.is_some() => {
                if let Some(a) = (0..3).find(|a| self.obra.hay(NOMBRES[*a]).is_none()) {
                    self.mueve(&id, cual, a);
                }
            }
            2 if hay.is_some() => self.dos_a_la_vez(&id, cual),
            _ => self.cambia(&id, cual),
        }
    }

    /// Cómo acaba un paso que ya ha hecho lo suyo. Casi siempre, bien.
    fn acaba(&mut self, id: &str, cuales: &[usize], sabido: bool, dicho: &str) {
        match self.azar.de(8) {
            0 => {
                self.di("  se corta sin decirlo".into());
                self.diario.acaba();
            }
            1 => {
                self.di("  dice que ha fallado, y lo ha hecho".into());
                self.diario.hecho(id, true, "");
            }
            _ => return self.diario.hecho(id, false, dicho),
        }
        if !sabido {
            self.sin_prueba.extend(cuales);
        }
    }

    fn borra(&mut self, id: &str, cual: usize) {
        let (nombre, ruta) = (NOMBRES[cual], self.obra.ruta(NOMBRES[cual]));
        let (leido, a_tiempo, lo_dice) = (self.azar.si(2), self.azar.si(2), self.azar.si(2));
        if leido {
            self.obra.lee(&mut self.diario, nombre);
        }
        let texto = self.obra.hay(nombre).unwrap();
        let mut suyo = json!({"ruta": ruta, "clase": "borra"});
        if lo_dice {
            suyo["parche"] = json!(texto);
        }
        let dicho = json!({"file_path": ruta, "archivos": [suyo]});
        if a_tiempo {
            self.dice(id, "Edit", &dicho);
        }
        self.obra.quita(nombre);
        self.di(format!("{id}: borra {nombre}, leído {leido}, a tiempo {a_tiempo}, lo dice {lo_dice}"));
        self.dice(id, "Edit", &dicho);
        self.acaba(id, &[cual], leido || a_tiempo, "");
    }

    fn mueve(&mut self, id: &str, cual: usize, a: usize) {
        let (de, al) = (self.obra.ruta(NOMBRES[cual]), self.obra.ruta(NOMBRES[a]));
        let (a_tiempo, codex, cambia) = (self.azar.si(2), self.azar.si(2), self.azar.si(2));
        let antes = self.obra.hay(NOMBRES[cual]).unwrap();
        let ahora = if cambia { format!("{antes}ia {}\n", self.paso) } else { antes.clone() };
        let dicho = if codex {
            let largo = antes.lines().count();
            let parche = if cambia { format!("@@ -{largo},0 +{},1 @@\n+ia {}\n", largo + 1, self.paso) } else { String::new() };
            json!({"file_path": de, "archivos": [{"ruta": de, "a": al, "clase": "cambia", "parche": parche}]})
        } else {
            let suyo = json!({"ruta": al, "clase": "cambia", "antes": antes, "ahora": ahora});
            json!({"file_path": al, "archivos": [suyo], "sitios": [de, al], "movidos": [{"de": NOMBRES[cual], "a": NOMBRES[a]}]})
        };
        if a_tiempo {
            self.dice(id, "Edit", &dicho);
        }
        fs::rename(&de, &al).unwrap();
        self.obra.pon(NOMBRES[a], ahora.as_bytes());
        self.di(format!("{id}: mueve {} a {}, a tiempo {a_tiempo}, como Codex {codex}: {ahora:?}", NOMBRES[cual], NOMBRES[a]));
        self.dice(id, "Edit", &dicho);
        self.acaba(id, &[cual, a], false, "");
    }

    /// Lo mueve sin decirlo: lo escribe en otro sitio, tal cual o con algo más, y borra el de antes, a veces con una orden.
    fn copia_y_borra(&mut self, id: &str, cual: usize, a: usize) {
        let (de, al) = (self.obra.ruta(NOMBRES[cual]), self.obra.ruta(NOMBRES[a]));
        let (cambia, orden, borra_antes) = (self.azar.si(2), self.azar.si(2), self.azar.si(3));
        self.obra.lee(&mut self.diario, NOMBRES[cual]);
        let texto = self.obra.hay(NOMBRES[cual]).unwrap();
        // De uno vacío no se puede decir que se parezca a otro: si lo borra con una orden, no hay manera de saber que ha sido ella.
        if texto.is_empty() && orden {
            self.sin_prueba.insert(cual);
        }
        let queda = if cambia { format!("{texto}ia {}\n", self.paso) } else { texto };
        self.di(format!("{id}: copia {} a {} y lo borra, con una orden {orden}, borra antes {borra_antes}: {queda:?}", NOMBRES[cual], NOMBRES[a]));
        let (borrar, copiar) = (format!("{id}b"), format!("{id}c"));
        for toca_borrar in if borra_antes { [true, false] } else { [false, true] } {
            if toca_borrar && orden {
                self.dice(&borrar, "Bash", &json!({"command": "rm"}));
                self.obra.quita(NOMBRES[cual]);
                self.diario.hecho(&borrar, false, "");
            } else if toca_borrar {
                self.dice(&borrar, "Edit", &json!({"file_path": de, "archivos": [{"ruta": de, "clase": "borra"}]}));
                self.obra.quita(NOMBRES[cual]);
                self.diario.hecho(&borrar, false, "");
            } else {
                self.obra.pon(NOMBRES[a], queda.as_bytes());
                self.dice(&copiar, "Write", &json!({"file_path": al, "content": queda}));
                self.diario.hecho(&copiar, false, "Created file");
            }
        }
    }

    /// Dos cambios en un mismo paso, con permiso o sin él. Del primero no cuenta nada.
    fn dos_a_la_vez(&mut self, id: &str, cual: usize) {
        let (nombre, ruta) = (NOMBRES[cual], self.obra.ruta(NOMBRES[cual]));
        let (leido, permiso) = (self.azar.si(2), self.azar.si(2));
        if leido {
            self.obra.lee(&mut self.diario, nombre);
        }
        let habia = self.obra.hay(nombre).unwrap();
        let suyas: Vec<String> = habia.lines().filter(|linea| !linea.starts_with("ajena")).map(String::from).collect();
        if suyas.len() < 2 {
            return self.cambia(id, cual);
        }
        let medio = habia.replacen(&suyas[0], &format!("uno {}", self.paso), 1);
        let queda = medio.replacen(&suyas[1], &format!("dos {}", self.paso), 1);
        let ids = [format!("{id}a"), format!("{id}b")];
        let pasos = [(&suyas[0], "uno"), (&suyas[1], "dos")]
            .map(|(quita, pone)| json!({"file_path": ruta, "old_string": quita, "new_string": format!("{pone} {}", self.paso)}));
        self.di(format!("{id}: dos a la vez en {nombre}, leído {leido}, permiso {permiso}: {queda:?}"));
        for (id, dicho) in ids.iter().zip(&pasos).filter(|_| permiso) {
            self.dice(id, "Edit", dicho);
            self.diario.permitido(id, Mirados::de(dicho, &self.obra.sitio()));
        }
        self.obra.pon(nombre, queda.as_bytes());
        ids.iter().zip(&pasos).for_each(|(id, dicho)| self.dice(id, "Edit", dicho));
        self.diario.hecho(&ids[0], false, "");
        if self.azar.si(2) {
            let suyo = json!({"ruta": ruta, "clase": "cambia", "antes": medio, "ahora": queda});
            self.dice(&ids[1], "Edit", &json!({"file_path": ruta, "archivos": [suyo]}));
        }
        self.diario.hecho(&ids[1], false, "");
    }

    /// Escribe un archivo entero, o cambia una línea por otra. Con permiso o sin él.
    fn cambia(&mut self, id: &str, cual: usize) {
        let (nombre, ruta) = (NOMBRES[cual], self.obra.ruta(NOMBRES[cual]));
        let suya = |linea: &&str| !linea.starts_with("ajena");
        // Si no hay ninguna línea que cambiar, solo puede escribirlo entero.
        let escribe = self.azar.si(3) || !self.obra.hay(nombre).is_some_and(|habia| habia.lines().any(|linea| suya(&linea)));
        // La que escribe un archivo entero parte de lo que ha leído, aunque luego haya cambiado.
        let (leido, ha_leido) = (self.obra.hay(nombre), escribe || self.azar.si(3));
        if ha_leido {
            self.obra.lee(&mut self.diario, nombre);
        }
        if self.azar.si(4) {
            self.otro_mete();
        }
        let mut habia = self.obra.hay(nombre);
        let suyas: Vec<String> = habia.iter().flat_map(|habia| habia.lines()).filter(suya).map(String::from).collect();
        let mut quita = if suyas.is_empty() { String::new() } else { suyas[self.azar.de(suyas.len())].clone() };
        let mut pone = format!("ia {}", self.paso);
        if !escribe && self.azar.si(4) {
            (quita, pone) = (format!("{quita}\n"), String::new());
        }
        let queda = |habia: &Option<String>| match escribe {
            true => format!("{}{pone}\n", leido.clone().unwrap_or_default()),
            false => habia.clone().unwrap_or_default().replacen(&quita, &pone, 1),
        };
        let entrada = |queda: &str| match escribe {
            true => json!({"file_path": ruta, "content": queda}),
            false => json!({"file_path": ruta, "old_string": quita, "new_string": pone}),
        };
        let (a_tiempo, espera) = (self.azar.si(2), self.azar.si(3));
        let herramienta = if escribe { "Write" } else { "Edit" };
        self.di(format!("{id}: {herramienta} {nombre}, leído {ha_leido}, a tiempo {a_tiempo}, espera {espera}, «{quita}» por «{pone}»"));
        if a_tiempo || espera {
            self.dice(id, herramienta, &entrada(&queda(&habia)));
        }
        if espera {
            // La persona se lo piensa, y mientras tanto puede pasar de todo.
            if self.azar.si(2) {
                self.otro_mete();
            }
            if self.azar.si(3) {
                self.diario.negado(id);
                self.di("  se le dice que no".into());
                return self.diario.hecho(id, true, "");
            }
            if self.azar.si(4) {
                self.di("  se corta sin hacerlo".into());
                return self.diario.acaba();
            }
            self.diario.permitido(id, Mirados::de(&json!({"file_path": ruta}), &self.obra.sitio()));
            habia = self.obra.hay(nombre);
        }
        let nueva = queda(&habia);
        if habia.as_deref() == Some(&nueva) {
            return self.diario.hecho(id, true, "");
        }
        self.obra.pon(nombre, nueva.as_bytes());
        self.di(format!("  lo hace: {nueva:?}"));
        if !(a_tiempo || espera) {
            self.dice(id, herramienta, &entrada(&nueva));
        }
        // Justo después, antes de que Lup mire.
        if self.azar.si(6) {
            self.otro_mete();
        }
        if self.azar.si(2) {
            let clase = if habia.is_some() { "cambia" } else { "nuevo" };
            let suyo = json!({"ruta": ruta, "clase": clase, "antes": habia, "ahora": nueva});
            self.dice(id, "Edit", &json!({"file_path": ruta, "archivos": [suyo]}));
            self.di("  lo cuenta entero".into());
        }
        let dicho = if habia.is_some() { "Wrote file" } else { "Created file" };
        let dicho = if self.azar.si(3) { "" } else { dicho };
        self.acaba(id, &[cual], ha_leido || a_tiempo || espera, dicho);
    }

    /// Vuelve a ese mensaje y mira que no falte nada. Devuelve cuántos han vuelto.
    fn vuelve(&mut self, numero: &str, estaba: &Foto) -> usize {
        let antes = self.foto();
        let punto = self.diario.punto(numero).unwrap();
        // Lo mismo que enseña la tarjeta.
        let (vistos, sin_saber) = los_de_lup(&punto.archivos, &punto.hecho.archivos, self.diario.carpeta());
        let marcados: Vec<_> = vistos.iter().filter(|uno| uno.otra_mano).map(|uno| uno.ruta.clone()).collect();
        let vueltos = self.obra.vuelve(&mut self.diario, numero);
        self.di(format!("vuelve a {numero}: {vueltos:?}"));
        let (ahora, contada) = (self.foto(), &self.contada);
        let ajenas = |foto: &Foto| -> HashSet<String> {
            let lineas = foto.iter().flatten().flat_map(|texto| texto.lines()).filter(|linea| linea.starts_with("ajena"));
            lineas.map(String::from).collect()
        };
        let (habia, quedan) = (ajenas(&antes), ajenas(&ahora));
        let faltan: Vec<_> = habia.difference(&quedan).collect();
        assert!(faltan.is_empty(), "se ha perdido {faltan:?} de otro{contada}");
        // Lo que ya estaba al mandar ese mensaje, y sigue en algún sitio, no puede desaparecer.
        let lineas = |foto: &Foto| -> HashSet<String> { foto.iter().flatten().flat_map(|texto| texto.lines()).map(String::from).collect() };
        let (hay, queda) = (lineas(&antes), lineas(&ahora));
        let faltan: Vec<_> = lineas(estaba).into_iter().filter(|linea| hay.contains(linea) && !queda.contains(linea)).collect();
        assert!(faltan.is_empty(), "ya no está {faltan:?}, que estaba en {numero}{contada}");
        for (cual, nombre) in NOMBRES.iter().enumerate() {
            let es_el = |ruta: &PathBuf| mismo(ruta, &self.obra.ruta(nombre));
            let vuelto = vueltos.iter().any(es_el);
            assert!(vuelto || ahora[cual] == antes[cual], "{nombre} no volvía, y ha cambiado{contada}");
            let dicho = marcados.iter().chain(&sin_saber).any(es_el);
            if self.a_solas && !self.sin_prueba.contains(&cual) {
                assert!(dicho || ahora[cual] == estaba[cual], "{nombre} no está como en {numero}, y no se dice: {:?}{contada}", ahora[cual]);
            }
        }
        if self.a_solas && self.sin_prueba.is_empty() {
            assert!(marcados.is_empty(), "no hay nadie más, y dice que sí: {marcados:?}{contada}");
        }
        vueltos.len()
    }
}

/// Pase lo que pase, al volver ninguna línea de otro desaparece de la carpeta. En una de cada tres historias no hay nadie
/// más: ahí todo tiene que quedar justo como estaba, o decirse que no, y no se puede sospechar de nadie.
#[test]
fn pase_lo_que_pase_no_se_pierde_nada_de_otro() {
    // Para probar muchas más: LUP_HISTORIAS=1000-1999
    let cuales = std::env::var("LUP_HISTORIAS").ok();
    let cuales = cuales.as_deref().and_then(|dicho| dicho.split_once('-')).and_then(|(de, a)| Some((de.parse().ok()?, a.parse().ok()?)));
    let (de, a): (u64, u64) = cuales.unwrap_or((1, 60));
    let mut han_vuelto = 0;
    for semilla in de..=a {
        let mut una = Historia::nueva(semilla);
        una.di(format!("semilla {semilla}, a solas {}", una.a_solas));
        // Los mensajes que siguen en la conversación, y cómo estaba todo al mandarlos.
        let mut siguen: Vec<(String, Foto)> = vec![];
        let mensajes = 1 + una.azar.de(3);
        for mensaje in 0..mensajes {
            let (numero, foto) = (format!("m{mensaje}"), una.foto());
            siguen.push((numero.clone(), foto.clone()));
            una.diario.mensaje(&numero);
            una.di(format!("mensaje {numero}"));
            for _ in 0..1 + una.azar.de(4) {
                una.un_paso();
            }
            una.diario.acaba();
            if una.azar.si(2) {
                una.di("con el retrato".into());
                let rutas = NOMBRES.map(|nombre| una.obra.ruta(nombre));
                una.diario.con_el_retrato(&numero, |ruta| {
                    let cual = rutas.iter().position(|suya| mismo(ruta, suya)).unwrap();
                    foto[cual].clone().map_or(DelRetrato::NoConsta, |texto| DelRetrato::Asi(texto.into_bytes()))
                });
            }
            if una.azar.si(4) {
                una.otro_mete();
            }
            if una.azar.si(5) {
                una.diario = una.obra.hilo(1);
            }
            // A veces vuelve, y sigue desde ahí.
            if mensaje + 1 == mensajes || una.azar.si(3) {
                let a_cual = una.azar.de(siguen.len());
                let (numero, estaba) = siguen[a_cual].clone();
                han_vuelto += una.vuelve(&numero, &estaba);
                siguen.truncate(a_cual);
            }
        }
    }
    println!("han vuelto {han_vuelto}");
    assert!(han_vuelto as u64 > (a - de) / 4, "si casi nada vuelve, esto no prueba nada: {han_vuelto}");
}

#[test]
fn lo_que_cambia_codex_tambien_vuelve() {
    let obra = Obra::nueva("codex");
    let mut diario = obra.hilo(1);
    diario.mensaje("t1");
    let hace = |diario: &mut Diario, id: &str, archivos: Value| {
        // Lo que cuenta al empezar y al acabar es lo mismo. Aquí ya estaba hecho cuando Lup miró.
        for _ in 0..2 {
            diario.va_a(id, "Edit", &json!({"file_path": archivos[0]["ruta"], "archivos": archivos}), &obra.sitio());
        }
        diario.hecho(id, false, "");
    };
    obra.pon("a.md", b"uno\r\nDOS\r\n");
    obra.pon("nuevo.md", b"hola\n");
    hace(&mut diario, "1", json!([
        {"ruta": obra.ruta("a.md"), "a": "", "clase": "cambia", "parche": "@@ -1,2 +1,2 @@\n uno\n-dos\n+DOS\n"},
        {"ruta": obra.ruta("nuevo.md"), "a": "", "clase": "nuevo", "parche": "hola\n"},
        {"ruta": obra.ruta("borrado.md"), "a": "", "clase": "borra", "parche": "adiós\n"},
    ]));
    obra.pon("sub/b.md", b"DOS\n");
    hace(&mut diario, "2", json!([{"ruta": obra.ruta("b.md"), "a": obra.ruta("sub/b.md"), "clase": "cambia", "parche": "@@ -1 +1 @@\n-dos\n+DOS\n"}]));
    // Este no cuadra con lo que hay: se dice, y no se toca.
    obra.pon("c.md", b"otra cosa\n");
    hace(&mut diario, "3", json!([{"ruta": obra.ruta("c.md"), "a": "", "clase": "cambia", "parche": "@@ -1 +1 @@\n-dos\n+DOS\n"}]));
    for (nombre, era) in [
        ("a.md", Some(&b"uno\r\ndos\r\n"[..])), ("nuevo.md", None), ("borrado.md", Some("adiós\n".as_bytes())), ("b.md", Some(b"dos\n")), ("sub/b.md", None),
    ] {
        assert_eq!(obra.era(&mut diario, "t1", nombre), Some(era.map(<[u8]>::to_vec)), "{nombre}");
    }
    assert_eq!(diario.punto("t1").unwrap().hecho.archivos, [obra.ruta("c.md")]);
    // Codex dice el número de su turno más de una vez.
    diario.mensaje("t1");
    assert_eq!(diario.punto("t1").unwrap().archivos.len(), 5);
}

/// Quien escribe un archivo primero lo vacía y luego lo llena: Lup puede mirar justo en medio.
#[test]
fn mirar_a_mitad_de_escribir_no_engana() {
    let obra = Obra::nueva("a-mitad");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    let mira = |diario: &mut Diario, id: &str, nombre: &str, a_mitad: &[u8]| {
        obra.pon(nombre, a_mitad);
        diario.va_a(id, "Edit", &json!({"file_path": obra.ruta(nombre)}), &obra.sitio());
        obra.pon(nombre, b"uno\ndos\n");
    };
    // Vacío, es lo suyo a mitad. Con algo, puede ser lo suyo o lo que ya había: de eso no se sabe.
    for (id, nombre, a_mitad, era) in [("a", "vacio.md", &b""[..], Some(None)), ("b", "medio.md", b"uno\n", None)] {
        mira(&mut diario, id, nombre, a_mitad);
        obra.cuenta(&mut diario, id, nombre, None, "uno\ndos\n");
        assert_eq!(obra.era(&mut diario, "m1", nombre), era, "{nombre}");
    }
    mira(&mut diario, "c", "cambia.md", b"");
    obra.cuenta(&mut diario, "c", "cambia.md", Some("cero\n"), "uno\ndos\n");
    assert_eq!(obra.era(&mut diario, "m1", "cambia.md"), Some(Some(b"cero\n".to_vec())));
    // Sin que cuente nada no hay con qué compararlo: volver ahí lo dejaría vacío.
    mira(&mut diario, "d", "callado.md", b"");
    diario.hecho("d", false, "");
    assert_eq!(obra.era(&mut diario, "m1", "callado.md"), None);
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("medio.md"), obra.ruta("callado.md")]);
    // Y si al mirar no estaba porque lo estaba cambiando por otro, tampoco se borra.
    diario.va_a("e", "Edit", &json!({"file_path": obra.ruta("cambiado.md")}), &obra.sitio());
    obra.pon("cambiado.md", b"dos\n");
    obra.cuenta(&mut diario, "e", "cambiado.md", Some("uno\n"), "dos\n");
    assert_eq!(obra.era(&mut diario, "m1", "cambiado.md"), Some(Some(b"uno\n".to_vec())));
}

#[test]
fn un_cambio_del_que_no_cuenta_nada_se_dice() {
    let obra = Obra::nueva("no-cuenta");
    obra.pon("visto.md", b"uno");
    obra.pon("no visto.md", b"uno");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("visto.md")}), &obra.sitio());
    obra.pon("visto.md", b"dos");
    diario.hecho("a", false, "");
    obra.pon("no visto.md", b"dos");
    diario.va_a("b", "Edit", &json!({"file_path": obra.ruta("no visto.md")}), &obra.sitio());
    diario.hecho("b", false, "");
    assert_eq!(obra.era(&mut diario, "m1", "visto.md"), Some(Some(b"uno".to_vec())));
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos, [obra.ruta("no visto.md")]);
    // Si ha fallado, o la persona ha dicho que no, y todo sigue igual, no ha tocado nada.
    obra.pon("igual.md", b"uno");
    diario.va_a("c", "Edit", &json!({"file_path": obra.ruta("igual.md")}), &obra.sitio());
    diario.hecho("c", true, "");
    assert_eq!(diario.punto("m1").unwrap().hecho.archivos.len(), 1);
}

#[test]
fn si_se_corta_a_medias_lo_que_cambio_consta() {
    let obra = Obra::nueva("a-medias");
    obra.pon("a.md", b"uno");
    obra.pon("quieto.md", b"uno");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    diario.va_a("a", "Edit", &json!({"file_path": obra.ruta("a.md"), "old_string": "uno", "new_string": "dos"}), &obra.sitio());
    diario.va_a("b", "Edit", &json!({"file_path": obra.ruta("quieto.md")}), &obra.sitio());
    diario.va_a("c", "Bash", &json!({"command": "npm run pan"}), &obra.sitio());
    obra.pon("a.md", b"dos");
    diario.acaba();
    let punto = diario.punto("m1").unwrap();
    assert_eq!(punto.archivos.len(), 1);
    assert_eq!(obra.era(&mut diario, "m1", "a.md"), Some(Some(b"uno".to_vec())));
    assert_eq!(punto.hecho, Hecho { ordenes: vec!["npm run pan".into()], ..Hecho::default() });
}

#[test]
fn se_apunta_lo_que_no_se_puede_deshacer() {
    let obra = Obra::nueva("hecho");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    for (id, nombre, entrada) in [
        ("a", "Bash", json!({"command": "npm i"})),
        ("b", "subagent", json!({"description": "Mira los precios"})),
        ("c", "supabase_run_sql", json!({})),
        ("d", "todowrite", json!({})),
        ("e", "Read", json!({"file_path": "a.md"})),
    ] {
        diario.va_a(id, nombre, &json!({}), &obra.sitio());
        diario.va_a(id, nombre, &entrada, &obra.sitio());
        diario.hecho(id, false, "");
    }
    assert_eq!(diario.punto("m1").unwrap().hecho, Hecho {
        ordenes: vec!["npm i".into()],
        agentes: vec!["Mira los precios".into()],
        fuera: vec!["supabase_run_sql".into()],
        archivos: vec![],
    });
}

#[test]
fn lo_que_devuelve_lup_no_parece_de_otro() {
    let obra = Obra::nueva("vuelta");
    obra.pon("a.md", b"0");
    let mut diario = obra.hilo(1);
    for (numero, id, queda) in [("m1", "a", "1"), ("m2", "b", "2")] {
        diario.mensaje(numero);
        obra.cambia(&mut diario, id, "a.md", queda);
    }
    // Vuelve al segundo, y sigue por otro lado.
    obra.pon("a.md", b"1");
    diario.han_vuelto(vec![(obra.ruta("a.md"), Some(b"2".to_vec()), Some(b"1".to_vec()))]);
    diario.mensaje("m3");
    obra.cambia(&mut diario, "c", "a.md", "3");
    assert!(!obra.de_otro(&mut diario, "m1", "a.md"));
    assert_eq!(obra.era(&mut diario, "m1", "a.md"), Some(Some(b"0".to_vec())));
    assert_eq!(obra.era(&mut diario, "m3", "a.md"), Some(Some(b"1".to_vec())));
    // Al deshacer el haber vuelto, eso ya no consta.
    obra.pon("a.md", b"1");
    diario.han_vuelto(vec![(obra.ruta("a.md"), Some(b"3".to_vec()), Some(b"1".to_vec()))]);
    diario.deshecha();
    diario.deshecha();
    assert_eq!(diario.punto("m3").unwrap().archivos[0].dejo.as_deref(), Some("3"));
}

#[test]
fn no_se_guarda_lo_que_ya_no_hace_falta() {
    let obra = Obra::nueva("limpio");
    obra.pon("a.md", b"0");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    for n in 1..=6 {
        obra.cambia(&mut diario, &n.to_string(), "a.md", &n.to_string());
    }
    let guardados = fs::read_dir(diario.carpeta()).unwrap().count();
    assert_eq!(guardados, 3, "el índice, cómo estaba y cómo ha quedado");
}

#[test]
fn si_no_se_puede_guardar_como_estaba_no_vuelve() {
    let obra = Obra::nueva("sin-sitio");
    obra.pon("a.md", b"0");
    let mut diario = obra.hilo(1);
    diario.mensaje("m1");
    // Donde iría su carpeta hay un archivo: no se deja escribir nada.
    fs::remove_dir_all(diario.carpeta()).unwrap();
    fs::write(diario.carpeta(), b"").unwrap();
    obra.cambia(&mut diario, "a", "a.md", "1");
    let punto = diario.punto("m1").unwrap();
    assert_eq!((punto.archivos.len(), punto.hecho.archivos), (0, vec![obra.ruta("a.md")]));
}
