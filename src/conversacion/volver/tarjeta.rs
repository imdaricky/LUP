//! La tarjeta de volver atrás, encima del cuadro de escribir: qué archivos vuelven, cada uno con sus líneas, qué no se
//! puede deshacer y entre qué se elige. Y, después, la línea para deshacerlo.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::Conversacion;
use super::super::copiar::TARJETA;
use super::super::piezas::ANCHO;
use super::plan::Plan;
use super::{Que, Volver, en_corto};
use crate::marcar::Zona;
use crate::motor::herramienta::Como;
use crate::piezas::{Pulsable as _, boton, cuenta, lineas, ruta_corta};
use crate::tema::{ConTintes as _, FIJA};
use crate::volver::Vuelta;
use crate::volver::punto::Hecho;
use crate::volver::vuelve::Archivo;

fn uno_o_varios(cuantos: usize, uno: &str, varios: &str) -> String {
    if cuantos == 1 { format!("1 {uno}") } else { format!("{cuantos} {varios}") }
}

/// Lo que se va de lo hablado.
fn lo_que_se_quita(se_van: usize) -> String {
    match se_van {
        0 | 1 => "Este mensaje y lo que vino después se quitan de aquí. Queda en el cuadro, para cambiarlo.".into(),
        2 => "Este mensaje y el siguiente se quitan de aquí, con sus respuestas. Este queda en el cuadro, para cambiarlo.".into(),
        n => format!(
            "Este mensaje y los {} siguientes se quitan de aquí, con sus respuestas. Este queda en el cuadro, para cambiarlo.",
            n - 1
        ),
    }
}

/// Qué le pasa al archivo, si las líneas no lo dicen solas.
fn que_le_pasa(como: Como) -> Option<&'static str> {
    match como {
        Como::Borra => Some("No estaba: se borra"),
        Como::Nuevo => Some("Ya no está: vuelve"),
        Como::Reescribe => Some("Vuelve entero"),
        otro => otro.dicho(),
    }
}

/// «2 órdenes de consola y 1 agente».
fn lo_que_no_se_deshace(hecho: &Hecho) -> String {
    let cosas = [
        (hecho.ordenes.len(), "orden de consola", "órdenes de consola"),
        (hecho.agentes.len(), "agente", "agentes"),
        (hecho.fuera.len(), "cosa en otros programas", "cosas en otros programas"),
        (hecho.archivos.len(), "archivo que no se sabe cómo estaba", "archivos que no se sabe cómo estaban"),
    ];
    let dichas: Vec<String> =
        cosas.into_iter().filter(|cosa| cosa.0 > 0).map(|(cuantas, una, varias)| uno_o_varios(cuantas, una, varias)).collect();
    match dichas.split_last() {
        Some((ultima, [])) => ultima.clone(),
        Some((ultima, otras)) => format!("{} y {ultima}", otras.join(", ")),
        None => String::new(),
    }
}

/// Cómo ha quedado después de volver.
fn como_ha_quedado(vuelta: &Vuelta) -> String {
    let archivos = match vuelta.archivos {
        1 => "Un archivo está como".into(),
        n => format!("{n} archivos están como"),
    };
    match (vuelta.hablado, vuelta.archivos) {
        (true, 0) => format!("Has vuelto a {}. Los archivos no han cambiado.", vuelta.mensaje),
        (true, _) => format!("Has vuelto a {}. {archivos} entonces.", vuelta.mensaje),
        (false, _) => format!("{archivos} antes de {}. La conversación sigue igual.", vuelta.mensaje),
    }
}

fn caja(cx: &App) -> Div {
    let t = cx.t();
    div().v_flex().w_full().rounded(px(11.)).border_1().border_color(t.hebra()).bg(t.hondo()).text_sm()
}

/// Una sola línea, con sus botones a la derecha.
fn linea(icono: IconName, mal: bool, dicho: impl Into<SharedString>, botones: Vec<AnyElement>, cx: &App) -> Div {
    let t = cx.t();
    let color = if mal { t.grana() } else { t.lana_tenue() };
    caja(cx).child(
        div()
            .h_flex()
            .gap_2p5()
            .pl_3()
            .pr_1p5()
            .py(px(5.))
            .min_h(px(36.))
            .child(Icon::new(icono).small().text_color(color))
            .child(div().flex_1().min_w_0().line_height(rems(1.25)).child(dicho.into()))
            .children(botones),
    )
}

