// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Mirar los archivos del proyecto en busca de algo, aparte y por tandas.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io::Read as _;
use std::path::Path;

use smol::channel::Sender;

use super::patron::{Patron, Sitio};
use crate::archivo::{DEMASIADO, entiende};
use crate::otro_lado::enlace_de_paso;

/// Los sitios que se enseñan como mucho. Con más no hay quien lea la lista, y se comería la memoria.
pub const TOPE: usize = 5_000;
/// Los archivos que se miran antes de contar lo que va saliendo.
const TANDA: usize = 192;
/// No todos los que tenga el ordenador: hay más cosas en marcha, y con 12 o con 24 no acaba antes (medido con archivos
/// que Windows aún no había leído, que es cuando tarda).
const A_LA_VEZ: usize = 4;
/// Lo que se guarda de una línea para enseñarla. En algunas cabe un programa entero.
const CABE: usize = 400;
/// Lo que se enseña de ella antes de lo encontrado.
pub const ANTES: usize = 14;
/// Un cero en los primeros bytes: no es texto. Es lo que mira git.
const OLFATEA: usize = 8_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Hallado {
    /// Desde la carpeta del proyecto, con la barra de siempre.
    pub ruta: String,
    /// De lo que ponía entero, para saber después si sigue igual.
    pub huella: u64,
    pub lineas: Vec<Linea>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Linea {
    /// Contando desde uno.
    pub numero: usize,
    /// En qué letra está lo primero que se encuentra, contando desde uno.
    pub letra: usize,
    /// El trozo que se enseña, y en qué byte de la línea empieza.
    pub visto: String,
    pub corte: usize,
    pub sitios: Vec<Sitio>,
}

/// Lo que ha salido de unos cuantos archivos.
#[derive(Debug, Default)]
pub struct Tanda {
    pub hallados: Vec<Hallado>,
    /// Son texto, pero no se han podido mirar: muy grandes, o escritos con letras de otra época.
    pub sin_mirar: usize,
    /// Había más, y se ha dejado de buscar.
    pub hay_mas: bool,
}

/// Va mandando lo que encuentra, en el orden de la lista. Se deja en cuanto nadie lo espera. `a_medias`: lo que pone en
/// los que están abiertos y sin guardar, que es lo que se ve. Cada uno por su ruta en minúsculas, que git puede llamarlo
/// todavía como antes de cambiarle el nombre.
pub fn busca(
    raiz: &Path,
    archivos: &[String],
    a_medias: &HashMap<String, String>,
    patron: &Patron,
    salida: &Sender<Tanda>,
) {
    let mut quedan = TOPE;
    // Los que acaban en barra son carpetas con su propio git.
    let archivos: Vec<&String> = archivos.iter().filter(|archivo| !archivo.ends_with('/')).collect();
    for tanda in archivos.chunks(TANDA) {
        let mira = |trozo: &[&String]| {
            let mut suya = Tanda::default();
            for ruta in trozo {
                if salida.is_closed() {
                    break;
                }
                let texto = match a_medias.get(&ruta.to_lowercase()) {
                    Some(texto) => Leido::Texto(texto.clone()),
                    // Lo de detrás de un enlace es de otra carpeta: saldría y luego no se dejaría cambiar.
                    None if enlace_de_paso(raiz, ruta).is_some() => Leido::NoEsta,
                    None => lee(&raiz.join(ruta), patron),
                };
                match texto {
                    Leido::Texto(texto) => suya.hallados.extend(en_el_texto(ruta, &texto, patron)),
                    Leido::NoSePuede => suya.sin_mirar += 1,
                    Leido::NoEsta => {}
                }
            }
            suya
        };
        let mut junta = Tanda::default();
        std::thread::scope(|hilos| {
            let trozos = tanda.chunks(tanda.len().div_ceil(A_LA_VEZ));
            let andando: Vec<_> = trozos.map(|trozo| hilos.spawn(move || mira(trozo))).collect();
            for hecho in andando.into_iter().filter_map(|hilo| hilo.join().ok()) {
                junta.hallados.extend(hecho.hallados);
                junta.sin_mirar += hecho.sin_mirar;
            }
        });
        junta.hay_mas = recorta(&mut junta.hallados, &mut quedan);
        let acaba = junta.hay_mas;
        if salida.send_blocking(junta).is_err() || acaba {
            return;
        }
    }
}

/// Deja los que caben. Devuelve si sobraba alguno.
fn recorta(hallados: &mut Vec<Hallado>, quedan: &mut usize) -> bool {
    let mut sobra = false;
    for linea in hallados.iter_mut().flat_map(|hallado| &mut hallado.lineas) {
        sobra |= linea.sitios.len() > *quedan;
        linea.sitios.truncate(*quedan);
        *quedan -= linea.sitios.len();
    }
    for hallado in hallados.iter_mut() {
        hallado.lineas.retain(|linea| !linea.sitios.is_empty());
    }
    hallados.retain(|hallado| !hallado.lineas.is_empty());
    sobra
}

enum Leido {
    Texto(String),
    NoSePuede,
    /// No es texto, no está, o no sale nada de lo que se busca.
    NoEsta,
}

fn lee(ruta: &Path, patron: &Patron) -> Leido {
    let Ok(mut archivo) = std::fs::File::open(ruta) else { return Leido::NoEsta };
    let mut bruto = Vec::new();
    if archivo.by_ref().take(OLFATEA as u64).read_to_end(&mut bruto).is_err() || bruto.contains(&0) {
        return Leido::NoEsta;
    }
    if archivo.metadata().is_ok_and(|datos| datos.len() > DEMASIADO) {
        return Leido::NoSePuede;
    }
    if archivo.read_to_end(&mut bruto).is_err() {
        return Leido::NoSePuede;
    }
    // Casi todos se quedan aquí, y así no se prepara el texto para nada.
    if std::str::from_utf8(&bruto).is_ok_and(|texto| patron.primero(texto, 0).is_none()) {
        return Leido::NoEsta;
    }
    entiende(bruto, None).map_or(Leido::NoSePuede, |leido| Leido::Texto(leido.texto))
}

pub fn huella(texto: &str) -> u64 {
    let mut suma = DefaultHasher::new();
    texto.hash(&mut suma);
    suma.finish()
}

fn en_el_texto(ruta: &str, texto: &str, patron: &Patron) -> Option<Hallado> {
    let mut lineas = vec![];
    let (mut desde, mut numero, mut contado) = (0, 1, 0);
    // Uno de más: así se sabe que sobran.
    let mut caben = TOPE + 1;
    while let Some(sitio) = patron.primero(texto, desde) {
        let empieza = texto[..sitio].rfind('\n').map_or(0, |ix| ix + 1);
        let acaba = texto[empieza..].find('\n').map_or(texto.len(), |ix| empieza + ix);
        numero += texto[contado..empieza].matches('\n').count();
        contado = empieza;
        let sitios = patron.en_la_linea(&texto[empieza..acaba]);
        if !sitios.is_empty() {
            caben = caben.saturating_sub(sitios.len());
            lineas.push(linea(numero, &texto[empieza..acaba], sitios));
        }
        desde = acaba + 1;
        if desde > texto.len() || caben == 0 {
            break;
        }
    }
    (!lineas.is_empty()).then(|| Hallado { ruta: ruta.to_string(), huella: huella(texto), lineas })
}

/// Se guarda desde un poco antes de lo primero que se encuentra: así se ve aunque la línea sea larguísima.
fn linea(numero: usize, entera: &str, sitios: Vec<Sitio>) -> Linea {
    let sangria = entera.len() - entera.trim_start().len();
    let primero = sitios[0].rango.start;
    let antes = entera[..primero].char_indices().rev().nth(ANTES - 1).map_or(0, |(ix, _)| ix);
    let corte = if primero < sangria { 0 } else { antes.max(sangria) };
    let hasta = entera.floor_char_boundary(corte + CABE);
    let letra = entera[..primero].chars().count() + 1;
    Linea { numero, letra, visto: entera[corte..hasta].to_string(), corte, sitios }
}

#[cfg(test)]
pub mod pruebas {
    use std::collections::HashMap;
    use std::path::Path;

    use super::{Hallado, TANDA, TOPE, Tanda, busca};
    use crate::rastreo::patron::{Patron, Pide};
    use crate::repo::pruebas::{Carpeta, pon, repo_de_usar_y_tirar};
    use crate::repo;

    pub fn todo(raiz: &Path, pide: &Pide, a_medias: &[(&str, &str)]) -> Tanda {
        let (salida, entrada) = smol::channel::unbounded();
        let a_medias: HashMap<String, String> =
            a_medias.iter().map(|(ruta, texto)| (ruta.to_string(), texto.to_string())).collect();
        busca(raiz, &repo::archivos(raiz), &a_medias, &Patron::de(pide).unwrap(), &salida);
        drop(salida);
        let mut junta = Tanda::default();
        while let Ok(tanda) = entrada.recv_blocking() {
            junta.hallados.extend(tanda.hallados);
            junta.sin_mirar += tanda.sin_mirar;
            junta.hay_mas |= tanda.hay_mas;
        }
        junta
    }

    pub fn a_secas(texto: &str) -> Pide {
        Pide { texto: texto.into(), ..Pide::default() }
    }

    fn pinta(hallados: &[Hallado]) -> Vec<String> {
        let linea = |hallado: &Hallado| -> Vec<String> {
            let una = |linea: &super::Linea| format!("{}:{} {}", hallado.ruta, linea.numero, linea.visto);
            hallado.lineas.iter().map(una).collect()
        };
        hallados.iter().flat_map(linea).collect()
    }

    #[test]
    fn sale_por_archivos_con_su_linea() {
        let carpeta = repo_de_usar_y_tirar("rastreo");
        pon(&carpeta, "b.txt", "nada\r\n   un pan y otro PAN\r\n\r\npan");
        pon(&carpeta, "a/ñu.rs", "pan\n");
        pon(&carpeta, ".gitignore", "fuera/\n");
        pon(&carpeta, "fuera/no.txt", "pan");
        pon(&carpeta, "foto.png", "\0pan");
        std::fs::write(carpeta.join("de-otra-epoca.txt"), b"pan espa\xf1ol").unwrap();
        pon(&carpeta, "otro/.git/HEAD", "ref: refs/heads/main");
        let visto = todo(&carpeta, &a_secas("pan"), &[]);
        assert_eq!(pinta(&visto.hallados), ["a/ñu.rs:1 pan", "b.txt:2 un pan y otro PAN", "b.txt:4 pan"]);
        assert_eq!(visto.hallados[1].lineas[0].sitios.len(), 2);

        assert_eq!((visto.sin_mirar, visto.hay_mas), (1, false));
    }

    #[test]
    fn sin_git_tambien_se_busca() {
        let carpeta = Carpeta::nueva("rastreo-sin-git");
        pon(&carpeta, "src/a.rs", "pan");
        pon(&carpeta, "node_modules/x.js", "pan");
        assert_eq!(pinta(&todo(&carpeta, &a_secas("pan"), &[]).hallados), ["src/a.rs:1 pan"]);
    }

    #[test]
    fn de_uno_sin_guardar_se_mira_lo_que_se_ve() {
        let carpeta = Carpeta::nueva("rastreo-a-medias");
        pon(&carpeta, "A.rs", "pan");
        pon(&carpeta, "b.rs", "pan");
        let visto = todo(&carpeta, &a_secas("bollo"), &[("a.rs", "un bollo")]);
        assert_eq!(pinta(&visto.hallados), ["A.rs:1 un bollo"]);
    }

    #[test]
    fn el_principio_y_el_final_son_los_de_cada_linea() {
        let carpeta = Carpeta::nueva("rastreo-lineas");
        pon(&carpeta, "a.rs", "pan\r\nmi pan\r\npan rico\r\n");
        let con = |texto: &str| pinta(&todo(&carpeta, &Pide { expresion: true, ..a_secas(texto) }, &[]).hallados);
        assert_eq!(con("^pan"), ["a.rs:1 pan", "a.rs:3 pan rico"]);
        assert_eq!(con("pan$"), ["a.rs:1 pan", "a.rs:2 mi pan"]);
        // Un espacio no se come el salto de línea.
        assert_eq!(con(r"n\s+m"), [""; 0]);
        assert_eq!(con(r"pan\s*"), ["a.rs:1 pan", "a.rs:2 mi pan", "a.rs:3 pan rico"]);
    }

    #[test]
    fn de_una_linea_larguisima_se_guarda_un_trozo_con_lo_encontrado() {
        let carpeta = Carpeta::nueva("rastreo-larga");
        pon(&carpeta, "a.js", &format!("{}pan{}", "ñ".repeat(9_000), "é".repeat(9_000)));
        let visto = todo(&carpeta, &a_secas("pan"), &[]);
        let linea = &visto.hallados[0].lineas[0];
        assert!(linea.visto.starts_with(&format!("{}pan", "ñ".repeat(14))), "{}", linea.visto);
        assert!(linea.visto.len() <= 400);
        assert_eq!((linea.sitios[0].rango.start - linea.corte, linea.letra), (28, 9_001));
    }

    #[test]
    fn hay_un_tope_y_se_dice() {
        let carpeta = Carpeta::nueva("rastreo-tope");
        let mira = |a: String, b: &str| {
            pon(&carpeta, "a.txt", &a);
            pon(&carpeta, "b.txt", b);
            let visto = todo(&carpeta, &a_secas("pan"), &[]);
            let lineas = visto.hallados.iter().flat_map(|hallado| &hallado.lineas);
            (lineas.map(|linea| linea.sitios.len()).sum::<usize>(), visto.hay_mas)
        };
        assert_eq!(mira("pan pan\n".repeat(TOPE), ""), (TOPE, true));
        assert_eq!(mira("pan ".repeat(TOPE * 2), ""), (TOPE, true));
        assert_eq!(mira("pan pan\n".repeat(TOPE / 2), "pan"), (TOPE, true));
        // Justos, no sobra ninguno.
        assert_eq!(mira("pan pan\n".repeat(TOPE / 2), ""), (TOPE, false));
    }

    #[test]
    fn se_deja_cuando_nadie_lo_espera() {
        let carpeta = Carpeta::nueva("rastreo-se-deja");
        let archivos: Vec<String> = (0..TANDA * 3).map(|ix| format!("{ix}.txt")).collect();
        archivos.iter().for_each(|archivo| pon(&carpeta, archivo, "pan"));
        let (salida, entrada) = smol::channel::bounded(1);
        let patron = Patron::de(&a_secas("pan")).unwrap();
        std::thread::scope(|hilos| {
            let buscando = hilos.spawn(|| busca(&carpeta, &archivos, &HashMap::new(), &patron, &salida));
            assert_eq!(entrada.recv_blocking().unwrap().hallados.len(), TANDA);
            drop(entrada);
            buscando.join().unwrap();
        });
    }
}
