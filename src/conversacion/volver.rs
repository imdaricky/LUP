//! Volver a un mensaje de antes, y seguir desde uno en otro hilo. Antes de cambiar nada se enseña lo que va a pasar, y
//! después se puede deshacer mientras no se mande nada. Lo que lo hace, sin la pantalla, está en `crate::volver`.

mod apuntador;
mod plan;
mod tarjeta;

use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ha_cambiado::HaCambiado;
use super::{Adjunto, AvisoHilo, Conversacion, Recado, nota, recupera};
use crate::charla::{Charla, Pieza};
use crate::copias::Copias;
use crate::guardado::{self, HiloGuardado};
use crate::hilo::Estado;
use crate::ias::{Habla, Ia, Instaladas};
use crate::motor::herramienta::{primera_linea, recorta};
use crate::piezas::ahora;
use crate::tema::ConTintes as _;
use crate::volver::copia::{self, Copia, Deshecho, HABLADO};
use crate::volver::punto;
use crate::volver::vuelve::{Vuelto, vuelve};
use crate::volver::{Corte, TurnoDeAntes, turno_de_antes};

pub(super) use apuntador::Apuntador;
use plan::{Plan, piensa};

/// Un clic o una tecla que llegan antes de esto no han podido leer la tarjeta.
const RECIEN: Duration = Duration::from_millis(400);
/// Lo que se le cuenta por escrito a una IA que no sabe seguir una conversación a medias.
const TOPE_CONTADO: usize = 60_000;

#[derive(Default)]
pub(super) enum Volver {
    #[default]
    Nada,
    /// Se está mirando qué pasaría al volver a ese mensaje.
    Mirando(String),
    Ensena(Box<Plan>),
    /// Los archivos están yendo de un lado a otro: no se puede dejar a medias.
    EnEllo(&'static str),
    Dice { que: String, mal: bool },
}

/// Qué vuelve atrás.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Que {
    Todo,
    Hablado,
    Archivos,
}

/// Otro hilo que sale de este, listo para ponerlo al lado. Lo hablado va aparte si no lo guarda Claude.
pub struct Aparte {
    pub hilo: HiloGuardado,
    pub hablado: Option<Vec<Pieza>>,
    pub recado: Recado,
}

/// Lo que se puede hacer desde un mensaje.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct SePuede {
    volver: bool,
    aparte: bool,
}

pub(super) fn grupo_de(ix: usize) -> SharedString {
    format!("dicho-{ix}").into()
}

/// Un mensaje, dicho en corto y sin partir palabras.
fn en_corto(texto: &str) -> String {
    let linea = primera_linea(texto);
    let mut dicho = recorta(&linea, 44);
    if dicho != linea
        && let Some((entero, _)) = dicho.trim_end_matches('…').rsplit_once(' ')
    {
        dicho = format!("{entero}…");
    }
    if dicho.is_empty() { "tu mensaje".into() } else { format!("«{dicho}»") }
}

fn que_se_puede(ia: Ia, piezas: &[Pieza], ix: usize) -> SePuede {
    let Some(pieza) = piezas.get(ix) else { return SePuede::default() };
    // Entre un sitio y otro no se ha empezado de nuevo.
    let seguido = |hasta: usize| !piezas[ix..hasta].contains(&Pieza::DeNuevo);
    let de_ahora = seguido(piezas.len());
    match (ia.ficha().habla, pieza) {
        // Claude apunta esa orden detrás del resumen: volver a ella no sería volver a antes.
        (Habla::Claude, Pieza::Persona { texto, .. }) if texto.starts_with("/compact") => SePuede::default(),
        (Habla::Claude, Pieza::Persona { numero, .. }) => SePuede { volver: numero.is_some(), aparte: numero.is_some() },
        // Lo de antes de empezar de nuevo es de otro hilo suyo, que ya no se sabe cuál es.
        (Habla::Codex, Pieza::Persona { numero: Some(_), .. }) => {
            let sabe = de_ahora && turno_de_antes(piezas, ix) != TurnoDeAntes::NoSeSabe;
            SePuede { volver: sabe, aparte: sabe }
        }
        (Habla::Claude, Pieza::Respuesta { acabada: true, .. }) => SePuede {
            volver: false,
            aparte: match el_siguiente(piezas, ix) {
                Some((otro, numero)) => numero.is_some() && seguido(otro),
                None => de_ahora,
            },
        },
        (Habla::Codex, Pieza::Respuesta { acabada: true, .. }) => SePuede {
            volver: false,
            aparte: de_ahora
                && match el_siguiente(piezas, ix) {
                    Some((_, numero)) => numero.is_some(),
                    None => matches!(turno_de_antes(piezas, piezas.len()), TurnoDeAntes::Este(_)),
                },
        },
        // El número se lo pone Lup al mandarlo: los que no lo llevan son de un Lup que no apuntaba los archivos.
        (Habla::Comun(_), Pieza::Persona { numero, .. }) => SePuede { volver: numero.is_some(), aparte: true },
        (Habla::Comun(_), Pieza::Respuesta { acabada: true, .. }) => SePuede { volver: false, aparte: true },
        _ => SePuede::default(),
    }
}

