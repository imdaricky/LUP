// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El panel de lo que hace el lobo, y los títulos de los chats que ya había.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::{Taller, Vivo};
use crate::ayuda::{self, AvisoAyuda, Ayuda, DeDonde, Encargo, PanelAyuda};
use crate::guardado::HiloGuardado;
use crate::ias::Ia;
use crate::listas::Listas;
use crate::tema::ConTintes as _;

/// De un chat sin empezar no hay nada que leer.
fn sin_titulo(hilo: &HiloGuardado) -> bool {
    let hablado = hilo.sesion.is_some() || !hilo.titulo.is_empty();
    hilo.ia.conversa() && hablado && !hilo.titulo_a_mano && hilo.titulado.is_none()
}

impl Taller {
    pub(super) fn abre_la_ayuda(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sabe = self.memoria.proyecto.as_ref().and_then(|proyecto| Listas::de(Ia::Claude, proyecto, cx));
        let panel = cx.new(|cx| PanelAyuda::nuevo(sabe.unwrap_or_default(), self.los_sin_titulo(), window, cx));
        let oye = cx.subscribe_in(&panel, window, |este, _, aviso, window, cx| match aviso {
            AvisoAyuda::PonATodos => este.titula_los_que_hay(cx),
            AvisoAyuda::Para => este.deja_de_titular(cx),
            AvisoAyuda::ConectaClaude => {
                este.ayuda = None;
                este.abre_tus_ias(Some(Ia::Claude), None, window, cx);
            }
            // Encima de esta, que sigue donde estaba al volver.
            AvisoAyuda::Claves => este.abre_las_claves(window, cx),
            AvisoAyuda::Cierra => {
                este.ayuda = None;
                este.vuelve(window, cx);
            }
        });
        Ayuda::cambia(cx, Ayuda::ya_lo_ha_visto);
        self.ayuda = Some((panel, oye));
        cx.notify();
    }

    /// De qué IA es cada chat que aún no tiene un título del lobo ni de la persona.
    fn los_sin_titulo(&self) -> Vec<Ia> {
        self.memoria.hilos.iter().filter(|hilo| sin_titulo(hilo)).map(|hilo| hilo.ia).collect()
    }

    fn deja_de_titular(&mut self, cx: &mut Context<Self>) {
        self.titula = Task::ready(());
        Ayuda::cambia(cx, |ayuda| ayuda.tanda = None);
        self.pon_al_dia_el_panel(cx);
    }

    fn pon_al_dia_el_panel(&mut self, cx: &mut Context<Self>) {
        let quedan = self.los_sin_titulo();
        if let Some((panel, _)) = &self.ayuda {
            panel.update(cx, |panel, cx| panel.quedan(quedan, cx));
        }
    }

    /// Los pone de uno en uno, del más nuevo al más viejo. Al primero que falla se para: lo demás fallaría igual.
    fn titula_los_que_hay(&mut self, cx: &mut Context<Self>) {
        let ayuda = Ayuda::puesta(cx);
        let quien = match Ayuda::quien(cx) {
            Ok(quien) => quien,
            Err(porque) => return Ayuda::no_ha_podido(porque, cx),
        };
        let mut suyos: Vec<_> = self.memoria.hilos.iter().filter(|hilo| sin_titulo(hilo) && ayuda.titula_a(hilo.ia)).collect();
        suyos.sort_by_key(|hilo| std::cmp::Reverse(hilo.cuando));
        let encargos: Vec<(u64, Encargo)> = suyos
            .into_iter()
            .map(|hilo| {
                let de = match (hilo.ia, &hilo.sesion) {
                    (Ia::Claude, Some(sesion)) => DeDonde::Claude {
                        proyecto: hilo.proyecto.clone(),
                        sesion: sesion.clone(),
                        se_ve: vec![],
                    },
                    _ => DeDonde::Guardada(hilo.id),
                };
                (hilo.id, Encargo { quien: quien.clone(), ayuda: ayuda.clone(), de, tiene: String::new() })
            })
            .collect();
        let todos = encargos.len();
        if todos == 0 {
            return;
        }
        Ayuda::cambia(cx, |ayuda| ayuda.tanda = Some((0, todos)));
        self.titula = cx.spawn(async move |este, cx| {
            for (van, (id, encargo)) in encargos.into_iter().enumerate() {
                let dicho = cx.background_spawn(async move { ayuda::titula(encargo) }).await;
                let sigue = este.update(cx, |este, cx| {
                    Ayuda::cambia(cx, |ayuda| {
                        ayuda.apunta(&dicho);
                        ayuda.tanda = Some((van + 1, todos));
                    });
                    dicho.map(|titulado| este.titula_uno(id, titulado.que, cx)).is_ok()
                });
                if !matches!(sigue, Ok(true)) {
                    break;
                }
            }
            este.update(cx, |este, cx| {
                Ayuda::cambia(cx, |ayuda| ayuda.tanda = None);
                este.pon_al_dia_el_panel(cx);
            })
            .ok();
        });
    }

