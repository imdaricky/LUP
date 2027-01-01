// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El pie de la conversación: lo que haya que decir, lo que espera turno, el sitio de la hebra y el cuadro de
//! escribir.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use base64::Engine as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Escape, IndentInline, MoveDown, MoveUp, Paste, Textarea, TextareaState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::piezas::ANCHO;
use super::{Conversacion, Hoja, Recado};
use crate::efectos::{self, FRANJA, FRANJA_BAJA, Viva};
use crate::flotante::ancho_en_un_cuadro;
use crate::hilo::Estado;
use crate::ias::{Habla, Ia};
use crate::esquema::CONTEXTO as EN_EL_ESQUEMA;
use crate::marcar::CONTEXTO;
use crate::motor::{ClasePermiso, Imagen, lee_a_mitad};
use crate::piezas::{boton, duracion};
use crate::sugerencias::nombrado;
use crate::tema::ConTintes as _;

/// Cómo lo llama Claude Code, su nombre, lo que explica y su dibujo.
pub type Modo = (&'static str, &'static str, &'static str, IconName);

pub use crate::motor::SIN_PREGUNTAR;

const PREGUNTA_ANTES: Modo =
    ("default", "Pregunta antes", "Pide permiso para cambiar archivos y ejecutar órdenes", IconName::Hand);
const NO_PREGUNTA: Modo =
    (SIN_PREGUNTAR, "No pregunta nada", "Hace lo que crea, también borrar. Solo si te fías", IconName::ShieldOff);

/// Cuánta mano se le da. Las palabras son las de Claude Code; Codex las traduce a las suyas.
const MODOS: [Modo; 4] = [
    PREGUNTA_ANTES,
    ("acceptEdits", "Edita sin preguntar", "Cambia, mueve y borra archivos de la carpeta. Pregunta lo demás", IconName::PencilLine),
    ("plan", "Solo planea", "Lee y propone, sin tocar nada", IconName::Map),
    NO_PREGUNTA,
];
/// De las demás no se sabe si entienden esas palabras. Lo que sí se puede es contestarles que sí a todo.
const SI_PREGUNTA_O_NO: [Modo; 2] = [PREGUNTA_ANTES, NO_PREGUNTA];

/// Entre cuáles se elige con esa IA.
pub fn modos(ia: Ia) -> &'static [Modo] {
    match ia.ficha().habla {
        Habla::Claude | Habla::Codex => &MODOS,
        // Habla la lengua común, y además tiene los mismos modos con casi los mismos nombres.
        Habla::Comun(_) if ia == Ia::Antigravity => &MODOS,
        Habla::Comun(_) => &SI_PREGUNTA_O_NO,
        Habla::SoloTerminal => &[],
    }
}

/// Si a esa IA se le dice en qué modo va. A las que no, solo les contesta Lup a los permisos.
pub fn se_le_dice_el_modo(ia: Ia) -> bool {
    modos(ia).len() > SI_PREGUNTA_O_NO.len()
}

/// Con varias a la vez, los de la que más tenga.
pub fn modos_de(ias: &[Ia]) -> &'static [Modo] {
    ias.iter().map(|ia| modos(*ia)).max_by_key(|modos| modos.len()).unwrap_or_default()
}

pub fn modo_con(valor: &str) -> &'static Modo {
    MODOS.iter().find(|modo| modo.0 == valor).unwrap_or(&MODOS[0])
}

/// El que de verdad tendrá esa IA si se elige este: si no lo entiende, pregunta antes.
pub fn modo_para(ia: Ia, valor: &str) -> &'static str {
    modos(ia).iter().find(|modo| modo.0 == valor).unwrap_or(&PREGUNTA_ANTES).0
}

/// El botón que dice cuánta mano se le da. `abierta`, si ya cuelga de él la lista para cambiarla.
pub fn boton_de_modo(valor: &str, abierta: bool) -> Button {
    let (_, nombre, _, icono) = *modo_con(valor);
    Button::new("modo")
        .ghost()
        .small()
        .icon(Icon::new(icono))
        .label(nombre)
        .aria_expanded(abierta)
        .when(!abierta, |boton| boton.tooltip("Cuánta mano le das"))
}

