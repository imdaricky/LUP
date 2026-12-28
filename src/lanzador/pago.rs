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

/// Un programa que se acaba de elegir en la lista. Si con su modelo puede costar dinero, al empezar el hilo se va: vuelve
/// el que tenía su sitio, y él vuelve a lo que llevaba. Se mira entonces, y no al elegirlo: puede que aún no lo haya dicho.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Relevo {
    /// De quién es el sitio. `None` si se añadió sin quitar a ninguno.
    por: Option<Ia>,
    /// Cómo iba el que entra, la última vez que se usó.
    antes: Gusto,
}

impl Relevo {
    fn entra(&self) -> Ia {
        self.antes.ia
    }
}

/// Apunta que entra el de `antes` en el sitio de `cambia` o, sin decir de cuál, además de los que hay.
fn relevados(mut relevos: Vec<Relevo>, cambia: Option<Ia>, antes: Gusto) -> Vec<Relevo> {
    // El mismo programa con otro modelo: si era el de siempre lo sigue siendo, y si estaba de paso, también.
    if cambia == Some(antes.ia) {
        return relevos;
    }
    let ya = relevos.iter().position(|relevo| Some(relevo.entra()) == cambia).map(|ya| relevos.remove(ya));
    // Si el que se quita ya estaba de paso, el sitio es del de antes que él.
    let por = ya.map_or(cambia, |ya| ya.por);
    if por != Some(antes.ia) {
        relevos.push(Relevo { por, antes });
    }
    relevos
}

/// Apunta que se ha quitado a `sale`, y de quién era su sitio. Si solo quedan los que se acaban de elegir, uno de ellos
/// lo ocupa: cuando se vayan, tiene que haber a quien volver.
fn sin_el(mut relevos: Vec<Relevo>, quedan: &[Ia], sale: Ia) -> (Vec<Relevo>, Option<Ia>) {
    let suyo = relevos.iter().position(|relevo| relevo.entra() == sale).map(|ya| relevos.remove(ya));
    let sitio_de = suyo.map_or(Some(sale), |suyo| suyo.por);
    if quedan.iter().all(|ia| relevos.iter().any(|relevo| relevo.entra() == *ia))
        && let Some(libre) = relevos.iter_mut().find(|relevo| relevo.por.is_none())
    {
        libre.por = sitio_de;
    }
    (relevos, sitio_de)
}

/// Los programas que quedan cuando se van los que están de paso, y a qué vuelven esos. Si no quedara ninguno, no se va
/// nadie.
fn sin_los_de_paso(elegidas: &[Ia], de_paso: &[&Relevo]) -> (Vec<Ia>, Vec<Gusto>) {
    let mut quedan: Vec<Ia> = vec![];
    for ia in elegidas {
        let relevo = de_paso.iter().find(|relevo| relevo.entra() == *ia);
        quedan.extend(relevo.map_or(Some(*ia), |relevo| relevo.por).filter(|ia| !quedan.contains(ia)));
    }
    if quedan.is_empty() {
        return (elegidas.to_vec(), vec![]);
    }
    let se_van = de_paso.iter().filter(|relevo| !quedan.contains(&relevo.entra()));
    let vuelven = se_van.map(|relevo| relevo.antes.clone()).collect();
    (quedan, vuelven)
}

impl Lanzador {
    /// Con qué programas se empieza la próxima vez que se abra Lup, y cómo va cada uno.
    pub fn para_la_proxima(&self, cx: &App) -> (Vec<Ia>, Vec<Gusto>) {
        let gustos = para_guardar(&self.gustos, &self.antes_de_la_clave);
        let (elegidas, vuelven) = self.sin_los_de_paso(&gustos, cx);
        (elegidas, para_guardar(&gustos, &vuelven))
    }

    fn sin_los_de_paso(&self, gustos: &[Gusto], cx: &App) -> (Vec<Ia>, Vec<Gusto>) {
        let de_paso = |relevo: &&Relevo| {
            // Quien no tiene cuenta en la de antes no tiene a qué volver.
            let se_puede_volver = relevo.por.is_none_or(|ia| Cuentas::como_esta(ia, cx) != Situacion::FaltaEntrar);
            se_puede_volver && !self.cobro(&Gusto::de(relevo.entra(), gustos), cx).seguro_que_no()
        };
        sin_los_de_paso(&self.elegidas, &self.relevos.iter().filter(de_paso).collect::<Vec<_>>())
    }

