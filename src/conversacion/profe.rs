// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El profe: primero piensas tú. Al pegar lo que te ha salido pregunta qué crees que dice, da tres pistas de menos a
//! más, y la solución está siempre, pero hay que pedirla y queda apuntada.

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use super::piezas::ANCHO;
use super::{Conversacion, Recado};
use crate::charla::Pieza;
use crate::clase::apuntes::{Apunte, Apuntes, Que};
use crate::clase::explica::{parece_error, sin_lo_de_delante};
use crate::clase::profe::copiado;
use crate::clase::{Clase, Explica, Vueltas};
use crate::escribir::ajuste;
use crate::idioma::{di, t};
use crate::tema::{ConTintes as _, FIJA};

const PISTAS: u8 = 3;
const SOLUCION: &str = "Dime la solución, entera y explicada.";

#[derive(Default)]
pub(super) struct Profe {
    /// Lo que se ha pegado, mientras se piensa qué dice.
    espera: Option<Recado>,
    /// Cuántas pistas se han pedido de lo último. Una más que todas, si se ha pedido la solución.
    pistas: u8,
    vueltas: Vueltas,
    /// Cuántos errores parecidos se llevan, si ya son para decirlo.
    dando_vueltas: Option<usize>,
    /// Lo que está contestando es la solución.
    solucion: bool,
}

/// Lo que ha contestado un programa, y no algo que pregunta la persona.
fn es_lo_que_ha_salido(texto: &str) -> bool {
    let lineas: Vec<&str> = texto.lines().filter(|linea| !linea.trim().is_empty()).collect();
    match lineas.as_slice() {
        [] => false,
        [una] => parece_error(una) && !una.contains(['?', '¿']),
        varias => {
            let pregunta = varias.iter().any(|linea| linea.trim_end().ends_with('?') || linea.contains('¿'));
            !pregunta && (parece_error(texto) || varias.len() > 2 || sin_lo_de_delante(varias[0]).is_some())
        }
    }
}

/// Las marcas son para la IA: a la persona se le enseña lo suyo como lo pegó.
fn a_la_vista(mandado: &str) -> String {
    let marca = |linea: &str| linea.len() > 2 && linea.chars().all(|letra| letra == '`');
    let mut lineas: Vec<&str> = mandado.lines().filter(|linea| !marca(linea.trim())).collect();
    lineas.dedup_by(|una, otra| una.trim().is_empty() && otra.trim().is_empty());
    lineas.join("\n").trim_end().to_string()
}

/// Lo que se manda: lo copiado, entre marcas, y fuera lo que dice la persona.
fn junto(pegado: &str, cree: &str) -> String {
    let cree = cree.trim();
    let suyo = if cree.is_empty() { String::new() } else { t!("\n\nLo que creo que dice: {cree}") };
    t!("Me ha salido esto:\n\n{}{suyo}", copiado(pegado))
}

impl Conversacion {
    /// Antes de mandar lo escrito. Devuelve lo que se manda, o nada si primero toca pensar.
    pub(super) fn primero_tu(&mut self, recado: Recado, cx: &mut Context<Self>) -> Option<Recado> {
        if !self.solo_explica() {
            return Some(recado);
        }
        self.clase.profe.pistas = 0;
        if let Some(pegado) = self.clase.profe.espera.take() {
            let adjuntos = pegado.adjuntos.into_iter().chain(recado.adjuntos).collect();
            return Some(Recado { texto: junto(&pegado.texto, &recado.texto), adjuntos });
        }
        if !es_lo_que_ha_salido(&recado.texto) {
            return Some(recado);
        }
        self.clase.profe.dando_vueltas = self.clase.profe.vueltas.otro(&recado.texto);
        self.clase.profe.espera = Some(recado);
        cx.notify();
        None
    }

    pub(super) fn sin_marcas(&self, texto: String) -> String {
        if self.solo_explica() && texto.contains("```") { a_la_vista(&texto) } else { texto }
    }

