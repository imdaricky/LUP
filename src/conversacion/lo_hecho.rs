// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se encuentra la persona al volver: cómo ha acabado el encargo, a qué se le dijo que no, y dejar la carpeta
//! como estaba antes de irse.

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use super::sola::{boton_de_linea, linea};
use super::{AvisoHilo, Conversacion};
use crate::guardado;
use crate::idioma::t;
use crate::motor::herramienta::a_la_vista;
use crate::piezas::duracion;
use crate::puntos::{Mirado, Puntos};
use crate::solo::encargo::{Encargo, Fin};
use crate::solo::vuelta::{self, Plan};
use crate::tema::ConTintes as _;
use crate::volver::copia::{self, Copia};

/// El encargo ya acabado, hasta que la persona lo ha visto.
pub(super) struct Acabado {
    encargo: Encargo,
    fin: Fin,
    /// Los segundos que ha durado. Si Lup se ha cerrado entre medias, no se sabe.
    tardo: Option<u64>,
    vuelta: Vuelta,
    /// Se ven las cosas a las que se ha dicho que no.
    con_los_noes: bool,
}

/// Dejar la carpeta como estaba, paso a paso.
enum Vuelta {
    Mirando,
    Puede(Mirado, Plan),
    /// Ya se ha dicho qué volvería: falta que diga que sí.
    Seguro(Mirado, Plan),
    Hecha(Copia),
    /// Por qué no se puede, o cómo ha quedado.
    Ya(String),
    /// No ha cambiado nada.
    Nada,
}

impl Acabado {
    pub fn nuevo(encargo: Encargo, fin: Fin, tardo: Option<u64>) -> Self {
        Self { encargo, fin, tardo, vuelta: Vuelta::Mirando, con_los_noes: false }
    }

    pub fn para_guardar(&self) -> (Encargo, Fin) {
        (self.encargo.clone(), self.fin.clone())
    }
}

