// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El código que lee o escribe una IA: su archivo, sus colores, el número de cada línea y un trozo a la vista.

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::colores::{Lengua, Tono};
use super::imagen::{DeDonde, es_dibujo};
use super::leido::numeradas;
use super::{Conversacion, TOPE_LINEAS, ha_fallado, ruta_de};
use crate::charla::Paso;
use crate::conversacion::piezas::fijo;
use crate::marcar::Marcado;
use crate::motor::herramienta::{Cambio, Como, Signo, cambios, describe, resume};
use crate::motor::texto;
use crate::piezas::{cuantas, cuenta, ruta_corta};
use crate::tema::{ConTintes as _, FIJA, Tintes};

/// Lo que asoma sin abrir. De lo que cambia se enseña más que de lo que solo mira.
const DE_LO_LEIDO: usize = 5;
const DE_LO_CAMBIADO: usize = 9;

/// Una línea de código, con lo que se sepa de ella.
pub(super) struct Renglon<'a> {
    numero: Option<usize>,
    signo: Signo,
    texto: &'a str,
}

impl<'a> Renglon<'a> {
    pub fn llano(texto: &'a str) -> Self {
        Self { numero: None, signo: Signo::Igual, texto }
    }
}

fn color(tono: Tono, t: &Tintes) -> HighlightStyle {
    let (color, peso, inclinada) = match tono {
        Tono::Palabra | Tono::Numero => (t.azul_letra(), None, None),
        Tono::Texto => (t.lana_media(), None, None),
        Tono::Comentario => (t.lana_tenue(), None, Some(FontStyle::Italic)),
        Tono::Titulo => (t.lana(), Some(FontWeight::SEMIBOLD), None),
    };
    HighlightStyle { color: Some(color), font_weight: peso, font_style: inclinada, ..HighlightStyle::default() }
}

/// Unas líneas seguidas. Se marcan y se copian sin su número ni su signo, para poder pegarlas como código.
pub(super) fn renglones(lineas: &[Renglon], lengua: Option<&Lengua>, marcado: &Marcado, cx: &App) -> Div {
    let t = cx.t();
    let trozo = marcado.trozo(lineas.iter().map(|linea| linea.texto).collect::<Vec<_>>().join("\n"));
    let cifras = lineas.iter().filter_map(|linea| linea.numero).max().map(|ultimo| ultimo.to_string().len().max(2));
    let con_signos = lineas.iter().any(|linea| linea.signo != Signo::Igual);
    let vistas: Vec<String> = lineas.iter().map(|linea| crate::marcar::a_la_vista(linea.texto)).collect();
    let mut colores = lengua.map(|lengua| lengua.colorea(vistas.iter().map(String::as_str))).unwrap_or_default().into_iter();
    let mut sigue = 0;
    div()
        .flex()
        .flex_col()
        .min_w_full()
        .py_1()
        .font_family(FIJA)
        .text_size(rems(0.8))
        .line_height(rems(1.25))
        .children(lineas.iter().map(|linea| {
            let desde = sigue;
            sigue += linea.texto.len() + 1;
            let suyos = colores.next().unwrap_or_default();
            // Lo que se quita ya no manda: todo del mismo gris.
            let suyos = if linea.signo == Signo::Quita { vec![] } else { suyos };
            let suyos = suyos.into_iter().map(|(donde, tono)| (donde, color(tono, &t))).collect();
            let (marca, de_la_marca, letra) = match linea.signo {
                Signo::Pone => ("+", t.azul_letra(), t.lana()),
                Signo::Quita => ("−", t.lana_tenue(), t.lana_tenue()),
                Signo::Salto => ("⋯", t.lana_tenue(), t.lana_tenue()),
                Signo::Igual if con_signos => (" ", t.lana_tenue(), t.lana_tenue()),
                Signo::Igual => (" ", t.lana_tenue(), t.lana()),
            };
            div()
                .flex()
                .min_w_full()
                .h(rems(1.25))
                .px_3()
                .children(cifras.map(|cifras| {
                    let numero = linea.numero.map(|numero| numero.to_string()).unwrap_or_default();
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .w(rems(0.5 * cifras as f32))
                        .mr(rems(0.9))
                        .text_right()
                        .text_color(t.lana_tenue().opacity(0.7))
                        .child(numero)
                }))
                .when(con_signos, |fila| fila.child(div().w(px(16.)).flex_none().text_color(de_la_marca).child(marca)))
                .when(linea.signo == Signo::Pone, |fila| fila.bg(t.azul().opacity(if t.oscuro { 0.26 } else { 0.11 })))
                .when(linea.signo == Signo::Quita, |fila| fila.bg(t.realce()))
                .when(cifras.is_some() || con_signos || lengua.is_some(), |fila| fila.text_color(letra))
                .child(div().whitespace_nowrap().child(trozo.pinta_con(desde, linea.texto.to_string(), suyos, cx)))
        }))
}