    /// Si no ha salido ninguno, tampoco se vuelve a intentar: no había de qué ponerlo.
    fn titula_uno(&mut self, id: u64, titulo: Option<String>, cx: &mut Context<Self>) {
        if let Some(Vivo::Charla(charla)) = self.vivos.get(&id) {
            charla.clone().update(cx, |charla, cx| charla.lo_titula(titulo, cx));
        } else if let Some(hilo) = self.guardado_mut(id).filter(|hilo| !hilo.titulo_a_mano) {
            hilo.titulado = Some(hilo.mensajes);
            if let Some(titulo) = titulo {
                hilo.titulo = titulo;
            }
        }
        self.guarda(cx);
    }

    /// Una vez, y al lado de lo que arregla. No se ha leído nada para ofrecerlo.
    pub(super) fn la_oferta(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let chats = self.memoria.hilos.iter().filter(|hilo| hilo.ia.conversa()).count();
        let ayuda = Ayuda::puesta(cx);
        if !ayuda.se_ofrece(chats, Ayuda::se_puede(cx)) {
            return None;
        }
        let t = cx.t();
        Some(
            div()
                .v_flex()
                .flex_none()
                .gap(px(8.))
                .mx_2()
                .mb_2()
                .p(px(12.))
                .rounded(crate::tema::esquina(10.))
                .border_1()
                .border_color(t.hebra())
                .bg(t.hondo())
                .text_sm()
                .child(div().font_weight(FontWeight::SEMIBOLD).child("¿Títulos que se entiendan?"))
                .child(
                    div()
                        .text_color(t.lana_media())
                        .line_height(rems(1.3))
                        .child(format!("El lobo puede leer cada chat y ponerle un nombre claro, con {}.", ayuda.de_quien())),
                )
                .child(
                    div()
                        .h_flex()
                        .gap_1()
                        .child(
                            Button::new("ver-la-ayuda")
                                .small()
                                .outline()
                                .label("Ver cómo")
                                .on_click(cx.listener(|este, _, window, cx| este.abre_la_ayuda(window, cx))),
                        )
                        .child(Button::new("sin-ayuda").small().ghost().label("No, gracias").on_click(cx.listener(
                            |_, _, _, cx| Ayuda::cambia(cx, |ayuda| ayuda.ofrecida = true),
                        ))),
                ),
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::sin_titulo;
    use crate::guardado::HiloGuardado;

    #[test]
    fn no_se_toca_el_que_ha_puesto_la_persona_ni_se_pone_dos_veces() {
        let hilo = |mas: serde_json::Value| -> HiloGuardado {
            let mut hilo = serde_json::json!({"id": 1, "ia": "Claude", "proyecto": "C:/a", "sesion": "s", "titulo": "hola", "modo": "default", "cuando": 1});
            hilo.as_object_mut().unwrap().extend(mas.as_object().unwrap().clone());
            serde_json::from_value(hilo).unwrap()
        };
        assert!(sin_titulo(&hilo(serde_json::json!({}))));
        assert!(!sin_titulo(&hilo(serde_json::json!({"titulo_a_mano": true}))));
        assert!(!sin_titulo(&hilo(serde_json::json!({"titulado": 3}))));
        assert!(!sin_titulo(&hilo(serde_json::json!({"ia": "Terminal"}))));
        assert!(!sin_titulo(&hilo(serde_json::json!({"sesion": null, "titulo": ""}))));
    }
}
