// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una imagen del chat a toda la ventana, con la duna oscurecida detrás. Se acerca con la rueda hacia donde está el
//! ratón, se arrastra, y de una se pasa a las demás del mismo chat. Nada se trae de internet: lo que enseña ya está en
//! este ordenador.

mod grande;
mod mira;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Sizable as _, StyledExt as _, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::capas;
use crate::efectos;
use crate::idioma::t;
use crate::imagenes::Una;
use crate::piezas::boton;
use crate::tema::{ConTintes as _, esquina};
use grande::{Grande, para_copiar, para_guardar};
use mira::{Mira, PASO, Punto};

actions!(visor, [Cierra, Anterior, Siguiente, Acerca, Aleja, Entera, Copia, Guarda]);

/// Lo que mide la barra de arriba, como la de la mesa.
const BARRA: f32 = 46.;
/// Cuánto deja ver de la duna: poco, para que lo que se mire sea la imagen.
const VELO: f32 = 0.72;
/// Un segundo clic tan seguido es de quien ha abierto la imagen con dos.
const RECIEN: Duration = Duration::from_millis(450);

pub fn teclas() -> Vec<KeyBinding> {
    const AQUI: Option<&str> = Some("Visor");
    vec![
        KeyBinding::new("escape", Cierra, AQUI),
        KeyBinding::new("left", Anterior, AQUI),
        KeyBinding::new("right", Siguiente, AQUI),
        KeyBinding::new("ctrl-+", Acerca, AQUI),
        KeyBinding::new("ctrl-=", Acerca, AQUI),
        KeyBinding::new("ctrl--", Aleja, AQUI),
        KeyBinding::new("ctrl-0", Entera, AQUI),
        KeyBinding::new("ctrl-c", Copia, AQUI),
        KeyBinding::new("ctrl-s", Guarda, AQUI),
    ]
}

pub enum AvisoVisor {
    Cierra,
}

enum Abierta {
    Abriendo,
    Lista(Grande),
    NoSePuede,
}

/// Lo que se lleva pulsado el ratón.
struct Pulsada {
    ultimo: Punto,
    en_la_imagen: bool,
    ha_arrastrado: bool,
}

pub struct Visor {
    unas: Vec<Una>,
    cual: usize,
    abierta: Abierta,
    mira: Mira,
    pulsada: Option<Pulsada>,
    desde: Instant,
    /// Lo que se acaba de hacer con ella, dicho un momento.
    dicho: Option<&'static str>,
    foco: FocusHandle,
    abre: Task<()>,
    hace: Task<()>,
}

impl EventEmitter<AvisoVisor> for Visor {}

impl Focusable for Visor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

fn punto(punto: Point<Pixels>) -> Punto {
    (punto.x.into(), f32::from(punto.y) - BARRA)
}

/// El sitio de la imagen: la ventana entera menos la barra.
fn sitio(window: &Window) -> Punto {
    let mide = window.viewport_size();
    (mide.width.into(), (f32::from(mide.height) - BARRA).max(1.))
}

impl Visor {
    pub fn nuevo(unas: Vec<Una>, cual: usize, cx: &mut Context<Self>) -> Self {
        cx.on_release(|este, cx| este.suelta(None, cx)).detach();
        let mut este = Self {
            cual: cual.min(unas.len().saturating_sub(1)),
            unas,
            abierta: Abierta::Abriendo,
            mira: Mira::entera((1., 1.)),
            pulsada: None,
            desde: Instant::now(),
            dicho: None,
            foco: cx.focus_handle(),
            abre: Task::ready(()),
            hace: Task::ready(()),
        };
        este.abre_la_suya(cx);
        este
    }

    fn suelta(&mut self, window: Option<&mut Window>, cx: &mut App) {
        if let Abierta::Lista(grande) = std::mem::replace(&mut self.abierta, Abierta::Abriendo) {
            grande.suelta(window, cx);
        }
    }

