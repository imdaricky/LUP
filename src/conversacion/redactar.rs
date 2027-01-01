// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El pie de la conversación: lo que haya que decir, lo que espera turno y la línea en la que se escribe.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use base64::Engine as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Enter, Escape, IndentInline, MoveDown, MoveToNextWord, MoveUp, Paste, TextareaState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::piezas::{ANCHO, LADO};
use super::propuesta::que_quepa;
use super::{AvisoHilo, Conversacion, Hoja, Recado, mientras};
use crate::clase;
use crate::efectos::SITIO_DEL_LOBO;
use crate::escribir::{self, Manda, ajuste};
use crate::flotante::ancho_en_un_cuadro;
use crate::hilo::Estado;
use crate::ias::{Habla, Ia};
use crate::esquema::CONTEXTO as EN_EL_ESQUEMA;
use crate::idioma::{di, t};
use crate::marcar::CONTEXTO;
use crate::motor::{ClasePermiso, Imagen, lee_a_mitad};
use crate::piezas::{boton, duracion};
use crate::puntos::Puntos;
use crate::sugerencias::nombrado;
use crate::tema::ConTintes as _;

/// Cómo lo llama Claude Code, su nombre, lo que explica y su dibujo.
pub type Modo = (&'static str, &'static str, &'static str, IconName);

pub use crate::motor::SIN_PREGUNTAR;
use crate::motor::SI_HAY_RIESGO;

const PREGUNTA_ANTES: Modo =
    ("default", "Pregunta antes", "Pide permiso para cambiar archivos y ejecutar órdenes", IconName::Hand);
const NO_PREGUNTA: Modo =
    (SIN_PREGUNTAR, "No pregunta nada", "Hace lo que crea, también borrar. Solo si te fías", IconName::ShieldOff);

const EDITA: Modo =
    ("acceptEdits", "Edita sin preguntar", "Cambia, mueve y borra archivos de la carpeta. Pregunta lo demás", IconName::PencilLine);
const PLANEA: Modo = ("plan", "Solo planea", "Lee y propone, sin tocar nada", IconName::Map);

/// Cuánta mano se le da. Las palabras son las de Claude Code; Codex las traduce a las suyas.
const MODOS: [Modo; 4] = [PREGUNTA_ANTES, EDITA, PLANEA, NO_PREGUNTA];
const SI_LO_VE_PELIGROSO: Modo = (
    SI_HAY_RIESGO,
    "Pregunta solo si hay riesgo",
    "Mira cada cosa y te pregunta lo que ve peligroso. Es una ayuda: alguna se le escapa",
    IconName::ShieldHalf,
);
/// Claude sabe además mirar cada cosa antes de hacerla.
const LOS_DE_CLAUDE: [Modo; 5] = [PREGUNTA_ANTES, EDITA, SI_LO_VE_PELIGROSO, PLANEA, NO_PREGUNTA];
/// En Mr. Lup, al empezar. El primero es suyo: se elige entonces o no se elige.
const LOS_DE_CLASE: [Modo; 6] = [
    (clase::MODO, "Solo explica", "No puede tocar nada de este ordenador. Solo con Claude: a las demás no sabemos quitarles las herramientas", IconName::GraduationCap),
    PREGUNTA_ANTES,
    EDITA,
    SI_LO_VE_PELIGROSO,
    PLANEA,
    NO_PREGUNTA,
];
/// De las demás no se sabe si entienden esas palabras. Lo que sí se puede es contestarles que sí a todo.
const SI_PREGUNTA_O_NO: [Modo; 2] = [PREGUNTA_ANTES, NO_PREGUNTA];

/// Entre cuáles se elige con esa IA.
pub fn modos(ia: Ia) -> &'static [Modo] {
    match ia.ficha().habla {
        Habla::Claude => &LOS_DE_CLAUDE,
        Habla::Codex => &MODOS,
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

/// En Mr. Lup, al empezar. Donde la IA no puede tocar nada, solo queda el que explica.
pub fn modos_de_clase(con_manos: bool) -> &'static [Modo] {
    if con_manos { &LOS_DE_CLASE } else { &LOS_DE_CLASE[..1] }
}

pub fn modo_con(valor: &str) -> &'static Modo {
    LOS_DE_CLASE.iter().find(|modo| modo.0 == valor).unwrap_or(&PREGUNTA_ANTES)
}

