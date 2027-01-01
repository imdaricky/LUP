// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Un archivo abierto para leerlo o cambiarlo.

mod comentario;
mod ir;
mod lineas;
mod marcas;
pub use marcas::tramos;
mod menu;
mod punto;
mod teclado;
mod traer;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{EditorState, InputEvent, TabSize};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::idioma::t;
use crate::marcar::{Marcado, Zona};
use crate::motor::herramienta::{Signo, compara};
use crate::piezas::nombre_de;
use crate::tema::ConTintes as _;
pub use punto::{Punto, separa as separa_punto};
pub use teclado::teclas;

actions!(archivo, [Guardar]);

pub enum AvisoArchivo {
    /// Ha empezado o ha dejado de tener cambios sin guardar.
    Cambia,
    Guardado,
    /// Quiere preguntar a una IA por lo que tiene marcado. `guardado`: ha habido que guardarlo antes.
    Pregunta { guardado: bool },
}

pub(crate) const DEMASIADO: u64 = 3 * 1024 * 1024;

/// Lo que hay en el disco, y cómo estaba escrito para dejarlo igual al guardar.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Leido {
    /// Con «\n» a secas.
    pub(crate) texto: String,
    finales: Finales,
    marca: bool,
    cuando: Option<SystemTime>,
}

impl Leido {
    fn de(escrito: &str, cuando: Option<SystemTime>) -> Self {
        let sin_marca = escrito.strip_prefix('\u{feff}');
        let (texto, finales) = separa(sin_marca.unwrap_or(escrito));
        Self { texto, finales: Finales::de(finales), marca: sin_marca.is_some(), cuando }
    }

    /// Cómo acaba una línea que se le añada.
    pub(crate) fn salto(&self) -> String {
        "\r".repeat(self.finales.el_que_mas()) + "\n"
    }

    /// Si no queda ningún salto de línea no se ve cómo acababan: vale lo que ya se sabía.
    fn siguiendo_a(mut self, antes: &Self) -> Self {
        if !self.texto.contains('\n') {
            self.finales = Finales::Iguales(antes.finales.el_que_mas());
        }
        self
    }
}

/// Con cuántos «\r» acaba cada línea: ninguno en Linux, uno en Windows y, si un programa se lía, alguno más.
#[derive(Debug, Clone, PartialEq)]
enum Finales {
    /// Lo de casi siempre.
    Iguales(usize),
    Mezclados(Vec<usize>),
}

impl Finales {
    fn de(todos: Vec<usize>) -> Self {
        let primero = todos.first().copied().unwrap_or_default();
        if todos.iter().all(|otro| *otro == primero) { Self::Iguales(primero) } else { Self::Mezclados(todos) }
    }

    /// El que más se repite. Si hay empate, el de Windows.
    fn el_que_mas(&self) -> usize {
        match self {
            Self::Iguales(este) => *este,
            Self::Mezclados(todos) => {
                let mut veces = BTreeMap::new();
                for este in todos {
                    *veces.entry(*este).or_insert(0) += 1;
                }
                veces.into_iter().max_by_key(|(_, veces)| *veces).map_or(0, |(este, _)| este)
            }
        }
    }
}

#[derive(Debug)]
enum Contenido {
    Texto(Leido),
    Imagen { formato: ImageFormat, bruto: Vec<u8>, cuando: Option<SystemTime> },
}

fn lee(ruta: &Path) -> anyhow::Result<Contenido> {
    let datos = std::fs::metadata(ruta)?;
    anyhow::ensure!(datos.is_file(), t!("Es una carpeta."));
    let cuando = datos.modified().ok();
    let formato = match ruta.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase().as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "webp" => Some(ImageFormat::Webp),
        "gif" => Some(ImageFormat::Gif),
        "bmp" => Some(ImageFormat::Bmp),
        "ico" => Some(ImageFormat::Ico),
        _ => None,
    };
    if let Some(formato) = formato {
        anyhow::ensure!(datos.len() < 40 * 1024 * 1024, t!("La imagen es demasiado grande para enseñarla aquí."));
        return Ok(Contenido::Imagen { formato, bruto: std::fs::read(ruta)?, cuando });
    }
    anyhow::ensure!(datos.len() <= DEMASIADO, t!("Es demasiado grande para abrirlo aquí."));
    entiende(std::fs::read(ruta)?, cuando).map(Contenido::Texto)
}

