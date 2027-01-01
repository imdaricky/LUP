// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Con qué se paga el hilo que se va a empezar. Lo normal es la cuenta: una clave que cobra vale para un hilo y no más.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;

use super::Lanzador;
use crate::claves::{Claves, LA_DE_WINDOWS};
use crate::cuentas::{Cuentas, Situacion};
use crate::guardado::Gusto;
use crate::ias::Ia;
use crate::listas::Listas;

/// Lo que se queda para la próxima vez que se abra Lup: con lo que cobra, lo que había antes de elegirlo.
fn para_guardar(gustos: &[Gusto], antes: &[Gusto]) -> Vec<Gusto> {
    let de_siempre = |gusto: &Gusto| antes.iter().find(|antes| antes.ia == gusto.ia).unwrap_or(gusto).clone();
    gustos.iter().map(de_siempre).collect()
}

impl Lanzador {
    pub fn gustos_para_guardar(&self) -> Vec<Gusto> {
        para_guardar(&self.gustos, &self.antes_de_la_clave)
    }

    /// «Con tu clave de OpenRouter (••••1234): se paga por uso», si con esa IA es que sí.
    pub(super) fn por_uso(&self, ia: Ia, cx: &App) -> Option<String> {
        let (uso, sabe) = (self.uso(ia), self.sabe(ia, cx));
        let modelo = uso.va(&sabe).map(|(modelo, _)| modelo);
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

/// «Por uso» encima del azul del botón, donde los demás colores no se leerían.
pub(super) fn por_uso_en_macizo() -> Div {
    div()
        .flex_none()
        .px(px(5.))
        .rounded(crate::tema::esquina(5.))
        .border_1()
        .border_color(white().opacity(0.45))
        .text_xs()
        .line_height(rems(1.05))
        .child("Por uso")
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
