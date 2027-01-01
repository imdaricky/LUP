// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Te necesita»: los chats en los que hace falta la persona, en una línea cada uno, y Ctrl J para ir de uno a otro.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Escape, MoveDown, MoveUp};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::{AlQueEspera, Taller, Vivo};
use crate::flotante::{Junto, Renglon, cabecera, hoja};
use crate::hilo::{Estado, glifo};
use crate::idioma::t;
use crate::motor::herramienta::recorta;
use crate::piezas::{Pulsable as _, duracion, hace};
use crate::selector::{Percha, colgador};
use crate::solo::a_medias::AMedias;
use crate::tema::ConTintes as _;

/// Por qué hace falta, de lo que más prisa tiene a lo que menos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Razon {
    Pregunta,
    SeCorto,
    Fallo,
    /// Lleva un buen rato sin decir nada, con el turno en marcha.
    Callada,
    Acabado,
}

impl Razon {
    fn icono(self) -> IconName {
        match self {
            Self::Pregunta => IconName::MessageCircleQuestionMark,
            Self::SeCorto => IconName::Play,
            Self::Fallo => IconName::TriangleAlert,
            Self::Callada => IconName::Hourglass,
            Self::Acabado => IconName::Check,
        }
    }

    fn palabra(self) -> &'static str {
        match self {
            Self::Pregunta => t!("te espera"),
            Self::SeCorto => t!("se quedó a medias"),
            Self::Fallo => t!("ha fallado"),
            Self::Callada => t!("lleva un rato sin decir nada"),
            Self::Acabado => t!("ha terminado"),
        }
    }
}

struct Uno {
    id: u64,
    titulo: String,
    razon: Razon,
    dicho: String,
    cuando: u64,
}

pub(super) struct Lista {
    unos: Vec<Uno>,
    en: usize,
    foco: FocusHandle,
    percha: Percha,
    _al_irse: Subscription,
}

pub(super) enum AvisoLista {
    Cierra,
    Abre(u64),
}

impl EventEmitter<AvisoLista> for Lista {}

impl Lista {
    fn nueva(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        let _al_irse = cx.on_blur(&foco, window, |_, _, cx| cx.emit(AvisoLista::Cierra));
        Self { unos: vec![], en: 0, foco, percha: Percha::default(), _al_irse }
    }

    fn mueve(&mut self, abajo: bool, cx: &mut Context<Self>) {
        let cuantos = self.unos.len().max(1);
        self.en = (self.en.min(cuantos - 1) + if abajo { 1 } else { cuantos - 1 }) % cuantos;
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for Lista {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let en = self.en.min(self.unos.len().saturating_sub(1));
        let filas: Vec<_> = self
            .unos
            .iter()
            .enumerate()
            .map(|(n, uno)| {
                let renglon = Renglon {
                    icono: uno.razon.icono(),
                    nombre: recorta(&uno.titulo, 34).into(),
                    letras: vec![],
                    detalle: uno.dicho.clone().into(),
                    valor: hace(uno.cuando).into(),
                    marcado: None,
                };
                let id = uno.id;
                div()
                    .id(("te-necesita", id as usize))
                    .pulsable(format!("{} {}", uno.titulo, uno.razon.palabra()))
                    .cursor_pointer()
                    .on_mouse_move(cx.listener(move |este, _, _, cx| {
                        if este.en != n {
                            este.en = n;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(AvisoLista::Abre(id))))
                    .child(renglon.pinta(n == en, cx))
            })
            .collect();
        hoja(cx)
            .id("lista-te-necesita")
            .track_focus(&self.foco)
            .key_context("Input")
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.stop_propagation();
                cx.emit(AvisoLista::Cierra);
            }))
            .capture_action(cx.listener(|este, _: &MoveDown, _, cx| este.mueve(true, cx)))
            .capture_action(cx.listener(|este, _: &MoveUp, _, cx| este.mueve(false, cx)))
            .capture_action(cx.listener(|este, _: &Enter, _, cx| {
                cx.stop_propagation();
                let en = este.en.min(este.unos.len().saturating_sub(1));
                cx.emit(este.unos.get(en).map_or(AvisoLista::Cierra, |uno| AvisoLista::Abre(uno.id)));
            }))
            .on_mouse_down_out(cx.listener(|este, raton: &MouseDownEvent, _, cx| {
                // Su botón la cierra él: si no, el mismo toque la cerraría y la volvería a abrir.
                if !este.percha.sitio().is_some_and(|sitio| sitio.contains(&raton.position)) {
                    cx.emit(AvisoLista::Cierra);
                }
            }))
            .child(cabecera(t!("Ctrl J va al siguiente"), cx))
            .children(filas)
    }
}

