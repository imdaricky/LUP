// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los archivos abiertos en un panel: cuál se ve, abrir y cerrar cada uno, y la fila de pestañas que sale cuando hay
//! más de uno. El orden y a cuál se vuelve lo lleva `pestanas`.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ElementExt as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Puesto, Taller, enumera, pregunta};
use crate::archivo::{Archivo, Guardar};
use crate::copias::Copias;
use crate::disco;
use crate::idioma::t;
use crate::mesa::Donde;
use crate::pestanas::{Juntos, Pestana, Pestanas, letreros};
use crate::piezas::{boton, ruta_corta};
use crate::tema::ConTintes as _;

actions!(pestanas, [PestanaSiguiente, PestanaAnterior]);

pub(super) fn teclas() -> impl Iterator<Item = KeyBinding> {
    ["Archivo", "ListaDeArchivos"].into_iter().flat_map(|donde| {
        [
            KeyBinding::new("ctrl-pagedown", PestanaSiguiente, Some(donde)),
            KeyBinding::new("ctrl-pageup", PestanaAnterior, Some(donde)),
        ]
    })
}

/// La fila de pestañas de un panel, que corre de lado si no caben.
#[derive(Clone, Default)]
pub(super) struct Tira {
    corre: ScrollHandle,
    /// Con cuánto ancho se vio la última vez: si cambia, la que se ve puede haberse quedado fuera.
    ancho: Rc<Cell<Pixels>>,
}

impl Taller {
    pub(super) fn los_archivos(&self) -> impl Iterator<Item = (u64, &Pestanas<Entity<Archivo>>)> {
        self.mesa.todos().filter_map(|hueco| match &hueco.cosa {
            Puesto::Archivos(pestanas, _) => Some((hueco.id, pestanas)),
            _ => None,
        })
    }

    pub(super) fn todos_los_archivos(&self) -> Vec<Entity<Archivo>> {
        self.los_archivos().flat_map(|(_, pestanas)| pestanas.cosas().cloned()).collect()
    }

    pub(super) fn abierto(&self, ruta: &Path, cx: &App) -> Option<Entity<Archivo>> {
        self.todos_los_archivos().into_iter().find(|archivo| disco::es_la_misma(&archivo.read(cx).ruta, ruta))
    }

    /// En qué panel está, y qué pestaña es.
    fn donde_esta(&self, archivo: &Entity<Archivo>) -> Option<(u64, usize)> {
        self.los_archivos().find_map(|(hueco, pestanas)| Some((hueco, pestanas.busca(|otro| otro == archivo)?)))
    }

    fn pestanas_de(&mut self, hueco: u64) -> Option<(&mut Pestanas<Entity<Archivo>>, &Tira)> {
        match self.mesa.cosa_mut(hueco)? {
            Puesto::Archivos(pestanas, tira) => Some((pestanas, tira)),
            _ => None,
        }
    }

    /// Donde van los que se abren: el panel en el que estás o, si no es de archivos, el primero que lo sea. Los de
    /// otro escritorio no cuentan: abrir algo no te saca del que ves.
    pub(super) fn panel_de_archivos(&self) -> Option<u64> {
        let activo = self.mesa.activo().map(|hueco| hueco.id);
        let suyos = || self.mesa.huecos().filter(|hueco| matches!(hueco.cosa, Puesto::Archivos(..))).map(|hueco| hueco.id);
        suyos().find(|hueco| Some(*hueco) == activo).or_else(|| suyos().next())
    }

    /// Ya no está de paso: se ha escrito en él, o se ha pedido que se quede.
    pub(super) fn se_queda(&mut self, archivo: &Entity<Archivo>) {
        if let Some((hueco, cual)) = self.donde_esta(archivo)
            && let Some((pestanas, _)) = self.pestanas_de(hueco)
        {
            pestanas.se_queda(cual);
        }
    }

    pub(super) fn abre_en_pestana(
        &mut self,
        hueco: u64,
        archivo: Entity<Archivo>,
        de_paso: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((pestanas, tira)) = self.pestanas_de(hueco) {
            pestanas.abre(archivo, de_paso);
            tira.corre.scroll_to_item(pestanas.cual());
        }
        self.enfoca(hueco, window, cx);
        self.guarda(cx);
    }