/// Vuelve a leer si ha cambiado desde `cuando`. Sin fecha, siempre.
fn relee(ruta: &Path, cuando: Option<SystemTime>) -> Option<anyhow::Result<Contenido>> {
    let ahora = std::fs::metadata(ruta).and_then(|datos| datos.modified()).ok();
    (cuando.is_none() || ahora != cuando).then(|| lee(ruta))
}

pub(crate) fn entiende(bruto: Vec<u8>, cuando: Option<SystemTime>) -> anyhow::Result<Leido> {
    anyhow::ensure!(!bruto.contains(&0), t!("No es un archivo de texto."));
    let Ok(escrito) = String::from_utf8(bruto) else {
        anyhow::bail!(t!("Está escrito con letras de otra época (no es UTF-8). Aquí se estropearían al guardar."));
    };
    Ok(Leido::de(&escrito, cuando))
}

/// El texto con «\n» a secas y, de cada línea acabada, cuántos «\r» llevaba.
fn separa(escrito: &str) -> (String, Vec<usize>) {
    let mut texto = String::with_capacity(escrito.len());
    let mut finales = Vec::new();
    for linea in escrito.split_inclusive('\n') {
        // La última puede no estar acabada, y ahí un «\r» suelto es una letra más.
        let Some(linea) = linea.strip_suffix('\n') else {
            texto.push_str(linea);
            continue;
        };
        let limpia = linea.trim_end_matches('\r');
        finales.push(linea.len() - limpia.len());
        texto.push_str(limpia);
        texto.push('\n');
    }
    (texto, finales)
}

/// El texto del editor, como va al disco: las líneas que no han cambiado conservan su final, y las nuevas llevan el
/// que más se repite.
fn deshace(texto: &str, como: &Leido) -> String {
    let (texto, _) = separa(texto);
    let mut escrito = String::from(if como.marca { "\u{feff}" } else { "" });
    match &como.finales {
        Finales::Iguales(retornos) => escrito += &texto.replace('\n', &("\r".repeat(*retornos) + "\n")),
        Finales::Mezclados(suyos) => {
            for (linea, retornos) in texto.split_inclusive('\n').zip(finales_de(&texto, como, suyos)) {
                match linea.strip_suffix('\n') {
                    Some(linea) => escrito.extend([linea, &"\r".repeat(retornos), "\n"]),
                    None => escrito += linea,
                }
            }
        }
    }
    escrito
}

/// Con cuántos «\r» acaba cada línea del texto de ahora, sabiendo los de antes.
fn finales_de(texto: &str, como: &Leido, suyos: &[usize]) -> Vec<usize> {
    let de_las_nuevas = como.finales.el_que_mas();
    // A la última línea de antes puede faltarle el final.
    let mut suyos = suyos.iter().copied().chain(std::iter::repeat(de_las_nuevas));
    let mut suyo = || suyos.next().unwrap_or(de_las_nuevas);
    let mut quitadas: HashMap<String, VecDeque<usize>> = HashMap::new();
    let mut finales = Vec::new();
    for (signo, linea) in compara(&como.texto, texto) {
        match signo {
            Signo::Quita => quitadas.entry(linea).or_default().push_back(suyo()),
            Signo::Pone => finales.push(Err(linea)),
            Signo::Igual | Signo::Salto => finales.push(Ok(suyo())),
        }
    }
    // Una línea que se mueve sale quitada de un sitio y puesta en otro, pero es la misma. Y cuando hay demasiado que
    // comparar, `compara` las da todas por quitadas y puestas: así, ni eso cambia los finales ni se queda colgado.
    let mut la_misma = |linea: String| quitadas.get_mut(&linea).and_then(VecDeque::pop_front);
    finales.into_iter().map(|suyo| suyo.unwrap_or_else(|linea| la_misma(linea).unwrap_or(de_las_nuevas))).collect()
}

/// Lo que hay ahora en el disco, cuando ya no es lo que se abrió aquí.
#[derive(Debug, Clone, PartialEq)]
enum Otro {
    Texto(Leido),
    /// Lo han borrado, movido o cambiado de nombre.
    NoEsta,
    /// Y por qué.
    NoSeLee(String),
}