impl Conversacion {
    pub(super) fn mira_si_puede_volver(&mut self, cx: &mut Context<Self>) {
        let Some(acabado) = &self.sola.acabado else { return };
        let (suyo, carpeta, punto) = (self.su_punto(), self.hilo.proyecto.clone(), acabado.encargo.punto.clone());
        let espera = Puntos::mira(suyo, &carpeta, &punto, cx);
        cx.spawn(async move |este, cx| {
            let mirado = espera.recv().await.unwrap_or_else(|_| Err(t!("No se guardó cómo estaban los archivos.").into()));
            este.update(cx, |este, cx| {
                let Some(acabado) = este.sola.acabado.as_mut().filter(|acabado| acabado.encargo.punto == punto) else { return };
                acabado.vuelta = match mirado {
                    Ok(mirado) => {
                        let plan = Plan::de(&mirado);
                        if plan.vuelven.is_empty() { Vuelta::Nada } else { Vuelta::Puede(mirado, plan) }
                    }
                    Err(porque) => Vuelta::Ya(porque),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn vuelve_a_como_estaba(&mut self, cx: &mut Context<Self>) {
        let id = self.hilo.id;
        let Some(acabado) = &mut self.sola.acabado else { return };
        let Vuelta::Seguro(mirado, plan) = std::mem::replace(&mut acabado.vuelta, Vuelta::Mirando) else { return };
        let vueltos = plan.vuelven.clone();
        let vuelve = cx.background_spawn(async move {
            vuelta::vuelve(&mirado, &plan, copia::sitio_para(&guardado::sitio(), id))
        });
        cx.spawn(async move |este, cx| {
            let hecho = vuelve.await;
            este.update(cx, |este, cx| {
                if hecho.is_ok() {
                    este.hilo.mudado = Some(t!(
                        "La persona ha dejado estos archivos como estaban antes de tu último encargo: {}. Si los vuelves a \
                         necesitar, léelos otra vez.",
                        en_corto(&vueltos, 30)
                    ));
                    cx.emit(AvisoHilo::Cambia);
                }
                if let Some(acabado) = &mut este.sola.acabado {
                    acabado.vuelta = hecho.map_or_else(Vuelta::Ya, Vuelta::Hecha);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn deshace_lo_vuelto(&mut self, cx: &mut Context<Self>) {
        let Some(acabado) = &mut self.sola.acabado else { return };
        let Vuelta::Hecha(copia) = std::mem::replace(&mut acabado.vuelta, Vuelta::Mirando) else { return };
        let deshecho = copia.deshace();
        if deshecho.tocados.is_empty() && deshecho.no.is_empty() {
            self.hilo.mudado = None;
            cx.emit(AvisoHilo::Cambia);
            self.mira_si_puede_volver(cx);
        } else {
            let quedan = deshecho.tocados.len() + deshecho.no.len();
            acabado.vuelta = Vuelta::Ya(t!("Han vuelto {} archivos. {quedan} se quedan: han cambiado desde entonces.", deshecho.hechos.len()));
        }
        cx.notify();
    }

    pub(super) fn linea_de_lo_hecho(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let Some(acabado) = &self.sola.acabado else { return div().into_any_element() };
        let pon = |vuelta: fn(Mirado, Plan) -> Vuelta| {
            cx.listener(move |este, _: &ClickEvent, _, cx| {
                let Some(acabado) = &mut este.sola.acabado else { return };
                acabado.vuelta = match std::mem::replace(&mut acabado.vuelta, Vuelta::Nada) {
                    Vuelta::Puede(mirado, plan) | Vuelta::Seguro(mirado, plan) => vuelta(mirado, plan),
                    otra => otra,
                };
                cx.notify();
            })
        };
        let vale = boton_de_linea("visto", t!("Vale")).on_click(cx.listener(|este, _, _, cx| {
            este.sola.acabado = None;
            este.apunta_si_esta_a_medias(cx);
            cx.notify();
        }));
        if let Vuelta::Seguro(_, plan) = &acabado.vuelta {
            let dicho = div().child(lo_que_vuelve(plan)).children(lo_que_se_queda(plan).map(|dicho| div().text_color(t.lana_tenue()).child(dicho)));
            let si = boton_de_linea("vuelve-si", t!("Dejarlo como estaba")).on_click(cx.listener(|este, _, _, cx| este.vuelve_a_como_estaba(cx)));
            return linea(IconName::Undo2, dicho, [si, boton_de_linea("vuelve-no", t!("No")).on_click(pon(Vuelta::Puede))], cx).into_any_element();
        }
        let mut cuenta: Vec<String> = acabado.tardo.map(duracion).into_iter().collect();
        if acabado.encargo.vueltas > 0 {
            cuenta.push(t!("{} vueltas", acabado.encargo.vueltas + 1));
        }
        let mut botones = vec![];
        match &acabado.vuelta {
            Vuelta::Puede(_, plan) => {
                let cuantos = plan.vuelven.len();
                cuenta.push(if cuantos == 1 { t!("un archivo cambiado").into() } else { t!("{cuantos} archivos cambiados") });
                botones.push(boton_de_linea("vuelve", t!("Volver a como estaba")).on_click(pon(Vuelta::Seguro)));
            }
            Vuelta::Hecha(_) => {
                botones.push(boton_de_linea("deshaz", t!("Deshacer")).on_click(cx.listener(|este, _, _, cx| este.deshace_lo_vuelto(cx))));
            }
            Vuelta::Nada => cuenta.push(t!("ningún archivo cambiado").into()),
            Vuelta::Mirando | Vuelta::Ya(_) | Vuelta::Seguro(..) => {}
        }
        let negados = &acabado.encargo.negados;
        if !negados.is_empty() {
            let dice = if negados.len() == 1 { t!("Un no").to_string() } else { t!("{} noes", negados.len()) };
            botones.push(
                boton_de_linea("noes", dice)
                    .tooltip(t!("Lo que ha querido hacer y no se le ha dejado"))
                    .aria_expanded(acabado.con_los_noes)
                    .on_click(cx.listener(|este, _, _, cx| {
                        if let Some(acabado) = &mut este.sola.acabado {
                            acabado.con_los_noes = !acabado.con_los_noes;
                            cx.notify();
                        }
                    })),
            );
        }
        botones.push(vale);
        let titular = match &acabado.vuelta {
            Vuelta::Hecha(_) => t!("La carpeta está como antes de irte.").to_string(),
            Vuelta::Ya(dicho) => format!("{} {dicho}", acabado.fin.dicho()),
            _ => acabado.fin.dicho(),
        };
        let uno = |(que, porque): &(String, String)| div().truncate().child(format!("{que}: {porque}"));
        let noes = acabado.con_los_noes.then(|| div().v_flex().text_color(t.lana_tenue()).children(negados.iter().map(uno)));
        let dicho = div()
            .v_flex()
            .child(titular)
            .child(div().text_color(t.lana_tenue()).child(cuenta.join(", ")))
            .children(noes);
        linea(if acabado.fin == Fin::Cumplido { IconName::Check } else { IconName::Moon }, dicho, botones, cx).into_any_element()
    }

    /// Lo que se quedó sin ver cuando se cerró Lup.
    pub(super) fn repone_lo_hecho(&mut self, encargo: Encargo, fin: Fin, cx: &mut Context<Self>) {
        self.sola.acabado = Some(Acabado::nuevo(encargo, fin, None));
        self.mira_si_puede_volver(cx);
    }
}

/// «a.rs, b.rs y 3 más».
fn en_corto(rutas: &[String], caben: usize) -> String {
    let dichas = rutas.iter().take(caben).map(|ruta| a_la_vista(ruta)).collect::<Vec<_>>().join(", ");
    match rutas.len().saturating_sub(caben) {
        0 => dichas,
        otros => t!("{dichas} y {otros} más"),
    }
}

fn lo_que_vuelve(plan: &Plan) -> String {
    match plan.vuelven.as_slice() {
        [uno] => t!("{} vuelve a como estaba antes de irte.", a_la_vista(uno)),
        varios => t!("{} archivos vuelven a como estaban antes de irte: {}.", varios.len(), en_corto(varios, 4)),
    }
}

fn lo_que_se_queda(plan: &Plan) -> Option<String> {
    match plan.se_quedan.as_slice() {
        [] => None,
        [uno] => Some(t!("{} se queda como está: lo ha cambiado alguien más, o no cabía guardarlo.", a_la_vista(uno))),
        varios => Some(t!("Se quedan como están {}: los ha cambiado alguien más, o no cabía guardarlos.", en_corto(varios, 4))),
    }
}

#[cfg(test)]
mod pruebas {
    use super::en_corto;

    #[test]
    fn de_muchos_archivos_se_nombran_unos_pocos() {
        let rutas = ["a", "b", "c"].map(String::from);
        assert_eq!((en_corto(&rutas, 2), en_corto(&rutas, 3)), ("a, b y 1 más".into(), "a, b, c".into()));
    }
}