/// Donde van los botones de la izquierda de un cuadro de escribir. En una columna estrecha se recortan estos, y no los
/// de la derecha. Lo que se sale por los bordes es para el aro del teclado, que va por fuera de cada botón.
pub fn a_la_izquierda() -> Div {
    const ARO: Pixels = px(3.);
    div().h_flex().flex_1().min_w_0().overflow_x_hidden().gap_1().pl(ARO).py(ARO).ml(-ARO).my(-ARO)
}

#[derive(Clone)]
pub struct Adjunto(pub Arc<Image>);

impl Adjunto {
    /// Una imagen del portapapeles. Las que ninguna IA lee se pasan a PNG.
    pub fn de_imagen(imagen: &Image) -> Option<Self> {
        let vale = matches!(
            imagen.format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Webp | ImageFormat::Gif
        );
        if vale {
            return Some(Self(Arc::new(imagen.clone())));
        }
        let mut png = std::io::Cursor::new(Vec::new());
        image::load_from_memory(&imagen.bytes).ok()?.write_to(&mut png, image::ImageFormat::Png).ok()?;
        Some(Self(Arc::new(Image::from_bytes(ImageFormat::Png, png.into_inner()))))
    }

    pub fn de_archivo(ruta: &Path) -> Option<Self> {
        let formato = match ruta.extension()?.to_str()?.to_lowercase().as_str() {
            "png" => ImageFormat::Png,
            "jpg" | "jpeg" => ImageFormat::Jpeg,
            "webp" => ImageFormat::Webp,
            "gif" => ImageFormat::Gif,
            "bmp" => ImageFormat::Bmp,
            _ => return None,
        };
        Self::de_imagen(&Image::from_bytes(formato, std::fs::read(ruta).ok()?))
    }

    /// Lo que haya de imágenes en el portapapeles, copiadas o como archivos.
    pub fn del_portapapeles(cosa: &ClipboardItem) -> Vec<Self> {
        cosa.entries()
            .iter()
            .flat_map(|entrada| match entrada {
                ClipboardEntry::Image(imagen) => Self::de_imagen(imagen).into_iter().collect(),
                ClipboardEntry::ExternalPaths(rutas) => {
                    rutas.paths().iter().filter_map(|ruta| Self::de_archivo(ruta)).collect::<Vec<_>>()
                }
                ClipboardEntry::String(_) => vec![],
            })
            .collect()
    }

    pub fn para_mandar(&self) -> Imagen {
        Imagen {
            tipo: self.0.format.mime_type().into(),
            base64: base64::engine::general_purpose::STANDARD.encode(&self.0.bytes),
        }
    }

    pub fn miniatura(&self, ix: usize, cx: &App) -> Stateful<Div> {
        div()
            .id(("adjunto", ix))
            .size(px(52.))
            .rounded(crate::tema::esquina(7.))
            .overflow_hidden()
            .border_1()
            .border_color(cx.t().hebra())
            .child(img(self.0.clone()).size_full().object_fit(ObjectFit::Cover))
    }
}

/// Pone en un cuadro lo que se dejó a medio escribir, con el cursor detrás. No cuenta como escribir: por eso no se
/// despierta a ninguna IA.
pub fn recupera(borrador: &str, entrada: &Entity<TextareaState>, window: &mut Window, cx: &mut App) {
    if !borrador.is_empty() {
        entrada.update(cx, |entrada, cx| {
            entrada.set_value(borrador.to_string(), window, cx);
            entrada.set_selected_range(borrador.len()..borrador.len(), cx);
        });
    }
}

/// En un solo texto: lo que aún no ha leído y, detrás, lo del cuadro.
fn sin_mandar<'a>(sin_leer: impl Iterator<Item = &'a Recado>, cuadro: &'a str) -> String {
    let textos = sin_leer.map(|recado| recado.texto.as_str()).chain([cuadro]);
    textos.filter(|texto| !texto.trim().is_empty()).collect::<Vec<_>>().join("\n\n")
}

impl Conversacion {
    /// Lo que hay escrito y sin mandar.
    pub fn escrito(&self, cx: &App) -> String {
        let cuadro = self.entrada.read(cx).value();
        sin_mandar(self.los_sin_leer(), &cuadro)
    }

