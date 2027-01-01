// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se ve: los cuadros, los tres interruptores, lo encontrado por archivos y lo que se ha cambiado.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, Input, MoveDown, MoveUp};
use gpui_kit::component::{Disableable as _, Icon, Selectable as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::busca::{Hallado, Linea};
use super::cambia::Motivo;
use super::patron::{Pide, Plantilla};
use super::{AvisoRastreo, Fila, Rastreo, Resultado, carpeta_de};
use crate::idioma::t;
use crate::piezas::{Pulsable as _, boton, con_puntos, nombre_de, nota};
use crate::tema::{ConTintes as _, FIJA};

/// Los que no se han podido tocar que se dicen por su nombre.
const SE_NOMBRAN: usize = 4;

pub(super) fn veces_y_archivos(veces: usize, archivos: usize) -> String {
    let (veces, archivos) = (con_puntos(veces as u64), con_puntos(archivos as u64));
    t!("{veces} en {archivos} {}", if archivos == "1" { t!("archivo") } else { t!("archivos") })
}

impl Motivo {
    fn dicho(&self, al_volver: bool) -> String {
        match self {
            Self::SinGuardar => t!("está abierto y sin guardar").into(),
            Self::YaNoEsIgual if al_volver => t!("ha cambiado después").into(),
            Self::YaNoEsIgual => t!("ha cambiado desde que se buscó").into(),
            Self::PorUnEnlace(carpeta) => t!("está en otro sitio, al que lleva «{carpeta}»"),
            // «Lo está usando otro programa.»
            Self::NoSeDeja(porque) => porque.trim_end_matches('.').to_lowercase(),
        }
    }
}

impl Linea {
    /// Lo primero que se encuentra en ella, o lo que quepa.
    pub(super) fn lo_primero(&self) -> &str {
        &self.visto[self.en_lo_visto(self.sitios[0].rango.clone())]
    }

    fn en_lo_visto(&self, rango: std::ops::Range<usize>) -> std::ops::Range<usize> {
        let aqui = |byte: usize| self.visto.floor_char_boundary(byte.saturating_sub(self.corte));
        aqui(rango.start)..aqui(rango.end)
    }

    /// Lo que se enseña, con lo encontrado resaltado y, si se va a cambiar, lo nuevo detrás de lo que se quita.
    fn dibuja(&self, por: Option<&Plantilla>, cx: &App) -> StyledText {
        let t = cx.t();
        let azul = HighlightStyle {
            color: Some(t.azul_letra()),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..HighlightStyle::default()
        };
        let quitado = HighlightStyle {
            color: Some(t.lana_tenue()),
            strikethrough: Some(StrikethroughStyle { thickness: px(1.), ..StrikethroughStyle::default() }),
            ..HighlightStyle::default()
        };
        let mut texto = String::from(if self.corte > 0 && self.letra > super::busca::ANTES { "…" } else { "" });
        let mut resaltes = vec![];
        let mut va = 0;
        for sitio in &self.sitios {
            let aqui = self.en_lo_visto(sitio.rango.clone());
            if aqui.is_empty() {
                break;
            }
            texto += &self.visto[va..aqui.start];
            let desde = texto.len();
            texto += &self.visto[aqui.clone()];
            resaltes.push((desde..texto.len(), if por.is_some() { quitado } else { azul }));
            if let Some(por) = por {
                let desde = texto.len();
                texto += &por.para(sitio, |rango| &self.visto[self.en_lo_visto(rango)]);
                resaltes.push((desde..texto.len(), azul));
            }
            va = aqui.end;
        }
        texto += &self.visto[va..];
        // Cada uno en un byte, como lo que se quita: así los resaltes siguen en su sitio.
        let texto = texto.replace(['\t', '\n'], " ");
        resaltes.retain(|(rango, _)| !rango.is_empty());
        StyledText::new(texto).with_highlights(resaltes)
    }
}

impl Rastreo {
    fn interruptores(&self, cx: &mut Context<Self>) -> Div {
        let uno = |id: &'static str, icono, nombre: &'static str, puesto: bool, cambia: fn(&mut Pide)| {
            boton(id, icono, nombre).xsmall().selected(puesto).on_click(cx.listener(move |este, _, window, cx| {
                cambia(&mut este.pide);
                este.busca(std::time::Duration::ZERO, cx);
                este.cuadro.update(cx, |cuadro, cx| cuadro.focus(window, cx));
            }))
        };
        let pide = &self.pide;
        div()
            .h_flex()
            .gap_0p5()
            .child(uno("mayusculas", IconName::CaseSensitive, t!("Distinguir mayúsculas"), pide.mayusculas, |pide| {
                pide.mayusculas = !pide.mayusculas;
            }))
            .child(uno("palabra", IconName::WholeWord, t!("Solo palabras enteras"), pide.palabra, |pide| {
                pide.palabra = !pide.palabra;
            }))
            .child(uno("expresion", IconName::Regex, t!("Es una expresión regular"), pide.expresion, |pide| {
                pide.expresion = !pide.expresion;
            }))
    }

    fn arriba(&self, cx: &mut Context<Self>) -> Div {
        let (veces, archivos) = (self.cuantos(), self.hallados.len());
        let cuenta = if self.mal_escrita {
            t!("La expresión regular está mal escrita").to_string()
        } else if self.pide.texto.is_empty() {
            String::new()
        } else if archivos > 0 && self.con_cambio {
            // Cuántos son ya lo dice el botón.
            t!("Quita de la lista lo que no quieras").to_string()
        } else if archivos > 0 {
            veces_y_archivos(veces, archivos)
        } else if self.buscando {
            t!("Buscando").to_string()
        } else {
            t!("No sale en ningún archivo").to_string()
        };
        let cambiar = boton("con-cambio", IconName::Replace, t!("Cambiar lo encontrado"))
            .xsmall()
            .selected(self.con_cambio)
            .on_click(cx.listener(|este, _, window, cx| {
                este.con_cambio = !este.con_cambio;
                let foco = if este.con_cambio { &este.por } else { &este.cuadro };
                foco.update(cx, |cuadro, cx| cuadro.focus(window, cx));
                cx.notify();
            }));
        div()
            .v_flex()
            .flex_none()
            .gap(px(6.))
            .px_3()
            .pb_2()
            .child(Input::new(&self.cuadro).small().pr_1().suffix(self.interruptores(cx)))
            .when(self.con_cambio, |caja| caja.child(Input::new(&self.por).small()))
            .when(self.con_cambio && archivos > 0, |caja| {
                let letrero = t!("Cambiar {}", veces_y_archivos(veces, archivos));
                caja.child(
                    Button::new("cambia-todo")
                        .primary()
                        .small()
                        .w_full()
                        .label(letrero)
                        .disabled(self.buscando || self.escribiendo)
                        .on_click(cx.listener(|este, _, _, cx| este.cambia_todo(cx))),
                )
            })
            .child(
                div()
                    .h_flex()
                    .min_h(px(22.))
                    .pl_1()
                    .child(nota(cuenta, cx).flex_1().min_w_0())
                    .child(cambiar),
            )
            .children(self.hay_mas.then(|| {
                let dicho = if self.con_cambio {
                    t!("Hay más de los que caben en la lista. Solo se cambian estos: después, vuelve a buscar.")
                } else {
                    t!("Hay más de los que caben en la lista. Escribe algo más para dar con él.")
                };
                nota(dicho, cx).pl_1()
            }))
            .children((self.sin_mirar > 0).then(|| {
                let dicho = match self.sin_mirar {
                    1 => t!("Hay 1 archivo que no se ha podido mirar: es muy grande o no está en UTF-8.").to_string(),
                    varios => t!("Hay {varios} archivos sin mirar: son muy grandes o no están en UTF-8."),
                };
                nota(dicho, cx).pl_1()
            }))
    }

    /// Lo que se ha cambiado y lo que no, con el botón para volver atrás.
    fn lo_hecho(&self, resultado: &Resultado, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let nombrados = resultado.sin_tocar.iter().take(SE_NOMBRAN).map(|(ruta, motivo)| {
            nota(t!("{} no se ha tocado: {}.", nombre_de(ruta.as_ref()), motivo.dicho(resultado.al_volver)), cx)
        });
        let demas = resultado.sin_tocar.len().saturating_sub(SE_NOMBRAN);
        let cierra = boton("vale", IconName::X, t!("Quitar este aviso")).xsmall().on_click(cx.listener(|este, _, _, cx| {
            este.resultado = None;
            cx.notify();
        }));
        let deshace = Button::new("deshace")
            .small()
            .label(t!("Deshacer"))
            .disabled(self.escribiendo)
            .on_click(cx.listener(|este, _, _, cx| este.deshace(cx)));
        div()
            .v_flex()
            .flex_none()
            .gap_1()
            .px_4()
            .py_2()
            .mb_1()
            .bg(t.realce())
            .border_t_1()
            .border_b_1()
            .border_color(t.hebra())
            .child(
                div().h_flex().text_sm().child(div().flex_1().min_w_0().child(resultado.dicho.clone())).child(cierra),
            )
            .children(nombrados)
            .children((demas > 0).then(|| nota(t!("Y {demas} más."), cx)))
            .children((!resultado.hechos.is_empty()).then(|| div().h_flex().pt_1().child(deshace)))
    }

    fn renglon(&self, ix: usize, por: Option<&Plantilla>, cx: &mut Context<Self>) -> Option<AnyElement> {
        Some(match self.filas.get(ix)? {
            Fila::Archivo(cual) => self.renglon_de_archivo(ix, self.hallados.get(*cual)?, cx),
            Fila::Linea(cual, linea) => {
                self.renglon_de_linea(ix, self.hallados.get(*cual)?.lineas.get(*linea)?, por, cx)
            }
        })
    }

    fn quitar(&self, ix: usize, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let quita = cx.listener(move |este, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            este.quita(ix, cx);
        });
        self.con_cambio.then(|| {
            div()
                .invisible()
                .group_hover("hallado", |hueco| hueco.visible())
                .child(boton(("quita", ix), IconName::X, t!("No cambiar esto")).xsmall().on_click(quita))
        })
    }

    fn renglon_de_archivo(&self, ix: usize, hallado: &Hallado, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let ruta = hallado.ruta.clone();
        let nombre = nombre_de(ruta.as_ref());
        let plegado = self.plegados.contains(&ruta);
        let veces: usize = hallado.lineas.iter().map(|linea| linea.sitios.len()).sum();
        fila(ix, format!("{}, {veces}", hallado.ruta), t.roce())
            .px_2()
            .child(
                Icon::new(if plegado { IconName::ChevronRight } else { IconName::ChevronDown })
                    .xsmall()
                    .text_color(t.lana_tenue()),
            )
            .child(div().flex_none().max_w(relative(0.7)).truncate().text_size(rems(0.94)).child(nombre))
            .child(nota(carpeta_de(&ruta), cx).flex_1().min_w_0().truncate())
            .child(nota(veces.to_string(), cx))
            .children(self.quitar(ix, cx))
            .on_click(cx.listener(move |este, _, _, cx| {
                if !este.plegados.remove(&ruta) {
                    este.plegados.insert(ruta.clone());
                }
                este.elegida = None;
                este.pon_las_filas();
                cx.notify();
            }))
            .into_any_element()
    }

    fn renglon_de_linea(
        &self,
        ix: usize,
        linea: &Linea,
        por: Option<&Plantilla>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.t();
        fila(ix, t!("Línea {}: {}", linea.numero, linea.visto), t.roce())
            .pl(px(26.))
            .pr_2()
            .when(self.elegida == Some(ix), |fila| fila.bg(t.pulsado()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(FIJA)
                    .text_xs()
                    .text_color(t.lana_media())
                    .child(linea.dibuja(por, cx)),
            )
            .child(nota(linea.numero.to_string(), cx))
            .children(self.quitar(ix, cx))
            .on_click(cx.listener(move |este, clic: &ClickEvent, _, cx| este.abre(ix, clic.modifiers().control, cx)))
            .into_any_element()
    }
}

fn fila(ix: usize, nombre: String, al_pasar: Hsla) -> Stateful<Div> {
    div()
        .id(("hallado", ix))
        .pulsable(nombre)
        .group("hallado")
        .h_flex()
        .w_full()
        .h(px(26.))
        .gap(px(6.))
        .rounded(crate::tema::esquina(7.))
        .cursor_pointer()
        .hover(move |fila| fila.bg(al_pasar))
}

impl Render for Rastreo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let de_aqui = self.resultado.as_ref().filter(|resultado| resultado.raiz == self.raiz);
        let resultado = de_aqui.map(|resultado| self.lo_hecho(resultado, cx));
        let cuantas = self.filas.len();
        div()
            .v_flex()
            .flex_1()
            .min_h_0()
            .capture_action(cx.listener(|este, _: &MoveDown, _, cx| este.mueve(true, cx)))
            .capture_action(cx.listener(|este, _: &MoveUp, _, cx| este.mueve(false, cx)))
            .capture_action(cx.listener(|este, _: &Escape, window, cx| {
                // El primero esconde el cuadro de cambiar; con el siguiente se vuelve a lo que se estaba haciendo.
                cx.stop_propagation();
                if std::mem::take(&mut este.con_cambio) {
                    este.cuadro.update(cx, |cuadro, cx| cuadro.focus(window, cx));
                    cx.notify();
                } else {
                    cx.emit(AvisoRastreo::Vuelve);
                }
            }))
            .child(self.arriba(cx))
            .children(resultado)
            .child(
                uniform_list(
                    "hallados",
                    cuantas,
                    cx.processor(move |este, trozo: std::ops::Range<usize>, _, cx| {
                        let por = este.con_cambio.then(|| este.plantilla(cx));
                        trozo.filter_map(|ix| este.renglon(ix, por.as_ref(), cx)).collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.lista)
                .size_full()
                .px_2()
                .pb_2(),
            )
    }
}
