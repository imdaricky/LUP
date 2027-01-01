// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La barra de la izquierda: los hilos de cada carpeta, o los archivos de la que se mira.

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonRounded, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::huecos::JUNTO;
use super::{BuscaEnTodos, Puesto, Taller, Vista, Vivo};
use crate::copias::{Copia, Copias};
use crate::disco::Clase;
use crate::discord::Discord;
use crate::guardado::{HiloGuardado, Tema};
use crate::efectos::{Marca, Regla};
use crate::hilo::Estado;
use crate::gasto;
use crate::ias::Ia;
use crate::idioma::{en_ingles, Idioma, t};
use crate::paleta::{Cosa, Dibujo, Eleccion, Grupo, Mando};
use crate::piezas::{Pulsable as _, boton, hace, nombre_de};
use crate::selector::colgador;
use crate::tema::{ConTintes as _, Tintes};

/// Los hilos que se ven de cada carpeta antes de pedir más.
const DE_ENTRADA: usize = 9;
/// Lo que mide un renglón, y dónde empieza su letra: antes va la marca.
const RENGLON: f32 = 38.;
pub(super) const SANGRIA: f32 = 52.;
/// Los números de los renglones de arriba en la regla: los de los hilos no llegan tan lejos.
const FIJOS: u64 = u64::MAX - 8;
const EL_RENGLON: &str = "renglon";

fn puesta(si: bool) -> Marca {
    Marca { sale: f32::from(si), estado: Estado::Quieta }
}

/// Lo que dice un renglón. El de lo que se tiene delante va en blanco y un poco más adentro.
fn rotulo(texto: impl Into<SharedString>, puesto: bool, t: &Tintes) -> Div {
    let (blanco, media) = (t.lana(), t.lana_media());
    div()
        .min_w_0()
        .truncate()
        .text_color(if puesto { blanco } else { media })
        .when(puesto, |letra| letra.pl(px(9.)).font_weight(FontWeight::MEDIUM))
        .group_hover(EL_RENGLON, move |letra| letra.text_color(blanco))
        .child(texto.into())
}

/// Un renglón entero que es un botón: se llega a él también con el tabulador.
fn al_ancho(nombre: &'static str) -> Button {
    Button::new(nombre).text().rounded(ButtonRounded::None).absolute().inset_0().size_full().accessibility_label(nombre)
}

fn dentro() -> Div {
    div().h_flex().size_full().pl(px(SANGRIA)).pr_3().gap_3().text_base()
}

/// Con qué teclas se hace: sale al acercarse.
fn tecla(texto: &'static str, t: &Tintes) -> Div {
    div().text_xs().text_color(t.lana_tenue()).invisible().group_hover(EL_RENGLON, |tecla| tecla.visible()).child(texto)
}