    fn los_sin_leer(&self) -> impl Iterator<Item = &Recado> {
        self.de_camino.recados().chain(&self.cola)
    }

    /// Las que hay puestas y sin mandar.
    pub fn imagenes(&self) -> usize {
        self.adjuntos.len() + self.los_sin_leer().map(|recado| recado.adjuntos.len()).sum::<usize>()
    }

    /// La hebra nota cada letra, a la altura del cursor.
    pub(super) fn pellizca(&mut self, cx: &mut Context<Self>) {
        let entrada = self.entrada.read(cx);
        let algo = !entrada.value().trim().is_empty();
        let cursor = entrada.prepaint_caret_geometry().map(|sitio| f32::from(sitio.cursor_bounds().left()));
        self.hebra.update(cx, |hebra, cx| hebra.escribe(cursor, algo, cx));
    }

    pub(super) fn ha_escrito(&mut self, cx: &mut Context<Self>) {
        // Al empezar a escribir se va despertando la IA, para que conteste antes.
        let dormida = self.motor.is_none() && !self.se_resiste;
        let vacio = self.entrada.read(cx).value().is_empty();
        if !vacio && dormida && crate::ias::Instaladas::de(self.hilo.ia, cx).is_some() {
            self.arranca(cx);
        }
        cx.notify();
    }

    pub(super) fn sube(&mut self, _: &MoveUp, window: &mut Window, cx: &mut Context<Self>) {
        self.mueve_la_eleccion(-1, window, cx);
    }

    pub(super) fn baja(&mut self, _: &MoveDown, window: &mut Window, cx: &mut Context<Self>) {
        self.mueve_la_eleccion(1, window, cx);
    }

    fn mueve_la_eleccion(&mut self, paso: isize, window: &Window, cx: &mut Context<Self>) {
        if self.sugerencias.update(cx, |lista, cx| lista.mueve(paso, window, cx)) {
            cx.stop_propagation();
        }
    }

    pub(super) fn acepta(&mut self, intro: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if intro.shift {
            return;
        }
        // La misma pulsación que manda un mensaje no puede contestar a lo que salga después.
        if !self.tecla.nueva(Instant::now()) {
            cx.stop_propagation();
            return;
        }
        // Es para la lista de los modelos, o para el globo del medidor o el del móvil.
        if self.hay_algo_abierto() {
            return;
        }
        // Escribir y dar a Intro con unas preguntas delante es contestarlas.
        let preguntan = matches!(self.permisos.front().map(|p| &p.clase), Some(ClasePermiso::Preguntas(_)));
        if !intro.secondary && self.sugerencias.update(cx, |lista, cx| lista.intro(window, cx)) {
            cx.stop_propagation();
        } else if preguntan || (intro.secondary && !self.permisos.is_empty()) {
            self.da_permiso(window, cx);
            cx.stop_propagation();
        }
    }

    fn hay_algo_abierto(&self) -> bool {
        self.selector.is_some() || self.medidor.abierto() || self.movil.abierto()
    }

    pub(super) fn acepta_con_tabulador(&mut self, _: &IndentInline, window: &mut Window, cx: &mut Context<Self>) {
        if self.hay_algo_abierto() {
            return;
        }
        // El que elige de la lista, si se queda apretado, no se va del cuadro.
        let nueva = self.tecla.nueva(Instant::now());
        if nueva && !self.sugerencias.update(cx, |lista, cx| lista.tabulador(window, cx)) {
            window.focus_next(cx);
        }
        cx.stop_propagation();
    }

    pub(super) fn escapa(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        if self.hay_algo_abierto() {
            // Lo cierra. Si se queda apretada, que no pare también lo que esté haciendo.
            self.tecla.nueva(Instant::now());
            return;
        }
        self.deja(window, cx);
        cx.stop_propagation();
    }

