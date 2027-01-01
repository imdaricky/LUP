// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las teclas del editor que la librería no trae. Son las de VS Code.

use std::ops::Range;

use gpui_kit::component::input::{Copy, Cut, EditorState, Paste, Redo};
use gpui_kit::*;

use super::comentario::{comenta, de_archivo};
use super::lineas::{
    Marca, Retoque, borra, copia, corta, lineas_enteras, mueve, palabra_en, pega_encima, que_lineas, repite,
    siguiente_igual,
};
use super::{Archivo, Dentro};
use crate::marcar::al_portapapeles;

actions!(
    archivo,
    [
        IrALinea,
        Comentar,
        SubeLinea,
        BajaLinea,
        RepiteArriba,
        RepiteAbajo,
        OtraIgual,
        MarcaLinea,
        BorraLinea,
        Preguntar,
    ]
);

/// Solo con el teclado en el texto: en el cuadro de buscar del propio archivo son del cuadro.
const EN_EL_TEXTO: &str = "Archivo > (Input && mode == editor)";
/// Los cambios que quedan más cerca que esto se escriben de una vez. Comentar mil líneas seguidas son mil cambios, y el
/// editor vuelve a mirar el archivo entero en cada uno.
const CERCA: usize = 4_096;

pub fn teclas() -> Vec<KeyBinding> {
    let aqui = Some(EN_EL_TEXTO);
    vec![
        KeyBinding::new("ctrl-g", IrALinea, aqui),
        // En el teclado español de VS Code es la de la «ç». La «/» va con mayúsculas, sobre el 7.
        KeyBinding::new("ctrl-ç", Comentar, aqui),
        KeyBinding::new("ctrl-/", Comentar, aqui),
        KeyBinding::new("alt-up", SubeLinea, aqui),
        KeyBinding::new("alt-down", BajaLinea, aqui),
        KeyBinding::new("shift-alt-up", RepiteArriba, aqui),
        KeyBinding::new("shift-alt-down", RepiteAbajo, aqui),
        KeyBinding::new("ctrl-d", OtraIgual, aqui),
        KeyBinding::new("ctrl-l", MarcaLinea, aqui),
        KeyBinding::new("ctrl-shift-k", BorraLinea, aqui),
        KeyBinding::new("ctrl-shift-l", Preguntar, aqui),
        // La librería solo trae Ctrl Y.
        KeyBinding::new("ctrl-shift-z", Redo, aqui),
    ]
}

/// Lo que se recuerda de una tecla para la siguiente.
#[derive(Default)]
pub(super) struct Memoria {
    /// La palabra con la que se empezó a añadir iguales.
    palabra: Option<String>,
    /// Las líneas enteras que se copiaron sin marcar nada.
    lineas: Option<String>,
}

impl Archivo {
    pub(super) fn oye_las_teclas(zona: Div, cx: &mut Context<Self>) -> Div {
        // Sin nada marcado, la librería no copia y al cortar vacía el portapapeles. Van delante de ella.
        zona.capture_action(cx.listener(|este, _: &Copy, window, cx| este.copia(false, window, cx)))
            .capture_action(cx.listener(|este, _: &Cut, window, cx| este.copia(true, window, cx)))
            .capture_action(cx.listener(|este, _: &Paste, window, cx| este.pega(window, cx)))
            .on_action(cx.listener(|este, _: &IrALinea, window, cx| este.pide_linea(window, cx)))
            .on_action(cx.listener(|este, _: &Preguntar, window, cx| este.pregunta(window, cx)))
            .on_action(cx.listener(|este, _: &Comentar, window, cx| este.comenta(window, cx)))
            .on_action(cx.listener(|este, _: &SubeLinea, window, cx| {
                este.retoca(window, cx, |texto, marcas| mueve(texto, marcas, false));
            }))
            .on_action(cx.listener(|este, _: &BajaLinea, window, cx| {
                este.retoca(window, cx, |texto, marcas| mueve(texto, marcas, true));
            }))
            .on_action(cx.listener(|este, _: &RepiteArriba, window, cx| {
                este.retoca(window, cx, |texto, marcas| Some(repite(texto, marcas, false)));
            }))
            .on_action(cx.listener(|este, _: &RepiteAbajo, window, cx| {
                este.retoca(window, cx, |texto, marcas| Some(repite(texto, marcas, true)));
            }))
            .on_action(cx.listener(|este, _: &BorraLinea, window, cx| este.retoca(window, cx, borra)))
            .on_action(cx.listener(|este, _: &MarcaLinea, _, cx| {
                este.marca(cx, |texto, marcas| Some(lineas_enteras(texto, marcas)));
            }))
            .on_action(cx.listener(|este, _: &OtraIgual, _, cx| este.otra_igual(cx)))
    }

