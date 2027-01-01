// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La mesa por dentro: las columnas, la cabecera de cada hueco y lo que lleva.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::pestanas::boton_de_guardar;
use super::{Puesto, Taller, Vivo};
use crate::copias::Copias;
use crate::hilo::glifo;
use crate::ias::Ia;
use crate::mesa::corre_hasta;
use crate::piezas::{boton, nombre_de, ruta_corta};
use crate::tema::ConTintes as _;

/// Lo mínimo para que en una columna se pueda leer y escribir.
const COLUMNA: f32 = 300.;
/// Cuánto tapan la duna los huecos, para que se lea bien lo que llevan.
const TAPA: f32 = 0.86;

impl Taller {
    pub(super) fn pinta_la_mesa(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.corre_a_la_activa(window, cx);
        for columna in self.mesa.columnas() {
            if !self.altos.contains_key(&columna.id) {
                let altos = cx.new(|_| ResizableState::default());
                cx.observe(&altos, |_, _, cx| cx.notify()).detach();
                self.altos.insert(columna.id, altos);
            }
        }
        let solo = self.mesa.cuantos() == 1;
        let columnas: Vec<AnyElement> = self
            .mesa
            .columnas()
            .iter()
            .map(|columna| {
                let huecos: Vec<AnyElement> =
                    columna.huecos.iter().map(|hueco| self.hueco(hueco.id, &hueco.cosa, solo, cx)).collect();
                v_resizable(("columna", columna.id))
                    // El número de huecos va en la clave: al cambiar, se vuelven a repartir.
                    .with_state(&self.altos[&columna.id])
                    .children(huecos.into_iter().map(|hueco| resizable_panel().size_range(px(120.)..Pixels::MAX).child(hueco)))
                    .into_any_element()
            })
            .collect();
        let ancho = px(COLUMNA * columnas.len() as f32);
        let mesa = h_resizable("mesa")
            .with_state(&self.anchos)
            .children(columnas.into_iter().map(|columna| resizable_panel().size_range(px(COLUMNA)..Pixels::MAX).child(columna)));
        div()
            .id("mesa-entera")
            .size_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.corre)
            .child(div().size_full().min_w(ancho).child(mesa))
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
        let medidas = self.anchos.read(cx).sizes();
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
        div()
            .id(("hueco", id))
            .v_flex()
            .size_full()
            .map(|hueco| match (solo, puesto) {
                // Al empezar, la noche se ve entera; con un chat, se va cerrando desde la lista.
                (true, Puesto::Lanzador(_)) => hueco.bg(t.nada()),
                (true, _) => hueco.bg(linear_gradient(
                    90.,
                    linear_color_stop(t.fondo(0.30), 0.),
                    linear_color_stop(t.fondo(TAPA), 0.16),
                )),
                _ => hueco.bg(t.fondo(TAPA)),
            })
            .capture_any_mouse_down(cx.listener(move |este, _, window, cx| este.activa_hueco(id, window, cx)))
            .children(arriba)
            .child(div().flex_1().min_h_0().child(dentro))
            .into_any_element()
    }

    fn cabecera(&self, id: u64, puesto: &Puesto, activo: bool, solo: bool, cx: &mut Context<Self>) -> impl IntoElement {
        const RENGLON: Rems = rems(1.5);
        let t = cx.t();
        let icono = |icono: IconName| Icon::new(icono).small().text_color(t.lana_tenue()).into_any_element();
        // Lo que acompaña al título se quita si no caben los dos. Lo que hay que saber, no.
        let (dibujo, titulo, de_mas, importa) = match puesto {
            Puesto::Lanzador(_) => (icono(IconName::SquarePen), "Hilo nuevo".to_string(), None, None),
            Puesto::Archivos(pestanas, _) => {
                let archivo = pestanas.activa().read(cx);
                let ruta = &archivo.ruta;
                let copia = Copias::de(ruta, cx);
                let desde = copia.map(|copia| copia.carpeta()).or_else(|| self.memoria.proyecto.clone());
                let corta = desde.map(|desde| ruta_corta(&ruta.to_string_lossy(), &desde));
                let corta = corta.unwrap_or_else(|| ruta.display().to_string());
                let carpeta = corta.rsplit_once(['\\', '/']).map(|(carpeta, _)| carpeta.replace('\\', "/"));
                // Se llama igual que el de verdad: que no se confundan.
                let carpeta = copia.map(|copia| format!("en la copia de {}", copia.de)).or(carpeta);
                let sin_guardar = archivo.sin_guardar.then(|| ("Sin guardar".to_string(), t.lana_tenue()));
                let carpeta = carpeta.filter(|_| sin_guardar.is_none());
                (icono(IconName::FileText), nombre_de(ruta), carpeta, sin_guardar)
            }
            Puesto::Cambios(proyecto, _) => (
                icono(IconName::GitCompareArrows),
                "Cambios".to_string(),
                Some(nombre_de(proyecto)),
                None,
            ),
            Puesto::Esquema(hilo, _) => (icono(IconName::Workflow), "Esquema".to_string(), Some(self.titulo(*hilo, cx)), None),
            Puesto::Hilo(hilo) => {
                let estado = self.estado(*hilo, cx);
                let ia = self.guardado(*hilo).map_or(Ia::Terminal, |hilo| hilo.ia);
                let color = estado.color(&t);
                let palabra = Some(self.palabra(*hilo, cx)).filter(|palabra| !palabra.is_empty());
                let titulo = self.titulo(*hilo, cx);
                let copia = self.guardado(*hilo).and_then(|hilo| Copias::de(&hilo.proyecto, cx));
                let en_copia = copia.map(|copia| match ia {
                    Ia::Terminal => format!("en la copia de {}", copia.de),
                    _ => "en su copia".to_string(),
                });
                let ya_se_dice = palabra.is_some() || titulo.contains(ia.nombre());
                let con_quien = match (ya_se_dice, en_copia) {
                    (true, en_copia) => en_copia,
                    (false, Some(en_copia)) => Some(format!("{}, {en_copia}", ia.nombre())),
                    (false, None) => Some(ia.nombre().to_string()),
                };
                (glifo(estado, color, cx).into_any_element(), titulo, con_quien, palabra.map(|palabra| (palabra, color)))
            }
        };
        // Que trabaja en una copia hay que verlo: si hay sitio, antes se corta el título.
        let ancha = || self.columna_de_un_hueco(id).is_some_and(|cual| self.lo_que_miden(cx)[cual] >= px(560.));
        let suyo = if let Puesto::Hilo(hilo) = puesto { self.guardado(*hilo) } else { None };
        let en_copia = suyo.is_some_and(|hilo| Copias::de(&hilo.proyecto, cx).is_some());
        let (de_mas, que_se_vea) = if en_copia && ancha() { (None, de_mas) } else { (de_mas, None) };
        // Una hebra azul recorre el borde del hueco en el que estás.
        let borde = if activo && !solo { t.azul() } else { t.hebra() };
        let archivos = if let Puesto::Archivos(pestanas, _) = puesto { Some(pestanas) } else { None };
        let de_paso = archivos.filter(|pestanas| pestanas.todas()[0].de_paso).map(|pestanas| pestanas.activa().clone());
        div()
            .id(("cabecera", id))
            .group("cabecera")
            .relative()
            .h_flex()
            .flex_none()
            .h(px(40.))
            .pl_4()
            .pr_2()
            .gap_2()
            .on_aux_click(cx.listener(move |este, clic: &ClickEvent, window, cx| {
                if clic.is_middle_click() {
                    este.cierra_hueco(id, window, cx);
                }
            }))
            .when_some(de_paso.clone(), |fila, archivo| {
                fila.on_click(cx.listener(move |este, clic: &ClickEvent, _, cx| {
                    if clic.click_count() > 1 {
                        este.se_queda(&archivo);
                        este.guarda(cx);
                    }
                }))
            })
            .child(div().h_flex().justify_center().w(px(22.)).flex_none().child(dibujo))
            .child(
                // Lo que no cabe salta al renglón de abajo, que no se ve.
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .content_start()
                    .gap_x_2()
                    .min_w_0()
                    .h(RENGLON)
                    .line_height(RENGLON)
                    .overflow_hidden()
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .when(de_paso.is_some(), |titulo| titulo.italic())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if activo { t.lana() } else { t.lana_media() })
                            .child(titulo),
                    )
                    .children(de_mas.map(|texto| {
                        div().max_w_full().truncate().text_sm().text_color(t.lana_tenue()).child(texto)
                    })),
            )
            .children(que_se_vea.map(|texto| div().flex_none().text_sm().text_color(t.lana_tenue()).child(texto)))
            .children(importa.map(|(texto, color)| div().flex_none().text_sm().text_color(color).child(texto)))
            .child(div().flex_1())
            .children(archivos.and_then(|pestanas| boton_de_guardar(id, pestanas.activa(), cx)))
            .when_some(if let Puesto::Hilo(hilo) = puesto { Some(*hilo) } else { None }, |fila, hilo| {
                let este = cx.entity().downgrade();
                let copia = self.guardado(hilo).and_then(|hilo| Self::copia_de(hilo, cx)).cloned();
                let cabe = self.columna_de_un_hueco(id).is_some_and(|cual| self.lo_que_miden(cx)[cual] >= px(480.));
                let conmutador = self.conmutador(id, hilo, cabe, cx);
                fila.children(conmutador)
                    .children(copia.map(|copia| {
                    let varias = Copias::del_encargo(copia.encargo, cx).len() > 1;
                    Button::new(("copia", id))
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(IconName::GitCompareArrows))
                        .label(if varias { "Comparar" } else { "Ver su copia" })
                        .tooltip(if varias {
                            "Ver juntas las copias del proyecto y quedarte con una"
                        } else {
                            "Ver lo que ha cambiado en su copia y quedarte con ello"
                        })
                        .on_click(cx.listener(move |este, _, window, cx| {
                            este.compara(copia.encargo, Some(&copia.raiz), window, cx);
                        }))
                }))
                .child(
                    boton(("mas", id), IconName::Ellipsis, "Más cosas de este hilo").dropdown_menu_with_anchor(
                        Anchor::TopRight,
                        move |menu, _, cx| Self::menu_de_un_hilo(menu, este.clone(), hilo, cx),
                    ),
                )
            })
            .child(
                boton(("cierra", id), IconName::X, "Cerrar este panel (Ctrl W)")
                    .on_click(cx.listener(move |este, _, window, cx| este.cierra_hueco(id, window, cx))),
            )
            .child(div().absolute().left_0().right_0().bottom_0().h(px(1.)).bg(borde))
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
            menu.item(haz("Mover a la izquierda", IconName::ArrowLeft, |este, id, window, cx| este.mueve_hilo(id, false, window, cx)))
                .item(haz("Mover a la derecha", IconName::ArrowRight, |este, id, window, cx| este.mueve_hilo(id, true, window, cx)))
        } else {
            menu.item(haz("Abrir al lado", IconName::Columns2, |este, id, window, cx| este.abre_hilo(id, true, window, cx)))
        };
        menu.item(haz("Cambiar el nombre", IconName::PencilLine, |este, id, window, cx| este.empieza_a_renombrar(id, window, cx)))
            .separator()
            .item(haz("Quitar de la lista", IconName::Trash, |este, id, window, cx| este.quita_hilo(id, window, cx)).danger())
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
            .child(div().flex_1().text_sm().text_color(t.lana_media()).child("Este terminal se ha cerrado."))
            .child(Button::new(("fuera", id)).small().ghost().label("Quitarlo").on_click(
                cx.listener(move |este, _, window, cx| este.quita_hilo(id, window, cx)),
            ))
            .child(Button::new(("otra-vez", id)).primary().small().label("Abrirlo otra vez").on_click(cx.listener(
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

