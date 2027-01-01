// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo de la clase en la ventana: el sitio en el que se está, siempre a la vista arriba.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AlPrincipio, Donde, Puesto, Taller, Vivo};
use crate::clase::elige::{Cierra, Sitios};
use crate::clase::laboratorio::programa;
use crate::clase::panel::{AvisoPanel, Hoja, PanelClase};
use crate::clase::{self, Clase, Puesto as Elegido};
use crate::conversacion::Recado;
use crate::edicion;
use crate::flotante::Junto;
use crate::guardado::{Gusto, HiloGuardado};
use crate::ias::Ia;
use crate::idioma::t;
use crate::paleta::{Cosa, Dibujo, Eleccion, Mando};
use crate::selector::colgador;
use crate::terminal::Terminal;
use crate::tema::ConTintes as _;

/// Dónde se está y lo que hace ahí la IA, en una línea.
fn dicho(puesto: &Elegido, corto: bool) -> String {
    let Some((sitio, deja)) = puesto.sitio.zip(puesto.deja()) else { return t!("¿Dónde estás?").into() };
    let hace = match puesto.quedan() {
        Some(quedan) => t!("sin red, {quedan} min"),
        None if corto => return sitio.nombre().into(),
        None => deja.dicho().into(),
    };
    format!("{}: {hace}", sitio.nombre())
}

impl Taller {
    pub(super) fn boton_del_sitio(&self, corto: bool, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !edicion::es_mr() {
            return None;
        }
        let t = cx.t();
        let puesto = Clase::puesta(cx);
        let percha = self.sitios.as_ref().map(|(sitios, _)| sitios.read(cx).percha.clone());
        let entero = dicho(&puesto, false);
        // Sin sitio no hay IA: se ve que falta.
        let tinta = if puesto.sitio.is_some() && puesto.quedan().is_none() { t.lana_media() } else { t.azul_letra() };
        let boton = Button::new("sitio")
            .ghost()
            .small()
            .child(
                div()
                    .h_flex()
                    .gap_1()
                    .text_color(tinta)
                    .child(div().max_w(px(430.)).truncate().child(dicho(&puesto, corto)))
                    .child(Icon::new(IconName::ChevronDown).xsmall().text_color(t.lana_tenue())),
            )
            .accessibility_label(entero.clone())
            .aria_expanded(percha.is_some())
            .when(percha.is_none(), |boton| boton.tooltip(t!("{entero}. Aquí se cambia")))
            .on_click(cx.listener(|este, _, window, cx| este.abre_o_cierra_los_sitios(window, cx)));
        Some(colgador(percha, boton).flex_none())
    }

    pub(super) fn abre_o_cierra_los_sitios(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sitios.is_some() {
            return self.cierra_los_sitios(window, cx);
        }
        let sitios = cx.new(|cx| Sitios::nuevos(window, cx));
        let oye = cx.subscribe_in(&sitios, window, |este, _, _: &Cierra, window, cx| este.cierra_los_sitios(window, cx));
        self.sitios = Some((sitios, oye));
        cx.notify();
    }

    fn cierra_los_sitios(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((sitios, _)) = self.sitios.take() else { return };
        // Si el teclado ya se ha ido a otra parte, allí se queda.
        if sitios.focus_handle(cx).is_focused(window) {
            self.vuelve(window, cx);
        }
        cx.notify();
    }

    pub(super) fn los_sitios_abiertos(&self, cx: &App) -> Option<Deferred> {
        let (sitios, _) = self.sitios.as_ref()?;
        let boton = sitios.read(cx).percha.sitio()?;
        Some(deferred(Junto::a(boton).con(sitios.clone())))
    }
}

actions!(clase, [VeClase]);

pub(super) fn teclas() -> Vec<KeyBinding> {
    vec![KeyBinding::new("ctrl-shift-a", VeClase, None)]
}

