// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Buscar en los archivos: qué se busca, en cuántos ha salido y en cuáles. El volcado, solo si no se entiende.

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::leido::{Hallado, hallados};
use super::{Conversacion, ha_fallado};
use crate::charla::Paso;
use crate::conversacion::AvisoHilo;
use crate::conversacion::piezas::fijo;
use crate::idioma::t;
use crate::motor::herramienta::nombre_de_archivo;
use crate::motor::texto;
use crate::piezas::{Pulsable as _, ruta_corta};
use crate::red;
use crate::tema::ConTintes as _;

/// Con más, la lista no se lee: se dice cuántos faltan.
const TOPE: usize = 200;

/// «En 3 archivos», «No ha salido», «En un archivo, 12 veces».
fn en_cuantos(hallados: &[Hallado]) -> String {
    let veces: Option<usize> = hallados.iter().map(|uno| uno.veces).sum();
    let veces = veces.filter(|veces| *veces > hallados.len()).map(|veces| t!(", {veces} veces")).unwrap_or_default();
    match hallados.len() {
        0 => t!("No ha salido nada").into(),
        1 => t!("En un archivo{veces}"),
        varios => t!("En {varios} archivos{veces}"),
    }
}

impl Conversacion {
    pub(super) fn buscado(&mut self, ix: usize, paso: &Paso, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let (como, en) = (texto(&paso.entrada, "output_mode"), texto(&paso.entrada, "path"));
        let dicho = paso.resultado.as_ref().filter(|_| !ha_fallado(paso)).map(|fin| fin.texto.as_str());
        let salen = dicho.and_then(|dicho| hallados(dicho, como, en));
        let salida = paso.resultado.as_ref().map(|fin| fin.texto.trim()).filter(|dicho| !dicho.is_empty());
        let se_abre = salen.as_ref().map_or(salida.is_some(), |salen| !salen.is_empty());
        let abierta = se_abre && self.las_abiertas().contains(&ix);
        let que = texto(&paso.entrada, "pattern").to_string();
        // Los primeros ya dicen por dónde va; la lista entera, al abrir.
        let nombres = salen.as_ref().map(|salen| {
            salen.iter().take(4).map(|uno| nombre_de_archivo(&uno.ruta)).collect::<Vec<_>>().join(", ")
        });
        let cabeza = self
            .cabeza(ix, paso, IconName::Search, se_abre, (t!("Busca"), que, nombres.filter(|nombres| !nombres.is_empty())), cx)
            .children(salen.as_ref().map(|salen| div().flex_none().text_color(t.lana_tenue()).child(en_cuantos(salen))))
            .when(se_abre, |fila| fila.child(self.flecha(abierta, cx)));
        let tal_cual = salen.is_none().then_some(salida).flatten().map(str::to_string);
        self.ventanita(cx)
            .child(cabeza)
            .when(abierta, |caja| {
                let salen = salen.unwrap_or_default();
                let faltan = salen.len().saturating_sub(TOPE);
                let filas: Vec<_> =
                    salen.iter().take(TOPE).enumerate().map(|(n, uno)| self.fila_de_un_hallado(ix, n, uno, cx)).collect();
                caja.child(
                    self.todo("hallados", ix)
                        .border_t_1()
                        .border_color(t.hebra())
                        .when(!filas.is_empty(), |todo| todo.py_1())
                        .children(filas)
                        .when(faltan > 0, |todo| {
                            todo.child(div().px_3().py_1().text_xs().text_color(t.lana_tenue()).child(t!("Y {faltan} más.")))
                        })
                        .children(tal_cual.map(|dicho| fijo(self.marcado.llano(dicho, cx), t.lana_media(), cx))),
                )
            })
            .into_any_element()
    }

    fn fila_de_un_hallado(&self, ix: usize, n: usize, uno: &Hallado, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let nombre = nombre_de_archivo(&uno.ruta);
        let corta = ruta_corta(&uno.ruta, &self.hilo.proyecto).replace('\\', "/");
        let ruta = red::desde(&self.hilo.proyecto, &uno.ruta);
        // Los nombres largos pueden acabar igual: la carpeta va detrás, más tenue.
        let carpeta = corta.strip_suffix(&nombre).map(|carpeta| carpeta.trim_end_matches('/').to_string());
        div()
            .id(SharedString::from(format!("hallado-{ix}-{n}")))
            .pulsable(t!("Abrir {corta}"))
            .h_flex()
            .gap_2()
            .h(px(28.))
            .px_3()
            .text_sm()
            .cursor_pointer()
            .hover(|fila| fila.bg(t.roce()))
            .child(div().flex_none().child(self.marcado.llano(nombre, cx).con_mano(true)))
            .children(carpeta.map(|carpeta| div().min_w_0().truncate().text_color(t.lana_tenue()).child(carpeta)))
            .child(div().flex_1())
            .children(uno.veces.map(|veces| {
                let dicho = if veces == 1 { t!("Una vez").to_string() } else { t!("{veces} veces") };
                div().flex_none().text_xs().text_color(t.lana_tenue()).child(dicho)
            }))
            .on_click(cx.listener(move |este, _, _, cx| {
                if let Some(ruta) = ruta.as_ref().filter(|ruta| !este.marcado.ha_arrastrado() && ruta.is_file()) {
                    cx.emit(AvisoHilo::Archivo(ruta.clone(), None));
                }
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Hallado, en_cuantos};

    #[test]
    fn se_dice_en_cuantos_archivos_y_cuantas_veces_si_se_sabe() {
        let con = |veces: &[Option<usize>]| {
            en_cuantos(&veces.iter().map(|veces| Hallado { ruta: "a".into(), veces: *veces }).collect::<Vec<_>>())
        };
        assert_eq!(con(&[]), "No ha salido nada");
        assert_eq!(con(&[None]), "En un archivo");
        assert_eq!(con(&[Some(12)]), "En un archivo, 12 veces");
        assert_eq!(con(&[Some(1), Some(1)]), "En 2 archivos");
        assert_eq!(con(&[Some(3), Some(1), None]), "En 3 archivos");
    }
}
