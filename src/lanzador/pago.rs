//! Con qué se paga el hilo que se va a empezar. Lo normal es la cuenta: una clave que cobra vale para un hilo y no más.

use std::path::Path;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;

use super::Lanzador;
use crate::claves::{Claves, Cobro, LA_DE_WINDOWS};
use crate::cuentas::{Cuentas, Situacion};
use crate::guardado::Gusto;
use crate::ias::Ia;
use crate::listas::Listas;
use crate::modelos::Uso;
use crate::tema::ConTintes as _;

/// Lo que se queda para la próxima vez que se abra Lup: con lo que cobra, lo que había antes de elegirlo.
fn para_guardar(gustos: &[Gusto], antes: &[Gusto]) -> Vec<Gusto> {
    let de_siempre = |gusto: &Gusto| antes.iter().find(|antes| antes.ia == gusto.ia).unwrap_or(gusto).clone();
    gustos.iter().map(de_siempre).collect()
}

/// Cómo se paga lo que se empiece así en esa carpeta.
pub fn cobro_de(gusto: &Gusto, carpeta: Option<&Path>, cx: &App) -> Cobro {
    let (ia, clave_de) = (gusto.ia, gusto.clave_de.as_deref());
    let propias = carpeta.and_then(|carpeta| Listas::de(ia, carpeta, cx)).unwrap_or_default();
    let sabe = Claves::sabe(ia, clave_de, propias, cx);
    let modelo = Uso::sin_empezar(gusto.clone()).va(&sabe).map(|(modelo, _)| modelo).or(gusto.modelo.clone());
    Claves::cobro(ia, clave_de, modelo.as_deref(), &sabe, cx)
}

impl Lanzador {
    pub fn gustos_para_guardar(&self) -> Vec<Gusto> {
        para_guardar(&self.gustos, &self.antes_de_la_clave)
    }

    pub(super) fn cobro(&self, ia: Ia, cx: &App) -> Cobro {
        cobro_de(&Gusto::de(ia, &self.gustos), self.proyecto.as_deref(), cx)
    }

    /// Se quita a esa. Lo que valía para un hilo se acaba aquí: si se la vuelve a elegir, es con lo suyo.
    pub(super) fn deja_de_ir(&mut self, ia: Ia, cx: &mut Context<Self>) {
        // En este orden: el lobo pudo proponer cuando ya iba con una clave.
        if self.antes_del_lobo.as_ref().is_some_and(|antes| antes.ia == ia) {
            self.vuelve_del_lobo(cx);
        }
        if let Some(ya) = self.antes_de_la_clave.iter().position(|antes| antes.ia == ia) {
            let antes = self.antes_de_la_clave.remove(ya);
            self.pon_gusto(&antes, cx);
        }
    }

    /// «Con tu clave de OpenRouter (••••1234): se paga por uso», si con esa IA es que sí.
    pub(super) fn por_uso(&self, ia: Ia, cx: &App) -> Option<String> {
        let (uso, sabe) = (self.uso(ia), self.sabe(ia, cx));
        let modelo = uso.va(&sabe).map(|(modelo, _)| modelo).or(uso.gusto.modelo.clone());
        let propias = self.proyecto.as_deref().and_then(|carpeta| Listas::de(ia, carpeta, cx)).unwrap_or_default();
        Claves::por_uso(ia, uso.gusto.clave_de.as_deref(), modelo.as_deref(), &propias, cx)
    }

    pub(super) fn paga_con(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        let ia = gusto.ia;
        // Ya va así: el modelo que tenía elegido se queda.
        if Gusto::de(ia, &self.gustos).clave_de == gusto.clave_de {
            return;
        }
        let ya = self.antes_de_la_clave.iter().position(|antes| antes.ia == ia).map(|ya| self.antes_de_la_clave.remove(ya));
        let antes = ya.clone().unwrap_or_else(|| Gusto::de(ia, &self.gustos));
        // Quien no tiene cuenta no tiene a qué volver.
        let vuelve = Claves::cobra(gusto.clave_de.as_deref(), cx) && Cuentas::como_esta(ia, cx) != Situacion::FaltaEntrar;
        if vuelve {
            self.antes_de_la_clave.push(antes);
            return self.elige_gusto(gusto, cx);
        }
        // De vuelta a la cuenta, con el modelo que tenía.
        let gusto = ya.filter(|ya| ya.clave_de == gusto.clave_de).unwrap_or_else(|| gusto.clone());
        self.elige_gusto(&gusto, cx);
    }

    /// El hilo ya ha empezado: el siguiente, otra vez con la cuenta.
    pub(super) fn vuelve_a_la_cuenta(&mut self, cx: &mut Context<Self>) {
        for antes in std::mem::take(&mut self.antes_de_la_clave) {
            self.pon_gusto(&antes, cx);
        }
        // Se eligió cuando aún no había cuenta, y ahora sí la hay.
        let con_cuenta = |gusto: &&Gusto| {
            Claves::cobra(gusto.clave_de.as_deref(), cx) && Cuentas::como_esta(gusto.ia, cx) == Situacion::Lista
        };
        let sobran: Vec<Ia> = self.gustos.iter().filter(con_cuenta).map(|gusto| gusto.ia).collect();
        for ia in sobran {
            self.pon_gusto(&Gusto::de_serie(ia), cx);
        }
    }

    /// Sin cuenta, pero con una clave en Windows: se puede empezar con ella si la persona lo dice, sabiendo que cobra.
    pub(super) fn o_con_la_de_windows(&self, ia: Ia, cx: &mut Context<Self>) -> Option<Button> {
        if ia != Ia::Claude || !Claves::hay_en_windows() {
            return None;
        }
        let usa = Button::new("con-la-de-windows").small().ghost().label("Usar mi clave, por uso");
        let explica = "La de Anthropic que tienes en las variables de Windows";
        Some(usa.tooltip(explica).on_click(cx.listener(move |este, _, _, cx| {
            let gusto = Gusto { clave_de: Some(LA_DE_WINDOWS.into()), ..Gusto::de(ia, &este.gustos) };
            este.paga_con(&gusto, cx);
        })))
    }
}

/// «Por uso» encima del botón macizo, donde los demás colores no se leerían.
pub(super) fn en_macizo(dicho: &'static str, cx: &App) -> Div {
    div()
        .flex_none()
        .px(px(5.))
        .rounded(px(5.))
        .border_1()
        .border_color(cx.t().pano().opacity(0.45))
        .text_xs()
        .line_height(rems(1.05))
        .child(dicho)
}

#[cfg(test)]
mod pruebas {
    use super::para_guardar;
    use crate::guardado::Gusto;
    use crate::ias::Ia;

    #[test]
    fn la_proxima_vez_no_se_empieza_pagando_por_uso() {
        let con_clave = Gusto { clave_de: Some("openrouter".into()), modelo: Some("z-ai/glm-5".into()), ..Gusto::de_serie(Ia::Claude) };
        let antes = Gusto { modelo: Some("opus".into()), ..Gusto::de_serie(Ia::Claude) };
        let codex = Gusto { modelo: Some("gpt-6".into()), ..Gusto::de_serie(Ia::Codex) };
        let quedan = para_guardar(&[con_clave.clone(), codex.clone()], std::slice::from_ref(&antes));
        assert_eq!(quedan, [antes, codex]);
        // Sin nada a lo que volver, lo que se eligió se queda.
        assert_eq!(para_guardar(std::slice::from_ref(&con_clave), &[]), [con_clave]);
    }
}
