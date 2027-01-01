// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Comparar con otro»: el mismo encargo para un modelo más, aunque sea de una IA que ya va con otro. Vale para un encargo:
//! lo que se queda para la próxima vez es con qué IA se trabaja, y no lo que se comparó un día.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, StyledExt as _};
use gpui_kit::*;

use super::{AvisoLanzador, Lanzador};
use crate::claves::Claves;
use crate::escribir::ajuste;
use crate::guardado::Gusto;
use crate::ias::{Ia, Instaladas};
use crate::idioma::{di, t};
use crate::listas::Listas;
use crate::modelos::{EL_DE_SIEMPRE, Uso};
use crate::selector::{Cual, colgador, es_el_mismo};
use crate::tema::ConTintes as _;

/// Cómo se llama cada uno. Si de una IA van varios, con su modelo: «Claude con Haiku 5.5».
fn nombres(van: &[(Ia, String)]) -> Vec<String> {
    let repetida = |ia: Ia| van.iter().filter(|(otra, _)| *otra == ia).count() > 1;
    let uno = |(ia, modelo): &(Ia, String)| match repetida(*ia) {
        true if modelo == di(EL_DE_SIEMPRE) => t!("{} con el de siempre", ia.nombre()),
        true => t!("{} con {modelo}", ia.nombre()),
        false => ia.nombre().to_string(),
    };
    van.iter().map(uno).collect()
}

impl Lanzador {
    /// Todos los que van a hacer lo mismo: el de cada IA elegida y los que se han añadido para comparar.
    pub(super) fn los_que_van(&self, cx: &App) -> Vec<Gusto> {
        let elegidas = self.quienes(cx);
        let de_la = |ia: &Ia| {
            let ademas = self.ademas.iter().filter(|gusto| gusto.ia == *ia).cloned().collect::<Vec<_>>();
            [Gusto::de(*ia, &self.gustos)].into_iter().chain(ademas).collect::<Vec<_>>()
        };
        elegidas.iter().flat_map(de_la).collect()
    }

    pub(super) fn cuantos(&self, cx: &App) -> usize {
        self.los_que_van(cx).len()
    }

    /// Cómo se llama la copia de cada uno.
    pub fn como_se_llaman(&self, van: &[Gusto], cx: &App) -> Vec<String> {
        nombres(&van.iter().map(|gusto| (gusto.ia, self.nombre_del_modelo(gusto, cx))).collect::<Vec<_>>())
    }

    fn nombre_del_modelo(&self, gusto: &Gusto, cx: &App) -> String {
        let propias = self.proyecto.as_deref().and_then(|carpeta| Listas::de(gusto.ia, carpeta, cx)).unwrap_or_default();
        let sabe = Claves::sabe(gusto.ia, gusto.clave_de.as_deref(), propias, cx);
        Uso::sin_empezar(gusto.clone()).nombre(&sabe).unwrap_or_else(|| di(EL_DE_SIEMPRE).into())
    }

    /// Uno más, o uno menos si ya se había añadido. Los que van con su IA se cambian en su botón.
    pub(super) fn compara_con(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        if let Some(ya) = self.ademas.iter().position(|otro| es_el_mismo(otro, gusto)) {
            self.ademas.remove(ya);
        } else if !self.elegidas.contains(&gusto.ia) {
            self.elegidas.push(gusto.ia);
            self.pon_entero(gusto, cx);
        } else if !es_el_mismo(&Gusto::de(gusto.ia, &self.gustos), gusto) {
            self.ademas.push(gusto.clone());
        }
        self.repasa_si_hay_copias(cx);
        cx.notify();
    }

