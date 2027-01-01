// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que ha cambiado desde lo último guardado en git, en el margen: una raya azul en lo nuevo, una de puntos en lo
//! cambiado y un pico donde falta algo.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::time::Duration;

use gpui_kit::component::input::{EditorState, GutterDecoration, GutterDecorationCollection, RopeExt as _};
use gpui_kit::*;

use super::{Archivo, Dentro, entiende};
use crate::piezas::nombre_de;
use crate::repo;
use crate::tema::ConTintes as _;

/// Lo que se espera desde la última letra. Comparar se hace aparte, así que al escribir no se nota.
const EN_CALMA: Duration = Duration::from_millis(120);
/// Con más diferencias que estas no merece la pena seguir buscando qué ha quedado igual en medio.
const TOPE: usize = 1_000;
/// El ancho de la tira, el mismo que usa la librería.
const ANCHO: Pixels = px(3.);

#[derive(Default)]
pub(super) struct Margen {
    /// Lo último guardado en git. `None`: no está en git, y no se marca nada.
    base: Option<String>,
    puestas: Option<Puestas>,
    lee: Option<Task<()>>,
    compara: Option<Task<()>>,
}

/// Las marcas puestas. Las lleva el editor, que les deja sitio y las mueve con el texto mientras se vuelve a comparar.
/// La librería solo sabe pintarlas de una forma, así que ahí van sin color y se pintan aparte.
struct Puestas {
    nuevas: GutterDecorationCollection,
    /// Lo cambiado y, sin nada dentro, donde falta algo.
    otras: GutterDecorationCollection,
}

#[derive(Debug, Clone, PartialEq)]
struct Marcas {
    nuevas: Vec<Range<usize>>,
    otras: Vec<Range<usize>>,
}

impl Archivo {
    /// Vuelve a leer lo guardado en git: puede que alguien haya guardado, o que se haya cambiado de rama.
    pub(super) fn mira_git(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.dentro, Dentro::Texto { .. }) {
            return;
        }
        let ruta = self.ruta.clone();
        let lee = cx.background_spawn(async move { lo_guardado(&ruta) });
        self.margen.lee = Some(cx.spawn(async move |este, cx| {
            let base = lee.await;
            este.update(cx, |este, cx| {
                este.margen.base = base;
                este.compara(Duration::ZERO, cx);
            })
            .ok();
        }));
    }

    /// Vuelve a comparar en cuanto se deje de escribir.
    pub(super) fn marca_lo_cambiado(&mut self, cx: &mut Context<Self>) {
        self.compara(EN_CALMA, cx);
    }

    fn compara(&mut self, espera: Duration, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        let Some(base) = self.margen.base.clone() else {
            if let Some(puestas) = self.margen.puestas.take() {
                puestas.nuevas.dispose(cx);
                puestas.otras.dispose(cx);
            }
            return;
        };
        let editor = editor.downgrade();
        // Al volver a escribir, esta se deja y empieza otra: nunca se pone una marca de un texto que ya no es.
        self.margen.compara = Some(cx.spawn(async move |este, cx| {
            cx.background_executor().timer(espera).await;
            let Ok(texto) = editor.read_with(cx, |editor, _| editor.text().clone()) else { return };
            let marcas = cx.background_spawn(async move { marcas(&base, &texto.to_string()) }).await;
            este.update(cx, |este, cx| este.pon_las_marcas(marcas, cx)).ok();
        }));
    }

    fn pon_las_marcas(&mut self, marcas: Marcas, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        let sin_color = |rangos: Vec<Range<usize>>| -> Vec<GutterDecoration> {
            rangos.into_iter().map(|rango| GutterDecoration::new(rango).with_color(transparent_black())).collect()
        };
        let (nuevas, otras) = (sin_color(marcas.nuevas), sin_color(marcas.otras));
        match &self.margen.puestas {
            Some(puestas) => {
                puestas.nuevas.set(nuevas, cx);
                puestas.otras.set(otras, cx);
            }
            None => {
                self.margen.puestas = Some(editor.clone().update(cx, |editor, cx| Puestas {
                    nuevas: editor.create_gutter_decorations_collection(nuevas, cx),
                    otras: editor.create_gutter_decorations_collection(otras, cx),
                }));
            }
        }
        cx.notify();
    }

    /// Las marcas, para poner encima del editor.
    pub(super) fn las_marcas(&self, editor: &Entity<EditorState>, cx: &App) -> Option<impl IntoElement + use<>> {
        let puestas = self.margen.puestas.as_ref()?;
        let (nuevas, otras, editor) = (puestas.nuevas.clone(), puestas.otras.clone(), editor.clone());
        let (azul, tenue) = (cx.t().azul(), cx.t().lana_media());
        let pinta = move |_: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
            let (nuevas, otras) = (nuevas.get_ranges(cx), otras.get_ranges(cx));
            let editor = editor.read(cx);
            window.with_content_mask(Some(ContentMask { bounds: editor.input_bounds() }), |window| {
                for rango in nuevas.iter().filter(|rango| !rango.is_empty()) {
                    for fila in filas_de(editor, rango) {
                        window.paint_quad(fill(Bounds::new(fila.origin, size(ANCHO, fila.size.height)), azul));
                    }
                }
                for rango in &otras {
                    if rango.is_empty() {
                        pico(editor, rango.start, tenue, window);
                    }
                    for fila in filas_de(editor, rango) {
                        puntos(fila, tenue, window);
                    }
                }
            });
        };
        Some(canvas(|_, _, _| {}, pinta).absolute().inset_0())
    }
}

