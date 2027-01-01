// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una orden, como un terminal pequeño: lo que se ha mandado, lo último que ha dicho y si ha ido bien.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::codigo::{Renglon, renglones};
use super::colores::Lengua;
use super::leido::{como_acabo, las_ultimas};
use super::{Conversacion, ha_fallado};
use crate::charla::Paso;
use crate::conversacion::piezas::fijo;
use crate::motor::herramienta::{describe, orden_entera};
use crate::tema::ConTintes as _;

/// Lo que se ve sin abrir: de una que falla, algo más, que es donde está el porqué.
const DE_LA_ORDEN: usize = 2;
const DE_LO_QUE_DICE: usize = 3;
const SI_FALLA: usize = 7;

impl Conversacion {
    pub(super) fn orden(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let que = describe(&paso.nombre, &paso.entrada);
        let orden = orden_entera(&paso.nombre, &paso.entrada).unwrap_or_default();
        let (fin, mal) = (paso.resultado.as_ref(), ha_fallado(paso));
        let (numero, dicho) = como_acabo(fin.map_or("", |fin| fin.texto.as_str()));
        let (ultimas, todas) = las_ultimas(dicho, if mal { SI_FALLA } else { DE_LO_QUE_DICE });
        let de_la_orden: Vec<&str> = orden.trim().lines().collect();
        let negado = fin.is_some_and(|fin| fin.es_un_no());
        let falta = de_la_orden.len() > DE_LA_ORDEN || todas > ultimas.len();
        let abierta = falta && self.las_abiertas().contains(&ix);
        // Sin descripción, lo que hace es la propia orden, y ya sale debajo.
        let nombre = if que.objeto.starts_with(de_la_orden.first().copied().unwrap_or("\0").trim_end()) { "una orden".into() } else { que.objeto };
        let bien = fin.is_some() && !mal && !negado;
        let cabeza = self
            .cabeza(ix, paso, IconName::SquareTerminal, falta, (&que.verbo, nombre, None), cx)
            .when_some(numero.filter(|_| mal), |fila, numero| {
                fila.child(div().flex_none().text_color(t.lana_tenue()).child(format!("Código {numero}")))
            })
            .when(bien, |fila| {
                fila.child(
                    div()
                        .h_flex()
                        .flex_none()
                        .gap_1()
                        .text_color(t.lana_tenue())
                        .child(Icon::new(IconName::Check).xsmall())
                        .child("Bien"),
                )
            });
        let a_la_vista = if abierta { de_la_orden.len() } else { DE_LA_ORDEN };
        let mandada: Vec<Renglon> = de_la_orden.iter().take(a_la_vista).map(|linea| Renglon::llano(linea)).collect();
        // El «$» no es de la orden: ni se marca ni se copia.
        let mandada = div()
            .flex()
            .child(fijo_suelto().py_1().pl_3().text_color(t.lana_tenue()).child("$"))
            .child(div().flex_1().min_w_0().child(renglones(&mandada, Some(Lengua::de_ordenes()), &self.marcado, cx).pl(px(-4.))));
        let ver = if abierta { "Plegar".to_string() } else { format!("Ver las {} líneas", todas.max(de_la_orden.len())) };
        self.ventanita(cx)
            .child(cabeza)
            .child(if abierta { mandada.into_any_element() } else { mandada.overflow_hidden().into_any_element() })
            .when(abierta && !dicho.is_empty(), |caja| {
                caja.child(self.todo("dice", ix).child(fijo(self.marcado.llano(dicho.to_string(), cx), t.lana_media())))
            })
            .when(!abierta && !ultimas.is_empty() && !negado, |caja| {
                let lineas: Vec<Renglon> = ultimas.iter().map(|linea| Renglon::llano(linea)).collect();
                caja.child(renglones(&lineas, None, &self.marcado, cx).overflow_hidden().text_color(t.lana_media()))
            })
            .when(!falta, |caja| caja.pb(px(6.)))
            .when(falta, |caja| caja.child(self.ver_mas(ix, ver, cx)))
            .into_any_element()
    }
}

/// La letra de máquina, sin caja.
fn fijo_suelto() -> Div {
    div().font_family(crate::tema::FIJA).text_size(rems(0.8)).line_height(rems(1.25))
}