/// Si en el disco sigue lo que se abrió aquí, lo devuelve como está escrito ahora. Que no se pueda leer cuenta como que
/// ha cambiado: no se sabe qué se pisaría.
fn choca(abierto: &Leido, ahora: anyhow::Result<Contenido>) -> Result<Leido, Otro> {
    match ahora {
        Ok(Contenido::Texto(disco)) if disco.texto == abierto.texto => Ok(disco.siguiendo_a(abierto)),
        Ok(Contenido::Texto(disco)) => Err(Otro::Texto(disco)),
        Ok(Contenido::Imagen { .. }) => Err(Otro::NoSeLee(t!("No es un archivo de texto.").into())),
        Err(error) if que_ha_dicho(&error) == Some(ErrorKind::NotFound) => Err(Otro::NoEsta),
        Err(error) => Err(Otro::NoSeLee(en_llano(&error))),
    }
}

/// Escribe el archivo, menos si en el disco hay otra cosa: entonces no toca nada y dice cuál. Con `a_pesar_de_todo`,
/// la persona ya lo sabe y ha elegido guardar encima.
fn guarda_en(
    ruta: &Path,
    texto: &str,
    abierto: &Leido,
    a_pesar_de_todo: bool,
) -> anyhow::Result<Result<Leido, Otro>> {
    let como = match choca(abierto, lee(ruta)) {
        Ok(igual) => igual,
        // Han hecho fuera lo mismo que aquí: ya está como se quería dejar.
        Err(Otro::Texto(disco)) if disco.texto == separa(texto).0 => return Ok(Ok(disco)),
        Err(otro) if !a_pesar_de_todo => return Ok(Err(otro)),
        Err(_) => {
            // Puede que falte hasta la carpeta.
            if let Some(carpeta) = ruta.parent() {
                std::fs::create_dir_all(carpeta)?;
            }
            abierto.clone()
        }
    };
    let escrito = deshace(texto, &como);
    std::fs::write(ruta, &escrito)?;
    let cuando = std::fs::metadata(ruta).and_then(|datos| datos.modified()).ok();
    Ok(Ok(Leido::de(&escrito, cuando).siguiendo_a(&como)))
}

fn que_ha_dicho(error: &anyhow::Error) -> Option<ErrorKind> {
    error.downcast_ref::<std::io::Error>().map(std::io::Error::kind)
}

/// Por qué no se puede leer o escribir, dicho en llano. Lo que no es corriente, como lo diga Windows.
pub(crate) fn en_llano(error: &anyhow::Error) -> String {
    let codigo = error.downcast_ref::<std::io::Error>().and_then(std::io::Error::raw_os_error);
    match (que_ha_dicho(error), codigo) {
        // Lo tiene cogido entero, o el trozo que hace falta.
        (_, Some(32 | 33)) => t!("Lo está usando otro programa.").into(),
        (Some(ErrorKind::NotFound), _) => {
            t!("No está en su sitio: puede que lo hayan borrado, movido o cambiado de nombre.").into()
        }
        (Some(ErrorKind::PermissionDenied), _) => t!("Windows no da permiso.").into(),
        _ => error.to_string(),
    }
}

enum Dentro {
    Abriendo,
    Texto { editor: Entity<EditorState>, leido: Leido, _oye: Subscription },
    Imagen { imagen: Arc<Image>, cuando: Option<SystemTime> },
    NoSePuede(String),
}

pub struct Archivo {
    pub ruta: PathBuf,
    pub sin_guardar: bool,
    dentro: Dentro,
    /// Lo que se ha visto en el disco, si no es lo que se abrió. Encima solo se guarda desde su aviso.
    otro: Option<Otro>,
    fallo: Option<String>,
    guardando: bool,
    /// Se está guardando para preguntar por él.
    pregunta: bool,
    /// La última vez que se ha ido a mirar el disco. Las de antes se dejan: ya no dirían lo de ahora.
    mira: Task<()>,
    ida: ir::Ida,
    margen: marcas::Margen,
    memoria: teclado::Memoria,
    marcado: Marcado,
    foco: FocusHandle,
}

impl EventEmitter<AvisoArchivo> for Archivo {}

impl Focusable for Archivo {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.dentro {
            Dentro::Texto { editor, .. } => editor.focus_handle(cx),
            _ => self.foco.clone(),
        }
    }
}

