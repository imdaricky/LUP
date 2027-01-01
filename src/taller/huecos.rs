// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La mesa por dentro: las columnas, la cabecera de cada hueco y lo que lleva.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{Icon, StyledExt as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::pestanas::boton_de_guardar;
use super::escritorios::Agranda;
use super::{Puesto, Taller, Vivo};
use crate::conversacion::LADO;
use crate::copias::Copias;
use crate::efectos::Crestas;
use crate::hilo::Estado;
use crate::ias::Ia;
use crate::idioma::t;
use crate::mesa::corre_hasta;
use crate::piezas::{asa, boton, nombre_de, ruta_corta};
use crate::tema::{ConTintes as _, esquina, titular};

/// Lo mínimo para que en una columna se pueda leer y escribir.
const COLUMNA: f32 = 300.;
/// Cuánto tapan la duna los huecos, para que se lea bien lo que llevan. El que se tiene delante, un poco más.
pub(super) const TAPA: f32 = 0.72;
const TAPA_DETRAS: f32 = 0.66;
/// Lo que la tapa un chat solo donde se junta con la lista. De ahí a la derecha se va cerrando.
pub(super) const JUNTO: f32 = 0.34;
/// La mitad de lo que se separan: ahí se ve la duna.
const HILERA: f32 = 7.;
/// Con eso, lo que lleva un panel empieza donde empiezan los escritorios de la barra.
const MARGEN: Pixels = px(HILERA);

impl Taller {
    /// Al lado de la lista se ve la noche sin nada encima: al empezar, o entre varios paneles.
    pub(super) fn empieza_la_noche(&self) -> bool {
        if self.mesa.tapada() {
            // Encima está el principio, o lo que se compara, que lleva su fondo.
            return self.comparando.is_none();
        }
        self.mesa.cuantos() != 1 || matches!(self.mesa.activo().map(|hueco| &hueco.cosa), Some(Puesto::Lanzador(_)))
    }