impl Conversacion {
    /// Lo que haya que enseñar de volver atrás. Nada, casi siempre.
    pub(in crate::conversacion) fn tarjeta_de_volver(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let cierra = |cx: &mut Context<Self>| {
            boton("cierra-volver", IconName::X, "Cerrar (Esc)")
                .xsmall()
                .on_click(cx.listener(|este, _, window, cx| {
                    este.deja_lo_de_volver(window, cx);
                }))
                .into_any_element()
        };
        let suyo = match &self.volver {
            Volver::Nada => None,
            Volver::Mirando(_) => {
                Some(linea(IconName::Undo2, false, "Mirando qué cambiaría…", vec![cierra(cx)], cx).into_any_element())
            }
            Volver::EnEllo(dicho) => Some(linea(IconName::Undo2, false, *dicho, vec![], cx).into_any_element()),
            Volver::Dice { que, mal } => {
                let icono = if *mal { IconName::CircleAlert } else { IconName::Info };
                Some(linea(icono, *mal, que.clone(), vec![cierra(cx)], cx).into_any_element())
            }
            Volver::Ensena(plan) => Some(self.lo_que_va_a_pasar(plan, cx)),
        };
        // Con la tarjeta delante, deshacer lo de antes solo confundiría.
        let deshace = self.hilo.vueltas.last().filter(|_| matches!(self.volver, Volver::Nada | Volver::Dice { .. }));
        let deshace = deshace.map(|vuelta| {
            let boton = Button::new("deshaz-volver")
                .xsmall()
                .outline()
                .label("Deshacer")
                .tooltip("Se puede hasta que mandes algo")
                .disabled(self.ocupada())
                .on_click(cx.listener(|este, clic: &ClickEvent, window, cx| {
                    if clic.click_count() < 2 {
                        este.deshace_la_vuelta(window, cx);
                    }
                }));
            linea(IconName::Undo2, false, como_ha_quedado(vuelta), vec![boton.into_any_element()], cx)
        });
        if suyo.is_none() && deshace.is_none() {
            return None;
        }
        let sitio = div().v_flex().gap_1p5().w_full().max_w(ANCHO).mx_auto().pt_1().pb_2();
        Some(sitio.children(suyo).children(deshace).into_any_element())
    }

    /// Para que se siga viendo algo de la conversación.
    fn lo_que_cabe(&self) -> Pixels {
        self.hueco.map_or(px(320.), |hueco| (hueco.size.height * 0.42).clamp(px(120.), px(420.)))
    }

