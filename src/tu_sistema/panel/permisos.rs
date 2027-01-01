// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que Claude puede hacer sin preguntar, en la ventana: las reglas guardadas, en llano, y quitarlas.

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Contexto;
use super::piezas::{SeMira, fallo, gesto, grupo, pregunta, tarjeta, tenue};
use crate::ias::Ia;
use crate::idioma::t;
use crate::piezas::nombre_de;
use crate::tema::ConTintes as _;
use crate::tu_sistema::Donde;
use crate::tu_sistema::permisos::{self as suyos, Regla, Trato};

/// Las que se ven de cada grupo sin pedir más.
const A_LA_VISTA: usize = 8;

pub struct Vista {
    con: Contexto,
    hay: Option<Vec<Regla>>,
    /// Los archivos que no se entienden.
    rotos: Vec<(PathBuf, String)>,
    de_otras: Vec<(Ia, PathBuf)>,
    quita: Option<Regla>,
    enteros: Vec<Trato>,
    pega: Option<String>,
    _tarea: Task<()>,
    _hace: Task<()>,
}

impl SeMira for Vista {
    fn mira(&mut self, cx: &mut Context<Self>) {
        let (sitios, donde, ias) = (self.con.sitios.clone(), self.con.donde, self.con.ias.clone());
        let mira = cx
            .background_spawn(async move { (suyos::mira(donde, &sitios), suyos::las_de_otras(&ias, donde, &sitios)) });
        self._tarea = cx.spawn(async move |este, cx| {
            let ((hay, rotos), de_otras) = mira.await;
            este.update(cx, |este, cx| {
                este.hay = Some(hay);
                este.rotos = rotos.into_iter().map(|(ruta, pega)| (ruta, pega.dicha().into())).collect();
                este.de_otras = de_otras;
                cx.notify();
            })
            .ok();
        });
    }

    fn no_ha_salido(&mut self, porque: Option<String>) {
        self.pega = porque;
    }
}

fn trato_de_permiso(regla: &Regla) -> bool {
    regla.trato() == Trato::Puede
}

impl Vista {
    pub fn nueva(con: Contexto, cx: &mut Context<Self>) -> Self {
        let mut este = Self {
            con,
            hay: None,
            rotos: vec![],
            de_otras: vec![],
            quita: None,
            enteros: vec![],
            pega: None,
            _tarea: Task::ready(()),
            _hace: Task::ready(()),
        };
        este.mira(cx);
        este
    }

    fn la_quita(&mut self, regla: Regla, cx: &mut Context<Self>) {
        self._hace = Self::hace(cx, move || regla.quita(), |este, (), _| este.quita = None);
    }

    fn una(&self, n: usize, regla: &Regla, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        if self.quita.as_ref() == Some(regla) {
            let (este, otra) = (cx.entity().downgrade(), cx.entity().downgrade());
            let suya = regla.clone();
            let detalle = t!(
                "{}. {} Está en {}: {}",
                regla.dicha,
                regla.al_quitarla(),
                self.con.sitios.en_corto(&regla.ruta),
                regla.escrita
            );
            return pregunta(
                regla.quitarla(),
                detalle,
                if trato_de_permiso(regla) { t!("Quitarlo") } else { t!("Quitarla") },
                move |_, _, cx| {
                    este.update(cx, |este, cx| este.la_quita(suya.clone(), cx)).ok();
                },
                move |_, _, cx| {
                    otra.update(cx, |este, cx| {
                        este.quita = None;
                        cx.notify();
                    })
                    .ok();
                },
                cx,
            );
        }
        // En «Para todo» todas son de la persona: no hace falta decirlo.
        let de_quien =
            (self.con.donde == Donde::Proyecto).then_some(if regla.privada { t!("Solo tú") } else { t!("Va con el proyecto") });
        let suya = regla.clone();
        div()
            .h_flex()
            .flex_none()
            .min_h(px(34.))
            .gap(px(12.))
            .px(px(8.))
            .border_b_1()
            .border_color(t.hebra())
            .child(div().flex_1().min_w_0().truncate().child(regla.dicha.clone()))
            .children(de_quien.map(|dice| tenue(dice, cx).flex_none()))
            .child(gesto(("quita-regla", n), IconName::X, t!("Quitar: {}", regla.dicha)).on_click(cx.listener(
                move |este, _, _, cx| {
                    este.quita = Some(suya.clone());
                    este.pega = None;
                    cx.notify();
                },
            )))
    }