fn cuantas_lineas(cuantas: usize) -> String {
    if cuantas == 1 { "una línea".into() } else { format!("{cuantas} líneas") }
}

impl Conversacion {
    pub(super) fn leido(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let ruta = ruta_de(paso).to_string();
        let que = describe(&paso.nombre, &paso.entrada);
        let mal = paso.resultado.as_ref().is_some_and(|fin| fin.error);
        let dicho = paso.resultado.as_ref().map_or("", |fin| fin.texto.as_str());
        let (primera, lineas) = match numeradas(dicho) {
            Some((primera, lineas)) => (Some(primera), lineas),
            None => (None, dicho.trim().lines().collect()),
        };
        let falta = lineas.len() > DE_LO_LEIDO;
        let abierta = falta && self.las_abiertas().contains(&ix);
        // De un archivo leído a trozos hace falta saber cuál.
        let detras = match (self.carpeta_de(&ruta), primera.filter(|primera| *primera > 1)) {
            (carpeta, Some(primera)) => {
                let trozo = format!("de la línea {primera} a la {}", primera + lineas.len().saturating_sub(1));
                Some(carpeta.map_or(trozo.clone(), |carpeta| format!("{carpeta}, {trozo}")))
            }
            (carpeta, None) => carpeta,
        };
        let abre = self.abre_el_archivo(ix, &ruta, cx);
        let cabeza = self.cabeza(ix, paso, IconName::FileText, falta, (&que.verbo, que.objeto, detras), cx).children(abre);
        let caja = self.ventanita(cx).child(cabeza);
        if mal || lineas.is_empty() {
            let porque = (mal && !dicho.trim().is_empty() && !paso.resultado.as_ref().is_some_and(|fin| fin.es_un_no()))
                .then(|| fijo(self.marcado.llano(dicho.trim().to_string(), cx), t.lana_media()));
            return caja.children(porque).into_any_element();
        }
        let a_la_vista = if abierta { TOPE_LINEAS } else { DE_LO_LEIDO };
        let suyas: Vec<Renglon> = lineas
            .iter()
            .take(a_la_vista)
            .enumerate()
            .map(|(n, linea)| Renglon { numero: primera.map(|primera| primera + n), signo: Signo::Igual, texto: linea })
            .collect();
        let codigo = renglones(&suyas, Lengua::de(&ruta), &self.marcado, cx);
        self.con_su_codigo(caja, ix, codigo, lineas.len(), falta, abierta, cx)
    }

    /// El código debajo de su línea, y lo que falta a un toque.
    #[allow(clippy::too_many_arguments)]
    fn con_su_codigo(
        &self,
        caja: Div,
        ix: usize,
        codigo: Div,
        todas: usize,
        falta: bool,
        abierta: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.t();
        let sobran = todas.saturating_sub(TOPE_LINEAS);
        let ver = if abierta { "Plegar".into() } else { format!("Ver las {}", cuantas_lineas(todas)) };
        caja.child(if abierta {
            self.todo("codigo", ix).child(codigo).into_any_element()
        } else {
            codigo.overflow_hidden().into_any_element()
        })
        .when(abierta && sobran > 0, |caja| {
            let dicho = format!("Faltan {}. Ábrelo para verlo entero.", cuantas_lineas(sobran));
            caja.child(div().px_3().py_1().text_xs().text_color(t.lana_tenue()).child(dicho))
        })
        .when(falta, |caja| caja.child(self.ver_mas(ix, ver, cx)))
        .into_any_element()
    }

