// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se ve de las claves y los modelos de tu ordenador.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::Puesto;
use super::super::direccion::Direccion;
use super::{Catalogo, Claves, Como, Contenido, Enter, Fila, MoveDown, MoveUp, Proveedor, Sitio};
use crate::idioma::{di, t};
use crate::piezas::Pulsable as _;
use crate::tema::{ConTintes as _, FIJA};

/// «Vale para OpenCode, Claude Code y lo que hace el lobo.»
fn para_que_vale(uno: &Proveedor) -> String {
    let conocido = uno.conocido();
    let claude = conocido.is_some_and(|uno| uno.claude.is_some()).then_some("Claude Code");
    let codex = conocido.is_some_and(|uno| uno.codex.is_some()).then_some("Codex");
    let lobo = uno.direccion().map(|_| t!("lo que hace el lobo"));
    let valen: Vec<&str> = [Some("OpenCode"), claude, codex, lobo].into_iter().flatten().collect();
    let (ultimo, otros) = valen.split_last().expect("OpenCode está siempre");
    if otros.is_empty() { t!("Vale para {ultimo}.") } else { t!("Vale para {} y {ultimo}.", otros.join(", ")) }
}

/// «openrouter.ai», de su página.
fn servidor(pagina: &str) -> String {
    Direccion::de(pagina).map_or_else(|_| t!("su página").into(), |una| una.servidor.trim_start_matches("www.").to_string())
}

fn pequeno(cx: &App) -> Div {
    div().max_w(px(470.)).text_sm().line_height(rems(1.35)).text_color(cx.t().lana_tenue())
}

impl Contenido {
    fn icono(&self, puesto: &Puesto, cx: &App) -> Icon {
        let t = cx.t();
        if puesto.listo() {
            Icon::new(IconName::CircleCheck).text_color(t.lana())
        } else {
            Icon::new(IconName::Circle).text_color(t.azul_letra())
        }
    }

