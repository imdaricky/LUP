// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un archivo nombrado con «@», dentro del cuadro, es una sola pieza: su dibujo y su nombre. Debajo sigue estando lo
//! escrito tal cual, que es lo que se copia y lo que se manda.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InlineToken, InlineTokenContext, InputContent, TextareaState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::pluma::Pluma;
use crate::archivo::{Punto, separa_punto};
use crate::red;
use crate::sugerencias::icono;
use crate::tema::ConTintes as _;

/// Lo que va pegado detrás de un nombre sin ser suyo.
const PEGADO: &[char] = &['.', ',', ';', ':', '!', '?', ')', '»', '"', '\''];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Que {
    Archivo,
    Carpeta,
    /// No está: se queda como texto.
    Nada,
}

#[derive(Debug, PartialEq)]
struct Mencion {
    /// Con su «@» y, si las lleva, sus comillas.
    rango: Range<usize>,
    dicha: String,
}

fn menciones(texto: &str) -> Vec<Mencion> {
    let mut todas = vec![];
    let mut hasta = 0;
    for (arroba, _) in texto.match_indices('@') {
        let pegada = texto[..arroba].chars().next_back().is_some_and(|letra| !letra.is_whitespace() && letra != '(');
        if pegada || arroba < hasta {
            continue;
        }
        let resto = &texto[arroba + 1..];
        let (dicha, largo) = match resto.strip_prefix('"') {
            Some(entre) => match entre.find(['"', '\n']).filter(|fin| entre[*fin..].starts_with('"')) {
                Some(fin) => (&entre[..fin], fin + 3),
                None => continue,
            },
            None => {
                let palabra = resto.split(char::is_whitespace).next().unwrap_or_default().trim_end_matches(PEGADO);
                (palabra, palabra.len() + 1)
            }
        };
        if !dicha.trim().is_empty() {
            hasta = arroba + largo;
            todas.push(Mencion { rango: arroba..hasta, dicha: dicha.to_string() });
        }
    }
    todas
}

/// «horno.rs», «horno.rs 26-29» o, si es una carpeta, «src/».
fn nombre(dicha: &str, que: Que) -> String {
    let (ruta, punto) = separa_punto(dicha);
    let corto = ruta.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(ruta);
    match (que, punto) {
        (Que::Carpeta, _) => format!("{corto}/"),
        (_, None) => corto.into(),
        (_, Some(punto)) if punto.hasta > punto.linea => format!("{corto} {}-{}", punto.linea, punto.hasta),
        (_, Some(punto)) => format!("{corto} {}", punto.linea),
    }
}

/// Las que se ven ya como una pieza. La que se está escribiendo no, hasta que se sigue detrás: cambiaría a cada letra.
fn piezas(
    texto: &str,
    cursor: usize,
    ya: &[Range<usize>],
    es: impl Fn(&str) -> Option<Que>,
) -> Vec<(Range<usize>, InlineToken)> {
    let suyas = menciones(texto).into_iter().filter_map(|una| {
        let a_medias = una.rango.start < cursor && cursor <= una.rango.end && !ya.contains(&una.rango);
        let que = es(&una.dicha).filter(|que| *que != Que::Nada && !a_medias)?;
        let pieza = InlineToken::new(una.dicha.clone(), texto[una.rango.clone()].to_string());
        Some((una.rango, pieza.with_label(nombre(&una.dicha, que))))
    });
    suyas.collect()
}

fn que_es(carpeta: &Path, dicha: &str) -> Que {
    let esta = |ruta: &str| red::desde(carpeta, ruta).and_then(|ruta| std::fs::metadata(ruta).ok());
    match esta(separa_punto(dicha).0) {
        Some(datos) if datos.is_file() => Que::Archivo,
        Some(datos) if datos.is_dir() => Que::Carpeta,
        _ => Que::Nada,
    }
}

/// El archivo de una pieza, y en qué línea, para abrirlo.
pub fn el_suyo(carpeta: &Path, pieza: &InlineToken) -> Option<(PathBuf, Option<Punto>)> {
    let (ruta, punto) = separa_punto(pieza.id());
    Some((red::desde(carpeta, ruta).filter(|ruta| ruta.is_file())?, punto))
}

/// Lo que ya se ha mirado en el disco.
#[derive(Default)]
pub(super) struct Etiquetas {
    carpeta: Option<PathBuf>,
    son: HashMap<String, Que>,
    mira: Option<Task<()>>,
}

impl Etiquetas {
    pub(super) fn carpeta(&self) -> Option<&Path> {
        self.carpeta.as_deref()
    }

    /// Lo que no estaba puede estar ya: con otro mensaje se vuelve a mirar.
    pub(super) fn olvida(&mut self) {
        self.son.clear();
    }

