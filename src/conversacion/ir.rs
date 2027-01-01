// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Llegar a un mensaje que se ha encontrado buscando, aunque quede muy arriba, y que se note cuál es.

use std::time::{Duration, Instant};

use gpui_kit::*;

use super::{AvisoHilo, Conversacion};
use crate::charla::{Charla, Pieza};
use crate::dicho::{Sitio, limpio};
use crate::efectos;
use crate::historial;
use crate::ias::Ia;
use crate::tema::ConTintes as _;
use crate::volver::antes::Arriba;

const HUECO: &str = "Aquí falta un trozo: esta conversación es muy larga y no se trae entera. Lo de abajo es el final.";
/// Los segundos que se nota.
const SE_NOTA: f32 = 2.6;

#[derive(Default)]
pub(super) struct Ida {
    /// A dónde hay que ir en cuanto se haya traído lo de antes.
    pendiente: Option<Sitio>,
    /// Ya se ha vuelto a leer el archivo para dar con él.
    releida: bool,
    /// En qué byte de su archivo empieza lo que se trajo del final.
    pub desde: u64,
    /// Cuántas piezas hay delante que no son de ahí: las traídas de más arriba, con un hueco en medio, o las de la
    /// conversación de antes de empezar de nuevo.
    pub delante: usize,
    /// Lo que hay por encima de lo primero que se ve y aún no se ha traído, y si se está en ello.
    pub arriba: Option<Arriba>,
    pub subiendo: bool,
    encontrado: Option<Encontrado>,
}

struct Encontrado {
    ix: usize,
    desde: Instant,
    /// Por dónde sale lo buscado, de 0 a 1, hasta que se sabe lo que mide el mensaje.
    parte: Option<f32>,
    _se_apaga: Task<()>,
}

/// Lo que se ha traído de más arriba, y cuál de sus piezas es el mensaje.
struct DeArriba {
    piezas: Vec<Pieza>,
    ix: usize,
    /// Desde qué byte, y si llega hasta lo que ya había.
    desde: u64,
    unido: bool,
}

fn es(pieza: &Pieza, sitio: &Sitio) -> bool {
    match pieza {
        Pieza::Persona { texto, .. } => sitio.es_tuyo && *limpio(texto) == *sitio.texto,
        Pieza::Respuesta { texto, .. } => !sitio.es_tuyo && *limpio(texto) == *sitio.texto,
        _ => false,
    }
}

/// Qué pieza es. De los que dicen lo mismo, el que tiene detrás tantos como se contaron en el archivo.
fn donde_esta(piezas: &[Pieza], sitio: &Sitio) -> Option<usize> {
    piezas.iter().enumerate().rev().filter(|(_, pieza)| es(pieza, sitio)).nth(sitio.iguales).map(|(ix, _)| ix)
}

fn trae(ruta: &std::path::Path, byte: u64, tope: u64, sitio: &Sitio) -> Option<DeArriba> {
    let (antes, despues, hasta) = historial::alrededor(ruta, byte, tope)?;
    let mut charla = Charla::default();
    charla.sigue_con(antes.pasado);
    let primera = charla.piezas.len();
    charla.sigue_con(despues.pasado);
    charla.cierra();
    let ix = primera + charla.piezas[primera..].iter().position(|pieza| es(pieza, sitio))?;
    let unido = hasta == tope;
    if !unido {
        charla.piezas.push(Pieza::Aviso(HUECO.into()));
    }
    Some(DeArriba { piezas: charla.piezas, ix, desde: antes.desde, unido })
}

impl Conversacion {
    /// Va hasta ese mensaje. Si es de una parte que no está en la pantalla, la trae.
    pub fn ve_a(&mut self, sitio: Sitio, cx: &mut Context<Self>) {
        self.a_lo_hablado(cx);
        if self.cargando {
            self.ida.pendiente = Some(sitio);
            return;
        }
        if let Some(byte) = sitio.byte.filter(|byte| *byte < self.ida.desde) {
            return self.trae_de_arriba(byte, sitio, cx);
        }
        if let Some(ix) = donde_esta(&self.charla.piezas[self.ida.delante..], &sitio) {
            self.ida.releida = false;
            self.ensena(self.ida.delante + ix, sitio.parte, cx);
        } else if sitio.byte.is_some() && self.motor.is_none() && !self.ida.releida {
            // Se ha seguido hablando en otro programa desde que se trajo: se lee otra vez.
            self.charla = Charla::default();
            self.abiertas.clear();
            self.ida = Ida { pendiente: Some(sitio), releida: true, ..Ida::default() };
            self.trae_lo_de_antes(cx);
        } else {
            self.ida.releida = false;
            cx.emit(AvisoHilo::NoSale);
        }
    }