    /// Esc: quita la lista o lo marcado, dice que no o para, lo primero que haya.
    pub(super) fn deja(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tecla.nueva(Instant::now()) {
            return;
        }
        if self.sugerencias.update(cx, |lista, cx| lista.escapa(window, cx)) || self.marcado.desmarca(cx) {
            return;
        }
        if !self.permisos.is_empty() {
            self.niega(window, cx);
        } else if self.deja_lo_de_volver(window, cx) || self.quita_lo_del_lobo(cx) {
            // Una cosa cada vez: con otro Esc, lo siguiente.
        } else if !self.se_ve_lo_hablado() {
            self.vuelve_a_la_hoja(window, cx);
        } else if self.se_ve_el_esquema() {
            self.pon(Hoja::Chat, window, cx);
        } else {
            self.para(cx);
        }
    }

    /// Al pulsar en la conversación o en el esquema, el teclado es suyo, para poder copiar o ir de uno a otro. Si se escribe, va al cuadro. Con el teclado
    /// en uno de sus botones, el Intro y el espacio lo pulsan.
    pub(super) fn escribe_desde_fuera(&mut self, suceso: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let en_la_charla = window
            .context_stack()
            .last()
            .is_some_and(|contexto| contexto.contains(CONTEXTO) || (contexto.contains(EN_EL_ESQUEMA) && self.se_ve_el_esquema()));
        let (letra, orden) = (letra_de(suceso), orden_de(&suceso.keystroke));
        let pulsa = matches!(suceso.keystroke.key.as_str(), "enter" | "space") && !self.marcado.tiene_el_foco(window);
        if !en_la_charla || pulsa || (letra.is_none() && orden.is_none()) {
            return;
        }
        self.marcado.desmarca(cx);
        // Al irse el teclado del cuadro, su lista dejó de verse: que no elija nada al volver.
        self.sugerencias.update(cx, |lista, cx| lista.cierra(cx));
        self.entrada.update(cx, |entrada, cx| {
            entrada.focus(window, cx);
            if let Some(Letra::Entera(letra)) = letra {
                cx.stop_propagation();
                entrada.insert(letra, window, cx);
            }
        });
        if let Some(orden) = orden {
            cx.stop_propagation();
            window.dispatch_action(orden, cx);
        }
    }

    fn pega(&mut self, cosa: &ClipboardItem, cx: &mut Context<Self>) -> bool {
        let imagenes = Adjunto::del_portapapeles(cosa);
        let hay = !imagenes.is_empty();
        self.adjuntos.extend(imagenes);
        cx.notify();
        hay
    }

    fn suelta(&mut self, rutas: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        for ruta in rutas.paths() {
            if let Some(imagen) = Adjunto::de_archivo(ruta) {
                self.adjuntos.push(imagen);
                continue;
            }
            let corta = crate::piezas::ruta_corta(&ruta.to_string_lossy(), &self.hilo.proyecto);
            self.entrada.update(cx, |entrada, cx| entrada.insert(format!("{} ", nombrado(&corta)), window, cx));
        }
        cx.notify();
    }

