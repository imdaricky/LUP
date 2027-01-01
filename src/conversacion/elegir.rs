// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Con qué IA, qué modelo y cuánta mano va la conversación: los botones que lo dicen y lo que pasa al cambiarlo.

use std::path::Path;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AvisoHilo, Conversacion, Recado, boton_de_modo, modos};
use crate::flotante::Junto;
use crate::guardado::{Gusto, HiloGuardado};
use crate::ias::{Ia, Instaladas};
use crate::escribir::ajuste;
use crate::idioma::t;
use crate::modelos::{Uso, para_pedir};
use crate::motor::{Capacidades, Orden, Suceso};
use crate::selector::{AvisoSelector, Cual, Para, Percha, Selector, colgador};
use crate::sugerencias::{nombra, pon_aparte};
use crate::tema::ConTintes as _;

/// «Claude, Opus 5.6» o, en una columna estrecha, solo el modelo: con quién se habla ya lo dice la cabecera. Si no se
/// sabe con cuál va, solo la IA.
fn lo_que_quepa(ia: &'static str, modelo: Option<String>) -> Div {
    let Some(modelo) = modelo else { return div().truncate().child(ia) };
    // Uno justo, con la letra y el interlineado de los botones pequeños.
    const RENGLON: Rems = rems(1.25);
    // Van del revés para que lo que salte al renglón de abajo, que no se ve, sea la IA.
    div()
        .flex()
        .flex_row_reverse()
        .flex_wrap()
        .justify_start()
        .content_start()
        .min_w_0()
        .h(RENGLON)
        .line_height(RENGLON)
        .overflow_hidden()
        .child(div().max_w_full().truncate().child(modelo))
        .child(format!("{ia}, "))
}

/// Que se ve que cobra, sin gritarlo: no es un fallo ni espera a nadie.
fn lo_que_cobra_dicho(cobra: &'static str, cx: &App) -> Div {
    let t = cx.t();
    div()
        .flex_none()
        .text_xs()
        .line_height(rems(1.05))
        .text_color(t.lana_media())
        .child(cobra)
}

impl Conversacion {
    pub(super) fn uso(&self) -> Uso {
        Uso {
            gusto: lo_elegido(&self.hilo),
            modelo: self.modelo_en_uso.clone(),
            esfuerzo: self.esfuerzo_en_uso.clone(),
        }
    }

    /// Lo que enseña cada una de sus listas.
    fn para_elegir(&self, cual: Cual) -> Para {
        match cual {
            Cual::Modo => Para::Modo { puesto: self.hilo.modo.clone(), entre: modos(self.hilo.ia) },
            Cual::Otras => Para::Otras(self.hilo.ia),
            _ => Para::Modelo { uso: self.uso(), carpeta: self.hilo.proyecto.clone(), en_un_chat: true },
        }
    }

    /// Dónde cuelga la lista abierta, si es la de ese botón.
    fn percha(&self, de: Cual, cx: &App) -> Option<Percha> {
        self.selector.as_ref()?.0.read(cx).percha(de)
    }

    /// «Pregunta antes», si es de las que se dejan decir cuánto pueden hacer solas.
    pub(super) fn cuanta_mano(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // En un chat que solo explica no hay nada que elegir, pero se dice.
        if self.solo_explica() {
            return Some(div().flex_none().child(self.dice_que_solo_explica(cx)));
        }
        (!modos(self.hilo.ia).is_empty()).then(|| {
            let percha = self.percha(Cual::Modo, cx);
            let boton = boton_de_modo(&self.hilo.modo, percha.is_some(), cx)
                .on_click(cx.listener(|este, _, window, cx| este.abre_o_cierra(Cual::Modo, window, cx)));
            colgador(percha, boton).flex_none()
        })
    }