    /// Lo elegido en el botón de una IA puede ser de otra, o pagarse con otra cosa: ocupa su sitio. Si la otra ya iba, van los dos.
    pub(super) fn cambia_por(&mut self, de: Ia, gusto: &Gusto, cx: &mut Context<Self>) {
        if gusto.ia == de {
            return self.pon_entero(gusto, cx);
        }
        self.ademas.retain(|otro| otro.ia != de);
        if self.elegidas.contains(&gusto.ia) {
            self.elegidas.retain(|ia| *ia != de);
            return self.compara_con(gusto, cx);
        }
        for ia in self.elegidas.iter_mut().filter(|ia| **ia == de) {
            *ia = gusto.ia;
        }
        self.pon_entero(gusto, cx);
        self.pide_listas(cx);
    }

    /// Con ese modelo, y pagado con lo que diga.
    fn pon_entero(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        // Aparte apunta a qué hay que volver después, si eso cobra.
        self.paga_con(gusto, cx);
        self.elige_gusto(gusto, cx);
        cx.emit(AvisoLanzador::Gustos);
    }

    fn cobra_por_uso(&self, gusto: &Gusto, cx: &App) -> bool {
        let propias = self.proyecto.as_deref().and_then(|carpeta| Listas::de(gusto.ia, carpeta, cx)).unwrap_or_default();
        Claves::por_uso(gusto.ia, gusto.clave_de.as_deref(), gusto.modelo.as_deref(), &propias, cx).is_some()
    }

    /// Los que se han añadido, cada uno con cómo quitarlo.
    pub(super) fn los_de_mas(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.t();
        let uno = |(n, gusto): (usize, &Gusto)| {
            let (ia, modelo) = (gusto.ia.nombre(), self.nombre_del_modelo(gusto, cx));
            let luz = div().absolute().left(px(8.)).right(px(8.)).bottom_0().h(px(1.5)).bg(t.azul());
            let boton = ajuste(("ademas", n), true, cx)
                .child(ia)
                .child(div().font_weight(FontWeight::NORMAL).text_color(t.lana_media()).child(modelo.clone()))
                .children(self.cobra_por_uso(gusto, cx).then(|| div().text_xs().text_color(t.azul_letra()).child(t!("Por uso"))))
                .child(Icon::new(IconName::X).size(px(13.)).text_color(t.lana_tenue()))
                .accessibility_label(t!("Quitar {ia} con {modelo}"))
                .tooltip(t!("Quitar {ia} con {modelo}"))
                .on_click(cx.listener({
                    let gusto = gusto.clone();
                    move |este, _, _, cx| este.compara_con(&gusto, cx)
                }));
            div().relative().flex_none().child(boton).child(luz).into_any_element()
        };
        self.ademas.iter().enumerate().map(uno).collect()
    }

    /// Solo cuando ya hay uno con el que comparar.
    pub(super) fn boton_de_comparar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.proyecto.is_none() || !Instaladas::se_sabe(cx) || self.quienes(cx).is_empty() {
            return None;
        }
        let percha = self.percha(Cual::Comparar, cx);
        let boton = ajuste("comparar", false, cx)
            .icon(Icon::new(IconName::Columns2))
            .label(t!("Comparar con otro"))
            .aria_expanded(percha.is_some())
            .on_click(cx.listener(|este, _, window, cx| este.abre(Cual::Comparar, "", window, cx)));
        let boton = if percha.is_none() { boton.tooltip(t!("El mismo encargo, a la vez, con otro modelo")) } else { boton };
        Some(div().h_flex().flex_none().child(colgador(percha, boton)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::nombres;
    use crate::ias::Ia;

    #[test]
    fn solo_se_dice_el_modelo_si_la_ia_va_dos_veces() {
        let de = |van: &[(Ia, &str)]| nombres(&van.iter().map(|(ia, modelo)| (*ia, modelo.to_string())).collect::<Vec<_>>());
        assert_eq!(de(&[(Ia::Claude, "Opus 5.6"), (Ia::Codex, "GPT-6.3 Astra")]), ["Claude", "Codex"]);
        assert_eq!(
            de(&[(Ia::Claude, "El de siempre"), (Ia::Claude, "Haiku 5.5"), (Ia::Codex, "GPT-6.3 Astra")]),
            ["Claude con el de siempre", "Claude con Haiku 5.5", "Codex"]
        );
    }
}