/// Lo que se le puede pedir a Mr. Lup en «Buscar o hacer algo».
pub(super) fn mandos() -> Vec<Cosa> {
    if !edicion::es_mr() {
        return vec![];
    }
    let mando = |icono, nombre: &str, palabras, tecla, mando| Cosa {
        dibujo: Dibujo::Icono(icono),
        nombre: nombre.into(),
        detalle: String::new(),
        palabras,
        tecla,
        eleccion: Eleccion::Mando(mando),
    };
    vec![
        mando(IconName::GraduationCap, t!("Explicar una orden o un error"), t!("clase partes flags permisos"), t!("Ctrl Mayús A"), Mando::Clase(Hoja::Explicar)),
        mando(IconName::NotebookPen, t!("Apuntes de la clase"), t!("nota ordenes terminal marcar"), "", Mando::Clase(Hoja::Apuntes)),
        mando(IconName::BookOpen, t!("Chuleta de Linux"), t!("ordenes comandos ayuda ls grep chmod"), "", Mando::Clase(Hoja::Chuleta)),
        mando(IconName::Repeat, t!("Repasar mis órdenes"), t!("tarjetas dias memoria"), "", Mando::Clase(Hoja::Repaso)),
        mando(IconName::Server, t!("Laboratorio: entrar en mi máquina"), t!("ssh virtual ip debian kali"), "", Mando::Clase(Hoja::Laboratorio)),
        mando(IconName::Flag, t!("Cambiar de sitio"), "tryhackme hack the box ctf examen vulnhub dockerlabs", "", Mando::Sitio),
        mando(IconName::Hourglass, t!("20 minutos sin red"), t!("apagar ia solo examen"), "", Mando::SinRed),
    ]
}

impl Taller {
    pub(super) fn al_ver_la_clase(&mut self, _: &VeClase, window: &mut Window, cx: &mut Context<Self>) {
        let hoja = self.el_panel_de_clase().map_or(Hoja::Explicar, |(_, panel)| panel.read(cx).hoja());
        self.ve_la_clase(hoja, window, cx);
    }

    fn el_panel_de_clase(&self) -> Option<(u64, Entity<PanelClase>)> {
        self.mesa.todos().find_map(|hueco| match &hueco.cosa {
            Puesto::Clase(panel) => Some((hueco.id, panel.clone())),
            _ => None,
        })
    }

    pub(super) fn ve_la_clase(&mut self, hoja: Hoja, window: &mut Window, cx: &mut Context<Self>) {
        if !edicion::es_mr() {
            return;
        }
        if let Some((hueco, panel)) = self.el_panel_de_clase() {
            panel.update(cx, |panel, cx| panel.pon(hoja, window, cx));
            return self.enfoca(hueco, window, cx);
        }
        let panel = cx.new(|cx| PanelClase::nuevo(hoja, window, cx));
        cx.subscribe_in(&panel, window, |este, _, aviso, window, cx| este.oye_a_la_clase(aviso, window, cx)).detach();
        self.pone(Puesto::Clase(panel), Donde::AlLado, window, cx);
    }

    fn oye_a_la_clase(&mut self, aviso: &AvisoPanel, window: &mut Window, cx: &mut Context<Self>) {
        match aviso {
            AvisoPanel::Pregunta(texto) => self.pregunta_al_profe(texto.clone(), window, cx),
            AvisoPanel::Entra(nombre) => self.entra_en(nombre, window, cx),
            AvisoPanel::Dice(dicho) => self.avisa(Notification::success(dicho.clone()), cx),
            AvisoPanel::Falla(dicho) => self.avisa(Notification::error(dicho.clone()), cx),
        }
    }

    /// Se lo deja escrito en el chat que explica que se tenga más a mano o, si no hay ninguno, donde se empieza uno.
    fn pregunta_al_profe(&mut self, texto: String, window: &mut Window, cx: &mut Context<Self>) {
        let en_la_mesa = self.mesa.huecos().filter_map(|hueco| match hueco.cosa {
            Puesto::Hilo(id) => Some(id),
            _ => None,
        });
        let explica = |id: &u64| self.guardado(*id).is_some_and(|hilo| hilo.modo == clase::MODO) && self.vivos.contains_key(id);
        let chat = en_la_mesa.filter(explica).max_by_key(|id| self.mirados.iter().position(|otro| otro == id));
        if let Some(id) = chat
            && let Some(Vivo::Charla(charla)) = self.vivos.get(&id)
        {
            let charla = charla.clone();
            self.abre_hilo(id, false, window, cx);
            return charla.update(cx, |charla, cx| charla.deja_escrito(Recado { texto, adjuntos: vec![] }, window, cx));
        }
        match self.mesa.busca_aqui(Puesto::es_el_lanzador) {
            Some(hueco) => self.enfoca(hueco, window, cx),
            None => self.al_principio(&AlPrincipio, window, cx),
        }
        let lanzador = self.el_lanzador(window, cx);
        lanzador.update(cx, |lanzador, cx| {
            lanzador.que_solo_explique(cx);
            lanzador.deja_escrito(&texto, window, cx);
        });
    }

