// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuánto lleva lleno el chat: el arco que hay al lado del modelo, y empezar de nuevo o resumir cuando se llena.

use std::time::Instant;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::globo::{AvisoGlobo, Datos, Globo, Momento};
use super::{AvisoHilo, Conversacion, Recado};
use crate::charla::Pieza;
use crate::claves::{Tarifas, cabe_en_opencode};
use crate::escribir::ajuste;
use crate::hilo::Estado;
use crate::ias::{Ia, Instaladas};
use crate::idioma::t;
use crate::largos::cache::Cache;
use crate::lleno::{Enterada, Lleno, Nivel, Tope};
use crate::motor::{Orden, Suceso};
use crate::selector::colgador;
use crate::tema::ConTintes as _;

/// Lo que se recuerda del medidor mientras el chat está abierto. Lo que mide va con el hilo.
pub(super) struct Medidor {
    enterada: Enterada,
    /// Si en este turno ya ha dicho cuánto lleva. Hasta entonces se enseña lo de antes.
    al_dia: bool,
    /// Lo que no ha tenido que leer de cero en el último turno, y si es de uno que ya ha acabado.
    cache: Option<Cache>,
    de_antes: bool,
    globo: Option<(Entity<Globo>, Subscription)>,
}

impl Medidor {
    /// Al volver a abrir un chat que ya iba lleno no se dice otra vez: queda en azul.
    pub fn de(lleno: Option<Lleno>, cx: &App) -> Self {
        let mut enterada = Enterada::default();
        enterada.de(nivel(lleno, cx));
        Self { enterada, al_dia: true, cache: None, de_antes: false, globo: None }
    }

    pub fn cache(&self) -> Option<Cache> {
        self.cache
    }

    /// La que empieza no ha leído nada todavía.
    pub fn sin_cache(&mut self) {
        (self.cache, self.de_antes) = (None, false);
    }

    pub fn dice_la_cache(&mut self, dicha: Cache) {
        self.cache = Some(match self.cache {
            Some(llevaba) if std::mem::take(&mut self.de_antes) => llevaba.y_luego(dicha),
            Some(llevaba) => llevaba.con(dicha),
            None => dicha,
        });
    }

    pub fn abierto(&self) -> bool {
        self.globo.is_some()
    }
}

fn nivel(lleno: Option<Lleno>, cx: &App) -> Nivel {
    lleno.map_or(Nivel::Bien, |lleno| lleno.nivel(Tope::puesto(cx)))
}

/// La cifra siempre; detrás, el tanto por ciento y el aviso si caben: lo que no, salta al renglón de abajo, que no
/// se ve.
fn lo_que_quepa(cifra: impl IntoElement, dicho: impl IntoIterator<Item = SharedString>) -> Div {
    const RENGLON: Rems = rems(1.25);
    div()
        .flex()
        .flex_wrap()
        .content_start()
        .gap_x(px(5.))
        .min_w_0()
        .h(RENGLON)
        .line_height(RENGLON)
        .overflow_hidden()
        .child(div().flex_none().child(cifra))
        .children(dicho.into_iter().map(|dicho| div().flex_none().whitespace_nowrap().child(dicho)))
}

impl Conversacion {
    pub(super) fn se_llena(&mut self, lleno: Lleno, cx: &mut Context<Self>) {
        self.medidor.al_dia = true;
        self.medidor.enterada.ha_cambiado(nivel(Some(lleno), cx));
        self.pon_lleno(Some(lleno), cx);
        self.mira_si_limpia(lleno.tanto(), cx);
    }

    /// Ha acabado sin decir cuánto lleva ahora: lo de antes ya no vale. A Claude se le pregunta justo después.
    pub(super) fn si_no_lo_ha_dicho(&mut self, cx: &mut Context<Self>) {
        if !self.medidor.al_dia && self.hilo.ia != Ia::Claude {
            self.pon_lleno(None, cx);
        }
    }

    fn pon_lleno(&mut self, lleno: Option<Lleno>, cx: &mut Context<Self>) {
        if self.hilo.lleno == lleno {
            return;
        }
        self.hilo.lleno = lleno;
        // A medio turno cambia a cada paso: se apunta cuando acaba.
        if !self.trabaja() {
            cx.emit(AvisoHilo::Cambia);
        }
        cx.notify();
    }

