// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Volver a un chat que ha seguido sin nadie delante: si la persona lo ha encendido, sale un botón, y el lobo cuenta en
//! cuatro líneas lo que ha pasado. Hasta que no se pulsa no se lee nada.

use gpui_kit::component::button::Button;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::Conversacion;
use super::piezas::ANCHO;
use crate::ayuda::al_dia::{self, Contada};
use crate::ayuda::{self, Ayuda, tarjeta};
use crate::hilo::Estado;
use crate::piezas::{ahora, duracion, hace};
use crate::tema::ConTintes as _;

#[derive(Default)]
pub(super) enum AlDia {
    #[default]
    Nada,
    /// Hay algo que contar, y por qué: lo que se le dice a la persona.
    Ofrece(String),
    Leyendo,
    Contado(Vec<Contada>),
    NoPuede(String),
}

/// «Ha terminado en 12 min 30 s».
fn como_ha_acabado(estado: Estado, segundos: Option<u64>) -> String {
    match (estado, segundos) {
        (Estado::Fallo, _) => "Se ha parado sin terminar.".into(),
        (_, Some(segundos)) => format!("Ha terminado en {}.", duracion(segundos)),
        _ => "Ha terminado.".into(),
    }
}

fn cuanto_hace(cuando: u64) -> String {
    match hace(cuando).as_str() {
        "ayer" => "Lo dejaste ayer.".into(),
        dicho => format!("Lo dejaste hace {dicho}."),
    }
}

impl Conversacion {
    /// La persona vuelve a ponerse delante. Si mientras no estaba ha acabado algo largo, se le ofrece contárselo.
    pub fn vuelven(&mut self, cx: &mut Context<Self>) {
        if matches!(self.estado, Estado::Lista | Estado::Fallo) && al_dia::merece(&self.charla.piezas) {
            let ayuda = Ayuda::puesta(cx);
            if Ayuda::se_puede(cx) && (ayuda.al_dia || !ayuda.al_dia_ofrecido) {
                self.al_dia = AlDia::Ofrece(como_ha_acabado(self.estado, self.tardo));
                cx.notify();
            }
        }
        self.vista(cx);
    }

    /// Se ha abierto un chat de otro día. A quien no lo ha encendido no se le ofrece aquí: al abrir Lup saldría en todos.
    pub(super) fn es_de_otro_dia(&mut self, cx: &mut Context<Self>) {
        let lleva = ahora().saturating_sub(self.hilo.cuando);
        if Ayuda::puesta(cx).al_dia && !self.trabaja() && al_dia::merece_al_volver(&self.charla.piezas, lleva) {
            self.al_dia = AlDia::Ofrece(cuanto_hace(self.hilo.cuando));
            cx.notify();
        }
    }

    /// Deja de enseñarlo. Devuelve si había algo que quitar.
    pub(super) fn olvida_lo_contado(&mut self, cx: &mut Context<Self>) -> bool {
        let habia = !matches!(std::mem::take(&mut self.al_dia), AlDia::Nada);
        if habia {
            cx.notify();
        }
        habia
    }

