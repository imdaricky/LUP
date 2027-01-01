// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que el taller deja ver en Discord: con qué IA se está y cuántos hilos trabajan.

use gpui_kit::{App, Context};

use super::Taller;
use crate::discord::Estoy;
use crate::ias::Ia;

impl Taller {
    /// Se llama cada vez que algo cambia: si es lo mismo de antes, no se vuelve a mandar.
    pub(super) fn cuenta_en_discord(&self, cx: &App) {
        let Some(discord) = &self.discord else { return };
        discord.di(self.memoria.discord.then(|| Estoy {
            con: sin_repetir(self.memoria.hilos.iter().filter(|hilo| self.vivos.contains_key(&hilo.id)).map(|hilo| hilo.ia)),
            en_marcha: self.trabajando(cx),
        }));
    }

    pub(super) fn cambia_discord(&mut self, cx: &mut Context<Self>) {
        self.memoria.discord = !self.memoria.discord;
        self.cuenta_en_discord(cx);
        self.guarda(cx);
    }
}

/// En el orden de siempre. Un terminal suelto no es una IA.
fn sin_repetir(ias: impl Iterator<Item = Ia>) -> Vec<&'static str> {
    let ias: Vec<Ia> = ias.collect();
    Ia::TODAS.iter().filter(|ia| **ia != Ia::Terminal && ias.contains(ia)).map(|ia| ia.nombre()).collect()
}

#[cfg(test)]
mod pruebas {
    use super::sin_repetir;
    use crate::ias::Ia;

    #[test]
    fn cada_ia_una_vez_y_el_terminal_ninguna() {
        let hilos = [Ia::Codex, Ia::Terminal, Ia::Claude, Ia::Codex];
        assert_eq!(sin_repetir(hilos.into_iter()), [Ia::Claude.nombre(), Ia::Codex.nombre()]);
        assert!(sin_repetir([Ia::Terminal].into_iter()).is_empty());
    }
}