impl Taller {
    pub(super) fn lateral(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let (vista, con_carpeta) = (self.vista, self.memoria.proyecto.is_some());
        let pasa_a = |nombre: &'static str, ix: u64, esa: Vista, cx: &mut Context<Self>| {
            let boton = al_ancho(nombre).child(dentro().child(rotulo(nombre, vista == esa, &t)));
            self.renglon(("fijo", ix), FIJOS + ix, puesta(vista == esa), cx)
                .child(boton.on_click(cx.listener(move |este, _, window, cx| {
                    // Pulsar la que ya está vuelve a los hilos.
                    let esa = if este.vista == esa { Vista::Hilos } else { esa };
                    if esa == Vista::Buscar {
                        return este.al_buscar_en_todos(&BuscaEnTodos, window, cx);
                    }
                    este.vista = esa;
                    este.suelta_la_lista(window, cx);
                    cx.notify();
                })))
        };
        let primero = if vista == Vista::Hilos {
            let boton = al_ancho(t!("Hilo nuevo")).child(dentro().child(rotulo(t!("Hilo nuevo"), false, &t)).child(tecla(t!("Ctrl N"), &t)));
            self.renglon("nuevo", FIJOS, puesta(false), cx)
                .child(boton.on_click(cx.listener(|este, _, window, cx| este.hilo_nuevo(window, cx))))
        } else {
            pasa_a(t!("Hilos"), 0, Vista::Hilos, cx)
        };
        let crea = |id: &'static str, icono: IconName, clase: Clase, cx: &mut Context<Self>| {
            boton(id, icono, id).on_click(cx.listener(move |este, _, window, cx| este.crea_aqui(clase, window, cx)))
        };
        let archivos = pasa_a(t!("Archivos"), 2, Vista::Archivos, cx).when(vista == Vista::Archivos && con_carpeta, |fila| {
            // Van encima del renglón, que también se pulsa: lo de debajo no se entera.
            fila.child(div().flex_1()).child(
                div()
                    .h_flex()
                    .gap_3()
                    .occlude()
                    .child(crea(t!("Archivo nuevo"), IconName::FilePlus, Clase::Archivo, cx))
                    .child(crea(t!("Carpeta nueva"), IconName::FolderPlus, Clase::Carpeta, cx)),
            )
        });
        let (regla, deja) = (self.regla.clone(), self.regla.clone());
        // Acaba como empieza lo de al lado, para que entre los dos no se vea una raya.
        let junto = if self.empieza_la_noche() { 0. } else { JUNTO };
        div()
            .id("lateral")
            .v_flex()
            .size_full()
            .bg(linear_gradient(90., linear_color_stop(t.fondo(0.50), 0.), linear_color_stop(t.fondo(junto), 1.)))
            .on_mouse_move(move |raton: &MouseMoveEvent, _, cx| {
                regla.update(cx, |regla, cx| regla.raton(Some(raton.position.y.into()), cx));
            })
            .on_hover(move |dentro, _, cx| {
                if !dentro {
                    deja.update(cx, |regla, cx| regla.raton(None, cx));
                }
            })
            .child(div().v_flex().flex_none().pt(px(14.)).pb_1().child(primero).child(pasa_a(t!("Buscar"), 1, Vista::Buscar, cx)).child(archivos))
            .child(match vista {
                Vista::Hilos => self.lista_de_hilos(cx).into_any_element(),
                Vista::Archivos => self.lista_de_archivos(cx).into_any_element(),
                Vista::Buscar => div()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .children(self.de_que_copia(cx))
                    .children(self.rastreo.as_ref().map(|(rastreo, _)| rastreo.clone()))
                    .into_any_element(),
            })
            .children(self.la_oferta(cx).filter(|_| vista == Vista::Hilos))
            .child(self.pie_del_lateral(cx))
    }

    /// Un renglón con su marca en el borde de la ventana. `marca` es su número en la regla.
    fn renglon(&self, id: impl Into<ElementId>, marca: u64, como: Marca, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(id)
            .relative()
            .h_flex()
            .flex_none()
            .w_full()
            .h(px(RENGLON))
            .pl(px(SANGRIA))
            .pr_3()
            .gap_3()
            .cursor_pointer()
            .group(EL_RENGLON)
            .child(Regla::marca(&self.regla, marca, como, cx))
    }

    // -----------------------------------------------------------------------------------------
    // Los hilos

    fn lista_de_hilos(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let vacia = self.memoria.proyectos.is_empty();
        div()
            .id("hilos")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pb_4()
            .when(vacia, |lista| {
                lista.child(
                    div()
                        .pl(px(SANGRIA))
                        .pr_4()
                        .pt_3()
                        .text_sm()
                        .text_color(t.lana_tenue())
                        .child(t!("Aquí se quedan tus conversaciones, ordenadas por carpeta.")),
                )
            })
            .children(self.memoria.proyectos.iter().map(|proyecto| self.carpeta(proyecto, cx)))
    }

    fn carpeta(&self, proyecto: &Path, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let ruta: PathBuf = proyecto.to_path_buf();
        let plegado = self.plegados.contains(proyecto);
        let suyo = |hilo: &&HiloGuardado| Copias::proyecto_de(&hilo.proyecto, cx) == proyecto;
        let mut hilos: Vec<&HiloGuardado> = self.memoria.hilos.iter().filter(suyo).collect();
        hilos.sort_by_key(|hilo| std::cmp::Reverse((hilo.cuando, hilo.id)));
        let total = hilos.len();
        if !self.enteros.contains(proyecto) {
            hilos.truncate(DE_ENTRADA);
        }
        let sobran = total - hilos.len();
        let filas: Vec<AnyElement> =
            if plegado { vec![] } else { hilos.into_iter().map(|hilo| self.renglon_de_hilo(hilo, cx)).collect() };
        let clave = SharedString::from(ruta.to_string_lossy().into_owned());
        let este = cx.entity().downgrade();
        div()
            .v_flex()
            .pt_3()
            .child(
                div()
                    .id(clave.clone())
                    .group("carpeta")
                    .h_flex()
                    .gap_1()
                    .h(px(32.))
                    .pl(px(SANGRIA))
                    .pr_3()
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(t.lana_tenue())
                            .group_hover("carpeta", |nombre| nombre.text_color(t.lana()))
                            .child(nombre_de(proyecto)),
                    )
                    .when(plegado && total > 0, |fila| {
                        fila.child(div().text_xs().text_color(t.lana_tenue()).child(total.to_string()))
                    })
                    .child(
                        div().h_flex().invisible().group_hover("carpeta", |b| b.visible()).child(
                            boton(SharedString::from(format!("en-{clave}")), IconName::Plus, t!("Hilo nuevo en esta carpeta"))
                                .xsmall()
                                .on_click(cx.listener({
                                    let ruta = ruta.clone();
                                    move |este, _, window, cx| {
                                        cx.stop_propagation();
                                        este.pasa_a_proyecto(ruta.clone(), window, cx);
                                        este.hilo_nuevo(window, cx);
                                    }
                                })),
                        ),
                    )
                    .child(
                        div().when(!plegado, |cabo| cabo.invisible().group_hover("carpeta", |cabo| cabo.visible())).child(
                            Icon::new(if plegado { IconName::ChevronRight } else { IconName::ChevronDown })
                                .xsmall()
                                .text_color(t.lana_tenue()),
                        ),
                    )
                    .on_click(cx.listener({
                        let ruta = ruta.clone();
                        move |este, _, _, cx| {
                            if !este.plegados.remove(&ruta) {
                                este.plegados.insert(ruta.clone());
                            }
                            cx.notify();
                        }
                    }))
                    .context_menu({
                        let ruta = ruta.clone();
                        move |menu, _, _| {
                            let (este, otra, ruta, donde) = (este.clone(), este.clone(), ruta.clone(), ruta.clone());
                            menu.item(PopupMenuItem::new(t!("Trabajar aquí")).icon(Icon::new(IconName::FolderOpen)).on_click(
                                move |_, window, cx| {
                                    este.update(cx, |este, cx| este.pasa_a_proyecto(ruta.clone(), window, cx)).ok();
                                },
                            ))
                            .item(PopupMenuItem::new(t!("Quitar de la lista")).icon(Icon::new(IconName::Trash)).danger().on_click(
                                move |_, window, cx| {
                                    otra.update(cx, |este, cx| este.pregunta_por_la_carpeta(donde.clone(), window, cx)).ok();
                                },
                            ))
                        }
                    }),
            )
            .children(filas)
            .when(!plegado && total == 0, |caja| {
                caja.child(div().pl(px(SANGRIA)).py_1().text_sm().text_color(t.lana_tenue()).child(t!("Sin hilos todavía")))
            })
            .when(!plegado && sobran > 0, |caja| {
                caja.child(
                    div()
                        .id(SharedString::from(format!("mas-{clave}")))
                        .pulsable(t!("Ver {sobran} más"))
                        .h_flex()
                        .h(px(32.))
                        .pl(px(SANGRIA))
                        .text_sm()
                        .text_color(t.lana_tenue())
                        .cursor_pointer()
                        .hover(|mas| mas.text_color(t.lana()))
                        .child(t!("Ver {sobran} más"))
                        .on_click(cx.listener(move |este, _, _, cx| {
                            este.enteros.insert(ruta.clone());
                            cx.notify();
                        })),
                )
            })
    }

    fn pregunta_por_la_carpeta(&mut self, proyecto: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let este = cx.entity().downgrade();
        let (hilos, terminales) = self.a_medias(|hilo| Copias::proyecto_de(&hilo.proyecto, cx) == proyecto, cx);
        let mut detalle = t!("Se van sus hilos de aquí. La carpeta y sus archivos no se tocan.").to_string();
        if Copias::todas(cx).iter().any(|copia| copia.proyecto == proyecto) {
            detalle.push_str(t!(" Las copias que tenga se quedan en el disco: las encuentras con Ctrl K."));
        }
        if let Some(corta) = super::que_se_corta(&hilos, &[], 0, &terminales) {
            detalle = format!("{detalle}\n{corta}");
        }
        super::pregunta(
            t!("Quitar «{}» de la lista", nombre_de(&proyecto)),
            detalle,
            t!("Quitarla"),
            window,
            cx,
            move |window, cx| {
                este.update(cx, |este, cx| este.olvida_proyecto(&proyecto, window, cx)).ok();
            },
        );
    }

    fn renglon_de_hilo(&self, hilo: &HiloGuardado, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let id = hilo.id;
        let estado = self.estado(id, cx);
        let color = estado.color(&t);
        let activo = self.mesa.delante().is_some_and(|hueco| Some(hueco.id) == self.hueco_de(id));
        let a_la_vista = !self.mesa.tapada()
            && self.mesa.busca_aqui(|puesto| matches!(puesto, Puesto::Hilo(otro) if *otro == id)).is_some();
        if let Some((cual, entrada, _)) = &self.renombra
            && *cual == id
        {
            return div().pl(px(SANGRIA - 10.)).pr_3().py_1().child(Input::new(entrada).small()).into_any_element();
        }
        let titulo = self.titulo(id, cx);
        let palabra = self.palabra(id, cx);
        let cuando = if hilo.ia == Ia::Terminal { String::new() } else { hace(hilo.cuando) };
        let con_quien = if hilo.ia == Ia::Terminal { "PowerShell" } else { hilo.ia.nombre() };
        let en_copia = Copias::de(&hilo.proyecto, cx).map(|copia| match copia.de.starts_with(con_quien) {
            true => t!(", en su copia{}", copia.con_su_puerto()),
            false => t!(", en la copia de {}{}", copia.de, copia.con_su_puerto()),
        });
        let con_quien = format!("{con_quien}{}", en_copia.unwrap_or_default());
        let resumen = match self.vivos.get(&id) {
            Some(Vivo::Charla(charla)) => charla.read(cx).resumen(),
            _ => String::new(),
        };
        let este = cx.entity().downgrade();
        let sale = if activo { 1. } else if a_la_vista { 0.42 } else { 0. };
        // Que trabaja se ve en la marca; lo demás, también escrito.
        let se_dice = estado.te_llama() || (estado == Estado::Trabaja && cx.reduce_motion());
        let detras = if se_dice && !palabra.is_empty() {
            Some((palabra.clone(), color))
        } else if activo && !cuando.is_empty() {
            Some((cuando.clone(), t.lana_tenue()))
        } else {
            None
        };
        self.renglon(("hilo", id), id, Marca { sale, estado }, cx)
            .pulsable(if palabra.is_empty() { titulo.clone() } else { format!("{titulo}. {palabra}") })
            .child(rotulo(titulo.clone(), activo, &t).when(a_la_vista || estado.te_llama(), |letra| letra.text_color(t.lana())))
            .children(detras.map(|(texto, color)| div().flex_none().max_w(px(96.)).truncate().text_xs().text_color(color).child(texto)))
            .tooltip(move |window, cx| {
                let cuando = if cuando.is_empty() { String::new() } else { format!(". {cuando}") };
                let mut dicho = format!("{titulo}\n{con_quien}{cuando}");
                for mas in [&palabra, &resumen].into_iter().filter(|mas| !mas.is_empty()) {
                    if !dicho.ends_with(mas.as_str()) {
                        dicho = format!("{dicho}\n{mas}");
                    }
                }
                Tooltip::new(dicho).build(window, cx)
            })
            .on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                este.abre_hilo(id, clic.modifiers().control, window, cx);
            }))
            .on_aux_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                if clic.is_middle_click() {
                    este.abre_hilo(id, true, window, cx);
                }
            }))
            .context_menu(move |menu, _, cx| Self::menu_de_un_hilo(menu, este.clone(), id, cx))
            .into_any_element()
    }

    pub(super) fn empieza_a_renombrar(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.memoria.lateral = true;
        self.vista = Vista::Hilos;
        let titulo = self.titulo(id, cx);
        let entrada = cx.new(|cx| InputState::new(window, cx).default_value(titulo));
        entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
        let oye = cx.subscribe_in(&entrada, window, move |este, entrada, suceso: &InputEvent, window, cx| {
            if !matches!(suceso, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                return;
            }
            let nuevo = entrada.read(cx).value().trim().to_string();
            if este.renombra.take().is_some() && !nuevo.is_empty() {
                este.renombrado(id, nuevo, cx);
            }
            if matches!(suceso, InputEvent::PressEnter { .. }) {
                este.vuelve(window, cx);
            }
            cx.notify();
        });
        self.renombra = Some((id, entrada, oye));
        cx.notify();
    }

    fn renombrado(&mut self, id: u64, titulo: String, cx: &mut Context<Self>) {
        if titulo == self.titulo(id, cx) {
            return;
        }
        if let Some(hilo) = self.guardado_mut(id) {
            hilo.titulo = titulo.clone();
            hilo.titulo_a_mano = true;
        }
        if let Some(Vivo::Charla(charla)) = self.vivos.get(&id) {
            charla.clone().update(cx, |charla, cx| {
                charla.hilo.titulo = titulo;
                charla.hilo.titulo_a_mano = true;
                cx.notify();
            });
        }
        self.guarda(cx);
    }

    /// Si se mira una copia del proyecto, de quién es.
    pub(super) fn de_que_copia(&self, cx: &App) -> Option<Div> {
        let copia = self.en_copia.as_ref()?;
        let dicho = t!("Los de la copia de {}", copia.de);
        Some(div().flex_none().pl(px(SANGRIA)).pr_3().pb_2().text_sm().text_color(cx.t().lana_tenue()).child(dicho))
    }

    // -----------------------------------------------------------------------------------------
    // El pie: lo gastado del plan y los ajustes

    fn pie_del_lateral(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let este = cx.entity().downgrade();
        let (tema, idioma, en_discord) = (self.memoria.tema, self.memoria.idioma, self.memoria.discord);
        div()
            .v_flex()
            .flex_none()
            .pb_2()
            .child(self.lo_gastado(cx))
            .child(
                self.renglon("fila-de-ajustes", FIJOS + 3, puesta(false), cx).child(
                Button::new("ajustes")
                    .ghost()
                    .small()
                    .ml(px(-8.))
                    .accessibility_label(t!("Ajustes"))
                    .child(div().text_base().text_color(t.lana_media()).child(t!("Ajustes")))
                    .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, window, cx| {
                    let (ias, ayuda) = (este.clone(), este.clone());
                    let (sistema, movil) = (este.clone(), este.clone());
                    let (largos, memoria) = (este.clone(), este.clone());
                    let menu = menu
                        .item(PopupMenuItem::new(t!("Agentes")).icon(Icon::new(IconName::Bot)).on_click(move |_, window, cx| {
                            ias.update(cx, |este, cx| este.abre_tus_ias(None, None, window, cx)).ok();
                        }))
                        .item(PopupMenuItem::new(t!("El lobo te ayuda")).icon(Icon::new(IconName::Sparkles)).on_click(
                            move |_, window, cx| {
                                ayuda.update(cx, |este, cx| este.abre_la_ayuda(window, cx)).ok();
                            },
                        ))
                        .item(PopupMenuItem::new(t!("Chats largos")).icon(Icon::new(IconName::FoldVertical)).on_click(
                            move |_, window, cx| {
                                largos.update(cx, |este, cx| este.abre_los_largos(window, cx)).ok();
                            },
                        ))
                        .item(PopupMenuItem::new(t!("Memoria del proyecto")).icon(Icon::new(IconName::Brain)).on_click(
                            move |_, window, cx| {
                                memoria.update(cx, |este, cx| este.abre_la_memoria(String::new(), window, cx)).ok();
                            },
                        ))
                        .item(PopupMenuItem::new(t!("Tu sistema")).icon(Icon::new(IconName::SlidersHorizontal)).on_click(
                            move |_, window, cx| {
                                sistema.update(cx, |este, cx| este.abre_tu_sistema(window, cx)).ok();
                            },
                        ))
                        .item(PopupMenuItem::new(t!("Lup en el móvil")).icon(Icon::new(IconName::Smartphone)).on_click(
                            move |_, window, cx| {
                                movil.update(cx, |este, cx| este.abre_el_movil(window, cx)).ok();
                            },
                        ));
                    let menu = super::sin_ti::en_el_menu(menu, window, cx).separator();
                    let menu = Tema::los_que_hay().into_iter().fold(menu, |menu, cual| {
                        let este = este.clone();
                        menu.item(PopupMenuItem::new(cual.nombre()).checked(tema == cual).on_click(move |_, window, cx| {
                            este.update(cx, |este, cx| este.cambia_tema(cual, window, cx)).ok();
                        }))
                    });
                    let menu = Idioma::TODOS.into_iter().fold(menu.separator().label(t!("Idioma")), |menu, cual| {
                        let este = este.clone();
                        menu.item(PopupMenuItem::new(cual.nombre()).checked(idioma == cual).on_click(move |_, _, cx| {
                            este.update(cx, |este, cx| este.cambia_idioma(cual, cx)).ok();
                        }))
                    });
                    let letra = este.clone();
                    let menu = menu.separator().item(
                        PopupMenuItem::new(t!("Tamaño de la letra")).icon(Icon::new(IconName::ALargeSmall)).on_click(move |_, window, cx| {
                            letra.update(cx, |este, cx| este.abre_la_letra(window, cx)).ok();
                        }),
                    );
                    let este = este.clone();
                    menu.when(Discord::se_puede(), |menu| {
                        menu.separator().item(PopupMenuItem::new(t!("Que se vea en Discord")).checked(en_discord).on_click(
                            move |_, _, cx| {
                                este.update(cx, |este, cx| este.cambia_discord(cx)).ok();
                            },
                        ))
                    })
                })),
            )
    }

    /// Una línea por IA. Al tocarlas sale el detalle.
    fn lo_gastado(&self, cx: &mut Context<Self>) -> Div {
        let (gastos, abiertos) = (self.gastos(), self.los_abiertos(cx).len());
        if gastos.is_empty() && abiertos == 0 {
            return div();
        }
        let t = cx.t();
        let percha = self.gasto.as_ref().map(|(detalle, _)| detalle.read(cx).percha());
        let lineas = div()
            .id("lo-gastado")
            .pulsable(if gastos.is_empty() { t!("Lo que ocupan los chats abiertos") } else { t!("Lo que llevas gastado de tu plan") })
            .v_flex()
            .pl(px(SANGRIA))
            .pr_4()
            .py_1()
            .cursor_pointer()
            .when(percha.is_some(), |lineas| lineas.bg(t.roce().opacity(0.6)))
            .hover(|lineas| lineas.bg(t.roce().opacity(0.6)))
            .children(gastos.iter().filter_map(|gasto| gasto::linea(gasto, cx)))
            .children(gastos.is_empty().then(|| gasto::ocupan::linea(abiertos, cx)))
            .on_click(cx.listener(|este, _, window, cx| este.abre_el_gasto(window, cx)));
        colgador(percha, lineas).w_full().min_w_0()
    }

    fn gastos(&self) -> Vec<gasto::Gasto> {
        let suyos = |ia: &Ia| Some((*ia, self.limites.get(ia).filter(|limites| !limites.is_empty())?.clone()));
        Ia::TODAS.iter().filter_map(suyos).collect()
    }

    fn abre_el_gasto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.gasto.is_some() {
            return self.cierra_el_gasto(window, cx);
        }
        let detalle = cx.new(|cx| gasto::Detalle::nuevo(window, cx));
        let oye = cx.subscribe_in(&detalle, window, |este, _, _: &gasto::CierraGasto, window, cx| {
            este.cierra_el_gasto(window, cx);
        });
        self.gasto = Some((detalle, oye));
        cx.notify();
    }

    fn cierra_el_gasto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((detalle, _)) = self.gasto.take() else { return };
        // Si el teclado ya se ha ido a otra parte, allí se queda.
        if detalle.focus_handle(cx).is_focused(window) {
            self.vuelve(window, cx);
        }
        cx.notify();
    }

    pub(super) fn el_gasto_abierto(&self, cx: &mut Context<Self>) -> Option<Deferred> {
        let (detalle, _) = self.gasto.as_ref()?;
        gasto::Detalle::flota(detalle, self.gastos(), self.los_abiertos(cx), cx)
    }

    // -----------------------------------------------------------------------------------------
    // Lo que sale en la paleta

    pub(super) fn grupos_de_la_paleta(&self, cx: &App) -> Vec<Grupo> {
        let mut hilos: Vec<&HiloGuardado> = self.memoria.hilos.iter().collect();
        hilos.sort_by_key(|hilo| {
            let prisa = match self.estado(hilo.id, cx) {
                Estado::Espera => 0,
                Estado::Lista | Estado::Fallo => 1,
                Estado::Trabaja => 2,
                _ => 3,
            };
            (prisa, std::cmp::Reverse(hilo.cuando))
        });
        let hilos = hilos
            .into_iter()
            .take(60)
            .map(|hilo| {
                let estado = self.estado(hilo.id, cx);
                let palabra = self.palabra(hilo.id, cx);
                Cosa {
                    dibujo: Dibujo::Hebra(estado),
                    nombre: self.titulo(hilo.id, cx),
                    detalle: if palabra.is_empty() {
                        let donde = nombre_de(Copias::proyecto_de(&hilo.proyecto, cx));
                        let su_copia = if Copias::de(&hilo.proyecto, cx).is_some() { t!("su copia de ") } else { "" };
                        t!("{} en {su_copia}{donde}", hilo.ia.nombre())
                    } else {
                        format!("{}, {}", hilo.ia.nombre(), palabra.to_lowercase())
                    },
                    palabras: t!("hilo conversacion"),
                    tecla: "",
                    eleccion: Eleccion::Hilo(hilo.id),
                }
            })
            .collect();
        let proyectos = self
            .memoria
            .proyectos
            .iter()
            .filter(|proyecto| self.memoria.proyecto.as_ref() != Some(proyecto))
            .map(|proyecto| Cosa {
                dibujo: Dibujo::Icono(IconName::Folder),
                nombre: nombre_de(proyecto),
                detalle: proyecto.display().to_string(),
                palabras: t!("carpeta proyecto"),
                tecla: "",
                eleccion: Eleccion::Proyecto(proyecto.clone()),
            })
            .collect();
        let (copias, mut mandos) = (las_copias(Copias::todas(cx)), mandos(self.mesa.tapada()));
        // Sin agentes no hay nada que enseñar.
        let con_agentes = self.quien_tiene_agentes(cx).is_some();
        mandos.retain(|cosa| con_agentes || cosa.eleccion != Eleccion::Mando(Mando::Esquema));
        [(t!("Hilos"), hilos), (t!("Copias"), copias), (t!("Hacer"), mandos), (t!("Carpetas"), proyectos)]
            .into_iter()
            .filter(|(_, cosas): &(_, Vec<Cosa>)| !cosas.is_empty())
            .map(|(nombre, cosas)| Grupo { nombre, cosas })
            .collect()
    }
}

