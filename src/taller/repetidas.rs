// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una tecla es de quien la oye primero. Esc, Intro y Ctrl+W quitan lo que está delante: el principio, el buscador,
//! un menú, una pregunta. Si se quedan apretadas, o se dan dos veces, llegarían a lo que aparece debajo: Esc para a
//! la IA o le niega un permiso, Intro manda lo que estaba a medio escribir y Ctrl+W quita una columna.

use std::time::{Duration, Instant};

use gpui_kit::*;

use super::Taller;
use crate::conversacion::Tecla;

/// Dos veces tan seguidas es una sola: aún no ha dado tiempo a ver qué ha hecho la primera.
const SEGUIDAS: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(super) struct Repetidas<Q> {
    tecla: Tecla,
    ultima: Option<Oida<Q>>,
}

/// La última que no sobraba.
struct Oida<Q> {
    cual: String,
    quien: Q,
    en_el_principio: bool,
    cuando: Instant,
}

impl<Q: PartialEq> Repetidas<Q> {
    /// Se mira antes de que la oiga nadie; `quien` es quien la va a oír.
    fn sobra(&mut self, tecla: &Keystroke, quien: Q, en_el_principio: bool, ahora: Instant) -> bool {
        let cual = tecla.key.as_str();
        if self.ultima.as_ref().is_some_and(|ultima| ultima.cual != cual) {
            // Entre medias se ha dado otra: ya no es la misma, repetida.
            (self.tecla, self.ultima) = (Tecla::default(), None);
        }
        let quita = match cual {
            "escape" => true,
            "enter" => !tecla.modifiers.shift,
            "w" => tecla.modifiers.control,
            "q" => tecla.modifiers.alt,
            // Alt Mayús 1, 2 y 3 mandan un panel a otro escritorio: apretada, se irían todos detrás.
            "1" | "2" | "3" if tecla.modifiers.alt && tecla.modifiers.shift => {
                let repite = !self.tecla.nueva(ahora);
                self.ultima.get_or_insert(Oida { cual: cual.to_string(), quien, en_el_principio, cuando: ahora });
                return repite;
            }
            _ => false,
        };
        if !quita {
            return false;
        }
        let repite = !self.tecla.nueva(ahora);
        let de_otro = self.ultima.as_ref().is_some_and(|ultima| {
            // Ctrl+W y Alt+Q son de la mesa entera: quitar varias columnas seguidas está bien, si se están viendo.
            let otro = if matches!(cual, "w" | "q") { ultima.en_el_principio != en_el_principio } else { ultima.quien != quien };
            otro && (repite || ahora.duration_since(ultima.cuando) < SEGUIDAS)
        });
        // El Esc que quita una lista no sale, además, del principio.
        let sobra = de_otro || (repite && en_el_principio && cual == "escape");
        if !sobra {
            self.ultima = Some(Oida { cual: cual.to_string(), quien, en_el_principio, cuando: ahora });
        }
        sobra
    }

    /// Sin mirar Ctrl, que se puede soltar antes que la W.
    pub(super) fn suelta(&mut self, tecla: &Keystroke) {
        if self.ultima.as_ref().is_some_and(|ultima| ultima.cual == tecla.key) {
            self.tecla.suelta();
        }
    }
}

impl Taller {
    /// Va antes que nadie: que ni el cuadro de escribir, ni un hilo, ni el programa de un terminal oigan la que sobra.
    pub(super) fn vigila_las_repetidas(cx: &mut Context<Self>) -> Subscription {
        let este = cx.entity().downgrade();
        cx.intercept_keystrokes(move |suceso, window, cx| {
            let foco = window.focused(cx).map(|foco| foco.downgrade());
            let sobra = este.update(cx, |este, _| {
                este.repetidas.sobra(&suceso.keystroke, foco, este.mesa.tapada(), Instant::now())
            });
            if sobra.unwrap_or(false) {
                cx.stop_propagation();
            }
        })
    }
}

#[cfg(test)]
mod pruebas {
    use std::time::{Duration, Instant};

    use gpui_kit::Keystroke;

    use super::Repetidas;

    struct Teclado {
        repetidas: Repetidas<&'static str>,
        empieza: Instant,
    }

    impl Teclado {
        fn nuevo() -> Self {
            Self { repetidas: Repetidas::default(), empieza: Instant::now() }
        }

        /// Se aprieta a tantos milisegundos, y la va a oír ese. Devuelve si sobra.
        fn sobra(&mut self, ms: u64, cual: &'static str, quien: &'static str) -> bool {
            let ahora = self.empieza + Duration::from_millis(ms);
            self.repetidas.sobra(&Keystroke::parse(cual).unwrap(), quien, quien == "principio", ahora)
        }