    /// El terminal de un hilo. El de un laboratorio entra solo en su máquina, también al volver a abrir Lup: si no,
    /// parecería que se está en ella y se estaría en este ordenador.
    pub(super) fn su_terminal(hilo: &HiloGuardado, cx: &mut App) -> anyhow::Result<Entity<Terminal>> {
        let suyo = Clase::puesta(cx).laboratorios.into_iter().find(|uno| uno.nombre == hilo.titulo && uno.falla().is_none());
        match suyo.zip(programa()) {
            Some((laboratorio, ssh)) => Terminal::abre_con(hilo.proyecto.clone(), laboratorio.para_entrar(&ssh), cx),
            None => Terminal::abre(hilo.proyecto.clone(), cx),
        }
    }

    fn entra_en(&mut self, nombre: &str, window: &mut Window, cx: &mut Context<Self>) {
        let carpeta = self.donde_se_mira().or_else(crate::ias::casa).unwrap_or_default();
        let id = self.apunta(Gusto::de_serie(Ia::Terminal), carpeta, self.memoria.modo.clone());
        if let Some(hilo) = self.guardado_mut(id) {
            hilo.titulo = nombre.into();
        }
        if self.despierta(id, window, cx) {
            self.pone(Puesto::Hilo(id), Donde::AlLado, window, cx);
        } else {
            self.memoria.hilos.retain(|hilo| hilo.id != id);
        }
    }

    /// En la cabecera de un terminal: que se está apuntando, y pararlo.
    pub(super) fn si_se_apunta(&self, hueco: u64, puesto: &Puesto, cx: &mut Context<Self>) -> Option<Button> {
        let terminal = matches!(puesto, Puesto::Hilo(id) if matches!(self.vivos.get(id), Some(Vivo::Terminal { .. })));
        if !edicion::es_mr() || !terminal {
            return None;
        }
        let elegido = Clase::puesta(cx);
        let (t, apunta) = (cx.t(), elegido.apunta());
        let (dice, explica) = match (apunta, elegido.sin_apuntar) {
            (true, _) => (t!("Apuntando"), t!("Cada orden y lo que contesta van a tus apuntes, con las claves tapadas. No las pilla todas. Púlsalo para pararlo")),
            (_, true) => (t!("Sin apuntar"), t!("No se guarda nada de lo que haces aquí. Púlsalo para que se apunte")),
            _ if elegido.sitio.is_none() => (t!("Sin apuntar"), t!("Di arriba en qué sitio estás, y se apunta")),
            _ => (t!("Sin apuntar"), t!("De un examen no se guarda nada")),
        };
        Some(
            Button::new(("apuntando", hueco))
                .ghost()
                .xsmall()
                .child(div().text_sm().text_color(if apunta { t.lana_media() } else { t.lana_tenue() }).child(dice))
                .accessibility_label(dice)
                .tooltip(explica)
                .on_click(cx.listener(|_, _, _, cx| Clase::cambia(cx, |puesto| puesto.sin_apuntar = !puesto.sin_apuntar))),
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::dicho;
    use crate::clase::{Puesto, Sitio};

    #[test]
    fn siempre_se_lee_donde_se_esta_y_que_hace_la_ia() {
        let en = |sitio| Puesto { sitio, ..Puesto::default() };
        assert_eq!(dicho(&en(None), true), "¿Dónde estás?");
        assert_eq!(dicho(&en(Some(Sitio::Examen)), false), "Examen: sin IA");
        assert_eq!(dicho(&en(Some(Sitio::HackTheBox)), true), "Hack The Box");
        // Lo que queda sin red se dice aunque no haya sitio para más.
        let sin_red = Puesto { sin_red: crate::piezas::ahora() + 1_200, ..en(Some(Sitio::Mia)) };
        assert_eq!(dicho(&sin_red, true), "Mi máquina: sin red, 20 min");
    }
}