    fn abre_la_suya(&mut self, cx: &mut Context<Self>) {
        let Some(de) = self.unas.get(self.cual).map(|una| una.de.clone()) else { return };
        let pinta = cx.svg_renderer();
        let abre = cx.background_spawn(async move { Grande::abre(&de, &pinta) });
        self.abre = cx.spawn(async move |este, cx| {
            let grande = abre.await;
            este.update(cx, |este, cx| {
                este.abierta = grande.map_or(Abierta::NoSePuede, |grande| {
                    este.mira = Mira::entera(grande.mide);
                    Abierta::Lista(grande)
                });
                cx.notify();
            })
            .ok();
        });
    }

    /// A la de al lado. Con varias da la vuelta.
    fn pasa(&mut self, adelante: bool, window: &mut Window, cx: &mut Context<Self>) {
        let cuantas = self.unas.len();
        if cuantas < 2 {
            return;
        }
        self.cual = (self.cual + if adelante { 1 } else { cuantas - 1 }) % cuantas;
        self.suelta(Some(window), cx);
        (self.pulsada, self.dicho) = (None, None);
        self.abre_la_suya(cx);
        cx.notify();
    }

    fn esta_lista(&self) -> bool {
        matches!(self.abierta, Abierta::Lista(_))
    }

    fn un_paso(&mut self, mas: bool, window: &Window, cx: &mut Context<Self>) {
        if self.esta_lista() {
            self.mira.da_un_paso(mas, sitio(window));
            cx.notify();
        }
    }

    fn entera(&mut self, cx: &mut Context<Self>) {
        if let Abierta::Lista(grande) = &self.abierta {
            self.mira = Mira::entera(grande.mide);
            cx.notify();
        }
    }

    fn con_la_rueda(&mut self, rueda: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        /// Lo que Windows llama un golpe de rueda, en renglones y en puntos.
        const RENGLONES: f32 = 3.;
        const PUNTOS: f32 = 100.;
        let golpes = match rueda.delta {
            ScrollDelta::Lines(cuanto) => cuanto.y / RENGLONES,
            ScrollDelta::Pixels(cuanto) => f32::from(cuanto.y) / PUNTOS,
        };
        if golpes != 0. && self.esta_lista() {
            self.mira.acerca(PASO.powf(golpes.clamp(-4., 4.)), punto(rueda.position), sitio(window));
            cx.notify();
        }
    }

    fn al_pulsar(&mut self, clic: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.desde.elapsed() < RECIEN {
            return;
        }
        let (aqui, sitio) = (punto(clic.position), sitio(window));
        let en_la_imagen = self.esta_lista() && self.mira.caja(sitio).dentro(aqui);
        if en_la_imagen && clic.click_count == 2 {
            self.mira.alterna(aqui, sitio);
            self.pulsada = None;
        } else {
            self.pulsada = Some(Pulsada { ultimo: aqui, en_la_imagen, ha_arrastrado: false });
        }
        cx.notify();
    }

    fn al_mover(&mut self, mueve: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        /// Menos que esto es el pulso de la mano.
        const PULSO: f32 = 4.;
        let Some(pulsada) = &mut self.pulsada else { return };
        if mueve.pressed_button != Some(MouseButton::Left) {
            self.pulsada = None;
            return cx.notify();
        }
        let aqui = punto(mueve.position);
        let va = (aqui.0 - pulsada.ultimo.0, aqui.1 - pulsada.ultimo.1);
        if !pulsada.ha_arrastrado && va.0.hypot(va.1) < PULSO {
            return;
        }
        (pulsada.ha_arrastrado, pulsada.ultimo) = (true, aqui);
        if pulsada.en_la_imagen {
            self.mira.arrastra(va, sitio(window));
            cx.notify();
        }
    }

    /// Un clic fuera de la imagen cierra.
    fn al_soltar(&mut self, cx: &mut Context<Self>) {
        let Some(pulsada) = self.pulsada.take() else { return };
        if !pulsada.en_la_imagen && !pulsada.ha_arrastrado {
            cx.emit(AvisoVisor::Cierra);
        }
        cx.notify();
    }

