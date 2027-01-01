// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que saben hacer las IA, en la ventana: habilidades, órdenes, agentes, ganchos y scripts. Se abren, se crean y, si
//! la persona lo cuenta en una frase, se deja la petición escrita para que lo haga una IA.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Contexto;
use super::piezas::{SeMira, fallo, nombradas, segmentos, tarjeta, tenue};
use crate::ias::Ia;
use crate::idioma::t;
use crate::tema::ConTintes as _;
use crate::tu_sistema::como_va;
use crate::tu_sistema::cosas::{self as suyas, Clase, Cosa};
use crate::tu_sistema::peticion;

/// Las que se ven sin pedir más.
const A_LA_VISTA: usize = 12;

#[derive(Clone, Copy, PartialEq)]
enum Cuadro {
    /// La persona pone el nombre y sale con su plantilla.
    AMano,
    /// La persona cuenta lo que quiere y lo hace una IA.
    ConUna,
}

pub struct Vista {
    con: Contexto,
    clase: Clase,
    hay: Option<HashMap<Clase, Vec<Cosa>>>,
    /// De las habilidades, si van solas, cuando se piden o aparte.
    van: HashMap<PathBuf, String>,
    ganchos: Vec<(Ia, PathBuf)>,
    cuadro: Option<Cuadro>,
    para: Option<Ia>,
    todas: bool,
    nombre: Entity<InputState>,
    quiero: Entity<TextareaState>,
    pega: Option<String>,
    _tarea: Task<()>,
    _hace: Task<()>,
    _oyen: [Subscription; 2],
}

impl SeMira for Vista {
    fn mira(&mut self, cx: &mut Context<Self>) {
        let (sitios, donde, ias) = (self.con.sitios.clone(), self.con.donde, self.con.ias.clone());
        let mira = cx.background_spawn(async move {
            let hay: HashMap<_, _> =
                Clase::TODAS.into_iter().map(|clase| (clase, suyas::mira(clase, &ias, donde, &sitios))).collect();
            let van = hay.get(&Clase::Habilidad).map(|suyas| como_va::de_todas(suyas)).unwrap_or_default();
            (hay, van, suyas::ganchos_de_otras(&ias, donde, &sitios))
        });
        self._tarea = cx.spawn(async move |este, cx| {
            let (hay, van, ganchos) = mira.await;
            este.update(cx, |este, cx| {
                (este.hay, este.van, este.ganchos) = (Some(hay), van, ganchos);
                cx.notify();
            })
            .ok();
        });
    }

    fn no_ha_salido(&mut self, porque: Option<String>) {
        self.pega = porque;
    }
}

fn una_nueva(clase: Clase) -> &'static str {
    match clase {
        Clase::Habilidad => t!("Una habilidad nueva"),
        Clase::Orden => t!("Una orden nueva"),
        Clase::Agente => t!("Un agente nuevo"),
        Clase::Gancho => t!("Un gancho nuevo"),
        Clase::Script => t!("Un script nuevo"),
    }
}

fn por_ejemplo(clase: Clase) -> &'static str {
    match clase {
        Clase::Habilidad => t!("Por ejemplo: revisar un texto en español llano antes de publicarlo"),
        Clase::Orden => t!("Por ejemplo: que resuma lo que ha cambiado desde ayer"),
        Clase::Agente => t!("Por ejemplo: uno que repase las cuentas y diga qué no cuadra"),
        Clase::Gancho => t!("Por ejemplo: que suene un aviso cuando acabe de trabajar"),
        Clase::Script => t!("Por ejemplo: buscar en internet una lista de palabras y guardar los enlaces"),
    }
}