    /// Uno que ya está abierto. Si se pide al lado y comparte panel, se va a uno suyo.
    pub(super) fn ve_al_archivo(
        &mut self,
        archivo: &Entity<Archivo>,
        al_lado: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((hueco, cual)) = self.donde_esta(archivo) else { return };
        let Some((pestanas, tira)) = self.pestanas_de(hueco) else { return };
        if al_lado && let Some(archivo) = pestanas.quita(cual) {
            self.mesa.activa(hueco);
            self.pone(Puesto::Archivos(Pestanas::con(archivo, false), Tira::default()), Donde::AlLado, window, cx);
            return;
        }
        pestanas.ve_a(cual);
        tira.corre.scroll_to_item(cual);
        self.enfoca(hueco, window, cx);
        self.guarda(cx);
    }

    /// La pestaña de al lado, en el panel que se tiene delante.
    pub(super) fn a_la_vecina(&mut self, paso: isize, window: &mut Window, cx: &mut Context<Self>) {
        let delante = self.mesa.delante().map(|hueco| &hueco.cosa);
        let Some(Puesto::Archivos(pestanas, _)) = delante else { return };
        let archivo = pestanas.todas()[pestanas.vecina(paso)].cosa.clone();
        self.se_ve_en_la_lista(&archivo.read(cx).ruta.clone(), cx);
        self.ve_al_archivo(&archivo, false, window, cx);
    }

    // -----------------------------------------------------------------------------------------
    // Cerrar

    pub(super) fn sin_guardar_donde(&self, cuales: impl Fn(&Path) -> bool, cx: &App) -> Vec<String> {
        let mut todos = self.todos_los_archivos();
        todos.retain(|archivo| cuales(&archivo.read(cx).ruta));
        sin_guardar(todos.iter(), cx)
    }

    /// Lo que quita Ctrl W: la pestaña que se ve o, si no hay más, el panel.
    pub(super) fn cierra_lo_que_se_ve(&mut self, hueco: u64, window: &mut Window, cx: &mut Context<Self>) {
        let suyas = self.los_archivos().find(|(suyo, pestanas)| *suyo == hueco && pestanas.varias());
        match suyas.map(|(_, pestanas)| pestanas.activa().clone()) {
            Some(archivo) => self.cierra_pestana(archivo, window, cx),
            None => self.cierra_hueco(hueco, window, cx),
        }
    }

    fn cierra_pestana(&mut self, archivo: Entity<Archivo>, window: &mut Window, cx: &mut Context<Self>) {
        let sin_guardar = sin_guardar([&archivo].into_iter(), cx);
        self.cierra_sin_guardar(&sin_guardar, window, cx, move |este, window, cx| {
            este.quita_pestana(&archivo, window, cx);
            // La lista señala el que se ve ahora.
            if let Some(Puesto::Archivos(pestanas, _)) = este.mesa.delante().map(|hueco| &hueco.cosa) {
                let ruta = pestanas.activa().read(cx).ruta.clone();
                este.se_ve_en_la_lista(&ruta, cx);
            }
        });
    }

    pub(super) fn cierra_hueco(&mut self, hueco: u64, window: &mut Window, cx: &mut Context<Self>) {
        let suyos = self.los_archivos().find(|(suyo, _)| *suyo == hueco);
        let sin_guardar = suyos.map_or(vec![], |(_, pestanas)| sin_guardar(pestanas.cosas(), cx));
        self.cierra_sin_guardar(&sin_guardar, window, cx, move |este, window, cx| este.quita_hueco(hueco, window, cx));
    }

    /// Si hay algo sin guardar, antes se pregunta.
    fn cierra_sin_guardar(
        &mut self,
        nombres: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
        cierra: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (titulo, detalle) = match nombres {
            [] => return cierra(self, window, cx),
            [uno] => (t!("«{uno}» tiene cambios sin guardar"), t!("Si lo cierras ahora, se pierden.").to_string()),
            varios => (
                t!("{} archivos tienen cambios sin guardar", varios.len()),
                t!("Son {}. Si cierras el panel ahora, se pierden.", enumera(varios)),
            ),
        };
        let este = cx.entity().downgrade();
        pregunta(titulo, detalle, t!("Cerrar sin guardar"), window, cx, move |window, cx| {
            este.update(cx, |este, cx| cierra(este, window, cx)).ok();
        });
    }

