// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Con qué modelo hace el lobo lo suyo: los de Claude, que van con la cuenta, y los de cada proveedor que tenga la
//! persona, por uso y con lo que cuestan.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Ayuda, AvisoAyuda, LOS_DE_SIEMPRE, PanelAyuda};
use crate::claves::{Claves, Elegido, Puesto, para_el_lobo, precio_corto};
use crate::flotante::{Renglon, cabecera, llano};
use crate::idioma::t;
use crate::modelos;
use crate::piezas::Pulsable as _;
use crate::tema::ConTintes as _;

/// Con muchos que casan, lo que hace falta es escribir más.
const HALLADOS: usize = 30;

pub(super) struct Eligiendo {
    busca: Entity<InputState>,
    /// De cuál se ha pedido verlos todos.
    todos_de: Option<String>,
    /// Por cuál se va con las flechas.
    en: usize,
    corre: ScrollHandle,
    _oye: Subscription,
}

#[derive(Debug, Clone, PartialEq)]
enum Pone {
    DeClaude(String),
    De(Box<Elegido>),
    /// Enseñar los demás de ese proveedor.
    LosDemas(String),
}

struct Grupo {
    nombre: String,
    filas: Vec<(Renglon, Pone)>,
}

fn renglon(icono: IconName, nombre: &str, detalle: &str, valor: String, marcado: Option<bool>) -> Renglon {
    let (nombre, detalle) = (nombre.to_string().into(), detalle.to_string().into());
    Renglon { icono, nombre, letras: vec![], detalle, valor: valor.into(), marcado }
}

/// `claude` son los suyos, como los llama él y con su nombre. De los demás se ven unos cuantos: tienen cientos.
fn grupos(claude: &[(String, String)], puestos: &[Puesto], ayuda: &Ayuda, pide: &str, todos_de: Option<&str>) -> Vec<Grupo> {
    let pide = llano(pide.trim());
    let casa = |textos: [&str; 2]| textos.iter().any(|texto| llano(texto).contains(&pide));
    let suyos = claude.iter().filter(|(valor, nombre)| casa([valor, nombre])).map(|(valor, nombre)| {
        let detalle = if valor == "haiku" { t!("El que menos gasta") } else { "" };
        let puesto = ayuda.con.is_none() && *valor == ayuda.modelo;
        (renglon(IconName::Box, nombre, detalle, String::new(), Some(puesto)), Pone::DeClaude(valor.clone()))
    });
    let mut grupos = vec![Grupo { nombre: t!("De Claude, con tu cuenta").into(), filas: suyos.collect() }];
    // Con los que hablan a su manera no se sabe pedir nada.
    for puesto in puestos.iter().filter(|puesto| puesto.listo() && puesto.proveedor.direccion().is_some()) {
        let quien = &puesto.proveedor;
        let elegido = ayuda.con.as_ref().filter(|con| con.proveedor.id == quien.id).map(|con| con.modelo.id.as_str());
        let (hay, delante) = para_el_lobo(&puesto.modelos);
        let caben = if !pide.is_empty() || todos_de == Some(&quien.id) { usize::MAX } else { delante };
        let se_ven = |n: usize, id: &str| if pide.is_empty() { n < caben || elegido == Some(id) } else { true };
        let vistos = hay.iter().enumerate().filter(|(n, uno)| se_ven(*n, &uno.id) && casa([&uno.id, &uno.nombre]));
        let tope = if pide.is_empty() { usize::MAX } else { HALLADOS };
        let mut filas: Vec<_> = vistos
            .take(tope)
            .map(|(_, uno)| {
                let pone = Elegido { proveedor: quien.clone(), modelo: (*uno).clone() };
                let detalle = if uno.no_guarda { t!("No guarda nada") } else { "" };
                let precio = uno.precio.map(precio_corto).unwrap_or_default();
                let fila = renglon(IconName::Box, &uno.nombre, detalle, precio, Some(elegido == Some(&uno.id)));
                (fila, Pone::De(Box::new(pone)))
            })
            .collect();
        if pide.is_empty() && filas.len() < hay.len() {
            let quedan = (hay.len() - filas.len()).to_string();
            let mas = renglon(IconName::Ellipsis, t!("Más modelos"), t!("También se pueden buscar"), quedan, None);
            filas.push((mas, Pone::LosDemas(quien.id.clone())));
        }
        let cobra = if puesto.tapada.is_some() { t!(", por uso") } else { "" };
        grupos.push(Grupo { nombre: format!("{}{cobra}", quien.nombre), filas });
    }
    grupos.retain(|grupo| !grupo.filas.is_empty());
    grupos
}