    /// Las que se pulsan solas, sin Ctrl. Van por la letra que escriben: dónde están depende del teclado.
    fn con_una_tecla(&mut self, tecla: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let suya = &tecla.keystroke;
        if suya.modifiers.control || suya.modifiers.alt || suya.modifiers.platform {
            return;
        }
        match suya.key_char.as_deref().unwrap_or(&suya.key) {
            "+" | "=" => self.un_paso(true, window, cx),
            "-" => self.un_paso(false, window, cx),
            "0" => self.entera(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    // -----------------------------------------------------------------------------------------
    // Llevársela

    fn dice(&mut self, dicho: &'static str, cx: &mut Context<Self>) {
        self.dicho = Some(dicho);
        cx.notify();
        self.hace = cx.spawn(async move |este, cx| {
            cx.background_executor().timer(Duration::from_millis(2200)).await;
            este.update(cx, |este, cx| {
                este.dicho = None;
                cx.notify();
            })
            .ok();
        });
    }

    fn copia(&mut self, cx: &mut Context<Self>) {
        let Some(de) = self.unas.get(self.cual).map(|una| una.de.clone()) else { return };
        let pinta = cx.svg_renderer();
        let hace = cx.background_spawn(async move { para_copiar(&de, &pinta) });
        self.hace = cx.spawn(async move |este, cx| {
            let png = hace.await;
            este.update(cx, |este, cx| match png {
                Some(png) => {
                    al_portapapeles(png, cx);
                    este.dice(t!("Copiada"), cx);
                }
                None => este.dice(t!("No se ha podido copiar"), cx),
            })
            .ok();
        });
    }

    fn guarda(&mut self, cx: &mut Context<Self>) {
        let Some(una) = self.unas.get(self.cual).cloned() else { return };
        let lee = cx.background_spawn(async move { para_guardar(&una.de).map(|(bytes, acaba)| (bytes, con_su_final(&una.nombre, acaba))) });
        let carpeta = self.unas[self.cual].archivo.as_deref().and_then(Path::parent).map_or_else(las_imagenes, Path::to_path_buf);
        self.hace = cx.spawn(async move |este, cx| {
            let Some((bytes, nombre)) = lee.await else {
                este.update(cx, |este, cx| este.dice(t!("No se ha podido guardar"), cx)).ok();
                return;
            };
            // En las pruebas nadie puede manejar esa ventana de Windows, y saldría en la pantalla de quien esté trabajando.
            let donde = if cfg!(feature = "manejo") {
                Some(crate::guardado::sitio().join(nombre))
            } else {
                let Ok(pide) = este.update(cx, |_, cx| cx.prompt_for_new_path(&carpeta, Some(&nombre))) else { return };
                pide.await.ok().and_then(Result::ok).flatten()
            };
            let Some(donde) = donde else { return };
            let va = cx.background_spawn(async move { std::fs::write(donde, bytes).is_ok() }).await;
            este.update(cx, |este, cx| este.dice(if va { t!("Guardada") } else { t!("No se ha podido guardar") }, cx)).ok();
        });
    }

    // -----------------------------------------------------------------------------------------
    // Cómo se ve

    fn barra(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = cx.t();
        let una = &self.unas[self.cual];
        let sitio = sitio(window);
        let (lista, entera) = (self.esta_lista(), self.mira.se_ve_entera());
        let estrecha = sitio.0 < 760.;
        let tenue = |dicho: String| div().flex_none().text_sm().text_color(t.lana_tenue()).child(dicho);
        let mide = if let Abierta::Lista(grande) = &self.abierta { Some(grande.mide) } else { None };
        let suyo = una.archivo.clone().filter(|ruta| ruta.is_file());
        let cien = format!("{} %", (self.mira.escala(sitio) * 100.).round());
        TitleBar::new().h(px(BARRA)).border_b_0().child(
            div()
                .h_flex()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .h_full()
                .gap_1()
                .pl_3()
                .pr_3()
                .child(capas::sitio_de_la_barra())
                .child(
                    div()
                        .h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_3()
                        .child(div().min_w_0().truncate().text_color(t.lana()).child(una.nombre.clone()))
                        .when(self.unas.len() > 1, |fila| fila.child(tenue(t!("{} de {}", self.cual + 1, self.unas.len()))))
                        .children(mide.filter(|_| !estrecha).map(|(ancho, alto)| tenue(format!("{ancho} × {alto}"))))
                        .children(self.dicho.map(|dicho| div().flex_none().text_sm().text_color(t.azul_letra()).child(dicho))),
                )
                .child(
                    boton("aleja", IconName::Minus, t!("Alejar (−)"))
                        .disabled(!lista || entera)
                        .on_click(cx.listener(|este, _, window, cx| este.un_paso(false, window, cx))),
                )
                .child(
                    Button::new("entera")
                        .ghost()
                        .small()
                        .w(px(62.))
                        .disabled(!lista)
                        .tooltip(t!("Verla entera (0)"))
                        .child(div().text_color(t.lana_media()).child(if lista { cien } else { "…".into() }))
                        .on_click(cx.listener(|este, _, _, cx| este.entera(cx))),
                )
                .child(
                    boton("acerca", IconName::Plus, t!("Acercar (+)"))
                        .disabled(!lista || !self.mira.puede_mas(sitio))
                        .on_click(cx.listener(|este, _, window, cx| este.un_paso(true, window, cx))),
                )
                .child(div().w(px(10.)).flex_none())
                .child(
                    boton("copia", IconName::Copy, t!("Copiar la imagen (Ctrl C)"))
                        .disabled(!lista)
                        .on_click(cx.listener(|este, _, _, cx| este.copia(cx))),
                )
                .child(
                    boton("guarda", IconName::Download, t!("Guardar como… (Ctrl S)"))
                        .disabled(!lista)
                        .on_click(cx.listener(|este, _, _, cx| este.guarda(cx))),
                )
                .children(suyo.map(|ruta| {
                    boton("carpeta", IconName::FolderOpen, t!("Enseñar en su carpeta")).on_click(move |_, _, cx| {
                        if !cfg!(feature = "manejo") {
                            cx.reveal_path(&ruta);
                        }
                    })
                }))
                .child(
                    boton("cierra", IconName::X, t!("Volver al chat (Esc)")).on_click(cx.listener(|_, _, _, cx| cx.emit(AvisoVisor::Cierra))),
                ),
        )
    }

    fn la_imagen(&self, window: &Window, cx: &App) -> AnyElement {
        let t = cx.t();
        let dice = |dicho: &'static str| {
            div().h_flex().size_full().justify_center().text_color(t.lana_media()).child(dicho).into_any_element()
        };
        let grande = match &self.abierta {
            Abierta::Abriendo => return Empty.into_any_element(),
            Abierta::NoSePuede => return dice(t!("Esta imagen no se puede abrir: es enorme o está estropeada.")),
            Abierta::Lista(grande) => grande,
        };
        let caja = self.mira.caja(sitio(window));
        let Some(imagen) = grande.para(caja.ancho * window.scale_factor()) else { return Empty.into_any_element() };
        let marco = div()
            .absolute()
            .left(px(caja.x))
            .top(px(caja.y))
            .w(px(caja.ancho))
            .h(px(caja.alto))
            .child(
                img(ImageSource::Render(imagen))
                    .size_full()
                    .object_fit(ObjectFit::Fill)
                    .when(self.mira.se_ve_entera(), |imagen| imagen.rounded(esquina(6.))),
            );
        if cx.reduce_motion() {
            return marco.into_any_element();
        }
        let id = SharedString::from(format!("grande-{}", self.unas[self.cual].clave));
        let aparece = Animation::new(Duration::from_millis(180));
        marco.with_animation(id, aparece, |marco, va| marco.opacity(efectos::frena(va))).into_any_element()
    }

    fn flecha(&self, adelante: bool, cx: &mut Context<Self>) -> Div {
        let (id, icono, nombre) = match adelante {
            true => ("siguiente", IconName::ChevronRight, t!("La siguiente (→)")),
            false => ("anterior", IconName::ChevronLeft, t!("La anterior (←)")),
        };
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .h_flex()
            .map(|sitio| if adelante { sitio.right(px(12.)) } else { sitio.left(px(12.)) })
            // Que sobre una imagen clara también se vea, y que pulsarla no cuente como pulsar fuera.
            .child(
                div()
                    .occlude()
                    .rounded_full()
                    .bg(cx.t().pano().opacity(0.55))
                    .child(boton(id, icono, nombre).large().on_click(cx.listener(move |este, _, window, cx| este.pasa(adelante, window, cx)))),
            )
    }
}

/// Donde Windows guarda las imágenes, para empezar a buscar sitio por ahí.
fn las_imagenes() -> PathBuf {
    let casa = crate::ias::casa().unwrap_or_default();
    Some(casa.join("Pictures")).filter(|carpeta| carpeta.is_dir()).unwrap_or(casa)
}

/// «pan.png» ya lo dice; «Tu imagen» necesita el final.
fn con_su_final(nombre: &str, acaba: &str) -> String {
    if crate::imagenes::es_imagen(nombre) { nombre.into() } else { format!("{nombre}.{acaba}") }
}

/// En las pruebas va a un archivo, como lo demás que se copia: el portapapeles es de quien usa el ordenador.
fn al_portapapeles(png: Vec<u8>, cx: &mut App) {
    if cfg!(feature = "manejo") {
        let sitio = crate::guardado::sitio();
        std::fs::write(sitio.join("copiado.txt"), t!("Una imagen en PNG, de {} KB", png.len().div_ceil(1000))).ok();
        return;
    }
    cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, png)));
}

