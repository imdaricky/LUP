//! Con qué se paga el hilo que se va a empezar. Lo normal es la cuenta: una clave que cobra, o un modelo de otro programa
//! que cobra, valen para un hilo y no más.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;

use super::{AvisoLanzador, Lanzador};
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

/// Un programa que se ha elegido con un modelo que puede cobrar. Al empezar el hilo se va, y vuelve el que tenía su sitio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Relevo {
    pub entra: Ia,
    /// `None` si se añadió sin quitar a ninguno.
    por: Option<Ia>,
}

/// Apunta que `entra` se pone en el sitio de `cambia` o, sin decir de cuál, además de las que hay. `cobra`, si con ese
/// modelo puede costar dinero.
fn relevados(mut relevos: Vec<Relevo>, cambia: Option<Ia>, entra: Ia, cobra: bool, se_puede_volver: impl Fn(Ia) -> bool) -> Vec<Relevo> {
    let ya = relevos.iter().position(|relevo| Some(relevo.entra) == cambia).map(|ya| relevos.remove(ya));
    let por = match ya {
        // El que se quita ya estaba de paso: vuelve el de antes que él.
        Some(ya) => ya.por,
        // El mismo programa con otro modelo: era el de siempre, y lo sigue siendo.
        None if cambia == Some(entra) => return relevos,
        None => cambia,
    };
    if cobra && por != Some(entra) && por.is_none_or(se_puede_volver) {
        relevos.push(Relevo { entra, por });
    }
    relevos
}

/// Los programas que quedan cuando se van los que estaban de paso. Si no quedara ninguno, los que hay.
fn sin_relevos(elegidas: &[Ia], relevos: &[Relevo]) -> Vec<Ia> {
    let mut quedan: Vec<Ia> = vec![];
    for ia in elegidas {
        let relevo = relevos.iter().find(|relevo| relevo.entra == *ia);
        quedan.extend(relevo.map_or(Some(*ia), |relevo| relevo.por).filter(|ia| !quedan.contains(ia)));
    }
    if quedan.is_empty() { elegidas.to_vec() } else { quedan }
}

impl Lanzador {
    pub fn gustos_para_guardar(&self) -> Vec<Gusto> {
        para_guardar(&self.gustos, &self.antes_de_la_clave)
    }

    pub fn elegidas_para_guardar(&self) -> Vec<Ia> {
        sin_relevos(&self.elegidas, &self.relevos)
    }

    /// Cómo se paga yendo así.
    pub(super) fn cobro(&self, gusto: &Gusto, cx: &App) -> Cobro {
        let (ia, clave_de) = (gusto.ia, gusto.clave_de.as_deref());
        let propias = self.proyecto.as_deref().and_then(|carpeta| Listas::de(ia, carpeta, cx)).unwrap_or_default();
        let sabe = Claves::sabe(ia, clave_de, propias, cx);
        let modelo = Uso::sin_empezar(gusto.clone()).va(&sabe).map(|(modelo, _)| modelo).or(gusto.modelo.clone());
        Claves::cobro(ia, clave_de, modelo.as_deref(), &sabe, cx)
    }

    /// Quien no tiene cuenta en la de antes no tiene a qué volver.
    pub(super) fn apunta_el_relevo(&mut self, cambia: Option<Ia>, gusto: &Gusto, cx: &App) {
        let cobra = self.cobro(gusto, cx).puede_costar();
        let se_puede_volver = |ia| Cuentas::como_esta(ia, cx) != Situacion::FaltaEntrar;
        self.relevos = relevados(std::mem::take(&mut self.relevos), cambia, gusto.ia, cobra, se_puede_volver);
    }

    /// El hilo ya ha empezado: el siguiente, otra vez con los programas que había antes de elegir uno que cobra.
    pub(super) fn vuelven_las_de_siempre(&mut self, cx: &mut Context<Self>) {
        let quedan = self.elegidas_para_guardar();
        self.relevos.clear();
        if self.elegidas != quedan {
            self.elegidas = quedan;
            self.pide_listas(cx);
            cx.emit(AvisoLanzador::Gustos);
            cx.notify();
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
    use super::{Relevo, para_guardar, relevados, sin_relevos};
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

    use Ia::{Claude, Codex, Grok, OpenCode};

    /// Quiénes quedan para el hilo siguiente después de elegir varios, uno detrás de otro: a cuál se le cambia, cuál es el
    /// nuevo y si cobra.
    fn quedan(elegidas: &[Ia], elige: &[(Option<Ia>, Ia, bool)]) -> Vec<Ia> {
        let (mut elegidas, mut relevos) = (elegidas.to_vec(), vec![]);
        for (cambia, entra, cobra) in elige {
            relevos = relevados(relevos, *cambia, *entra, *cobra, |ia| ia != Grok);
            super::super::pon_en_su_sitio(&mut elegidas, *cambia, *entra);
        }
        sin_relevos(&elegidas, &relevos)
    }

    #[test]
    fn el_que_cobra_vale_para_un_hilo_y_vuelve_el_que_tenia_su_sitio() {
        assert_eq!(quedan(&[Claude, Codex], &[(Some(Claude), OpenCode, true)]), [Claude, Codex]);
        assert_eq!(quedan(&[Claude], &[(None, OpenCode, true)]), [Claude], "el que se añadió se va");
        // Uno gratis, o de tu cuenta, sí se queda.
        assert_eq!(quedan(&[Claude], &[(Some(Claude), OpenCode, false)]), [OpenCode]);
        assert_eq!(quedan(&[Claude], &[(None, OpenCode, false)]), [Claude, OpenCode]);
    }

    #[test]
    fn cambiando_varias_veces_antes_de_empezar_se_vuelve_al_primero() {
        assert_eq!(quedan(&[Claude], &[(Some(Claude), OpenCode, true), (Some(OpenCode), Codex, true)]), [Claude]);
        // Con el mismo programa, y otro que también cobra.
        assert_eq!(quedan(&[Claude], &[(Some(Claude), OpenCode, true), (Some(OpenCode), OpenCode, true)]), [Claude]);
        // Si al final se elige uno que no cobra, ese es el que se queda.
        assert_eq!(quedan(&[Claude], &[(Some(Claude), OpenCode, true), (Some(OpenCode), OpenCode, false)]), [OpenCode]);
        assert_eq!(quedan(&[Claude], &[(Some(Claude), OpenCode, true), (Some(OpenCode), Claude, false)]), [Claude]);
        // Y si vuelve el primero por su cuenta, no sale dos veces.
        assert_eq!(quedan(&[Claude], &[(Some(Claude), OpenCode, true), (None, Claude, false)]), [Claude]);
    }

    #[test]
    fn sin_nada_a_lo_que_volver_se_queda_el_que_cobra() {
        // En Grok no se ha entrado.
        assert_eq!(quedan(&[Grok], &[(Some(Grok), OpenCode, true)]), [OpenCode]);
        assert_eq!(quedan(&[], &[(None, OpenCode, true)]), [OpenCode]);
        // Quien ya iba con ese programa y le cambia el modelo sigue con él.
        assert_eq!(quedan(&[OpenCode], &[(Some(OpenCode), OpenCode, true)]), [OpenCode]);
        assert_eq!(sin_relevos(&[OpenCode, Codex], &[Relevo { entra: OpenCode, por: None }]), [Codex]);
    }
}
