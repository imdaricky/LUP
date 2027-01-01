// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los apuntes del día: cada orden en una línea, que se abre con lo que salió y lo que hace cada parte.

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::{Disableable as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AvisoPanel, PanelClase, callado, por_partes, tal_cual};
use crate::clase::apuntes::{Apunte, Apuntes, Que};
use crate::clase::dia::Dia;
use crate::clase::explica::explica;
use crate::clase::repaso::Repaso;
use crate::clase::{Clase, nota, tapa};
use crate::idioma::{di, t};
use crate::piezas::{Pulsable as _, boton, nombre_de};
use crate::tema::{ConTintes as _, FIJA};

/// Lo más que se enseña de una salida: lo demás está en el archivo y en la nota.
const LINEAS: usize = 40;

impl PanelClase {
    pub(super) fn hoja_de_apuntes(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (dia, suyos) = (Apuntes::dia(cx), Apuntes::suyos(cx).to_vec());
        let puesto = Clase::puesta(cx);
        let marcados = suyos.iter().filter(|uno| uno.marcado).count();
        let apuntando = puesto.apunta();
        let (estado, hace) = match (apuntando, puesto.sin_apuntar) {
            (true, _) => (t!("Apuntando lo de la terminal"), t!("Parar")),
            (_, true) => (t!("Parado: no se apunta nada"), t!("Seguir")),
            _ if puesto.sitio.is_none() => (t!("Di arriba en qué sitio estás, y se apunta"), ""),
            _ => (t!("De un examen no se guarda nada"), ""),
        };
        let para = (!hace.is_empty()).then(|| {
            Self::letra("para", hace, cx)
                .on_click(cx.listener(|_, _, _, cx| Clase::cambia(cx, |puesto| puesto.sin_apuntar = !puesto.sin_apuntar)))
        });
        let borra = (!suyos.is_empty()).then(|| {
            let (dice, explica) = if self.borrar {
                (t!("Sí, borrarlos"), t!("Se borran del ordenador y no vuelven"))
            } else {
                (t!("Borrar los de este día"), t!("Lo que hayas puesto en una nota no se toca"))
            };
            Self::letra("borra", dice, cx).tooltip(explica).on_click(cx.listener(|este, _, _, cx| {
                if este.borrar {
                    Apuntes::borra(cx);
                }
                este.borrar = !este.borrar;
                cx.notify();
            }))
        });
        let no_borra = self.borrar.then(|| {
            Self::letra("no-borra", t!("No"), cx).on_click(cx.listener(|este, _, _, cx| {
                este.borrar = false;
                cx.notify();
            }))
        });
        let dicho = match marcados {
            0 => t!("Hacer la nota").to_string(),
            1 => t!("Hacer la nota con 1").to_string(),
            varios => t!("Hacer la nota con {varios}"),
        };
        let haz_nota = Self::letra("nota", dicho, cx)
            .disabled(marcados == 0)
            .when(marcados == 0, |boton| boton.text_color(cx.t().lana_tenue()))
            .tooltip(if marcados == 0 { t!("Marca antes lo que quieras guardar") } else { t!("Un archivo de texto, en la carpeta que elijas") })
            .on_click(cx.listener(|este, _, window, cx| este.haz_la_nota(window, cx)));
        let carpeta = puesto.notas.clone().map(|carpeta| {
            Self::letra("carpeta", t!("en {}", nombre_de(&carpeta)), cx)
                .tooltip(t!("{}. Aquí se cambia", carpeta.display()))
                .on_click(cx.listener(|este, _, window, cx| este.elige_carpeta(false, window, cx)))
        });
        let vacio = suyos.is_empty().then(|| {
            let hoy = t!("Aún no hay nada. Lo que hagas en la terminal de Mr. Lup sale aquí, con su hora y lo que contestó.");
            callado(if dia == Dia::hoy() { hoy } else { t!("De ese día no hay nada.") }, cx)
        });
        div()
            .v_flex()
            .gap_3()
            .child(self.que_dia(dia, cx))
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap_x_1()
                    .text_sm()
                    .text_color(cx.t().lana_media())
                    .child(estado)
                    .children(para)
                    .child(div().flex_1())
                    .child(haz_nota)
                    .children(carpeta)
                    .children(borra)
                    .children(no_borra),
            )
            .children(vacio)
            .child(div().v_flex().children(suyos.iter().rev().map(|uno| self.un_apunte(uno, cx))))
            .child(callado(t!("Solo están en este ordenador. {}", di(tapa::AVISO)), cx))
            .into_any_element()
    }

    /// El día, y los demás que tienen algo.
    fn que_dia(&self, dia: Dia, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut dias = Apuntes::dias(cx);
        for este in [dia, Dia::hoy()] {
            if !dias.contains(&este) {
                dias.push(este);
            }
        }
        dias.sort();
        let aqui = dias.iter().position(|uno| *uno == dia).unwrap_or_default();
        let (antes, luego) = (aqui.checked_sub(1).map(|ix| dias[ix]), dias.get(aqui + 1).copied());
        let pasa = |id: &'static str, icono, nombre: &'static str, a: Option<Dia>, cx: &mut Context<Self>| {
            boton(id, icono, nombre).disabled(a.is_none()).on_click(cx.listener(move |este, _, _, cx| {
                este.abierta = None;
                if let Some(dia) = a {
                    Apuntes::mira(dia, cx);
                }
            }))
        };
        let dicho = if dia == Dia::hoy() { t!("Hoy, {}", dia.dicho()) } else { dia.dicho() };
        div()
            .h_flex()
            .gap_1()
            .child(div().text_color(cx.t().lana()).child(dicho))
            .child(pasa("antes", IconName::ChevronLeft, t!("El día de antes"), antes, cx))
            .child(pasa("luego", IconName::ChevronRight, t!("El día siguiente"), luego, cx))
    }

    fn un_apunte(&self, uno: &Apunte, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let (id, marcado) = (uno.id, uno.marcado);
        let clave = id.to_string();
        let abierta = self.abierta.as_deref() == Some(clave.as_str());
        let dicho: SharedString = match uno.que {
            Que::Orden => uno.orden.lines().next().unwrap_or_default().to_string().into(),
            Que::Explicacion => primera_frase(&uno.sale).into(),
            Que::Solucion => t!("Pediste la solución: {}", primera_frase(&uno.sale)).into(),
        };
        let marca = boton(("marca", id), IconName::Bookmark, if marcado { t!("Quitar de la nota") } else { t!("Para la nota y el repaso") })
            .text_color(if marcado { t.azul_letra() } else { t.lana_tenue().opacity(0.5) })
            .toggled(marcado)
            .on_click(cx.listener({
                let orden = (uno.que == Que::Orden).then(|| uno.orden.clone());
                move |_, _, _, cx| {
                    Apuntes::marca(id, !marcado, cx);
                    match &orden {
                        Some(orden) if marcado => Repaso::quita(orden, cx),
                        Some(orden) => Repaso::apunta(orden, cx),
                        None => {}
                    }
                }
            }));
        let fila = div()
            .id(("apunte", id))
            .pulsable(dicho.clone())
            .aria_expanded(abierta)
            .h_flex()
            .flex_1()
            .min_w_0()
            .gap_4()
            .py_1()
            .cursor_pointer()
            .child(div().w(px(44.)).flex_none().text_sm().text_color(t.lana_tenue()).child(uno.hora.clone()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(if abierta { t.lana() } else { t.lana_media() })
                    .when(uno.que == Que::Orden, |orden| orden.font_family(FIJA).text_sm())
                    .child(dicho),
            )
            .child(div().flex_none().text_sm().text_color(t.lana_tenue()).child(uno.en.clone()))
            .child(Icon::new(if abierta { IconName::ChevronDown } else { IconName::ChevronRight }).size(px(13.)).text_color(t.lana_tenue()))
            .on_click(cx.listener(move |este, _, _, cx| este.abre(&clave, cx)));
        div().v_flex().child(div().h_flex().gap_1().child(marca).child(fila)).children(abierta.then(|| self.apunte_abierto(uno, cx)))
    }

    fn apunte_abierto(&self, uno: &Apunte, cx: &mut Context<Self>) -> Div {
        let id = uno.id;
        let lee = Clase::puesta(cx).deja().is_some_and(|deja| deja.lee_la_terminal);
        let profe = (uno.que == Que::Orden && lee).then(|| {
            let junto = format!("{}\n{}", uno.orden, uno.sale);
            self.boton_del_profe(("profe-de", id), cx, move |este, cx| {
                este.al_profe(t!("He hecho esto y me ha salido lo de debajo. ¿Qué significa?"), &junto, cx);
            })
        });
        // Donde no se le deja leer la terminal, se dice: la persona puede copiarlo y pegarlo.
        let no_lee = (uno.que == Que::Orden && !lee)
            .then(|| callado(t!("Aquí el profe no lee la terminal. Si quieres preguntarle algo, cópialo tú."), cx));
        let quita = Self::letra(("quita", id), t!("Quitar"), cx).on_click(cx.listener(move |_, _, _, cx| Apuntes::quita(id, cx)));
        div()
            .v_flex()
            .gap_3()
            .pl(px(92.))
            .pt_1()
            .pb_4()
            .when(uno.que == Que::Orden, |dentro| dentro.child(por_partes(&explica(&uno.orden), cx)))
            .when(!uno.sale.trim().is_empty(), |dentro| dentro.child(tal_cual(recortada(&uno.sale), cx)))
            .children(no_lee)
            .child(div().h_flex().ml(px(-8.)).gap_x_1().children(profe).child(quita))
    }

    /// La guarda en su carpeta. La primera vez se pregunta cuál.
    fn haz_la_nota(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(carpeta) = Clase::puesta(cx).notas else { return self.elige_carpeta(true, window, cx) };
        let dia = Apuntes::dia(cx);
        let Some(escrita) = nota::escrita(dia, Apuntes::suyos(cx)) else { return };
        cx.emit(match nota::guarda(&carpeta, dia, &escrita) {
            Ok(ruta) => AvisoPanel::Dice(t!("Nota guardada en {}: {}", nombre_de(&carpeta), nombre_de(&ruta))),
            Err(error) => AvisoPanel::Falla(t!("No se ha podido guardar en {}: {error}", carpeta.display())),
        });
    }

    fn elige_carpeta(&mut self, y_hazla: bool, window: &mut Window, cx: &mut Context<Self>) {
        // En las pruebas nadie puede manejar esa ventana de Windows.
        if cfg!(feature = "manejo") {
            return self.ya_hay_carpeta(Clase::carpeta(cx).join("notas"), y_hazla, window, cx);
        }
        let pide = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t!("Guardar aquí mis notas").into()),
        });
        cx.spawn_in(window, async move |este, cx| {
            if let Ok(Ok(Some(rutas))) = pide.await
                && let Some(carpeta) = rutas.into_iter().next()
            {
                este.update_in(cx, |este, window, cx| este.ya_hay_carpeta(carpeta, y_hazla, window, cx)).ok();
            }
        })
        .detach();
    }

    fn ya_hay_carpeta(&mut self, carpeta: PathBuf, y_hazla: bool, window: &mut Window, cx: &mut Context<Self>) {
        Clase::cambia(cx, |puesto| puesto.notas = Some(carpeta));
        if y_hazla {
            self.haz_la_nota(window, cx);
        }
    }
}

fn primera_frase(dicho: &str) -> String {
    let linea = dicho.lines().map(str::trim).find(|linea| !linea.is_empty() && !linea.starts_with("```")).unwrap_or_default();
    linea.trim_start_matches(['#', '-', '*', ' ']).replace(['*', '`'], "")
}

fn recortada(sale: &str) -> String {
    let lineas: Vec<&str> = sale.lines().collect();
    if lineas.len() <= LINEAS {
        return sale.to_string();
    }
    t!("{}\n… y {} líneas más", lineas[..LINEAS].join("\n"), lineas.len() - LINEAS)
}

#[cfg(test)]
mod pruebas {
    use super::{primera_frase, recortada};

    #[test]
    fn de_lo_largo_se_ve_el_principio() {
        assert_eq!(primera_frase("\n## La **tubería**\nJunta dos."), "La tubería");
        let larga = vec!["a"; 100].join("\n");
        assert!(recortada(&larga).ends_with("… y 60 líneas más") && recortada("corta") == "corta");
    }
}