    fn lo_que_va_a_pasar(&self, plan: &Plan, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        self.marcado.pieza(TARJETA);
        let titulo = div()
            .h_flex()
            .gap_2p5()
            .pl_3()
            .pr_1p5()
            .pt(px(6.))
            .child(Icon::new(IconName::Undo2).small())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.marcado.llano(format!("Volver a {}", en_corto(&plan.texto)), cx)),
            )
            .child(boton("cierra-volver", IconName::X, "No tocar nada (Esc)").xsmall().on_click(cx.listener(
                |este, _, window, cx| {
                    este.deja_lo_de_volver(window, cx);
                },
            )));
        // Lo que se lee va bajo el título, y las filas que se abren, un poco más afuera: su dibujo queda en línea.
        let dentro = div()
            .id("lo-que-va-a-pasar")
            .v_flex()
            .gap_3()
            .max_h(self.lo_que_cabe())
            .overflow_y_scroll()
            .pl(px(33.))
            .pr_3()
            .pt_1()
            .pb_1()
            .line_height(rems(1.3))
            .child(div().text_color(t.lana_media()).child(self.marcado.llano(lo_que_se_quita(plan.se_van), cx)))
            .children(plan.se_le_cuenta.then(|| {
                let dicho = format!(
                    "{} empieza otra conversación: lo de antes de este mensaje se le pasa por escrito con lo próximo que le mandes.",
                    self.hilo.ia.nombre()
                );
                div().text_color(t.lana_media()).child(self.marcado.llano(dicho, cx))
            }))
            .child(self.los_archivos(plan, cx))
            .children((!plan.hecho.nada()).then(|| self.lo_ya_hecho(plan, cx)));
        let tarjeta = caja(cx).child(titulo).child(dentro).child(self.entre_que_se_elige(plan, cx));
        let tarjeta = match &plan.foco {
            Some(foco) => tarjeta.track_focus(foco),
            None => tarjeta,
        };
        self.marcado.zona(Zona::Fija).w_full().child(tarjeta).into_any_element()
    }

    fn los_archivos(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        if plan.archivos.is_empty() {
            let porque = plan.sin_archivos.clone().unwrap_or_default();
            return div().text_color(t.lana_media()).child(self.marcado.llano(porque, cx));
        }
        let titulo = match plan.cuantos_vuelven() {
            0 => "Los archivos han cambiado después: se quedan como están".to_string(),
            1 => "Vuelve a estar como estaba".into(),
            n => format!("{n} archivos vuelven a estar como estaban"),
        };
        div()
            .v_flex()
            .gap_0p5()
            .child(div().pb_0p5().font_weight(FontWeight::MEDIUM).child(titulo))
            .children(plan.archivos.iter().enumerate().map(|(ix, archivo)| self.un_archivo(ix, archivo, plan, cx)))
    }

    fn un_archivo(&self, ix: usize, archivo: &Archivo, plan: &Plan, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let ruta = ruta_corta(&archivo.cambio.ruta, &self.hilo.proyecto);
        let hay_lineas = !archivo.cambio.lineas.is_empty();
        let abierto = hay_lineas && plan.abierto == Some(ix);
        let vuelve = !archivo.otra_mano || plan.tambien.contains(&archivo.ruta);
        let renglon = div()
            .id(("vuelve", ix))
            .h_flex()
            .flex_1()
            .min_w_0()
            .gap_1p5()
            .min_h(px(26.))
            .ml(px(-22.))
            .pr_2()
            .rounded(px(6.))
            .child(
                div().w(px(16.)).flex_none().children(hay_lineas.then(|| {
                    let icono = if abierto { IconName::ChevronDown } else { IconName::ChevronRight };
                    Icon::new(icono).xsmall().text_color(t.lana_tenue())
                })),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(if vuelve { t.lana() } else { t.lana_tenue() })
                    .child(ruta.clone()),
            )
            .children(vuelve.then(|| cuenta(&archivo.cambio, cx)))
            .children(que_le_pasa(archivo.cambio.como).filter(|_| vuelve && !archivo.otra_mano).map(|dicho| {
                div().flex_none().text_color(t.lana_tenue()).child(dicho)
            }))
            .when(hay_lineas, |fila| {
                fila.pulsable(format!("Ver qué cambia en {ruta}"))
                    .aria_expanded(abierto)
                    .cursor_pointer()
                    .hover(|s| s.bg(t.roce()))
                    .on_click(cx.listener(move |este, _, _, cx| {
                        if let Volver::Ensena(plan) = &mut este.volver {
                            plan.abierto = (plan.abierto != Some(ix)).then_some(ix);
                            cx.notify();
                        }
                    }))
            });
        let suyo = archivo.ruta.clone();
        let otra_mano = archivo.otra_mano.then(|| {
            let el_otro = archivo.por.as_ref().map(|otro| ruta_corta(&otro.to_string_lossy(), &self.hilo.proyecto));
            let (dicho, nombre) = match (vuelve, el_otro) {
                (true, _) => ("Vuelve, y se va lo que cambió después".to_string(), "Dejarlo como está"),
                (false, None) => ("Ha cambiado después: se queda como está".into(), "Que vuelva también"),
                (false, Some(otro)) => (format!("Es el mismo que {otro}, que ha cambiado después: se quedan los dos"), "Que vuelvan los dos"),
            };
            div()
                .h_flex()
                .flex_wrap()
                .gap_x_2()
                .pb_1()
                .text_color(t.lana_tenue())
                .child(dicho)
                .child(Button::new(("tambien", ix)).xsmall().outline().label(nombre).on_click(cx.listener(
                    move |este, _, _, cx| {
                        if let Volver::Ensena(plan) = &mut este.volver {
                            plan.cambia_de_idea(&suyo);
                            cx.notify();
                        }
                    },
                )))
        });
        div()
            .v_flex()
            .child(div().h_flex().child(renglon))
            .children(otra_mano)
            .when(abierto, |caja| {
                caja.child(
                    div()
                        .id(("lineas-de", ix))
                        .mt_1()
                        .mb_2()
                        .rounded(px(7.))
                        .border_1()
                        .border_color(t.hebra())
                        .overflow_x_scroll()
                        .child(lineas(&archivo.cambio, &self.marcado, cx)),
                )
            })
            .into_any_element()
    }

    /// Lo que se hizo por otro lado. Plegado, dice cuánto; abierto, qué.
    fn lo_ya_hecho(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let abierto = plan.ve_lo_hecho;
        let dicho = format!("No se deshace: {}", lo_que_no_se_deshace(&plan.hecho));
        let renglon = div()
            .id("lo-ya-hecho")
            .pulsable(dicho.clone())
            .aria_expanded(abierto)
            .h_flex()
            .gap_1p5()
            .min_h(px(26.))
            .ml(px(-22.))
            .pr_2()
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|s| s.bg(t.roce()))
            .child(div().w(px(16.)).flex_none().child(
                Icon::new(if abierto { IconName::ChevronDown } else { IconName::ChevronRight })
                    .xsmall()
                    .text_color(t.lana_tenue()),
            ))
            .child(div().min_w_0().font_weight(FontWeight::MEDIUM).child(dicho))
            .on_click(cx.listener(|este, _, _, cx| {
                if let Volver::Ensena(plan) = &mut este.volver {
                    plan.ve_lo_hecho = !plan.ve_lo_hecho;
                    cx.notify();
                }
            }));
        let de_maquina = |dicho: &String| {
            div().font_family(FIJA).text_size(rems(0.8)).child(self.marcado.llano(dicho.clone(), cx)).into_any_element()
        };
        let llano = |dicho: &String| div().child(self.marcado.llano(dicho.clone(), cx)).into_any_element();
        div().v_flex().child(renglon).when(abierto, |caja| {
            caja.child(
                div()
                    .v_flex()
                    .gap_1()
                    .pt_0p5()
                    .pb_1()
                    .text_color(t.lana_media())
                    .children(plan.hecho.ordenes.iter().map(de_maquina))
                    .children(plan.hecho.agentes.iter().chain(&plan.hecho.fuera).map(llano))
                    .children(plan.hecho.archivos.iter().map(|ruta| llano(&ruta_corta(&ruta.to_string_lossy(), &self.hilo.proyecto)))),
            )
        })
    }

    fn entre_que_se_elige(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let con_archivos = plan.cuantos_vuelven() > 0;
        let ocupada = self.ocupada();
        let opcion = |boton: Button, que: Que, cx: &mut Context<Self>| {
            boton.small().disabled(ocupada).on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                if clic.click_count() < 2 {
                    este.vuelve(que, window, cx);
                }
            }))
        };
        let botones: Vec<Button> = if con_archivos {
            vec![
                opcion(Button::new("vuelve-todo").primary().label("Conversación y archivos"), Que::Todo, cx),
                opcion(Button::new("vuelve-lo-hablado").outline().label("Solo la conversación"), Que::Hablado, cx),
                opcion(Button::new("vuelven-los-archivos").outline().label("Solo los archivos"), Que::Archivos, cx),
            ]
        } else {
            vec![opcion(Button::new("vuelve-lo-hablado").primary().label("Volver"), Que::Hablado, cx)]
        };
        let pista = div().text_xs().text_color(cx.t().lana_tenue()).child("Lo podrás deshacer hasta que mandes algo");
        div().h_flex().flex_wrap().gap_2().pl(px(33.)).pr_3().pt_2().pb_3().children(botones).child(pista)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Hecho, Vuelta, como_ha_quedado, lo_que_no_se_deshace, lo_que_se_quita};

    #[test]
    fn se_dice_lo_que_se_quita_y_lo_que_no_se_deshace() {
        assert!(lo_que_se_quita(1).starts_with("Este mensaje y lo que vino después"));
        assert!(lo_que_se_quita(4).starts_with("Este mensaje y los 3 siguientes"));
        let mut hecho = Hecho { ordenes: vec!["a".into(), "b".into()], ..Hecho::default() };
        assert_eq!(lo_que_no_se_deshace(&hecho), "2 órdenes de consola");
        hecho.agentes.push("c".into());
        assert_eq!(lo_que_no_se_deshace(&hecho), "2 órdenes de consola y 1 agente");
        hecho.fuera.push("d".into());
        assert_eq!(lo_que_no_se_deshace(&hecho), "2 órdenes de consola, 1 agente y 1 cosa en otros programas");
        let hecho = Hecho { archivos: vec!["a.md".into()], ..Hecho::default() };
        assert_eq!(lo_que_no_se_deshace(&hecho), "1 archivo que no se sabe cómo estaba");
    }

    #[test]
    fn despues_se_dice_como_ha_quedado() {
        let hilo = serde_json::json!({"id": 7, "ia": "Claude", "proyecto": "C:\\pan", "titulo": "", "modo": "", "cuando": 0});
        let hilo: crate::guardado::HiloGuardado = serde_json::from_value(hilo).unwrap();
        let dice = |hablado, archivos| como_ha_quedado(&Vuelta { hablado, archivos, ..hilo.como_estaba("«Haz pan»".into()) });
        assert_eq!(dice(true, 0), "Has vuelto a «Haz pan». Los archivos no han cambiado.");
        assert_eq!(dice(true, 3), "Has vuelto a «Haz pan». 3 archivos están como entonces.");
        assert_eq!(dice(false, 1), "Un archivo está como antes de «Haz pan». La conversación sigue igual.");
        assert_eq!(dice(false, 2), "2 archivos están como antes de «Haz pan». La conversación sigue igual.");
    }
}
