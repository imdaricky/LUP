// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Buscar en internet y abrir una página: una línea con lo que busca y los sitios que han salido, que se abre.

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::leido::{Pagina, nombradas, paginas, sitio_de};
use super::{Conversacion, ha_fallado};
use crate::charla::Paso;
use crate::motor::texto;
use crate::piezas::{Pulsable as _, boton};
use crate::tema::ConTintes as _;

/// Los redondeles que caben en la línea sin que haya que contarlos.
const A_LA_VISTA: usize = 4;

/// La letra de un sitio en su redondel. El dibujo de verdad habría que ir a buscarlo a internet, y nadie lo ha pedido.
fn redondel(sitio: &str, cx: &App) -> Div {
    let t = cx.t();
    let letra = sitio.chars().find(|letra| letra.is_alphanumeric()).unwrap_or('·').to_uppercase().to_string();
    div()
        .h_flex()
        .justify_center()
        .flex_none()
        .size(px(20.))
        .rounded_full()
        .bg(t.pulsado())
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.lana())
        .child(letra)
}

impl Conversacion {
    pub(super) fn de_internet(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        if paso.nombre == "WebSearch" { self.busqueda_en_internet(ix, paso, cx) } else { self.pagina(ix, paso, cx) }
    }

    fn busqueda_en_internet(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let dicho = paso.resultado.as_ref().map_or("", |fin| fin.texto.as_str());
        let salen = if ha_fallado(paso) { vec![] } else { paginas(dicho) };
        // Las otras IA lo cuentan a su manera: sin la lista, se enseñan las páginas que nombra y también lo que haya dicho.
        let tal_cual = (salen.is_empty() && !dicho.trim().is_empty()).then(|| dicho.trim().to_string());
        let salen = if tal_cual.is_some() && !ha_fallado(paso) { nombradas(dicho) } else { salen };
        let se_abre = !salen.is_empty() || tal_cual.is_some();
        let abierta = se_abre && self.las_abiertas().contains(&ix);
        let mut sitios: Vec<&str> = vec![];
        for pagina in &salen {
            if !sitios.contains(&pagina.sitio.as_str()) {
                sitios.push(&pagina.sitio);
            }
        }
        let cuantas = match salen.len() {
            0 => None,
            1 => Some("Una página".to_string()),
            varias => Some(format!("{varias} páginas")),
        };
        let que = texto(&paso.entrada, "query").to_string();
        // Donde no cabe todo se queda lo que busca: que es en internet ya lo dice el icono.
        let justa = self.va_justa();
        let verbo = if justa { "Busca" } else { "Busca en internet" };
        let cabeza = self
            .cabeza(ix, paso, IconName::Globe, se_abre, (verbo, que, None), cx)
            .when(!justa, |fila| fila.child(div().h_flex().flex_none().children(sitios.iter().take(A_LA_VISTA).enumerate().map(|(n, sitio)| {
                // Montados uno sobre otro, con el borde del color de debajo: ocupan poco y se ve que son varios.
                redondel(sitio, cx).size(px(22.)).border_2().border_color(t.hondo()).when(n > 0, |uno| uno.ml(px(-6.)))
            }))))
            .children(cuantas.map(|cuantas| div().flex_none().text_color(t.lana_tenue()).child(cuantas)))
            .when(se_abre, |fila| fila.child(self.flecha(abierta, cx)));
        self.ventanita(cx)
            .child(cabeza)
            .when(abierta, |caja| {
                let todas = salen.iter().enumerate().map(|(n, pagina)| self.fila_de_una_pagina(ix, n, pagina, cx));
                caja.child(
                    self.todo("paginas", ix)
                        .border_t_1()
                        .border_color(t.hebra())
                        .py_1()
                        .children(todas.collect::<Vec<_>>())
                        .children(tal_cual.map(|dicho| {
                            div().px_3().py_1().text_sm().text_color(t.lana_media()).child(self.marcado.llano(dicho, cx))
                        })),
                )
            })
            .into_any_element()
    }

    fn fila_de_una_pagina(&self, ix: usize, n: usize, pagina: &Pagina, cx: &App) -> AnyElement {
        let t = cx.t();
        let (marcado, direccion) = (self.marcado.clone(), pagina.direccion.clone());
        div()
            .id(SharedString::from(format!("pagina-{ix}-{n}")))
            .pulsable(format!("Abrir en el navegador: {}", pagina.titulo))
            .h_flex()
            .gap_2()
            .h(px(32.))
            .px_3()
            .text_sm()
            .cursor_pointer()
            .hover(|fila| fila.bg(t.roce()))
            .child(redondel(&pagina.sitio, cx))
            .child(div().min_w_0().truncate().child(self.marcado.llano(pagina.titulo.clone(), cx).con_mano(true)))
            .child(div().flex_1())
            .child(div().flex_none().max_w(relative(0.4)).truncate().text_color(t.lana_tenue()).child(pagina.sitio.clone()))
            .on_click(move |_, _, cx| {
                if !marcado.ha_arrastrado() {
                    cx.open_url(&direccion);
                }
            })
            .into_any_element()
    }

    fn pagina(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let direccion = texto(&paso.entrada, "url").to_string();
        let sitio = sitio_de(&direccion);
        let detras = sitio.as_ref().and_then(|_| {
            let (_, camino) = direccion.split_once("://")?.1.split_once('/')?;
            (!camino.is_empty()).then(|| format!("/{camino}"))
        });
        let dicho = paso.resultado.as_ref().map(|fin| fin.texto.trim().to_string()).filter(|dicho| !dicho.is_empty());
        let abierta = dicho.is_some() && self.las_abiertas().contains(&ix);
        // Solo páginas: una IA no puede abrir otros programas con una dirección.
        let sale = sitio.is_some().then(|| {
            let direccion = direccion.clone();
            div().flex_none().opacity(0.).group_hover("paso", |boton| boton.opacity(1.)).child(
                boton(("sale", ix), IconName::ExternalLink, "Abrir en el navegador").on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    cx.open_url(&direccion);
                }),
            )
        });
        let nombre = sitio.unwrap_or(direccion);
        let cabeza = self
            .cabeza(ix, paso, IconName::Globe, dicho.is_some(), ("Abre", nombre, detras), cx)
            .children(sale)
            .when(dicho.is_some(), |fila| fila.child(self.flecha(abierta, cx)));
        self.ventanita(cx)
            .child(cabeza)
            .children(dicho.filter(|_| abierta).map(|dicho| {
                self.todo("pagina", ix).border_t_1().border_color(t.hebra()).child(
                    div()
                        .px_3()
                        .py_2()
                        .text_sm()
                        .line_height(relative(1.55))
                        .text_color(t.lana_media())
                        .child(self.marcado.llano(dicho, cx)),
                )
            }))
            .into_any_element()
    }
}