/// Las que se ven de las que ocupa ese trozo.
fn filas_de(editor: &EditorState, rango: &Range<usize>) -> impl Iterator<Item = Bounds<Pixels>> {
    let fila = |byte| editor.text().offset_to_point(byte).row;
    let filas = if rango.is_empty() { 0..0 } else { fila(rango.start)..fila(rango.end - 1) + 1 };
    filas.filter_map(|fila| editor.row_bounds(fila))
}

fn puntos(fila: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let (paso, alto) = (px(4.), px(2.));
    let cuantos = (fila.size.height / paso).floor().max(1.);
    // Repartidos en la línea, para que de una a la siguiente no haya salto.
    let paso = fila.size.height / cuantos;
    for ix in 0..cuantos as usize {
        let donde = point(fila.left(), fila.top() + paso * ix as f32 + (paso - alto) / 2.);
        window.paint_quad(fill(Bounds::new(donde, size(ANCHO, alto)), color));
    }
}

fn pico(editor: &EditorState, byte: usize, color: Hsla, window: &mut Window) {
    let fila = editor.text().offset_to_point(byte).row;
    // Lo que faltaba al final cuelga de la última línea.
    let debajo = || Some(editor.row_bounds(fila.checked_sub(1)?)?.bottom_left());
    let Some(donde) = editor.row_bounds(fila).map(|fila| fila.origin).or_else(debajo) else { return };
    let mut trazo = PathBuilder::fill();
    trazo.move_to(donde - point(px(0.), px(4.)));
    trazo.line_to(donde + point(px(6.), px(0.)));
    trazo.line_to(donde + point(px(0.), px(4.)));
    trazo.close();
    if let Ok(trazo) = trazo.build() {
        window.paint_path(trazo, color);
    }
}

/// El archivo como está en lo último guardado, si está.
fn lo_guardado(ruta: &Path) -> Option<String> {
    let (carpeta, nombre) = (ruta.parent()?, nombre_de(ruta));
    let git = |argumentos: &[&str]| repo::bien(repo::lanza(&mut repo::orden(carpeta, argumentos), &[]).ok()?).ok();
    // Sin las rayas, si no está y lleva corchetes, git lo toma por otra cosa y dice que sí, sin nada dentro.
    let suyo = |nombre: &str| git(&["show", &format!("HEAD:./{nombre}"), "--"]);
    let bruto = suyo(&nombre).or_else(|| {
        // Si solo le han cambiado las mayúsculas, git lo sigue llamando como antes.
        let como_antes = git(&["ls-files", "-z", "--", &format!(":(icase,literal){nombre}")])?;
        suyo(String::from_utf8(como_antes).ok()?.split('\0').next().filter(|nombre| !nombre.is_empty())?)
    })?;
    Some(entiende(bruto, None).ok()?.texto)
}

fn marcas(antes: &str, ahora: &str) -> Marcas {
    let (viejas, nuevas): (Vec<&str>, Vec<&str>) = (antes.split('\n').collect(), ahora.split('\n').collect());
    let mut empieza = vec![0];
    empieza.extend(ahora.match_indices('\n').map(|(ix, _)| ix + 1));
    let byte = |fila: usize| empieza.get(fila).copied().unwrap_or(ahora.len());
    let mut marcas = Marcas { nuevas: vec![], otras: vec![] };
    for (quita, pone) in tramos(&viejas, &nuevas) {
        let rango = byte(pone.start)..byte(pone.end);
        if quita.is_empty() {
            // La línea vacía de detrás del último salto no se marca: no hay nada que ver en ella.
            marcas.nuevas.extend((!rango.is_empty()).then_some(rango));
        } else {
            marcas.otras.push(rango);
        }
    }
    marcas
}

