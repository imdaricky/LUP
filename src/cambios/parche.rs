// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un parche de git entendido línea a línea y sin perder ni una letra: con él se enseña lo que ha cambiado y también se
//! quita o se prepara un trozo. Por eso aquí todo va en bytes: un archivo puede llevar finales de línea de Windows, no
//! acabar en uno, o no ser del todo texto.

use std::ops::Range;

use crate::motor::herramienta::Signo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linea {
    pub signo: Signo,
    /// Sin el final de línea, pero con el retorno de Windows si git lo ve.
    pub texto: Vec<u8>,
    /// La última de un archivo puede no llevarlo.
    pub con_final: bool,
    /// Su número en lo de antes y en lo de ahora, desde 1.
    pub antes: Option<usize>,
    pub ahora: Option<usize>,
}

impl Linea {
    pub fn se_lee(&self) -> String {
        let texto = self.texto.strip_suffix(b"\r").unwrap_or(&self.texto);
        String::from_utf8_lossy(texto).into_owned()
    }

    /// Con el que se nombra: el de ahora y, si se ha quitado, el que tenía.
    pub fn numero(&self) -> usize {
        self.ahora.or(self.antes).unwrap_or_default()
    }

    /// Como tiene que quedar en el archivo.
    fn entera(&self, de_windows: bool) -> Vec<u8> {
        let mut sale = self.texto.clone();
        if self.con_final {
            if de_windows && !sale.ends_with(b"\r") {
                sale.push(b'\r');
            }
            sale.push(b'\n');
        }
        sale
    }
}

/// Unas cuantas líneas seguidas, con las de alrededor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trozo {
    /// Qué líneas ocupa en lo de antes y en lo de ahora, contando desde 0.
    pub antes: Range<usize>,
    pub ahora: Range<usize>,
    /// Lo que git dice de dónde cae: casi siempre, la función en la que está.
    pub donde: String,
    pub lineas: Vec<Linea>,
}

impl Trozo {
    pub fn cuenta(&self) -> (usize, usize) {
        let de = |signo| self.lineas.iter().filter(|linea| linea.signo == signo).count();
        (de(Signo::Pone), de(Signo::Quita))
    }

    fn quedan(&self, sin: Signo) -> impl Iterator<Item = &Linea> {
        self.lineas.iter().filter(move |linea| linea.signo != sin)
    }
}

/// Los trozos de un parche, desde su primer «@@».
pub fn lee(parche: &[u8]) -> Vec<Trozo> {
    let mut trozos: Vec<Trozo> = vec![];
    // Lo que falta por leer del trozo, de lo de antes y de lo de ahora.
    let (mut faltan, mut sobran) = (0usize, 0usize);
    for linea in parche.split_inclusive(|letra| *letra == b'\n') {
        let linea = linea.strip_suffix(b"\n").unwrap_or(linea);
        if faltan == 0 && sobran == 0 && linea.starts_with(b"@@ ") {
            if let Some(trozo) = cabecera(linea) {
                (faltan, sobran) = (trozo.antes.len(), trozo.ahora.len());
                trozos.push(trozo);
            }
            continue;
        }
        let Some(trozo) = trozos.last_mut() else { continue };
        // «\ No newline at end of file»: lo dice de la línea de justo antes.
        if linea.starts_with(b"\\") {
            trozo.lineas.last_mut().into_iter().for_each(|ultima| ultima.con_final = false);
            continue;
        }
        if faltan == 0 && sobran == 0 {
            continue;
        }
        let signo = match linea.first() {
            Some(b'+') => Signo::Pone,
            Some(b'-') => Signo::Quita,
            _ => Signo::Igual,
        };
        let numero = |rango: &Range<usize>, quedan: usize| rango.end - quedan + 1;
        let antes = (signo != Signo::Pone && faltan > 0).then(|| numero(&trozo.antes, faltan));
        let ahora = (signo != Signo::Quita && sobran > 0).then(|| numero(&trozo.ahora, sobran));
        faltan -= usize::from(antes.is_some());
        sobran -= usize::from(ahora.is_some());
        let texto = linea.get(1..).unwrap_or_default().to_vec();
        trozo.lineas.push(Linea { signo, texto, con_final: true, antes, ahora });
    }
    trozos
}