impl Archivo {
    pub fn nuevo(ruta: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let este = Self {
            ruta: ruta.clone(),
            sin_guardar: false,
            dentro: Dentro::Abriendo,
            otro: None,
            fallo: None,
            guardando: false,
            pregunta: false,
            mira: Task::ready(()),
            ida: ir::Ida::default(),
            margen: marcas::Margen::default(),
            memoria: teclado::Memoria::default(),
            marcado: Marcado::nuevo(cx, |este: &mut Self, _, _, cx| {
                este.franja(cx);
                este.no_se_puede(cx);
            }),
            foco: cx.focus_handle(),
        };
        let lee = cx.background_spawn({
            let ruta = ruta.clone();
            async move { lee(&ruta) }
        });
        cx.spawn_in(window, async move |este, cx| {
            let contenido = lee.await;
            este.update_in(cx, |este, window, cx| {
                este.pon(contenido, window, cx);
                if este.ruta != ruta {
                    // Ha cambiado de nombre mientras se leía.
                    este.repasa(window, cx);
                }
            })
            .ok();
        })
        .detach();
        este
    }

    /// Ha cambiado de nombre o de carpeta desde Lup: sigue siendo el mismo, también con lo que tenga sin guardar.
    pub fn se_muda(&mut self, ruta: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.ruta = ruta;
        if let Dentro::Texto { editor, .. } = &self.dentro {
            let (lengua, en_prosa) = como_se_escribe(&self.ruta);
            editor.update(cx, |editor, cx| {
                editor.set_highlighter(lengua, cx);
                editor.set_line_number(!en_prosa, window, cx);
                editor.set_soft_wrap(en_prosa, window, cx);
            });
        }
        self.repasa(window, cx);
        cx.notify();
    }

    /// Mientras se escribe en el disco no se le puede cambiar el nombre: acabaría en dos sitios.
    pub fn se_esta_guardando(&self) -> bool {
        self.guardando
    }

    pub fn nombre(&self) -> String {
        nombre_de(&self.ruta)
    }

    fn pon(&mut self, contenido: anyhow::Result<Contenido>, window: &mut Window, cx: &mut Context<Self>) {
        let tenia_foco = self.foco.is_focused(window);
        // La imagen de antes se quedaría en la memoria hasta cerrar Lup.
        if let Dentro::Imagen { imagen, .. } = &self.dentro {
            imagen.clone().remove_asset(cx);
        }
        self.dentro = match contenido {
            Ok(Contenido::Texto(leido)) => {
                let (lengua, en_prosa) = como_se_escribe(&self.ruta);
                let texto = leido.texto.clone();
                // La sangría, como la lleve el archivo: la de la librería es de dos espacios.
                let (tab_size, hard_tabs) = comentario::sangria(&texto).unwrap_or((4, false));
                let editor = cx.new(|cx| {
                    EditorState::new(window, cx)
                        .language(lengua)
                        .line_number(!en_prosa)
                        .soft_wrap(en_prosa)
                        .searchable(true)
                        .tab_size(TabSize { tab_size, hard_tabs })
                        .context_menu(false)
                        .default_value(texto)
                });
                let _oye = cx.subscribe(&editor, |este, _, suceso: &InputEvent, cx| {
                    if matches!(suceso, InputEvent::Change) {
                        este.ha_escrito(cx);
                    }
                });
                if tenia_foco {
                    window.focus(&editor.focus_handle(cx), cx);
                }
                self.dentro = Dentro::Texto { editor, leido, _oye };
                self.ya_se_ha_leido(window, cx);
                return cx.notify();
            }
            Ok(Contenido::Imagen { formato, bruto, cuando }) => {
                Dentro::Imagen { imagen: Arc::new(Image::from_bytes(formato, bruto)), cuando }
            }
            Err(error) => Dentro::NoSePuede(en_llano(&error)),
        };
        cx.notify();
    }

