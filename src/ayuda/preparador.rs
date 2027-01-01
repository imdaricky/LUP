// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Ordenar lo escrito antes de mandarlo, igual en un chat que al empezar uno. Se cambia ahí mismo, en el cuadro, y se
//! puede volver a lo de antes. Aquí no se manda nada.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::panel::{DE_UNA_PETICION, lo_que_gasta};
use super::peticion::{con_cual, no_se_puede};
use super::{Ayuda, prepara};
use crate::efectos::reluce;
use crate::escribir::ajuste;
use crate::guardado::Gusto;
use crate::historial::Dicho;
use crate::idioma::t;
use crate::motor::Capacidades;
use crate::piezas::boton;
use crate::tema::ConTintes as _;

/// Con menos palabras no hay nada que ordenar.
const PALABRAS: usize = 20;

type Modelo = (String, Option<String>);

pub enum AvisoPreparador {
    /// Ponerlo en el cuadro, si sigue estando lo mismo que se leyó.
    Usa { leido: String, texto: String },
    /// Pasar al modelo que propone.
    Con(Modelo),
    /// Dejarlo como estaba.
    Vuelve { texto: String, gusto: Option<Gusto> },
}

#[derive(Default)]
enum Como {
    #[default]
    Nada,
    EnElLo,
    NoPuede(String),
    /// Ya está en el cuadro. Lo que había antes, por si se quiere volver, y con qué modelo lo haría.
    Puesta { antes: String, gusto: Option<Gusto>, otro: Option<Modelo>, porque: String },
}

#[derive(Default)]
pub struct Preparador {
    como: Como,
    /// Los modelos entre los que elige.
    sabe: Arc<Capacidades>,
    /// Lo que se pidió antes ya no interesa.
    vez: u64,
}

impl EventEmitter<AvisoPreparador> for Preparador {}

/// Lo que hace falta para ordenarlo.
pub struct Borrador {
    pub escrito: String,
    pub antes: Vec<Dicho>,
    /// Vacío si se le va a mandar a varias a la vez: entonces no se propone modelo.
    pub sabe: Arc<Capacidades>,
    pub ya_va_con: Option<Modelo>,
}

/// Si no dice cuánto pensar, vale con que sea el mismo modelo.
fn ya_es_ese(propuesto: &Modelo, puesto: Option<&Modelo>) -> bool {
    puesto.is_some_and(|puesto| puesto.0 == propuesto.0 && (propuesto.1.is_none() || propuesto.1 == puesto.1))
}

fn hay_bastante(escrito: &str) -> bool {
    escrito.split_whitespace().nth(PALABRAS - 1).is_some()
}

