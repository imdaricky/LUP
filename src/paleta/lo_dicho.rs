// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El grupo «En lo que se dijo» del buscador: busca por detrás y enseña lo que va saliendo.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::command::{CommandGroup, CommandItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Paleta;
use crate::dicho::{self, Fuente, Hallazgo, Leido, Rastreo, Trozo, Va};
use crate::efectos::EN_CALMA;
use crate::flotante::llano;
use crate::guardado::HiloGuardado;
use crate::hilo::{Estado, glifo_quieto};
use crate::idioma::t;
use crate::piezas::{es_ahora, es_ayer, hace};
use crate::tema::{ConTintes as _, Tintes};

/// Los que se enseñan. Con más ya no se busca, se rebusca: vale más añadir otra palabra.
const CABEN: usize = 40;

/// En qué conversaciones se busca y qué ha salido.
pub struct LoDicho {
    leido: Arc<Leido>,
    hilos: Vec<(HiloGuardado, Estado)>,
    proyectos: Vec<PathBuf>,
    /// Los archivos de esas conversaciones. Se miran una vez, al empezar a buscar.
    fuentes: Arc<OnceLock<Arc<Vec<Fuente>>>>,
    pub(super) hallados: Vec<Rc<Hallazgo>>,
    va: Option<Va>,
    busca: Task<()>,
}

impl LoDicho {
    pub fn en(leido: Arc<Leido>, hilos: Vec<(HiloGuardado, Estado)>, proyectos: Vec<PathBuf>) -> Self {
        let (fuentes, busca) = (Arc::default(), Task::ready(()));
        Self { leido, hilos, proyectos, fuentes, hallados: vec![], va: None, busca }
    }

    fn para(&mut self) {
        (self.busca, self.va) = (Task::ready(()), None);
        self.hallados.clear();
    }

    pub(super) fn grupo(&self) -> Option<CommandGroup> {
        let grupo = CommandGroup::new().label(t!("En lo que se dijo"));
        (!self.hallados.is_empty()).then(|| grupo.items(self.hallados.iter().map(renglon)))
    }

    /// Aún no se sabe si sale en alguna parte.
    pub(super) fn sigue_mirando(&self) -> bool {
        matches!(self.va, Some(Va::Por { .. }))
    }

    /// Lo que se dice debajo de la lista, si hay que decir algo. `solo`: arriba no ha salido nada.
    pub(super) fn al_pie(&self, solo: bool, cx: &App) -> Option<AnyElement> {
        let va = self.va?;
        let (t, dice) = (cx.t(), dice(va, self.hallados.is_empty() && !solo)?);
        let parte = if let Va::Por { parte, .. } = va { parte } else { 0. };
        // Con la lista vacía, el pie sube al hueco que deja, y la hebra es la del cuadro de escribir.
        let esperando = solo && self.hallados.is_empty() && self.sigue_mirando();
        // La hebra que separa el pie se va encendiendo según lo que lleva leído.
        let hebra = div().relative().h(px(1.)).w_full().when(!esperando, |hebra| hebra.bg(t.hebra()));
        let luz = div().absolute().left_0().top_0().h(px(2.)).w(relative(parte)).bg(t.azul());
        Some(
            div()
                .v_flex()
                .flex_none()
                .when(esperando, |pie| pie.mt(rems(-0.5)))
                .child(hebra.when(parte > 0., |hebra| hebra.child(luz)))
                .child(div().px_3().py_2().text_sm().text_color(t.lana_tenue()).child(dice))
                .into_any_element(),
        )
    }
}

/// `no_sale`: en la lista hay otras cosas, y ninguna es de lo que se dijo.
fn dice(va: Va, no_sale: bool) -> Option<String> {
    match va {
        Va::Por { cuando, .. } => Some(t!("Buscando en lo que se dijo {}", por_donde_va(&hace(cuando)))),
        Va::Fin { hay_mas: true, .. } => Some(t!("Sale en más sitios. Añade una palabra y saldrán menos.").into()),
        Va::Fin { sin_leer: 1, .. } => Some(t!("Hay una conversación que no se ha dejado leer.").into()),
        Va::Fin { sin_leer: 2.., .. } => Some(t!("Hay conversaciones que no se han dejado leer.").into()),
        Va::Fin { .. } => no_sale.then(|| t!("En lo que se dijo no sale.").into()),
    }
}

fn por_donde_va(hace: &str) -> String {
    match hace {
        ya if es_ahora(ya) => t!("hace un momento").into(),
        ayer if es_ayer(ayer) => hace.into(),
        _ => t!("hace {hace}"),
    }
}