/// Las líneas que no son las mismas: cuáles de las de antes se quitan y cuáles de las de ahora van en su lugar.
pub fn tramos(antes: &[&str], ahora: &[&str]) -> Vec<(Range<usize>, Range<usize>)> {
    let cabeza = antes.iter().zip(ahora).take_while(|(una, otra)| una == otra).count();
    let (a, b) = (&antes[cabeza..], &ahora[cabeza..]);
    let cola = a.iter().rev().zip(b.iter().rev()).take_while(|(una, otra)| una == otra).count();
    let (a, b) = (&a[..a.len() - cola], &b[..b.len() - cola]);

    let mut tramos = vec![];
    let mut van = (0, 0);
    // Al final se cierra con una pareja de mentira, para no olvidar lo último.
    for (x, y) in iguales(a, b).into_iter().chain([(a.len(), b.len())]) {
        if (x, y) != van {
            tramos.push((cabeza + van.0..cabeza + x, cabeza + van.1..cabeza + y));
        }
        van = (x + 1, y + 1);
    }
    tramos
}

/// Las parejas de líneas que siguen igual, con el menor número de cambios (Myers, 1986). Si hay demasiados, ninguna.
fn iguales<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<(usize, usize)> {
    // Comparar números sale mucho más barato que comparar líneas.
    let mut numeros: HashMap<&'a str, usize> = HashMap::new();
    let mut numera = |lineas: &[&'a str]| -> Vec<usize> {
        let numera = |linea: &&'a str| {
            let siguiente = numeros.len();
            *numeros.entry(*linea).or_insert(siguiente)
        };
        lineas.iter().map(numera).collect()
    };
    let (a, b) = (numera(a), numera(b));
    let (n, m) = (a.len() as isize, b.len() as isize);
    let tope = (a.len() + b.len()).min(TOPE) as isize;
    let en = |k: isize| (k + tope + 1) as usize;
    // Hasta dónde se llega en cada diagonal, y cómo estaba antes de cada paso para poder volver.
    let mut lejos = vec![0isize; 2 * tope as usize + 3];
    let mut huellas: Vec<Vec<isize>> = vec![];
    let viene_de = |lejos: &dyn Fn(isize) -> isize, k: isize, d: isize| {
        if k == -d || (k != d && lejos(k - 1) < lejos(k + 1)) { k + 1 } else { k - 1 }
    };
    for d in 0..=tope {
        huellas.push(lejos[en(-d - 1)..=en(d + 1)].to_vec());
        for k in (-d..=d).step_by(2) {
            let antes = viene_de(&|k| lejos[en(k)], k, d);
            let mut x = lejos[en(antes)] + isize::from(antes < k);
            while x < n && x - k < m && a[x as usize] == b[(x - k) as usize] {
                x += 1;
            }
            lejos[en(k)] = x;
            if k == n - m && x >= n {
                return vuelve(&huellas, n, m, viene_de);
            }
        }
    }
    vec![]
}

fn vuelve(
    huellas: &[Vec<isize>],
    mut x: isize,
    mut y: isize,
    viene_de: impl Fn(&dyn Fn(isize) -> isize, isize, isize) -> isize,
) -> Vec<(usize, usize)> {
    let mut parejas = vec![];
    for (d, huella) in huellas.iter().enumerate().rev() {
        let d = d as isize;
        let lejos = |k: isize| huella[(k + d + 1) as usize];
        let k = x - y;
        let antes = viene_de(&lejos, k, d);
        let (de_x, de_y) = if d == 0 { (0, 0) } else { (lejos(antes), lejos(antes) - antes) };
        while x > de_x && y > de_y {
            (x, y) = (x - 1, y - 1);
            parejas.push((x as usize, y as usize));
        }
        (x, y) = (de_x, de_y);
    }
    parejas.reverse();
    parejas
}

#[cfg(test)]
mod pruebas {
    use std::time::Instant;

    use super::{lo_guardado, marcas, tramos};
    use crate::repo::pruebas::{Carpeta, guarda_todo, pon, repo_de_usar_y_tirar};

    /// Las líneas de ahora con su marca delante: «+» nueva, «~» cambiada y «^» encima de donde falta algo.
    fn pinta(antes: &str, ahora: &str) -> String {
        let marcas = marcas(antes, ahora);
        let mut desde = 0;
        let mut dibujo = String::new();
        for linea in ahora.split_inclusive('\n') {
            let aqui = |rangos: &[std::ops::Range<usize>]| rangos.iter().any(|rango| rango.contains(&desde));
            if marcas.otras.iter().any(|rango| rango.is_empty() && rango.start == desde) {
                dibujo.push('^');
            }
            dibujo.push(if aqui(&marcas.nuevas) { '+' } else if aqui(&marcas.otras) { '~' } else { ' ' });
            dibujo += linea;
            desde += linea.len();
        }
        if marcas.otras.iter().any(|rango| rango.is_empty() && rango.start == ahora.len()) {
            dibujo.push('^');
        }
        dibujo
    }

