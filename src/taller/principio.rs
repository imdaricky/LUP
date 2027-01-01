// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La pantalla del principio, a la que se vuelve con el lobo: un piso encima de la mesa. Debajo sigue todo como
//! estaba, y a lo que no se ve no le puede llegar ni una tecla.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::{AlPrincipio, Escapa, Puesto, Taller};
use crate::idioma::t;
use crate::lanzador::Lanzador;
use crate::tema::ConTintes as _;

impl Taller {
    /// Con el lobo, con Alt+Inicio o desde el buscador. Si en la mesa solo está el lanzador, ya se está en él.
    pub(super) fn al_principio(&mut self, _: &AlPrincipio, window: &mut Window, cx: &mut Context<Self>) {
        (self.paleta, self.visor) = (None, None);
        let comparaba = self.comparando.take().is_some();
        let ya_estaba = self.mesa.tapada() && !comparaba;
        self.mesa.tapa(Puesto::es_el_lanzador);
        if self.mesa.tapada() && !ya_estaba {
            let lanzador = self.el_lanzador(window, cx);
            lanzador.update(cx, |lanzador, cx| lanzador.entra(cx));
            self.ha_mirado(&Puesto::Lanzador(lanzador), window, cx);
        }
        self.vuelve(window, cx);
    }

    /// Esc, cuando no es de nadie más: deja como estaba el nombre que se estaba cambiando, o sale del principio.
    pub(super) fn al_escapar(&mut self, _: &Escapa, window: &mut Window, cx: &mut Context<Self>) {
        let hay_ventana = [self.agentes.is_some(), self.ayuda.is_some(), self.tu_sistema.is_some(), self.hoja.is_some()].contains(&true);
        if self.paleta.is_some() || hay_ventana || self.movil.con_panel() {
            // El buscador la oye y la deja seguir, pero era para cerrarlo a él.
            return;
        }
        if self.visor.take().is_some() || self.letra.take().is_some() || self.renombra.take().is_some() {
            self.vuelve(window, cx);
        } else if self.deja_de_nombrar(window, cx) {
        } else if self.mesa.tapada() {
            self.deja_el_principio(window, cx);
        } else {
            cx.propagate();
        }
    }

    /// Vuelve a lo que se tenía, que sigue como estaba.
    pub(super) fn deja_el_principio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.mesa.activo().map(|hueco| hueco.id) {
            self.enfoca(id, window, cx);
        }
    }

    /// No se pinta lo de debajo: así tampoco se le puede dar con el ratón ni llegar con el tabulador.
    pub(super) fn pinta_el_principio(&self, lanzador: Entity<Lanzador>, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        div()
            .relative()
            .size_full()
            .bg(t.nada())
            .child(lanzador)
            // Lo de debajo no se entera: ahí puede haber una conversación que también se pulsa.
            .child(div().absolute().top(px(8.)).left(px(8.)).occlude().child(
                Button::new("vuelve")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::ArrowLeft))
                    .accessibility_label(t!("Volver a lo que tenías"))
                    .child(
                        div()
                            .h_flex()
                            .gap_3()
                            .text_color(t.lana_media())
                            .child(t!("Volver a lo que tenías"))
                            .child(div().text_xs().text_color(t.lana_tenue()).child("Esc")),
                    )
                    .on_click(cx.listener(|este, _, window, cx| este.deja_el_principio(window, cx))),
            ))
            .into_any_element()
    }
}