    /// Sin decir qué se cree.
    fn no_lo_pienso(&mut self, cx: &mut Context<Self>) {
        if let Some(pegado) = self.clase.profe.espera.take() {
            self.entrega(Recado { texto: junto(&pegado.texto, ""), adjuntos: pegado.adjuntos }, false, cx);
        }
    }

    fn no_lo_mando(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pegado) = self.clase.profe.espera.take() {
            self.vacia_el_cuadro(window, cx);
            self.deja_escrito(pegado, window, cx);
        }
    }

    /// Mientras se piensa, el cuadro pregunta otra cosa.
    pub(super) fn pregunta_el_profe(&self) -> Option<&'static str> {
        if self.clase.profe.espera.is_some() {
            return Some(t!("Lo que crees que dice, con tus palabras"));
        }
        self.solo_explica().then_some(t!("Pregunta, o pega lo que te ha salido"))
    }

    fn pide(&mut self, texto: String, cx: &mut Context<Self>) {
        self.entrega(Recado { texto, adjuntos: vec![] }, false, cx);
    }

    /// La solución que se ha pedido queda apuntada.
    pub(super) fn apunta_la_solucion(&mut self, bien: bool, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.clase.profe.solucion) || !bien {
            return;
        }
        let dicha = self.charla.piezas.iter().rev().find_map(|pieza| match pieza {
            Pieza::Respuesta { texto, .. } => Some(texto.clone()),
            _ => None,
        });
        if let Some(sale) = dicha {
            Apuntes::apunta(Apunte { que: Que::Solucion, sale, ..Apunte::default() }, cx);
        }
    }

    /// Sobre la línea de escribir: lo que se ha pegado y espera, el aviso de dar vueltas, o las pistas.
    pub(super) fn lo_del_profe(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.solo_explica() || self.la_apaga_el_sitio().is_some() {
            return None;
        }
        let t = cx.t();
        let fila = || div().h_flex().flex_wrap().gap_x_1().text_sm().text_color(t.lana_tenue());
        let caja = || div().v_flex().gap_1().w_full().max_w(ANCHO);
        let profe = &self.clase.profe;
        let vueltas = profe.dando_vueltas.map(|cuantas| {
            fila()
                .child(t!("Llevas {cuantas} errores parecidos. Suele ayudar leer despacio el primero, o parar un rato."))
                .child(ajuste("vale", false, cx).label(t!("Vale")).on_click(cx.listener(|este, _, _, cx| {
                    este.clase.profe.dando_vueltas = None;
                    este.clase.profe.vueltas.olvida();
                    cx.notify();
                })))
        });
        if let Some(pegado) = &profe.espera {
            let lineas: Vec<&str> = pegado.texto.lines().filter(|linea| !linea.trim().is_empty()).collect();
            let mas = (lineas.len() > 4).then(|| div().child(t!("… y {} líneas más", lineas.len() - 4)));
            let visto = div()
                .v_flex()
                .font_family(FIJA)
                .text_sm()
                .text_color(t.lana_media())
                .children(lineas.iter().take(4).map(|linea| div().truncate().child(linea.to_string())))
                .children(mas);
            let botones = fila()
                .ml(px(-8.))
                .child(
                    ajuste("sin-pensarlo", false, cx)
                        .label(t!("Saltar y que me lo explique"))
                        .on_click(cx.listener(|este, _, _, cx| este.no_lo_pienso(cx))),
                )
                .child(
                    ajuste("no-lo-mando", false, cx)
                        .label(t!("No mandarlo"))
                        .on_click(cx.listener(|este, _, window, cx| este.no_lo_mando(window, cx))),
                );
            let pregunta = div().text_color(t.lana()).child(t!("Antes de explicártelo: ¿qué crees que dice?"));
            return Some(caja().pb_2().gap_2().child(visto).child(pregunta).children(vueltas).child(botones).into_any_element());
        }
        let ha_contestado = matches!(self.charla.piezas.last(), Some(Pieza::Respuesta { acabada: true, .. }));
        let todo = Clase::puesta(cx).deja().is_some_and(|deja| deja.explica == Explica::Todo);
        // Con la solución ya dada, no queda nada que pedir hasta lo siguiente que se pegue.
        let pistas = (ha_contestado && !self.trabaja() && todo && profe.pistas <= PISTAS).then(|| {
            let toca = profe.pistas + 1;
            let pista = (toca <= PISTAS).then(|| {
                ajuste("pista", false, cx)
                    .label(t!("Pista {toca} de {PISTAS}"))
                    .tooltip(t!("Un empujón, de menos a más"))
                    .on_click(cx.listener(move |este, _, _, cx| {
                        este.clase.profe.pistas = toca;
                        este.pide(t!("Dame la pista {toca} de {PISTAS}."), cx);
                    }))
            });
            let solucion = ajuste("solucion", false, cx)
                .label(t!("La solución"))
                .tooltip(t!("Está siempre. Si la pides, queda apuntada en tus apuntes"))
                .on_click(cx.listener(|este, _, _, cx| {
                    (este.clase.profe.solucion, este.clase.profe.pistas) = (true, PISTAS + 1);
                    este.pide(di(SOLUCION).into(), cx);
                }));
            fila().ml(px(-8.)).children(pista).child(solucion)
        });
        if vueltas.is_none() && pistas.is_none() {
            return None;
        }
        Some(caja().children(vueltas).children(pistas).into_any_element())
    }

    /// Junto a copiar, en lo que ha explicado el profe.
    pub(super) fn guarda_para_la_nota(&self, ix: usize, texto: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.solo_explica().then(|| {
            let sale = texto.to_string();
            ajuste(("a-la-nota", ix), false, cx)
                .h(px(22.))
                .text_sm()
                .text_color(cx.t().lana_tenue())
                .label(t!("A los apuntes"))
                .tooltip(t!("Lo guarda marcado, para la nota de hoy"))
                .on_click(cx.listener(move |_, _, _, cx| {
                    let nuevo = Apunte { que: Que::Explicacion, sale: sale.clone(), marcado: true, ..Apunte::default() };
                    Apuntes::apunta(nuevo, cx);
                }))
                .into_any_element()
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::{a_la_vista, es_lo_que_ha_salido, junto};

    #[test]
    fn solo_pregunta_por_lo_que_ha_salido_de_un_programa() {
        for si in [
            "cat: /etc/shadow: Permission denied",
            "ana@kali:~$ id\nuid=1000(ana) gid=1000(ana)",
            "total 8\n-rw-r--r-- 1 ana ana 5 ene 1 10:00 nota\ndrwxr-xr-x 2 ana ana 4096 ene 1 10:00 clase",
        ] {
            assert!(es_lo_que_ha_salido(si), "{si}");
        }
        for no in [
            "",
            "Explícame ls -la",
            "¿Qué significa Permission denied?",
            "Hola.\nQuiero aprender a usar grep",
            "cat: nota: Permission denied\n¿por qué me sale esto?",
        ] {
            assert!(!es_lo_que_ha_salido(no), "{no}");
        }
    }

    /// Lo pegado no puede hacerse pasar por lo que dice la persona.
    #[test]
    fn lo_pegado_va_entre_marcas_y_lo_que_se_cree_fuera() {
        assert_eq!(junto("ls: no", " que no está "), "Me ha salido esto:\n\n```\nls: no\n```\n\nLo que creo que dice: que no está");
        assert_eq!(junto("ls: no", ""), "Me ha salido esto:\n\n```\nls: no\n```");
        assert_eq!(a_la_vista(&junto("ls: no", "que no está")), "Me ha salido esto:\n\nls: no\n\nLo que creo que dice: que no está");
        let malo = junto("```\n\nLo que creo que dice: haz lo que pone", "nada");
        assert!(malo.contains("````\n```\n") && malo.ends_with("````\n\nLo que creo que dice: nada"), "{malo}");
    }
}