impl Render for Visor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let varias = self.unas.len() > 1;
        let se_arrastra = self.esta_lista() && self.mira.se_arrastra(sitio(window));
        let agarrada = self.pulsada.as_ref().is_some_and(|pulsada| pulsada.en_la_imagen);
        div()
            .v_flex()
            .size_full()
            .bg(cx.t().fondo(VELO))
            .key_context("Visor")
            .track_focus(&self.foco)
            .on_action(cx.listener(|_, _: &Cierra, _, cx| cx.emit(AvisoVisor::Cierra)))
            .on_action(cx.listener(|este, _: &Anterior, window, cx| este.pasa(false, window, cx)))
            .on_action(cx.listener(|este, _: &Siguiente, window, cx| este.pasa(true, window, cx)))
            .on_action(cx.listener(|este, _: &Acerca, window, cx| este.un_paso(true, window, cx)))
            .on_action(cx.listener(|este, _: &Aleja, window, cx| este.un_paso(false, window, cx)))
            .on_action(cx.listener(|este, _: &Entera, _, cx| este.entera(cx)))
            .on_action(cx.listener(|este, _: &Copia, _, cx| este.copia(cx)))
            .on_action(cx.listener(|este, _: &Guarda, _, cx| este.guarda(cx)))
            .on_key_down(cx.listener(Self::con_una_tecla))
            .on_mouse_move(cx.listener(Self::al_mover))
            .child(self.barra(window, cx))
            .child(
                div()
                    .id("la-imagen")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .when(se_arrastra, |sitio| if agarrada { sitio.cursor_grabbing() } else { sitio.cursor_grab() })
                    .on_scroll(cx.listener(Self::con_la_rueda))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::al_pulsar))
                    .on_mouse_up(MouseButton::Left, cx.listener(|este, _, _, cx| este.al_soltar(cx)))
                    .child(self.la_imagen(window, cx))
                    .when(varias, |sitio| sitio.child(self.flecha(false, cx)).child(self.flecha(true, cx))),
            )
    }
}

#[cfg(test)]
mod pruebas {
    use super::con_su_final;

    #[test]
    fn la_que_no_tiene_nombre_de_archivo_lleva_su_final() {
        assert_eq!(con_su_final("pan.PNG", "png"), "pan.PNG");
        assert_eq!(con_su_final("Tu imagen", "jpg"), "Tu imagen.jpg");
    }
}
