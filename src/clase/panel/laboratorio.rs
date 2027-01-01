// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los laboratorios: dónde se entra, qué se puede tocar y quién lo ha dicho.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;

use super::{AvisoPanel, PanelClase, callado};
use crate::clase::laboratorio::programa;
use crate::clase::{Clase, Laboratorio};
use crate::idioma::{di, t};
use crate::piezas::Pulsable as _;
use crate::tema::{ConTintes as _, FIJA};

/// Lo que se pregunta de cada uno, y un ejemplo.
const CAMPOS: [(&str, &str); 5] = [
    ("Nombre", "Mi Debian"),
    ("IP", "192.168.1.20, o 127.0.0.1:2222 con otro puerto"),
    ("Usuario", "El tuyo en esa máquina"),
    ("Qué puedes tocar", "Solo esa, o sus IP"),
    ("Quién te da permiso", "Yo, que es mía. O el curso, o el hospital con su papel firmado"),
];

pub(super) struct Escrito {
    campos: [Entity<InputState>; 5],
    /// Se está escribiendo uno. Con su nombre, el que se está cambiando.
    abierto: Option<Option<String>>,
}

impl Escrito {
    pub(super) fn nuevo(window: &mut Window, cx: &mut Context<PanelClase>) -> Self {
        let campos = CAMPOS.map(|(_, ejemplo)| cx.new(|cx| InputState::new(window, cx).placeholder(di(ejemplo))));
        for campo in &campos {
            cx.subscribe_in(campo, window, |este, _, suceso: &InputEvent, window, cx| match suceso {
                InputEvent::PressEnter { .. } => este.guarda_el_laboratorio(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            })
            .detach();
        }
        Self { campos, abierto: None }
    }

    fn leido(&self, cx: &App) -> Laboratorio {
        let [nombre, donde, usuario, objetivos, permiso] = self.campos.each_ref().map(|campo| campo.read(cx).value());
        Laboratorio::de(&nombre, &donde, &usuario, &objetivos, &permiso)
    }

    fn vacio(&self, cx: &App) -> bool {
        self.campos.iter().all(|campo| campo.read(cx).value().is_empty())
    }
}

impl PanelClase {
    pub(super) fn hoja_de_laboratorio(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let suyos = Clase::puesta(cx).laboratorios;
        let hay_ssh = programa().is_some();
        let nuevo = self.laboratorio.abierto.is_none().then(|| {
            Self::letra("otro", if suyos.is_empty() { t!("Apuntar mi máquina") } else { t!("Apuntar otra") }, cx)
                .on_click(cx.listener(|este, _, window, cx| este.escribe_un_laboratorio(None, window, cx)))
        });
        let falta = (!hay_ssh).then(|| {
            div().text_color(cx.t().azul_letra()).child(
                t!("En este Windows no está ssh. Se pone en Configuración, Sistema, Características opcionales: «Cliente OpenSSH»."),
            )
        });
        div()
            .v_flex()
            .gap_4()
            .child(callado(
                t!("Entra con un clic en tu máquina virtual, por SSH. La contraseña te la pide la terminal y la escribes tú: Mr. Lup no la guarda."),
                cx,
            ))
            .children(falta)
            .child(div().v_flex().children(suyos.iter().enumerate().map(|(ix, uno)| self.un_laboratorio(ix, uno, hay_ssh, cx))))
            .children(nuevo.map(|boton| div().h_flex().ml(px(-8.)).child(boton)))
            .children(self.laboratorio.abierto.is_some().then(|| self.el_que_se_escribe(cx)))
            .into_any_element()
    }