impl Taller {
    /// Quién hace falta, con lo que más prisa tiene delante y, de lo mismo, lo que lleva más tiempo.
    pub(super) fn te_necesitan(&self, cx: &App) -> Vec<(u64, Razon)> {
        let mut todos: Vec<(Razon, u64, u64)> = self
            .memoria
            .hilos
            .iter()
            .filter_map(|hilo| {
                let charla = match self.vivos.get(&hilo.id) {
                    Some(Vivo::Charla(charla)) => Some(charla.read(cx)),
                    _ => None,
                };
                let se_corto = || AMedias::de(hilo.id, cx).is_some_and(|cortado| cortado.fin.is_none());
                let razon = match self.estado(hilo.id, cx) {
                    Estado::Espera => Razon::Pregunta,
                    Estado::Fallo => Razon::Fallo,
                    Estado::Lista => Razon::Acabado,
                    Estado::Trabaja if charla.is_some_and(|charla| charla.callada().is_some()) => Razon::Callada,
                    Estado::Duerme | Estado::Quieta if se_corto() => Razon::SeCorto,
                    _ => return None,
                };
                Some((razon, hilo.cuando, hilo.id))
            })
            .collect();
        todos.sort_unstable();
        todos.into_iter().map(|(razon, _, id)| (id, razon)).collect()
    }

    fn los_de_la_lista(&self, cx: &App) -> Vec<Uno> {
        let uno = |(id, razon): (u64, Razon)| {
            let charla = match self.vivos.get(&id) {
                Some(Vivo::Charla(charla)) => Some(charla.read(cx)),
                _ => None,
            };
            let dicho = match (razon, charla) {
                (Razon::Pregunta, Some(charla)) => charla.que_pide(),
                (Razon::Fallo, Some(charla)) => charla.por_que_ha_fallado(),
                (Razon::Acabado, Some(charla)) => charla.lo_ultimo(),
                (Razon::Callada, Some(charla)) => {
                    charla.callada().map(|segundos| t!("Lleva {} sin decir nada", duracion(segundos)))
                }
                (Razon::SeCorto, _) => Some(t!("Se quedó a medias al cerrarse Lup").into()),
                _ => None,
            };
            let mayuscula = || {
                let mut letras = razon.palabra().chars();
                letras.next().map(|una| una.to_uppercase().chain(letras).collect::<String>()).unwrap_or_default()
            };
            let cuando = self.guardado(id).map_or(0, |hilo| hilo.cuando);
            Uno { id, titulo: self.titulo(id, cx), razon, dicho: dicho.unwrap_or_else(mayuscula), cuando }
        };
        self.te_necesitan(cx).into_iter().filter(|(id, _)| !self.se_mira(*id)).map(uno).collect()
    }

