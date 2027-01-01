// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Estos dos chats tocan el mismo archivo»: se mira justo antes de juntar una copia, y se dice con sus nombres.

use gpui_kit::*;

use super::{Taller, enumera, pregunta};
use crate::cambios::Turnos;
use crate::choques::{self, Choque, Otro};
use crate::copias::{Copia, Copias};
use crate::idioma::t;
use crate::piezas::nombre_de;

impl Taller {
    /// Junta la copia o, si otro chat ha tocado lo mismo, lo dice antes y que decida la persona.
    pub(super) fn junta_si_nadie_mas(&mut self, copia: Copia, window: &mut Window, cx: &mut Context<Self>) {
        let otros = self.los_demas(&copia, cx);
        if otros.is_empty() || self.buscando_choques.is_some() {
            return self.mueve_los_cambios(copia, false, window, cx);
        }
        let suyo = self.nombre_del_chat(&copia, cx);
        let busca = cx.background_spawn({
            let copia = copia.clone();
            async move { choques::busca(&copia, otros) }
        });
        self.buscando_choques = Some(cx.spawn_in(window, async move |este, cx| {
            let choques = busca.await;
            este.update_in(cx, |este, window, cx| {
                este.buscando_choques = None;
                if choques.is_empty() {
                    return este.mueve_los_cambios(copia, false, window, cx);
                }
                let (titulo, detalle) = avisa(&suyo, &choques, &nombre_de(&copia.proyecto));
                let este = cx.weak_entity();
                pregunta(titulo, detalle, t!("Juntarlos igual"), window, cx, move |window, cx| {
                    let copia = copia.clone();
                    este.update(cx, |este, cx| este.mueve_los_cambios(copia, false, window, cx)).ok();
                });
            })
            .ok();
        }));
    }

    /// Los chats que pueden haber tocado lo mismo: los de otras copias sin juntar y los que trabajan en la carpeta. Las
    /// que empezaron a la vez hacen lo mismo a propósito, y solo se junta una.
    fn los_demas(&self, copia: &Copia, cx: &App) -> Vec<(String, Otro)> {
        let copias = Copias::todas(cx).iter().filter(|otra| {
            otra.proyecto == copia.proyecto && otra.encargo != copia.encargo && otra.llevada.is_none() && !otra.a_medias
        });
        let copias = copias.map(|otra| (self.nombre_del_chat(otra, cx), Otro::EnSuCopia(Box::new(otra.clone()))));
        let suyos: Vec<u64> = self.hilos_de(copia).iter().map(|hilo| hilo.id).collect();
        let en_la_carpeta = self.memoria.hilos.iter().filter(|hilo| hilo.proyecto == copia.proyecto && !suyos.contains(&hilo.id));
        let en_la_carpeta = en_la_carpeta.filter_map(|hilo| {
            let turno = Turnos::del(hilo.id, cx)?.clone();
            Some((self.titulo(hilo.id, cx), Otro::EnLaCarpeta(Box::new(turno))))
        });
        copias.chain(en_la_carpeta).collect()
    }

    /// Como se llama su chat en la lista o, si ya no está, lo que se le pidió.
    fn nombre_del_chat(&self, copia: &Copia, cx: &App) -> String {
        let chat = self.hilos_de(copia).into_iter().max_by_key(|hilo| hilo.cuando).map(|hilo| self.titulo(hilo.id, cx));
        chat.filter(|titulo| !titulo.is_empty()).unwrap_or_else(|| if copia.titulo.is_empty() { copia.de.clone() } else { copia.titulo.clone() })
    }
}

/// Lo que se pregunta: quiénes, en qué archivos y qué va a pasar.
fn avisa(suyo: &str, choques: &[Choque], donde: &str) -> (String, String) {
    let mismos: std::collections::BTreeSet<&String> = choques.iter().flat_map(|choque| &choque.archivos).collect();
    let titulo = match (choques.len(), mismos.len()) {
        (1, 1) => t!("Dos chats tocan el mismo archivo").to_string(),
        (1, _) => t!("Dos chats tocan los mismos archivos").into(),
        (varios, _) => t!("{} chats tocan los mismos archivos", varios + 1),
    };
    let quienes = choques.iter().map(|choque| t!("«{suyo}» y «{}» han cambiado {}.", choque.chat, enumera(&choque.archivos)));
    let quienes: Vec<String> = quienes.collect();
    let detalle = t!(
        "{}\n\nSi cada uno ha tocado una parte, se juntan. Si han cambiado lo mismo, Lup no toca nada en «{donde}» y te lo dice.",
        quienes.join("\n")
    );
    (titulo, detalle)
}

#[cfg(test)]
mod pruebas {
    use super::avisa;
    use crate::choques::Choque;

    #[test]
    fn se_dice_quienes_y_en_que_archivos() {
        let choque = |chat: &str, archivos: &[&str]| Choque { chat: chat.into(), archivos: archivos.iter().map(|uno| uno.to_string()).collect() };
        let (titulo, detalle) = avisa("La carta", &[choque("El horario", &["carta.md"])], "panaderia");
        assert_eq!(titulo, "Dos chats tocan el mismo archivo");
        assert!(detalle.starts_with("«La carta» y «El horario» han cambiado «carta.md».\n"), "{detalle}");
        let (titulo, detalle) = avisa("A", &[choque("B", &["x", "y"]), choque("C", &["y"])], "panaderia");
        assert_eq!(titulo, "3 chats tocan los mismos archivos");
        assert!(detalle.contains("«B» han cambiado «x» y «y».\n«A» y «C» han cambiado «y»."), "{detalle}");
    }
}
