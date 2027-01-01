// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El menú del botón derecho del editor. El de la librería es el de Windows, en inglés y sin lo de aquí.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Copy, Cut, Editor, EditorState, InputHitArea, Paste, Search};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, StyledExt as _};
use gpui_kit::*;

use super::comentario::de_archivo;
use super::teclado::{Comentar, IrALinea, Preguntar};
use super::Archivo;
use crate::tema::{ConTintes as _, FIJA};

impl Archivo {
    /// El editor con su menú, sus marcas y el cuadro de ir a una línea.
    pub(super) fn el_editor(&self, editor: &Entity<EditorState>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let se_comenta = de_archivo(&self.ruta).is_some();
        let (al_pulsar, del_menu) = (editor.clone(), editor.clone());
        let zona = div()
            .id("editor")
            .relative()
            .size_full()
            .capture_any_mouse_down(move |suceso, window, cx| {
                if suceso.button == MouseButton::Right {
                    al_pulsar.update(cx, |editor, cx| senala(editor, suceso.position, window, cx));
                }
            })
            .child(Editor::new(editor).appearance(false).bordered(false).h(relative(1.)).font_family(FIJA))
            .children(self.las_marcas(editor, cx));
        zona.context_menu(move |menu, _, cx| opciones(menu, &del_menu, se_comenta, cx))
    }
}

/// Lo que se pulsa pasa a ser lo del cursor, salvo que se pulse en lo que ya estaba marcado.
fn senala(editor: &mut EditorState, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<EditorState>) {
    editor.focus(window, cx);
    let Some(InputHitArea::Text { offset, .. }) = editor.hit_test(donde).map(|toque| toque.area) else { return };
    let marcado = |(marca, _): &(std::ops::Range<usize>, bool)| !marca.is_empty() && marca.contains(&offset);
    if !editor.selections().iter().any(marcado) {
        editor.set_selected_range(offset..offset, cx);
    }
}

fn opciones(menu: PopupMenu, editor: &Entity<EditorState>, se_comenta: bool, cx: &App) -> PopupMenu {
    let foco = editor.focus_handle(cx);
    let hay_marcado = editor.read(cx).selections().iter().any(|(marca, _)| !marca.is_empty());
    let pregunta = if hay_marcado { "Preguntar por esto" } else { "Preguntar por este archivo" };
    let opcion = |nombre, tecla, icono, accion| opcion(nombre, tecla, icono, accion, &foco);
    menu.min_w(px(280.))
        .item(opcion(pregunta, "Ctrl Mayús L", IconName::MessageCircle, Box::new(Preguntar)))
        .separator()
        .item(opcion("Cortar", "Ctrl X", IconName::Scissors, Box::new(Cut)))
        .item(opcion("Copiar", "Ctrl C", IconName::Copy, Box::new(Copy)))
        .item(opcion("Pegar", "Ctrl V", IconName::Clipboard, Box::new(Paste)))
        .separator()
        .item(opcion("Ir a una línea", "Ctrl G", IconName::Hash, Box::new(IrALinea)))
        .item(opcion("Comentar", "Ctrl Ç", IconName::MessageSquareCode, Box::new(Comentar)).disabled(!se_comenta))
        .item(opcion("Buscar en este archivo", "Ctrl F", IconName::Search, Box::new(Search)))
}

fn opcion(
    nombre: &'static str,
    tecla: &'static str,
    icono: IconName,
    accion: Box<dyn Action>,
    foco: &FocusHandle,
) -> PopupMenuItem {
    let foco = foco.clone();
    PopupMenuItem::element(move |_, cx| {
        let tecla = div().text_sm().text_color(cx.t().lana_tenue()).child(tecla);
        div().h_flex().flex_1().justify_between().gap_6().child(nombre).child(tecla)
    })
    .icon(Icon::new(icono))
    .accessibility_label(nombre)
    .on_click(move |_, window, cx| {
        window.focus(&foco, cx);
        foco.dispatch_action(accion.as_ref(), window, cx);
    })
}