    fn elige_archivos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // En las pruebas nadie puede manejar esa ventana de Windows, y saldría en la pantalla de quien esté trabajando.
        if cfg!(feature = "manejo") {
            return;
        }
        let pide = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Adjuntar".into()),
        });
        cx.spawn_in(window, async move |este, cx| {
            if let Ok(Ok(Some(rutas))) = pide.await {
                este.update_in(cx, |este, window, cx| este.suelta(&ExternalPaths(rutas.into()), window, cx)).ok();
            }
        })
        .detach();
    }

    /// Lo que se lee en el cuadro vacío, según lo ancha que sea la columna.
    pub(super) fn invitacion(&self, window: &Window, cx: &App) -> SharedString {
        // Los dos márgenes de la columna y los dos del cuadro.
        const LADOS: Pixels = px(66.);
        let ancho = self.hueco.map_or(ANCHO, |hueco| hueco.size.width).min(ANCHO + LADOS) - LADOS;
        let con_agentes = !self.sabe(cx).agentes.is_empty();
        let dice = format!("Escribe a {}", self.hilo.ia.nombre());
        invita(&dice, con_agentes, ancho, |texto| ancho_en_un_cuadro(texto, window))
    }

    fn pon_la_invitacion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dice = self.invitacion(window, cx);
        if self.dice != dice {
            self.dice = dice.clone();
            self.entrada.update(cx, |entrada, cx| entrada.set_placeholder(dice, window, cx));
        }
    }

    pub(super) fn pie(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.pon_la_invitacion(window, cx);
        let t = cx.t();
        let tarjeta = self.tarjeta(window, cx);
        let enfocado = self.entrada.focus_handle(cx).is_focused(window);
        div()
            .v_flex()
            .flex_none()
            .px_4()
            .pb_4()
            .on_drop(cx.listener(Self::suelta))
            .children(self.hay_que_decir(cx))
            .children(self.lo_que_ha_cambiado(cx))
            .children(self.tarjeta_al_dia(cx))
            .children(self.barra_de_agentes(cx))
            .children(tarjeta)
            .children(self.sin_leer(cx))
            .children(self.tarjeta_de_ordenar(cx))
            .children(self.tarjeta_de_volver(cx))
            .child(self.sitio_de_la_hebra(cx))
            .child(
                div()
                    .relative()
                    .w_full()
                    .max_w(ANCHO)
                    .mx_auto()
                    .child(
                        div()
                            .v_flex()
                            .rounded(crate::tema::esquina(11.))
                            .border_1()
                            .border_color(if enfocado { t.hebra_fuerte() } else { t.hebra() })
                            .bg(t.hondo())
                            .when(!self.adjuntos.is_empty(), |caja| {
                                caja.child(div().h_flex().flex_wrap().gap_2().px_3().pt_3().children(
                                    self.adjuntos.iter().enumerate().map(|(ix, adjunto)| {
                                        adjunto
                                            .miniatura(ix, cx)
                                            .cursor_pointer()
                                            .tooltip(|window, cx| {
                                                Tooltip::new("Quitar esta imagen").build(window, cx)
                                            })
                                            .on_click(cx.listener(move |este, _, _, cx| {
                                                if ix < este.adjuntos.len() {
                                                    este.adjuntos.remove(ix);
                                                    cx.notify();
                                                }
                                            }))
                                    }),
                                ))
                            })
                            .child(
                                div().px_1p5().pt_1().child(Textarea::new(&self.entrada).appearance(false).on_paste({
                                    let este = cx.entity().downgrade();
                                    move |cosa, _, cx| este.update(cx, |este, cx| este.pega(cosa, cx)).unwrap_or(false)
                                })),
                            )
                            .child(self.mandos(cx)),
                    ),
            )
    }

    /// Encima del cuadro. Aquí solo se le guarda el sitio: se pinta aparte, que no para de moverse.
    fn sitio_de_la_hebra(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let este = cx.entity();
        let coloca = move |franja, window: &mut Window, cx: &mut App| {
            let Self { hebra, hueco, .. } = este.read(cx);
            let (hebra, Some(hueco)) = (hebra.clone(), *hueco) else { return };
            hebra.update(cx, |hebra, _| hebra.coloca(franja, hueco));
            efectos::pon(&hebra, Viva::pinta, window, cx);
        };
        canvas(coloca, |_, _, _, _| {})
            .flex_none()
            .w_full()
            .max_w(ANCHO)
            .mx_auto()
            .h(if self.es_bajo() { FRANJA_BAJA } else { FRANJA })
    }

    /// Lo que solo pasa a veces y hay que decir con palabras. Lo demás lo cuentan la hebra y la cabecera.
    fn hay_que_decir(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = cx.t();
        let fila = div().h_flex().w_full().max_w(ANCHO).mx_auto().min_h(px(28.)).gap_2().text_sm().text_color(t.lana_tenue());
        if let Some(programa) = self.abierta_en {
            let dicho = format!("Está abierta en {programa}. Ciérrala allí para seguir aquí.");
            let sigue = Button::new("de-todos-modos")
                .outline()
                .small()
                .label("Seguir igualmente")
                .tooltip("Se mezclará lo que se escriba en los dos sitios")
                .on_click(cx.listener(|este, _, _, cx| este.sigue_de_todos_modos(cx)));
            let fila = fila.flex_wrap().justify_between().child(div().text_color(t.lana()).child(dicho)).child(sigue);
            return Some(fila.into_any_element());
        }
        if self.cargando {
            return Some(fila.child("Trayendo lo que ya habíais hablado").into_any_element());
        }
        // Si cada cosa ya tiene su fila, aquí no hay nada que añadir.
        if self.agentes.trabajando() > 0 {
            return None;
        }
        // Lo de fondo sigue cuando acaba el turno, y Esc no lo para: solo su botón.
        let para = boton("para-fondo", IconName::Square, "Parar lo que sigue de fondo")
            .xsmall()
            .on_click(cx.listener(|este, _, _, cx| este.para_lo_de_fondo(cx)));
        let dicho = div().min_w_0().truncate().child(self.dicho_de_fondo()?);
        Some(fila.child(dicho).child(para).into_any_element())
    }

    /// Lo que lleva o lo que ha tardado, junto al botón de parar o de mandar.
    fn tiempo(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (segundos, explica) = match (self.estado, self.desde) {
            (Estado::Trabaja, Some(desde)) => (desde.elapsed().as_secs(), "Lo que lleva trabajando"),
            (_, None) => (self.tardo?, "Lo que ha tardado en contestar"),
            _ => return None,
        };
        let cifra = div().id("tiempo").flex_none().px_1().text_sm().text_color(cx.t().lana_tenue());
        Some(cifra.child(duracion(segundos)).tooltip(move |window, cx| Tooltip::new(explica).build(window, cx)))
    }

    fn mandos(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let trabaja = self.trabaja();
        let vacio = self.entrada.read(cx).value().trim().is_empty() && self.adjuntos.is_empty();
        div()
            .h_flex()
            .gap_1()
            .px_2()
            .pb_2()
            .pt_1()
            .child(
                a_la_izquierda()
                    .children(self.cuanta_mano(cx))
                    .child(self.con_quien(cx))
                    .children(self.cuanto_lleva(cx)),
            )
            .children(self.tiempo(cx))
            .children(self.boton_de_ordenar(cx))
            .children(self.boton_del_movil(cx))
            .child(
                boton("adjunta", IconName::Paperclip, "Adjuntar archivos o imágenes")
                    .on_click(cx.listener(|este, _, window, cx| este.elige_archivos(window, cx))),
            )
            .when(trabaja, |fila| {
                fila.child(
                    boton("para", IconName::Square, "Parar (Esc)")
                        .on_click(cx.listener(|este, _, _, cx| este.para(cx))),
                )
            })
            .when(!trabaja || !vacio, |fila| {
                let nombre = match trabaja {
                    true if lee_a_mitad(self.hilo.ia) => "Mandar: lo lee sin parar (Intro)",
                    true => "Mandar: lo lee en cuanto acabe (Intro)",
                    false => "Mandar (Intro)",
                };
                let explica = if trabaja { format!("{nombre}. Con Ctrl Intro, contesta ya") } else { nombre.into() };
                fila.child(
                    Button::new("manda").primary()
                        .small()
                        .icon(Icon::new(IconName::ArrowUp))
                        .tooltip(explica)
                        .accessibility_label(nombre)
                        .disabled(vacio || self.abierta_en.is_some())
                        .on_click(cx.listener(|este, _, window, cx| este.envia(false, window, cx))),
                )
            })
    }
}