    /// Cómo se paga yendo así.
    pub(super) fn cobro(&self, gusto: &Gusto, cx: &App) -> Cobro {
        let (ia, clave_de) = (gusto.ia, gusto.clave_de.as_deref());
        let propias = self.proyecto.as_deref().and_then(|carpeta| Listas::de(ia, carpeta, cx)).unwrap_or_default();
        let sabe = Claves::sabe(ia, clave_de, propias, cx);
        let modelo = Uso::sin_empezar(gusto.clone()).va(&sabe).map(|(modelo, _)| modelo).or(gusto.modelo.clone());
        Claves::cobro(ia, clave_de, modelo.as_deref(), &sabe, cx)
    }

    /// Se ha elegido en la lista uno de otro programa.
    pub(super) fn apunta_el_relevo(&mut self, cambia: Option<Ia>, antes: Gusto) {
        // Si se habían quitado todas, el sitio sigue siendo de la última.
        let cambia = cambia.or(self.hueco.take().filter(|_| self.elegidas.is_empty()));
        self.relevos = relevados(std::mem::take(&mut self.relevos), cambia, antes);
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
        let suyo = self.relevos.iter().find(|relevo| relevo.entra() == ia).map(|relevo| relevo.antes.clone());
        if let Some(antes) = suyo.filter(|_| !self.cobro(&Gusto::de(ia, &self.gustos), cx).seguro_que_no()) {
            self.pon_gusto(&antes, cx);
        }
    }

    /// La persona la ha quitado de las elegidas, sin poner otra.
    pub(super) fn apunta_que_se_quita(&mut self, ia: Ia) {
        let (relevos, sitio_de) = sin_el(std::mem::take(&mut self.relevos), &self.elegidas, ia);
        self.relevos = relevos;
        self.hueco = sitio_de.filter(|_| self.elegidas.is_empty());
    }

