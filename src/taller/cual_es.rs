// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Con varios chats a la vista, cuál es cuál: en la cabecera, el que se paga por uso y, si hay dos con la misma IA y
//! distinto modelo, el modelo de cada uno.

use gpui_kit::App;

use super::{Puesto, Taller, Vivo};

impl Taller {
    pub(super) fn cual_es(&self, id: u64, cx: &App) -> Option<String> {
        let (modelo, cobra) = self.con_que_va(id, cx)?;
        let ia = self.guardado(id)?.ia;
        let hay_otro = self.mesa.huecos().any(|hueco| match hueco.cosa {
            Puesto::Hilo(otro) if otro != id && self.guardado(otro).is_some_and(|hilo| hilo.ia == ia) => {
                self.con_que_va(otro, cx).is_some_and(|(suyo, _)| suyo != modelo)
            }
            _ => false,
        });
        dicho(modelo.filter(|_| hay_otro), cobra)
    }

    fn con_que_va(&self, id: u64, cx: &App) -> Option<(Option<String>, Option<&'static str>)> {
        match self.vivos.get(&id)? {
            Vivo::Charla(charla) => Some(charla.read(cx).con_que_va(cx)),
            Vivo::Terminal { .. } => None,
        }
    }
}

fn dicho(modelo: Option<String>, cobra: Option<&str>) -> Option<String> {
    let partes: Vec<String> = modelo.into_iter().chain(cobra.map(str::to_lowercase)).collect();
    (!partes.is_empty()).then(|| partes.join(", "))
}

#[cfg(test)]
mod pruebas {
    use super::dicho;

    #[test]
    fn se_dice_lo_justo() {
        assert_eq!(dicho(None, None), None);
        assert_eq!(dicho(None, Some("Por uso")).as_deref(), Some("por uso"));
        assert_eq!(dicho(Some("Haiku 5.5".into()), None).as_deref(), Some("Haiku 5.5"));
        assert_eq!(dicho(Some("Opus 5.6".into()), Some("Por uso")).as_deref(), Some("Opus 5.6, por uso"));
    }
}