/// «@@ -12,3 +12,5 @@ fn principal()».
fn cabecera(linea: &[u8]) -> Option<Trozo> {
    let linea = String::from_utf8_lossy(linea);
    let (numeros, donde) = linea.strip_prefix("@@ -")?.split_once(" @@")?;
    let (antes, ahora) = numeros.split_once(" +")?;
    let rango = |dicho: &str| {
        let (desde, cuantas) = dicho.split_once(',').unwrap_or((dicho, "1"));
        let (desde, cuantas): (usize, usize) = (desde.parse().ok()?, cuantas.parse().ok()?);
        // Sin líneas, el número es el de la de delante.
        let desde = if cuantas == 0 { desde } else { desde.checked_sub(1)? };
        Some(desde..desde + cuantas)
    };
    Some(Trozo { antes: rango(antes)?, ahora: rango(ahora)?, donde: donde.trim().to_string(), lineas: vec![] })
}

/// Un archivo en líneas, cada una con su final.
fn en_lineas(archivo: &[u8]) -> Vec<&[u8]> {
    archivo.split_inclusive(|letra| *letra == b'\n').collect()
}

/// Cómo se parecen una línea del archivo y la del parche: igual, igual menos el retorno de Windows que git le quita al
/// leerla, o nada.
fn casa(en_el_archivo: &[u8], linea: &Linea) -> Option<bool> {
    let (texto, con_final) = match en_el_archivo.strip_suffix(b"\n") {
        Some(texto) => (texto, true),
        None => (en_el_archivo, false),
    };
    if con_final != linea.con_final {
        return None;
    }
    match texto == linea.texto {
        true => Some(false),
        false => (texto.strip_suffix(b"\r")? == linea.texto).then_some(true),
    }
}

/// El archivo del disco con esos trozos como estaban antes, y lo demás sin tocar. Lo que vuelve lleva los finales de
/// línea que tiene alrededor. `None`: el archivo ya no es el del parche.
pub fn sin(archivo: &[u8], trozos: &[&Trozo]) -> Option<Vec<u8>> {
    cambia(archivo, trozos, Signo::Pone, true)
}

/// Al revés, y con lo que tiene guardado git, que es letra por letra lo que dice el parche: lo de antes, con esos trozos
/// ya puestos.
pub fn con(guardado: &[u8], trozos: &[&Trozo]) -> Option<Vec<u8>> {
    cambia(guardado, trozos, Signo::Quita, false)
}

/// Lo que tiene guardado git, con esas líneas (desde 0) cambiadas por lo que había antes de ese trozo.
pub fn como_antes(guardado: &[u8], cuales: Range<usize>, trozo: &Trozo) -> Option<Vec<u8>> {
    let lineas = en_lineas(guardado);
    let mut sale = lineas.get(..cuales.start)?.concat();
    lineas.get(cuales.clone())?;
    trozo.quedan(Signo::Pone).for_each(|linea| sale.extend(linea.entera(false)));
    sale.extend(lineas[cuales.end..].concat());
    Some(sale)
}

/// `sobra` es el signo de las líneas que hay ahora en el archivo y se van.
fn cambia(archivo: &[u8], trozos: &[&Trozo], sobra: Signo, del_disco: bool) -> Option<Vec<u8>> {
    let lineas = en_lineas(archivo);
    let entra = if sobra == Signo::Pone { Signo::Quita } else { Signo::Pone };
    let mut sale = Vec::with_capacity(archivo.len());
    let mut va = 0;
    let mut por_orden = trozos.to_vec();
    por_orden.sort_by_key(|trozo| (trozo.ahora.start, trozo.antes.start));
    for trozo in por_orden {
        let sitio = if sobra == Signo::Pone { &trozo.ahora } else { &trozo.antes };
        let (delante, dentro) = (lineas.get(va..sitio.start)?, lineas.get(sitio.clone())?);
        let casan: Vec<bool> = std::iter::zip(dentro, trozo.quedan(entra)).map(|(una, otra)| casa(una, otra)).collect::<Option<_>>()?;
        if trozo.quedan(entra).count() != dentro.len() {
            return None;
        }
        // Los del archivo no son los que guarda git si está puesto que los cambie.
        let de_windows = del_disco
            && match casan.is_empty() {
                false => casan.contains(&true),
                true => lineas.iter().filter(|linea| linea.ends_with(b"\r\n")).count() * 2 > lineas.len(),
            };
        delante.iter().for_each(|linea| sale.extend_from_slice(linea));
        let mut estas = dentro.iter();
        for linea in &trozo.lineas {
            if linea.signo == entra {
                sale.extend(linea.entera(de_windows));
            } else if let Some(esta) = estas.next().filter(|_| linea.signo != sobra) {
                sale.extend_from_slice(esta);
            }
        }
        va = sitio.end;
    }
    lineas.get(va..)?.iter().for_each(|linea| sale.extend_from_slice(linea));
    Some(sale)
}