/// Las cabeceras de los grupos también ocupan sitio en lo que corre.
fn donde_cae(en: usize, filas: &[usize]) -> usize {
    let mut faltan = en;
    let delante = filas.iter().take_while(|cuantas| {
        let sigue = faltan >= **cuantas;
        faltan = faltan.saturating_sub(**cuantas);
        sigue
    });
    en + delante.count() + 1
}

impl PanelAyuda {
    fn abre_los_modelos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.eligiendo.take().is_none() {
            let busca = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Busca un modelo")));
            let _oye = cx.subscribe(&busca, |este, _, suceso: &InputEvent, cx| {
                if matches!(suceso, InputEvent::Change) {
                    este.eligiendo.iter_mut().for_each(|una| una.en = 0);
                    cx.notify();
                }
            });
            // Con solo los de Claude no hay nada que buscar, y el cuadro no sale.
            if Claves::puestos(cx).iter().any(Puesto::listo) {
                busca.update(cx, |busca, cx| busca.focus(window, cx));
            }
            self.eligiendo = Some(Eligiendo { busca, todos_de: None, en: 0, corre: ScrollHandle::new(), _oye });
            // El que lleva puesto puede quedar más abajo de lo que se ve.
            let puesto = |(fila, _): &(Renglon, Pone)| fila.marcado == Some(true);
            let en = self.los_grupos(cx).iter().flat_map(|grupo| &grupo.filas).position(puesto).unwrap_or(0);
            self.va_a(en, cx);
        } else {
            self.foco.focus(window, cx);
        }
        cx.notify();
    }

    /// Deja de enseñar la lista. Devuelve si estaba.
    pub(super) fn cierra_los_modelos(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let estaba = self.eligiendo.is_some();
        if estaba {
            self.abre_los_modelos(window, cx);
        }
        estaba
    }

    fn pone(&mut self, pone: Pone, window: &mut Window, cx: &mut Context<Self>) {
        match pone {
            Pone::LosDemas(de) => {
                self.eligiendo.iter_mut().for_each(|una| una.todos_de = Some(de.clone()));
                return cx.notify();
            }
            Pone::DeClaude(modelo) => Ayuda::cambia(cx, |ayuda| (ayuda.con, ayuda.modelo) = (None, modelo)),
            Pone::De(elegido) => Ayuda::cambia(cx, |ayuda| ayuda.con = Some(*elegido)),
        }
        // Lo que falló fue con el otro.
        Ayuda::cambia(cx, |ayuda| ayuda.fallo = None);
        self.cierra_los_modelos(window, cx);
    }

    /// Los de Claude que tiene la persona, o los que tiene cualquiera si aún no se sabe.
    fn los_de_claude(&self) -> Vec<(String, String)> {
        if self.sabe.modelos.is_empty() {
            return LOS_DE_SIEMPRE.map(|(valor, nombre)| (valor.into(), nombre.into())).to_vec();
        }
        self.sabe.modelos.iter().filter(|uno| !uno.antiguo).map(|uno| (uno.valor.clone(), uno.nombre.clone())).collect()
    }

    pub(super) fn el_modelo(&self, ayuda: &Ayuda, cx: &mut Context<Self>) -> Div {
        let nombre = match &ayuda.con {
            Some(elegido) => elegido.modelo.nombre.clone(),
            None => {
                let suyo = self.los_de_claude().into_iter().find(|(valor, _)| *valor == ayuda.modelo);
                suyo.map_or_else(|| modelos::nombre(&ayuda.modelo, &self.sabe), |(_, nombre)| nombre)
            }
        };
        let abierta = self.eligiendo.is_some();
        let elige = Button::new("modelo-del-lobo")
            .small()
            .outline()
            .accessibility_label(t!("Modelo del lobo: {nombre}"))
            .child(div().max_w(px(260.)).truncate().child(nombre))
            .child(Icon::new(if abierta { IconName::ChevronUp } else { IconName::ChevronDown }).size(px(13.)))
            .aria_expanded(abierta)
            .on_click(cx.listener(|este, _, window, cx| este.abre_los_modelos(window, cx)));
        let datos = ayuda.con.as_ref().and_then(|elegido| elegido.proveedor.lo_que_guarda());
        self.una(t!("Con qué modelo"), elige, self.como_va(ayuda, cx), cx)
            .children(datos.map(|dicho| div().max_w(px(470.)).text_sm().line_height(rems(1.35)).text_color(cx.t().lana_media()).child(dicho)))
            .children(self.la_lista(cx))
    }

    /// Quién lee lo que se le manda y de dónde se paga.
    fn como_va(&self, ayuda: &Ayuda, cx: &App) -> String {
        let y_mas = t!("Lee solo lo que hace falta y no toca nada.");
        let Some(elegido) = &ayuda.con else {
            let paga = match self.sabe.cobra {
                Some(true) => t!("Claude lleva una clave en sus ajustes: esto también se paga por uso."),
                _ => t!("Va con tu cuenta de Claude, y Haiku es el que menos gasta."),
            };
            return t!("{paga} {y_mas} No guarda la conversación.");
        };
        let quien = &elegido.proveedor.nombre;
        match Claves::de(&elegido.proveedor.id, cx).map(|puesto| (puesto.listo(), &puesto.tapada)) {
            Some((true, Some(tapada))) => t!("Con tu clave de {quien} ({tapada}): se paga por uso, no con tu plan. {y_mas}"),
            Some((true, None)) => t!("Con {quien}, sin clave. {y_mas}"),
            _ => t!("Falta tu clave de {quien}. Hasta que la pongas, o elijas otro, no hace nada."),
        }
    }

    fn los_grupos(&self, cx: &App) -> Vec<Grupo> {
        let Some(Eligiendo { busca, todos_de, .. }) = &self.eligiendo else { return vec![] };
        let pide = busca.read(cx).value().to_string();
        grupos(&self.los_de_claude(), Claves::puestos(cx), &Ayuda::puesta(cx), &pide, todos_de.as_deref())
    }

    /// Las flechas y el Intro son de la lista mientras está abierta, también escribiendo lo que se busca.
    fn manda_en_la_lista(&self, window: &Window, cx: &App) -> bool {
        let buscando = |una: &Eligiendo| una.busca.focus_handle(cx).is_focused(window);
        self.eligiendo.as_ref().is_some_and(|una| self.foco.is_focused(window) || buscando(una))
    }

    pub(super) fn mueve(&mut self, atras: bool, window: &Window, cx: &mut Context<Self>) {
        if !self.manda_en_la_lista(window, cx) {
            return;
        }
        cx.stop_propagation();
        let en = self.eligiendo.as_ref().map_or(0, |una| una.en);
        self.va_a(if atras { en.saturating_sub(1) } else { en + 1 }, cx);
        cx.notify();
    }

    fn va_a(&mut self, en: usize, cx: &App) {
        let filas: Vec<usize> = self.los_grupos(cx).iter().map(|grupo| grupo.filas.len()).collect();
        let en = en.min(filas.iter().sum::<usize>().saturating_sub(1));
        if let Some(una) = &mut self.eligiendo {
            una.en = en;
            una.corre.scroll_to_item(donde_cae(en, &filas));
        }
    }

    pub(super) fn intro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.manda_en_la_lista(window, cx) {
            return;
        }
        cx.stop_propagation();
        let en = self.eligiendo.as_ref().map_or(0, |una| una.en);
        let elegida = self.los_grupos(cx).into_iter().flat_map(|grupo| grupo.filas).nth(en);
        if let Some((_, pone)) = elegida {
            self.pone(pone, window, cx);
        }
    }

    fn la_lista(&self, cx: &mut Context<Self>) -> Option<Div> {
        let Eligiendo { busca, en, corre, .. } = self.eligiendo.as_ref()?;
        let (t, en) = (cx.t(), *en);
        let grupos = self.los_grupos(cx);
        let con_claves = Claves::puestos(cx).iter().any(Puesto::listo);
        let nada = grupos.is_empty();
        let mut cual = 0usize;
        let mut dentro = div().id("modelos-del-lobo").v_flex().max_h(px(330.)).overflow_y_scroll().track_scroll(corre);
        for grupo in grupos {
            dentro = dentro.child(cabecera(grupo.nombre, cx));
            for (fila, pone) in grupo.filas {
                let pinta = fila.pinta(cual == en, cx).id(("modelo-del-lobo", cual)).pulsable(fila.nombre.clone());
                cual += 1;
                let pinta = pinta.cursor_pointer().hover(|fila| fila.bg(t.roce()));
                dentro = dentro.child(pinta.on_click(cx.listener(move |este, _, window, cx| este.pone(pone.clone(), window, cx))));
            }
        }
        let anade = Button::new("anade-un-proveedor").small().ghost().icon(Icon::new(IconName::Plus)).label(t!("Usar otra IA con tu clave"));
        let anade = anade.on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoAyuda::Claves)));
        Some(
            div()
                .v_flex()
                .mt(px(6.))
                .p(px(6.))
                .rounded(crate::tema::esquina(10.))
                .border_1()
                .border_color(t.hebra())
                .bg(t.hondo())
                .when(con_claves, |caja| {
                    let lupa = Icon::new(IconName::Search).size(px(15.)).text_color(t.lana_tenue());
                    caja.child(Input::new(busca).appearance(false).prefix(lupa).cleanable(true))
                })
                .child(dentro)
                .when(nada, |caja| caja.child(div().p(px(10.)).text_sm().text_color(t.lana_tenue()).child(t!("Ninguno se llama así."))))
                .when(con_claves, |caja| {
                    let explica = t!("Lo que cuestan es por millón de fichas: lo que lee y lo que escribe.");
                    caja.child(div().px(px(10.)).pt(px(6.)).text_xs().text_color(t.lana_tenue()).child(explica))
                })
                .child(div().h_flex().pt(px(4.)).child(anade)),
        )
    }
}