    /// Con otro modelo, lo hablado es lo mismo y el sitio no. OpenCode no lo dice hasta acabar el mensaje siguiente:
    /// mientras, lo que diga el catálogo y, si no está, nada antes que lo del otro.
    pub(super) fn cambia_de_sitio(&mut self, cx: &mut Context<Self>) {
        let (Ia::OpenCode, Some(lleno)) = (self.hilo.ia, self.hilo.lleno) else { return };
        let de_siempre = || self.sabe(cx).de_siempre.as_ref().map(|suyo| suyo.modelo.clone());
        let cabe = self.hilo.modelo.clone().or_else(de_siempre).and_then(|modelo| cabe_en_opencode(&Tarifas::catalogo(cx), &modelo));
        match cabe.and_then(|cabe| lleno.donde_caben(cabe)) {
            Some(lleno) => self.se_llena(lleno, cx),
            None => self.pon_lleno(None, cx),
        }
    }

    /// Lo que llevaba según su propio archivo: puede haber seguido en otro programa.
    pub(super) fn llevaba(&mut self, lleva: Option<u64>, cx: &mut Context<Self>) {
        // Si ya está abierta, sabe más ella.
        if let (Some(lleno), Some(lleva), None) = (self.hilo.lleno, lleva, &self.motor) {
            self.se_llena(lleno.con(lleva), cx);
            self.se_ha_enterado(cx);
        }
    }

    /// Va a empezar de nuevo. Al volver a abrir el chat, lo de antes se lee de su archivo; lo de las demás IA lo guarda
    /// Lup entero.
    pub(super) fn apunta_de_donde_viene(&mut self) {
        if self.hilo.ia == Ia::Claude && self.charla.se_ha_hablado() {
            self.hilo.empieza_otra();
        }
    }

    pub(super) fn se_ha_vaciado(&mut self, cx: &mut Context<Self>) {
        self.medidor.sin_cache();
        if let Some(lleno) = self.hilo.lleno {
            self.se_llena(lleno.con(0), cx);
        }
    }

    /// Sigue hablando o abre el globo: las palabras ya no hacen falta.
    pub(super) fn se_ha_enterado(&mut self, cx: &App) {
        self.medidor.enterada.de(nivel(self.hilo.lleno, cx));
    }

    /// «38 %», con su arco. Nada, si la IA no dice cuánto lleva.
    pub(super) fn cuanto_lleva(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (lleno, t) = (self.hilo.lleno?, cx.t());
        let nivel = nivel(Some(lleno), cx);
        let aviso = lleno.aviso(nivel);
        let letra = if nivel == Nivel::Bien { t.lana_media() } else { t.azul_letra() };
        let tanto = format!("{} %", lleno.tanto());
        let cache = self.medidor.cache.map(|cache| t!("Caché {} %", cache.tanto()));
        let explica: Vec<String> = aviso.map(String::from).into_iter().chain([lleno.en_fichas()]).chain(cache.clone()).collect();
        let explica = explica.join(". ");
        let a_la_vista = aviso.filter(|_| self.medidor.enterada.falta_decirle(nivel)).map(SharedString::from);
        // Si no cabe todo, lo de la caché es lo primero que sobra.
        let a_la_vista = a_la_vista.into_iter().chain(cache.map(|cache| format!("· {cache}").into()));
        let percha = self.medidor.globo.as_ref().map(|(globo, _)| globo.read(cx).percha());
        let boton = ajuste("medidor", false, cx)
            .flex_initial()
            .min_w_0()
            .accessibility_label(t!("Este chat va al {tanto}. {explica}"))
            .child(
                lo_que_quepa(
                    SharedString::from(tanto),
                    [SharedString::from(t!("de memoria"))].into_iter().chain(a_la_vista),
                )
                .text_color(letra),
            )
            .aria_expanded(percha.is_some())
            .when(percha.is_none(), |boton| boton.tooltip(explica))
            .on_click(cx.listener(|este, _, window, cx| este.abre_o_cierra_el_globo(window, cx)));
        // Es lo primero que cede: antes se queda en la cifra que se recorta el nombre del modelo.
        const CIFRA: Pixels = px(48.);
        let mut hueco = colgador(percha, boton).flex().min_w(CIFRA);
        hueco.style().flex_shrink = Some(1000.);
        Some(hueco)
    }

    /// Está en algo, espera un permiso o se están llevando sus cambios a otra carpeta.
    fn no_se_toca(&self) -> bool {
        self.trabaja() || !self.permisos.is_empty() || self.de_mudanza
    }