        fn suelta(&mut self, cual: &'static str) {
            self.repetidas.suelta(&Keystroke::parse(cual).unwrap());
        }
    }

    /// Lo que está delante y se quita, y con qué tecla.
    const SE_QUITA: [(&str, &str); 6] = [
        ("escape", "principio"),
        ("ctrl-w", "principio"),
        ("alt-q", "principio"),
        ("escape", "buscador"),
        ("escape", "menú"),
        ("enter", "buscador"),
    ];

    #[test]
    fn si_se_queda_apretada_no_llega_a_lo_de_debajo() {
        for (cual, delante) in SE_QUITA {
            let mut teclado = Teclado::nuevo();
            assert!(!teclado.sobra(0, cual, delante));
            // Ya se ha quitado, y sigue apretada.
            for ms in [500, 533, 1_500, 2_600] {
                assert!(teclado.sobra(ms, cual, "hilo"), "{cual}");
            }
            // Al soltarla y darle otra vez ya se ve lo que hay: esa sí va para el hilo.
            teclado.suelta(cual);
            assert!(!teclado.sobra(3_000, cual, "hilo"), "{cual}");
        }
    }

    #[test]
    fn dos_seguidas_son_una() {
        for (cual, delante) in SE_QUITA {
            let mut teclado = Teclado::nuevo();
            assert!(!teclado.sobra(0, cual, delante));
            teclado.suelta(cual);
            assert!(teclado.sobra(150, cual, "hilo"), "{cual}");
            teclado.suelta(cual);
            assert!(!teclado.sobra(900, cual, "hilo"), "{cual}");
        }
    }

    #[test]
    fn el_intro_que_elige_volver_al_principio_no_manda_el_borrador() {
        let mut teclado = Teclado::nuevo();
        assert!(!teclado.sobra(0, "enter", "buscador"));
        assert!(teclado.sobra(500, "enter", "principio"));
        teclado.suelta("enter");
        assert!(!teclado.sobra(2_000, "enter", "principio"));
    }

    #[test]
    fn el_esc_que_quita_una_lista_no_sale_ademas_del_principio() {
        let mut teclado = Teclado::nuevo();
        // La lista de «@» la lleva el mismo cuadro de escribir: quien la oye no cambia.
        assert!(!teclado.sobra(0, "escape", "principio"));
        assert!(teclado.sobra(500, "escape", "principio"));
        teclado.suelta("escape");
        assert!(!teclado.sobra(700, "escape", "principio"));
    }

    #[test]
    fn para_quien_ya_la_estaba_oyendo_no_sobra() {
        // En un terminal o en un archivo, dejarla apretada es cosa suya.
        for cual in ["escape", "enter"] {
            let mut teclado = Teclado::nuevo();
            assert_eq!([0, 500, 533].map(|ms| teclado.sobra(ms, cual, "terminal")), [false; 3], "{cual}");
        }
    }

    #[test]
    fn se_pueden_quitar_varias_columnas_seguidas() {
        let mut teclado = Teclado::nuevo();
        assert!(!teclado.sobra(0, "ctrl-w", "un hilo"));
        teclado.suelta("ctrl-w");
        assert!(!teclado.sobra(150, "ctrl-w", "otro hilo"));
    }

    #[test]
    fn apretada_solo_manda_un_panel_a_otro_escritorio() {
        let mut teclado = Teclado::nuevo();
        assert_eq!([0, 500, 533, 566].map(|ms| teclado.sobra(ms, "alt-shift-2", "un hilo")), [false, true, true, true]);
        teclado.suelta("alt-shift-2");
        assert!(!teclado.sobra(700, "alt-shift-2", "otro hilo"));
        // Escribir un dos no tiene nada que ver.
        assert_eq!([800, 833].map(|ms| teclado.sobra(ms, "2", "un hilo")), [false; 2]);
    }

    #[test]
    fn con_otra_tecla_entre_medias_ya_no_es_la_misma() {
        let mut teclado = Teclado::nuevo();
        // Intro lleva al principio y Esc, enseguida, sale.
        assert!(!teclado.sobra(0, "enter", "buscador") && !teclado.sobra(200, "escape", "principio"));
        // Se manda algo, Ctrl+2 y otro Intro en el terminal.
        let mut teclado = Teclado::nuevo();
        assert!(!teclado.sobra(0, "enter", "hilo") && !teclado.sobra(150, "ctrl-2", "hilo"));
        assert!(!teclado.sobra(300, "enter", "terminal"));
    }

    #[test]
    fn las_demas_teclas_no_sobran_nunca() {
        for cual in ["w", "shift-enter", "ctrl-j", "a"] {
            let mut teclado = Teclado::nuevo();
            assert!(!teclado.sobra(0, cual, "buscador") && !teclado.sobra(20, cual, "hilo"), "{cual}");
        }
    }
}
