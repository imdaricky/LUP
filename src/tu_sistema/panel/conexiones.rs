// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las conexiones de cada IA, en la ventana: cuáles tiene, añadir y quitar y, con un chat de Claude abierto, cómo van de
//! verdad. Mirarlas no pone en marcha ninguna.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Contexto;
use super::piezas::{SeMira, fallo, gesto, grupo, pregunta, segmentos, tarjeta, tenue};
use crate::conversacion::Conversacion;
use crate::ias::Ia;
use crate::idioma::t;
use crate::motor::conexiones::{EnVivo, Pide, Situacion};
use crate::piezas::nombre_de;
use crate::tema::ConTintes as _;
use crate::tu_sistema::Donde;
use crate::tu_sistema::conexiones::{self as suyas, Conexion};

/// Cada cuánto se vuelve a preguntar mientras alguna está arrancando.
const CADA: Duration = Duration::from_millis(1_500);

pub struct Vista {
    con: Contexto,
    hay: Option<Vec<Conexion>>,
    rotos: Vec<(PathBuf, String)>,
    quita: Option<Conexion>,
    anade: bool,
    para: Ia,
    nombre: Entity<InputState>,
    que: Entity<InputState>,
    pega: Option<String>,
    _tarea: Task<()>,
    _hace: Task<()>,
    _pregunta: Task<()>,
    _oyen: Vec<Subscription>,
}