impl Vista {
    pub fn nueva(con: Contexto, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nombre = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Su nombre")));
        let quiero = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8));
        let _oyen = [
            cx.subscribe_in(&nombre, window, |este: &mut Self, _, suceso: &InputEvent, _, cx| match suceso {
                InputEvent::PressEnter { .. } => este.crea(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
            cx.subscribe_in(&quiero, window, |este: &mut Self, _, suceso: &InputEvent, _, cx| match suceso {
                InputEvent::PressEnter { secondary: true, .. } => este.encarga(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ];
        let mut este = Self {
            con,
            clase: Clase::Habilidad,
            hay: None,
            van: HashMap::new(),
            ganchos: vec![],
            cuadro: None,
            para: None,
            todas: false,
            nombre,
            quiero,
            pega: None,
            _tarea: Task::ready(()),
            _hace: Task::ready(()),
            _oyen,
        };
        este.mira(cx);
        este
    }

    /// Para quién se hace: la elegida, si puede tener una de esas, o la primera que pueda. Un script no es de ninguna.
    fn para(&self) -> Option<Ia> {
        let pueden = suyas::quien_puede(self.clase, &self.con.ias);
        self.para.filter(|ia| pueden.contains(ia)).or(pueden.first().copied())
    }

    /// Si alguna de las que hay puede tener una de esa clase.
    fn se_puede(&self) -> bool {
        self.clase == Clase::Script || self.para().is_some()
    }

    fn abre_cuadro(&mut self, cual: Cuadro, window: &mut Window, cx: &mut Context<Self>) {
        self.cuadro = Some(cual);
        self.pega = None;
        match cual {
            Cuadro::AMano => self.nombre.update(cx, |nombre, cx| nombre.focus(window, cx)),
            Cuadro::ConUna => {
                let clase = self.clase;
                self.quiero.update(cx, |quiero, cx| {
                    quiero.set_placeholder(por_ejemplo(clase), window, cx);
                    quiero.focus(window, cx);
                });
            }
        }
        cx.notify();
    }

    fn crea(&mut self, cx: &mut Context<Self>) {
        let (clase, para, donde, sitios) = (self.clase, self.para(), self.con.donde, self.con.sitios.clone());
        let nombre = self.nombre.read(cx).value().to_string();
        self._hace = Self::hace(
            cx,
            move || suyas::crea(clase, para, donde, &sitios, &nombre),
            |este, ruta, cx| este.con.abre(ruta, cx),
        );
    }

    fn encarga(&mut self, cx: &mut Context<Self>) {
        let quiero = self.quiero.read(cx).value().to_string();
        if quiero.trim().is_empty() {
            self.pega = Some(t!("Cuéntame antes qué quieres que haga.").into());
            return cx.notify();
        }
        self.con.encarga(peticion::escribe(self.clase, self.para(), self.con.donde, &self.con.sitios, &quiero), cx);
    }

    fn una(&self, n: usize, una: &Cosa, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let ruta = una.ruta.clone();
        // Con una sola IA no hace falta decir de quién es.
        let quien: Vec<Ia> = una.de.iter().copied().filter(|ia| self.con.ias.contains(ia)).collect();
        let quien = (self.con.ias.len() > 1 && !quien.is_empty())
            .then(|| if quien.len() == self.con.ias.len() { t!("Todas").to_string() } else { nombradas(&quien) });
        let como = self.van.get(&una.ruta).map(|como| {
            div().flex_none().max_w(px(260.)).truncate().text_sm().text_color(t.lana_media()).child(como.clone())
        });
        div()
            .h_flex()
            .flex_none()
            .min_h(px(46.))
            .py(px(5.))
            .gap(px(12.))
            .px(px(8.))
            .border_b_1()
            .border_color(t.hebra())
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().h_flex().gap(px(10.)).child(div().min_w_0().truncate().child(una.nombre.clone())).children(como))
                    .when(!una.frase.is_empty(), |caja| caja.child(tenue(una.frase.clone(), cx).truncate())),
            )
            .children(quien.map(|quien| tenue(quien, cx).flex_none().max_w(px(200.)).truncate()))
            .child(
                Button::new(("abre-cosa", n))
                    .small()
                    .outline()
                    .flex_none()
                    .label(t!("Abrir"))
                    .accessibility_label(t!("Abrir {}", una.nombre))
                    .on_click(cx.listener(move |este, _, _, cx| este.con.abre(ruta.clone(), cx))),
            )
    }

    fn el_cuadro(&self, cual: Cuadro, cx: &mut Context<Self>) -> Div {
        let pueden = suyas::quien_puede(self.clase, &self.con.ias);
        let para = self.para();
        let elige = (pueden.len() > 1).then(|| {
            let este = cx.entity().downgrade();
            let cuales = pueden.iter().map(|ia| (ia.nombre().into(), Some(*ia) == para)).collect();
            let al_elegir = move |n: usize, _: &mut Window, cx: &mut App| {
                este.update(cx, |este, cx| {
                    este.para = pueden.get(n).copied();
                    cx.notify();
                })
                .ok();
            };
            div().flex().child(segmentos("para-cual", cuales, al_elegir, cx))
        });
        let caja = tarjeta(cx)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{}, {}",
                una_nueva(self.clase),
                self.con.hasta_donde()
            )))
            .children(elige);
        let deja =
            Button::new("deja-cuadro").small().ghost().label(t!("Dejarlo")).on_click(cx.listener(|este, _, _, cx| {
                este.cuadro = None;
                este.pega = None;
                cx.notify();
            }));
        match cual {
            Cuadro::AMano => {
                let nombre = suyas::nombre_limpio(&self.nombre.read(cx).value());
                let ruta = (!nombre.is_empty())
                    .then(|| suyas::sitio(self.clase, para, self.con.donde, &self.con.sitios, &nombre))
                    .flatten()
                    .map(|ruta| t!("Se creará {}, con su plantilla.", self.con.sitios.en_corto(&ruta)));
                let aparte = if self.clase == Clase::Gancho { t!(" No se pone en marcha: dentro te dice cómo.") } else { Default::default() };
                let dice = ruta.unwrap_or_else(|| t!("Se crea con una plantilla para rellenar.").into()) + aparte;
                caja.child(Input::new(&self.nombre).small()).child(tenue(dice, cx)).child(
                    div()
                        .h_flex()
                        .gap(px(6.))
                        .child(Button::new("crea").small().primary().label(t!("Crear y abrir")).on_click(
                            cx.listener(|este, _, _, cx| este.crea(cx)),
                        ))
                        .child(deja),
                )
            }
            Cuadro::ConUna => caja
                .child(Textarea::new(&self.quiero).text_sm())
                .child(tenue(
                    t!("Te abro un hilo con la petición ya escrita: qué quieres, dónde va y qué tiene que cumplir. La repasas, eliges qué IA la \
                     hace y la mandas tú."),
                    cx,
                ))
                .child(
                    div()
                        .h_flex()
                        .gap(px(6.))
                        .child(Button::new("encarga").small().primary().label(t!("Preparar la petición")).on_click(
                            cx.listener(|este, _, _, cx| este.encarga(cx)),
                        ))
                        .child(deja),
                ),
        }
    }
}