/// Las que empezaron a la vez van juntas. También salen las que se han quedado sin chat.
fn las_copias(todas: &[Copia]) -> Vec<Cosa> {
    let mut encargos: Vec<Vec<&Copia>> = vec![];
    for copia in todas.iter().rev() {
        match encargos.iter_mut().find(|suyas| suyas[0].encargo == copia.encargo) {
            Some(suyas) => suyas.insert(0, copia),
            None => encargos.push(vec![copia]),
        }
    }
    encargos
        .into_iter()
        .map(|suyas| {
            let de: Vec<&str> = suyas.iter().map(|copia| copia.de.as_str()).collect();
            let que = if suyas.len() == 1 { t!("Ver la copia de") } else { t!("Comparar las copias de") };
            Cosa {
                dibujo: Dibujo::Icono(IconName::GitCompareArrows),
                nombre: if suyas[0].titulo.is_empty() {
                    format!("{que} {}", nombre_de(&suyas[0].proyecto))
                } else {
                    format!("{que} «{}»", suyas[0].titulo)
                },
                detalle: t!("{} en {}", de.join(", "), nombre_de(&suyas[0].proyecto)),
                palabras: t!("git worktree ramas quitar quedarme"),
                tecla: "",
                eleccion: Eleccion::Comparar(suyas[0].encargo),
            }
        })
        .collect()
}