/// El que de verdad tendrá esa IA si se elige este: si no lo entiende, pregunta antes.
pub fn modo_para(ia: Ia, valor: &str) -> &'static str {
    if valor == clase::MODO && ia == Ia::Claude {
        return clase::MODO;
    }
    modos(ia).iter().find(|modo| modo.0 == valor).unwrap_or(&PREGUNTA_ANTES).0
}

/// El botón que dice cuánta mano se le da. `abierta`, si ya cuelga de él la lista para cambiarla.
pub fn boton_de_modo(valor: &str, abierta: bool, cx: &App) -> Button {
    let (_, nombre, ..) = *modo_con(valor);
    ajuste("modo", false, cx)
        .label(di(nombre))
        .aria_expanded(abierta)
        .when(!abierta, |boton| boton.tooltip(t!("Cuánta mano le das")))
}

/// Lo que se deja a la derecha de lo propuesto para decir con qué tecla se pone.
const SITIO_DE_TAB: f32 = 48.;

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

    pub fn miniatura(&self, ix: usize) -> Stateful<Div> {
        div()
            .id(("adjunto", ix))
            .size(px(52.))
            .rounded(crate::tema::esquina(7.))
            .overflow_hidden()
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
        self.linea.update(cx, |linea, cx| linea.escribe(cursor, algo, cx));
    }

    pub(super) fn ha_escrito(&mut self, cx: &mut Context<Self>) {
        // Al empezar a escribir se va despertando la IA, para que conteste antes.
        let dormida = self.motor.is_none() && !self.se_resiste;
        let vacio = self.entrada.read(cx).value().is_empty();
        self.dos_veces.olvida();
        // Lo de antes ya no está: lo que se escriba ahora sí es para contestar.
        self.borrador.habia &= !vacio;
        if !vacio {
            // Así, al mandarlo, la foto de cómo está la carpeta es cosa de un momento.
            Puntos::prepara(&self.hilo.proyecto, cx);
        }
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

    fn mueve_la_eleccion(&mut self, paso: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.sugerencias.update(cx, |lista, cx| lista.mueve(paso, window, cx))
            || self.con_las_flechas(paso < 0, window, cx)
        {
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
            self.contesta_con_el_teclado(window, cx);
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
        if nueva
            && !self.sugerencias.update(cx, |lista, cx| lista.tabulador(window, cx))
            && !self.pone_lo_gris(true, window, cx)
        {
            window.focus_next(cx);
        }
        cx.stop_propagation();
    }

    pub(super) fn acepta_una_palabra(&mut self, _: &MoveToNextWord, window: &mut Window, cx: &mut Context<Self>) {
        if self.pone_lo_gris(false, window, cx) {
            cx.stop_propagation();
        }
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

    /// Esc: cierra o quita lo que haya abierto, una cosa cada vez. Si no hay nada, dice que no o para, y eso a la segunda.
    pub(super) fn deja(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tecla.nueva(Instant::now()) {
            return;
        }
        if self.sugerencias.update(cx, |lista, cx| lista.escapa(window, cx)) || self.marcado.desmarca(cx) {
            return;
        }
        if self.pluma.update(cx, |pluma, cx| pluma.escapa(window, cx)) {
            cx.notify();
        } else if self.deja_lo_de_volver(window, cx) || self.quita_lo_del_lobo(cx) {
            // Con otro Esc, lo siguiente.
        } else if !self.se_ve_lo_hablado() {
            self.vuelve_a_la_hoja(window, cx);
        } else if self.se_ve_el_esquema() {
            self.pon(Hoja::Chat, window, cx);
        } else if !self.trabaja() && self.permisos.is_empty() && !self.hay_que_mandar(cx) {
            cx.emit(AvisoHilo::NadaQueDejar);
        } else {
            self.niega_o_para(window, cx);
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
            prompt: Some(t!("Adjuntar").into()),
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
        let ancho = self.hueco.map_or(ANCHO, |hueco| hueco.size.width) - LADO * 2. - px(SITIO_DEL_LOBO);
        if let Some(pregunta) = self.pregunta_el_profe() {
            return pregunta_si_cabe(pregunta, ancho, |texto| ancho_en_un_cuadro(texto, window));
        }
        if self.trabaja() && self.permisos.is_empty() {
            let mide = |texto: &SharedString| ancho_en_un_cuadro(texto, window);
            return mientras::invita(self.hilo.ia.nombre(), lee_a_mitad(self.hilo.ia), ancho, mide);
        }
        if let Some(propuesta) = self.pluma.read(cx).propuesta(cx) {
            return que_quepa(&propuesta, ancho - px(SITIO_DE_TAB), |texto| ancho_en_un_cuadro(texto, window));
        }
        let con_agentes = !self.sabe(cx).agentes.is_empty();
        let dice = t!("Escribe a {}", self.hilo.ia.nombre());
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
        let (delante, lleno) = (self.delante, self.hilo.lleno.map_or(0., |lleno| lleno.parte()));
        self.linea.update(cx, |linea, _| {
            linea.pon_delante(delante);
            linea.pon_lleno(lleno);
        });
        let tarjeta = self.tarjeta(cx);
        div()
            .v_flex()
            .flex_none()
            .px(LADO)
            .pb_1p5()
            .on_drop(cx.listener(Self::suelta))
            .children(self.hay_que_decir(cx))
            .children(self.la_duda())
            .children(self.lo_que_hace_sola(cx))
            .children(self.lo_de_limpiar(cx))
            .children(self.lo_de_recordar(cx))
            .when(!self.lo_dice_el_recibo(), |pie| pie.children(self.lo_que_ha_cambiado(cx)))
            .children(self.tarjeta_al_dia(cx))
            .children(self.barra_de_agentes(cx))
            .children(tarjeta)
            .children(self.sin_leer(cx))
            .children(self.no_se_ha_ordenado(cx))
            .children(self.tarjeta_de_volver(cx))
            .children(self.lo_del_profe(cx))
            .children(self.los_adjuntos(cx))
            .children(self.explica_la_propuesta(cx))
            .child(self.el_renglon(cx))
            // En la mesa solo los enseña el que se tiene delante, pero su sitio no se mueve.
            .child(div().when(!self.delante, |ajustes| ajustes.invisible()).child(self.mandos(cx)))
    }

    fn los_adjuntos(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let uno = |(ix, adjunto): (usize, &Adjunto)| {
            adjunto
                .miniatura(ix)
                .cursor_pointer()
                .tooltip(|window, cx| Tooltip::new(t!("Quitar esta imagen")).build(window, cx))
                .on_click(cx.listener(move |este, _, _, cx| {
                    if ix < este.adjuntos.len() {
                        este.adjuntos.remove(ix);
                        cx.notify();
                    }
                }))
        };
        let fila = || div().h_flex().flex_wrap().gap_2().pt_2().pb_1();
        (!self.adjuntos.is_empty()).then(|| fila().children(self.adjuntos.iter().enumerate().map(uno)))
    }

    /// Lo escrito, sobre su línea, y el lobo que lo manda.
    fn el_renglon(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (trabaja, algo) = (self.trabaja(), self.hay_que_mandar(cx));
        let nombre = match trabaja {
            true if lee_a_mitad(self.hilo.ia) => t!("Mandar: lo lee sin parar (Intro)"),
            true => t!("Mandar: lo lee en cuanto acabe (Intro)"),
            false => t!("Mandar (Intro)"),
        };
        let explica = if trabaja { t!("{nombre}. Con Ctrl Intro, contesta ya") } else { nombre.into() };
        let propone = self.pluma.read(cx).propuesta(cx).is_some();
        let manda = Manda {
            nombre: nombre.into(),
            explica: explica.into(),
            dice: if algo { Some(t!("Intro").into()) } else { propone.then(|| "Tab".into()) },
            puede: algo && self.abierta_en.is_none(),
        };
        let (este, suyo) = (cx.entity().downgrade(), cx.entity().downgrade());
        let texto = escribir::texto(&self.entrada)
            .on_paste(move |cosa, _, cx| este.update(cx, |este, cx| este.pega(cosa, cx)).unwrap_or(false))
            .on_token_click(move |pulsada, _, cx| {
                suyo.update(cx, |este, cx| este.abre_el_nombrado(pulsada.token(), cx)).ok();
            });
        manda.renglon(texto, &self.linea, cx.listener(|este, _, window, cx| este.envia(false, window, cx)), cx)
    }

    fn hay_que_mandar(&self, cx: &App) -> bool {
        !self.entrada.read(cx).value().trim().is_empty() || !self.adjuntos.is_empty()
    }

    /// Lo dice la mesa: si es el que se tiene delante.
    pub fn esta_delante(&mut self, delante: bool, cx: &mut Context<Self>) {
        if self.delante != delante {
            self.delante = delante;
            cx.notify();
        }
    }

    /// Lo que solo pasa a veces y hay que decir con palabras. Lo demás lo cuentan la hebra y la cabecera.
    fn hay_que_decir(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(dicho) = self.dice_la_clase(cx) {
            return Some(dicho);
        }
        let t = cx.t();
        let fila = div().h_flex().w_full().max_w(ANCHO).min_h(px(28.)).gap_2().text_sm().text_color(t.lana_tenue());
        if let Some(programa) = self.abierta_en {
            let dicho = t!("Está abierta en {programa}. Ciérrala allí para seguir aquí.");
            let sigue = Button::new("de-todos-modos")
                .outline()
                .small()
                .label(t!("Seguir igualmente"))
                .tooltip(t!("Se mezclará lo que se escriba en los dos sitios"))
                .on_click(cx.listener(|este, _, _, cx| este.sigue_de_todos_modos(cx)));
            let fila = fila.flex_wrap().justify_between().child(div().text_color(t.lana()).child(dicho)).child(sigue);
            return Some(fila.into_any_element());
        }
        if self.cargando {
            return Some(fila.child(t!("Trayendo lo que ya habíais hablado")).into_any_element());
        }
        // Si cada cosa ya tiene su fila, aquí no hay nada que añadir.
        if self.agentes.trabajando() > 0 {
            return None;
        }
        // Lo de fondo sigue cuando acaba el turno, y Esc no lo para: solo su botón.
        let para = boton("para-fondo", IconName::Square, t!("Parar lo que sigue de fondo"))
            .xsmall()
            .on_click(cx.listener(|este, _, _, cx| este.para_lo_de_fondo(cx)));
        let dicho = div().min_w_0().truncate().child(self.dicho_de_fondo()?);
        Some(fila.child(dicho).child(para).into_any_element())
    }

    /// Lo que lleva o lo que ha tardado, junto al botón de parar o de mandar.
    fn tiempo(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (segundos, explica) = match (self.estado, self.desde) {
            (Estado::Trabaja, Some(desde)) => (desde.elapsed().as_secs(), t!("Lo que lleva trabajando")),
            (_, None) => (self.tardo?, t!("Lo que ha tardado en contestar")),
            _ => return None,
        };
        let cifra = div().id("tiempo").flex_none().px_1().text_sm().text_color(cx.t().lana_tenue());
        let cifra = cifra.child(duracion(segundos)).tooltip(move |window, cx| Tooltip::new(explica).build(window, cx));
        // Si no cabe entero salta al renglón de abajo, que no se ve: a medias, lo pisaría el botón de al lado.
        let hueco = div().flex().flex_1().flex_wrap().items_center().content_start().min_w_0().h(px(28.)).overflow_hidden();
        let entero = || div().h_flex().h_full().flex_none();
        let para = (self.estado == Estado::Trabaja)
            .then(|| entero().px_1().text_sm().text_color(cx.t().lana_tenue()).child(di(mientras::COMO_PARAR)));
        Some(hueco.child(div().w(px(0.)).h_full()).child(entero().child(cifra)).children(para))
    }

    fn mandos(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let para = self.trabaja().then(|| {
            let para = ajuste("para", true, cx).label(t!("Parar")).tooltip(t!("Parar (Esc dos veces)"));
            para.on_click(cx.listener(|este, _, _, cx| este.para(cx)))
        });
        // En una columna estrecha no cabe con lo demás, que vuelve enseguida.
        let estrecha = super::estrecha(self.hueco);
        let pide_la_segunda = self.pide_la_segunda(cx);
        if let Some(dicho) = pide_la_segunda.filter(|_| estrecha) {
            let derecha = div().h_flex().flex_none().mr(px(-8.)).children(para);
            return escribir::ajustes(cx).child(div().h_flex().flex_1().min_w_0().ml(px(-8.)).child(dicho)).child(derecha);
        }
        let adjunta = ajuste("adjunta", false, cx)
            .label(t!("Adjuntar"))
            .tooltip(t!("Adjuntar archivos o imágenes"))
            .on_click(cx.listener(|este, _, window, cx| este.elige_archivos(window, cx)));
        let mut ordena = self.botones_de_ordenar(cx);
        // En la estrecha va en el sitio de lo que lleva el chat. Y mientras se ordena, o ya ordenado, no cabe más que el
        // modelo, que es lo que uno de sus botones cambia.
        let sin_movil = estrecha && !ordena.is_empty();
        let solo_eso = estrecha && self.preparador.read(cx).ocupa(&self.entrada.read(cx).value());
        let izquierda = div().h_flex().flex_1().min_w_0().ml(px(-8.));
        let izquierda = match self.pide_la_segunda(cx) {
            Some(dicho) => izquierda.child(dicho),
            None if sin_movil => izquierda.children(std::mem::take(&mut ordena)),
            None => izquierda.children(self.cuanto_lleva(cx)).children(self.tiempo(cx)),
        };
        let derecha = div()
            .h_flex()
            .flex_none()
            .max_w_full()
            .mr(px(-8.))
            .children(para)
            .children(ordena)
            .children((!sin_movil).then(|| self.boton_del_movil(cx)).flatten())
            .when(!solo_eso, |derecha| {
                let derecha = derecha.child(adjunta).child(self.su_carpeta(cx));
                derecha.children(self.donde_esta_encerrado(cx)).children(self.cuanta_mano(cx))
            })
            .child(self.con_quien(cx));
        escribir::ajustes(cx).child(izquierda).child(derecha)
    }
}

/// Para quien no puede abrir archivos: solo la pregunta, sin lo de «@».
pub fn pregunta_si_cabe(dice: &'static str, cabe: Pixels, mide: impl Fn(&SharedString) -> Pixels) -> SharedString {
    Some(dice.into()).filter(|entera| mide(entera) <= cabe).unwrap_or_else(|| t!("Escribe aquí").into())
}

/// Lo de «@» y «/» se explica si cabe en una línea: cortado por la mitad no explica nada.
pub fn invita(dice: &str, con_agentes: bool, cabe: Pixels, mide: impl Fn(&SharedString) -> Pixels) -> SharedString {
    let con = |que| t!("{dice}. Con @ nombras {que} y con / ves las órdenes").into();
    let entera = con_agentes.then(|| con(t!("un archivo o un agente"))).into_iter().chain([con(t!("un archivo")), dice.to_string().into()]);
    entera.into_iter().find(|entera| mide(entera) <= cabe).unwrap_or_else(|| t!("Escribe aquí").into())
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
        assert_eq!(dice(true, 90.), "Escribe aquí");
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