/// Lo de «@» y «/» se explica si cabe en una línea: cortado por la mitad no explica nada.
pub fn invita(dice: &str, con_agentes: bool, cabe: Pixels, mide: impl Fn(&SharedString) -> Pixels) -> SharedString {
    let con = |que| format!("{dice}. Con @ nombras {que} y con / ves las órdenes").into();
    let entera = con_agentes.then(|| con("un archivo o un agente")).into_iter().chain([con("un archivo")]);
    entera.into_iter().find(|entera| mide(entera) <= cabe).unwrap_or_else(|| dice.to_string().into())
}

#[derive(Debug, PartialEq)]
enum Letra {
    Entera(String),
    /// Un acento, que Windows guarda hasta la letra siguiente: esa ya la recibe el cuadro.
    Acento,
}

/// Lo que se escribiría con esa tecla. Con Ctrl o con Alt es una orden; con los dos, Alt Gr.
fn letra_de(suceso: &KeyDownEvent) -> Option<Letra> {
    let tecla = &suceso.keystroke;
    let Modifiers { control, alt, platform, .. } = tecla.modifiers;
    if platform || control != alt {
        return None;
    }
    let letra = tecla.key_char.clone()?;
    Some(if suceso.prefer_character_input && !alt { Letra::Acento } else { Letra::Entera(letra) })
}

