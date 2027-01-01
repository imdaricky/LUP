// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La memoria del proyecto, desde un chat: las notas con las que empieza, «Recordar esto» y lo que propone la IA. Nada se
//! guarda sin que la persona diga que sí.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::limpio::juntas;
use super::piezas::ANCHO;
use super::{AvisoHilo, Conversacion};
use crate::charla::Pieza;
use crate::enlace::secretos;
use crate::idioma::t;
use crate::largos::marcas::sin_ellas;
use crate::piezas::boton;
use crate::recuerdos::{Apuntada, LARGO, Recuerdos, al_empezar, de_quien};
use crate::tema::ConTintes as _;

/// Las que espera a que se conteste. Más no es proponer: es dar la lata.
const A_LA_VEZ: usize = 3;

#[derive(Default)]
pub(super) struct Recuerda {
    propone: Vec<String>,
    /// Cómo ha ido lo último que se ha querido recordar.
    dicho: Option<&'static str>,
}

fn con_cuantas(cuantas: usize) -> String {
    match cuantas {
        1 => t!("Empieza sabiendo una nota de la memoria del proyecto.").into(),
        _ => t!("Empieza sabiendo {cuantas} notas de la memoria del proyecto."),
    }
}

impl Conversacion {
    /// Con el primer mensaje de una conversación. Se dice en el chat: no va nada a escondidas.
    pub(super) fn empieza_recordando(&mut self, pide: &str, cx: &mut Context<Self>) {
        let (proyecto, recuerdos) = (de_quien(&self.hilo.proyecto, cx), Recuerdos::puestos(cx));
        let notas = recuerdos.para(&proyecto, pide);
        if notas.is_empty() {
            return;
        }
        self.hilo.mudado = juntas([self.hilo.mudado.take(), Some(al_empezar(&notas, self.hilo.ia))]);
        self.nueva_pieza(Pieza::Aviso(con_cuantas(notas.len())), cx);
    }

    pub(super) fn le_propone(&mut self, dicho: &str, cx: &mut Context<Self>) {
        let dicho = secretos::tapa(dicho.split_whitespace().collect::<Vec<_>>().join(" ").as_str());
        let (proyecto, recuerdos) = (de_quien(&self.hilo.proyecto, cx), Recuerdos::puestos(cx));
        let ya = |texto: &str| texto.to_lowercase() == dicho.to_lowercase();
        let repetida = recuerdos.notas(&proyecto).iter().any(|nota| ya(&nota.texto)) || self.recuerda.propone.iter().any(|una| ya(una));
        let cabe = !dicho.is_empty() && dicho.chars().count() <= LARGO && self.recuerda.propone.len() < A_LA_VEZ;
        if cabe && !repetida && recuerdos.se_usa(&proyecto) {
            self.recuerda.propone.push(dicho);
            cx.notify();
        }
    }

    /// Lo contestado, o lo que ya no viene a cuento al seguir hablando.
    pub(super) fn olvida_lo_recordado(&mut self) {
        self.recuerda.dicho = None;
    }

    fn contesta_a_lo_propuesto(&mut self, si: bool, cx: &mut Context<Self>) {
        if self.recuerda.propone.is_empty() {
            return;
        }
        let dicho = self.recuerda.propone.remove(0);
        if si {
            let (proyecto, ia) = (de_quien(&self.hilo.proyecto, cx), self.hilo.ia);
            let como = Recuerdos::cambia(cx, |recuerdos| recuerdos.apunta(&proyecto, &dicho, Some(ia)));
            self.recuerda.dicho = Some(como.dicho());
        }
        cx.notify();
    }

    /// Lo marcado, o el mensaje entero. Si es largo, se abre la memoria para dejarlo en una frase.
    fn quiere_recordar(&mut self, texto: &str, cx: &mut Context<Self>) {
        let proyecto = de_quien(&self.hilo.proyecto, cx);
        match Recuerdos::cambia(cx, |recuerdos| recuerdos.apunta(&proyecto, texto, None)) {
            Apuntada::Larga => cx.emit(AvisoHilo::Memoria(texto.trim().into())),
            como => self.recuerda.dicho = Some(como.dicho()),
        }
        cx.notify();
    }

    pub(super) fn recordar_al_menu(
        este: &WeakEntity<Self>,
        menu: PopupMenu,
        marcado: Option<String>,
        pieza: Option<usize>,
        cx: &App,
    ) -> PopupMenu {
        let del_mensaje = || {
            este.read_with(cx, |este, _| match este.la_charla().piezas.get(pieza?) {
                Some(Pieza::Persona { texto, .. } | Pieza::Respuesta { texto, .. }) => Some(sin_ellas(texto).into_owned()),
                _ => None,
            })
            .ok()
            .flatten()
        };
        let Some(texto) = marcado.or_else(del_mensaje).filter(|texto| !texto.trim().is_empty()) else { return menu };
        let este = este.clone();
        menu.item(PopupMenuItem::new(t!("Recordar esto en el proyecto")).icon(Icon::new(IconName::BookmarkPlus)).on_click(
            move |_, _, cx| {
                este.update(cx, |este, cx| este.quiere_recordar(&texto, cx)).ok();
            },
        ))
    }

    /// Encima del cuadro: lo que propone, o cómo ha ido.
    pub(super) fn lo_de_recordar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.t();
        let fila = || {
            let fila = div().h_flex().flex_wrap().w_full().max_w(ANCHO).min_h(px(28.)).py(px(3.)).gap_x_2().gap_y_1();
            fila.text_sm().line_height(rems(1.35)).text_color(t.lana_tenue())
        };
        if let Some(propuesta) = self.recuerda.propone.first() {
            let si = Button::new("recuerda-lo-propuesto").outline().xsmall().label(t!("Recordar"));
            let no = Button::new("no-lo-recuerdes").ghost().xsmall().label(t!("No"));
            let dicho = div().min_w_0().child(t!("Propone recordar: «{propuesta}»"));
            let botones = div()
                .h_flex()
                .flex_none()
                .gap_1()
                .child(si.on_click(cx.listener(|este, _, _, cx| este.contesta_a_lo_propuesto(true, cx))))
                .child(no.on_click(cx.listener(|este, _, _, cx| este.contesta_a_lo_propuesto(false, cx))));
            return Some(fila().child(dicho).child(botones).into_any_element());
        }
        let dicho = self.recuerda.dicho?;
        let ver = Button::new("ve-la-memoria").ghost().xsmall().label(t!("Ver las notas"));
        let ver = ver.on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoHilo::Memoria(String::new()))));
        let cierra = boton("cierra-lo-recordado", IconName::X, t!("Cerrar")).xsmall().on_click(cx.listener(|este, _, _, cx| {
            este.recuerda.dicho = None;
            cx.notify();
        }));
        Some(fila().child(div().min_w_0().child(dicho)).child(ver).child(cierra).into_any_element())
    }
}

#[cfg(test)]
mod pruebas {
    use super::con_cuantas;

    #[test]
    fn dice_con_cuantas_notas_empieza() {
        assert_eq!(con_cuantas(1), "Empieza sabiendo una nota de la memoria del proyecto.");
        assert_eq!(con_cuantas(4), "Empieza sabiendo 4 notas de la memoria del proyecto.");
    }
}
