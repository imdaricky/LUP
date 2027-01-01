// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Parar a la IA, decirle que no o contestarle con lo que ya había en el cuadro no tiene vuelta atrás: la tecla se pide
//! dos veces, y a la primera se dice. Lo que se abre y se cierra, con una basta.

use std::time::{Duration, Instant};

use gpui_kit::*;

use super::Conversacion;
use crate::idioma::t;
use crate::motor::ClasePermiso;
use crate::tema::ConTintes as _;

/// El rato que se espera a la segunda.
const ESPERA: Duration = Duration::from_secs(3);

/// Lo que haría la segunda. Con el permiso va cuál es: la primera para uno no cuenta para el siguiente.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Que {
    Parar,
    Negar(String),
    Contestar(String),
    Permitir(String),
}

impl Que {
    fn dicho(&self) -> &'static str {
        match self {
            Self::Parar => t!("Otra vez Esc para parar"),
            Self::Negar(_) => t!("Otra vez Esc para decir que no"),
            Self::Contestar(_) => t!("Otra vez Intro para contestar con esto"),
            Self::Permitir(_) => t!("Otra vez Ctrl Intro para permitir"),
        }
    }
}

#[derive(Default)]
pub(super) struct DosVeces(Option<(Que, Instant)>);

impl DosVeces {
    /// Si ya es la segunda. Si es la primera, se apunta.
    fn otra(&mut self, que: Que, ahora: Instant) -> bool {
        let segunda = self.0.take().is_some_and(|(antes, cuando)| antes == que && ahora.duration_since(cuando) < ESPERA);
        if !segunda {
            self.0 = Some((que, ahora));
        }
        segunda
    }

    fn dicho(&self, ahora: Instant) -> Option<&'static str> {
        self.0.as_ref().filter(|(_, cuando)| ahora.duration_since(*cuando) < ESPERA).map(|(que, _)| que.dicho())
    }

    /// Lo de en medio ha cambiado: la próxima vuelve a ser la primera.
    pub(super) fn olvida(&mut self) {
        self.0 = None;
    }
}

impl Conversacion {
    fn es_la_segunda(&mut self, que: Que, cx: &mut Context<Self>) -> bool {
        cx.notify();
        if self.dos_veces.otra(que, Instant::now()) {
            return true;
        }
        cx.spawn(async move |este, cx| {
            cx.background_executor().timer(ESPERA).await;
            este.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
        false
    }

    /// Esc, cuando ya no hay nada que cerrar: dice que no a lo que pide y, si no pide nada, la para.
    pub(super) fn niega_o_para(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(permiso) = self.permisos.front() {
            let que = Que::Negar(permiso.id.clone());
            if self.borrador.se_ha_visto() && self.es_la_segunda(que, cx) {
                self.niega(window, cx);
            }
        } else if self.trabaja() && self.es_la_segunda(Que::Parar, cx) {
            self.para(cx);
        }
    }

    /// Intro con unas preguntas delante, o Ctrl Intro con un permiso. Si en el cuadro ya había algo cuando salieron, iba
    /// para otra cosa: se pregunta antes de darlo por respuesta.
    pub(super) fn contesta_con_el_teclado(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(permiso) = self.permisos.front() else { return };
        let que = match &permiso.clase {
            ClasePermiso::Preguntas(preguntas) => {
                let escrito = self.entrada.read(cx).value();
                self.borrador.contestaria_con(preguntas, &escrito).then(|| Que::Contestar(permiso.id.clone()))
            }
            // Lo delicado no se concede con el teclado ni a la segunda.
            _ => (!permiso.delicado).then(|| Que::Permitir(permiso.id.clone())),
        };
        let que = que.filter(|_| self.borrador.habia && self.borrador.se_ha_visto());
        if que.is_none_or(|que| self.es_la_segunda(que, cx)) {
            self.da_permiso(window, cx);
        }
    }

    /// La línea que pide la segunda, en el sitio de lo que lleva el chat: así no se mueve nada.
    pub(super) fn pide_la_segunda(&self, cx: &App) -> Option<Div> {
        let dicho = self.dos_veces.dicho(Instant::now())?;
        let linea = div().px_2().min_w_0().truncate().text_sm().text_color(cx.t().lana());
        Some(linea.child(div().id("otra-vez").role(Role::Status).aria_label(dicho).child(dicho)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::{DosVeces, Duration, Instant, Que};

    #[test]
    fn hace_falta_dos_veces_lo_mismo_y_en_tres_segundos() {
        let (ya, mut dos) = (Instant::now(), DosVeces::default());
        let tras = |segundos| ya + Duration::from_secs_f32(segundos);
        assert!(!dos.otra(Que::Parar, ya));
        assert_eq!(dos.dicho(tras(2.9)), Some("Otra vez Esc para parar"));
        assert_eq!(dos.dicho(tras(3.1)), None);
        assert!(dos.otra(Que::Parar, tras(2.)));
        // Ya se ha hecho: la tercera es otra vez la primera.
        assert!(!dos.otra(Que::Parar, tras(2.5)));
        assert!(!dos.otra(Que::Parar, tras(6.)), "demasiado tarde");
    }

    #[test]
    fn la_primera_de_una_cosa_no_cuenta_para_otra() {
        let (ya, mut dos) = (Instant::now(), DosVeces::default());
        let negar = |id: &str| Que::Negar(id.into());
        assert!(!dos.otra(Que::Parar, ya) && !dos.otra(negar("uno"), ya));
        assert!(!dos.otra(negar("dos"), ya), "es otro permiso");
        assert!(dos.otra(negar("dos"), ya));
        assert!(!dos.otra(Que::Parar, ya));
        dos.olvida();
        assert!(!dos.otra(Que::Parar, ya));
    }
}