    fn para_el_globo(&self, cx: &App) -> Option<Datos> {
        let momento = if self.no_se_toca() {
            Momento::Ocupada
        } else if self.charla.se_ha_hablado() {
            Momento::Quieta
        } else {
            Momento::SinHablar
        };
        let ordenes = &self.sabe(cx).ordenes;
        let resume = self.hilo.ia == Ia::Codex || ordenes.iter().any(|orden| orden.nombre == "compact");
        Some(Datos {
            lleno: self.hilo.lleno?,
            momento,
            resume,
            de_fondo: !self.de_fondo.is_empty(),
            cache: self.medidor.cache.map(|cache| cache.tanto()),
            limpia: self.se_puede_limpiar(),
        })
    }

    fn abre_o_cierra_el_globo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.medidor.abierto() {
            return self.cierra_el_globo(window, cx);
        }
        let Some(datos) = self.para_el_globo(cx) else { return };
        self.se_ha_enterado(cx);
        let globo = cx.new(|cx| Globo::nuevo(datos, window, cx));
        let oye = cx.subscribe_in(&globo, window, |este, _, aviso, window, cx| {
            este.cierra_el_globo(window, cx);
            match aviso {
                AvisoGlobo::DeNuevo => este.empieza_de_nuevo(cx),
                AvisoGlobo::Resume => este.resume(cx),
                AvisoGlobo::Limpia => este.limpia(cx),
                AvisoGlobo::Cierra => {}
            }
        });
        self.medidor.globo = Some((globo, oye));
        self.sugerencias.update(cx, |lista, cx| lista.cierra(cx));
        cx.notify();
    }

    fn cierra_el_globo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((globo, _)) = self.medidor.globo.take() else { return };
        // Puede haber subido, o haber cambiado desde cuándo avisa, con él delante.
        self.se_ha_enterado(cx);
        // Si el teclado ya se ha ido a otra parte, allí se queda.
        if globo.focus_handle(cx).is_focused(window) {
            self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
        }
        cx.notify();
    }

    /// El globo abierto, por encima de su arco.
    pub(super) fn globo_abierto(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (globo, _) = self.medidor.globo.as_ref()?;
        Globo::flota(globo, self.para_el_globo(cx)?, cx)
    }

    /// Otra conversación en el mismo chat. La de antes no se borra: Claude la tiene en su lista, como todas.
    fn empieza_de_nuevo(&mut self, cx: &mut Context<Self>) {
        if self.no_se_toca() {
            return;
        }
        self.suelta_el_motor();
        self.de_fondo.clear();
        self.a_lo_hablado(cx);
        self.ya_no_se_deshace(cx);
        self.agentes.de_nuevo();
        self.enviado = Recado::default();
        self.pasa(Suceso::DeNuevo, cx);
        (self.hilo.sesion, self.hilo.corte) = (None, None);
        (self.desde, self.tardo) = (None, None);
        self.guarda(cx);
        self.pasa_a(Estado::Quieta, cx);
        self.lista.update(cx, |lista, cx| lista.scroll_to_end(cx));
        cx.emit(AvisoHilo::Cambia);
        // Se queda lista para lo siguiente, y dice lo que ocupan sus instrucciones.
        if Instaladas::de(self.hilo.ia, cx).is_some() {
            self.arranca(cx);
        }
    }

    fn resume(&mut self, cx: &mut Context<Self>) {
        if self.no_se_toca() || self.la_tiene_otro(cx) {
            return;
        }
        // Si falla no hay mensaje que volver a mandar.
        self.enviado = Recado::default();
        self.nueva_pieza(Pieza::Aviso(t!("Le has pedido que resuma lo anterior y siga.").into()), cx);
        self.lista.update(cx, |lista, cx| lista.scroll_to_end(cx));
        self.le_manda(Orden::Resume, cx);
    }

    /// Le manda algo que tiene que hacer: hasta que diga que ha acabado, está en ello.
    pub(super) fn le_manda(&mut self, orden: Orden, cx: &mut Context<Self>) -> bool {
        if !self.arranca(cx) {
            self.pasa_a(self.como_se_queda(), cx);
            return false;
        }
        self.ya_no_se_deshace(cx);
        if let Some(motor) = &self.motor {
            motor.dice(orden);
        }
        self.linea.update(cx, |linea, cx| linea.manda(cx));
        (self.medidor.al_dia, self.medidor.de_antes) = (false, true);
        (self.desde, self.tardo) = (Some(Instant::now()), None);
        self.pasa_a(self.en_marcha(), cx);
        true
    }
}
