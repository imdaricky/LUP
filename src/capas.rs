// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La ventana va por capas. Al fondo, la duna. Encima, lo quieto: se guarda pintado y solo se rehace si cambia algo suyo.
//! Y por delante, lo que se mueve: se vuelve a pintar a cada paso, sin calcular nada de lo de debajo.
//!
//! Quien lleva dentro algo que se mueve le guarda el sitio al colocarse, y sale encima con el recorte que tenía
//! allí. Por delante de las dos va lo que se pinta con `deferred`: los menús, las listas y el buscador.
//!
//! Al reaprovechar lo quieto, el motor gráfico se olvida de los mandos de la ventana: dónde se agranda, se
//! minimiza, se cierra y se coge para moverla. Por eso se los vuelve a decir la capa de encima, a cada paso.

use std::rc::Rc;

use gpui_kit::base::cached_unless_a11y;
use gpui_kit::*;

use crate::duna::Duna;
use crate::tema::ConTintes as _;

type Pinta = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Default)]
struct Encima {
    /// Lo que se mueve y está a la vista, cada cosa con su recorte.
    pintan: Vec<(ContentMask<Pixels>, Pinta)>,
    /// La barra de la ventana, sin los tres botones de la derecha.
    barra: Option<Bounds<Pixels>>,
}

impl Global for Encima {}

/// Lo quieto empieza a rehacerse: lo que siga a la vista volverá a guardar su sitio.
pub fn empieza(cx: &mut App) {
    *cx.default_global::<Encima>() = Encima::default();
}

/// Se llama al colocar lo quieto. A partir de ahí, `pinta` sale encima a cada paso.
pub fn encima(pinta: impl Fn(&mut Window, &mut App) + 'static, window: &Window, cx: &mut App) {
    let recorte = window.content_mask();
    cx.default_global::<Encima>().pintan.push((recorte, Rc::new(pinta)));
}

/// Se pone dentro de la barra de la ventana, llenándola: guarda dónde está.
pub fn sitio_de_la_barra() -> impl IntoElement {
    canvas(|caja, _, cx| cx.default_global::<Encima>().barra = Some(caja), |_, _, _, _| {}).absolute().inset_0()
}

/// Los mandos de la ventana: la barra, para moverla, y lo que queda a su derecha, a partes iguales entre los tres
/// botones que pone `TitleBar`.
fn mandos(barra: Bounds<Pixels>, ancho: Pixels) -> [(WindowControlArea, Bounds<Pixels>); 4] {
    let cada = (ancho - barra.right()) / 3.;
    let boton = |cual: f32| {
        Bounds::new(point(barra.right() + cada * cual, barra.top()), size(cada, barra.size.height))
    };
    [
        (WindowControlArea::Drag, barra),
        (WindowControlArea::Min, boton(0.)),
        (WindowControlArea::Max, boton(1.)),
        (WindowControlArea::Close, boton(2.)),
    ]
}

/// Si la ventana es la que tiene delante la persona. En las pruebas va fuera de la pantalla, y el guion puede decir
/// que sí.
pub fn esta_delante(window: &Window) -> bool {
    window.is_window_active() || (cfg!(feature = "manejo") && std::env::var_os("LUP_DELANTE").is_some())
}

pub struct Capas {
    debajo: AnyView,
}

impl Capas {
    pub fn sobre(debajo: impl Into<AnyView>) -> Self {
        Self { debajo: debajo.into() }
    }
}

impl Render for Capas {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entera = StyleRefinement::default().size_full();
        let coloca = |_, window: &mut Window, cx: &mut App| {
            let barra = cx.default_global::<Encima>().barra;
            barra.map(|barra| {
                mandos(barra, window.viewport_size().width)
                    .map(|(mando, caja)| (mando, window.insert_hitbox(caja, HitboxBehavior::Normal)))
            })
        };
        let pinta = |_, puestos: Option<[(WindowControlArea, Hitbox); 4]>, window: &mut Window, cx: &mut App| {
            for (mando, caja) in puestos.into_iter().flatten() {
                window.insert_window_control_hitbox(mando, caja);
            }
            for (recorte, pinta) in cx.default_global::<Encima>().pintan.clone() {
                window.with_content_mask(Some(recorte), |window| pinta(window, cx));
            }
        };
        div()
            .relative()
            .size_full()
            .bg(cx.t().pano())
            .children(cx.t().duna.map(|luces| Duna::fondo(luces, window, cx)))
            .child(cached_unless_a11y(self.debajo.clone(), entera, window))
            .child(canvas(coloca, pinta).absolute().inset_0())
            .children(cx.t().duna.and_then(|luces| Duna::delante(luces, cx)))
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{Bounds, WindowControlArea, point, px, size};

    use super::mandos;

    #[test]
    fn los_botones_se_reparten_lo_que_deja_la_barra() {
        let barra = Bounds::new(point(px(12.), px(0.)), size(px(1470.), px(39.)));
        let cual = |x: f32| {
            mandos(barra, px(1584.)).into_iter().find(|(_, caja)| caja.contains(&point(px(x), px(20.)))).map(|(que, _)| que)
        };
        assert_eq!(cual(700.), Some(WindowControlArea::Drag));
        for (desde_la_derecha, boton) in
            [(85., WindowControlArea::Min), (51., WindowControlArea::Max), (17., WindowControlArea::Close)]
        {
            assert_eq!(cual(1584. - desde_la_derecha), Some(boton));
        }
        assert_eq!(cual(1583.5), Some(WindowControlArea::Close));
    }
}