impl Paleta {
    /// Lo que se estuviera buscando se corta aquí: lo leído hasta ahora no se pierde.
    pub(super) fn busca_en_lo_dicho(&mut self, pide: &str, cx: &mut Context<Self>) {
        let palabras = dicho::palabras(pide);
        if self.solo_archivos || palabras.is_empty() {
            return self.dicho.para();
        }
        // Lo que ya salía y sigue valiendo se queda mientras llega lo nuevo: si no, parpadea a cada letra.
        let valen = self.dicho.hallados.iter().filter_map(|hallado| sigue_valiendo(hallado, &palabras));
        self.dicho.hallados = valen.collect();

        let (avisa, llega) = smol::channel::unbounded();
        let (leido, fuentes) = (self.dicho.leido.clone(), self.dicho.fuentes.clone());
        let (hilos, proyectos) = (self.dicho.hilos.clone(), self.dicho.proyectos.clone());
        let lee = cx.background_spawn(async move {
            let fuentes = fuentes.get_or_init(|| Arc::new(dicho::fuentes(hilos, &proyectos))).clone();
            let mut rastreo = Rastreo::nuevo(leido, fuentes, palabras, CABEN);
            loop {
                let (hallados, va) = rastreo.sigue();
                let sigue = matches!(va, Va::Por { .. });
                if avisa.send((hallados, va)).await.is_err() || !sigue {
                    return;
                }
                smol::future::yield_now().await;
            }
        });
        self.dicho.busca = cx.spawn(async move |este, cx| {
            // Si esta se corta, la de leer también.
            let _lee = lee;
            let mut de_antes = true;
            while let Ok((mut hallados, mut va)) = llega.recv().await {
                while let Ok((mas, despues)) = llega.try_recv() {
                    hallados.extend(mas);
                    va = despues;
                }
                let sigue = este.update(cx, |este, cx| {
                    if de_antes && (!hallados.is_empty() || matches!(va, Va::Fin { .. })) {
                        este.dicho.hallados.clear();
                        de_antes = false;
                    }
                    // Siempre por debajo: lo que ya está elegido no se mueve de donde estaba.
                    este.dicho.hallados.extend(hallados.into_iter().map(Rc::new));
                    este.dicho.va = Some(va);
                    cx.notify();
                });
                if sigue.is_err() {
                    return;
                }
                cx.background_executor().timer(EN_CALMA).await;
            }
        });
    }
}

fn sigue_valiendo(hallado: &Rc<Hallazgo>, palabras: &[String]) -> Option<Rc<Hallazgo>> {
    let texto = &hallado.sitio.texto;
    let llano = llano(texto);
    let vale = palabras.iter().all(|palabra| llano.contains(palabra.as_str()));
    vale.then(|| Rc::new(Hallazgo { trozo: Trozo::de(texto, &llano, palabras), ..(**hallado).clone() }))
}

fn renglon(hallado: &Rc<Hallazgo>) -> CommandItem {
    let hallado = hallado.clone();
    let quien = if hallado.sitio.es_tuyo { t!("Tú") } else { hallado.fuente.ia.nombre() };
    let nombre = format!("{}. {quien}: {}", hallado.fuente.titulo, hallado.trozo.texto);
    CommandItem::new().label(nombre).child(move |_, cx| {
        let t = cx.t();
        let estado = hallado.fuente.estado;
        let glifo = glifo_quieto(estado, estado.color(&t));
        let glifo = div().h_flex().justify_center().w(px(22.)).flex_none().child(glifo);
        let hilo = div().flex_1().min_w_0().truncate().child(hallado.fuente.titulo.clone());
        let cuando = div().flex_none().text_color(t.lana_tenue()).child(hace(hallado.cuando));
        let dicho = div().flex_1().min_w_0().truncate().text_color(t.lana_media()).child(resaltado(&hallado.trozo, &t));
        div()
            .v_flex()
            .w_full()
            .min_w_0()
            .gap(px(2.))
            .child(div().h_flex().gap_3().child(glifo).child(hilo).child(cuando))
            .child(
                div()
                    .h_flex()
                    .gap_1p5()
                    .pl(px(34.))
                    .child(div().flex_none().text_color(t.lana_tenue()).child(format!("{quien}:")))
                    .child(dicho),
            )
    })
}

fn resaltado(trozo: &Trozo, t: &Tintes) -> StyledText {
    let azul = HighlightStyle {
        color: Some(t.azul_letra()),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..HighlightStyle::default()
    };
    StyledText::new(trozo.texto.clone()).with_highlights(trozo.resaltes.iter().map(|donde| (donde.clone(), azul)))
}

#[cfg(test)]
mod pruebas {
    use super::{dice, por_donde_va};
    use crate::dicho::Va;

    #[test]
    fn se_dice_por_donde_va_como_se_diria_hablando() {
        let sale = ["ahora", "5 min", "ayer", "3 días"].map(por_donde_va);
        assert_eq!(sale, ["hace un momento", "hace 5 min", "ayer", "hace 3 días"]);
    }

    #[test]
    fn al_acabar_solo_se_habla_si_hay_algo_que_decir() {
        let fin = |hay_mas, sin_leer| Va::Fin { hay_mas, sin_leer };
        assert_eq!(dice(fin(false, 0), false), None);
        assert!(dice(fin(false, 0), true).unwrap().contains("no sale"));
        assert!(dice(fin(true, 0), false).unwrap().contains("más sitios"));
        assert!(dice(fin(false, 1), false).unwrap().contains("una conversación"));
        assert!(dice(fin(false, 3), true).unwrap().contains("Hay conversaciones"));
    }
}
