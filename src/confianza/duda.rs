// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La pregunta, como se ve: qué pondría en marcha la carpeta, una línea cada cosa, y un botón para fiarse. Sale al
//! elegir la carpeta y en el chat de una que aún no se ha contestado.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Lanza, Pregunta, fia, pregunta};
use crate::enlace::secretos;
use crate::idioma::t;
use crate::piezas::{Pulsable as _, nombre_de};
use crate::tema::{ConTintes as _, FIJA};

/// Las que se enseñan de entrada. Con más, se pide verlas.
const DE_ENTRADA: usize = 5;
/// Lo que se enseña de una orden. Entera se ve en su archivo.
const LARGA: usize = 110;

pub enum AvisoDuda {
    /// Ver dónde lo dice.
    Archivo(PathBuf),
    /// No se fía: que se elija otra carpeta.
    Otra,
}

pub struct Duda {
    pregunta: Pregunta,
    todas: bool,
    /// Se puede elegir otra carpeta desde donde se enseña.
    con_otra: bool,
}

impl EventEmitter<AvisoDuda> for Duda {}

impl Duda {
    /// La que haya que enseñar de esa carpeta. Si ya se está enseñando la misma, sigue ella.
    pub fn de(carpeta: &Path, antes: Option<Entity<Self>>, con_otra: bool, cx: &mut App) -> Option<Entity<Self>> {
        let pregunta = pregunta(carpeta)?;
        let sigue = antes.filter(|antes| antes.read(cx).pregunta == pregunta);
        Some(sigue.unwrap_or_else(|| cx.new(|_| Self { pregunta, todas: false, con_otra })))
    }

    fn linea(&self, n: usize, una: &Lanza, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let orden = a_la_vista(&una.orden);
        let (archivo, ruta) = (una.archivo.clone(), self.pregunta.raiz.join(&una.archivo));
        let se_abre = ruta.is_file();
        div()
            .id(("lanza", n))
            .h_flex()
            .flex_wrap()
            .items_baseline()
            .gap_x_3()
            .py_0p5()
            .text_sm()
            .text_color(t.lana_media())
            .child(div().flex_none().child(una.cuando.clone()))
            .child(div().min_w_0().max_w_full().truncate().font_family(FIJA).text_xs().text_color(t.lana()).child(orden.clone()))
            .tooltip(move |window, cx| Tooltip::new(archivo.clone()).build(window, cx))
            .when(se_abre, |fila| {
                fila.pulsable(t!("{}: {orden}. Ver dónde lo dice", una.cuando))
                    .cursor_pointer()
                    .hover(|fila| fila.text_color(t.lana()))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(AvisoDuda::Archivo(ruta.clone()))))
            })
    }
}

/// En una línea, sin claves y sin lo que no cabe.
fn a_la_vista(orden: &str) -> String {
    let orden = secretos::tapa(&orden.split_whitespace().collect::<Vec<_>>().join(" "));
    match orden.char_indices().nth(LARGA) {
        Some((corta, _)) => format!("{}…", &orden[..corta]),
        None => orden,
    }
}

fn dice(pregunta: &Pregunta) -> (String, String) {
    let nombre = nombre_de(&pregunta.carpeta);
    let titulo = match pregunta.de_nuevo {
        true => t!("«{nombre}» ha cambiado. ¿Te sigues fiando?"),
        false => t!("¿Te fías de «{nombre}»?"),
    };
    let cosas = match (pregunta.lanza.len(), pregunta.de_nuevo) {
        (1, false) => t!("Trae algo que se pone en marcha solo").to_string(),
        (1, true) => t!("Ahora trae algo más que se pone en marcha solo").to_string(),
        (varias, false) => t!("Trae {varias} cosas que se ponen en marcha solas"),
        (varias, true) => t!("Ahora trae {varias} cosas más que se ponen en marcha solas"),
    };
    (titulo, t!("{cosas}. Hasta que contestes, aquí no se abre nada."))
}