#[cfg(test)]
mod pruebas {
    use std::sync::Arc;

    use super::{Grupo, Pone, donde_cae, grupos};
    use crate::ayuda::Ayuda;
    use crate::claves::{Elegido, Proveedor, Puesto, Suyo};

    fn puesto(id: &str, modelos: &[&str]) -> Puesto {
        let proveedor = Proveedor::del_catalogo(id, id, None, None, None);
        let de = |uno: &&str| Suyo { precio: Some((0.1, 0.5)), no_guarda: *uno == "glm-flash", ..Suyo::llamado(uno) };
        Puesto { proveedor, tapada: Some("••••1234".into()), modelos: Arc::new(modelos.iter().map(de).collect()) }
    }

    fn se_ve(grupos: &[Grupo]) -> Vec<String> {
        let fila = |(fila, _): &(super::Renglon, Pone)| {
            let marca = if fila.marcado == Some(true) { "*" } else { "" };
            let mas = [&fila.detalle, &fila.valor].into_iter().filter(|uno| !uno.is_empty()).map(|uno| format!(" ({uno})"));
            format!("{}{marca}{}", fila.nombre, mas.collect::<String>())
        };
        grupos.iter().map(|grupo| format!("{}: {}", grupo.nombre, grupo.filas.iter().map(fila).collect::<Vec<_>>().join(", "))).collect()
    }

