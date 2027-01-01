// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se repite en todas las partes de «Tu sistema»: tarjetas, preguntas de una línea, y leer y escribir sin parar
//! la ventana.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Selectable as _, Sizable as _, StyledExt as _};
use gpui_kit::*;

use crate::ias::Ia;
use crate::idioma::t;
use crate::tema::{ConTintes as _, FIJA};
use crate::tu_sistema::escribe::Pega;

/// Una parte de la ventana: sabe volver a mirar el disco y dónde contar lo que no ha salido.
pub trait SeMira: Sized + 'static {
    fn mira(&mut self, cx: &mut Context<Self>);
    fn no_ha_salido(&mut self, porque: Option<String>);

    /// Hace algo con los archivos sin parar la ventana y vuelve a mirar cómo han quedado.
    fn hace<R: Send + 'static>(
        cx: &mut Context<Self>,
        trabajo: impl FnOnce() -> Result<R, Pega> + Send + 'static,
        luego: impl FnOnce(&mut Self, R, &mut Context<Self>) + 'static,
    ) -> Task<()> {
        let trabajo = cx.background_spawn(async move { trabajo() });
        cx.spawn(async move |este, cx| {
            let hecho = trabajo.await;
            este.update(cx, |este, cx| {
                match hecho {
                    Ok(dicho) => {
                        este.no_ha_salido(None);
                        luego(este, dicho, cx);
                    }
                    Err(pega) => este.no_ha_salido(Some(pega.dicha().into())),
                }
                este.mira(cx);
                cx.notify();
            })
            .ok();
        })
    }
}

pub fn tarjeta(cx: &App) -> Div {
    let t = cx.t();
    div().v_flex().flex_none().gap(px(8.)).p(px(12.)).rounded(crate::tema::esquina(10.)).border_1().border_color(t.hebra()).bg(t.hondo())
}

/// El nombre de un grupo de filas.
pub fn grupo(nombre: impl Into<SharedString>) -> Div {
    div().flex_none().pt(px(8.)).text_sm().font_weight(FontWeight::SEMIBOLD).child(nombre.into())
}

pub fn tenue(texto: impl Into<SharedString>, cx: &App) -> Div {
    div().text_sm().line_height(rems(1.35)).text_color(cx.t().lana_tenue()).child(texto.into())
}

/// Algo que no ha salido, con su porqué.
pub fn fallo(porque: impl Into<SharedString>, cx: &App) -> Div {
    let t = cx.t();
    div()
        .flex()
        .flex_none()
        .gap(px(8.))
        .text_sm()
        .line_height(rems(1.35))
        .text_color(t.grana())
        .child(Icon::new(IconName::CircleAlert).size(px(15.)).flex_none().mt(px(2.)))
        .child(div().min_w_0().child(porque.into()))
}

/// Un texto de un archivo, como está escrito: las primeras líneas, y cuántas quedan.
pub fn de_archivo(texto: &str, tope: usize, cx: &App) -> Div {
    let t = cx.t();
    let quedan = texto.lines().count().saturating_sub(tope);
    let lineas = texto.lines().take(tope).map(|linea| {
        let linea = if linea.is_empty() { " " } else { linea };
        div().min_h(rems(1.2)).truncate().child(linea.to_string())
    });
    div()
        .v_flex()
        .flex_none()
        .min_w_0()
        .overflow_hidden()
        .px(px(10.))
        .py(px(7.))
        .rounded(crate::tema::esquina(7.))
        .bg(t.pulsado().opacity(0.55))
        .font_family(FIJA)
        .text_size(rems(0.78))
        .line_height(rems(1.2))
        .text_color(t.lana_media())
        .children(lineas)
        .children((quedan > 0).then(|| {
            let mas = if quedan == 1 { t!("y una línea más").into() } else { t!("y {quedan} líneas más") };
            div().text_color(t.lana_tenue()).child(mas)
        }))
}

/// Un botón de icono, pequeño, para el final de una fila.
pub fn gesto(id: impl Into<ElementId>, icono: IconName, nombre: impl Into<SharedString>) -> Button {
    crate::piezas::boton(id, icono, nombre).xsmall()
}

/// Elegir una de unas pocas, todas a la vista.
pub fn segmentos(
    id: &'static str,
    cuales: Vec<(SharedString, bool)>,
    al_elegir: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> Div {
    let t = cx.t();
    div()
        .h_flex()
        .flex_wrap()
        .flex_none()
        .p(px(2.))
        .gap(px(2.))
        .rounded(crate::tema::esquina(9.))
        .border_1()
        .border_color(t.hebra())
        .children(cuales.into_iter().enumerate().map(|(n, (nombre, aqui))| {
            let al_elegir = al_elegir.clone();
            Button::new((id, n))
                .ghost()
                .small()
                .selected(aqui)
                .label(nombre)
                .rounded(crate::tema::esquina(7.))
                .text_color(if aqui { t.lana() } else { t.lana_tenue() })
                .on_click(move |_, window, cx| al_elegir(n, window, cx))
        }))
}

/// «Claude, Codex y Grok».
pub fn nombradas(ias: &[Ia]) -> String {
    let nombres: Vec<&str> = ias.iter().map(|ia| ia.nombre()).collect();
    match nombres.split_last() {
        None => String::new(),
        Some((sola, [])) => sola.to_string(),
        Some((ultima, antes)) => {
            // Delante de «i» se dice «e»; ninguna empieza así.
            t!("{} y {ultima}", antes.join(", "))
        }
    }
}

/// Antes de quitar algo: qué se quita, qué pasa y dos botones, en el sitio de la fila.
pub fn pregunta(
    dice: impl Into<SharedString>,
    detalle: impl Into<SharedString>,
    hazlo: impl Into<SharedString>,
    si: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    no: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    tarjeta(cx)
        .child(div().line_height(rems(1.35)).font_weight(FontWeight::SEMIBOLD).child(dice.into()))
        .child(tenue(detalle, cx))
        .child(
            div()
                .h_flex()
                .gap(px(6.))
                .child(Button::new("si").small().primary().label(hazlo.into()).on_click(si))
                .child(Button::new("no").small().ghost().label(t!("Dejarlo")).on_click(no)),
        )
}

#[cfg(test)]
mod pruebas {
    use super::nombradas;
    use crate::ias::Ia;

    #[test]
    fn se_nombran_como_se_habla() {
        assert_eq!(nombradas(&[]), "");
        assert_eq!(nombradas(&[Ia::Claude]), "Claude");
        assert_eq!(nombradas(&[Ia::Claude, Ia::Codex, Ia::Grok]), "Claude, Codex y Grok");
    }
}