    fn un_laboratorio(&self, ix: usize, uno: &Laboratorio, hay_ssh: bool, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let nombre = uno.nombre.clone();
        let abierta = self.abierta.as_ref() == Some(&nombre);
        let entra = Button::new(("entra", ix)).primary().small().label(t!("Entrar")).disabled(!hay_ssh).tooltip(uno.orden()).on_click(
            cx.listener({
                let nombre = nombre.clone();
                move |_, _, _, cx| cx.emit(AvisoPanel::Entra(nombre.clone()))
            }),
        );
        let fila = div()
            .id(("laboratorio", ix))
            .pulsable(nombre.clone())
            .aria_expanded(abierta)
            .h_flex()
            .flex_1()
            .min_w_0()
            .gap_4()
            .py_1()
            .cursor_pointer()
            .child(div().flex_none().text_color(t.lana()).child(nombre.clone()))
            .child(div().flex_1().min_w_0().truncate().font_family(FIJA).text_sm().text_color(t.lana_tenue()).child(uno.orden()))
            .on_click(cx.listener({
                let nombre = nombre.clone();
                move |este, _, _, cx| este.abre(&nombre, cx)
            }));
        let dentro = abierta.then(|| {
            let dato = |que: &'static str, dice: &str| {
                div()
                    .flex()
                    .gap_4()
                    .child(div().w(px(160.)).flex_none().text_color(t.lana_tenue()).child(que))
                    .child(div().flex_1().min_w_0().text_color(t.lana_media()).child(dice.to_string()))
            };
            let (para_cambiar, para_quitar) = (nombre.clone(), nombre.clone());
            div()
                .v_flex()
                .gap_1()
                .pl(px(20.))
                .pb_3()
                .child(dato(t!("Puedes tocar"), &uno.objetivos))
                .child(dato(t!("Permiso de"), &uno.permiso))
                .child(
                    div()
                        .h_flex()
                        .ml(px(-8.))
                        .child(Self::letra("cambia", t!("Cambiar"), cx).on_click(
                            cx.listener(move |este, _, window, cx| este.escribe_un_laboratorio(Some(&para_cambiar), window, cx)),
                        ))
                        .child(Self::letra("quita", t!("Quitar"), cx).on_click(cx.listener(move |_, _, _, cx| {
                            Clase::cambia(cx, |puesto| puesto.laboratorios.retain(|uno| uno.nombre != para_quitar));
                        }))),
                )
        });
        div().v_flex().child(div().h_flex().gap_4().child(fila).child(entra)).children(dentro)
    }

    fn escribe_un_laboratorio(&mut self, cual: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let suyo = cual.and_then(|nombre| Clase::puesta(cx).laboratorios.into_iter().find(|uno| uno.nombre == nombre));
        let suyo = suyo.unwrap_or_default();
        let dichos = [suyo.nombre.clone(), suyo.sitio(), suyo.usuario, suyo.objetivos, suyo.permiso];
        for (campo, dicho) in self.laboratorio.campos.iter().zip(dichos) {
            campo.update(cx, |campo, cx| campo.set_value(dicho, window, cx));
        }
        self.laboratorio.abierto = Some(cual.map(Into::into));
        let primero = self.laboratorio.campos[0].focus_handle(cx);
        window.focus(&primero, cx);
        cx.notify();
    }

    fn guarda_el_laboratorio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (leido, Some(antes)) = (self.laboratorio.leido(cx), self.laboratorio.abierto.clone()) else { return };
        if self.que_le_falta(&leido, antes.as_deref(), cx).is_some() {
            return;
        }
        Clase::cambia(cx, |puesto| match puesto.laboratorios.iter_mut().find(|uno| Some(&uno.nombre) == antes.as_ref()) {
            Some(uno) => *uno = leido,
            None => puesto.laboratorios.push(leido),
        });
        self.laboratorio.abierto = None;
        window.focus(&self.foco, cx);
        cx.notify();
    }

    fn que_le_falta(&self, leido: &Laboratorio, antes: Option<&str>, cx: &App) -> Option<&'static str> {
        let repetido = Clase::puesta(cx).laboratorios.iter().any(|uno| uno.nombre == leido.nombre && Some(uno.nombre.as_str()) != antes);
        leido.falla().or_else(|| repetido.then_some(t!("Ya hay uno con ese nombre.")))
    }

    fn el_que_se_escribe(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let antes = self.laboratorio.abierto.clone().flatten();
        let falta = self.que_le_falta(&self.laboratorio.leido(cx), antes.as_deref(), cx);
        let campos = CAMPOS.iter().zip(&self.laboratorio.campos).map(|((nombre, _), campo)| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_4()
                .child(div().w(px(160.)).flex_none().text_color(t.lana_media()).child(di(nombre)))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.))
                        .max_w(px(460.))
                        .border_b_1()
                        .border_color(t.hebra_fuerte())
                        .child(Input::new(campo).appearance(false).aria_label(*nombre)),
                )
        });
        let avisa = falta.filter(|_| !self.laboratorio.vacio(cx)).map(|falta| callado(falta, cx));
        div().v_flex().gap_2().children(campos).children(avisa).child(
            div()
                .h_flex()
                .gap_2()
                .pt_1()
                .child(
                    Button::new("guarda").primary().small().label(t!("Guardar")).disabled(falta.is_some())
                        .on_click(cx.listener(|este, _, window, cx| este.guarda_el_laboratorio(window, cx))),
                )
                .child(Self::letra("deja", t!("Dejarlo"), cx).on_click(cx.listener(|este, _, _, cx| {
                    este.laboratorio.abierto = None;
                    cx.notify();
                }))),
        )
    }
}