/// El primer mensaje que empezó otro turno después de esa pieza, y su número.
fn el_siguiente(piezas: &[Pieza], ix: usize) -> Option<(usize, Option<String>)> {
    let detras = piezas.iter().enumerate().skip(ix + 1);
    let suyos = detras.filter_map(|(ix, pieza)| match pieza {
        Pieza::Persona { numero, .. } => Some((ix, numero.clone())),
        _ => None,
    });
    // Los que se escribieron a mitad son del mismo turno: se queda con él.
    let mut suyos = suyos.peekable();
    let primero = suyos.peek().cloned();
    suyos.find(|(_, numero)| numero.is_some()).or(primero)
}

impl Conversacion {
    fn se_puede(&self, ix: usize) -> SePuede {
        if self.se_ve_lo_hablado() { que_se_puede(self.hilo.ia, &self.charla.piezas, ix) } else { SePuede::default() }
    }

    /// Lo que sale sobre un mensaje de la persona al pasar por él, o al llegar con el tabulador.
    pub(super) fn que_hacer_con(&self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let puede = self.se_puede(ix);
        let Some(Pieza::Persona { texto, .. }) = self.charla.piezas.get(ix) else { return None };
        if !puede.volver && !puede.aparte {
            return None;
        }
        let focos = window.use_keyed_state(("focos-de", ix), cx, |_, cx| [cx.focus_handle(), cx.focus_handle()]);
        let focos = focos.read(cx).clone();
        let con_el_teclado = focos.iter().any(|foco| foco.is_focused(window));
        let t = cx.t();
        // Hay uno en cada mensaje: a quien no ve la pantalla hay que decirle de cuál es.
        let suyo = en_corto(texto);
        let boton = |id: &'static str, icono, nombre: &'static str, foco: &FocusHandle| {
            let boton = Button::new((id, ix)).ghost().xsmall().h_6().icon(Icon::new(icono)).label(nombre).track_focus(foco);
            boton.accessibility_label(format!("{nombre}: {suyo}"))
        };
        let volver = puede.volver.then(|| {
            boton("volver-aqui", IconName::Undo2, "Volver aquí", &focos[0])
                .tooltip("Antes de cambiar nada, te enseña lo que va a pasar")
                .on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                    este.quiere_volver(ix, clic.is_keyboard(), window, cx);
                }))
        });
        let aparte = puede.aparte.then(|| {
            boton("seguir-aparte", IconName::GitFork, "Seguir en otro hilo", &focos[1])
                .tooltip("Abre otro al lado con lo hablado hasta aquí. Este no cambia")
                .on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                    este.sigue_aparte(ix, clic.is_keyboard(), window, cx);
                }))
        });
        Some(
            div()
                .absolute()
                .top(px(-16.))
                .right(px(8.))
                .h_flex()
                .p(px(2.))
                .rounded(px(9.))
                .border_1()
                .border_color(t.hebra())
                .bg(t.pano())
                .text_color(t.lana_tenue())
                .when(!con_el_teclado, |caja| caja.opacity(0.).group_hover(grupo_de(ix), |caja| caja.opacity(1.)))
                .children(volver)
                .children(aparte),
        )
    }

    /// Lo mismo, en el menú del botón derecho.
    pub(super) fn al_menu(este: &WeakEntity<Self>, mut menu: PopupMenu, ix: usize, cx: &App) -> PopupMenu {
        let puede = este.read_with(cx, |este, _| este.se_puede(ix)).unwrap_or_default();
        let opcion = |nombre: &'static str, icono, hace: fn(&mut Self, usize, bool, &mut Window, &mut Context<Self>)| {
            let este = este.clone();
            PopupMenuItem::new(nombre).icon(Icon::new(icono)).on_click(move |clic, window, cx| {
                este.update(cx, |este, cx| hace(este, ix, clic.is_keyboard(), window, cx)).ok();
            })
        };
        if puede.volver {
            menu = menu.item(opcion("Volver aquí", IconName::Undo2, Self::quiere_volver));
        }
        if puede.aparte {
            menu = menu.item(opcion("Seguir desde aquí en otro hilo", IconName::GitFork, Self::sigue_aparte));
        }
        if puede.volver || puede.aparte { menu.separator() } else { menu }
    }

    // -----------------------------------------------------------------------------------------
    // Volver aquí

    /// Mira qué pasaría y lo enseña. No cambia nada.
    fn quiere_volver(&mut self, ix: usize, con_el_teclado: bool, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.volver, Volver::EnEllo(_)) || self.de_mudanza {
            return;
        }
        let Some(Pieza::Persona { texto, numero: Some(numero), .. }) = self.charla.piezas.get(ix).cloned() else { return };
        if self.ocupada() {
            return self.dice_de_volver("Para volver atrás, antes tiene que acabar lo que está haciendo. Con Esc lo paras.", cx);
        }
        let se_van = self.charla.piezas[ix..].iter().filter(|pieza| matches!(pieza, Pieza::Persona { .. })).count();
        if self.lleva_diario() {
            return self.quiere_volver_con_lo_apuntado(ix, numero, texto, se_van, con_el_teclado, window, cx);
        }
        if self.hilo.ia != Ia::Claude {
            let Some(corte) = corte_por_turnos(&self.charla.piezas, ix, numero.clone()) else { return };
            let plan = Plan::sin_archivos(numero, texto, se_van, corte, &self.hilo);
            return self.ensena_el_plan(plan, con_el_teclado, window, cx);
        }
        let Some(claude) = Instaladas::de(Ia::Claude, cx) else {
            return self.dice_de_volver(super::FALTA_PROGRAMA, cx);
        };
        self.volver = Volver::Mirando(numero.clone());
        cx.notify();
        let (hilo, busca) = (self.hilo.clone(), numero.clone());
        let mira = cx.background_spawn(async move { piensa(&hilo, &busca, texto, se_van, claude.programa) });
        cx.spawn_in(window, async move |este, cx| {
            let plan = mira.await;
            este.update_in(cx, |este, window, cx| {
                // Si se ha cerrado, o se está mirando otro, esto ya no interesa.
                if !matches!(&este.volver, Volver::Mirando(cual) if *cual == numero) {
                    return;
                }
                match plan {
                    Ok(plan) => este.ensena_el_plan(plan, con_el_teclado, window, cx),
                    Err(porque) => este.falla_al_volver(porque, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Con una IA de la que lo apunta Lup.
    #[expect(clippy::too_many_arguments)]
    fn quiere_volver_con_lo_apuntado(
        &mut self,
        ix: usize,
        numero: String,
        texto: String,
        se_van: usize,
        con_el_teclado: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.volver = Volver::Mirando(numero.clone());
        cx.notify();
        let corte = Corte { hasta: None, antes_de: Some(numero.clone()), resumio: None };
        let plan = Plan {
            se_le_cuenta: self.lo_que_se_le_cuenta(ix).is_some(),
            ..Plan::sin_archivos(numero.clone(), texto, se_van, corte, &self.hilo)
        };
        let (piezas, proyecto, busca) = (self.charla.piezas[ix..].to_vec(), self.hilo.proyecto.clone(), numero.clone());
        let (contesta, plan_hecho) = smol::channel::bounded(1);
        self.apuntador(cx).haz(move |diario| {
            let plan = plan.con_lo_apuntado(diario.punto(&busca), diario.carpeta(), &piezas, &proyecto);
            contesta.try_send(plan).ok();
        });
        cx.spawn_in(window, async move |este, cx| {
            let Ok(plan) = plan_hecho.recv().await else { return };
            este.update_in(cx, |este, window, cx| {
                if matches!(&este.volver, Volver::Mirando(cual) if *cual == numero) {
                    este.ensena_el_plan(plan, con_el_teclado, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn ensena_el_plan(&mut self, plan: Plan, con_el_teclado: bool, window: &mut Window, cx: &mut Context<Self>) {
        let foco = cx.focus_handle();
        // Con el siguiente tabulador se llega a lo que se puede elegir. Con el ratón, el teclado se queda donde estaba.
        if con_el_teclado && !self.entrada.focus_handle(cx).is_focused(window) {
            foco.focus(window, cx);
        }
        self.volver = Volver::Ensena(Box::new(Plan { foco: Some(foco), desde: Some(Instant::now()), ..plan }));
        cx.notify();
    }

    fn dice_de_volver(&mut self, que: impl Into<String>, cx: &mut Context<Self>) {
        self.volver = Volver::Dice { que: que.into(), mal: false };
        cx.notify();
    }

    fn falla_al_volver(&mut self, porque: String, cx: &mut Context<Self>) {
        self.volver = Volver::Dice { que: porque, mal: true };
        cx.notify();
    }

    /// Quita lo que se esté enseñando. Devuelve si había algo que quitar.
    pub(super) fn cierra_lo_de_volver(&mut self, cx: &mut Context<Self>) -> bool {
        let habia = !matches!(self.volver, Volver::Nada | Volver::EnEllo(_));
        if habia {
            self.volver = Volver::Nada;
            cx.notify();
        }
        habia
    }

    /// Lo mismo cuando lo pide la persona: lo siguiente que escriba va al cuadro.
    pub(super) fn deja_lo_de_volver(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let habia = self.cierra_lo_de_volver(cx);
        if habia {
            self.el_teclado_al_cuadro(window, cx);
        }
        habia
    }

    /// El botón que se ha pulsado se va con lo que lo rodea: si el teclado se queda en él, no escribe en ningún sitio.
    fn el_teclado_al_cuadro(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
    }

    /// Ya ha visto lo que va a pasar y ha elegido.
    fn vuelve(&mut self, que: Que, window: &mut Window, cx: &mut Context<Self>) {
        let listo = matches!(&self.volver, Volver::Ensena(plan) if plan.desde.is_some_and(|desde| desde.elapsed() >= RECIEN));
        if !listo || self.ocupada() || self.de_mudanza {
            return;
        }
        let Volver::Ensena(plan) = std::mem::take(&mut self.volver) else { return };
        self.el_teclado_al_cuadro(window, cx);
        self.suelta_el_motor();
        if que == Que::Hablado || plan.archivos.is_empty() {
            return self.ha_vuelto(*plan, que, Vuelto::default(), window, cx);
        }
        let Some(quien) = plan.quien.clone() else { return };
        self.volver = Volver::EnEllo("Devolviendo los archivos…");
        self.de_mudanza = true;
        cx.notify();
        let (id, se_quedan) = (self.hilo.id, plan.se_quedan());
        let hace = cx.background_spawn(async move {
            let sitio = copia::sitio_para(&guardado::sitio(), id);
            let vuelto = vuelve(&quien, &plan.archivos, &se_quedan, sitio);
            (plan, vuelto)
        });
        cx.spawn_in(window, async move |este, cx| {
            let (plan, vuelto) = hace.await;
            este.update_in(cx, |este, window, cx| {
                este.de_mudanza = false;
                match vuelto {
                    Ok(vuelto) => este.ha_vuelto(*plan, que, vuelto, window, cx),
                    Err(porque) => este.falla_al_volver(porque, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Los archivos ya están. Falta lo hablado, y apuntar cómo deshacerlo todo.
    fn ha_vuelto(&mut self, plan: Plan, que: Que, vuelto: Vuelto, window: &mut Window, cx: &mut Context<Self>) {
        let hablado = que != Que::Archivos;
        let mut vuelta = self.hilo.como_estaba(en_corto(&plan.texto));
        (vuelta.hablado, vuelta.archivos) = (hablado, vuelto.archivos.len());
        vuelta.copia = (!vuelto.archivos.is_empty()).then(|| vuelto.copia.clone());
        if hablado && self.hilo.ia != Ia::Claude {
            // De esto no hay más copia que la de Lup, y ahora se va a guardar recortado. Va con la de los archivos.
            let sitio = vuelta.copia.clone().unwrap_or_else(|| copia::sitio_para(&guardado::sitio(), self.hilo.id));
            if let Err(error) = guardado::escribe_json(&sitio.join(HABLADO), &self.charla.piezas) {
                // Los archivos ya han vuelto: sin poder deshacerlo luego, se dejan como estaban.
                let hecho = Copia::abre(&sitio).map(|copia| copia.deshace()).unwrap_or_default();
                let quedan: Vec<_> = hecho.no.into_iter().chain(hecho.tocados).collect();
                let archivos = match quedan.is_empty() {
                    true => String::new(),
                    false => format!(" Estos archivos sí han vuelto: {}.", plan::nombres(&quedan, &self.hilo.proyecto)),
                };
                let porque = format!("No se ha vuelto: no se ha podido guardar lo hablado.{archivos} {error}");
                self.falla_al_volver(porque, cx);
                return self.se_queda_quieta(cx);
            }
            vuelta.copia = Some(sitio);
        }
        self.hilo.vueltas.push(vuelta);
        if self.lleva_diario() && !vuelto.archivos.is_empty() {
            let copia = vuelto.copia.clone();
            self.apuntador(cx).haz(move |diario| {
                if let Some(copia) = Copia::abre(&copia) {
                    diario.han_vuelto(copia.lo_vuelto());
                }
            });
        }
        let nota = plan.nota(que, &vuelto, &self.hilo.proyecto);
        if hablado {
            let de_cero = plan.corte.hasta.is_none();
            let en_otra = self.hilo.sesion.as_ref() != Some(&plan.sesion);
            (self.hilo.sesion, self.hilo.antes, self.hilo.lleno) = (Some(plan.sesion.clone()), plan.antes.clone(), None);
            self.hilo.corte = Some(plan.corte.clone());
            if de_cero {
                self.empieza_sin_saber_nada(cx);
            }
            self.recorta_lo_hablado(&plan.numero, en_otra, cx);
            if plan.se_le_cuenta {
                let contado = self.lo_que_se_le_cuenta(self.charla.piezas.len());
                self.hilo.mudado = juntas([self.hilo.mudado.take(), contado]);
            }
            self.pon_el_mensaje(&plan.texto, plan.imagenes.clone(), window, cx);
        }
        if let Some(nota) = nota {
            self.hilo.mudado = juntas([self.hilo.mudado.take(), Some(nota)]);
        }
        self.volver = if vuelto.no.is_empty() {
            Volver::Nada
        } else {
            Volver::Dice { que: format!("No han vuelto: {}.", plan::nombres(&vuelto.no, &self.hilo.proyecto)), mal: true }
        };
        self.enviado = Recado::default();
        self.se_queda_quieta(cx);
    }

    /// Los archivos pueden haber cambiado: quien los tenga abiertos tiene que enterarse, aunque ella ya no hiciera nada.
    fn se_queda_quieta(&mut self, cx: &mut Context<Self>) {
        // Lo que contaba de su último turno ya no es lo que hay.
        self.ha_cambiado = HaCambiado::default();
        if self.estado == Estado::Quieta {
            cx.emit(AvisoHilo::Estado(Estado::Quieta));
        }
        self.pasa_a(Estado::Quieta, cx);
        cx.emit(AvisoHilo::Cambia);
        cx.notify();
    }

    /// Lo que venía desde ese mensaje se deja de ver.
    fn recorta_lo_hablado(&mut self, numero: &str, en_otra: bool, cx: &mut Context<Self>) {
        self.agentes.de_nuevo();
        (self.desde, self.tardo) = (None, None);
        self.marcado.desmarca(cx);
        let suyo = |pieza: &Pieza| matches!(pieza, Pieza::Persona { numero: Some(otro), .. } if otro == numero);
        if let Some(ix) = self.charla.piezas.iter().rposition(suyo) {
            let quedan = self.charla.piezas[..ix].to_vec();
            self.pon_lo_hablado(quedan, cx);
        }
        // Lo que se ve es de la de antes: hay que saber por dónde va en su archivo.
        if en_otra {
            self.relee(cx);
        }
    }

    fn pon_lo_hablado(&mut self, piezas: Vec<Pieza>, cx: &mut Context<Self>) {
        let cuantas = piezas.len();
        self.charla = Charla::con(piezas);
        self.textos.clear();
        self.abiertas.retain(|ix| *ix < cuantas);
        self.lista.update(cx, |lista, cx| {
            lista.reset(cuantas, cx);
            lista.scroll_to_end(cx);
        });
        self.guarda(cx);
    }

    /// El mensaje, en el cuadro para cambiarlo. Lo que ya hubiera escrito va detrás.
    fn pon_el_mensaje(&mut self, texto: &str, imagenes: Vec<Adjunto>, window: &mut Window, cx: &mut Context<Self>) {
        let habia = self.entrada.read(cx).value().to_string();
        let queda = if habia.trim().is_empty() { texto.to_string() } else { format!("{texto}\n\n{habia}") };
        self.adjuntos.splice(..0, imagenes);
        recupera(&queda, &self.entrada, window, cx);
        self.el_teclado_al_cuadro(window, cx);
        if let Some(vuelta) = self.hilo.vueltas.last_mut() {
            vuelta.cuadro = Some((queda, habia));
        }
    }

    /// Ya se le ha mandado algo: la conversación sigue por aquí.
    pub(super) fn ya_no_se_deshace(&mut self, cx: &mut Context<Self>) {
        self.cierra_lo_de_volver(cx);
        if !std::mem::take(&mut self.hilo.vueltas).is_empty() {
            cx.emit(AvisoHilo::Cambia);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Deshacer

    fn deshace_la_vuelta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vuelta) = self.hilo.vueltas.last().cloned().filter(|_| !self.ocupada() && !self.de_mudanza) else { return };
        self.el_teclado_al_cuadro(window, cx);
        self.suelta_el_motor();
        self.volver = Volver::EnEllo("Dejándolo como estaba…");
        self.de_mudanza = true;
        cx.notify();
        let deshace = cx.background_spawn(async move {
            let copia = vuelta.copia.as_deref();
            let hecho = copia.and_then(Copia::abre).map(|copia| copia.deshace()).unwrap_or_default();
            let hablado = copia.map(|sitio| guardado::mira_charla(&sitio.join(HABLADO)));
            // Si faltan las copias, hay que decirlo: los archivos se quedan como están.
            let falta = vuelta.archivos > 0 && hecho == Deshecho::default();
            (hecho, hablado.and_then(Result::ok), falta)
        });
        cx.spawn_in(window, async move |este, cx| {
            let (hecho, hablado, falta) = deshace.await;
            este.update_in(cx, |este, window, cx| este.ha_deshecho(hecho, hablado, falta, window, cx)).ok();
        })
        .detach();
    }

    fn ha_deshecho(
        &mut self,
        hecho: Deshecho,
        hablado: Option<Vec<Pieza>>,
        falta: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.de_mudanza = false;
        self.volver = Volver::Nada;
        let Some(vuelta) = self.hilo.deshaz() else { return };
        if self.lleva_diario() && vuelta.archivos > 0 {
            self.apuntador(cx).haz(|diario| diario.deshecha());
        }
        if vuelta.hablado {
            match hablado {
                Some(piezas) if self.hilo.ia != Ia::Claude => self.pon_lo_hablado(piezas, cx),
                _ => self.relee(cx),
            }
            // Si no se ha tocado, el cuadro también queda como estaba.
            if let Some((puesto, habia)) = vuelta.cuadro
                && *self.entrada.read(cx).value() == *puesto
            {
                self.entrada.update(cx, |entrada, cx| entrada.set_value(habia, window, cx));
                self.adjuntos.clear();
            }
        }
        let nombres = |rutas: &[_]| plan::nombres(rutas, &self.hilo.proyecto);
        if falta {
            self.falla_al_volver("Ya no están las copias de los archivos: se quedan como están ahora.".into(), cx);
        } else if !hecho.no.is_empty() {
            let que = format!("Windows no ha dejado escribir en {}: se queda como está.", nombres(&hecho.no));
            self.falla_al_volver(que, cx);
        } else if !hecho.tocados.is_empty() {
            let que = format!("Deshecho, menos {}: ha cambiado después de volver y se queda como está.", nombres(&hecho.tocados));
            self.dice_de_volver(que, cx);
        }
        self.se_queda_quieta(cx);
    }

    // -----------------------------------------------------------------------------------------
    // Seguir desde aquí en otro hilo

    /// Desde un mensaje de la persona, con él en el cuadro por si lo quiere cambiar. Desde una respuesta, detrás de ella.
    fn sigue_aparte(&mut self, ix: usize, _: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (hasta, recado) = match self.charla.piezas.get(ix) {
            Some(Pieza::Persona { texto, .. }) => (Some(ix), Recado { texto: texto.clone(), adjuntos: vec![] }),
            Some(_) => (el_siguiente(&self.charla.piezas, ix).map(|(ix, _)| ix), Recado::default()),
            None => return,
        };
        if hasta.is_none() && self.trabaja() {
            return self.dice_de_volver("Para seguir desde ahí en otro hilo, antes tiene que acabar de contestar.", cx);
        }
        let antes = &self.charla.piezas[..hasta.unwrap_or(self.charla.piezas.len())];
        let base = HiloGuardado {
            titulo: otra_via(&self.titulo()),
            // Con el de este no se sabría cuál es cuál: se queda con el suyo hasta que haya hablado más.
            titulado: Some(self.hilo.mensajes),
            titulo_a_mano: false,
            cuando: ahora(),
            borrador: String::new(),
            lleno: None,
            corte: None,
            vueltas: vec![],
            ..self.hilo.clone()
        };
        let numero = hasta.and_then(|ix| match &self.charla.piezas[ix] {
            Pieza::Persona { numero, .. } => numero.clone(),
            _ => None,
        });
        match self.hilo.ia.ficha().habla {
            Habla::Claude => return self.sigue_aparte_con_claude(base, numero, recado, window, cx),
            Habla::Codex => {
                let corte = match (hasta, numero) {
                    (Some(ix), Some(numero)) => corte_por_turnos(&self.charla.piezas, ix, numero),
                    // Todo lo hablado: hasta el último turno.
                    _ => match turno_de_antes(&self.charla.piezas, self.charla.piezas.len()) {
                        TurnoDeAntes::Este(turno) => Some(Corte { hasta: Some(turno), ..Corte::default() }),
                        _ => None,
                    },
                };
                let Some(corte) = corte else {
                    return self.dice_de_volver("Codex no apuntó por dónde iba entonces: no se puede seguir desde ahí.", cx);
                };
                let mudado = lo_que_ha_de_saber(&corte, self.al_empezar(cx), base.mudado.clone());
                let hilo = HiloGuardado { corte: Some(corte), mudado, ..base };
                cx.emit(AvisoHilo::Aparte(Box::new(Aparte { hilo, hablado: Some(antes.to_vec()), recado })));
            }
            _ => {
                let contado = self.lo_que_se_le_cuenta(antes.len());
                let mut hablado = antes.to_vec();
                if contado.is_some() {
                    hablado.push(Pieza::Aviso(format!(
                        "{} no sabe seguir una conversación desde la mitad. Lo de arriba se le pasa por escrito con tu \
                         primer mensaje.",
                        self.hilo.ia.nombre()
                    )));
                }
                let aviso = contado.is_some().then(|| plan::SIGUE_APARTE.to_string());
                let mudado = juntas([self.al_empezar(cx), contado, aviso]);
                let hilo = HiloGuardado { sesion: None, mudado, ..base };
                cx.emit(AvisoHilo::Aparte(Box::new(Aparte { hilo, hablado: Some(hablado), recado })));
            }
        }
    }

    /// Lo hablado hasta ahí, por escrito. Lo de antes de empezar de nuevo ya no lo sabía.
    fn lo_que_se_le_cuenta(&self, hasta: usize) -> Option<String> {
        let antes = &self.charla.piezas[..hasta];
        let desde = antes.iter().rposition(|pieza| *pieza == Pieza::DeNuevo).map_or(0, |ix| ix + 1);
        lo_contado(&antes[desde..], self.hilo.ia.nombre())
    }

    fn al_empezar(&self, cx: &App) -> Option<String> {
        Copias::de(&self.hilo.proyecto, cx).map(nota::al_empezar_en)
    }

    fn sigue_aparte_con_claude(
        &mut self,
        base: HiloGuardado,
        numero: Option<String>,
        recado: Recado,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let al_empezar = self.al_empezar(cx);
        let busca = cx.background_spawn(async move {
            let (sesion, antes, corte, imagenes) = match numero {
                Some(numero) => {
                    let (tramo, antes, punto) = plan::donde_esta(&base, &numero)?;
                    let corte = Corte { hasta: punto.hasta, antes_de: Some(numero), resumio: punto.resumio };
                    (tramo, antes, corte, plan::adjuntos(&punto.imagenes))
                }
                None => {
                    let sesion = base.sesion.clone()?;
                    let ruta = crate::historial::archivo_de(&base.proyecto, &sesion)?;
                    let (ultimo, resumio) = punto::el_ultimo(&ruta)?;
                    (sesion, base.antes.clone(), Corte { hasta: Some(ultimo), antes_de: None, resumio }, vec![])
                }
            };
            let mudado = lo_que_ha_de_saber(&corte, al_empezar, base.mudado.clone());
            // Las imágenes solo vuelven con su mensaje.
            let adjuntos = if recado.texto.is_empty() { vec![] } else { imagenes };
            let hilo = HiloGuardado { sesion: Some(sesion), antes, corte: Some(corte), mudado, ..base };
            Some(Aparte { hilo, hablado: None, recado: Recado { adjuntos, ..recado } })
        });
        cx.spawn_in(window, async move |este, cx| {
            let aparte = busca.await;
            este.update(cx, |este, cx| match aparte {
                Some(aparte) => cx.emit(AvisoHilo::Aparte(Box::new(aparte))),
                None => este.falla_al_volver(plan::YA_NO.into(), cx),
            })
            .ok();
        })
        .detach();
    }
}

/// «Otra vía: la carta de otoño». Si ya lo era, no se repite.
fn otra_via(titulo: &str) -> String {
    const OTRA: &str = "Otra vía: ";
    format!("{OTRA}{}", titulo.trim_start_matches(OTRA))
}

/// Codex recuerda por turnos enteros: hasta el de antes de ese mensaje.
fn corte_por_turnos(piezas: &[Pieza], ix: usize, numero: String) -> Option<Corte> {
    let hasta = match turno_de_antes(piezas, ix) {
        TurnoDeAntes::Ninguno => None,
        TurnoDeAntes::Este(turno) => Some(turno),
        TurnoDeAntes::NoSeSabe => return None,
    };
    Some(Corte { hasta, antes_de: Some(numero), resumio: None })
}

/// Varias cosas que contarle, una detrás de otra.
fn juntas<const N: usize>(notas: [Option<String>; N]) -> Option<String> {
    let juntas = notas.into_iter().flatten().collect::<Vec<_>>().join("\n\n");
    (!juntas.is_empty()).then_some(juntas)
}

/// Lo que se le cuenta a la IA de un hilo que sale de otro: si no recuerda nada, lo de quien empieza.
fn lo_que_ha_de_saber(corte: &Corte, al_empezar: Option<String>, tenia: Option<String>) -> Option<String> {
    if corte.hasta.is_none() { al_empezar } else { juntas([tenia, Some(plan::SIGUE_APARTE.into())]) }
}

/// Lo hablado, por escrito. De lo larguísimo, el final.
fn lo_contado(piezas: &[Pieza], ia: &str) -> Option<String> {
    let todo = super::copiar::hablado(piezas, ia);
    if todo.is_empty() {
        return None;
    }
    let sobra = todo.chars().count().saturating_sub(TOPE_CONTADO);
    let cabe: String = todo.chars().skip(sobra).collect();
    let falta = if sobra > 0 { " Es solo el final: el principio no cabe." } else { "" };
    Some(format!(
        "Esta conversación sigue otra que la persona ya tenía contigo. Esto es lo que os dijisteis, para que sigas \
         desde ahí; no lo repitas ni lo contestes.{falta}\n\n{cabe}"
    ))
}

#[cfg(test)]
mod pruebas {
    use super::{SePuede, TOPE_CONTADO, el_siguiente, en_corto, lo_contado, otra_via, que_se_puede};
    use crate::charla::Pieza;
    use crate::ias::Ia;

    fn persona(numero: Option<&str>) -> Pieza {
        Pieza::Persona { texto: "hola".into(), imagenes: 0, cuando: None, numero: numero.map(Into::into) }
    }

    fn respuesta() -> Pieza {
        Pieza::Respuesta { texto: "Vale".into(), acabada: true }
    }

    #[test]
    fn solo_se_ofrece_lo_que_esa_ia_sabe_hacer() {
        let puede = |ia, piezas: &[Pieza], ix| {
            let SePuede { volver, aparte } = que_se_puede(ia, piezas, ix);
            (volver, aparte)
        };
        let charla = [persona(Some("1")), respuesta(), persona(None), respuesta(), persona(Some("2")), respuesta()];
        assert_eq!((0..6).map(|ix| puede(Ia::Claude, &charla, ix)).collect::<Vec<_>>(), [
            (true, true), (false, true),
            // Escrito con ella trabajando: ahí no hay punto al que volver.
            (false, false), (false, true),
            (true, true), (false, true),
        ]);
        assert_eq!(puede(Ia::Codex, &charla, 4), (true, true));
        // Con un Lup que no apuntaba los turnos, Codex no sabe por dónde cortar.
        assert_eq!(puede(Ia::Codex, &[persona(None), respuesta(), persona(Some("2"))], 2), (false, false));
        assert_eq!(puede(Ia::Codex, &[persona(Some("1")), Pieza::DeNuevo, persona(Some("2"))], 0), (false, false));
        // Las demás no saben olvidar el final, pero se les puede contar lo hablado. Volver, si Lup apuntó cómo estaba todo.
        assert_eq!(puede(Ia::Antigravity, &charla, 0), (true, true));
        assert_eq!(puede(Ia::OpenCode, &charla, 2), (false, true));
        assert_eq!(puede(Ia::OpenCode, &charla, 1), (false, true));
        assert_eq!(puede(Ia::Claude, &[Pieza::DeNuevo], 0), (false, false));
        let resume = Pieza::Persona { texto: "/compact".into(), imagenes: 0, cuando: None, numero: Some("3".into()) };
        assert_eq!(puede(Ia::Claude, &[resume], 0), (false, false));
        // Desde lo último de antes de empezar de nuevo no se sigue: lo siguiente ya es de otra.
        assert_eq!(puede(Ia::Claude, &[respuesta(), Pieza::DeNuevo, persona(Some("2"))], 0), (false, false));
        assert_eq!(puede(Ia::Claude, &[respuesta(), Pieza::Resumido("".into()), persona(Some("2"))], 0), (false, true));
        assert_eq!(puede(Ia::Claude, &[Pieza::Respuesta { texto: "a medias".into(), acabada: false }], 0), (false, false));
    }

    #[test]
    fn lo_escrito_a_mitad_se_queda_con_su_turno() {
        let charla = [persona(Some("1")), respuesta(), persona(None), respuesta(), persona(Some("2"))];
        assert_eq!(el_siguiente(&charla, 1), Some((4, Some("2".into()))));
        assert_eq!(el_siguiente(&charla[..4], 1), Some((2, None)));
        assert_eq!(el_siguiente(&charla[..2], 1), None);
    }

    #[test]
    fn el_hilo_nuevo_no_se_llama_igual() {
        assert_eq!(otra_via("La carta"), "Otra vía: La carta");
        assert_eq!(otra_via(&otra_via("La carta")), "Otra vía: La carta");
        assert_eq!((en_corto("Haz pan\ny más"), en_corto("  ")), ("«Haz pan»".into(), "tu mensaje".into()));
        let largo = "cambia el helado por el pan de calabaza y pon el horario";
        assert_eq!(en_corto(largo), "«cambia el helado por el pan de calabaza y…»");
    }

    #[test]
    fn a_quien_no_sabe_volver_se_le_cuenta_por_escrito() {
        let contado = lo_contado(&[persona(None), respuesta()], "Antigravity").unwrap();
        assert!(contado.ends_with("Tú:\nhola\n\nAntigravity:\nVale"), "{contado}");
        assert!(!contado.contains("Es solo el final"));
        let larga = Pieza::Respuesta { texto: "ñ".repeat(TOPE_CONTADO + 10), acabada: true };
        let contado = lo_contado(&[larga], "Antigravity").unwrap();
        assert!(contado.contains("Es solo el final") && contado.chars().count() < TOPE_CONTADO + 400);
        assert_eq!(lo_contado(&[], "Antigravity"), None);
    }
}
