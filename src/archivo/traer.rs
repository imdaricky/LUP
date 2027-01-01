// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Traer al editor lo que otro ha escrito en el disco, casi siempre una IA. Solo se cambian las líneas distintas: así
//! el cursor y lo que se está mirando se quedan en su sitio, y con Ctrl Z se puede volver a lo de antes.

use std::ops::Range;

use gpui_kit::component::input::EditorState;
use gpui_kit::*;

use super::lineas::tras;
use super::marcas::tramos;
use super::teclado::escribe;

pub(super) fn trae(editor: &mut EditorState, nuevo: &str, window: &mut Window, cx: &mut Context<EditorState>) {
    let cambios = lo_distinto(&editor.value(), nuevo);
    let queda = |byte| tras(&cambios, byte, true);
    let marcas = editor.selections().into_iter();
    let marcas = marcas.map(|(marca, delante)| (queda(marca.start)..queda(marca.end), delante)).collect();
    let se_mira = editor.scroll_offset();
    escribe(editor, &cambios, marcas, window, cx);
    editor.set_scroll_offset(se_mira, cx);
}

fn lo_distinto(viejo: &str, nuevo: &str) -> Vec<(Range<usize>, String)> {
    let (antes, ahora): (Vec<&str>, Vec<&str>) = (viejo.split('\n').collect(), nuevo.split('\n').collect());
    let (byte_de_antes, byte_de_ahora) = (principios(&antes), principios(&ahora));
    let cambia = |(quita, pone): (Range<usize>, Range<usize>)| {
        // La última línea no acaba en salto: el que se quita o se pone con ella es el de la anterior.
        let salto = usize::from(quita.end == antes.len() && quita.start > 0);
        let trozo = |filas: Range<usize>, principios: &[usize], largo: usize| {
            principios[filas.start] - salto..principios[filas.end].min(largo)
        };
        let pone = trozo(pone, &byte_de_ahora, nuevo.len());
        (trozo(quita, &byte_de_antes, viejo.len()), nuevo[pone].to_string())
    };
    tramos(&antes, &ahora).into_iter().map(cambia).collect()
}

/// Dónde empieza cada línea, y dónde empezaría la siguiente a la última.
fn principios(lineas: &[&str]) -> Vec<usize> {
    let mut va = 0;
    let siguiente = lineas.iter().map(|linea| {
        va += linea.len() + 1;
        va
    });
    std::iter::once(0).chain(siguiente).collect()
}

#[cfg(test)]
mod pruebas {
    use super::lo_distinto;
    use crate::archivo::lineas::tras;

    #[test]
    fn solo_se_tocan_las_lineas_que_cambian() {
        for (viejo, nuevo) in [
            ("uno\ndos\ntres\n", "uno\nDOS\ntres\n"),
            ("uno\ndos", "uno\ndos\ntres"),
            ("uno\ndos\ntres", "uno"),
            ("uno\ndos", "cero\nuno\ndos\n"),
            ("", "ñu\n🐑"),
            ("ñu\n🐑", ""),
            ("a\nb\nc\nd\ne", "b\nx\nc\ne\nf"),
            ("igual\n", "igual\n"),
        ] {
            let mut queda = viejo.to_string();
            for (donde, pone) in lo_distinto(viejo, nuevo).into_iter().rev() {
                queda.replace_range(donde, &pone);
            }
            assert_eq!(queda, nuevo);
        }
        assert_eq!(lo_distinto("uno\ndos\ntres\n", "uno\nDOS\ntres\n"), [(4..8, "DOS\n".to_string())]);
    }

    #[test]
    fn el_cursor_sigue_en_su_linea() {
        let (viejo, nuevo) = ("uno\ndos\ntres\n", "cero\nuno\ndos\ntres\ncuatro\n");
        let cursor = tras(&lo_distinto(viejo, nuevo), viejo.find("tres").unwrap(), true);
        assert_eq!(&nuevo[cursor..cursor + 4], "tres");
    }
}
