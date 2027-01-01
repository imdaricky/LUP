// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El recibo de un turno: una línea al final con lo que ha hecho para contestar, que se abre con los nombres de verdad.
//! Sale de sus pasos, así que lo tiene también lo de otros días. En el último, lo que cambia se mira además en el disco
//! (`ha_cambiado`), y desde aquí se va a verlo.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AvisoHilo, Conversacion};
use crate::charla::Pieza;
use crate::idioma::t;
use crate::motor::herramienta::{Cambio, Clase, cambios, describe, primera_linea};
use crate::motor::texto;
use crate::piezas::{Pulsable as _, cuantas, ruta_corta};
use crate::red;
use crate::tema::{ConTintes as _, de_codigo, esquina};

/// Los que se nombran de cada clase. De más, se dice cuántos faltan.
const NOMBRES: usize = 12;

/// Entre las abiertas, desde un cuarto: más arriba están los tramos y sus ventanitas.
fn clave(ix: usize) -> usize {
    usize::MAX / 4 - ix
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Recibo {
    /// El archivo como lo nombra ella, y las líneas que pone y quita.
    cambiados: Vec<(String, (usize, usize))>,
    leidos: Vec<String>,
    ordenes: Vec<String>,
    paginas: Vec<String>,
    agentes: Vec<String>,
}

fn apunta(donde: &mut Vec<String>, cual: String) {
    if !cual.is_empty() && !donde.contains(&cual) {
        donde.push(cual);
    }
}

impl Recibo {
    /// De las piezas de un turno. `None` si no ha tocado nada, o si ya lo cuenta entero su único renglón.
    fn de(piezas: &[Pieza]) -> Option<Self> {
        let (mut sale, mut tramos, mut en_uno) = (Self::default(), 0, false);
        for pieza in piezas {
            let paso = match pieza {
                Pieza::Paso(paso) => paso,
                Pieza::Respuesta { .. } => {
                    en_uno = false;
                    continue;
                }
                _ => continue,
            };
            let que = describe(&paso.nombre, &paso.entrada);
            // Lo que no ha salido o no se le ha dejado hacer no lo ha hecho. Una orden que falla, sí.
            let bien = paso.resultado.as_ref().is_some_and(|fin| !fin.error);
            let no = paso.resultado.as_ref().is_none_or(|fin| fin.es_un_no());
            match que.clase {
                Clase::Edicion if bien => {
                    for cambio in cambios(&paso.nombre, &paso.entrada) {
                        let suya = Cambio::cuenta(&cambio);
                        match sale.cambiados.iter_mut().find(|(ruta, _)| *ruta == cambio.ruta) {
                            Some((_, cuenta)) => *cuenta = (cuenta.0 + suya.0, cuenta.1 + suya.1),
                            None => sale.cambiados.push((cambio.ruta, suya)),
                        }
                    }
                }
                Clase::Lectura if bien => apunta(&mut sale.leidos, texto(&paso.entrada, "file_path").into()),
                Clase::Orden if !no => sale.ordenes.push(primera_linea(texto(&paso.entrada, "command"))),
                Clase::Web if bien && paso.nombre != "WebSearch" => apunta(&mut sale.paginas, que.objeto),
                Clase::Encargo if !no && !que.objeto.is_empty() => sale.agentes.push(que.objeto),
                _ => continue,
            }
            tramos += usize::from(!en_uno);
            en_uno = true;
        }
        // Haberlo leído antes de cambiarlo no es otra cosa.
        let Self { cambiados, leidos, .. } = &mut sale;
        leidos.retain(|leido| !cambiados.iter().any(|(ruta, _)| ruta == leido));
        (tramos > 1 || !sale.cambiados.is_empty()).then_some(sale)
    }

    /// «3 archivos cambiados, 2 leídos, 4 órdenes».
    fn dicho(&self) -> String {
        let parte = |cuantos: usize, uno: &str, varios: &str| match cuantos {
            0 => None,
            1 => Some(format!("1 {uno}")),
            n => Some(format!("{n} {varios}")),
        };
        // «Archivos» se dice una vez.
        let leidos = match self.cambiados.is_empty() {
            true => parte(self.leidos.len(), t!("archivo leído"), t!("archivos leídos")),
            false => parte(self.leidos.len(), t!("leído"), t!("leídos")),
        };
        let partes = [
            parte(self.cambiados.len(), t!("archivo cambiado"), t!("archivos cambiados")),
            leidos,
            parte(self.ordenes.len(), t!("orden"), t!("órdenes")),
            parte(self.paginas.len(), t!("página"), t!("páginas")),
            parte(self.agentes.len(), t!("agente"), t!("agentes")),
        ];
        partes.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }

    fn lineas(&self) -> (usize, usize) {
        self.cambiados.iter().fold((0, 0), |suma, (_, suya)| (suma.0 + suya.0, suma.1 + suya.1))
    }
}

/// Dónde empieza el turno en el que va esa pieza.
fn empieza_el_turno(piezas: &[Pieza], ix: usize) -> usize {
    let corta = |pieza: &Pieza| matches!(pieza, Pieza::Persona { .. } | Pieza::DeNuevo | Pieza::Resumido(_));
    piezas[..ix].iter().rposition(corta).map_or(0, |ultima| ultima + 1)
}

impl Conversacion {
    /// Detrás de esa pieza ya no viene nada suyo, y ha acabado.
    pub(super) fn cierra_el_turno(&self, ix: usize) -> bool {
        let piezas = &self.la_charla().piezas;
        matches!(piezas.get(ix + 1), None | Some(Pieza::Persona { .. } | Pieza::DeNuevo | Pieza::Resumido(_)))
            && !(self.sigue_lo_que_se_ve() && ix + 1 == piezas.len())
    }

    /// El recibo que va detrás de esa pieza, si con ella se cierra un turno.
    pub(super) fn el_recibo(&self, ix: usize) -> Option<Recibo> {
        let piezas = &self.la_charla().piezas;
        let es_suya = !matches!(piezas.get(ix)?, Pieza::Persona { .. } | Pieza::DeNuevo | Pieza::Resumido(_));
        if !es_suya || !self.cierra_el_turno(ix) || self.marcado.leyendo() {
            return None;
        }
        Recibo::de(&piezas[empieza_el_turno(piezas, ix)..=ix])
    }

    /// Lo que ha cambiado en el último turno ya lo dice su recibo.
    pub(super) fn lo_dice_el_recibo(&self) -> bool {
        let ultima = self.la_charla().piezas.len().checked_sub(1);
        self.se_ve_lo_hablado() && ultima.and_then(|ultima| self.el_recibo(ultima)).is_some()
    }

    fn abre_el_recibo(&mut self, ix: usize, cx: &mut Context<Self>) {
        if !self.las_abiertas_mut().remove(&clave(ix)) {
            self.las_abiertas_mut().insert(clave(ix));
        }
        self.la_lista().clone().update(cx, |lista, cx| {
            lista.remeasure_items(ix..ix + 1, cx);
        });
        cx.notify();
    }

    /// La línea. Va detrás del botón de copiar la respuesta, si lo hay.
    pub(super) fn linea_del_recibo(&self, ix: usize, recibo: &Recibo, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let (dicho, abierto) = (recibo.dicho(), self.las_abiertas().contains(&clave(ix)));
        let es_lo_ultimo = self.se_ve_lo_hablado() && ix + 1 == self.charla.piezas.len();
        let lleva = div()
            .id(("recibo", ix))
            .pulsable(format!("{}: {dicho}", if abierto { t!("Plegar lo que ha hecho") } else { t!("Ver lo que ha hecho") }))
            .aria_expanded(abierto)
            .h_flex()
            .min_w_0()
            .gap_2()
            .h(px(28.))
            .px_2()
            .rounded(esquina(7.))
            .text_sm()
            .text_color(t.lana_tenue())
            .cursor_pointer()
            .hover(|fila| fila.bg(t.roce()).text_color(t.lana_media()))
            .child(div().min_w_0().truncate().child(dicho))
            .child(cuantas(recibo.lineas(), cx))
            .child(self.flecha(abierto, cx))
            .on_click(cx.listener(move |este, _, _, cx| este.abre_el_recibo(ix, cx)));
        div().h_flex().min_w_0().child(lleva).children(es_lo_ultimo.then(|| self.ver_los_cambios(cx)).flatten())
    }

    /// Abierto: cada cosa con los suyos, y los archivos que siguen en su sitio se abren.
    pub(super) fn dentro_del_recibo(&self, ix: usize, recibo: &Recibo, cx: &mut Context<Self>) -> Option<Div> {
        if !self.las_abiertas().contains(&clave(ix)) {
            return None;
        }
        let t = cx.t();
        let proyecto = self.hilo.proyecto.clone();
        let grupo = |nombre: &'static str, cuantos: usize, suyos: Vec<AnyElement>| {
            let sobran = cuantos.saturating_sub(NOMBRES);
            (cuantos > 0).then(|| {
                div()
                    .flex()
                    .gap_3()
                    .child(div().flex_none().w(rems(6.)).text_color(t.lana_tenue()).child(nombre))
                    .child(div().flex_1().min_w_0().v_flex().children(suyos).when(sobran > 0, |caja| {
                        let dicho = if sobran == 1 { t!("y uno más").into() } else { t!("y {sobran} más") };
                        caja.child(div().text_color(t.lana_tenue()).child(dicho))
                    }))
            })
        };
        let archivo = |clase: &'static str, n: usize, ruta: &str, cuenta: Option<(usize, usize)>| {
            let entera = red::desde(&proyecto, ruta).filter(|ruta| ruta.is_file());
            let corta = ruta_corta(ruta, &proyecto).replace('\\', "/");
            div()
                .id((clase, ix * 1_000 + n))
                .h_flex()
                .min_w_0()
                .gap_2()
                .child(div().min_w_0().truncate().child(corta.clone()))
                .children(cuenta.map(|cuenta| cuantas(cuenta, cx)))
                .when_some(entera, |fila, entera| {
                    fila.pulsable(t!("Abrir {corta}"))
                        .cursor_pointer()
                        .hover(|fila| fila.text_color(t.lana()))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(AvisoHilo::Archivo(entera.clone(), None))))
                })
                .into_any_element()
        };
        let suelto = |dicho: &String, fija: bool| {
            let linea = div().min_w_0().truncate().child(dicho.clone());
            if fija { de_codigo(linea, cx).into_any_element() } else { linea.into_any_element() }
        };
        let uno = |(n, (ruta, cuenta)): (usize, &(String, (usize, usize)))| archivo("cambiado", n, ruta, Some(*cuenta));
        let cambiados = recibo.cambiados.iter().take(NOMBRES).enumerate().map(uno).collect();
        let leidos = recibo.leidos.iter().take(NOMBRES).enumerate().map(|(n, ruta)| archivo("leido", n, ruta, None)).collect();
        let sueltos = |cuales: &[String], fija| cuales.iter().take(NOMBRES).map(|uno| suelto(uno, fija)).collect();
        let grupos = [
            grupo(t!("Cambiados"), recibo.cambiados.len(), cambiados),
            grupo(t!("Leídos"), recibo.leidos.len(), leidos),
            grupo(t!("Órdenes"), recibo.ordenes.len(), sueltos(&recibo.ordenes, true)),
            grupo(t!("Páginas"), recibo.paginas.len(), sueltos(&recibo.paginas, false)),
            grupo(t!("Agentes"), recibo.agentes.len(), sueltos(&recibo.agentes, false)),
        ];
        let dentro = div().v_flex().gap_2().pt_1().pb_2().text_sm().line_height(rems(1.5)).text_color(t.lana_media());
        Some(dentro.children(grupos.into_iter().flatten()))
    }

    /// De lo del último turno, a la ventana que enseña qué ha cambiado, línea a línea.
    fn ver_los_cambios(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (t, dicho) = (cx.t(), self.lo_cambiado_en_corto()?);
        let ver = div()
            .id("ha-cambiado")
            .pulsable(t!("Ver lo que ha cambiado: {dicho}"))
            .h_flex()
            .flex_none()
            .gap_1()
            .h(px(28.))
            .px_2()
            .rounded(esquina(7.))
            .text_sm()
            .text_color(t.lana_tenue())
            .cursor_pointer()
            .hover(|fila| fila.bg(t.roce()).text_color(t.lana_media()))
            .child(Icon::new(IconName::FileDiff).small())
            .when(!self.va_justa(), |fila| fila.child(t!("Ver los cambios")))
            .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(dicho.clone()).build(window, cx))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoHilo::VeCambios)));
        Some(ver)
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::{Value, json};

    use super::{Recibo, empieza_el_turno};
    use crate::charla::{Fin, Paso, Pieza};

    fn paso(nombre: &str, entrada: Value, error: bool) -> Pieza {
        let resultado = Some(Fin { texto: "Hecho".into(), error });
        Pieza::Paso(Paso { id: nombre.into(), nombre: nombre.into(), entrada, resultado, ayudante: vec![] })
    }

    fn lee(ruta: &str) -> Pieza {
        paso("Read", json!({"file_path": ruta}), false)
    }

    fn cambia(ruta: &str) -> Pieza {
        paso("Edit", json!({"file_path": ruta, "old_string": "a", "new_string": "b\nc"}), false)
    }

    fn orden(que: &str, error: bool) -> Pieza {
        paso("Bash", json!({"command": que, "description": "Lo que sea"}), error)
    }

    fn dice() -> Pieza {
        Pieza::Respuesta { texto: "Voy".into(), acabada: true, cuando: None }
    }

    #[test]
    fn cuenta_lo_hecho_con_sus_nombres() {
        let piezas = [
            lee("carta.md"), lee("horno.md"), lee("horno.md"), dice(), cambia("carta.md"), cambia("carta.md"), cambia("web.md"),
            orden("npm test\nnpm run otra", true), orden("npm test", false), dice(),
        ];
        let recibo = Recibo::de(&piezas).unwrap();
        // Lo leído para cambiarlo cuenta como cambiado, y una orden que falla también se ha ejecutado.
        assert_eq!(recibo.dicho(), "2 archivos cambiados, 1 leído, 2 órdenes");
        assert_eq!(recibo.cambiados, [("carta.md".into(), (4, 2)), ("web.md".into(), (2, 1))]);
        assert_eq!((recibo.lineas(), recibo.ordenes.len()), ((6, 3), 2));
        assert!(recibo.ordenes[0].starts_with("npm test"));
    }

    #[test]
    fn sin_nada_que_anadir_no_hay_recibo() {
        // Lo que hizo de una vez ya lo dice su renglón, que está justo encima.
        assert_eq!(Recibo::de(&[lee("a.md"), orden("npm test", false), dice()]), None);
        assert_eq!(Recibo::de(&[dice()]), None);
        let fallida = paso("Edit", json!({"file_path": "a.md", "old_string": "a", "new_string": "b"}), true);
        assert_eq!(Recibo::de(&[fallida, dice()]), None);
        assert_eq!(Recibo::de(&[lee("a.md"), dice(), lee("b.md"), dice()]).unwrap().dicho(), "2 archivos leídos");
        assert_eq!(Recibo::de(&[cambia("a.md")]).unwrap().dicho(), "1 archivo cambiado");
    }

    #[test]
    fn cada_turno_cuenta_lo_suyo() {
        let persona = || Pieza::Persona { texto: "Haz".into(), imagenes: 0, cuando: None, numero: None };
        let piezas = [lee("a.md"), persona(), lee("b.md"), dice(), persona(), dice()];
        assert_eq!([0, 3, 5].map(|ix| empieza_el_turno(&piezas, ix)), [0, 2, 5]);
    }
}