impl Render for Vista {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(todas) = self.hay.clone() else { return div() };
        let este = cx.entity().downgrade();
        let cuales = Clase::TODAS
            .into_iter()
            .map(|clase| {
                let cuantas = todas.get(&clase).map_or(0, Vec::len);
                let nombre =
                    if cuantas == 0 { clase.varias().to_string() } else { format!("{} {cuantas}", clase.varias()) };
                (nombre.into(), clase == self.clase)
            })
            .collect();
        let al_elegir = move |n: usize, _: &mut Window, cx: &mut App| {
            este.update(cx, |este, cx| {
                este.clase = Clase::TODAS[n];
                (este.cuadro, este.todas, este.pega) = (None, false, None);
                cx.notify();
            })
            .ok();
        };
        let suyas = todas.get(&self.clase).cloned().unwrap_or_default();
        let tope = if self.todas || suyas.len() <= A_LA_VISTA + 2 { suyas.len() } else { A_LA_VISTA };
        let filas: Vec<Div> = suyas.iter().take(tope).enumerate().map(|(n, una)| self.una(n, una, cx)).collect();
        let quedan = suyas.len() - tope;
        let otras: Vec<Div> = self
            .ganchos
            .iter()
            .filter(|_| self.clase == Clase::Gancho)
            .enumerate()
            .map(|(n, (ia, ruta))| {
                self.una(
                    5_000 + n,
                    &Cosa {
                        clase: Clase::Gancho,
                        nombre: t!("Los de {}", ia.nombre()),
                        frase: self.con.sitios.en_corto(ruta),
                        ruta: ruta.clone(),
                        de: vec![],
                    },
                    cx,
                )
            })
            .collect();
        let vacio = filas.is_empty() && otras.is_empty();
        let hazla = match (self.cuadro, self.se_puede()) {
            (_, false) => tenue(t!("Ninguna de las IA que tienes usa de esas."), cx),
            (Some(cual), _) => self.el_cuadro(cual, cx),
            (None, _) => div()
                .h_flex()
                .flex_wrap()
                .gap(px(6.))
                .child(
                    Button::new("que-lo-haga")
                        .small()
                        .primary()
                        .label(t!("Que lo haga una IA"))
                        .on_click(cx.listener(|este, _, window, cx| este.abre_cuadro(Cuadro::ConUna, window, cx))),
                )
                .child(
                    Button::new("nueva")
                        .small()
                        .outline()
                        .icon(Icon::new(IconName::Plus))
                        .label(t!("Empezar yo"))
                        .on_click(cx.listener(|este, _, window, cx| este.abre_cuadro(Cuadro::AMano, window, cx))),
                ),
        };
        div()
            .v_flex()
            .gap(px(10.))
            .child(div().flex().child(segmentos("clase", cuales, al_elegir, cx)))
            .child(tenue(self.clase.que_es(), cx).px(px(8.)))
            .child(hazla)
            .children(self.pega.clone().map(|porque| fallo(porque, cx)))
            .child(
                div()
                    .v_flex()
                    .children(filas)
                    .children(otras)
                    .when(vacio, |caja| {
                        let donde = if self.con.hasta_donde() == t!("para todo") {
                            t!("Para todo no hay")
                        } else {
                            t!("En este proyecto no hay")
                        };
                        caja.child(tenue(t!("{donde} todavía."), cx).px(px(8.)))
                    })
                    .when(quedan > 0, |caja| {
                        caja.child(
                            div().h_flex().pt(px(4.)).child(
                                Button::new("todas-las-cosas")
                                    .small()
                                    .ghost()
                                    .label(t!("Ver las otras {quedan}"))
                                    .on_click(cx.listener(|este, _, _, cx| {
                                        este.todas = true;
                                        cx.notify();
                                    })),
                            ),
                        )
                    }),
            )
    }
}
