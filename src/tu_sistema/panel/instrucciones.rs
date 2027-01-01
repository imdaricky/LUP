// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las instrucciones de cada IA, en la ventana: qué lee, abrirlo, crearlo y que todas lean lo mismo.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Contexto;
use super::piezas::{SeMira, de_archivo, fallo, grupo, nombradas, tarjeta, tenue};
use crate::ias::Ia;
use crate::idioma::t;
use crate::piezas::nombre_de;
use crate::tema::ConTintes as _;
use crate::tu_sistema::Donde;
use crate::tu_sistema::escribe::{self, Pega};
use crate::tu_sistema::instrucciones::{self as suyas, Hoja, Paso, Suyas};
use crate::tu_sistema::reglas::{self, Regla};

pub struct Vista {
    con: Contexto,
    /// Las de todas las IA que Lup conoce. Las que no hay en el ordenador salen si se piden.
    hay: Option<Vec<Suyas>>,
    mismas: Vec<Paso>,
    reglas: Vec<Regla>,
    abierta: Option<Ia>,
    ensena_el_plan: bool,
    tambien_las_otras: bool,
    pega: Option<String>,
    _tarea: Task<()>,
    _hace: Task<()>,
}

impl SeMira for Vista {
    fn mira(&mut self, cx: &mut Context<Self>) {
        let (sitios, donde, ias) = (self.con.sitios.clone(), self.con.donde, self.con.ias.clone());
        let mira = cx.background_spawn(async move {
            let todas: Vec<Ia> = Ia::TODAS.into_iter().filter(|ia| ia.conversa()).collect();
            (suyas::mira(&todas, donde, &sitios), suyas::las_mismas(&ias, donde, &sitios), reglas::mira(&ias, donde, &sitios))
        });
        self._tarea = cx.spawn(async move |este, cx| {
            let (hay, mismas, reglas) = mira.await;
            este.update(cx, |este, cx| {
                (este.hay, este.reglas) = (Some(hay), reglas);
                match mismas {
                    Ok(pasos) => este.mismas = pasos,
                    Err(pega) => este.pega = Some(pega.dicha().into()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn no_ha_salido(&mut self, porque: Option<String>) {
        self.pega = porque;
    }
}

impl Vista {
    pub fn nueva(con: Contexto, cx: &mut Context<Self>) -> Self {
        let mut este = Self {
            con,
            hay: None,
            mismas: vec![],
            reglas: vec![],
            abierta: None,
            ensena_el_plan: false,
            tambien_las_otras: false,
            pega: None,
            _tarea: Task::ready(()),
            _hace: Task::ready(()),
        };
        este.mira(cx);
        este
    }

    fn crea(&mut self, ia: Ia, cx: &mut Context<Self>) {
        let Some(una) = self.hay.iter().flatten().find(|una| una.ia == ia) else { return };
        let (ruta, sitios, donde) = (una.seria.clone(), self.con.sitios.clone(), self.con.donde);
        let trabajo = move || {
            escribe::crea(&ruta, &suyas::plantilla(ia, donde, &sitios))?;
            Ok::<_, Pega>(ruta)
        };
        self._hace = Self::hace(cx, trabajo, |este, ruta, cx| este.con.abre(ruta, cx));
    }

    fn escribe_el_plan(&mut self, cx: &mut Context<Self>) {
        let pasos = self.mismas.clone();
        self._hace =
            Self::hace(cx, move || suyas::escribe_los_pasos(&pasos), |este, (), _| este.ensena_el_plan = false);
    }

    /// Que todas lean lo mismo: se ofrece solo si hoy no lo hacen, y antes de escribir se enseña qué se escribe.
    fn las_mismas(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.mismas.is_empty() {
            return None;
        }
        let t = cx.t();
        let abierto = self.ensena_el_plan;
        let cabeza = div()
            .h_flex()
            .flex_wrap()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .v_flex()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(t!("No todas tus IA leen lo mismo")))
                    .child(tenue(t!("Puedes darles las mismas instrucciones y escribirlas una sola vez."), cx)),
            )
            .when(!abierto, |fila| {
                fila.child(Button::new("ver-el-plan").small().outline().label(t!("Usar las mismas")).on_click(cx.listener(
                    |este, _, _, cx| {
                        este.ensena_el_plan = true;
                        cx.notify();
                    },
                )))
            });
        Some(tarjeta(cx).child(cabeza).when(abierto, |caja| {
            let pasos = self.mismas.iter().map(|paso| {
                let ruta = self.con.sitios.en_corto(&paso.ruta);
                div()
                    .v_flex()
                    .gap(px(4.))
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .child(Icon::new(IconName::FileText).size(px(14.)).text_color(t.azul_letra()))
                            .child(div().min_w_0().truncate().child(ruta)),
                    )
                    .child(tenue(paso.dice.clone(), cx))
                    .child(de_archivo(&paso.despues, 5, cx))
            });
            caja.child(div().v_flex().gap(px(12.)).pt(px(4.)).children(pasos)).child(
                div()
                    .h_flex()
                    .gap(px(6.))
                    .pt(px(4.))
                    .child(
                        Button::new("escribe-el-plan")
                            .small()
                            .primary()
                            .label(if self.mismas.len() == 1 { t!("Escribirlo") } else { t!("Escribirlos") })
                            .on_click(cx.listener(|este, _, _, cx| este.escribe_el_plan(cx))),
                    )
                    .child(Button::new("deja-el-plan").small().ghost().label(t!("Dejarlo")).on_click(cx.listener(
                        |este, _, _, cx| {
                            este.ensena_el_plan = false;
                            cx.notify();
                        },
                    ))),
            )
        }))
    }

    fn una(&self, n: usize, una: &Suyas, todas: &[Suyas], cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let ia = una.ia;
        let (abierta, tiene) = (self.abierta == Some(ia), !una.hojas.is_empty());
        let dice = match una.hojas.as_slice() {
            [] => t!("Aquí no tiene ninguna").to_string(),
            [sola] => en_corto(sola),
            varias => varias.iter().map(|hoja| nombre_de(&hoja.ruta)).collect::<Vec<_>>().join(" + "),
        };
        let nombre = Button::new(("instrucciones-de", n))
            .ghost()
            .accessibility_label(format!("{}: {dice}", ia.nombre()))
            .flex_1()
            .min_w_0()
            .h(px(44.))
            .justify_start()
            .px(px(8.))
            .rounded(crate::tema::esquina(8.))
            .child(
                Icon::new(if abierta { IconName::ChevronDown } else { IconName::ChevronRight })
                    .size(px(14.))
                    .flex_none()
                    .text_color(t.lana_tenue()),
            )
            .child(div().flex_none().w(px(96.)).text_left().font_weight(FontWeight::SEMIBOLD).child(ia.nombre()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_left()
                    .text_sm()
                    .text_color(if tiene { t.lana_media() } else { t.lana_tenue() })
                    .child(dice),
            )
            .on_click(cx.listener(move |este, _, _, cx| {
                este.abierta = if abierta { None } else { Some(ia) };
                cx.notify();
            }));
        let gesto = match una.hojas.first() {
            Some(hoja) => {
                let ruta = hoja.ruta.clone();
                Button::new(("abre-instrucciones", n))
                    .label(t!("Abrir"))
                    .accessibility_label(t!("Abrir las de {}", ia.nombre()))
                    .on_click(cx.listener(move |este, _, _, cx| este.con.abre(ruta.clone(), cx)))
            }
            None => Button::new(("crea-instrucciones", n))
                .label(t!("Crear"))
                .accessibility_label(t!("Crear las de {}", ia.nombre()))
                .on_click(cx.listener(move |este, _, _, cx| este.crea(ia, cx))),
        };
        div()
            .v_flex()
            .flex_none()
            .rounded(crate::tema::esquina(10.))
            .when(abierta, |caja| caja.bg(t.hondo()).border_1().border_color(t.hebra()))
            .child(div().h_flex().gap(px(6.)).pr(px(8.)).child(nombre).child(gesto.small().outline().flex_none()))
            .when(abierta, |caja| caja.child(self.el_detalle(una, todas, cx)))
    }

    fn el_detalle(&self, una: &Suyas, todas: &[Suyas], cx: &mut Context<Self>) -> Div {
        let hojas = una.hojas.iter().enumerate().map(|(n, hoja)| {
            let ruta = hoja.ruta.clone();
            let abre = (una.hojas.len() > 1).then(|| {
                Button::new(("abre-esta", n))
                    .xsmall()
                    .ghost()
                    .label(t!("Abrir"))
                    .on_click(cx.listener(move |este, _, _, cx| este.con.abre(ruta.clone(), cx)))
            });
            let cabeza = div()
                .h_flex()
                .justify_between()
                .child(tenue(format!("{} · {}", self.con.sitios.en_corto(&hoja.ruta), cuantas(hoja)), cx));
            div()
                .v_flex()
                .gap(px(4.))
                .child(cabeza.children(abre))
                .when(!hoja.primeras.is_empty(), |caja| caja.child(de_archivo(&hoja.primeras.join("\n"), 3, cx)))
        });
        let crearia = una.hojas.is_empty().then(|| {
            tenue(t!("Se crearía en {}, con unas líneas para empezar.", self.con.sitios.en_corto(&una.seria)), cx)
        });
        let ias: Vec<Ia> = suyas::quien_mas(una, todas).into_iter().filter(|ia| self.con.ias.contains(ia)).collect();
        let quien = (!ias.is_empty()).then(|| {
            let verbo = if ias.len() == 1 { t!("lo lee") } else { t!("lo leen") };
            tenue(t!("También {verbo} {}.", nombradas(&ias)), cx)
        });
        let saber = suyas::que_saber(una.ia, self.con.donde).map(|dicho| tenue(dicho, cx));
        div()
            .v_flex()
            .gap(px(8.))
            .pl(px(30.))
            .pr(px(12.))
            .pb(px(12.))
            .children(hojas)
            .children(crearia)
            .children(quien)
            .children(saber)
    }
}

fn cuantas(hoja: &Hoja) -> String {
    if hoja.lineas == 1 { t!("1 línea").into() } else { t!("{} líneas", hoja.lineas) }
}

/// «CLAUDE.md · 40 líneas · # Mi proyecto».
fn en_corto(hoja: &Hoja) -> String {
    let primera =
        hoja.primeras.first().map(|linea| linea.trim_start_matches(['#', ' '])).filter(|linea| !linea.is_empty());
    let dicho = format!("{} · {}", nombre_de(&hoja.ruta), cuantas(hoja));
    primera.map_or_else(|| dicho.clone(), |primera| format!("{dicho} · «{primera}»"))
}

impl Render for Vista {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(hay) = self.hay.clone() else { return div() };
        let (puestas, otras): (Vec<Suyas>, Vec<Suyas>) =
            hay.iter().cloned().partition(|una| self.con.ias.contains(&una.ia));
        let filas: Vec<Div> = puestas.iter().enumerate().map(|(n, una)| self.una(n, una, &hay, cx)).collect();
        let las_otras = (!otras.is_empty()).then(|| {
            let se_ven = self.tambien_las_otras;
            let abre = Button::new("las-que-no-tienes")
                .small()
                .ghost()
                .label(if se_ven { t!("Ocultar las que no tienes") } else { t!("Ver las que no tienes") })
                .on_click(cx.listener(|este, _, _, cx| {
                    este.tambien_las_otras = !este.tambien_las_otras;
                    cx.notify();
                }));
            let filas: Vec<Div> = match se_ven {
                true => otras.iter().enumerate().map(|(n, una)| self.una(100 + n, una, &hay, cx)).collect(),
                false => vec![],
            };
            div().v_flex().gap(px(2.)).child(div().h_flex().child(abre)).children(filas)
        });
        let orden = match self.con.donde {
            Donde::Proyecto => {
                t!("Las de «Para todo» y estas se suman, y estas las lee después. Si dos se contradicen puede hacer caso a cualquiera: \
                 mejor que no choquen.")
            }
            Donde::ParaTodo => {
                t!("Valen en todas tus carpetas. Aquí va cómo quieres que trabajen; lo de cada proyecto, en el suyo.")
            }
        };
        div()
            .v_flex()
            .gap(px(10.))
            .children(self.pega.clone().map(|porque| fallo(porque, cx)))
            .children(self.las_mismas(cx))
            .child(
                div()
                    .v_flex()
                    .gap(px(2.))
                    .when(self.con.ias.is_empty(), |caja| caja.child(grupo(t!("Aún no tienes ninguna IA"))))
                    .children(filas),
            )
            .children(las_otras)
            .children(super::reglas::reglas(&self.reglas, &self.con, cx))
            .child(tenue(orden, cx).pt(px(4.)))
    }
}