    /// Pone las piezas de lo que hay escrito, y va a mirar al disco lo que aún no se sepa.
    pub(super) fn pon(
        &mut self,
        entrada: &Entity<TextareaState>,
        carpeta: Option<PathBuf>,
        cx: &mut Context<Pluma>,
    ) {
        if self.carpeta != carpeta {
            *self = Self { carpeta, ..Self::default() };
        }
        let Some(carpeta) = self.carpeta.clone() else { return };
        entrada.update(cx, |entrada, cx| {
            let texto = entrada.value();
            if entrada.is_composing() || (entrada.tokens().is_empty() && !texto.contains('@')) {
                return;
            }
            let ya: Vec<Range<usize>> = entrada.tokens().iter().map(|una| una.range()).collect();
            let suyas = piezas(&texto, entrada.cursor(), &ya, |dicha| self.son.get(dicha).copied());
            let contenido = suyas.into_iter().try_fold(InputContent::new(texto), |todo, (rango, una)| todo.with_token(rango, una));
            // Con algo marcado por la mitad de una no se puede, y se queda como estaba.
            if let Ok(contenido) = contenido {
                entrada.set_tokens(contenido, cx).ok();
            }
        });
        let texto = entrada.read(cx).value();
        let faltan: Vec<String> =
            menciones(&texto).into_iter().map(|una| una.dicha).filter(|dicha| !self.son.contains_key(dicha)).collect();
        if faltan.is_empty() {
            return;
        }
        let mira = cx.background_spawn(async move {
            faltan.into_iter().map(|dicha| (dicha.clone(), que_es(&carpeta, &dicha))).collect::<Vec<_>>()
        });
        self.mira = Some(cx.spawn(async move |este, cx| {
            let son = mira.await;
            este.update(cx, |este, cx| este.sabe_que_son(|etiquetas| etiquetas.son.extend(son), cx)).ok();
        }));
    }
}

/// Cómo se ve cada una: sin caja, como lo demás que se puede pulsar.
pub fn pinta(una: &InlineTokenContext, _: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.t();
    let (nombre, dicha) = (una.token().label().clone(), una.token().id().clone());
    let dibujo = if nombre.ends_with('/') { IconName::Folder } else { icono(separa_punto(&dicha).0) };
    div()
        .id("nombrado")
        .h_flex()
        .gap(rems(0.3))
        .h(una.line_height())
        .max_w(una.available_width())
        .text_color(t.azul_letra())
        .when(una.is_selected(), |pieza| pieza.bg(t.pulsado()))
        .child(Icon::new(dibujo).size(rems(1.)).flex_none())
        .child(div().min_w_0().truncate().child(nombre))
        .tooltip(move |window, cx| Tooltip::new(dicha.clone()).build(window, cx))
        .into_any_element()
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{Que, el_suyo, menciones, nombre, piezas, que_es};
    use gpui_kit::component::input::InlineToken;

    fn las_de(texto: &str) -> Vec<(String, String)> {
        menciones(texto).into_iter().map(|una| (texto[una.rango].to_string(), una.dicha)).collect()
    }

    fn una(entera: &str, dicha: &str) -> (String, String) {
        (entera.into(), dicha.into())
    }

    #[test]
    fn se_sabe_donde_empieza_y_donde_acaba_cada_nombre() {
        assert_eq!(las_de("mira @src/tema.rs, y (@a.md). Ya"), [una("@src/tema.rs", "src/tema.rs"), una("@a.md", "a.md")]);
        assert_eq!(las_de("@\"mi carpeta/ñu.md#L1-2\" y"), [una("@\"mi carpeta/ñu.md#L1-2\"", "mi carpeta/ñu.md#L1-2")]);
        assert_eq!(las_de("ana@ejemplo.es, @ y @\"sin cerrar\n\""), []);
        assert_eq!(las_de("@\"uno@dos.md\""), [una("@\"uno@dos.md\"", "uno@dos.md")]);
    }

    #[test]
    fn la_que_se_esta_escribiendo_espera() {
        let texto = "mira @a.md y @b.md";
        let es = |dicha: &str| Some(if dicha == "b.md" { Que::Nada } else { Que::Archivo });
        let salen = |cursor, ya: &[std::ops::Range<usize>]| piezas(texto, cursor, ya, es).len();
        assert_eq!(salen(texto.len(), &[]), 1, "la que no está se queda como texto");
        assert_eq!((salen(10, &[]), salen(7, &[]), salen(5, &[])), (0, 0, 1));
        // Si ya lo era, se queda aunque el cursor le toque detrás.
        assert_eq!(salen(10, &[5..10]), 1);
        assert_eq!(piezas(texto, 0, &[], |_| None).len(), 0, "aún no se ha mirado");
    }

    #[test]
    fn se_ve_el_nombre_y_no_la_ruta() {
        assert_eq!(nombre("src/taller/mod.rs", Que::Archivo), "mod.rs");
        assert_eq!(nombre("mis datos/ñu.md#L26-29", Que::Archivo), "ñu.md 26-29");
        assert_eq!(nombre("src/horno.rs#L7", Que::Archivo), "horno.rs 7");
        assert_eq!(nombre("src/taller/", Que::Carpeta), "taller/");
    }

    #[test]
    fn se_mira_en_la_carpeta_y_nunca_en_otro_ordenador() {
        let carpeta = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(que_es(carpeta, "src/lib.rs#L3-4"), Que::Archivo);
        assert_eq!((que_es(carpeta, "src/"), que_es(carpeta, "src/no-esta.rs")), (Que::Carpeta, Que::Nada));
        assert_eq!(que_es(carpeta, r"\\malo\pan\carta.md"), Que::Nada);
        let abre = |dicha: &str| el_suyo(carpeta, &InlineToken::new(dicha.to_string(), "x"));
        let (ruta, punto) = abre("src/lib.rs#L3-4").unwrap();
        assert!(ruta.ends_with("src/lib.rs") && punto.is_some_and(|punto| (punto.linea, punto.hasta) == (3, 4)));
        assert!(abre("src/").is_none() && abre(r"\\malo\pan\carta.md").is_none());
    }
}