/// Un número que cambia si cambia algo de lo que hay. No tiene que resistir a nadie: solo darse cuenta.
pub fn huella(que: &[u8]) -> u64 {
    que.iter().fold(0xcbf2_9ce4_8422_2325, |va, letra| (va ^ u64::from(*letra)).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
pub mod pruebas {
    use super::{con, huella, lee, sin};
    use crate::repo;
    use crate::repo::pruebas::{Carpeta, guarda_todo, repo_de_usar_y_tirar};

    /// Lo que git dice que cambia de uno a otro.
    pub fn parche_de(base: &Carpeta, antes: &[u8], ahora: &[u8], alrededor: usize) -> Vec<u8> {
        std::fs::write(base.join("a"), antes).unwrap();
        guarda_todo(base, "antes");
        std::fs::write(base.join("a"), ahora).unwrap();
        let orden = ["diff", &format!("-U{alrededor}"), "--no-ext-diff", "--", "a"];
        repo::bien(repo::lanza(&mut repo::orden(base, &orden), b"").unwrap()).unwrap()
    }

    #[test]
    fn cada_linea_sabe_su_numero_antes_y_ahora() {
        let parche = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -3,3 +3,4 @@ fn uno()\n igual\n-se va\n+llega\n+y esta\n fin\n\
            @@ -20 +21,0 @@\n-sola\n";
        let trozos = lee(parche);
        assert_eq!(trozos.len(), 2);
        assert_eq!((trozos[0].antes.clone(), trozos[0].ahora.clone(), trozos[0].donde.as_str()), (2..5, 2..6, "fn uno()"));
        let numeros: Vec<_> = trozos[0].lineas.iter().map(|linea| (linea.antes, linea.ahora)).collect();
        assert_eq!(numeros, [
            (Some(3), Some(3)), (Some(4), None), (None, Some(4)), (None, Some(5)), (Some(5), Some(6)),
        ]);
        assert_eq!(trozos[0].cuenta(), (2, 1));
        // Sin líneas ahora, el número es el de la de delante.
        assert_eq!((trozos[1].antes.clone(), trozos[1].ahora.clone()), (19..20, 21..21));
        assert_eq!(trozos[1].lineas[0].numero(), 20);
    }

    #[test]
    fn una_linea_que_parece_una_cabecera_es_una_linea() {
        let trozos = lee(b"@@ -1,2 +1,2 @@\n--- borra todo\n-@@ -1 +1 @@\n+++ suma\n+\\ barra\n");
        assert_eq!(trozos.len(), 1);
        let dichas: Vec<String> = trozos[0].lineas.iter().map(|linea| linea.se_lee()).collect();
        assert_eq!(dichas, ["-- borra todo", "@@ -1 +1 @@", "++ suma", "\\ barra"]);
        assert!(trozos[0].lineas.iter().all(|linea| linea.con_final));
    }

    /// Quitando cada trozo por su cuenta, en cualquier orden, se llega siempre a lo de antes, letra por letra.
    #[test]
    fn quitar_un_trozo_deja_esas_lineas_como_estaban_y_las_demas_sin_tocar() {
        let base = repo_de_usar_y_tirar("trozos");
        let largo = |cambia: &dyn Fn(usize) -> String| (1..=40).map(cambia).collect::<String>();
        let antes = largo(&|n| format!("línea {n}\n"));
        let ahora = largo(&|n| match n {
            1 => String::new(),
            15 => "quince\nquince y medio\n".into(),
            30 => "treinta\n".into(),
            40 => "cuarenta, y sin acabar".into(),
            n => format!("línea {n}\n"),
        });
        let de_windows = |texto: &str| texto.replace('\n', "\r\n");
        let casos = [
            (antes.clone(), ahora.clone()),
            (de_windows(&antes), de_windows(&ahora)),
            // Con los dos finales revueltos, cada línea se queda con el suyo.
            (antes.replace("7\n", "7\r\n"), ahora.replace("7\n", "7\r\n")),
        ];
        for (antes, ahora) in casos {
            let trozos = lee(&parche_de(&base, antes.as_bytes(), ahora.as_bytes(), 3));
            assert_eq!(trozos.len(), 4);
            let todos: Vec<_> = trozos.iter().collect();
            assert_eq!(sin(ahora.as_bytes(), &todos).unwrap(), antes.as_bytes());
            assert_eq!(con(antes.as_bytes(), &todos).unwrap(), ahora.as_bytes());
            // Uno a uno: lo que queda es poner los otros tres en lo de antes.
            for cual in 0..trozos.len() {
                let otros: Vec<_> = trozos.iter().enumerate().filter(|(ix, _)| *ix != cual).map(|(_, otro)| otro).collect();
                let queda = sin(ahora.as_bytes(), &[&trozos[cual]]).unwrap();
                assert_eq!(queda, con(antes.as_bytes(), &otros).unwrap(), "el {cual}");
                assert_ne!(queda, ahora.as_bytes());
            }
        }
    }

    /// Con «autocrlf», que en Windows viene puesto, git enseña el archivo sin los retornos que tiene en el disco.
    #[test]
    fn los_finales_de_windows_se_respetan_aunque_git_no_los_ensene() {
        let trozos = lee(b"@@ -1,3 +1,3 @@\n uno\n-dos\n+DOS\n tres\n");
        assert_eq!(sin(b"uno\r\nDOS\r\ntres\r\n", &[&trozos[0]]).unwrap(), b"uno\r\ndos\r\ntres\r\n");
        assert_eq!(sin(b"uno\nDOS\ntres\n", &[&trozos[0]]).unwrap(), b"uno\ndos\ntres\n");
        // Sin nada alrededor de donde copiarlos, los del resto del archivo.
        let borrado = lee(b"@@ -2 +1,0 @@\n-dos\n");
        assert_eq!(sin(b"uno\r\ntres\r\n", &[&borrado[0]]).unwrap(), b"uno\r\ndos\r\ntres\r\n");
    }

    #[test]
    fn el_final_que_falta_en_la_ultima_linea_no_se_inventa_ni_se_pierde() {
        let base = repo_de_usar_y_tirar("sin-final");
        for (antes, ahora) in [("a\nb", "a\nb\n"), ("a\nb\n", "a\nb"), ("a\nb", "a\nb\nc"), ("a", "z"), ("a\r\nb", "a\r\nc")] {
            let trozos = lee(&parche_de(&base, antes.as_bytes(), ahora.as_bytes(), 3));
            let todos: Vec<_> = trozos.iter().collect();
            assert_eq!(sin(ahora.as_bytes(), &todos).unwrap(), antes.as_bytes(), "{antes:?} {ahora:?}");
            assert_eq!(con(antes.as_bytes(), &todos).unwrap(), ahora.as_bytes(), "{antes:?} {ahora:?}");
        }
    }

    #[test]
    fn lo_que_no_es_texto_del_todo_tampoco_se_estropea() {
        let base = repo_de_usar_y_tirar("latin");
        let (antes, ahora) = (b"a\xF1o\nni\xF1o\nfin\n", b"a\xF1o\nni\xF1a\nfin\n");
        let trozos = lee(&parche_de(&base, antes, ahora, 3));
        assert_eq!(sin(ahora, &[&trozos[0]]).unwrap(), antes);
    }

    #[test]
    fn si_el_archivo_ya_no_es_el_que_se_miraba_no_sale_nada() {
        let trozos = lee(b"@@ -1,3 +1,3 @@\n uno\n-dos\n+DOS\n tres\n");
        for otro in ["uno\nDOS\n", "UNO\nDOS\ntres\n", "cero\nuno\nDOS\ntres\n", "uno\nDOS\ntres", ""] {
            assert_eq!(sin(otro.as_bytes(), &[&trozos[0]]), None, "{otro:?}");
        }
        assert_ne!(huella(b"uno"), huella(b"uno\n"));
        assert_eq!(huella(b"uno"), huella(b"uno"));
    }
}
