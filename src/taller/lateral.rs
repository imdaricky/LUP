// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La barra de la izquierda: los hilos de cada carpeta, o los archivos de la que se mira.

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Icon, Selectable as _, Sizable as _, StyledExt as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{BuscaEnTodos, Taller, Vista, Vivo};
use crate::copias::{Copia, Copias};
use crate::disco::Clase;
use crate::discord::Discord;
use crate::guardado::{HiloGuardado, Tema};
use crate::hilo::{Estado, glifo};
use crate::gasto;
use crate::ias::Ia;
use crate::paleta::{Cosa, Dibujo, Eleccion, Grupo, Mando};
use crate::piezas::{Pulsable as _, boton, hace, nombre_de};
use crate::selector::colgador;
use crate::tema::ConTintes as _;

/// Los hilos que se ven de cada carpeta antes de pedir más.
const DE_ENTRADA: usize = 9;

impl Taller {
    pub(super) fn lateral(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let pestana = |nombre: &'static str, vista: Vista, este: &Self, cx: &mut Context<Self>| {
            let puesta = este.vista == vista;
            Button::new(nombre)
                .ghost()
                .small()
                .accessibility_label(nombre)
                .selected(puesta)
                .child(div().text_color(if puesta { t.lana() } else { t.lana_tenue() }).child(nombre))
                .on_click(cx.listener(move |este, _, window, cx| {
                    if vista == Vista::Buscar {
                        return este.al_buscar_en_todos(&BuscaEnTodos, window, cx);
                    }
                    este.vista = vista;
                    este.suelta_la_lista(window, cx);
                    cx.notify();
                }))
        };
        let crea = |id: &'static str, icono: IconName, clase: Clase, cx: &mut Context<Self>| {
            boton(id, icono, id).on_click(cx.listener(move |este, _, window, cx| este.crea_aqui(clase, window, cx)))
        };
        div()
            .v_flex()
            .size_full()
            .bg(linear_gradient(90., linear_color_stop(t.fondo(0.72), 0.), linear_color_stop(t.fondo(0.30), 1.)))
            .child(
                div()
                    .h_flex()
                    .flex_none()
                    .gap_1()
                    .h(px(40.))
                    .pl_2()
                    .pr_2()
                    .child(pestana("Hilos", Vista::Hilos, self, cx))
                    .child(pestana("Archivos", Vista::Archivos, self, cx))
                    .child(pestana("Buscar", Vista::Buscar, self, cx))
                    .child(div().flex_1())
                    .map(|fila| match self.vista {
                        Vista::Hilos | Vista::Buscar => fila.child(
                            boton("nuevo", IconName::SquarePen, "Hilo nuevo (Ctrl N)")
                                .on_click(cx.listener(|este, _, window, cx| este.hilo_nuevo(window, cx))),
                        ),
                        Vista::Archivos => fila.when(self.memoria.proyecto.is_some(), |fila| {
                            fila.child(crea("Archivo nuevo", IconName::FilePlus, Clase::Archivo, cx))
                                .child(crea("Carpeta nueva", IconName::FolderPlus, Clase::Carpeta, cx))
                        }),
                    }),
            )
            .child(match self.vista {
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
            .children(self.la_oferta(cx).filter(|_| self.vista == Vista::Hilos))
            .child(self.pie_del_lateral(cx))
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
            .px_2()
            .pb_4()
            .when(vacia, |lista| {
                lista.child(
                    div()
                        .px_2()
                        .pt_2()
                        .text_sm()
                        .text_color(t.lana_tenue())
                        .child("Aquí se quedan tus conversaciones, ordenadas por carpeta."),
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
            .pt_2()
            .child(
                div()
                    .id(clave.clone())
                    .group("carpeta")
                    .h_flex()
                    .gap_1()
                    .h(px(30.))
                    .pl_2()
                    .pr_1()
                    .rounded(crate::tema::esquina(7.))
                    .cursor_pointer()
                    .hover(|fila| fila.bg(t.roce()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.lana_media())
                            .child(nombre_de(proyecto)),
                    )
                    .when(plegado && total > 0, |fila| {
                        fila.child(div().text_xs().text_color(t.lana_tenue()).child(total.to_string()))
                    })
                    .child(
                        div().h_flex().invisible().group_hover("carpeta", |b| b.visible()).child(
                            boton(SharedString::from(format!("en-{clave}")), IconName::Plus, "Hilo nuevo en esta carpeta")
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
                        Icon::new(if plegado { IconName::ChevronRight } else { IconName::ChevronDown })
                            .xsmall()
                            .text_color(t.lana_tenue()),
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
                            menu.item(PopupMenuItem::new("Trabajar aquí").icon(Icon::new(IconName::FolderOpen)).on_click(
                                move |_, window, cx| {
                                    este.update(cx, |este, cx| este.pasa_a_proyecto(ruta.clone(), window, cx)).ok();
                                },
                            ))
                            .item(PopupMenuItem::new("Quitar de la lista").icon(Icon::new(IconName::Trash)).danger().on_click(
                                move |_, window, cx| {
                                    otra.update(cx, |este, cx| este.pregunta_por_la_carpeta(donde.clone(), window, cx)).ok();
                                },
                            ))
                        }
                    }),
            )
            .children(filas)
            .when(!plegado && total == 0, |caja| {
                caja.child(div().px_2().py_1().text_sm().text_color(t.lana_tenue()).child("Sin hilos todavía"))
            })
            .when(!plegado && sobran > 0, |caja| {
                caja.child(
                    Button::new(SharedString::from(format!("mas-{clave}")))
                        .ghost()
                        .small()
                        .child(div().w_full().text_color(t.lana_tenue()).child(format!("Ver {sobran} más")))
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
        let mut detalle = "Se van sus hilos de aquí. La carpeta y sus archivos no se tocan.".to_string();
        if Copias::todas(cx).iter().any(|copia| copia.proyecto == proyecto) {
            detalle.push_str(" Las copias que tenga se quedan en el disco: las encuentras con Ctrl K.");
        }
        if let Some(corta) = super::que_se_corta(&hilos, &[], 0, &terminales) {
            detalle = format!("{detalle}\n{corta}");
        }
        super::pregunta(
            format!("Quitar «{}» de la lista", nombre_de(&proyecto)),
            detalle,
            "Quitarla",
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
        let en_la_mesa = self.hueco_de(id).is_some();
        if let Some((cual, entrada, _)) = &self.renombra
            && *cual == id
        {
            return div().py_1().child(Input::new(entrada).small()).into_any_element();
        }
        let titulo = self.titulo(id, cx);
        let palabra = self.palabra(id, cx);
        let cuando = if hilo.ia == Ia::Terminal { String::new() } else { hace(hilo.cuando) };
        let con_quien = if hilo.ia == Ia::Terminal { "PowerShell" } else { hilo.ia.nombre() };
        let en_copia = Copias::de(&hilo.proyecto, cx).map(|copia| match copia.de == con_quien {
            true => ", en su copia".to_string(),
            false => format!(", en la copia de {}", copia.de),
        });
        let con_quien = format!("{con_quien}{}", en_copia.unwrap_or_default());
        let resumen = match self.vivos.get(&id) {
            Some(Vivo::Charla(charla)) => charla.read(cx).resumen(),
            _ => String::new(),
        };
        let este = cx.entity().downgrade();
        div()
            .id(("hilo", id))
            .pulsable(if palabra.is_empty() { titulo.clone() } else { format!("{titulo}. {palabra}") })
            .h_flex()
            .items_start()
            .gap_2()
            .px_2()
            .py(px(7.))
            .rounded(crate::tema::esquina(7.))
            .cursor_pointer()
            .when(activo, |fila| fila.bg(t.pulsado()))
            .when(!activo, |fila| fila.hover(|fila| fila.bg(t.roce())))
            .child(div().h(px(20.)).h_flex().child(glifo(estado, color, cx)))
            .child(
                div()
                    .v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .line_height(px(20.))
                            .text_size(rems(0.94))
                            .text_color(if en_la_mesa || estado.te_llama() { t.lana() } else { t.lana_media() })
                            .child(titulo.clone()),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .text_xs()
                            .line_height(px(17.))
                            .text_color(if activo { t.lana_media() } else { t.lana_tenue() })
                            .child(div().min_w_0().truncate().child(con_quien))
                            .child(div().flex_1())
                            .child(if palabra.is_empty() {
                                div().flex_none().child(cuando)
                            } else {
                                div().flex_none().text_color(color).child(palabra.clone())
                            }),
                    ),
            )
            .tooltip(move |window, cx| {
                let dicho = if resumen.is_empty() || resumen == palabra { titulo.clone() } else { format!("{titulo}\n{resumen}") };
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
        let dicho = format!("Los de la copia de {}", copia.de);
        Some(div().flex_none().px_4().pb_2().text_sm().text_color(cx.t().lana_tenue()).child(dicho))
    }

    // -----------------------------------------------------------------------------------------
    // El pie: lo gastado del plan y los ajustes

    fn pie_del_lateral(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let este = cx.entity().downgrade();
        let (tema, letra, en_discord) = (self.memoria.tema, self.memoria.letra, self.memoria.discord);
        div()
            .h_flex()
            .flex_none()
            .gap_1()
            .px_2()
            .py(px(7.))
            .border_t_1()
            .border_color(t.hebra())
            .child(self.lo_gastado(cx))
            .child(
                boton("ajustes", IconName::Settings, "Ajustes").dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
                    let (ias, claves, ayuda) = (este.clone(), este.clone(), este.clone());
                    let (sistema, movil) = (este.clone(), este.clone());
                    let menu = menu
                        .item(PopupMenuItem::new("Tus IA").icon(Icon::new(IconName::Bot)).on_click(move |_, window, cx| {
                            ias.update(cx, |este, cx| este.abre_tus_ias(None, None, window, cx)).ok();
                        }))
                        .item(PopupMenuItem::new("Claves y proveedores").icon(Icon::new(IconName::KeyRound)).on_click(
                            move |_, window, cx| {
                                claves.update(cx, |este, cx| este.abre_las_claves(window, cx)).ok();
                            },
                        ))
                        .item(PopupMenuItem::new("El lobo te ayuda").icon(Icon::new(IconName::Sparkles)).on_click(
                            move |_, window, cx| {
                                ayuda.update(cx, |este, cx| este.abre_la_ayuda(window, cx)).ok();
                            },
                        ))
                        .item(PopupMenuItem::new("Tu sistema").icon(Icon::new(IconName::SlidersHorizontal)).on_click(
                            move |_, window, cx| {
                                sistema.update(cx, |este, cx| este.abre_tu_sistema(window, cx)).ok();
                            },
                        ))
                        .item(PopupMenuItem::new("Lup en el móvil").icon(Icon::new(IconName::Smartphone)).on_click(
                            move |_, window, cx| {
                                movil.update(cx, |este, cx| este.abre_el_movil(window, cx)).ok();
                            },
                        ))
                        .separator();
                    let menu = Tema::los_que_hay().into_iter().fold(menu, |menu, cual| {
                        let este = este.clone();
                        menu.item(PopupMenuItem::new(cual.nombre()).checked(tema == cual).on_click(move |_, window, cx| {
                            este.update(cx, |este, cx| este.cambia_tema(cual, window, cx)).ok();
                        }))
                    });
                    let menu = [("Letra más grande", 1.), ("Letra más pequeña", -1.)].into_iter().fold(
                        menu.separator().label(format!("Letra a {letra}")),
                        |menu, (nombre, paso)| {
                            let este = este.clone();
                            menu.item(PopupMenuItem::new(nombre).on_click(move |_, window, cx| {
                                este.update(cx, |este, cx| este.cambia_letra(paso, window, cx)).ok();
                            }))
                        },
                    );
                    let este = este.clone();
                    menu.when(Discord::se_puede(), |menu| {
                        menu.separator().item(PopupMenuItem::new("Que se vea en Discord").checked(en_discord).on_click(
                            move |_, _, cx| {
                                este.update(cx, |este, cx| este.cambia_discord(cx)).ok();
                            },
                        ))
                    })
                }),
            )
    }

    /// Una línea por IA. Al tocarlas sale el detalle.
    fn lo_gastado(&self, cx: &mut Context<Self>) -> Div {
        let gastos = self.gastos();
        if gastos.is_empty() {
            return div().flex_1();
        }
        let t = cx.t();
        let percha = self.gasto.as_ref().map(|(detalle, _)| detalle.read(cx).percha());
        let lineas = div()
            .id("lo-gastado")
            .pulsable("Lo que llevas gastado de tu plan")
            .v_flex()
            .px(px(8.))
            .py(px(1.))
            .rounded(crate::tema::esquina(7.))
            .cursor_pointer()
            .when(percha.is_some(), |lineas| lineas.bg(t.roce()))
            .hover(|lineas| lineas.bg(t.roce()))
            .children(gastos.iter().filter_map(|gasto| gasto::linea(gasto, cx)))
            .on_click(cx.listener(|este, _, window, cx| este.abre_el_gasto(window, cx)));
        colgador(percha, lineas).flex_1().min_w_0()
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
        gasto::Detalle::flota(detalle, self.gastos(), cx)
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
                        let su_copia = if Copias::de(&hilo.proyecto, cx).is_some() { "su copia de " } else { "" };
                        format!("{} en {su_copia}{donde}", hilo.ia.nombre())
                    } else {
                        format!("{}, {}", hilo.ia.nombre(), palabra.to_lowercase())
                    },
                    palabras: "hilo conversacion",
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
                palabras: "carpeta proyecto",
                tecla: "",
                eleccion: Eleccion::Proyecto(proyecto.clone()),
            })
            .collect();
        let (copias, mut mandos) = (las_copias(Copias::todas(cx)), mandos(self.mesa.tapada()));
        // Sin agentes no hay nada que enseñar.
        let con_agentes = self.quien_tiene_agentes(cx).is_some();
        mandos.retain(|cosa| con_agentes || cosa.eleccion != Eleccion::Mando(Mando::Esquema));
        [("Hilos", hilos), ("Copias", copias), ("Hacer", mandos), ("Carpetas", proyectos)]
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
            let que = if suyas.len() == 1 { "Ver la copia de" } else { "Comparar las copias de" };
            Cosa {
                dibujo: Dibujo::Icono(IconName::GitCompareArrows),
                nombre: if suyas[0].titulo.is_empty() {
                    format!("{que} {}", nombre_de(&suyas[0].proyecto))
                } else {
                    format!("{que} «{}»", suyas[0].titulo)
                },
                detalle: format!("{} en {}", de.join(", "), nombre_de(&suyas[0].proyecto)),
                palabras: "git worktree ramas quitar quedarme",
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
        mando(IconName::House, "Volver al principio", "inicio casa lobo logo portada", "Alt Inicio", Mando::Principio),
        mando(IconName::SquarePen, "Hilo nuevo", "empezar conversacion ia chat", "Ctrl N", Mando::HiloNuevo),
        mando(IconName::SquareTerminal, "Terminal nuevo", "consola powershell", "Ctrl Mayús T", Mando::TerminalNuevo),
        mando(
            IconName::TextSearch,
            "Buscar en todos los archivos",
            "encontrar reemplazar cambiar texto codigo",
            "Ctrl Mayús F",
            Mando::Buscar,
        ),
        mando(IconName::GitCompareArrows, "Ver los cambios", "git diff commit guardar", "Ctrl Mayús G", Mando::Cambios),
        mando(
            IconName::Workflow,
            "Ver el esquema de los agentes",
            "diagrama mapa subagentes orquestador quien hace que en vivo",
            "Ctrl Mayús E",
            Mando::Esquema,
        ),
        mando(IconName::FolderPlus, "Trabajar en otra carpeta", "abrir proyecto", "", Mando::OtraCarpeta),
        mando(
            IconName::Bot,
            "Tus IA",
            "cuenta conectar entrar instalar anadir actualizar poner al dia login modelos",
            "",
            Mando::TusIas,
        ),
        mando(
            IconName::KeyRound,
            "Claves y proveedores",
            "api key propia openrouter vercel near openai anthropic google deepseek qwen ollama modelo pagar por uso",
            "",
            Mando::Claves,
        ),
        mando(
            IconName::Sparkles,
            "El lobo te ayuda",
            "titulos claros nombres chats pasos lista modelo barato haiku automatico ajustes",
            "",
            Mando::Ayuda,
        ),
        mando(
            IconName::SlidersHorizontal,
            "Tu sistema",
            "ajustes configurar instrucciones claude.md agents.md variables env claves permisos conexiones mcp habilidades skills ordenes agentes ganchos hooks scripts",
            "",
            Mando::TuSistema,
        ),
        mando(
            IconName::Smartphone,
            "Lup en el móvil",
            "telefono iphone android wifi codigo qr seguir distancia lejos enlazar vincular remoto",
            "",
            Mando::Movil,
        ),
        mando(IconName::PanelLeft, "Enseñar o esconder la lista", "barra lateral", "Ctrl B", Mando::Lateral),
        mando(IconName::X, "Cerrar este panel", "quitar hueco columna mesa", "Ctrl W", Mando::CierraHueco),
        mando(IconName::AArrowUp, "Letra más grande", "tamaño zoom", "Ctrl +", Mando::LetraMas),
        mando(IconName::AArrowDown, "Letra más pequeña", "tamaño zoom", "Ctrl −", Mando::LetraMenos),
    ];
    mandos.extend(Tema::los_que_hay().map(|tema| {
        let (icono, nombre, palabras) = match tema {
            Tema::Negro => (IconName::Moon, "Tema Noche", "oscuro negro duna"),
            Tema::Blanco => (IconName::Sun, "Tema Blanco", "claro dia"),
            Tema::Sistema => (IconName::Monitor, "El tema que tenga Windows", "automatico sistema"),
            Tema::Brasa => (IconName::Palette, "Color brasa", "tema naranja duna"),
            Tema::Fosforo => (IconName::Palette, "Color fósforo", "tema verde"),
            Tema::Arch => (IconName::Palette, "Color arch", "tema azul linux"),
        };
        mando(icono, nombre, palabras, "", Mando::Tema(tema))
    }));
    mandos.retain(|cosa| !en_el_principio || cosa.eleccion != Eleccion::Mando(Mando::CierraHueco));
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
