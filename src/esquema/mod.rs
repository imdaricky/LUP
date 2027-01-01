// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El esquema en vivo: quién manda, a quién ha puesto a trabajar y en qué anda cada uno, de un vistazo.
//!
//! Va en el sitio del chat, y entonces al pulsar a un agente se entra en lo suyo; o a su lado, y es el chat el que enseña lo
//! que hace. Con las flechas se pasa de uno a otro. Aquí no se manda nada a ninguna IA: solo se mira.

mod clases;
mod fichas;
mod hebras;
mod plano;

use std::time::{Duration, Instant};

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::conversacion::{Conversacion, Retrato, Suyo};
use crate::mesa::corre_hasta;
use crate::tema::ConTintes as _;
use clases::clase_de;
use hebras::{Como, Hebra, Luz, hebras};
use plano::{Banda, Forma, Hacia, Plano, QUIEN_MANDA, Que, Uno, a_lo_sumo, bandas, corre_con};

actions!(esquema, [Arriba, Abajo, Izquierda, Derecha, AlChat, Deja]);

pub const CONTEXTO: &str = "Esquema";

pub fn teclas() -> Vec<KeyBinding> {
    const AQUI: Option<&str> = Some(CONTEXTO);
    vec![
        KeyBinding::new("up", Arriba, AQUI),
        KeyBinding::new("down", Abajo, AQUI),
        KeyBinding::new("left", Izquierda, AQUI),
        KeyBinding::new("right", Derecha, AQUI),
        KeyBinding::new("enter", AlChat, AQUI),
        KeyBinding::new("escape", Deja, AQUI),
    ]
}

pub enum AvisoEsquema {
    /// Que se vea el chat, si no está en la mesa. El teclado se queda aquí.
    Ensena,
    /// Lo mismo, y el teclado se va a él.
    AlChat,
    Cierra,
    /// Está en el sitio del chat, y se quiere a su lado.
    AlLado,
}

/// Suelen llegar todos de golpe: en este rato aún se busca la mejor manera de repartirlos. Después ya se están leyendo, y
/// los que vengan se añaden sin mover a nadie.
const LLEGAN: Duration = Duration::from_millis(2_500);

pub struct Esquema {
    /// El chat lo tiene a él: si también lo tuviera, no se soltarían nunca.
    charla: WeakEntity<Conversacion>,
    /// Si está en el sitio del chat. A su lado, el señalado es el que enseña el chat.
    aqui: bool,
    senalado: Option<String>,
    luz: Entity<Luz>,
    /// Lo que mide el hueco. Hasta que se coloca una vez no se sabe, y no se dibuja nada.
    ancho: Option<f32>,
    /// Lo último que se ha dibujado, y quién es cada ficha.
    plano: Plano,
    quienes: Vec<String>,
    reparto: Option<Reparto>,
    corre: ScrollHandle,
    foco: FocusHandle,
    _mira: Subscription,
}

/// Cómo se han repartido, y para qué: mientras sea lo mismo, no se cambia.
struct Reparto {
    forma: Forma,
    desde: Instant,
    /// El primero de todos, el ancho, y si van por categorías.
    para: (String, f32, bool),
}

impl EventEmitter<AvisoEsquema> for Esquema {}

impl Focusable for Esquema {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Esquema {
    pub fn nuevo(charla: &Entity<Conversacion>, aqui: bool, cx: &mut Context<Self>) -> Self {
        Self {
            _mira: cx.observe(charla, |_, _, cx| cx.notify()),
            charla: charla.downgrade(),
            aqui,
            senalado: None,
            luz: cx.new(|_| Luz::default()),
            ancho: None,
            plano: Plano::default(),
            quienes: vec![],
            reparto: None,
            corre: ScrollHandle::new(),
            foco: cx.focus_handle(),
        }
    }

    fn elegido(&self, cx: &App) -> Option<String> {
        if self.aqui {
            return self.senalado.clone();
        }
        self.charla.upgrade()?.read(cx).a_quien_se_mira().map(str::to_string)
    }

    /// Señala a ese. Si el chat está al lado, enseña lo que hace; con `None`, lo hablado con quien manda.
    fn elige(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        self.senalado = id.map(str::to_string);
        if !self.aqui {
            self.charla.update(cx, |charla, cx| charla.mira_solo_a(id, cx)).ok();
            cx.emit(AvisoEsquema::Ensena);
        }
        cx.notify();
    }