    /// Una fila que se despliega. A la derecha, algo corto.
    #[allow(clippy::too_many_arguments)]
    fn fila(
        &self,
        n: usize,
        icono: Option<Icon>,
        nombre: String,
        detalle: String,
        lado: Option<AnyElement>,
        dentro: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.t();
        let (abierta, elegida) = (dentro.is_some(), self.en == n);
        let sangria = if icono.is_some() { px(40.) } else { px(12.) };
        div()
            .v_flex()
            .flex_none()
            .rounded(crate::tema::esquina(10.))
            .when(abierta, |caja| caja.bg(t.hondo()).border_1().border_color(t.hebra()))
            .child(
                div()
                    .id(("proveedor", n))
                    .pulsable(nombre.clone())
                    .h_flex()
                    .flex_none()
                    .gap(px(12.))
                    .h(px(48.))
                    .px(px(12.))
                    .rounded(crate::tema::esquina(8.))
                    .cursor_pointer()
                    .when(elegida && !abierta, |fila| fila.bg(t.roce()))
                    .hover(|fila| fila.bg(t.roce()))
                    .children(icono.map(|icono| icono.size(px(16.)).flex_none()))
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.3)).child(nombre))
                            .child(div().truncate().text_xs().line_height(rems(1.1)).text_color(t.lana_tenue()).child(detalle)),
                    )
                    .children(lado)
                    .on_click(cx.listener(move |este, _, window, cx| este.elige(n, window, cx))),
            )
            .children(dentro.map(|dentro| div().v_flex().gap(px(10.)).pl(sangria).pr(px(14.)).pt(px(2.)).pb(px(14.)).child(dentro)))
            .into_any_element()
    }

    /// Qué hace con lo que se le manda, según él, y dónde lo dice.
    fn lo_que_guarda(&self, uno: &Proveedor, cx: &App) -> Option<Div> {
        let datos = uno.conocido()?.datos?;
        let t = cx.t();
        let donde = datos.donde;
        Some(
            pequeno(cx).child(di(datos.dice)).child(
                div().flex().child(
                    div()
                        .id("donde-lo-dice")
                        .pulsable(t!("Dónde lo dice"))
                        .cursor_pointer()
                        .text_xs()
                        .text_color(t.lana_tenue())
                        .underline()
                        .hover(|enlace| enlace.text_color(t.lana()))
                        .child(t!("Lo dice {}, {}", servidor(donde), di(datos.cuando)))
                        .on_click(move |_, _, cx| cx.open_url(donde)),
                ),
            ),
        )
    }

    fn lo_que_ha_salido(&self, cx: &App) -> Option<Div> {
        let t = cx.t();
        let linea = |icono, color, dicho: String| {
            div()
                .flex()
                .items_start()
                .gap(px(8.))
                .text_sm()
                .line_height(rems(1.35))
                .child(Icon::new(icono).size(px(15.)).mt(px(2.)).flex_none().text_color(color))
                .child(div().min_w_0().text_color(color).child(dicho))
        };
        Some(match &self.como {
            Como::Nada => return None,
            Como::Probando => linea(IconName::CircleDot, t.azul_letra(), t!("Preguntándole qué modelos tiene…").into()),
            Como::Bien(dicho) => linea(IconName::Check, t.lana(), dicho.clone()),
            Como::Mal(dicho) => linea(IconName::CircleAlert, t.grana(), dicho.clone()),
        })
    }

    /// El cuadro de la clave, de dónde se saca y los dos botones.
    fn pon_la_clave(&self, uno: Option<&Proveedor>, cx: &mut Context<Self>) -> Div {
        let probando = self.como == Como::Probando;
        let hace_falta = uno.is_none_or(Proveedor::necesita_clave);
        let guarda = Button::new("prueba-y-guarda")
            .small()
            .primary()
            .disabled(probando)
            .label(if probando { t!("Probando…") } else { t!("Probar y guardar") })
            .on_click(cx.listener(|este, _, window, cx| este.prueba_y_guarda(false, window, cx)));
        let igual = matches!(self.como, Como::Mal(_)).then(|| {
            Button::new("guarda-sin-probar")
                .small()
                .ghost()
                .label(t!("Guardar sin probar"))
                .on_click(cx.listener(|este, _, window, cx| este.prueba_y_guarda(true, window, cx)))
        });
        let saca = uno.and_then(Proveedor::pagina).map(|pagina| {
            let (pagina, donde) = (pagina.to_string(), servidor(pagina));
            let que = if hace_falta { t!("Sacar una clave en") } else { t!("Bajarlo de") };
            Button::new("saca-la-clave")
                .small()
                .outline()
                .icon(Icon::new(IconName::ExternalLink))
                .label(format!("{que} {donde}"))
                .on_click(move |_, _, cx| cx.open_url(&pagina))
        });
        div()
            .v_flex()
            .gap(px(10.))
            .child(Input::new(&self.clave).mask_toggle())
            .children(self.lo_que_ha_salido(cx))
            .child(div().h_flex().flex_wrap().gap_2().child(guarda).children(igual).children(saca))
    }

    fn detalle_de_uno_puesto(&self, puesto: &Puesto, cx: &mut Context<Self>) -> AnyElement {
        let uno = &puesto.proveedor;
        let dentro = div()
            .v_flex()
            .gap(px(10.))
            .child(pequeno(cx).child(uno.para().to_string()))
            .child(pequeno(cx).child(t!("{} Se elige al empezar un hilo, donde pone el modelo.", para_que_vale(uno))))
            .children(self.lo_que_guarda(uno, cx));
        if self.cambia || !puesto.listo() {
            return dentro.child(self.pon_la_clave(Some(uno), cx)).into_any_element();
        }
        if self.quitando {
            let aviso = match puesto.tapada {
                Some(_) => t!("Se borra de este ordenador la clave de {}. En su página sigue valiendo hasta que la quites allí.", uno.nombre),
                None => t!("{} deja de salir en Lup. No se borra nada más.", uno.nombre),
            };
            let quita = Button::new("quita-de-verdad").small().primary().label(t!("Quitarla de aquí"));
            let deja = Button::new("no-la-quites").small().ghost().label(t!("Dejarla"));
            return dentro
                .child(div().text_sm().line_height(rems(1.35)).child(aviso))
                .child(
                    div()
                        .h_flex()
                        .gap_2()
                        .child(quita.on_click(cx.listener(|este, _, window, cx| este.quita(window, cx))))
                        .child(deja.on_click(cx.listener(|este, _, _, cx| {
                            este.quitando = false;
                            cx.notify();
                        }))),
                )
                .into_any_element();
        }
        let probando = self.como == Como::Probando;
        let prueba = Button::new("prueba").small().outline().disabled(probando).label(if probando { t!("Probando…") } else { t!("Probar") });
        let otra = Button::new("otra-clave").small().ghost().label(if puesto.tapada.is_some() { t!("Cambiar la clave") } else { t!("Ponerle clave") });
        let quita = Button::new("quita").small().ghost().label(t!("Quitar"));
        dentro
            .children(self.lo_que_ha_salido(cx))
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(prueba.on_click(cx.listener(|este, _, _, cx| este.prueba_otra_vez(cx))))
                    .child(otra.on_click(cx.listener(|este, _, window, cx| este.escribe_otra(window, cx))))
                    .child(quita.on_click(cx.listener(|este, _, _, cx| {
                        (este.quitando, este.como) = (true, Como::Nada);
                        cx.notify();
                    }))),
            )
            .into_any_element()
    }

    fn los_puestos(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let puestos = Claves::puestos(cx).to_vec();
        let mut filas: Vec<AnyElement> = puestos
            .iter()
            .enumerate()
            .map(|(n, puesto)| {
                let t = cx.t();
                let uno = &puesto.proveedor;
                let detalle = match puesto.modelos.len() {
                    0 => uno.para().to_string(),
                    1 => t!("Un modelo").into(),
                    cuantos => t!("{} modelos", crate::piezas::con_puntos(cuantos as u64)),
                };
                let lado = div().flex_none().text_sm();
                let lado = match &puesto.tapada {
                    Some(tapada) => lado.font_family(FIJA).text_color(t.lana_tenue()).child(tapada.clone()),
                    None if puesto.listo() => lado.text_color(t.lana_tenue()).child(t!("Sin clave")),
                    None => lado.text_color(t.azul_letra()).child(t!("Falta la clave")),
                };
                let abierto = self.abierto.as_ref().is_some_and(|abierto| abierto.id == uno.id);
                let dentro = abierto.then(|| self.detalle_de_uno_puesto(puesto, cx));
                self.fila(n, Some(self.icono(puesto, cx)), uno.nombre.clone(), detalle, Some(lado.into_any_element()), dentro, cx)
            })
            .collect();
        let mas = Icon::new(IconName::Plus).text_color(cx.t().lana_media());
        filas.push(self.fila(puestos.len(), Some(mas), t!("Añadir otro").into(), t!("OpenRouter, OpenAI, Google, DeepSeek…").into(), None, None, cx));
        filas
    }

    fn detalle_de_uno_nuevo(&self, uno: &Proveedor, cx: &mut Context<Self>) -> AnyElement {
        let conocido = uno.conocido();
        let ajeno = conocido.is_some_and(|uno| uno.claude.is_some() && uno.id != "anthropic");
        // Lo que se manda, y a quién, antes de pegar nada.
        let a_quien = uno.direccion().filter(|_| conocido.is_none()).map(|una| t!("La clave solo se le manda a {}.", una.servidor));
        div()
            .v_flex()
            .gap(px(10.))
            .child(pequeno(cx).child(para_que_vale(uno)))
            .children(a_quien.map(|dicho| pequeno(cx).child(dicho)))
            .children(self.lo_que_guarda(uno, cx))
            .when(ajeno, |caja| {
                let dicho = t!("Claude Code está hecho para los modelos de Claude: con otros funciona, pero Anthropic no responde de cómo.");
                caja.child(pequeno(cx).child(dicho))
            })
            .child(self.pon_la_clave(Some(uno), cx))
            .into_any_element()
    }

    fn los_que_faltan(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let filas = self.filas(cx);
        // Sin dibujo: el mismo en todos no diría nada.
        let una = |(n, fila): (usize, &Fila)| {
            match fila {
                Fila::Uno { proveedor, detalle } => {
                    let abierto = self.abierto.as_ref().is_some_and(|abierto| abierto.id == proveedor.id);
                    let dentro = abierto.then(|| self.detalle_de_uno_nuevo(proveedor, cx));
                    self.fila(n, None, proveedor.nombre.clone(), detalle.clone(), None, dentro, cx)
                }
                Fila::PideMas { proveedor } => {
                    let detalle = t!("Pide más que una clave: ponlo a mano, con la dirección que te den");
                    self.fila(n, None, proveedor.nombre.clone(), detalle.into(), None, None, cx)
                }
                Fila::Otro => {
                    let detalle = t!("Cualquiera que hable como OpenAI, también en tu casa o en tu empresa");
                    self.fila(n, None, t!("Otro, con su dirección").into(), detalle.into(), None, None, cx)
                }
            }
        };
        filas.iter().enumerate().map(una).collect()
    }

    /// Lo que pasa con el catálogo, si no es que está.
    fn como_va_el_catalogo(&self, cx: &App) -> Option<Div> {
        let dicho = match &self.catalogo {
            Catalogo::Pidiendo => t!("Trayendo la lista de models.dev…").to_string(),
            Catalogo::NoLlega(porque) => t!("Solo salen los más usados. {porque}"),
            Catalogo::Hay(_) if self.filas(cx).len() == 1 => t!("No hay ninguno que se llame así. Si sabes su dirección, ponlo a mano.").into(),
            _ => return None,
        };
        Some(pequeno(cx).px(px(20.)).pb(px(8.)).child(dicho))
    }

    fn a_mano(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let campo = |nombre: &'static str, cuadro: &Entity<InputState>| {
            div()
                .v_flex()
                .gap(px(5.))
                .child(div().text_sm().text_color(t.lana_media()).child(nombre))
                .child(Input::new(cuadro))
        };
        div()
            .v_flex()
            .gap(px(14.))
            .px(px(20.))
            .pb(px(20.))
            .child(pequeno(cx).child(t!("Vale cualquiera que hable como OpenAI. Lo usan OpenCode y lo que hace el lobo.")))
            .child(campo(t!("Nombre"), &self.nombre))
            .child(campo(t!("Dirección"), &self.direccion))
            .child(campo(t!("Modelos"), &self.modelos))
            .child(
                div()
                    .v_flex()
                    .gap(px(5.))
                    .child(div().text_sm().text_color(t.lana_media()).child(t!("Clave, si la pide")))
                    .child(self.pon_la_clave(None, cx)),
            )
    }

    /// Por dónde se vuelve a lo de antes.
    fn vuelta(&self, nombre: &'static str, cx: &mut Context<Self>) -> Div {
        let vuelve = Button::new("vuelve")
            .small()
            .ghost()
            .icon(Icon::new(IconName::ArrowLeft))
            .label(nombre)
            .on_click(cx.listener(|este, _, window, cx| {
                este.escapa(window, cx);
            }));
        div().h_flex().flex_none().px(px(12.)).pb(px(8.)).child(vuelve)
    }
}