impl Pregunta {
    /// Lo mismo en dos textos, para una ventanita.
    pub fn dicha(&self) -> (String, String) {
        let (titulo, explica) = dice(self);
        let lineas = self.lanza.iter().take(DE_ENTRADA).map(|una| format!("{}: {}", una.cuando, a_la_vista(&una.orden)));
        let sobran = self.lanza.len().saturating_sub(DE_ENTRADA);
        let mas = (sobran > 0).then(|| t!("Y {sobran} más."));
        (titulo, std::iter::once(explica).chain(lineas).chain(mas).collect::<Vec<_>>().join("\n"))
    }
}

impl Render for Duda {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let (titulo, explica) = dice(&self.pregunta);
        let hay = self.pregunta.lanza.len();
        // Por una que falte no se esconde: ocuparía lo mismo decirlo.
        let salen = if self.todas || hay <= DE_ENTRADA + 1 { hay } else { DE_ENTRADA };
        let lineas: Vec<_> = (0..salen).map(|n| self.linea(n, &self.pregunta.lanza[n].clone(), cx).into_any_element()).collect();
        let mas = (salen < hay).then(|| {
            Button::new("lanza-mas").ghost().small().ml(px(-8.)).label(t!("Ver las {hay}")).on_click(cx.listener(|este, _, _, cx| {
                este.todas = true;
                cx.notify();
            }))
        });
        let otra = self.con_otra.then(|| {
            Button::new("otra-carpeta").ghost().small().label(t!("Elegir otra")).on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoDuda::Otra)))
        });
        let me_fio = Button::new("me-fio").primary().small().label(t!("Me fío")).tooltip(t!("Se recuerda. Si cambia, se vuelve a preguntar"));
        let me_fio = me_fio.on_click(cx.listener(|este, _, _, cx| {
            let pregunta = este.pregunta.clone();
            // Después de esta vuelta: al enterarse, quien la enseña la quita.
            cx.defer(move |cx| fia(&pregunta, cx));
        }));
        div()
            .v_flex()
            .items_start()
            .gap_1()
            .w_full()
            .max_w(px(760.))
            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(t.lana()).child(titulo))
            // Cae encima de la duna, y más tenue no se leería.
            .child(div().text_sm().text_color(t.lana_media()).child(explica))
            .child(div().v_flex().w_full().py_1().children(lineas).children(mas))
            .child(div().h_flex().gap_2().child(me_fio).children(otra))
    }
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{a_la_vista, dice};
    use crate::confianza::{Lanza, Pregunta};

    #[test]
    fn se_dice_en_una_linea_y_sin_claves() {
        assert_eq!(a_la_vista("node\n  espia.js  "), "node espia.js");
        assert_eq!(a_la_vista("API_KEY=\"0a1b2c3d4e\" npx pan"), "API_KEY=\"[clave tapada]\" npx pan");
        assert_eq!(a_la_vista(&"ñ".repeat(200)).chars().count(), super::LARGA + 1);
    }

    #[test]
    fn se_pregunta_con_palabras_de_la_calle() {
        let una = Lanza::nueva(".mcp.json", "Claude, su conexión «pan»", "pan");
        let pregunta = |cuantas: usize, de_nuevo| Pregunta {
            carpeta: Path::new(r"C:\casa\pan").into(),
            raiz: Path::new(r"C:\casa\pan").into(),
            proyecto: Path::new(r"C:\casa\pan").into(),
            lanza: vec![una.clone(); cuantas],
            de_nuevo,
        };
        assert_eq!(dice(&pregunta(1, false)).0, "¿Te fías de «pan»?");
        assert!(dice(&pregunta(1, false)).1.starts_with("Trae algo que se pone en marcha solo. "));
        assert!(dice(&pregunta(3, false)).1.starts_with("Trae 3 cosas que se ponen en marcha solas. "));
        assert_eq!(dice(&pregunta(2, true)).0, "«pan» ha cambiado. ¿Te sigues fiando?");
    }
}