    /// «Claude, Opus 5.6».
    pub(super) fn con_quien(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (uso, sabe, ia) = (self.uso(), self.sabe(cx), self.hilo.ia.nombre());
        let modelo = uso.nombre(&sabe);
        // En una columna estrecha no cabe, y ya lo dice al acercarse.
        let cabe = self.hueco.is_none_or(|hueco| hueco.size.width > px(560.));
        let nivel = uso.nivel(&sabe).filter(|_| cabe && modelo.is_some());
        let (por_uso, cobra) = (self.por_uso(cx), self.lo_que_cobra(cx));
        let explica = match (uso.dicho(&sabe), &por_uso) {
            (Some(dicho), Some(cobra)) => format!("{dicho}. {cobra}"),
            (Some(dicho), None) => t!("{dicho}. Aquí se cambia, y también la IA"),
            (None, Some(cobra)) => cobra.clone(),
            (None, None) => t!("Cambiar el modelo o la IA").into(),
        };
        let cual = Cual::Modelo(self.hilo.ia);
        // De él cuelgan los modelos y, con «/ia», las demás.
        let percha = self.percha(cual, cx).or_else(|| self.percha(Cual::Otras, cx));
        let boton = ajuste("con-quien", false, cx)
            .flex_initial()
            .min_w_0()
            .accessibility_label({
                let dicho = modelo.as_ref().map_or(ia.into(), |modelo| format!("{ia}, {modelo}"));
                cobra.map_or(dicho.clone(), |cobra| format!("{dicho}, {}", cobra.to_lowercase()))
            })
            .child(lo_que_quepa(ia, modelo))
            .children(nivel.map(|nivel| div().flex_none().text_color(cx.t().lana_tenue()).child(nivel)))
            // También en una columna estrecha: es dinero.
            .children(cobra.map(|cobra| lo_que_cobra_dicho(cobra, cx)))
            .child(Icon::new(IconName::ChevronDown).size(px(13.)).text_color(cx.t().lana_tenue()))
            .aria_expanded(percha.is_some())
            .when(percha.is_none(), |boton| boton.tooltip(explica))
            .on_click(cx.listener(move |este, _, window, cx| este.abre_o_cierra(cual, window, cx)));
        colgador(percha, boton).flex().min_w_0()
    }

    /// El botón abre su lista y, si ya es la suya la que está abierta, la cierra.
    fn abre_o_cierra(&mut self, cual: Cual, window: &mut Window, cx: &mut Context<Self>) {
        let estaba = self.percha(cual, cx).is_some();
        self.cierra_el_selector(window, cx);
        if !estaba {
            self.abre(cual, "", window, cx);
        }
    }

    /// Con `pide` ya buscado.
    pub(super) fn abre(&mut self, cual: Cual, pide: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A Claude se le pregunta aparte; las demás no dicen qué modelos tienen hasta que arrancan.
        let ia = self.hilo.ia;
        let lo_dira = cual == Cual::Modelo(ia) && ia != Ia::Claude && Instaladas::de(ia, cx).is_some();
        if lo_dira && !self.se_resiste && !self.la_estan_cambiando(cx) {
            self.arranca(cx);
        }
        let para = self.para_elegir(cual);
        let selector = cx.new(|cx| Selector::nuevo(para, pide, window, cx));
        let oye = cx.subscribe_in(&selector, window, Self::oye_al_selector);
        self.selector = Some((selector, oye));
        self.sugerencias.update(cx, |lista, cx| lista.cierra(cx));
        cx.notify();
    }

    fn cierra_el_selector(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((selector, _)) = self.selector.take() else { return };
        // Si el teclado ya se ha ido a otra parte, allí se queda.
        if selector.focus_handle(cx).is_focused(window) {
            self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
        }
        cx.notify();
    }

    /// La lista abierta, por encima de su botón.
    pub(super) fn selector_abierto(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (selector, _) = self.selector.as_ref()?;
        let para = self.para_elegir(selector.read(cx).cual());
        Selector::flota(selector, para, |boton| Junto::a(boton).por_encima(), cx)
    }

