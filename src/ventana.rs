// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Dónde se abre la ventana: donde se dejó, si ese sitio sigue existiendo.

use gpui_kit::{Bounds, Pixels, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ventana {
    /// Izquierda, arriba, ancho y alto cuando no está a pantalla completa.
    sitio: [f32; 4],
    entera: bool,
}

impl Ventana {
    pub fn de(ahora: WindowBounds) -> Self {
        let (caja, entera) = match ahora {
            WindowBounds::Windowed(caja) => (caja, false),
            WindowBounds::Maximized(caja) | WindowBounds::Fullscreen(caja) => (caja, true),
        };
        let sitio = [caja.origin.x, caja.origin.y, caja.size.width, caja.size.height].map(f32::from);
        Self { sitio, entera }
    }

    fn caja(self) -> Bounds<Pixels> {
        let [x, y, ancho, alto] = self.sitio.map(px);
        Bounds::new(point(x, y), size(ancho, alto))
    }
}

/// `pantallas`, con la principal delante.
pub fn donde(guardada: Option<Ventana>, pantallas: &[Bounds<Pixels>]) -> WindowBounds {
    if let Some(guardada) = guardada {
        let mut caja = guardada.caja();
        // Tiene que quedar a mano un buen trozo de la barra de arriba, o no habría de dónde cogerla.
        let barra = Bounds::new(caja.origin, size(caja.size.width, px(40.)));
        let a_mano = pantallas.iter().find(|pantalla| {
            let trozo = pantalla.intersect(&barra);
            trozo.size.width >= px(160.) && trozo.size.height >= px(24.)
        });
        if let Some(pantalla) = a_mano {
            // Con el centro fuera, el motor gráfico no respeta ni el sitio ni el tamaño: se arrima lo justo.
            if !pantallas.iter().any(|pantalla| pantalla.contains(&caja.center())) {
                caja.origin.x = caja.origin.x.min(pantalla.right() - caja.size.width).max(pantalla.left());
                caja.origin.y = caja.origin.y.min(pantalla.bottom() - caja.size.height).max(pantalla.top());
            }
            return if guardada.entera { WindowBounds::Maximized(caja) } else { WindowBounds::Windowed(caja) };
        }
    }
    let Some(pantalla) = pantallas.first() else { return WindowBounds::default() };
    let parte = |todo: Pixels, cuanta: f32, minimo: f32, maximo: f32| (todo * cuanta).max(px(minimo)).min(px(maximo)).min(todo);
    let medida = size(parte(pantalla.size.width, 0.72, 1100., 2400.), parte(pantalla.size.height, 0.86, 700., 1300.));
    WindowBounds::Windowed(Bounds::centered_at(pantalla.center(), medida))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn caja(x: f32, y: f32, ancho: f32, alto: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(ancho), px(alto)))
    }

    #[test]
    fn se_abre_donde_se_dejo() {
        let pantallas = [caja(0., 0., 3440., 1440.)];
        for ahora in [WindowBounds::Windowed(caja(900., 80., 1500., 900.)), WindowBounds::Maximized(caja(10., 10., 1200., 800.))] {
            assert_eq!(donde(Some(Ventana::de(ahora)), &pantallas), ahora);
        }
    }

    #[test]
    fn si_esa_pantalla_ya_no_esta_vuelve_a_la_principal() {
        let en_la_otra = Ventana::de(WindowBounds::Windowed(caja(-1900., 100., 1500., 900.)));
        let principal = caja(0., 0., 1920., 1080.);
        assert_eq!(donde(Some(en_la_otra), &[principal]), donde(None, &[principal]));
        assert_ne!(donde(Some(en_la_otra), &[principal, caja(-1920., 0., 1920., 1080.)]), donde(None, &[principal]));
    }

    #[test]
    fn si_se_dejo_medio_fuera_vuelve_entera_y_del_mismo_tamano() {
        let pantallas = [caja(0., 0., 3440., 1400.)];
        for (se_dejo, vuelve) in [
            (caja(3000., 100., 1500., 900.), caja(1940., 100., 1500., 900.)),
            (caja(-1200., 100., 1500., 900.), caja(0., 100., 1500., 900.)),
            (caja(900., 1300., 1500., 900.), caja(900., 500., 1500., 900.)),
        ] {
            let guardada = Ventana::de(WindowBounds::Windowed(se_dejo));
            assert_eq!(donde(Some(guardada), &pantallas), WindowBounds::Windowed(vuelve));
        }
    }

    #[test]
    fn la_primera_vez_es_amplia_pero_cabe() {
        for pantalla in [caja(0., 0., 3440., 1440.), caja(0., 0., 1366., 768.), caja(0., 0., 800., 600.)] {
            let WindowBounds::Windowed(ventana) = donde(None, &[pantalla]) else { panic!() };
            assert!(ventana.size.width <= pantalla.size.width && ventana.size.height <= pantalla.size.height, "{ventana:?}");
            assert_eq!(ventana.center(), pantalla.center());
        }
        let WindowBounds::Windowed(ventana) = donde(None, &[caja(0., 0., 3440., 1440.)]) else { panic!() };
        assert!(ventana.size.width >= px(2000.), "{ventana:?}");
    }
}
