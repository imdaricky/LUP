// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La hoja que cuelga del sitio en el que se está: cambiarlo, marcar lo que dejan las bases de un CTF y estar un rato
//! sin red.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Enter, Escape, MoveDown, MoveUp};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Clase, Puesto, SIN_RED, Sitio};
use crate::flotante::{Renglon, cabecera, hoja};
use crate::idioma::t;
use crate::piezas::{Pulsable as _, ahora};
use crate::selector::Percha;
use crate::tema::ConTintes as _;

pub struct Cierra;

pub struct Sitios {
    foco: FocusHandle,
    pub percha: Percha,
    /// Por qué renglón se va con las flechas.
    en: Option<usize>,
}

impl EventEmitter<Cierra> for Sitios {}

impl Focusable for Sitios {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fila {
    Sitio(Sitio),
    DejanExplicar,
    DejanConManos,
    SinRed,
}

fn filas(puesto: &Puesto) -> Vec<Fila> {
    let bases = (puesto.sitio == Some(Sitio::Ctf)).then_some([Fila::DejanExplicar, Fila::DejanConManos]);
    let sitios = Sitio::TODOS.into_iter().flat_map(|sitio| {
        let suyas = bases.filter(|_| sitio == Sitio::Ctf);
        std::iter::once(Fila::Sitio(sitio)).chain(suyas.into_iter().flatten())
    });
    sitios.chain([Fila::SinRed]).collect()
}

fn dicha(fila: Fila, puesto: &Puesto) -> Renglon {
    let (icono, nombre, detalle, marcado): (_, SharedString, SharedString, _) = match fila {
        Fila::Sitio(sitio) => (icono_de(sitio), sitio.nombre().into(), sitio.explicado().into(), puesto.sitio == Some(sitio)),
        Fila::DejanExplicar => {
            (IconName::MessageCircle, t!("Dejan que una IA te explique").into(), t!("Míralo en sus normas.").into(), puesto.bases.explica)
        }
        Fila::DejanConManos => {
            (IconName::Terminal, t!("Dejan que una IA haga cosas").into(), t!("Casi ninguno.").into(), puesto.bases.con_manos)
        }
        Fila::SinRed => match puesto.quedan() {
            Some(quedan) => (
                IconName::Hourglass,
                t!("Acabar el rato sin red").into(),
                t!("Quedan {quedan} min. Al acabar, la IA vuelve sola.").into(),
                true,
            ),
            None => (
                IconName::Hourglass,
                t!("20 minutos sin red").into(),
                t!("Se apaga la IA y lo intentas tú. La chuleta y el repaso siguen.").into(),
                false,
            ),
        },
    };
    Renglon { icono, nombre, letras: vec![], detalle, valor: "".into(), marcado: Some(marcado) }
}

fn icono_de(sitio: Sitio) -> IconName {
    match sitio {
        Sitio::Mia => IconName::Monitor,
        Sitio::TryHackMe => IconName::GraduationCap,
        Sitio::HackTheBox => IconName::Box,
        Sitio::Ctf => IconName::Flag,
        Sitio::Examen => IconName::Lock,
    }
}

impl Sitios {
    pub fn nuevos(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        cx.observe_global::<Clase>(|_, cx| cx.notify()).detach();
        Self { foco, percha: Percha::default(), en: None }
    }

    fn mueve(&mut self, paso: isize, cx: &mut Context<Self>) {
        let puesto = Clase::puesta(cx);
        let filas = filas(&puesto);
        let va = self.en.or_else(|| filas.iter().position(|fila| dicha(*fila, &puesto).marcado == Some(true)));
        let nuevo = va.map_or(0, |va| va as isize + paso).rem_euclid(filas.len() as isize);
        self.en = Some(nuevo as usize);
        cx.stop_propagation();
        cx.notify();
    }

    fn elige(&mut self, fila: Fila, cx: &mut Context<Self>) {
        match fila {
            Fila::Sitio(sitio) => Clase::va_a(sitio, cx),
            Fila::DejanExplicar => Clase::cambia(cx, |puesto| puesto.bases.explica = !puesto.bases.explica),
            Fila::DejanConManos => Clase::cambia(cx, |puesto| puesto.bases.con_manos = !puesto.bases.con_manos),
            Fila::SinRed => Clase::sin_red(cx),
        }
        // En un CTF falta marcar lo que dejan sus bases.
        if !matches!(fila, Fila::Sitio(Sitio::Ctf) | Fila::DejanExplicar | Fila::DejanConManos) {
            cx.emit(Cierra);
        }
        cx.notify();
    }
}

impl Clase {
    /// Empieza el rato sin red, o lo acaba si ya se estaba.
    pub fn sin_red(cx: &mut App) {
        Self::cambia(cx, |puesto| puesto.sin_red = if puesto.quedan().is_some() { 0 } else { ahora() + SIN_RED });
    }
}

impl Render for Sitios {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let puesto = Clase::puesta(cx);
        let filas = filas(&puesto);
        let pinta = |(ix, fila): (usize, &Fila)| {
            let (fila, renglon) = (*fila, dicha(*fila, &puesto));
            let de_las_bases = matches!(fila, Fila::DejanExplicar | Fila::DejanConManos);
            renglon
                .pinta_explicado(self.en == Some(ix), cx)
                .id(("sitio", ix))
                .pulsable(renglon.nombre.clone())
                .aria_toggled(if renglon.marcado == Some(true) { Toggled::True } else { Toggled::False })
                .cursor_pointer()
                .hover(|fila| fila.bg(cx.t().roce()))
                .when(de_las_bases, |fila| fila.ml(px(26.)))
                .on_click(cx.listener(move |este, _, _, cx| este.elige(fila, cx)))
        };
        hoja(cx)
            .id("sitios")
            .max_w(px(520.))
            .track_focus(&self.foco)
            .key_context("Input")
            .capture_action(cx.listener(|este, _: &MoveUp, _, cx| este.mueve(-1, cx)))
            .capture_action(cx.listener(|este, _: &MoveDown, _, cx| este.mueve(1, cx)))
            .capture_action(cx.listener(|este, _: &Enter, _, cx| {
                cx.stop_propagation();
                let filas = self::filas(&Clase::puesta(cx));
                if let Some(fila) = este.en.and_then(|en| filas.get(en)) {
                    este.elige(*fila, cx);
                }
            }))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.stop_propagation();
                cx.emit(Cierra);
            }))
            .on_mouse_down_out(cx.listener(|este, raton: &MouseDownEvent, _, cx| {
                // Al botón que la abre le toca a él cerrarla.
                if !este.percha.sitio().is_some_and(|sitio| sitio.contains(&raton.position)) {
                    cx.emit(Cierra);
                }
            }))
            .child(cabecera(t!("Dónde estás"), cx))
            .children(filas.iter().enumerate().map(pinta))
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Fila, filas};
    use crate::clase::{Puesto, Sitio};

    #[test]
    fn las_bases_solo_se_marcan_en_un_ctf() {
        let en = |sitio| filas(&Puesto { sitio, ..Puesto::default() });
        assert_eq!(en(None).len(), 6);
        assert!(!en(Some(Sitio::Examen)).contains(&Fila::DejanConManos));
        let ctf = en(Some(Sitio::Ctf));
        let donde = ctf.iter().position(|fila| *fila == Fila::Sitio(Sitio::Ctf)).unwrap();
        assert_eq!(ctf[donde + 1..donde + 3], [Fila::DejanExplicar, Fila::DejanConManos]);
    }
}