impl SeMira for Vista {
    fn mira(&mut self, cx: &mut Context<Self>) {
        let (sitios, donde, ias) = (self.con.sitios.clone(), self.con.donde, self.con.ias.clone());
        let mira = cx.background_spawn(async move {
            ias.into_iter().map(|ia| suyas::mira(ia, donde, &sitios)).fold(
                (vec![], vec![]),
                |(mut hay, mut rotos), (mas, mal)| {
                    hay.extend(mas);
                    rotos.extend(mal);
                    (hay, rotos)
                },
            )
        });
        self._tarea = cx.spawn(async move |este, cx| {
            let (hay, rotos) = mira.await;
            este.update(cx, |este, cx| {
                este.hay = Some(hay);
                este.rotos.clear();
                for (ruta, pega) in rotos {
                    // Un mismo archivo lo pueden leer varias IA: se dice una vez.
                    if !este.rotos.iter().any(|(otra, _)| *otra == ruta) {
                        este.rotos.push((ruta, pega.dicha().into()));
                    }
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

/// Cómo se dice que está una, y si es algo malo.
fn dicha(una: &EnVivo) -> (String, bool) {
    match una.como {
        Situacion::Conectada => match una.herramientas {
            0 => (t!("Conectada").into(), false),
            1 => (t!("Conectada · 1 herramienta").into(), false),
            cuantas => (t!("Conectada · {cuantas} herramientas"), false),
        },
        Situacion::Conectando => (t!("Conectando…").into(), false),
        Situacion::Apagada => (t!("Apagada").into(), false),
        Situacion::PideEntrar => (t!("Te pide entrar").into(), true),
        Situacion::Falla => (una.porque.clone().unwrap_or_else(|| t!("No arranca.").into()), true),
    }
}

impl Vista {
    pub fn nueva(con: Contexto, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nombre = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Un nombre corto")));
        let que = cx.new(|cx| InputState::new(window, cx).placeholder(t!("npx -y @alguien/servidor  o  https://…")));
        let guarda = |este: &mut Self,
                      _: &Entity<InputState>,
                      suceso: &InputEvent,
                      window: &mut Window,
                      cx: &mut Context<Self>| match suceso {
            InputEvent::PressEnter { .. } => este.guarda(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        };
        let mut _oyen = vec![cx.subscribe_in(&nombre, window, guarda), cx.subscribe_in(&que, window, guarda)];
        let charla = con.charla.as_ref().and_then(WeakEntity::upgrade);
        if let Some(charla) = &charla {
            _oyen.push(cx.observe(charla, |_, _, cx| cx.notify()));
        }
        let para = con.ias.first().copied().unwrap_or(Ia::Claude);
        let mut este = Self {
            con,
            hay: None,
            rotos: vec![],
            quita: None,
            anade: false,
            para,
            nombre,
            que,
            pega: None,
            _tarea: Task::ready(()),
            _hace: Task::ready(()),
            _pregunta: Task::ready(()),
            _oyen,
        };
        este.mira(cx);
        este.pide(Pide::Como, cx);
        este
    }

    fn charla(&self, cx: &App) -> Option<Entity<Conversacion>> {
        self.con.charla.as_ref()?.upgrade().filter(|charla| charla.read(cx).sabe_de_conexiones())
    }

    fn en_vivo(&self, cx: &App) -> Vec<EnVivo> {
        self.charla(cx).and_then(|charla| charla.read(cx).conexiones().map(<[_]>::to_vec)).unwrap_or_default()
    }

    /// Se lo pide al chat abierto y, mientras alguna esté arrancando, le vuelve a preguntar.
    fn pide(&mut self, que: Pide, cx: &mut Context<Self>) {
        let Some(charla) = self.charla(cx) else { return };
        charla.update(cx, |charla, cx| {
            let cambia = que != Pide::Como;
            charla.pide_de_conexiones(que, cx);
            if cambia {
                charla.pide_de_conexiones(Pide::Como, cx);
            }
        });
        self._pregunta = cx.spawn(async move |este, cx| {
            loop {
                cx.background_executor().timer(CADA).await;
                let sigue = este.update(cx, |este, cx| {
                    let arrancando = este.en_vivo(cx).iter().any(|una| una.como == Situacion::Conectando);
                    if let Some(charla) = este.charla(cx).filter(|_| arrancando) {
                        charla.update(cx, |charla, cx| charla.pide_de_conexiones(Pide::Como, cx));
                    }
                    arrancando
                });
                if !sigue.unwrap_or(false) {
                    return;
                }
            }
        });
    }

    /// Con un chat abierto se le pide a él, que además lo recuerda; si no, se escribe en su archivo.
    fn enciende(&mut self, una: Conexion, si: bool, cx: &mut Context<Self>) {
        if una.ia == Ia::Claude && self.en_vivo(cx).iter().any(|otra| otra.nombre == una.nombre) {
            self.pide(Pide::Enciende(una.nombre.clone(), si), cx);
            // Lo apunta él en su archivo: se vuelve a mirar cuando le ha dado tiempo.
            self._hace = cx.spawn(async move |este, cx| {
                cx.background_executor().timer(Duration::from_millis(700)).await;
                este.update(cx, |este, cx| este.mira(cx)).ok();
            });
            return;
        }
        let sitios = self.con.sitios.clone();
        self._hace = Self::hace(cx, move || suyas::enciende(&una, si, &sitios), |_, (), _| {});
    }

    fn la_quita(&mut self, una: Conexion, cx: &mut Context<Self>) {
        self._hace = Self::hace(cx, move || suyas::quita(&una), |este, (), _| este.quita = None);
    }

    fn guarda(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let nombre = self.nombre.read(cx).value().trim().to_string();
        let llega = match suyas::entiende(&self.que.read(cx).value()) {
            Ok(llega) => llega,
            Err(porque) => {
                self.pega = Some(porque.unwrap_or(t!("Falta la orden o la dirección.")).into());
                return cx.notify();
            }
        };
        let (para, donde, sitios) = (self.para, self.con.donde, self.con.sitios.clone());
        let trabajo = cx.background_spawn(async move { suyas::anade(para, donde, &sitios, &nombre, &llega) });
        self._hace = cx.spawn_in(window, async move |este, cx| {
            let hecho = trabajo.await;
            este.update_in(cx, |este, window, cx| {
                este.pega = hecho.err().map(|pega| pega.dicha().into());
                if este.pega.is_none() {
                    este.cierra_el_cuadro(window, cx);
                }
                este.mira(cx);
                cx.notify();
            })
            .ok();
        });
    }

    fn cierra_el_cuadro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.anade = false;
        for cuadro in [&self.nombre, &self.que] {
            cuadro.update(cx, |cuadro, cx| cuadro.set_value("", window, cx));
        }
        cx.notify();
    }

    fn una(&self, n: usize, una: &Conexion, viva: Option<&EnVivo>, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        if self.quita.as_ref() == Some(una) {
            let (este, otra, suya) = (cx.entity().downgrade(), cx.entity().downgrade(), una.clone());
            let detalle = t!(
                "Se borra de {}. {} dejará de poder usarla.",
                self.con.sitios.en_corto(una.ruta()),
                una.ia.nombre()
            );
            return pregunta(
                t!("¿Quito «{}»?", una.nombre),
                detalle,
                t!("Quitarla"),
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
        let apagada = viva.map_or(una.apagada, |viva| viva.como == Situacion::Apagada);
        let (como, mal) = match viva {
            Some(viva) => dicha(viva),
            None if apagada => (t!("Apagada").into(), false),
            None => (String::new(), false),
        };
        let falla = viva
            .filter(|viva| matches!(viva.como, Situacion::Falla | Situacion::PideEntrar))
            .map(|viva| viva.nombre.clone());
        let conectada = viva.is_some_and(|viva| viva.como == Situacion::Conectada);
        let reconecta = falla.map(|nombre| {
            gesto(("reconecta", n), IconName::RotateCcw, t!("Volver a conectar {nombre}"))
                .on_click(cx.listener(move |este, _, _, cx| este.pide(Pide::Reconecta(nombre.clone()), cx)))
        });
        // Las de Claude se apagan por proyecto: sin ninguno abierto no hay dónde.
        let cambia = (una.se_apaga && (una.ia != Ia::Claude || self.con.hay_proyecto)).then(|| {
            let suya = una.clone();
            Switch::new(("enciende", n))
                .small()
                .checked(!apagada)
                .accessibility_label(una.nombre.clone())
                .on_click(cx.listener(move |este, si: &bool, _, cx| este.enciende(suya.clone(), *si, cx)))
        });
        let (para_quitar, ruta) = (una.clone(), una.ruta().to_path_buf());
        let privada = if una.privada { t!(" · solo tú") } else { Default::default() };
        div()
            .h_flex()
            .flex_none()
            .min_h(px(46.))
            .py(px(5.))
            .gap(px(10.))
            .px(px(8.))
            .border_b_1()
            .border_color(t.hebra())
            .child(punto(mal, conectada, cx))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_color(if apagada { t.lana_tenue() } else { t.lana() })
                            .child(una.nombre.clone()),
                    )
                    .child(tenue(format!("{}{privada}", una.que), cx).truncate()),
            )
            .child(
                div()
                    .max_w(px(240.))
                    .text_right()
                    .text_sm()
                    .text_color(if mal { t.grana() } else { t.lana_tenue() })
                    .child(como),
            )
            .children(reconecta)
            .child(
                gesto(("abre-conexion", n), IconName::FileText, t!("Abrir {}", nombre_de(&ruta)))
                    .on_click(cx.listener(move |este, _, _, cx| este.con.abre(ruta.clone(), cx))),
            )
            .child(gesto(("quita-conexion", n), IconName::Trash, t!("Quitar {}", una.nombre)).on_click(
                cx.listener(move |este, _, _, cx| {
                    este.quita = Some(para_quitar.clone());
                    este.pega = None;
                    cx.notify();
                }),
            ))
            .children(cambia)
    }

    /// Las que solo conoce el chat: las de un complemento o las de la cuenta. No están en un archivo que se pueda tocar.
    fn solo_viva(&self, n: usize, viva: &EnVivo, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let (como, mal) = dicha(viva);
        let de = match viva.de.as_str() {
            "claudeai" => t!("De tu cuenta de Claude"),
            "user" => t!("Tuya, para todo"),
            "project" | "local" => t!("De este proyecto"),
            "dynamic" | "plugin" => t!("De un complemento"),
            _ => t!("La trae Claude"),
        };
        let nombre = viva.nombre.clone();
        let otra = nombre.clone();
        let apagada = viva.como == Situacion::Apagada;
        div()
            .h_flex()
            .flex_none()
            .min_h(px(46.))
            .py(px(5.))
            .gap(px(10.))
            .px(px(8.))
            .border_b_1()
            .border_color(t.hebra())
            .child(punto(mal, viva.como == Situacion::Conectada, cx))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(nombre.clone()))
                    .child(tenue(de, cx).truncate()),
            )
            .child(
                div()
                    .max_w(px(240.))
                    .text_right()
                    .text_sm()
                    .text_color(if mal { t.grana() } else { t.lana_tenue() })
                    .child(como),
            )
            .when(mal, |fila| {
                fila.child(
                    gesto(("reconecta-viva", n), IconName::RotateCcw, t!("Volver a conectar {nombre}"))
                        .on_click(cx.listener(move |este, _, _, cx| este.pide(Pide::Reconecta(nombre.clone()), cx))),
                )
            })
            .child(
                Switch::new(("enciende-viva", n)).small().checked(!apagada).accessibility_label(otra.clone()).on_click(
                    cx.listener(move |este, si: &bool, _, cx| este.pide(Pide::Enciende(otra.clone(), *si), cx)),
                ),
            )
    }

    fn el_cuadro(&self, cx: &mut Context<Self>) -> Div {
        let este = cx.entity().downgrade();
        let ias = self.con.ias.clone();
        let elige = (ias.len() > 1).then(|| {
            let cuales = ias.iter().map(|ia| (ia.nombre().into(), *ia == self.para)).collect();
            let al_elegir = move |n: usize, _: &mut Window, cx: &mut App| {
                este.update(cx, |este, cx| {
                    este.para = ias[n];
                    este.pega = None;
                    cx.notify();
                })
                .ok();
            };
            div().flex().child(segmentos("para-quien", cuales, al_elegir, cx))
        });
        // Antes de guardar se dice dónde irá, y si lo va a ver más gente.
        let dice = match suyas::entiende(&self.que.read(cx).value()) {
            Err(None) => tenue(
                t!("Una orden que arranque el programa, o la dirección si está en internet. Una clave va delante: CLAVE=valor npx …"),
                cx,
            ),
            Err(Some(porque)) => tenue(porque, cx),
            Ok(llega) => match suyas::iria_a(self.para, self.con.donde, &self.con.sitios, &llega) {
                Err(pega) => fallo(pega.dicha().to_string(), cx),
                Ok(destino) => {
                    let ruta = self.con.sitios.en_corto(&destino.ruta);
                    let quien = if destino.se_comparte {
                        t!("Va con el proyecto: lo verá quien lo tenga.")
                    } else {
                        t!("Se queda en tu ordenador.")
                    };
                    tenue(t!("Se guardará en {ruta}. {quien}"), cx)
                }
            },
        };
        tarjeta(cx)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("Una conexión nueva, {}", self.con.hasta_donde())),
            )
            .children(elige)
            .child(Input::new(&self.nombre).small())
            .child(Input::new(&self.que).small())
            .child(dice)
            .children(suyas::pega_del_nombre(self.nombre.read(cx).value().trim()).map(|porque| fallo(porque, cx)))
            .child(
                div()
                    .h_flex()
                    .gap(px(6.))
                    .child(
                        Button::new("guarda-conexion")
                            .small()
                            .primary()
                            .label(t!("Añadirla"))
                            .on_click(cx.listener(|este, _, window, cx| este.guarda(window, cx))),
                    )
                    .child(Button::new("deja-conexion").small().ghost().label(t!("Dejarlo")).on_click(cx.listener(
                        |este, _, window, cx| {
                            este.pega = None;
                            este.cierra_el_cuadro(window, cx);
                        },
                    ))),
            )
    }
}

fn punto(mal: bool, conectada: bool, cx: &App) -> Div {
    let t = cx.t();
    let color = if mal {
        t.grana()
    } else if conectada {
        t.azul()
    } else {
        t.hebra_fuerte()
    };
    div().flex_none().size(px(7.)).rounded_full().bg(color)
}

impl Render for Vista {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(hay) = self.hay.clone() else { return div() };
        let vivas = self.en_vivo(cx);
        let viva_de = |una: &Conexion| vivas.iter().find(|viva| una.ia == Ia::Claude && viva.nombre == una.nombre);
        let mut grupos = vec![];
        let mut n = 0;
        for ia in self.con.ias.clone() {
            let mut filas: Vec<Div> = vec![];
            for una in hay.iter().filter(|una| una.ia == ia) {
                filas.push(self.una(n, una, viva_de(una), cx));
                n += 1;
            }
            if ia == Ia::Claude {
                for viva in vivas.iter().filter(|viva| !hay.iter().any(|una| una.ia == ia && una.nombre == viva.nombre))
                {
                    filas.push(self.solo_viva(n, viva, cx));
                    n += 1;
                }
            }
            if !filas.is_empty() {
                let apagarla =
                    ia == Ia::Claude && self.con.hay_proyecto && hay.iter().any(|una| una.ia == ia && una.se_apaga);
                let dice = apagarla.then(|| {
                    tenue(t!("Apagar una vale solo para este proyecto, hasta que la enciendas."), cx).px(px(8.)).pt(px(4.))
                });
                // Entrar es cosa del programa de Claude y de su navegador.
                let entrar =
                    vivas.iter().any(|viva| ia == Ia::Claude && viva.como == Situacion::PideEntrar).then(|| {
                        tenue(t!("Para entrar en una: en un terminal escribe claude y, cuando arranque, /mcp."), cx)
                            .px(px(8.))
                            .pt(px(4.))
                    });
                grupos.push(
                    div()
                        .v_flex()
                        .child(grupo(ia.nombre()).pl(px(8.)).pb(px(2.)))
                        .children(filas)
                        .children(entrar)
                        .children(dice),
                );
            }
        }
        let nada = (grupos.is_empty() && self.rotos.is_empty() && !self.anade).then(|| {
            tarjeta(cx)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(match self.con.donde {
                    Donde::ParaTodo => t!("No hay ninguna para todo"),
                    Donde::Proyecto => t!("Este proyecto no tiene ninguna"),
                }))
                .child(tenue(
                    t!("Con una, tu IA puede mirar tu calendario, una base de datos o lo que sepa hacer ese programa."),
                    cx,
                ))
        });
        let rotos: Vec<Div> = self
            .rotos
            .iter()
            .enumerate()
            .map(|(n, (ruta, porque))| {
                let suya = ruta.clone();
                div().h_flex().justify_between().gap(px(10.)).child(fallo(porque.clone(), cx).flex_1().min_w_0()).child(
                    Button::new(("roto", n))
                        .small()
                        .outline()
                        .label(t!("Abrir"))
                        .accessibility_label(t!("Abrir {}", nombre_de(ruta)))
                        .on_click(cx.listener(move |este, _, _, cx| este.con.abre(suya.clone(), cx))),
                )
            })
            .collect();
        let de_vivo = self.charla(cx).and_then(|charla| charla.read(cx).fallo_de_conexiones().map(str::to_string));
        let anade = if self.anade {
            self.el_cuadro(cx)
        } else {
            div().h_flex().child(
                Button::new("anade-conexion")
                    .small()
                    .ghost()
                    .icon(Icon::new(IconName::Plus))
                    .label(t!("Añadir una"))
                    .on_click(cx.listener(|este, _, window, cx| {
                        este.anade = true;
                        este.pega = None;
                        este.nombre.update(cx, |nombre, cx| nombre.focus(window, cx));
                        cx.notify();
                    })),
            )
        };
        let sin_chat = (self.con.ias.contains(&Ia::Claude)
            && self.charla(cx).is_none()
            && hay.iter().any(|una| una.ia == Ia::Claude))
        .then(|| {
            tenue(t!("Para ver si funcionan las de Claude, abre un chat suyo en este proyecto y vuelve."), cx).px(px(8.))
        });
        div()
            .v_flex()
            .gap(px(10.))
            .children(rotos)
            .children(nada)
            .children(grupos)
            .children(self.pega.clone().or(de_vivo).map(|porque| fallo(porque, cx)))
            .child(anade)
            .children(sin_chat)
    }
}