    /// Ya está en la pantalla lo que se trajo del final de su archivo, que empieza en ese byte.
    pub(super) fn ha_llegado_lo_de_antes(&mut self, desde: u64, delante: usize, cx: &mut Context<Self>) {
        (self.ida.desde, self.ida.delante) = (desde, delante);
        if let Some(sitio) = self.ida.pendiente.take() {
            self.ve_a(sitio, cx);
        }
    }

    /// Ha empezado de nuevo: lo que venga va a otro archivo, y lo que hay en la pantalla es del de antes.
    pub(super) fn empieza_otro_archivo(&mut self) {
        if self.hilo.ia == Ia::Claude {
            (self.ida.desde, self.ida.delante) = (0, self.charla.piezas.len());
        }
    }

    fn trae_de_arriba(&mut self, byte: u64, sitio: Sitio, cx: &mut Context<Self>) {
        self.ida.releida = false;
        let (proyecto, sesion) = (self.hilo.proyecto.clone(), self.hilo.sesion.clone().unwrap_or_default());
        let (tope, parte) = (self.ida.desde, sitio.parte);
        let lee = cx.background_spawn(async move {
            trae(&historial::archivo_de(&proyecto, &sesion)?, byte, tope, &sitio)
        });
        cx.spawn(async move |este, cx| {
            let traido = lee.await;
            este.update(cx, |este, cx| {
                let Some(traido) = traido else { return cx.emit(AvisoHilo::NoSale) };
                este.pon_delante(traido.piezas, cx);
                if traido.unido {
                    (este.ida.desde, este.ida.delante) = (traido.desde, 0);
                }
                let sesion = este.hilo.sesion.as_deref().unwrap_or_default();
                este.ida.arriba = Arriba::de(&este.hilo.antes, sesion, traido.desde);
                este.ensena(traido.ix, parte, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Pone esas piezas por delante de las del final, en lugar de las que se hubieran traído para otro mensaje.
    fn pon_delante(&mut self, piezas: Vec<Pieza>, cx: &mut Context<Self>) {
        let (quita, pone) = (std::mem::replace(&mut self.ida.delante, piezas.len()), piezas.len());
        self.charla.piezas.splice(..quita, piezas);
        self.textos.clear();
        self.se_corren(quita, pone, cx);
        self.lista.update(cx, |lista, cx| {
            lista.splice(0..quita, pone, cx);
        });
    }

    /// Lo que se sabe de cada mensaje por su número, cuando los primeros `quita` se cambian por otros `pone`.
    pub(super) fn se_corren(&mut self, quita: usize, pone: usize, cx: &mut Context<Self>) {
        self.abiertas = self.abiertas.iter().filter_map(|ix| Some(ix.checked_sub(quita)? + pone)).collect();
        self.marcado.se_corren(quita, pone, cx);
    }

    fn ensena(&mut self, ix: usize, parte: f32, cx: &mut Context<Self>) {
        // Lo que se busca puede estar en lo plegado de un mensaje largo.
        if matches!(self.charla.piezas[ix], Pieza::Persona { .. }) && self.abiertas.insert(ix) {
            self.lista.update(cx, |lista, cx| {
                lista.remeasure_items(ix..ix + 1, cx);
            });
        }
        self.lista.update(cx, |lista, cx| {
            lista.scroll_to_item(ix, cx);
        });
        let se_apaga = cx.spawn(async move |este, cx| {
            cx.background_executor().timer(Duration::from_secs_f32(SE_NOTA)).await;
            este.update(cx, |este, cx| {
                este.ida.encontrado = None;
                cx.notify();
            })
            .ok();
        });
        self.ida.encontrado = Some(Encontrado { ix, desde: Instant::now(), parte: Some(parte), _se_apaga: se_apaga });
        cx.notify();
    }

    /// Si el mensaje no cabe en la pantalla, baja hasta donde sale lo buscado.
    fn baja_hasta_lo_buscado(&mut self, alto: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        let Some(encontrado) = &mut self.ida.encontrado else { return };
        let (Some(parte), Some(hueco), ix) = (encontrado.parte.take(), self.hueco, encontrado.ix) else { return };
        let baja = alto * parte - hueco.size.height * 0.3;
        if baja > px(0.) {
            cx.on_next_frame(window, move |este, _, cx| {
                este.lista.update(cx, |lista, cx| {
                    lista.scroll_to_offset(ListOffset { item_ix: ix, offset_in_item: baja }, cx);
                });
            });
        }
    }

    /// La luz del mensaje encontrado: le da la vuelta y se apaga. Sin movimiento, se queda encendida un momento.
    pub(super) fn luz_de(
        &self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let encontrado = self.ida.encontrado.as_ref().filter(|encontrado| encontrado.ix == ix && self.se_ve_lo_hablado())?;
        if self.marcado.leyendo() {
            return None;
        }
        let t = cx.t();
        let queda = if cx.reduce_motion() {
            1.
        } else {
            window.request_animation_frame();
            1. - efectos::suave((encontrado.desde.elapsed().as_secs_f32() / SE_NOTA - 0.55) / 0.45)
        };
        // Lo que dice la persona ya va en una caja; a lo de la IA se le hace sitio alrededor.
        let suya = matches!(self.charla.piezas.get(ix), Some(Pieza::Persona { .. }));
        let (al_lado, encima) = if suya { (px(0.), px(0.)) } else { (px(-10.), px(-8.)) };
        let este = cx.entity().downgrade();
        let mide = move |zona: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            este.update(cx, |este, cx| este.baja_hasta_lo_buscado(zona.size.height, window, cx)).ok();
        };
        Some(
            div()
                .absolute()
                .left(al_lado)
                .right(al_lado)
                .top(encima)
                .bottom(encima)
                .rounded(crate::tema::esquina(11.))
                .border_1()
                .border_color(t.azul_letra().opacity(0.6 * queda))
                .bg(t.azul().opacity(0.12 * queda))
                .child(canvas(mide, |_, _, _, _| {}).absolute().size_full())
                .children(efectos::vuelta(Some(encontrado.desde), crate::tema::esquina(11.).into(), t.azul_letra(), window, cx)),
        )
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::{HUECO, donde_esta, trae};
    use crate::charla::Pieza;
    use crate::dicho::Sitio;

    fn persona(texto: &str) -> Pieza {
        Pieza::Persona { texto: texto.into(), imagenes: 0, cuando: None, numero: None }
    }

    fn respuesta(texto: &str) -> Pieza {
        Pieza::Respuesta { texto: texto.into(), acabada: true }
    }

    fn sitio(es_tuyo: bool, texto: &str, iguales: usize) -> Sitio {
        Sitio { es_tuyo, texto: texto.into(), byte: None, iguales, parte: 0. }
    }

    #[test]
    fn de_los_que_dicen_lo_mismo_se_va_al_que_es() {
        let piezas = [persona("vale"), respuesta("**Hecho**\nya"), persona("vale"), respuesta("vale"), persona("vale")];
        assert_eq!(donde_esta(&piezas, &sitio(true, "vale", 0)), Some(4));
        assert_eq!(donde_esta(&piezas, &sitio(true, "vale", 1)), Some(2));
        assert_eq!(donde_esta(&piezas, &sitio(true, "vale", 2)), Some(0));
        assert_eq!(donde_esta(&piezas, &sitio(true, "vale", 3)), None);
        assert_eq!(donde_esta(&piezas, &sitio(false, "Hecho ya", 0)), Some(1));
    }

    #[test]
    fn lo_de_mas_arriba_se_trae_con_lo_que_lo_rodea() {
        let ruta = std::env::temp_dir().join(format!("lup-arriba-{}.jsonl", std::process::id()));
        let dice = |texto: &str| format!("{}\n", json!({"type": "user", "message": {"content": texto}}));
        let lineas = ["uno", "vale", "dos", "vale", "el final"].map(dice);
        std::fs::write(&ruta, lineas.concat()).unwrap();
        let byte = |cual: usize| lineas[..cual].iter().map(|linea| linea.len() as u64).sum::<u64>();
        // En la pantalla está el final. El trozo llega hasta él: no hay hueco, y es el «vale» que se pide.
        let traido = trae(&ruta, byte(1), byte(4), &sitio(true, "vale", 1)).unwrap();
        assert_eq!((traido.ix, traido.desde, traido.unido), (1, 0, true));
        assert_eq!(traido.piezas, ["uno", "vale", "dos", "vale"].map(persona));
        // Si el archivo ya no dice eso, no se va a ningún sitio.
        assert!(trae(&ruta, byte(4), byte(5), &sitio(true, "vale", 0)).is_none());
        // Con mucho en medio, se avisa de que falta un trozo.
        let relleno = format!("{}\n", json!({"type": "api-request-blob", "nada": "x".repeat(4 * 1024 * 1024)}));
        std::fs::write(&ruta, format!("{}{relleno}{}", dice("arriba"), dice("abajo"))).unwrap();
        let tope = (dice("arriba").len() + relleno.len()) as u64;
        let traido = trae(&ruta, 0, tope, &sitio(true, "arriba", 0)).unwrap();
        assert_eq!((traido.ix, traido.unido), (0, false));
        assert_eq!(traido.piezas, [persona("arriba"), Pieza::Aviso(HUECO.into())]);
        std::fs::remove_file(ruta).ok();
    }
}