    #[test]
    fn lo_nuevo_lo_cambiado_y_lo_que_falta() {
        let antes = "uno\ndos\ntres\ncuatro\ncinco\n";
        assert_eq!(pinta(antes, antes), " uno\n dos\n tres\n cuatro\n cinco\n");
        let ahora = "uno\ndós 🥖\ntres\ncuatro\ncinco\nseis\n";
        assert_eq!(pinta(antes, ahora), " uno\n~dós 🥖\n tres\n cuatro\n cinco\n+seis\n");
        assert_eq!(pinta(antes, "uno\ntres\ncuatro\ncinco\n"), " uno\n^ tres\n cuatro\n cinco\n");
        assert_eq!(pinta(antes, "cero\nuno\ndos\ntres\n"), "+cero\n uno\n dos\n tres\n^");
        assert_eq!(pinta("", "uno\n"), "+uno\n");
        // Que se quite el salto del final no marca una línea que no está.
        assert!(marcas("a", "a\n").nuevas.is_empty());
    }

    #[test]
    fn un_cambio_arriba_y_otro_abajo_no_marcan_lo_de_en_medio() {
        let lineas = |cabeza: &str, cola: &str| {
            let medio: String = (0..8_000).map(|ix| format!("línea {ix}\n")).collect();
            format!("{cabeza}\n{medio}{cola}\n")
        };
        let (antes, ahora) = (lineas("a", "b"), lineas("A", "B"));
        let empieza = Instant::now();
        let puestas = marcas(&antes, &ahora);
        assert_eq!((puestas.nuevas.len(), puestas.otras.len()), (0, 2));
        assert!(empieza.elapsed().as_millis() < 500, "{:?}", empieza.elapsed());
    }

    #[test]
    fn si_no_se_parece_en_nada_se_da_todo_por_cambiado() {
        let antes: Vec<String> = (0..3_000).map(|ix| format!("a{ix}")).collect();
        let ahora: Vec<String> = (0..2_000).map(|ix| format!("b{ix}")).collect();
        let (antes, ahora): (Vec<&str>, Vec<&str>) =
            (antes.iter().map(String::as_str).collect(), ahora.iter().map(String::as_str).collect());
        assert_eq!(tramos(&antes, &ahora), [(0..3_000, 0..2_000)]);
    }

    /// Lo que sale tiene que bastar para rehacer el texto nuevo a partir del viejo, sea cual sea.
    #[test]
    fn con_los_tramos_se_rehace_el_texto() {
        let mut azar = 7u32;
        let mut tira = |cuantas: u32| {
            azar = azar.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (azar >> 16) % cuantas
        };
        for _ in 0..400 {
            let letras = ["a", "b", "c", "}"];
            let mut texto = || -> Vec<&str> { (0..tira(12)).map(|_| letras[tira(4) as usize]).collect() };
            let (antes, ahora) = (texto(), texto());
            let (mut rehecho, mut va) = (vec![], 0);
            for (quita, pone) in tramos(&antes, &ahora) {
                rehecho.extend_from_slice(&antes[va..quita.start]);
                rehecho.extend_from_slice(&ahora[pone]);
                va = quita.end;
            }
            rehecho.extend_from_slice(&antes[va..]);
            assert_eq!(rehecho, ahora, "{antes:?}");
        }
    }

    #[test]
    fn se_compara_con_lo_ultimo_guardado_en_git() {
        let carpeta = repo_de_usar_y_tirar("margen");
        let suelto = carpeta.join("mi código").join("ñu [1].rs");
        pon(&carpeta, "mi código/ñu [1].rs", "uno\r\ndos\r\n");
        assert_eq!(lo_guardado(&suelto), None);
        guarda_todo(&carpeta, "uno");
        std::fs::write(&suelto, "otra cosa").unwrap();
        assert_eq!(lo_guardado(&suelto).as_deref(), Some("uno\ndos\n"));

        // Cambiado de nombre solo en las mayúsculas sigue siendo el mismo; con otro nombre, para git es nuevo.
        let otro = suelto.with_file_name("Ñu [1].RS");
        std::fs::rename(&suelto, &otro).unwrap();
        assert_eq!(lo_guardado(&otro), None, "«ñ» y «Ñ» no son la misma para git");
        let casi = suelto.with_file_name("ñu [1].RS");
        std::fs::rename(&otro, &casi).unwrap();
        assert_eq!(lo_guardado(&casi).as_deref(), Some("uno\ndos\n"));
        let nuevo = suelto.with_file_name("nuevo.rs");
        std::fs::rename(&casi, &nuevo).unwrap();
        assert_eq!(lo_guardado(&nuevo), None);

        let sin_git = Carpeta::nueva("margen-sin-git");
        pon(&sin_git, "a.rs", "a");
        assert_eq!(lo_guardado(&sin_git.join("a.rs")), None);
    }
}