    pub(super) fn pinta_la_mesa(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.mesa.cuantos() == 1 || self.esta_agrandado() {
            // Uno solo, o el que se ha agrandado.
            let solo = self.mesa.cuantos() == 1;
            let Some(hueco) = self.mesa.activo().map(|hueco| (hueco.id, hueco.cosa.clone())) else {
                return Empty.into_any_element();
            };
            let dentro = self.hueco(hueco.0, &hueco.1, solo, cx);
            let caja = div().size_full();
            return if solo { caja } else { caja.px(MARGEN).pb(px(HILERA)) }.child(dentro).into_any_element();
        }
        self.corre_a_la_activa(window, cx);
        for columna in self.mesa.columnas() {
            self.altos.entry(columna.id).or_insert_with(|| {
                let altos = cx.new(|_| ResizableState::default());
                cx.observe(&altos, |_, _, cx| cx.notify()).detach();
                altos
            });
        }
        let columnas: Vec<AnyElement> = self
            .mesa
            .columnas()
            .iter()
            .map(|columna| {
                let huecos: Vec<AnyElement> =
                    columna.huecos.iter().map(|hueco| self.hueco(hueco.id, &hueco.cosa, false, cx)).collect();
                v_resizable(("columna", columna.id))
                    // El número de huecos va en la clave: al cambiar, se vuelven a repartir.
                    .with_state(&self.altos[&columna.id])
                    .with_handle_appearance(asa())
                    .children(huecos.into_iter().map(|hueco| resizable_panel().size_range(px(120.)..Pixels::MAX).child(hueco)))
                    .into_any_element()
            })
            .collect();
        let ancho = px(COLUMNA * columnas.len() as f32);
        let mesa = h_resizable("mesa")
            .with_state(&self.anchos[self.mesa.escritorio()])
            .with_handle_appearance(asa())
            .children(columnas.into_iter().map(|columna| resizable_panel().size_range(px(COLUMNA)..Pixels::MAX).child(columna)));
        div()
            .size_full()
            .px(MARGEN)
            .pb(px(HILERA))
            .child(
                div()
                    .id("mesa-entera")
                    .size_full()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.corre)
                    .child(div().size_full().min_w(ancho).child(mesa)),
            )
            .into_any_element()
    }

    /// Si la columna que se acaba de elegir ha quedado fuera, corre la mesa hasta ella. Con el ratón no hace
    /// falta (se ha tocado porque se veía) y movería el botón que se está pulsando.
    fn corre_a_la_activa(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.a_la_vista {
            return;
        }
        let ancho = self.corre.bounds().size.width;
        if ancho <= px(0.) {
            // Aún no se ha pintado ninguna vez y no se sabe cuánto mide.
            return cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        self.a_la_vista = false;
        let Some(activo) = self.mesa.activo().map(|hueco| hueco.id) else { return };
        let Some(cual) = self.columna_de_un_hueco(activo) else { return };
        let anchos = self.lo_que_miden(cx);
        let izquierda = anchos[..cual].iter().fold(px(0.), |suma, ancho| suma + *ancho);
        let ahora = self.corre.offset();
        let queda = corre_hasta(ahora.x.into(), ancho.into(), izquierda.into(), (izquierda + anchos[cual]).into());
        self.corre.set_offset(point(px(queda), ahora.y));
    }

    fn columna_de_un_hueco(&self, id: u64) -> Option<usize> {
        self.mesa.columnas().iter().position(|columna| columna.huecos.iter().any(|hueco| hueco.id == id))
    }

    /// El ancho de cada columna. Hasta que se pintan, el que les toca.
    fn lo_que_miden(&self, cx: &App) -> Vec<Pixels> {
        let cuantas = self.mesa.columnas().len();
        let medidas = self.anchos[self.mesa.escritorio()].read(cx).sizes();
        if medidas.len() == cuantas {
            return medidas.to_vec();
        }
        vec![px(COLUMNA).max(self.corre.bounds().size.width / cuantas as f32); cuantas]
    }

    fn hueco(&self, id: u64, puesto: &Puesto, solo: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let activo = self.mesa.activo().is_some_and(|hueco| hueco.id == id);
        let dentro = match puesto {
            Puesto::Lanzador(lanzador) => lanzador.clone().into_any_element(),
            Puesto::Archivos(pestanas, _) => pestanas.activa().clone().into_any_element(),
            Puesto::Cambios(_, cambios) => cambios.clone().into_any_element(),
            Puesto::Esquema(_, esquema) => esquema.clone().into_any_element(),
            Puesto::Clase(panel) => panel.clone().into_any_element(),
            Puesto::Hilo(hilo) => match self.vivos.get(hilo) {
                Some(Vivo::Charla(charla)) => {
                    charla.update(cx, |charla, cx| charla.esta_delante(activo, cx));
                    charla.clone().into_any_element()
                },
                Some(Vivo::Terminal { ventana, .. }) => {
                    let acabado = ventana.read(cx).acabado;
                    div()
                        .v_flex()
                        .size_full()
                        .child(div().flex_1().min_h_0().child(ventana.clone()))
                        .when(acabado, |caja| caja.child(self.terminal_cerrado(*hilo, cx)))
                        .into_any_element()
                }
                None => Empty.into_any_element(),
            },
        };
        let arriba = match puesto {
            Puesto::Lanzador(_) if solo => None,
            Puesto::Archivos(pestanas, tira) if pestanas.varias() => {
                Some(self.fila_de_pestanas(id, pestanas, tira, activo && !solo, cx))
            }
            _ => Some(self.cabecera(id, puesto, activo, solo, cx).into_any_element()),
        };
        let caja = div()
            .id(("hueco", id))
            .v_flex()
            .size_full()
            .capture_any_mouse_down(cx.listener(move |este, _, window, cx| este.activa_hueco(id, window, cx)));
        let lleva = div().v_flex().flex_1().min_h_0().children(arriba).child(div().flex_1().min_h_0().child(dentro));
        if solo {
            let lleva = match puesto {
                // Al empezar, la noche se ve entera; con un chat, se va cerrando desde la lista.
                Puesto::Lanzador(_) => lleva.bg(t.nada()),
                _ => lleva.bg(linear_gradient(
                    90.,
                    linear_color_stop(t.fondo(if self.memoria.lateral { JUNTO } else { TAPA }), 0.),
                    linear_color_stop(t.fondo(TAPA), 0.2),
                )),
            };
            return caja.child(lleva).into_any_element();
        }
        // Su borde de arriba es la cresta de una duna, que avanza mientras trabaja.
        let fondo = t.fondo(if activo { TAPA } else { TAPA_DETRAS });
        let trabaja = matches!(puesto, Puesto::Hilo(hilo) if self.estado(*hilo, cx) == Estado::Trabaja);
        caja.p(px(HILERA))
            .pt_0()
            .child(Crestas::borde(&self.crestas, id, trabaja, activo, fondo, cx))
            .child(lleva.bg(fondo).rounded_b(esquina(14.)).overflow_hidden())
            .into_any_element()
    }

    fn cabecera(&self, id: u64, puesto: &Puesto, activo: bool, solo: bool, cx: &mut Context<Self>) -> impl IntoElement {
        const RENGLON: Rems = rems(1.6);
        let t = cx.t();
        // Lo que acompaña al título se quita si no caben los dos. Lo que hay que saber, no.
        let (titulo, de_mas, importa) = match puesto {
            Puesto::Lanzador(_) => (t!("Hilo nuevo").to_string(), None, None),
            Puesto::Archivos(pestanas, _) => {
                let archivo = pestanas.activa().read(cx);
                let ruta = &archivo.ruta;
                let copia = Copias::de(ruta, cx);
                let desde = copia.map(|copia| copia.carpeta()).or_else(|| self.memoria.proyecto.clone());
                let corta = desde.map(|desde| ruta_corta(&ruta.to_string_lossy(), &desde));
                let corta = corta.unwrap_or_else(|| ruta.display().to_string());
                let carpeta = corta.rsplit_once(['\\', '/']).map(|(carpeta, _)| carpeta.replace('\\', "/"));
                // Se llama igual que el de verdad: que no se confundan.
                let carpeta = copia.map(|copia| t!("en la copia de {}", copia.de)).or(carpeta);
                let sin_guardar = archivo.sin_guardar.then(|| (t!("Sin guardar").to_string(), t.lana_tenue()));
                let carpeta = carpeta.filter(|_| sin_guardar.is_none());
                (nombre_de(ruta), carpeta, sin_guardar)
            }
            Puesto::Cambios(proyecto, _) => (t!("Cambios").to_string(), Some(nombre_de(proyecto)), None),
            Puesto::Esquema(hilo, _) => (t!("Esquema").to_string(), Some(self.titulo(*hilo, cx)), None),
            Puesto::Clase(_) => (t!("Clase").to_string(), None, None),
            Puesto::Hilo(hilo) => {
                let estado = self.estado(*hilo, cx);
                let ia = self.guardado(*hilo).map_or(Ia::Terminal, |hilo| hilo.ia);
                let palabra = Some(self.palabra(*hilo, cx)).filter(|palabra| !palabra.is_empty());
                let titulo = self.titulo(*hilo, cx);
                let copia = self.guardado(*hilo).and_then(|hilo| Copias::de(&hilo.proyecto, cx));
                let en_copia = copia.map(|copia| match ia {
                    Ia::Terminal => t!("en la copia de {}{}", copia.de, copia.con_su_puerto()),
                    _ => t!("en su copia{}", copia.con_su_puerto()),
                });
                let ya_se_dice = palabra.is_some() || titulo.contains(ia.nombre());
                let nombre = (!ya_se_dice).then(|| ia.nombre().to_string());
                let partes: Vec<String> = [nombre, self.cual_es(*hilo, cx), en_copia].into_iter().flatten().collect();
                let con_quien = (!partes.is_empty()).then(|| partes.join(", "));
                (titulo, con_quien, palabra.map(|palabra| (palabra, estado.color(&t))))
            }
        };
        // Que trabaja en una copia hay que verlo: si hay sitio, antes se corta el título.
        let ancha = || self.esta_agrandado() || self.columna_de_un_hueco(id).is_some_and(|cual| self.lo_que_miden(cx)[cual] >= px(560.));
        let suyo = if let Puesto::Hilo(hilo) = puesto { self.guardado(*hilo) } else { None };
        let en_copia = suyo.is_some_and(|hilo| Copias::de(&hilo.proyecto, cx).is_some());
        let (de_mas, que_se_vea) = if en_copia && ancha() { (None, de_mas) } else { (de_mas, None) };
        // Con un chat solo y la lista a la vista, ya se lee dos veces: en la lista y en lo primero que pediste.
        let ya_se_lee = solo && self.memoria.lateral && matches!(puesto, Puesto::Hilo(_)) && suyo.is_some_and(|hilo| hilo.ia.conversa());
        let (de_mas, importa) = if ya_se_lee { (None, None) } else { (de_mas, importa) };
        let archivos = if let Puesto::Archivos(pestanas, _) = puesto { Some(pestanas) } else { None };
        let de_paso = archivos.filter(|pestanas| pestanas.todas()[0].de_paso).map(|pestanas| pestanas.activa().clone());
        let varios = self.mesa.cuantos() > 1;
        let cabecera = div()
            .id(("cabecera", id))
            .group("cabecera")
            .relative()
            .h_flex()
            .flex_none()
            .h(px(42.))
            .pl(LADO)
            .pr_4()
            .gap_2()
            .on_aux_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                if clic.is_middle_click() {
                    este.cierra_hueco(id, window, cx);
                }
            }))
            .on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                if clic.click_count() < 2 {
                    este.pulsada = Some(id);
                } else if este.pulsada == Some(id) {
                    match &de_paso {
                        Some(archivo) => {
                            este.se_queda(archivo);
                            este.guarda(cx);
                        }
                        None => este.al_agrandar(&Agranda, window, cx),
                    }
                }
            }))
            .child(
                // Lo que no cabe salta al renglón de abajo, que no se ve.
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .content_start()
                    .gap_x_3()
                    .min_w_0()
                    .h(RENGLON)
                    .line_height(RENGLON)
                    .overflow_hidden()
                    .when(!ya_se_lee, |letrero| {
                        letrero.child(
                            div()
                                .max_w_full()
                                .truncate()
                                .when(archivos.is_some_and(|pestanas| pestanas.todas()[0].de_paso), |titulo| titulo.italic())
                                .font_family(titular())
                                .text_size(rems(1.12))
                                .text_color(if activo { t.lana() } else { t.lana_media() })
                                .child(titulo),
                        )
                    })
                    .children(de_mas.map(|texto| {
                        div().max_w_full().truncate().text_sm().text_color(t.lana_tenue()).child(texto)
                    })),
            )
            .children(que_se_vea.map(|texto| div().flex_none().text_sm().text_color(t.lana_tenue()).child(texto)))
            .children(importa.map(|(texto, color)| div().flex_none().text_sm().text_color(color).child(texto)))
            .child(div().flex_1());
        // Lo que se pulsa aquí no llega a la cabecera: con dos clics seguidos se agrandaría el panel.
        let mandos = div()
            .id(("mandos", id))
            .h_flex()
            .flex_none()
            .gap_2()
            .on_click(|_, _, cx| cx.stop_propagation())
            .children(archivos.and_then(|pestanas| boton_de_guardar(id, pestanas.activa(), cx)))
            .children(self.si_se_apunta(id, puesto, cx))
            .when_some(if let Puesto::Hilo(hilo) = puesto { Some(*hilo) } else { None }, |fila, hilo| {
                let este = cx.entity().downgrade();
                let copia = self.guardado(hilo).and_then(|hilo| Self::copia_de(hilo, cx)).cloned();
                let conmutador = self.conmutador(id, hilo, cx);
                fila.children(conmutador)
                    .children(copia.map(|copia| {
                    let varias = Copias::del_encargo(copia.encargo, cx).len() > 1;
                    Button::new(("copia", id))
                        .ghost()
                        .xsmall()
                        .child(div().text_sm().text_color(t.lana_media()).child(if varias { t!("Comparar") } else { t!("Ver su copia") }))
                        .accessibility_label(if varias { t!("Comparar") } else { t!("Ver su copia") })
                        .tooltip(if varias {
                            t!("Ver juntas las copias del proyecto y quedarte con una")
                        } else {
                            t!("Ver lo que ha cambiado en su copia y quedarte con ello")
                        })
                        .on_click(cx.listener(move |este, _, window, cx| {
                            este.compara(copia.encargo, Some(&copia.raiz), window, cx);
                        }))
                }))
                .child(
                    boton(("mas", id), IconName::Ellipsis, t!("Más cosas de este hilo")).dropdown_menu_with_anchor(
                        Anchor::TopRight,
                        move |menu, _, cx| Self::menu_de_un_hilo(menu, este.clone(), hilo, cx),
                    ),
                )
            })
            .when(varios, |fila| {
                let (icono, nombre) = match self.esta_agrandado() {
                    true => (IconName::Minimize2, t!("Volver a verlos todos (Alt F)")),
                    false => (IconName::Maximize2, t!("Agrandar este panel (Alt F)")),
                };
                fila.child(boton(("agranda", id), icono, nombre).on_click(cx.listener(move |este, _, window, cx| {
                    este.activa_hueco(id, window, cx);
                    este.al_agrandar(&Agranda, window, cx);
                })))
            })
            .child(
                boton(("cierra", id), IconName::X, t!("Cerrar este panel (Ctrl W)"))
                    // Con dos seguidos, el segundo caería en el panel que se haya puesto en su sitio.
                    .on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                        if clic.click_count() < 2 {
                            este.pulsada = None;
                            este.cierra_hueco(id, window, cx);
                        }
                    })),
            );
        cabecera.child(mandos)
    }

    /// Lo que se puede hacer con un hilo, igual desde su cabecera que desde la lista.
    pub(super) fn menu_de_un_hilo(menu: PopupMenu, este: WeakEntity<Self>, id: u64, cx: &App) -> PopupMenu {
        let Some(taller) = este.upgrade() else { return menu };
        let en_la_mesa = taller.read(cx).hueco_de(id).is_some();
        let haz = move |nombre: &'static str, icono: IconName, que: fn(&mut Self, u64, &mut Window, &mut Context<Self>)| {
            let este = este.clone();
            PopupMenuItem::new(nombre).icon(Icon::new(icono)).on_click(move |_, window, cx| {
                este.update(cx, |este, cx| que(este, id, window, cx)).ok();
            })
        };
        let menu = if en_la_mesa {
            menu.item(haz(t!("Mover a la izquierda"), IconName::ArrowLeft, |este, id, window, cx| este.mueve_hilo(id, false, window, cx)))
                .item(haz(t!("Mover a la derecha"), IconName::ArrowRight, |este, id, window, cx| este.mueve_hilo(id, true, window, cx)))
        } else {
            menu.item(haz(t!("Abrir al lado"), IconName::Columns2, |este, id, window, cx| este.abre_hilo(id, true, window, cx)))
        };
        menu.item(haz(t!("Cambiar el nombre"), IconName::PencilLine, |este, id, window, cx| este.empieza_a_renombrar(id, window, cx)))
            .separator()
            .item(haz(t!("Quitar de la lista"), IconName::Trash, |este, id, window, cx| este.quita_hilo(id, window, cx)).danger())
    }

    fn mueve_hilo(&mut self, id: u64, a_la_derecha: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(hueco) = self.hueco_de(id) {
            self.enfoca(hueco, window, cx);
            self.al_mover(a_la_derecha, cx);
        }
    }

    fn terminal_cerrado(&self, id: u64, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        div()
            .h_flex()
            .flex_none()
            .gap_2()
            .px_4()
            .h(px(48.))
            .bg(t.realce())
            .child(div().flex_1().text_sm().text_color(t.lana_media()).child(t!("Este terminal se ha cerrado.")))
            .child(Button::new(("fuera", id)).small().ghost().label(t!("Quitarlo")).on_click(
                cx.listener(move |este, _, window, cx| este.quita_hilo(id, window, cx)),
            ))
            .child(Button::new(("otra-vez", id)).primary().small().label(t!("Abrirlo otra vez")).on_click(cx.listener(
                move |este, _, window, cx| {
                    este.vivos.remove(&id);
                    if este.despierta(id, window, cx)
                        && let Some(hueco) = este.hueco_de(id)
                    {
                        este.enfoca(hueco, window, cx);
                    }
                },
            )))
    }
}