/// Mandar y pegar también valen con el teclado en la conversación.
fn orden_de(tecla: &Keystroke) -> Option<Box<dyn Action>> {
    match tecla.key.as_str() {
        "enter" if !tecla.modifiers.modified() => Some(Box::new(Enter { secondary: false, shift: false })),
        "v" if tecla.modifiers == Modifiers::control() => Some(Box::new(Paste)),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::{KeyDownEvent, Keystroke, Modifiers, SharedString, px};

    use super::{Letra, invita, letra_de, orden_de, sin_mandar};
    use crate::conversacion::Recado;

    fn tecla(cual: &str, letra: Option<&str>, modifiers: Modifiers, rara: bool) -> KeyDownEvent {
        KeyDownEvent {
            keystroke: Keystroke { modifiers, key: cual.into(), key_char: letra.map(Into::into) },
            is_held: false,
            prefer_character_input: rara,
        }
    }

    #[test]
    fn en_una_columna_estrecha_el_cuadro_vacio_no_deja_la_frase_a_medias() {
        let mide = |texto: &SharedString| px(texto.chars().count() as f32 * 7.);
        let dice = |con_agentes, cabe| invita("Escribe a Claude", con_agentes, px(cabe), mide);
        assert_eq!(dice(false, 800.), "Escribe a Claude. Con @ nombras un archivo y con / ves las órdenes");
        assert_eq!(dice(true, 800.), "Escribe a Claude. Con @ nombras un archivo o un agente y con / ves las órdenes");
        // Si con los agentes no cabe, sin ellos puede que sí.
        assert_eq!(dice(true, 500.), dice(false, 800.));
        assert_eq!(dice(true, 300.), "Escribe a Claude");
    }

    #[test]
    fn lo_que_esperaba_turno_tampoco_se_pierde_al_cerrar() {
        let cola = |textos: &[&str]| {
            textos.iter().map(|texto| Recado { texto: texto.to_string(), adjuntos: vec![] }).collect::<Vec<_>>()
        };
        assert_eq!(sin_mandar(cola(&["Uno", "Dos"]).iter(), "y tres "), "Uno\n\nDos\n\ny tres ");
        assert_eq!(sin_mandar(cola(&["Uno", ""]).iter(), " "), "Uno");
        assert_eq!(sin_mandar(cola(&[]).iter(), "Solo lo del cuadro"), "Solo lo del cuadro");
        assert_eq!(sin_mandar(cola(&[]).iter(), ""), "");
    }

    #[test]
    fn escribir_fuera_del_cuadro_no_se_confunde_con_dar_una_orden() {
        let (nada, ctrl, alt) = (Modifiers::default(), Modifiers::control(), Modifiers::alt());
        let alt_gr = Modifiers { control: true, alt: true, ..nada };
        let entera = |letra: &str| Some(Letra::Entera(letra.into()));
        assert_eq!(letra_de(&tecla("h", Some("h"), nada, false)), entera("h"));
        assert_eq!(letra_de(&tecla("h", Some("H"), Modifiers::shift(), false)), entera("H"));
        assert_eq!(letra_de(&tecla("2", Some("@"), alt_gr, true)), entera("@"));
        assert_eq!(letra_de(&tecla("´", Some("´"), nada, true)), Some(Letra::Acento));
        for orden in [tecla("c", None, ctrl, false), tecla("1", Some("1"), alt, false), tecla("enter", None, nada, false)] {
            assert_eq!(letra_de(&orden), None);
        }
        for (tecla, pasa) in [("enter", true), ("ctrl-v", true), ("ctrl-c", false), ("v", false), ("escape", false)] {
            assert_eq!(orden_de(&Keystroke::parse(tecla).unwrap()).is_some(), pasa, "{tecla}");
        }
    }
}