    fn que_lo_cuente(&mut self, cx: &mut Context<Self>) {
        // La primera vez, decir que sí es encenderlo.
        Ayuda::cambia(cx, |ayuda| (ayuda.al_dia, ayuda.al_dia_ofrecido) = (true, true));
        cx.notify();
        let quien = match Ayuda::quien(cx) {
            Ok(quien) => quien,
            Err(porque) => return self.al_dia = AlDia::NoPuede(porque),
        };
        self.al_dia = AlDia::Leyendo;
        let (ayuda, piezas) = (Ayuda::puesta(cx), self.charla.piezas.clone());
        let pide = cx.background_spawn(async move { ayuda::pon_al_dia(&quien, &ayuda, &piezas) });
        cx.spawn(async move |este, cx| {
            let traido = pide.await;
            este.update(cx, |este, cx| {
                Ayuda::cambia(cx, |ayuda| ayuda.apunta(&traido));
                // Si se ha cerrado mientras tanto, ya no interesa.
                if matches!(este.al_dia, AlDia::Leyendo) {
                    este.al_dia = match traido {
                        Ok(traido) => traido.que.map_or_else(|| AlDia::NoPuede("No hay nada que contar.".into()), AlDia::Contado),
                        Err(porque) => AlDia::NoPuede(porque),
                    };
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn tarjeta_al_dia(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let cierra = |nombre| {
            let al_cerrar = cx.listener(|este, _: &ClickEvent, _, cx| {
                este.olvida_lo_contado(cx);
            });
            (nombre, Box::new(al_cerrar) as Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>)
        };
        let tarjeta = match &self.al_dia {
            AlDia::Nada => return None,
            AlDia::Ofrece(dicho) => {
                let ayuda = Ayuda::puesta(cx);
                let pon = Button::new("ponme-al-dia")
                    .xsmall()
                    .outline()
                    .label("Ponme al día")
                    .on_click(cx.listener(|este, _, _, cx| este.que_lo_cuente(cx)))
                    .into_any_element();
                if ayuda.al_dia {
                    tarjeta::linea(dicho.clone(), vec![pon], cierra("Ahora no (Esc)"), cx)
                } else {
                    let dicho = format!("{dicho} ¿Te cuento cómo ha quedado? Lo lee {}.", ayuda.de_quien());
                    let no = cx.listener(|este, _: &ClickEvent, _, cx| {
                        Ayuda::cambia(cx, |ayuda| ayuda.al_dia_ofrecido = true);
                        este.olvida_lo_contado(cx);
                    });
                    tarjeta::linea(dicho, vec![pon], ("No, gracias", Box::new(no)), cx)
                }
            }
            AlDia::Leyendo => tarjeta::linea("El lobo lo está leyendo…", vec![], cierra("Dejarlo (Esc)"), cx),
            AlDia::NoPuede(porque) => tarjeta::linea(porque.clone(), vec![], cierra("Cerrar (Esc)"), cx),
            AlDia::Contado(lineas) => tarjeta::hoja("Cómo ha quedado", contado(lineas, cx), None, cierra("").1, cx),
        };
        Some(div().w_full().max_w(ANCHO).mx_auto().pt_1().pb_2().child(tarjeta).into_any_element())
    }
}

fn con_mayuscula(dicho: &str) -> String {
    let mut letras = dicho.chars();
    letras.next().map_or_else(String::new, |primera| primera.to_uppercase().chain(letras).collect())
}

fn contado(lineas: &[Contada], cx: &App) -> Div {
    let t = cx.t();
    div().v_flex().gap_1().children(lineas.iter().map(|(palabra, dicho)| {
        // Lo único que pide algo a la persona se lee antes que lo demás.
        let le_toca = *palabra == Some("Te toca");
        let peso = if le_toca { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
        div()
            .flex()
            .gap_2()
            .children(palabra.map(|palabra| div().w(px(62.)).flex_none().text_color(t.lana_tenue()).child(palabra)))
            .child(div().flex_1().min_w_0().font_weight(peso).child(con_mayuscula(dicho)))
    }))
}

#[cfg(test)]
mod pruebas {
    use super::{Estado, como_ha_acabado, con_mayuscula, cuanto_hace};
    use crate::piezas::ahora;

    #[test]
    fn cada_linea_empieza_con_mayuscula() {
        assert_eq!(["ñu en carta.md", "Ya", ""].map(con_mayuscula), ["Ñu en carta.md", "Ya", ""]);
    }

    #[test]
    fn se_dice_cuanto_ha_pasado() {
        assert_eq!(como_ha_acabado(Estado::Lista, Some(750)), "Ha terminado en 12 min 30 s.");
        assert_eq!(como_ha_acabado(Estado::Lista, None), "Ha terminado.");
        assert_eq!(como_ha_acabado(Estado::Fallo, None), "Se ha parado sin terminar.");
        assert_eq!(cuanto_hace(ahora() - 90_000), "Lo dejaste ayer.");
        assert_eq!(cuanto_hace(ahora() - 300_000), "Lo dejaste hace 3 días.");
    }
}