impl Preparador {
    pub fn pide(&mut self, borrador: Borrador, cx: &mut Context<Self>) {
        let Borrador { escrito, antes, sabe, ya_va_con } = borrador;
        // Apagado es apagado, también con el teclado. Y con uno en marcha basta.
        if !Ayuda::puesta(cx).ordena || matches!(self.como, Como::EnElLo) {
            return;
        }
        self.vez += 1;
        self.sabe = sabe;
        cx.notify();
        if let Some(porque) = no_se_puede(&escrito) {
            self.como = Como::NoPuede(porque.into());
            return;
        }
        let quien = match Ayuda::quien(cx) {
            Ok(quien) => quien,
            Err(porque) => return self.como = Como::NoPuede(porque),
        };
        self.como = Como::EnElLo;
        let (vez, ayuda, sabe, leido) = (self.vez, Ayuda::puesta(cx), self.sabe.clone(), escrito.clone());
        let pide = cx.background_spawn(async move { prepara(&quien, &ayuda, &escrito, &antes, &sabe.modelos) });
        cx.spawn(async move |este, cx| {
            let traido = pide.await;
            este.update(cx, |este, cx| {
                // Aunque ya no interese, se ha gastado.
                Ayuda::cambia(cx, |ayuda| ayuda.apunta(&traido));
                if este.vez != vez {
                    return;
                }
                let no_vale = || Err(t!("No le ha salido nada que valga").to_string());
                match traido.and_then(|traido| traido.que.unwrap_or_else(no_vale)) {
                    Ok(propuesta) => {
                        let otro = propuesta.modelo.filter(|modelo| !ya_es_ese(modelo, ya_va_con.as_ref()));
                        este.como = Como::Puesta { antes: leido.clone(), gusto: None, otro, porque: propuesta.porque };
                        cx.emit(AvisoPreparador::Usa { leido, texto: propuesta.texto });
                    }
                    Err(porque) => {
                        este.como = Como::NoPuede(t!("{}. Lo tuyo sigue como estaba.", porque.trim_end_matches('.')));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Mientras se ordenaba se ha seguido escribiendo: eso no se pisa.
    pub fn ha_cambiado(&mut self, cx: &mut Context<Self>) {
        self.como = Como::NoPuede(t!("Has seguido escribiendo, así que no lo he tocado.").into());
        cx.notify();
    }

    /// Con qué modelo iba antes de pasar al que propone.
    pub fn ha_pasado_de(&mut self, antes: Gusto, cx: &mut Context<Self>) {
        if let Como::Puesta { gusto, otro, .. } = &mut self.como {
            (*gusto, *otro) = (Some(antes), None);
            cx.notify();
        }
    }

    /// Deja de enseñar nada. Devuelve si había algo que quitar.
    pub fn olvida(&mut self, cx: &mut Context<Self>) -> bool {
        self.vez += 1;
        let habia = !matches!(std::mem::take(&mut self.como), Como::Nada);
        if habia {
            cx.notify();
        }
        habia
    }

    /// Si está en ello o ya lo ha cambiado. Deshecho con el teclado ya es lo suyo; si además se pasó a otro modelo, hace
    /// falta con qué volver al de antes.
    pub fn ocupa(&self, escrito: &str) -> bool {
        match &self.como {
            Como::EnElLo => true,
            Como::Puesta { antes, gusto, .. } => gusto.is_some() || antes != escrito,
            Como::Nada | Como::NoPuede(_) => false,
        }
    }

    /// Lo que va con los demás ajustes, debajo de la línea: ordenarlo, cómo va y volver a lo de antes, siempre en el mismo
    /// sitio. `pide` es lo que hace al pulsarlo.
    pub fn botones(
        este: &Entity<Self>,
        escrito: &str,
        pide: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &App,
    ) -> Vec<AnyElement> {
        let suyo = este.read(cx);
        let avisa = |que: fn(&mut Self, &mut Context<Self>)| {
            let este = este.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| este.update(cx, que)
        };
        match &suyo.como {
            Como::EnElLo => {
                let deja = avisa(|este, cx| {
                    este.olvida(cx);
                });
                let en_ello = ajuste("deja-de-ordenar", true, cx).child(reluce(t!("Ordenando…").into(), cx)).tooltip(t!("Dejarlo (Esc)"));
                vec![en_ello.accessibility_label(t!("Ordenando. Dejarlo")).on_click(deja).into_any_element()]
            }
            Como::Puesta { otro, porque, .. } if suyo.ocupa(escrito) => {
                let vuelve = ajuste("vuelve-a-lo-mio", true, cx).label(t!("Volver a lo mío")).tooltip(t!("Dejarlo como lo habías escrito"));
                let vuelve = vuelve.on_click(avisa(|este, cx| {
                    if let Como::Puesta { antes, gusto, .. } = std::mem::take(&mut este.como) {
                        cx.emit(AvisoPreparador::Vuelve { texto: antes, gusto });
                    }
                    cx.notify();
                }));
                let pasa = otro.as_ref().map(|modelo| {
                    let nombre = t!("Pasar a {}", con_cual(modelo, &suyo.sabe));
                    let boton = ajuste("con-el-que-propone", false, cx).label(nombre);
                    let boton = if porque.is_empty() { boton } else { boton.tooltip(porque.clone()) };
                    boton.on_click(avisa(|este, cx| {
                        if let Como::Puesta { otro: Some(otro), .. } = &este.como {
                            cx.emit(AvisoPreparador::Con(otro.clone()));
                        }
                    }))
                });
                [Some(vuelve), pasa].into_iter().flatten().map(IntoElement::into_any_element).collect()
            }
            Como::Nada | Como::NoPuede(_) | Como::Puesta { .. } => {
                let ayuda = Ayuda::puesta(cx);
                if !ayuda.ordena || !hay_bastante(escrito) || !Ayuda::se_puede(cx) {
                    return vec![];
                }
                let gasta = lo_que_gasta(&ayuda, DE_UNA_PETICION);
                let explica = t!("Lo mismo, más claro, sin mandarlo (Ctrl E). Lo lee {}: unas {gasta}", ayuda.de_quien());
                vec![ajuste("ordena-la-peticion", false, cx).label(t!("Ordenar")).tooltip(explica).on_click(pide).into_any_element()]
            }
        }
    }

    /// Por qué no ha podido, encima del cuadro.
    pub fn no_ha_podido(este: &Entity<Self>, cx: &App) -> Option<impl IntoElement + use<>> {
        let Como::NoPuede(porque) = &este.read(cx).como else { return None };
        let suyo = este.clone();
        let cierra = boton("cierra-lo-de-ordenar", IconName::X, t!("Cerrar (Esc)")).xsmall().on_click(move |_, _, cx| {
            suyo.update(cx, |este, cx| {
                este.olvida(cx);
            });
        });
        let fila = div().h_flex().w_full().gap_2().py_1().text_sm().text_color(cx.t().lana_tenue());
        Some(fila.child(div().min_w_0().child(porque.clone())).child(cierra))
    }
}

#[cfg(test)]
mod pruebas {
    use super::{PALABRAS, hay_bastante, ya_es_ese};

    #[test]
    fn el_que_ya_esta_puesto_no_es_un_cambio() {
        let con = |modelo: &str, nivel: Option<&str>| (modelo.to_string(), nivel.map(String::from));
        let puesto = con("opus", Some("high"));
        assert!(ya_es_ese(&con("opus", None), Some(&puesto)) && ya_es_ese(&puesto, Some(&puesto)));
        assert!(!ya_es_ese(&con("opus", Some("low")), Some(&puesto)) && !ya_es_ese(&con("haiku", None), Some(&puesto)));
        assert!(!ya_es_ese(&puesto, None));
    }

    #[test]
    fn el_boton_sale_con_veinte_palabras() {
        assert!(hay_bastante(&"pan ".repeat(PALABRAS)) && !hay_bastante(&"pan ".repeat(PALABRAS - 1)) && !hay_bastante(""));
    }
}