    fn ha_escrito(&mut self, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, leido, .. } = &self.dentro else { return };
        let ahora = editor.read(cx).value().as_ref() != leido.texto.as_str();
        if ahora != self.sin_guardar {
            self.sin_guardar = ahora;
            cx.emit(AvisoArchivo::Cambia);
            cx.notify();
        }
        self.marca_lo_cambiado(cx);
    }

    pub fn guarda(&mut self, _: &Guardar, window: &mut Window, cx: &mut Context<Self>) {
        self.escribe(false, window, cx);
    }

    /// La IA lo lee del disco: si aquí hay algo sin guardar, se guarda antes, o las líneas serían otras. Si no se
    /// puede, la franja dice por qué y no se pregunta nada.
    fn pregunta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.sin_guardar {
            return cx.emit(AvisoArchivo::Pregunta { guardado: false });
        }
        self.pregunta = true;
        self.escribe(false, window, cx);
    }

    /// `a_pesar_de_todo`: ya se ha avisado de que en el disco hay otra cosa.
    fn escribe(&mut self, a_pesar_de_todo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Dentro::Texto { editor, leido, .. } = &self.dentro else { return };
        if self.guardando {
            return;
        }
        let texto = editor.read(cx).value().to_string();
        let (ruta, abierto) = (self.ruta.clone(), leido.clone());
        // Lo que se estuviera leyendo ya no vale: esto lo va a cambiar.
        self.mira = Task::ready(());
        self.guardando = true;
        let escribe = cx.background_spawn(async move { guarda_en(&ruta, &texto, &abierto, a_pesar_de_todo) });
        cx.spawn_in(window, async move |este, cx| {
            let hecho = escribe.await;
            este.update(cx, |este, cx| {
                este.guardando = false;
                este.fallo = None;
                let pregunta = std::mem::take(&mut este.pregunta);
                match hecho {
                    Ok(Ok(nuevo)) => {
                        este.otro = None;
                        if let Dentro::Texto { leido, .. } = &mut este.dentro {
                            *leido = nuevo;
                        }
                        este.ha_escrito(cx);
                        este.mira_git(cx);
                        cx.emit(AvisoArchivo::Guardado);
                        if pregunta {
                            cx.emit(AvisoArchivo::Pregunta { guardado: true });
                        }
                    }
                    Ok(Err(otro)) => este.otro = Some(otro),
                    Err(error) => este.fallo = Some(t!("No se ha podido guardar. {}", en_llano(&error))),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Mira si alguien (casi siempre, una IA) lo ha cambiado fuera.
    pub fn repasa(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cuando = match &self.dentro {
            Dentro::Abriendo => return,
            // Al acabar de guardar ya se sabe lo que hay.
            _ if self.guardando => return,
            Dentro::Texto { leido, .. } if self.otro.is_none() => leido.cuando,
            Dentro::Imagen { cuando, .. } => *cuando,
            // Que no se pudiera leer se puede haber arreglado sin que cambie la fecha.
            Dentro::Texto { .. } | Dentro::NoSePuede(_) => None,
        };
        self.mira_git(cx);
        let ruta = self.ruta.clone();
        let relee = cx.background_spawn(async move { relee(&ruta, cuando) });
        self.mira = cx.spawn_in(window, async move |este, cx| {
            let Some(ahora) = relee.await else { return };
            este.update_in(cx, |este, window, cx| este.al_mirar(ahora, window, cx)).ok();
        });
    }

    fn al_mirar(&mut self, ahora: anyhow::Result<Contenido>, window: &mut Window, cx: &mut Context<Self>) {
        let Dentro::Texto { leido, .. } = &mut self.dentro else { return self.pon(ahora, window, cx) };
        match choca(leido, ahora) {
            Ok(igual) => {
                *leido = igual;
                self.otro = None;
            }
            Err(Otro::Texto(disco)) if !self.sin_guardar => return self.trae(disco, window, cx),
            Err(otro) => self.otro = Some(otro),
        }
        cx.notify();
    }

    fn trae(&mut self, disco: Leido, window: &mut Window, cx: &mut Context<Self>) {
        if let Dentro::Texto { editor, leido, .. } = &mut self.dentro {
            editor.update(cx, |editor, cx| traer::trae(editor, &disco.texto, window, cx));
            *leido = disco;
        }
        self.otro = None;
        self.fallo = None;
        self.ha_escrito(cx);
        cx.notify();
    }

    fn franja(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.otro.is_none() && self.fallo.is_none() {
            return None;
        }
        let t = cx.t();
        self.marcado.pieza(0);
        let franja = self
            .marcado
            .zona(Zona::Fija)
            .v_flex()
            .flex_none()
            .gap_2()
            .px_4()
            .py_2()
            .text_sm()
            .bg(t.realce())
            .border_b_1()
            .border_color(t.hebra())
            .children(self.fallo.clone().map(|fallo| div().text_color(t.grana()).child(self.marcado.llano(fallo, cx))))
            .children(self.otro.as_ref().map(|otro| self.aviso(otro, cx)));
        Some(self.marcado.con_menu(franja).into_any_element())
    }

    /// En lugar del archivo, por qué no se puede enseñar.
    fn no_se_puede(&self, cx: &App) -> Option<AnyElement> {
        let Dentro::NoSePuede(porque) = &self.dentro else { return None };
        self.marcado.pieza(1);
        let (porque, ruta) = (porque.clone(), self.ruta.display().to_string());
        let zona = en_medio(self.marcado.zona(Zona::Fija))
            .child(Icon::new(IconName::FileX).text_color(cx.t().lana_tenue()))
            .child(div().text_center().child(self.marcado.llano(porque, cx)))
            .child(div().text_xs().text_color(cx.t().lana_tenue()).child(self.marcado.llano(ruta, cx)));
        Some(self.marcado.con_menu(zona).into_any_element())
    }

    /// Qué ha pasado fuera y qué se puede hacer. Es el único sitio desde el que se guarda encima.
    fn aviso(&self, otro: &Otro, cx: &mut Context<Self>) -> Div {
        let encima = |letrero: &'static str| {
            let guarda = cx.listener(|este, _: &ClickEvent, window, cx| este.escribe(true, window, cx));
            Button::new("lo-mio").small().label(letrero).on_click(guarda)
        };
        let (que, botones) = match otro {
            Otro::Texto(_) => {
                let trae = cx.listener(|este, _: &ClickEvent, window, cx| {
                    if let Some(Otro::Texto(disco)) = este.otro.clone() {
                        este.trae(disco, window, cx);
                    }
                });
                (
                    t!("Alguien ha cambiado este archivo mientras lo tenías a medias.").to_string(),
                    vec![
                        encima(t!("Guardar lo mío encima")).ghost(),
                        Button::new("lo-otro").small().primary().label(t!("Traer lo nuevo")).on_click(trae),
                    ],
                )
            }
            Otro::NoEsta => (
                t!("Este archivo ya no está: puede que lo hayan borrado, movido o cambiado de nombre.").to_string(),
                vec![encima(t!("Crearlo otra vez")).primary()],
            ),
            Otro::NoSeLee(motivo) => {
                let mira = cx.listener(|este, _: &ClickEvent, window, cx| este.repasa(window, cx));
                let mut botones: Vec<Button> = Vec::new();
                if self.sin_guardar {
                    botones.push(encima(t!("Guardar lo mío encima")).ghost());
                }
                botones.push(Button::new("mira").small().primary().label(t!("Volver a mirar")).on_click(mira));
                (t!("Ahora no se puede leer este archivo, y puede que haya cambiado. {motivo}"), botones)
            }
        };
        let que = self.marcado.llano(que, cx);
        div().h_flex().flex_wrap().gap_2().child(div().flex_1().min_w(px(200.)).child(que)).children(botones)
    }
}

/// Con qué colores va, por cómo acaba su nombre, y si es para leer de corrido: entonces, sin números de línea.
fn como_se_escribe(ruta: &Path) -> (String, bool) {
    let lengua = ruta.extension().and_then(|e| e.to_str()).unwrap_or("text").to_lowercase();
    let en_prosa = matches!(lengua.as_str(), "md" | "txt" | "text");
    (lengua, en_prosa)
}

fn en_medio(hueco: Div) -> Div {
    hueco.v_flex().size_full().items_center().justify_center().gap_2().px_6()
}

impl Render for Archivo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.marcado.empieza();
        Self::oye_las_teclas(div(), cx)
            .v_flex()
            .size_full()
            .key_context("Archivo")
            .track_focus(&self.foco)
            .on_action(cx.listener(Self::guarda))
            .children(self.franja(cx))
            .child(div().flex_1().min_h_0().relative().map(|hueco| match &self.dentro {
                Dentro::Abriendo => hueco,
                Dentro::Texto { editor, .. } => {
                    hueco.child(self.el_editor(editor, cx)).children(self.cuadro_de_la_linea(cx))
                }
                Dentro::Imagen { imagen, .. } => hueco.child(
                    en_medio(div())
                        .p_6()
                        .child(img(imagen.clone()).max_w_full().max_h_full().object_fit(ObjectFit::ScaleDown)),
                ),
                Dentro::NoSePuede(_) => hueco.children(self.no_se_puede(cx)),
            }))
            .children(self.marcado.aviso(cx))
    }
}

#[cfg(test)]
mod pruebas {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::time::{Duration, SystemTime};

    use super::{Contenido, Leido, Otro, choca, deshace, entiende, guarda_en, lee, relee};
    use crate::repo::pruebas::Carpeta;

    fn leido(bruto: &str) -> Leido {
        entiende(bruto.as_bytes().to_vec(), None).unwrap()
    }

    #[test]
    fn se_guarda_como_estaba_escrito() {
        for bruto in ["\u{feff}uno\r\ndos\r\n", "uno\ndos\n", "uno\r\ndos", "", "\r\n\n", "uno\r\r\ndos\r\n"] {
            let leido = leido(bruto);
            assert!(!leido.texto.contains('\r') && !leido.texto.contains('\u{feff}'));
            assert_eq!(deshace(&leido.texto, &leido), bruto);
        }
        // Un «\r» suelto no acaba ninguna línea: es una letra más.
        for bruto in ["uno\rdos\r", "uno\rdos\r\ntres\n\r"] {
            let leido = leido(bruto);
            assert_eq!(deshace(&leido.texto, &leido), bruto);
        }
    }

    #[test]
    fn los_finales_de_linea_mezclados_se_quedan_como_estaban() {
        let bruto = "uno\r\ndos\ntres\r\n";
        let leido = entiende(bruto.as_bytes().to_vec(), None).unwrap();
        assert_eq!(deshace(&leido.texto, &leido), bruto);
        assert_eq!(deshace("uno\ndos\nnueva\ntres\n", &leido), "uno\r\ndos\nnueva\r\ntres\r\n");
    }

    #[test]
    fn cada_linea_conserva_su_final_aunque_se_mueva() {
        let antes = leido("uno\r\ndos\ntres\r\ncuatro\r\ncinco");
        for (ahora, escrito) in [
            // Al quitar una, la siguiente no hereda su final.
            ("uno\ntres\ncuatro\ncinco", "uno\r\ntres\r\ncuatro\r\ncinco"),
            ("uno\ntres\ncuatro\ndos\ncinco", "uno\r\ntres\r\ncuatro\r\ndos\ncinco"),
            // La que cambia cuenta como nueva.
            ("uno\nDOS\ntres\ncuatro\ncinco", "uno\r\nDOS\r\ntres\r\ncuatro\r\ncinco"),
            ("uno\ndos\ntres\ncuatro\ncinco\nseis", "uno\r\ndos\ntres\r\ncuatro\r\ncinco\r\nseis"),
            ("", ""),
        ] {
            assert_eq!(deshace(ahora, &antes), escrito);
        }
    }

    #[test]
    fn un_archivo_enorme_ni_se_cuelga_ni_pierde_los_finales() {
        // Con la primera y la última distintas, lo de en medio es demasiado para compararlo línea a línea.
        let bruto: String =
            (0..50_000).map(|n| format!("línea {n}{}\n", if n % 3 == 0 { "" } else { "\r" })).collect();
        let antes = leido(&bruto);
        let ahora = format!("primera\n{}última\n", antes.texto);
        assert!(deshace(&ahora, &antes) == format!("primera\r\n{bruto}última\r\n"));
    }

    #[test]
    fn sin_ningun_salto_de_linea_se_recuerda_el_de_antes() {
        let carpeta = Carpeta::nueva("sin-saltos");
        let ruta = carpeta.join("a.txt");
        std::fs::write(&ruta, "uno\r\ndos\r\n").unwrap();
        let abierto = leido("uno\r\ndos\r\n");
        let guardado = guarda_en(&ruta, "uno", &abierto, false).unwrap().unwrap();
        guarda_en(&ruta, "uno\ndos\n", &guardado, false).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&ruta).unwrap(), "uno\r\ndos\r\n");
    }

    #[test]
    fn que_no_se_pueda_leer_cuenta_como_que_ha_cambiado() {
        let carpeta = Carpeta::nueva("choca");
        let ruta = carpeta.join("a.txt");
        std::fs::write(&ruta, "uno\r\ndos\r\n").unwrap();
        let Ok(Contenido::Texto(abierto)) = lee(&ruta) else { panic!("es un texto") };
        let mira = || choca(&abierto, lee(&ruta));
        assert_eq!(mira(), Ok(abierto.clone()));

        // Con otros finales es lo mismo, y se seguirá con los que tenga ahora.
        std::fs::write(&ruta, "uno\ndos\n").unwrap();
        assert_eq!(deshace("uno\ndos\ntres\n", &mira().unwrap()), "uno\ndos\ntres\n");

        std::fs::write(&ruta, "otra cosa\n").unwrap();
        assert!(matches!(mira(), Err(Otro::Texto(disco)) if disco.texto == "otra cosa\n"));
        std::fs::write(&ruta, [0, 1, 2]).unwrap();
        assert_eq!(mira(), Err(Otro::NoSeLee("No es un archivo de texto.".into())));
        let cogido = OpenOptions::new().read(true).share_mode(0).open(&ruta).unwrap();
        assert_eq!(mira(), Err(Otro::NoSeLee("Lo está usando otro programa.".into())));
        drop(cogido);
        std::fs::remove_file(&ruta).unwrap();
        assert_eq!(mira(), Err(Otro::NoEsta));
    }

    #[test]
    fn encima_de_otra_cosa_solo_se_guarda_si_se_elige() {
        let carpeta = Carpeta::nueva("encima");
        let ruta = carpeta.join("dentro/a.txt");
        std::fs::create_dir_all(carpeta.join("dentro")).unwrap();
        std::fs::write(&ruta, "uno\r\n").unwrap();
        let disco = || std::fs::read_to_string(&ruta).unwrap();
        let abierto = leido("uno\r\n");
        let guardado = guarda_en(&ruta, "uno\ndos\n", &abierto, false).unwrap().unwrap();
        assert_eq!((disco().as_str(), guardado.texto.as_str()), ("uno\r\ndos\r\n", "uno\ndos\n"));

        // Para quien abrió lo de antes, ya hay otro texto. Si es justo el suyo, no hay nada que preguntar.
        assert_eq!(guarda_en(&ruta, "mío\n", &abierto, false).unwrap(), Err(Otro::Texto(guardado.clone())));
        assert_eq!(guarda_en(&ruta, "uno\ndos\n", &abierto, false).unwrap(), Ok(guardado.clone()));
        assert_eq!(disco(), "uno\r\ndos\r\n");
        let guardado = guarda_en(&ruta, "mío\n", &abierto, true).unwrap().unwrap();
        assert_eq!(disco(), "mío\r\n");

        // Hay programas que dejan escribir y no leer: no se sabe lo que se pisaría.
        let coge = || OpenOptions::new().write(true).share_mode(2).open(&ruta).unwrap();
        let cogido = coge();
        let hecho = guarda_en(&ruta, "encima\n", &guardado, false).unwrap();
        drop(cogido);
        assert_eq!((hecho, disco().as_str()), (Err(Otro::NoSeLee("Lo está usando otro programa.".into())), "mío\r\n"));
        let cogido = coge();
        let hecho = guarda_en(&ruta, "encima\n", &guardado, true).unwrap();
        drop(cogido);
        assert_eq!((hecho.unwrap().texto.as_str(), disco().as_str()), ("encima\n", "encima\r\n"));

        // Y si ha desaparecido, hasta con su carpeta, no se vuelve a crear solo.
        std::fs::remove_dir_all(carpeta.join("dentro")).unwrap();
        assert_eq!(guarda_en(&ruta, "encima\n", &guardado, false).unwrap(), Err(Otro::NoEsta));
        assert!(!carpeta.join("dentro").exists());
        guarda_en(&ruta, "encima\n", &guardado, true).unwrap().unwrap();
        assert_eq!(disco(), "encima\r\n");
    }

    #[test]
    fn se_vuelve_a_leer_lo_que_ha_cambiado_y_lo_que_no_se_pudo_leer() {
        let carpeta = Carpeta::nueva("relee");
        for nombre in ["a.txt", "a.png"] {
            let ruta = carpeta.join(nombre);
            std::fs::write(&ruta, "uno").unwrap();
            let cuando = match lee(&ruta).unwrap() {
                Contenido::Texto(leido) => leido.cuando,
                Contenido::Imagen { cuando, .. } => cuando,
            };
            assert!(cuando.is_some() && relee(&ruta, cuando).is_none());
            assert!(relee(&ruta, None).unwrap().is_ok());

            let luego = SystemTime::now() + Duration::from_secs(5);
            OpenOptions::new().write(true).open(&ruta).unwrap().set_modified(luego).unwrap();
            assert!(relee(&ruta, cuando).unwrap().is_ok());
            std::fs::remove_file(&ruta).unwrap();
            assert!(relee(&ruta, cuando).unwrap().is_err());
        }
    }

    #[test]
    fn lo_que_no_es_texto_no_se_abre() {
        assert!(entiende(vec![b'a', 0, b'b'], None).is_err());
        assert!(entiende(vec![0xF1, b'a'], None).unwrap_err().to_string().contains("UTF-8"));
    }
}