    /// El botón de la barra. Con uno solo se va derecho a él; con varios sale la lista.
    pub(super) fn boton_te_necesita(&self, muy_estrecha: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.t();
        let quienes: Vec<(u64, Razon)> = self.te_necesitan(cx).into_iter().filter(|(id, _)| !self.se_mira(*id)).collect();
        let pregunta = quienes.iter().any(|(_, razon)| *razon == Razon::Pregunta);
        let solo_preguntan = quienes.iter().all(|(_, razon)| *razon == Razon::Pregunta);
        let letrero = match quienes.as_slice() {
            [] => return None,
            [_] if muy_estrecha && pregunta => t!("Te espera").to_string(),
            [_] if muy_estrecha => t!("Te necesita").to_string(),
            [(uno, razon)] => format!("{} {}", recorta(&self.titulo(*uno, cx), 28), razon.palabra()),
            varios if solo_preguntan => t!("Te esperan {}", varios.len()),
            varios => t!("Te necesitan {}", varios.len()),
        };
        // El azul es solo para cuando alguien espera algo de la persona.
        let (estado, tinta) = match (pregunta, quienes[0].1) {
            (true, _) => (Estado::Espera, t.azul_letra()),
            (_, Razon::Fallo) => (Estado::Fallo, t.lana_media()),
            _ => (Estado::Lista, t.lana_media()),
        };
        let percha = self.necesitan.as_ref().map(|(lista, _)| lista.read(cx).percha.clone());
        let boton = Button::new("espera")
            .ghost()
            .small()
            .accessibility_label(letrero.clone())
            .aria_expanded(percha.is_some())
            .child(div().h_flex().gap_2().text_color(tinta).child(glifo(estado, tinta, cx)).child(letrero))
            .on_click(cx.listener(|este, _, window, cx| este.abre_quien_te_necesita(window, cx)));
        let boton = if percha.is_none() { boton.tooltip(t!("Ir al siguiente que te necesita (Ctrl J)")) } else { boton };
        Some(colgador(percha, boton).flex_none().into_any_element())
    }

    fn abre_quien_te_necesita(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.necesitan.is_some() {
            return self.cierra_quien_te_necesita(window, cx);
        }
        if self.los_de_la_lista(cx).len() < 2 {
            return self.al_que_espera(&AlQueEspera, window, cx);
        }
        let lista = cx.new(|cx| Lista::nueva(window, cx));
        let oye = cx.subscribe_in(&lista, window, |este, _, aviso, window, cx| {
            este.cierra_quien_te_necesita(window, cx);
            if let AvisoLista::Abre(id) = aviso {
                este.abre_hilo(*id, false, window, cx);
            }
        });
        self.necesitan = Some((lista, oye));
        cx.notify();
    }

    fn cierra_quien_te_necesita(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((lista, _)) = self.necesitan.take() else { return };
        // Si el teclado ya se ha ido a otra parte, allí se queda.
        if lista.read(cx).foco.is_focused(window) {
            self.vuelve(window, cx);
        }
        cx.notify();
    }

    /// La lista, colgada de su botón. En el primer fotograma no sale: aún no se sabe dónde está.
    pub(super) fn quien_te_necesita(&self, cx: &mut Context<Self>) -> Option<Deferred> {
        let (lista, _) = self.necesitan.as_ref()?;
        let unos = self.los_de_la_lista(cx);
        lista.update(cx, |lista, _| lista.unos = unos);
        let sitio = lista.read(cx).percha.sitio()?;
        Some(deferred(Junto::a(sitio).con(lista.clone())))
    }

    /// El siguiente que hace falta, dando la vuelta.
    pub(super) fn a_quien_toca(&self, cx: &App) -> Option<u64> {
        let quienes: Vec<u64> = self.te_necesitan(cx).into_iter().map(|(id, _)| id).collect();
        el_siguiente(&quienes, quienes.iter().position(|id| self.se_mira(*id)))
    }
}

fn el_siguiente(quienes: &[u64], mirado: Option<usize>) -> Option<u64> {
    match mirado {
        Some(_) if quienes.len() < 2 => None,
        Some(este) => Some(quienes[(este + 1) % quienes.len()]),
        None => quienes.first().copied(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Razon, el_siguiente};

    #[test]
    fn la_tecla_va_dando_la_vuelta_por_los_que_hacen_falta() {
        assert_eq!(el_siguiente(&[], None), None);
        assert_eq!(el_siguiente(&[7, 8, 9], None), Some(7));
        assert_eq!(el_siguiente(&[7, 8, 9], Some(0)), Some(8));
        assert_eq!(el_siguiente(&[7, 8, 9], Some(2)), Some(7));
        // Ya se está en el único: no hay a dónde ir.
        assert_eq!(el_siguiente(&[7], Some(0)), None);
    }

    #[test]
    fn primero_el_que_pregunta_y_al_final_el_que_ha_acabado() {
        let mut razones = [Razon::Acabado, Razon::Callada, Razon::Fallo, Razon::SeCorto, Razon::Pregunta];
        razones.sort();
        assert_eq!(razones, [Razon::Pregunta, Razon::SeCorto, Razon::Fallo, Razon::Callada, Razon::Acabado]);
    }
}