    fn oye_al_selector(
        &mut self,
        _: &Entity<Selector>,
        aviso: &AvisoSelector,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match aviso {
            AvisoSelector::Piensa(gusto) => return self.pon_esfuerzo(gusto, cx),
            AvisoSelector::Modelo(gusto) => self.pon_modelo(gusto, cx),
            // Sigue abierta: los modelos entre los que se elige son otros.
            AvisoSelector::Paga(gusto) if gusto.clave_de == self.hilo.clave_de => return,
            AvisoSelector::Paga(gusto) => return self.pon_modelo(gusto, cx),
            AvisoSelector::Otro(gusto) if gusto.ia == self.hilo.ia => self.pon_modelo(gusto, cx),
            // El que solo explica es siempre Claude.
            AvisoSelector::Otro(_) if self.solo_explica() => {}
            AvisoSelector::Otro(gusto) => {
                let recado = self.lo_que_hay_escrito(cx);
                cx.emit(AvisoHilo::AlLado(gusto.clone(), recado));
            }
            AvisoSelector::Claves => cx.emit(AvisoHilo::Claves),
            AvisoSelector::Modo(modo) => self.pon_modo(modo, cx),
            AvisoSelector::SigueCon(ia) => self.sigue_con(*ia, cx),
            AvisoSelector::Conecta(ia, paso) => cx.emit(AvisoHilo::Conecta(*ia, *paso)),
            // Lo demás solo se ofrece al empezar.
            AvisoSelector::Marca(_)
            | AvisoSelector::Compara(_)
            | AvisoSelector::Carpeta(_)
            | AvisoSelector::OtraCarpeta
            | AvisoSelector::Cierra => {}
        }
        self.cierra_el_selector(window, cx);
    }

    /// En otro hilo, al lado, con lo que haya escrito.
    pub(super) fn sigue_con(&self, ia: Ia, cx: &mut Context<Self>) {
        if self.solo_explica() {
            return;
        }
        cx.emit(AvisoHilo::SigueCon(ia, self.lo_que_hay_escrito(cx)));
    }

    fn lo_que_hay_escrito(&self, cx: &App) -> Recado {
        Recado { texto: self.entrada.read(cx).value().to_string(), adjuntos: self.adjuntos.clone() }
    }

    /// Vale desde el próximo mensaje.
    pub(super) fn pon_modelo(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        if gusto.clave_de != self.hilo.clave_de {
            return self.paga_con(gusto, cx);
        }
        if self.modelo_en_uso.is_some() {
            self.antes = lo_elegido(&self.hilo);
        }
        (self.hilo.modelo, self.hilo.esfuerzo) = (gusto.modelo.clone(), gusto.esfuerzo.clone());
        // OpenCode solo tiene la clave del proveedor que llevaba: con uno de otro, al mandar se abre otra vez.
        let hay_que_abrirla = self.paga_de_otra_manera(cx);
        if !self.trabaja() {
            self.suelta_si_paga_de_otra_manera(cx);
        }
        let (modelo, esfuerzo) = para_pedir(gusto, &self.sabe(cx));
        // Si no se sabe cuál es, sigue con el que lleva hasta que se vuelva a abrir.
        if self.motor.is_none() || modelo.is_some() {
            (self.modelo_en_uso, self.esfuerzo_en_uso) = (None, None);
        }
        self.cambia_de_sitio(cx);
        // A la que sigue abierta, acabando lo suyo, no se le pide: de ese proveedor no sabe nada y diría que no.
        self.manda_al_motor(modelo.filter(|_| !hay_que_abrirla).map(Orden::Modelo), cx);
        self.manda_al_motor(esfuerzo.filter(|_| !hay_que_abrirla).map(Orden::Esfuerzo), cx);
    }

    fn pon_esfuerzo(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        if self.esfuerzo_en_uso.is_some() {
            self.antes = lo_elegido(&self.hilo);
        }
        self.hilo.esfuerzo = gusto.esfuerzo.clone();
        self.esfuerzo_en_uso = None;
        self.manda_al_motor(gusto.esfuerzo.clone().map(Orden::Esfuerzo), cx);
    }

    /// Dice que no a ponerse así: tampoco se le pide la próxima vez que se abra.
    pub(super) fn ha_dicho_que_no(&mut self, a: &Suceso, cx: &mut Context<Self>) {
        let elegido = lo_elegido(&self.hilo);
        let queda = lo_que_queda(a, &elegido, &self.antes, &self.sabe(cx));
        self.hilo.modelo = queda.modelo.clone();
        if queda.modelo != elegido.modelo && queda.esfuerzo != elegido.esfuerzo {
            // Lo que iba a pensar era para el otro, y puede haberle hecho caso en eso.
            self.pon_esfuerzo(&queda, cx);
        }
        self.hilo.esfuerzo = queda.esfuerzo;
        cx.emit(AvisoHilo::Cambia);
    }

    /// Si no está en marcha no hace falta: se lo encuentra puesto al arrancar.
    fn manda_al_motor(&self, orden: Option<Orden>, cx: &mut Context<Self>) {
        if let (Some(motor), Some(orden)) = (&self.motor, orden) {
            motor.dice(orden);
        }
        cx.emit(AvisoHilo::Cambia);
        cx.notify();
    }