    /// El hilo ya ha empezado: el siguiente, otra vez con los programas que había antes de elegir uno que cobra.
    pub(super) fn vuelven_las_de_siempre(&mut self, cx: &mut Context<Self>) {
        let (quedan, vuelven) = self.sin_los_de_paso(&self.gustos, cx);
        if std::mem::take(&mut self.relevos).is_empty() {
            return;
        }
        self.elegidas = quedan;
        for antes in vuelven {
            self.pon_gusto(&antes, cx);
        }
        self.pide_listas(cx);
        cx.emit(AvisoLanzador::Gustos);
        cx.notify();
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
    use super::{Relevo, para_guardar, relevados, sin_el, sin_los_de_paso};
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

    fn con(ia: Ia, modelo: &str) -> Gusto {
        Gusto { modelo: Some(modelo.into()), ..Gusto::de_serie(ia) }
    }

    /// Lo que se toca al empezar: elegir en la lista un modelo, que cobra o no, en el sitio de una o además; y quitar una.
    enum Toca {
        Pone(Option<Ia>, Ia, bool),
        Quita(Ia),
    }
    use Toca::{Pone, Quita};

    /// Con quiénes se empieza el hilo siguiente, y cómo queda el que se va. En Grok no se ha entrado.
    fn queda(elegidas: &[Ia], tocan: &[Toca]) -> (Vec<Ia>, Vec<Gusto>) {
        let (mut elegidas, mut relevos, mut cobran, mut hueco) = (elegidas.to_vec(), vec![], vec![], None);
        for toca in tocan {
            match toca {
                Pone(cambia, entra, cobra) => {
                    let cambia_o_hueco = cambia.or(hueco.take().filter(|_| elegidas.is_empty()));
                    relevos = relevados(relevos, cambia_o_hueco, con(*entra, "el de antes"));
                    super::super::pon_en_su_sitio(&mut elegidas, *cambia, *entra);
                    cobran.retain(|ia| ia != entra);
                    cobran.extend(cobra.then_some(*entra));
                }
                Quita(ia) => {
                    elegidas.retain(|otra| otra != ia);
                    let (quedan, sitio_de) = sin_el(relevos, &elegidas, *ia);
                    (relevos, hueco) = (quedan, sitio_de);
                }
            }
        }
        let de_paso = |relevo: &&Relevo| cobran.contains(&relevo.entra()) && relevo.por != Some(Grok);
        sin_los_de_paso(&elegidas, &relevos.iter().filter(de_paso).collect::<Vec<_>>())
    }

    fn quedan(elegidas: &[Ia], tocan: &[Toca]) -> Vec<Ia> {
        queda(elegidas, tocan).0
    }

    #[test]
    fn el_que_cobra_vale_para_un_hilo_y_vuelve_el_que_tenia_su_sitio() {
        // Y él vuelve a lo que llevaba: si no, desde el móvil o con otro botón se seguiría pagando.
        assert_eq!(queda(&[Claude, Codex], &[Pone(Some(Claude), OpenCode, true)]), (vec![Claude, Codex], vec![con(OpenCode, "el de antes")]));
        assert_eq!(quedan(&[Claude], &[Pone(None, OpenCode, true)]), [Claude], "el que se añadió se va");
        // Uno gratis, o de tu cuenta, sí se queda, y con lo elegido.
        assert_eq!(queda(&[Claude], &[Pone(Some(Claude), OpenCode, false)]), (vec![OpenCode], vec![]));
        assert_eq!(quedan(&[Claude], &[Pone(None, OpenCode, false)]), [Claude, OpenCode]);
    }

    #[test]
    fn cambiando_varias_veces_antes_de_empezar_se_vuelve_al_primero() {
        assert_eq!(quedan(&[Claude], &[Pone(Some(Claude), OpenCode, true), Pone(Some(OpenCode), Codex, true)]), [Claude]);
        // Con el mismo programa y otro que también cobra, o primero uno gratis.
        for primero in [true, false] {
            assert_eq!(quedan(&[Claude], &[Pone(Some(Claude), OpenCode, primero), Pone(Some(OpenCode), OpenCode, true)]), [Claude]);
        }
        // Si al final se elige uno que no cobra, ese es el que se queda.
        assert_eq!(quedan(&[Claude], &[Pone(Some(Claude), OpenCode, true), Pone(Some(OpenCode), OpenCode, false)]), [OpenCode]);
        assert_eq!(quedan(&[Claude], &[Pone(Some(Claude), OpenCode, true), Pone(Some(OpenCode), Claude, false)]), [Claude]);
        // Y si vuelve el primero por su cuenta, no sale dos veces.
        assert_eq!(quedan(&[Claude], &[Pone(Some(Claude), OpenCode, true), Pone(None, Claude, false)]), [Claude]);
    }

    #[test]
    fn quitar_al_de_siempre_no_deja_fijo_al_que_cobra() {
        assert_eq!(quedan(&[Claude], &[Pone(None, OpenCode, true), Quita(Claude)]), [Claude]);
        assert_eq!(quedan(&[Claude], &[Quita(Claude), Pone(None, OpenCode, true)]), [Claude]);
        assert_eq!(quedan(&[Claude], &[Pone(None, OpenCode, true), Pone(None, Codex, true), Quita(Claude)]), [Claude]);
        // De paso el que se quita: el sitio sigue siendo del de antes que él.
        assert_eq!(quedan(&[Claude], &[Pone(Some(Claude), Codex, true), Pone(None, OpenCode, true), Quita(Codex)]), [Claude]);
        // Con otro de los de siempre, o si el nuevo no cobra, quitarlo es quitarlo.
        assert_eq!(quedan(&[Claude, Codex], &[Pone(None, OpenCode, true), Quita(Claude)]), [Codex]);
        assert_eq!(quedan(&[Claude], &[Pone(None, OpenCode, false), Quita(Claude)]), [OpenCode]);
    }

    #[test]
    fn sin_nada_a_lo_que_volver_se_queda_el_que_cobra() {
        assert_eq!(queda(&[Grok], &[Pone(Some(Grok), OpenCode, true)]), (vec![OpenCode], vec![]));
        assert_eq!(queda(&[], &[Pone(None, OpenCode, true)]), (vec![OpenCode], vec![]));
        // Quien ya iba con ese programa y le cambia el modelo sigue con él.
        assert_eq!(quedan(&[OpenCode], &[Pone(Some(OpenCode), OpenCode, true)]), [OpenCode]);
    }
}