    /// Entra en lo del señalado, o en lo hablado si es quien manda.
    fn entra(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.senalado.clone().filter(|_| self.aqui) {
            self.charla.update(cx, |charla, cx| charla.mira_solo_a(Some(&id), cx)).ok();
        }
        cx.emit(AvisoEsquema::AlChat);
    }

    /// Se vuelve de mirar a ese: que se vea por dónde se iba.
    pub fn senala(&mut self, id: String, cx: &mut Context<Self>) {
        let cual = self.quienes.iter().position(|otro| *otro == id);
        self.senalado = Some(id);
        if cual.is_some() {
            self.que_se_vea(cual);
        }
        cx.notify();
    }

    fn mueve(&mut self, hacia: Hacia, cx: &mut Context<Self>) {
        let mira = self.elegido(cx);
        let desde = mira.and_then(|mira| self.quienes.iter().position(|id| *id == mira));
        let a = self.plano.vecino(desde, hacia);
        if a == desde {
            return;
        }
        let id = a.and_then(|ix| self.quienes.get(ix)).cloned();
        self.elige(id.as_deref(), cx);
        self.que_se_vea(a);
    }

    fn que_se_vea(&self, cual: Option<usize>) {
        let (corrido, alto) = (self.corre.offset(), f32::from(self.corre.bounds().size.height));
        let queda = match cual.and_then(|ix| self.plano.fichas.get(ix)) {
            Some(ficha) => corre_hasta(corrido.y.into(), alto, ficha.y - 40., ficha.y + ficha.alto + 20.),
            None => 0.,
        };
        self.corre.set_offset(point(corrido.x, px(queda.min(0.))));
    }

    fn deja(&mut self, cx: &mut Context<Self>) {
        if !self.aqui && self.elegido(cx).is_some() {
            return self.elige(None, cx);
        }
        // Con un permiso debajo, Esc es decir que no, como en el chat: de eso se ocupa él.
        if self.aqui && self.charla.read_with(cx, |charla, _| charla.te_pide_algo()).unwrap_or(false) {
            return cx.propagate();
        }
        self.charla.update(cx, |charla, _| charla.sigue_apretada()).ok();
        cx.emit(AvisoEsquema::Cierra);
    }

    fn intro(&mut self, cx: &mut Context<Self>) {
        self.charla.update(cx, |charla, _| charla.sigue_apretada()).ok();
        self.entra(cx);
    }