/// Lo que se le puede pedir a Lup. En el principio no se ofrece quitar un hueco: ninguno está a la vista.
fn mandos(en_el_principio: bool) -> Vec<Cosa> {
    let mando = |icono: IconName, nombre: &str, palabras: &'static str, tecla: &'static str, mando: Mando| Cosa {
        dibujo: Dibujo::Icono(icono),
        nombre: nombre.into(),
        detalle: String::new(),
        palabras,
        tecla,
        eleccion: Eleccion::Mando(mando),
    };
    let mut mandos = vec![
        mando(IconName::House, t!("Volver al principio"), t!("inicio casa lobo logo portada"), t!("Alt Inicio"), Mando::Principio),
        mando(IconName::SquarePen, t!("Hilo nuevo"), t!("empezar conversacion ia chat"), t!("Ctrl N"), Mando::HiloNuevo),
        mando(IconName::SquareTerminal, t!("Terminal nuevo"), t!("consola powershell"), t!("Ctrl Mayús T"), Mando::TerminalNuevo),
        mando(
            IconName::TextSearch,
            t!("Buscar en todos los archivos"),
            t!("encontrar reemplazar cambiar texto codigo"),
            t!("Ctrl Mayús F"),
            Mando::Buscar,
        ),
        mando(IconName::GitCompareArrows, t!("Ver los cambios"), t!("git diff commit guardar"), t!("Ctrl Mayús G"), Mando::Cambios),
        mando(
            IconName::Workflow,
            t!("Ver el esquema de los agentes"),
            t!("diagrama mapa subagentes orquestador quien hace que en vivo"),
            t!("Ctrl Mayús E"),
            Mando::Esquema,
        ),
        mando(IconName::FolderPlus, t!("Trabajar en otra carpeta"), t!("abrir proyecto"), "", Mando::OtraCarpeta),
        mando(
            IconName::Bot,
            t!("Agentes"),
            t!("tus ia cuenta conectar entrar instalar anadir actualizar poner al dia login modelos"),
            "",
            Mando::TusIas,
        ),
        mando(
            IconName::KeyRound,
            t!("Agentes: claves y modelos locales"),
            t!("claves y proveedores api key propia ordenador lm studio openrouter vercel near openai anthropic google deepseek qwen ollama modelo pagar por uso"),
            "",
            Mando::Claves,
        ),
        mando(
            IconName::Sparkles,
            t!("El lobo te ayuda"),
            t!("titulos claros nombres chats pasos lista modelo barato haiku automatico ajustes"),
            "",
            Mando::Ayuda,
        ),
        mando(
            IconName::FoldVertical,
            t!("Chats largos"),
            t!("contexto limpio nota cache resumir lleno copia conversaciones claude 30 dias ajustes"),
            "",
            Mando::Largos,
        ),
        mando(
            IconName::Brain,
            t!("Memoria del proyecto"),
            t!("recordar notas recuerdos apuntar saber ajustes"),
            "",
            Mando::Memoria,
        ),
        mando(
            IconName::SlidersHorizontal,
            t!("Tu sistema"),
            t!("ajustes configurar instrucciones claude.md agents.md variables env claves permisos conexiones mcp habilidades skills ordenes agentes ganchos hooks scripts"),
            "",
            Mando::TuSistema,
        ),
        mando(
            IconName::Smartphone,
            t!("Lup en el móvil"),
            t!("telefono iphone android wifi codigo qr seguir distancia lejos enlazar vincular remoto"),
            "",
            Mando::Movil,
        ),
        mando(IconName::PanelLeft, t!("Enseñar o esconder la lista"), t!("barra lateral"), t!("Ctrl B"), Mando::Lateral),
        mando(IconName::X, t!("Cerrar este panel"), t!("quitar hueco columna mesa"), t!("Ctrl W"), Mando::CierraHueco),
        mando(IconName::Maximize2, t!("Agrandar este panel, o volver a verlos todos"), t!("pantalla completa maximizar solo"), t!("Alt F"), Mando::Agranda),
        mando(IconName::Minimize2, t!("Ver solo este chat, o volver a verlo todo"), t!("foco concentrarse centrado sin barras zen"), "Alt C", Mando::Foco),
        mando(IconName::Columns2, t!("Ir al escritorio 1"), t!("espacio de trabajo workspace"), t!("Alt 1"), Mando::Escritorio(0)),
        mando(IconName::Columns2, t!("Ir al escritorio 2"), t!("espacio de trabajo workspace"), t!("Alt 2"), Mando::Escritorio(1)),
        mando(IconName::Columns2, t!("Ir al escritorio 3"), t!("espacio de trabajo workspace"), t!("Alt 3"), Mando::Escritorio(2)),
        mando(IconName::ArrowRight, t!("Llevar este panel al escritorio 1"), t!("mover workspace"), t!("Alt Mayús 1"), Mando::Manda(0)),
        mando(IconName::ArrowRight, t!("Llevar este panel al escritorio 2"), t!("mover workspace"), t!("Alt Mayús 2"), Mando::Manda(1)),
        mando(IconName::ArrowRight, t!("Llevar este panel al escritorio 3"), t!("mover workspace"), t!("Alt Mayús 3"), Mando::Manda(2)),
        mando(IconName::ALargeSmall, t!("Tamaño de la letra"), t!("fuente grande pequeña codigo chat zoom"), "", Mando::Letra),
        mando(IconName::AArrowUp, t!("Letra más grande"), t!("tamaño zoom"), t!("Ctrl +"), Mando::LetraMas),
        mando(IconName::AArrowDown, t!("Letra más pequeña"), t!("tamaño zoom"), t!("Ctrl −"), Mando::LetraMenos),
    ];
    mandos.extend(Tema::los_que_hay().map(|tema| {
        let (icono, nombre, palabras) = match tema {
            Tema::Negro => (IconName::Moon, t!("Tema Noche"), t!("oscuro negro duna")),
            Tema::Blanco => (IconName::Sun, t!("Tema Blanco"), t!("claro dia")),
            Tema::Sistema => (IconName::Monitor, t!("El tema que tenga Windows"), t!("automatico sistema")),
            Tema::Brasa => (IconName::Palette, t!("Color brasa"), t!("tema naranja duna")),
            Tema::Fosforo => (IconName::Palette, t!("Color fósforo"), t!("tema verde")),
            Tema::Arch => (IconName::Palette, t!("Color arch"), t!("tema azul linux")),
        };
        mando(icono, nombre, palabras, "", Mando::Tema(tema))
    }));
    mandos.splice(3..3, super::clase::mandos());
    // Quien no entiende el que hay tiene que poder dar con el suyo.
    mandos.push(if en_ingles() {
        mando(IconName::Languages, "Lup en español", "idioma language spanish espanol", "", Mando::Idioma(Idioma::Espanol))
    } else {
        mando(IconName::Languages, "Lup in English", "idioma language ingles english", "", Mando::Idioma(Idioma::Ingles))
    });
    let del_panel = |cosa: &Cosa| {
        matches!(cosa.eleccion, Eleccion::Mando(Mando::CierraHueco | Mando::Agranda | Mando::Foco | Mando::Manda(_)))
    };
    mandos.retain(|cosa| !en_el_principio || !del_panel(cosa));
    mandos
}