    pub(super) fn cambiado(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let que = describe(&paso.nombre, &paso.entrada);
        let cambios = cambios(&paso.nombre, &paso.entrada);
        let ruta = cambios.first().map_or(ruta_de(paso), |cambio| cambio.ruta.as_str()).to_string();
        let negado = paso.resultado.as_ref().is_some_and(|fin| fin.es_un_no());
        let porque = paso.resultado.as_ref().filter(|_| ha_fallado(paso)).map(|fin| fin.texto.trim().to_string());
        let suma = cambios.iter().map(Cambio::cuenta).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let varios = cambios.len() > 1;
        // Un dibujo se ve mejor que su código.
        let dibuja = es_dibujo(&ruta) && porque.is_none() && !negado && paso.resultado.is_some();
        let mini = match cambios.first() {
            Some(Cambio { como: Como::Reescribe, .. }) if dibuja => {
                self.miniatura(&paso.id, |_| DeDonde::Escrito(texto(&paso.entrada, "content").into()), cx)
            }
            _ => None,
        };
        // Sin abrir, solo lo que cambia con lo justo alrededor.
        let asoman = match cambios.first() {
            Some(cambio) if mini.is_none() && !negado => resume(cambio.lineas.clone(), 1),
            _ => vec![],
        };
        let falta = varios || asoman.len() > DE_LO_CAMBIADO || cambios.first().is_some_and(|cambio| cambio.lineas.len() > asoman.len());
        let abierta = falta && self.las_abiertas().contains(&ix);
        let abre = self.abre_el_archivo(ix, &ruta, cx);
        let cabeza = self
            .cabeza(ix, paso, IconName::PencilLine, falta, (&que.verbo, que.objeto, self.carpeta_de(&ruta)), cx)
            .children(abre)
            .child(cuantas(suma, cx));
        let caja = self
            .ventanita(cx)
            .child(cabeza)
            .children(porque.map(|porque| fijo(self.marcado.llano(porque, cx), t.grana())))
            .children(mini.map(|mini| self.marco_de(&mini, cx)));
        let todas = cambios.iter().map(|cambio| cambio.lineas.len()).sum();
        if abierta {
            let trozos: Vec<Div> = cambios
                .iter()
                .map(|cambio| {
                    let como = cambio.como.dicho().map(|dicho| div().text_color(t.lana_tenue()).child(dicho));
                    let titulo = varios.then(|| {
                        div()
                            .h_flex()
                            .gap_2()
                            .px_3()
                            .py_1()
                            .text_sm()
                            .bg(t.realce())
                            .child(self.marcado.llano(ruta_corta(&cambio.ruta, &self.hilo.proyecto), cx))
                            .children(como)
                            .child(cuenta(cambio, cx))
                    });
                    div().min_w_full().children(titulo).child(self.lineas_del_cambio(cambio, &cambio.lineas, TOPE_LINEAS, cx))
                })
                .collect();
            return self.con_su_codigo(caja, ix, div().v_flex().min_w_full().children(trozos), todas, true, true, cx);
        }
        let Some(cambio) = cambios.first().filter(|_| !asoman.is_empty()) else {
            return caja.when(falta, |caja| caja.child(self.ver_mas(ix, format!("Ver las {}", cuantas_lineas(todas)), cx))).into_any_element();
        };
        let codigo = self.lineas_del_cambio(cambio, &asoman, DE_LO_CAMBIADO, cx);
        self.con_su_codigo(caja, ix, codigo, todas, falta, false, cx)
    }

    /// Un archivo que se escribe entero es código con sus números; un cambio, lo que quita y lo que pone.
    fn lineas_del_cambio(&self, cambio: &Cambio, lineas: &[(Signo, String)], tope: usize, cx: &App) -> Div {
        let entero = matches!(cambio.como, Como::Reescribe | Como::Nuevo);
        let suyas: Vec<Renglon> = lineas
            .iter()
            .take(tope)
            .enumerate()
            .map(|(n, (signo, texto))| Renglon {
                numero: entero.then_some(n + 1),
                signo: if entero { Signo::Igual } else { *signo },
                texto,
            })
            .collect();
        renglones(&suyas, Lengua::de(&cambio.ruta), &self.marcado, cx)
    }
}