    fn quita_pestana(&mut self, archivo: &Entity<Archivo>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((hueco, cual)) = self.donde_esta(archivo) else { return };
        let Some((pestanas, tira)) = self.pestanas_de(hueco) else { return };
        if pestanas.quita(cual).is_none() {
            return self.quita_hueco(hueco, window, cx);
        }
        tira.corre.scroll_to_item(pestanas.cual());
        self.vuelve(window, cx);
        self.guarda(cx);
    }

    /// Sin preguntar: quien lo pide ya lo ha hecho.
    pub(super) fn quita_los_archivos(
        &mut self,
        cuales: impl Fn(&Path) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for archivo in self.todos_los_archivos() {
            if cuales(&archivo.read(cx).ruta) {
                self.quita_pestana(&archivo, window, cx);
            }
        }
    }

    /// Los de la otra vez, en el mismo orden y con el mismo a la vista.
    pub(super) fn repone_las_pestanas(
        &mut self,
        juntos: Juntos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Puesto> {
        let de_paso = |ruta: &PathBuf| Some(ruta) == juntos.de_paso.as_ref();
        let mut rutas = juntos.todos.iter();
        let primera = rutas.next()?;
        let mut pestanas = Pestanas::con(self.nuevo_archivo(primera.clone(), window, cx), de_paso(primera));
        for ruta in rutas {
            pestanas.abre(self.nuevo_archivo(ruta.clone(), window, cx), de_paso(ruta));
        }
        pestanas.ve_a(juntos.todos.iter().position(|ruta| *ruta == juntos.se_ve)?);
        Some(Puesto::Archivos(pestanas, Tira::default()))
    }

    // -----------------------------------------------------------------------------------------
    // Lo que se ve

    /// En el sitio de la cabecera, cuando en el panel hay más de un archivo.
    pub(super) fn fila_de_pestanas(
        &self,
        hueco: u64,
        pestanas: &Pestanas<Entity<Archivo>>,
        tira: &Tira,
        senala: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.t();
        let rutas: Vec<PathBuf> = pestanas.cosas().map(|archivo| archivo.read(cx).ruta.clone()).collect();
        let letreros = letreros(&rutas).into_iter();
        let filas: Vec<AnyElement> = pestanas
            .todas()
            .iter()
            .zip(letreros)
            .enumerate()
            .map(|(cual, (pestana, letrero))| self.pestana(pestana, letrero, cual == pestanas.cual(), senala, cx))
            .collect();
        let (corre, ancho, cual) = (tira.corre.clone(), tira.ancho.clone(), pestanas.cual());
        div()
            .id(("pestanas", hueco))
            .relative()
            .h_flex()
            .flex_none()
            .h(px(40.))
            .pr_2()
            .gap_2()
            // La línea va debajo, y la pestaña que se ve la tapa con la suya.
            .child(div().absolute().left_0().right_0().bottom_0().h(px(1.)).bg(t.hebra()))
            .child(
                div()
                    .id("tira")
                    .role(Role::TabList)
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .track_scroll(&tira.corre)
                    .children(filas)
                    .on_prepaint(move |sitio, window, _| {
                        if ancho.replace(sitio.size.width) != sitio.size.width {
                            corre.scroll_to_item(cual);
                            window.on_next_frame(|window, _| window.refresh());
                        }
                    }),
            )
            .children(boton_de_guardar(hueco, pestanas.activa(), cx))
            .child(
                boton(("cierra", hueco), IconName::X, t!("Cerrar este panel y sus pestañas"))
                    .on_click(cx.listener(move |este, _, window, cx| este.cierra_hueco(hueco, window, cx))),
            )
            .into_any_element()
    }

    fn pestana(
        &self,
        pestana: &Pestana<Entity<Archivo>>,
        (nombre, carpeta): (String, Option<String>),
        se_ve: bool,
        senala: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.t();
        let archivo = pestana.cosa.clone();
        let id = archivo.entity_id();
        let (ruta, sin_guardar) = (archivo.read(cx).ruta.clone(), archivo.read(cx).sin_guardar);
        // Se llama igual que el de verdad: que no se confundan.
        let en_copia = Copias::de(&ruta, cx).map(|copia| t!("en la copia de {}", copia.de));
        let corta = self.donde_se_mira().map(|desde| ruta_corta(&ruta.to_string_lossy(), &desde));
        let entera = corta.unwrap_or_else(|| ruta.display().to_string());
        let dicho = en_copia.as_ref().map_or(entera.clone(), |en_copia| format!("{entera}, {en_copia}"));
        let [al_ir, al_cerrar, al_soltar] = [0; 3].map(|_| archivo.clone());
        let grupo = SharedString::from(format!("pestana-{id}"));
        div()
            .id(("pestana", id))
            .role(Role::Tab)
            .aria_label(if sin_guardar { t!("{nombre}. Sin guardar") } else { nombre.clone() })
            .aria_selected(se_ve)
            .group(grupo.clone())
            .relative()
            .h_flex()
            .flex_none()
            .h_full()
            .max_w(px(260.))
            .pl_3()
            .pr(px(6.))
            .gap(px(6.))
            .text_size(rems(0.94))
            .cursor_pointer()
            .when(!se_ve, |caja| caja.hover(|caja| caja.bg(t.roce())))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(pestana.de_paso, |letrero| letrero.italic())
                    .text_color(if se_ve { t.lana() } else { t.lana_media() })
                    .child(nombre.clone()),
            )
            .children(en_copia.or(carpeta).map(|carpeta| {
                div().min_w_0().truncate().text_xs().text_color(t.lana_tenue()).child(carpeta)
            }))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .size(px(20.))
                    .when(sin_guardar, |sitio| {
                        // El punto deja su sitio a la cruz.
                        let punto = div().size(px(7.)).rounded_full().bg(t.lana_media());
                        let punto = div().absolute().inset_0().flex().items_center().justify_center().child(punto);
                        sitio.child(punto.group_hover(grupo.clone(), |punto| punto.invisible()))
                    })
                    .child(
                        div().absolute().inset_0().invisible().group_hover(grupo, |cruz| cruz.visible()).child(
                            Button::new(("cierra-pestana", id))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::X))
                                .accessibility_label(t!("Cerrar {nombre}"))
                                .on_click(cx.listener(move |este, _, window, cx| {
                                    cx.stop_propagation();
                                    este.cierra_pestana(al_cerrar.clone(), window, cx);
                                })),
                        ),
                    ),
            )
            .when(se_ve, |caja| {
                let color = if senala { t.azul() } else { t.lana_tenue() };
                caja.child(div().absolute().left_0().right_0().bottom_0().h(px(2.)).bg(color))
            })
            .tooltip(move |window, cx| Tooltip::new(dicho.clone()).build(window, cx))
            .on_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                if clic.click_count() > 1 {
                    este.se_queda(&al_ir);
                }
                este.se_ve_en_la_lista(&al_ir.read(cx).ruta.clone(), cx);
                este.ve_al_archivo(&al_ir, false, window, cx);
            }))
            .on_aux_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                if clic.is_middle_click() {
                    este.cierra_pestana(al_soltar.clone(), window, cx);
                }
            }))
            .into_any_element()
    }
}

fn sin_guardar<'a>(archivos: impl Iterator<Item = &'a Entity<Archivo>>, cx: &App) -> Vec<String> {
    archivos.map(|archivo| archivo.read(cx)).filter(|archivo| archivo.sin_guardar).map(Archivo::nombre).collect()
}

/// Solo si hay algo que guardar.
pub(super) fn boton_de_guardar(hueco: u64, archivo: &Entity<Archivo>, cx: &App) -> Option<Button> {
    let suyo = archivo.clone();
    archivo.read(cx).sin_guardar.then(|| {
        Button::new(("guarda", hueco))
            .primary()
            .xsmall()
            .label(t!("Guardar"))
            .tooltip(t!("Ctrl S"))
            .on_click(move |_, window, cx| suyo.update(cx, |archivo, cx| archivo.guarda(&Guardar, window, cx)))
    })
}