    fn las_de(&self, trato: Trato, desde: usize, hay: &[Regla], cx: &mut Context<Self>) -> Option<Div> {
        let suyas: Vec<&Regla> = hay.iter().filter(|regla| regla.trato() == trato).collect();
        if suyas.is_empty() {
            return None;
        }
        let todas = self.enteros.contains(&trato) || suyas.len() <= A_LA_VISTA + 2;
        let tope = if todas { suyas.len() } else { A_LA_VISTA };
        let filas: Vec<Div> =
            suyas.iter().take(tope).enumerate().map(|(n, regla)| self.una(desde + n, regla, cx)).collect();
        let quedan = suyas.len() - tope;
        Some(div().v_flex().child(grupo(trato.nombre()).pl(px(8.)).pb(px(2.))).children(filas).when(
            quedan > 0,
            |caja| {
                caja.child(
                    div().h_flex().pt(px(4.)).child(
                        Button::new(("mas-reglas", desde))
                            .small()
                            .ghost()
                            .label(t!("Ver las otras {quedan}"))
                            .on_click(cx.listener(move |este, _, _, cx| {
                                este.enteros.push(trato);
                                cx.notify();
                            })),
                    ),
                )
            },
        ))
    }

    fn abre(
        &self,
        id: impl Into<ElementId>,
        dice: impl Into<SharedString>,
        ruta: PathBuf,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .small()
            .outline()
            .label(t!("Abrir"))
            .accessibility_label(dice.into())
            .on_click(cx.listener(move |este, _, _, cx| este.con.abre(ruta.clone(), cx)))
    }
}

impl Render for Vista {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(hay) = self.hay.clone() else { return div() };
        let grupos: Vec<Div> = Trato::TODOS
            .into_iter()
            .enumerate()
            .filter_map(|(n, trato)| self.las_de(trato, n * 1_000, &hay, cx))
            .collect();
        let rotos: Vec<Div> = self
            .rotos
            .iter()
            .enumerate()
            .map(|(n, (ruta, porque))| {
                div()
                    .h_flex()
                    .justify_between()
                    .gap(px(10.))
                    .child(fallo(porque.clone(), cx).flex_1().min_w_0())
                    .child(self.abre(("roto", n), t!("Abrir {}", nombre_de(ruta)), ruta.clone(), cx))
            })
            .collect();
        let nada = (hay.is_empty() && self.rotos.is_empty()).then(|| {
            tarjeta(cx)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(match self.con.donde {
                    Donde::ParaTodo => t!("No le has dado permiso para siempre a nada"),
                    Donde::Proyecto => t!("En este proyecto no hay ningún permiso guardado"),
                }))
                .child(tenue(t!("Cuando Claude te pida permiso y elijas que no te pregunte más, saldrá aquí."), cx))
        });
        let otras: Vec<Div> = self
            .de_otras
            .iter()
            .enumerate()
            .map(|(n, (ia, ruta))| {
                div()
                    .h_flex()
                    .min_h(px(38.))
                    .gap(px(12.))
                    .px(px(8.))
                    .child(div().w(px(96.)).flex_none().child(ia.nombre()))
                    .child(tenue(self.con.sitios.en_corto(ruta), cx).flex_1().min_w_0().truncate())
                    .child(self.abre(
                        ("de-otra", n),
                        t!("Abrir los permisos de {}", ia.nombre()),
                        ruta.clone(),
                        cx,
                    ))
            })
            .collect();
        div()
            .v_flex()
            .gap(px(10.))
            .children(self.pega.clone().map(|porque| fallo(porque, cx)))
            .children(rotos)
            .children(nada)
            .children(grupos)
            .when(!otras.is_empty(), |caja| {
                caja.child(
                    div()
                        .v_flex()
                        .pt(px(6.))
                        .child(grupo(t!("Las demás")).pl(px(8.)))
                        .child(tenue(t!("Cada una los guarda a su manera, en este archivo."), cx).pl(px(8.)))
                        .children(otras),
                )
            })
    }
}