    pub(super) fn comenta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(como) = de_archivo(&self.ruta) else { return };
        self.retoca(window, cx, |texto, marcas| comenta(texto, marcas, como));
    }

    /// Lo marcado, si cabe en una línea: lo de varias no se puede buscar.
    pub fn marcado_en_una_linea(&self, cx: &App) -> Option<String> {
        let Dentro::Texto { editor, .. } = &self.dentro else { return None };
        let editor = editor.read(cx);
        let marcado = editor.value().get(editor.selected_range())?.to_string();
        (!marcado.is_empty() && !marcado.contains('\n')).then_some(marcado)
    }

    /// De qué línea a qué línea va lo marcado.
    pub fn lineas_marcadas(&self, cx: &App) -> Option<(usize, usize)> {
        let Dentro::Texto { editor, .. } = &self.dentro else { return None };
        let editor = editor.read(cx);
        que_lineas(&editor.value(), editor.selected_range())
    }

    /// Lo que pone ahora, esté guardado o no.
    pub fn escrito(&self, cx: &App) -> Option<SharedString> {
        let Dentro::Texto { editor, .. } = &self.dentro else { return None };
        Some(editor.read(cx).value())
    }

    /// En el cuadro de buscar del archivo, copiar y pegar son cosa del cuadro.
    fn se_escribe_en_el_texto(&self, window: &Window, cx: &App) -> bool {
        matches!(&self.dentro, Dentro::Texto { editor, .. } if editor.focus_handle(cx).is_focused(window))
    }

    fn copia(&mut self, y_quita: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        if !self.se_escribe_en_el_texto(window, cx) {
            return;
        }
        cx.stop_propagation();
        let editor = editor.read(cx);
        let (copiado, son_lineas) = copia(&editor.value(), &editor.selections());
        self.memoria.lineas = son_lineas.then(|| copiado.clone());
        al_portapapeles(copiado, cx);
        if y_quita {
            self.retoca(window, cx, corta);
        }
    }

    fn pega(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        let sin_marcar = editor.read(cx).selections().iter().all(|(marca, _)| marca.is_empty());
        if !sin_marcar || self.memoria.lineas.is_none() || !self.se_escribe_en_el_texto(window, cx) {
            return;
        }
        let lineas = cx.read_from_clipboard().and_then(|copiado| copiado.text());
        // Puede que se haya copiado otra cosa desde entonces.
        if let Some(lineas) = lineas.filter(|lineas| self.memoria.lineas.as_ref() == Some(lineas)) {
            cx.stop_propagation();
            self.retoca(window, cx, |texto, marcas| Some(pega_encima(texto, marcas, &lineas)));
        }
    }

    fn retoca(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        haz: impl FnOnce(&str, &[Marca]) -> Option<Retoque>,
    ) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        editor.clone().update(cx, |editor, cx| {
            let texto = editor.value();
            if let Some(Retoque { cambios, marcas }) = haz(&texto, &editor.selections()) {
                escribe(editor, &juntos(&texto, cambios), marcas, window, cx);
            }
        });
    }

    fn marca(&mut self, cx: &mut Context<Self>, haz: impl FnOnce(&str, &[Marca]) -> Option<Vec<Marca>>) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        editor.clone().update(cx, |editor, cx| {
            if let Some(marcas) = haz(&editor.value(), &editor.selections()) {
                editor.set_selections(marcas, cx);
            }
        });
    }

    /// La primera vez marca la palabra del cursor; las demás, añade la siguiente que sea igual y va hasta ella.
    fn otra_igual(&mut self, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, .. } = &self.dentro else { return };
        let editor = editor.clone();
        let (texto, marcas) = (editor.read(cx).value(), editor.read(cx).selections());
        if marcas.iter().any(|(marca, _)| marca.is_empty()) {
            let palabra = |(marca, delante): Marca| {
                if marca.is_empty() { (palabra_en(&texto, marca.start), false) } else { (marca, delante) }
            };
            let nuevas: Vec<Marca> = marcas.into_iter().map(palabra).collect();
            self.memoria.palabra = nuevas.first().map(|(marca, _)| texto[marca.clone()].to_string());
            return editor.update(cx, |editor, cx| editor.set_selections(nuevas, cx));
        }
        // Si se empezó por la palabra del cursor, solo palabras sueltas; si se marcó a mano, lo que se marcó.
        let entera =
            marcas.first().is_some_and(|(marca, _)| self.memoria.palabra.as_deref() == texto.get(marca.clone()));
        if let Some(otra) = siguiente_igual(&texto, &marcas, entera) {
            editor.update(cx, |editor, cx| editor.add_selection(otra, cx));
        }
    }
}

/// Todo es un paso de los de Ctrl Z.
pub(super) fn escribe(
    editor: &mut EditorState,
    cambios: &[(Range<usize>, String)],
    marcas: Vec<Marca>,
    window: &mut Window,
    cx: &mut Context<EditorState>,
) {
    editor.begin_undo_group();
    // Del final al principio: así los de delante siguen en su sitio.
    for (donde, pone) in cambios.iter().rev() {
        editor.set_selected_range(donde.clone(), cx);
        editor.replace(pone.clone(), window, cx);
    }
    editor.set_selections(marcas, cx);
    editor.end_undo_group();
}

fn juntos(texto: &str, cambios: Vec<(Range<usize>, String)>) -> Vec<(Range<usize>, String)> {
    let mut juntos: Vec<(Range<usize>, String)> = vec![];
    for (donde, pone) in cambios {
        match juntos.last_mut() {
            Some((ultimo, puesto)) if donde.start - ultimo.end < CERCA => {
                *puesto += &texto[ultimo.end..donde.start];
                *puesto += &pone;
                ultimo.end = donde.end;
            }
            _ => juntos.push((donde, pone)),
        }
    }
    juntos
}

#[cfg(test)]
mod pruebas {
    use super::{CERCA, juntos};

    #[test]
    fn los_cambios_cercanos_se_escriben_de_una_vez() {
        let texto = format!("ab{}cd", "-".repeat(CERCA));
        let lejos = vec![(0..0, "x".to_string()), (1..2, String::new()), (texto.len() - 1..texto.len(), "ñ".into())];
        let quedan = juntos(&texto, lejos);
        assert_eq!(quedan, [(0..2, "xa".to_string()), (texto.len() - 1..texto.len(), "ñ".into())]);
        assert_eq!(juntos("", vec![]), []);
    }
}