    fn mide(&mut self, ancho: f32, window: &mut Window, cx: &mut Context<Self>) {
        if self.ancho.replace(ancho) != Some(ancho) {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
    }

    fn que_forma(&mut self, retrato: &Retrato, bandas: &[Banda], ancho: f32, letra: f32) -> Forma {
        let por_categorias = bandas.iter().any(|banda| !matches!(banda.que, Que::Suelto | Que::DeFondo));
        let para = (retrato.suyos.first().map(|suyo| suyo.id.clone()).unwrap_or_default(), ancho, por_categorias);
        match &self.reparto {
            Some(reparto) if reparto.para == para && reparto.desde.elapsed() > LLEGAN => reparto.forma,
            reparto => {
                let desde = reparto.as_ref().filter(|reparto| reparto.para == para).map_or_else(Instant::now, |reparto| reparto.desde);
                let forma = Plano::mejor_forma(bandas, ancho, letra);
                self.reparto = Some(Reparto { forma, desde, para });
                forma
            }
        }
    }

    /// Coloca a cada uno. Si por eso se mueve lo que se estaba leyendo, la lista corre con ello.
    fn coloca(&mut self, retrato: &Retrato, bandas: &[Banda], ancho: f32, letra: f32) {
        let plano = Plano::de(bandas, self.que_forma(retrato, bandas, ancho, letra), ancho, letra);
        let quienes: Vec<String> = retrato.suyos.iter().map(|suyo| suyo.id.clone()).collect();
        if plano != self.plano || quienes != self.quienes {
            let corrido = -f32::from(self.corre.offset().y);
            let fija = retrato.se_mira.as_ref().and_then(|mira| self.quienes.iter().position(|id| id == mira));
            if let Some(ancla) = self.plano.ancla(fija, corrido, self.corre.bounds().size.height.into())
                && let Some(ahora) = quienes.iter().position(|id| *id == self.quienes[ancla])
            {
                let baja = plano.fichas[ahora].y - self.plano.fichas[ancla].y;
                self.corre.set_offset(point(px(0.), px(-corre_con(corrido, baja, letra))));
            }
            (self.plano, self.quienes) = (plano, quienes);
        }
    }
}

fn como_va(banda: &Banda, suyos: &[Suyo]) -> Como {
    let alguno = |cual: fn(&Suyo) -> bool| banda.quienes.iter().any(|quien| cual(&suyos[*quien]));
    if alguno(Suyo::te_espera) {
        Como::TeEspera
    } else if alguno(Suyo::sigue) {
        Como::Corre
    } else {
        Como::Quieta
    }
}

impl Render for Esquema {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (t, letra) = (cx.t(), f32::from(window.rem_size()));
        let Some(charla) = self.charla.upgrade() else { return div() };
        let mut retrato = charla.read(cx).retrato(cx);
        if self.aqui {
            let sigue = |id: &String| retrato.suyos.iter().any(|suyo| suyo.id == *id);
            retrato.se_mira = self.senalado.clone().filter(sigue);
        }
        let este = cx.entity().downgrade();
        let mide = move |hueco: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            este.update(cx, |este, cx| este.mide(hueco.size.width.into(), window, cx)).ok();
        };
        let dentro = self.ancho.map(|hueco| {
            let unos: Vec<Uno> = retrato
                .suyos
                .iter()
                .map(|suyo| suyo.tipo.as_deref().map_or(Uno::Orden, |tipo| Uno::Agente(clase_de(tipo, &suyo.tarea))))
                .collect();
            let bandas = bandas(&unos);
            // Con mucho sitio va en medio, como lo hablado: que no haya que ir a buscar nada a la otra punta.
            let ancho = hueco.min(a_lo_sumo(&bandas) * letra);
            self.coloca(&retrato, &bandas, ancho, letra);
            let como: Vec<Como> = bandas.iter().map(|banda| como_va(banda, &retrato.suyos)).collect();
            let caminos = self.plano.salen.iter().zip(&self.plano.hebras).zip(como);
            let (salen, bajan): (Vec<Hebra>, Vec<Hebra>) =
                caminos.map(|((arriba, abajo), como)| Hebra::en_dos(arriba, abajo, como)).unzip();
            let nada = retrato.suyos.is_empty();
            let marcos = bandas.iter().enumerate().map(|(n, banda)| self.marco(n, banda, &retrato, cx)).collect::<Vec<_>>();
            let fichas = (0..retrato.suyos.len())
                .map(|ix| {
                    let suelta = bandas.iter().any(|banda| banda.que == Que::Suelto && banda.quienes == [ix]);
                    self.ficha(ix, &retrato.suyos[ix], suelta, retrato.se_mira.as_deref(), cx)
                })
                .collect::<Vec<_>>();
            div()
                .v_flex()
                .size_full()
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .w(px(ancho))
                        .mx_auto()
                        .h(px(QUIEN_MANDA * letra))
                        .child(hebras(salen, &self.luz, false, t, cx))
                        .child(self.quien_manda(&retrato, ancho, letra, cx)),
                )
                .when(nada, |todo| todo.child(self.sin_nadie(cx)))
                .when(!nada, |todo| {
                    todo.child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(
                                div()
                                    .id("el-plano")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.corre)
                                    .child(
                                        div()
                                            .relative()
                                            .w(px(ancho))
                                            .mx_auto()
                                            .h(px(self.plano.alto))
                                            .child(hebras(bajan, &self.luz, true, t, cx))
                                            .children(marcos)
                                            .children(fichas),
                                    ),
                            )
                            .vertical_scrollbar(&self.corre),
                    )
                })
        });
        div()
            .relative()
            .size_full()
            .bg(t.fondo(0.84))
            .key_context(CONTEXTO)
            .track_focus(&self.foco)
            .on_action(cx.listener(|este, _: &Arriba, _, cx| este.mueve(Hacia::Arriba, cx)))
            .on_action(cx.listener(|este, _: &Abajo, _, cx| este.mueve(Hacia::Abajo, cx)))
            .on_action(cx.listener(|este, _: &Izquierda, _, cx| este.mueve(Hacia::Izquierda, cx)))
            .on_action(cx.listener(|este, _: &Derecha, _, cx| este.mueve(Hacia::Derecha, cx)))
            .on_action(cx.listener(|este, _: &AlChat, _, cx| este.intro(cx)))
            .on_action(cx.listener(|este, _: &Deja, _, cx| este.deja(cx)))
            .child(canvas(mide, |_, _, _, _| {}).absolute().size_full())
            .children(dentro)
    }
}