    fn claude() -> Vec<(String, String)> {
        vec![("haiku".into(), "Haiku 5.5".into()), ("opus".into(), "Opus 5.6".into())]
    }

    #[test]
    fn delante_van_los_de_claude_y_de_cada_proveedor_unos_cuantos() {
        let puestos = [puesto("openai", &["gpt-6.3-astra", "gpt-6-luna"]), puesto("nearai", &["a", "b", "c", "d", "glm-flash", "e"])];
        assert_eq!(se_ve(&grupos(&claude(), &puestos, &Ayuda::default(), "", None)), [
            "De Claude, con tu cuenta: Haiku 5.5* (El que menos gasta), Opus 5.6",
            "OpenAI, por uso: gpt-6-luna (0,10 $ y 0,50 $), gpt-6.3-astra (0,10 $ y 0,50 $)",
            "NEAR AI, por uso: glm-flash (No guarda nada) (0,10 $ y 0,50 $), a (0,10 $ y 0,50 $), b (0,10 $ y 0,50 $), \
             c (0,10 $ y 0,50 $), Más modelos (También se pueden buscar) (2)",
        ]);
        let todos = grupos(&claude(), &puestos, &Ayuda::default(), "", Some("nearai"));
        assert_eq!(todos[2].filas.len(), 6);
    }

    #[test]
    fn el_elegido_se_ve_aunque_no_sea_de_los_primeros() {
        let puestos = [puesto("nearai", &["a", "b", "c", "d", "e", "f"])];
        let con = Elegido { proveedor: puestos[0].proveedor.clone(), modelo: Suyo::llamado("f") };
        let vistos = se_ve(&grupos(&claude(), &puestos, &Ayuda { con: Some(con), ..Ayuda::default() }, "", None));
        assert!(vistos[0].contains("Haiku 5.5 (") && vistos[1].contains("f*") && vistos[1].ends_with("(1)"), "{vistos:?}");
    }

    #[test]
    fn se_corre_hasta_la_fila_contando_las_cabeceras() {
        let cae = [0, 1, 2, 3, 4].map(|en| donde_cae(en, &[2, 1, 2]));
        assert_eq!(cae, [1, 2, 4, 6, 7]);
    }

    #[test]
    fn se_busca_entre_todos_y_sin_clave_no_salen() {
        let puestos = [puesto("openai", &["gpt-6.3-astra", "gpt-6-luna"]), puesto("nearai", &["a", "b"])];
        let vistos = grupos(&claude(), &puestos, &Ayuda::default(), " LUNA", None);
        assert_eq!(se_ve(&vistos), ["OpenAI, por uso: gpt-6-luna (0,10 $ y 0,50 $)"]);
        let sin_clave = Puesto { tapada: None, ..puesto("openai", &["gpt-6-luna"]) };
        assert_eq!(grupos(&claude(), &[sin_clave], &Ayuda::default(), "", None).len(), 1);
        assert!(grupos(&claude(), &puestos, &Ayuda::default(), "no hay tal", None).is_empty());
    }
}