#[cfg(test)]
mod pruebas {
    use super::{las_copias, mandos};
    use crate::copias::Copia;
    use crate::copias::pruebas::de_mentira;
    use crate::paleta::{Eleccion, Mando};

    #[test]
    fn las_copias_salen_por_encargos_y_lo_ultimo_delante() {
        let sin_titulo = Copia { titulo: String::new(), ..de_mentira("Claude", 2) };
        let salen = las_copias(&[de_mentira("Claude", 1), de_mentira("Pi", 1), sin_titulo]);
        let dicen: Vec<_> = salen.iter().map(|cosa| (cosa.nombre.as_str(), cosa.detalle.as_str())).collect();
        assert_eq!(
            dicen,
            [("Ver la copia de pan", "Claude en pan"), ("Comparar las copias de «La carta de otoño»", "Claude, Pi en pan")]
        );
        assert!(salen[0].eleccion == Eleccion::Comparar(2) && salen[1].se_busca_con("comparar"));
    }

    #[test]
    fn el_principio_se_encuentra_se_llame_como_se_llame() {
        for pide in ["principio", "volver", "inicio", "casa", "lobo", "logo"] {
            let hallado = mandos(false)
                .iter()
                .any(|cosa| cosa.eleccion == Eleccion::Mando(Mando::Principio) && cosa.se_busca_con(pide));
            assert!(hallado, "{pide}");
        }
    }

    #[test]
    fn en_el_principio_no_se_ofrece_quitar_lo_que_no_se_ve() {
        let quita = |en_el_principio| {
            mandos(en_el_principio).iter().any(|cosa| cosa.eleccion == Eleccion::Mando(Mando::CierraHueco))
        };
        assert!(quita(false) && !quita(true));
    }
}