impl Render for Contenido {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lista = |filas: Vec<AnyElement>| {
            div()
                .id("los-proveedores")
                .v_flex()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.corre)
                .gap(px(2.))
                .px(px(8.))
                .pb(px(10.))
                .children(filas)
        };
        let hay_puestos = !Claves::puestos(cx).is_empty();
        let caja = div()
            .id("contenido-claves")
            .v_flex()
            .min_h_0()
            // Las teclas las recibe la hoja, que se hace pasar por un cuadro de escribir: son las mismas.
            .track_focus(&self.foco)
            .key_context("Input")
            .capture_action(cx.listener(|este, _: &MoveUp, window, cx| este.mueve(true, window, cx)))
            .capture_action(cx.listener(|este, _: &MoveDown, window, cx| este.mueve(false, window, cx)))
            .capture_action(cx.listener(|este, _: &Enter, window, cx| este.intro(window, cx)));
        match self.sitio {
            Sitio::Puestos => {
                let filas = self.los_puestos(cx);
                caja.child(lista(filas))
            }
            Sitio::Anade => {
                let (filas, dicho) = (self.los_que_faltan(cx), self.como_va_el_catalogo(cx));
                let vuelta = hay_puestos.then(|| self.vuelta(t!("Los que tienes"), cx));
                caja.children(vuelta)
                    .child(div().flex_none().px(px(20.)).pb(px(10.)).child(Input::new(&self.busca).prefix(
                        Icon::new(IconName::Search).size(px(15.)).text_color(cx.t().lana_tenue()),
                    )))
                    .children(dicho)
                    .child(lista(filas))
            }
            Sitio::Otro => {
                let (vuelta, a_mano) = (self.vuelta(t!("Todos"), cx), self.a_mano(cx));
                caja.child(vuelta).child(div().id("a-mano").v_flex().min_h_0().overflow_y_scroll().child(a_mano))
            }
        }
    }
}