    /// Lo que se estaba escribiendo en otro hilo. Se queda en el cuadro, sin mandarlo.
    pub fn deja_escrito(&mut self, recado: Recado, window: &mut Window, cx: &mut Context<Self>) {
        self.adjuntos = recado.adjuntos;
        self.entrada.update(cx, |entrada, cx| entrada.insert(recado.texto, window, cx));
        cx.notify();
    }

    /// Deja nombrado un archivo, o unas líneas suyas, junto a lo que ya hubiera escrito. No manda nada.
    pub fn nombra(
        &mut self,
        ruta: &Path,
        lineas: Option<(usize, usize)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dicho = nombra(ruta, lineas, &self.hilo.proyecto, self.hilo.ia == Ia::Claude);
        self.entrada.update(cx, |entrada, cx| pon_aparte(entrada, &dicho, window, cx));
    }
}

/// Con qué modelo se ha elegido que vaya un hilo y cuánto que piense.
pub(super) fn lo_elegido(hilo: &HiloGuardado) -> Gusto {
    Gusto { ia: hilo.ia, modelo: hilo.modelo.clone(), esfuerzo: hilo.esfuerzo.clone(), clave_de: hilo.clave_de.clone() }
}

/// Lo que queda elegido si dice que no a ponerse así: lo de antes o, si ya era eso, lo suyo de siempre. Si mientras
/// tanto se ha elegido otra cosa, esa.
fn lo_que_queda(no: &Suceso, elegido: &Gusto, antes: &Gusto, sabe: &Capacidades) -> Gusto {
    let (modelo, esfuerzo) = para_pedir(elegido, sabe);
    let vuelve = if antes == elegido { Gusto::de_serie(elegido.ia) } else { antes.clone() };
    // Que no quiera ese modelo no cambia con qué se paga.
    let vuelve = Gusto { clave_de: elegido.clave_de.clone(), ..vuelve };
    match no {
        Suceso::Modelo(no) if modelo.as_ref() == Some(no) => vuelve,
        Suceso::Esfuerzo(no) if esfuerzo == *no => Gusto { esfuerzo: vuelve.esfuerzo, ..elegido.clone() },
        _ => elegido.clone(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Capacidades, Gusto, Suceso, lo_que_queda};
    use crate::ias::Ia;
    use crate::motor::DeSiempre;

    #[test]
    fn si_dice_que_no_vuelve_lo_de_antes_y_si_ya_se_ha_elegido_otra_cosa_esa() {
        let gusto = |modelo: &str, esfuerzo: &str| {
            Gusto { modelo: Some(modelo.into()), esfuerzo: Some(esfuerzo.into()), ..Gusto::de_serie(Ia::OpenCode) }
        };
        let (modelo, piensa) = (|m: &str| Suceso::Modelo(m.into()), |n: &str| Suceso::Esfuerzo(Some(n.into())));
        let sabe = Capacidades {
            de_siempre: Some(DeSiempre { modelo: "molde".into(), esfuerzo: None }),
            ..Default::default()
        };
        let (antes, elegido) = (gusto("hogaza", "high"), gusto("roto", "low"));
        for (no, se_queda) in [
            (modelo("roto"), antes.clone()),
            (piensa("low"), gusto("roto", "high")),
            (modelo("centeno"), elegido.clone()),
            (piensa("max"), elegido.clone()),
        ] {
            assert_eq!(lo_que_queda(&no, &elegido, &antes, &sabe), se_queda, "{no:?}");
        }
        let de_siempre = Gusto::de_serie(Ia::OpenCode);
        // «El de siempre» se le pide por su nombre.
        assert_eq!(lo_que_queda(&modelo("molde"), &de_siempre, &antes, &sabe), antes);
        // Se abre con el que ya tenía, y ahora no lo quiere.
        assert_eq!(lo_que_queda(&modelo("roto"), &elegido, &elegido, &sabe), de_siempre);
        let sin_pensar = Gusto { esfuerzo: None, ..elegido.clone() };
        assert_eq!(lo_que_queda(&piensa("low"), &elegido, &elegido, &sabe), sin_pensar);
    }
}
