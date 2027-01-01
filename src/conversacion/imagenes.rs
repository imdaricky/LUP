// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las imágenes de lo hablado, en pequeño y sin abrir nada: las que manda la persona, las que lee, dibuja o devuelve un
//! paso y las que nombra una respuesta. Al pulsar una se ve a toda la ventana, y de ahí se pasa a las demás del chat.

use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use gpui_kit::*;

use super::enlaces::sin_codigo;
use super::pasos::Tanda;
use super::{Adjunto, AvisoHilo, Conversacion};
use crate::charla::{Paso, Pieza};
use crate::efectos;
use crate::historial;
use crate::ias::Ia;
use crate::idioma::t;
use crate::imagenes::{self, DeDonde, Miniatura, Una, es_dibujo, es_imagen};
use crate::motor::herramienta::{Cambio, Clase, Como, cambios, describe, nombre_de_archivo};
use crate::motor::{Aparte, Imagen, Suceso, texto};
use crate::piezas::Pulsable as _;
use crate::red;
use crate::tema::{ConTintes as _, esquina};

/// Las que se ven de un tramo sin abrirlo. De más, se dice cuántas faltan.
const A_LA_VISTA: usize = 4;
/// Las que se enseñan de una respuesta que nombre muchas.
const NOMBRADAS: usize = 6;
/// Si hay varias, van en fila y más bajas.
const ALTA_EN_FILA: f32 = 150.;
const ANCHA_EN_FILA: f32 = 260.;
/// De cuántos pasos se tienen a mano las que han devuelto. Las de antes se buscan en lo que guarda Claude.
const PASOS_A_MANO: usize = 40;
/// Como salen en el resultado de un paso, donde iba una.
const SU_SITIO: &str = "[imagen]";

#[derive(Clone)]
pub(super) enum Pequena {
    Abriendo,
    Lista(Miniatura),
    NoSePuede,
}

impl Pequena {
    pub fn lista(self) -> Option<Miniatura> {
        if let Self::Lista(mini) = self { Some(mini) } else { None }
    }
}

#[derive(Default)]
pub(super) struct DelChat {
    /// Por su clave, desde que se ven por primera vez.
    pequenas: HashMap<String, Pequena>,
    /// Las que se le han mandado desde aquí, por cuándo y con qué texto.
    mandadas: HashMap<(u64, String), Vec<Adjunto>>,
    /// Las que ha devuelto cada paso desde que se abrió, las últimas al final.
    devueltas: VecDeque<(String, Vec<Arc<Image>>)>,
    /// Los archivos en los que Claude tiene esta conversación, y de qué sesión y cuántas de antes son.
    archivos: Option<(String, usize, Arc<[PathBuf]>)>,
    /// Las que nombra cada respuesta, para no buscarlas a cada pintada.
    nombradas: HashMap<u64, Vec<PathBuf>>,
}

/// A qué pieza hay que volver a medir, aunque mientras tanto haya cambiado de sitio.
enum Duena {
    Paso(String),
    Persona(Option<u64>, String),
    Respuesta(String),
}

impl Duena {
    fn de(pieza: &Pieza) -> Option<Self> {
        Some(match pieza {
            Pieza::Paso(paso) => Self::Paso(paso.id.clone()),
            Pieza::Persona { texto, cuando, .. } => Self::Persona(*cuando, texto.clone()),
            Pieza::Respuesta { texto, .. } => Self::Respuesta(texto.clone()),
            _ => return None,
        })
    }

    fn es(&self, pieza: &Pieza) -> bool {
        match (self, pieza) {
            (Self::Paso(id), Pieza::Paso(paso)) => paso.id == *id,
            (Self::Persona(suyo, dicho), Pieza::Persona { texto, cuando, .. }) => suyo == cuando && dicho == texto,
            (Self::Respuesta(dicho), Pieza::Respuesta { texto, .. }) => dicho == texto,
            _ => false,
        }
    }
}

fn huella(texto: &str) -> u64 {
    let mut sale = DefaultHasher::new();
    texto.hash(&mut sale);
    sale.finish()
}

// ---------------------------------------------------------------------------------------------
// Cuáles hay

impl Conversacion {
    /// Apunta las de lo que se acaba de mandar, para enseñarlas con ello.
    pub(super) fn apunta_las_mandadas(&mut self, adjuntos: &[Adjunto]) {
        if let (Some(Pieza::Persona { texto, cuando: Some(cuando), .. }), false) = (self.charla.piezas.last(), adjuntos.is_empty()) {
            self.imagenes.mandadas.insert((*cuando, texto.clone()), adjuntos.to_vec());
        }
    }

    /// Un paso suyo, o de uno de sus agentes, ha devuelto alguna.
    pub(super) fn apunta_las_devueltas(&mut self, suceso: &Suceso) {
        let suceso = match suceso {
            Suceso::Aparte { que: Aparte::Hace(suceso), .. } => suceso,
            otro => otro,
        };
        let Suceso::Imagenes { id, suyas } = suceso else { return };
        let suyas: Vec<Arc<Image>> = suyas.iter().filter_map(descifra).collect();
        self.imagenes.devueltas.push_back((id.clone(), suyas));
        let sobran = self.imagenes.devueltas.len().saturating_sub(PASOS_A_MANO);
        self.imagenes.devueltas.drain(..sobran);
    }

    /// Dónde las tiene guardadas Claude: en la conversación de ahora y en las que hubo antes aquí.
    fn donde_las_guarda(&mut self) -> Option<Arc<[PathBuf]>> {
        let sesion = self.hilo.sesion.as_deref().filter(|_| self.hilo.ia == Ia::Claude)?;
        let cuantas = self.hilo.antes.len();
        if let Some((de, antes, archivos)) = &self.imagenes.archivos
            && (de.as_str(), *antes) == (sesion, cuantas)
        {
            return Some(archivos.clone());
        }
        let sesiones = std::iter::once(sesion).chain(self.hilo.antes.iter().rev().map(|tramo| tramo.sesion.as_str()));
        let archivos: Arc<[PathBuf]> = sesiones.filter_map(|suya| historial::archivo_de(&self.hilo.proyecto, suya)).collect();
        self.imagenes.archivos = Some((sesion.into(), cuantas, archivos.clone()));
        Some(archivos)
    }

    /// Las de esa pieza, en orden.
    pub(super) fn las_de(&mut self, ix: usize) -> Vec<Una> {
        let Some(pieza) = self.la_charla().piezas.get(ix).cloned() else { return vec![] };
        match pieza {
            Pieza::Persona { texto, imagenes: cuantas @ 1.., cuando, numero } => self.las_de_la_persona(texto, cuantas, cuando, numero),
            Pieza::Paso(paso) => self.las_de_un_paso(&paso),
            Pieza::Respuesta { texto, acabada: true, .. } => self.las_nombradas(ix, &texto),
            _ => vec![],
        }
    }

    fn las_de_la_persona(&mut self, texto: String, cuantas: usize, cuando: Option<u64>, numero: Option<String>) -> Vec<Una> {
        const NOMBRE: &str = "Tu imagen";
        if let Some(cuando) = cuando {
            let de_cual = huella(&texto);
            if let Some(suyas) = self.imagenes.mandadas.get(&(cuando, texto)) {
                let una = |(n, suya): (usize, &Adjunto)| Una {
                    clave: format!("tuya-{cuando}-{de_cual}-{n}"),
                    nombre: NOMBRE.into(),
                    de: DeDonde::Suelta(suya.0.clone()),
                    archivo: None,
                };
                return suyas.iter().enumerate().map(una).collect();
            }
        }
        let (Some(de), Some(donde)) = (numero, self.donde_las_guarda()) else { return vec![] };
        las_apuntadas(&donde, &de, cuantas, NOMBRE)
    }

    fn las_de_un_paso(&mut self, paso: &Paso) -> Vec<Una> {
        let Some(fin) = paso.resultado.as_ref().filter(|fin| !fin.error) else { return vec![] };
        let con_archivo = |(n, (ruta, dibujo)): (usize, (String, Option<String>))| {
            let ruta = red::desde(&self.hilo.proyecto, &ruta)?;
            Some(Una {
                clave: format!("{}#{n}", paso.id),
                nombre: nombre_de_archivo(&ruta.to_string_lossy()),
                de: dibujo.map_or_else(|| DeDonde::Archivo(ruta.clone()), DeDonde::Escrito),
                archivo: Some(ruta),
            })
        };
        let suyas: Vec<Una> = las_que_toca(paso).into_iter().enumerate().filter_map(con_archivo).collect();
        if !suyas.is_empty() {
            return suyas;
        }
        const NOMBRE: &str = "Imagen de un paso";
        if let Some((_, suyas)) = self.imagenes.devueltas.iter().rfind(|(id, _)| *id == paso.id) {
            let una = |(n, suya): (usize, &Arc<Image>)| Una {
                clave: format!("{}#{n}", paso.id),
                nombre: NOMBRE.into(),
                de: DeDonde::Suelta(suya.clone()),
                archivo: None,
            };
            return suyas.iter().enumerate().map(una).collect();
        }
        let cuantas = fin.texto.lines().filter(|linea| *linea == SU_SITIO).count();
        match self.donde_las_guarda().filter(|_| cuantas > 0) {
            Some(donde) => las_apuntadas(&donde, &paso.id, cuantas, NOMBRE),
            None => vec![],
        }
    }

    /// Las que nombra una respuesta por su ruta, si están en el proyecto y no se han visto ya en lo que hizo para darla.
    fn las_nombradas(&mut self, ix: usize, dicho: &str) -> Vec<Una> {
        let cual = huella(dicho);
        if !self.imagenes.nombradas.contains_key(&cual) {
            let proyecto = self.hilo.proyecto.clone();
            let de_su_turno = self.la_charla().piezas[..ix].iter().rev().take_while(|pieza| !matches!(pieza, Pieza::Persona { .. }));
            let vistas: Vec<PathBuf> = de_su_turno
                .filter_map(|pieza| if let Pieza::Paso(paso) = pieza { Some(las_que_toca(paso)) } else { None })
                .flatten()
                .filter_map(|(ruta, _)| dentro(&proyecto, &ruta))
                .collect();
            let mut suyas: Vec<PathBuf> = vec![];
            for ruta in nombradas(dicho).iter().filter_map(|ruta| dentro(&proyecto, ruta)) {
                if suyas.len() < NOMBRADAS && !vistas.contains(&ruta) && !suyas.contains(&ruta) && ruta.is_file() {
                    suyas.push(ruta);
                }
            }
            self.imagenes.nombradas.insert(cual, suyas);
        }
        let una = |(n, ruta): (usize, &PathBuf)| Una {
            clave: format!("dicha-{cual}-{n}"),
            nombre: nombre_de_archivo(&ruta.to_string_lossy()),
            de: DeDonde::Archivo(ruta.clone()),
            archivo: Some(ruta.clone()),
        };
        self.imagenes.nombradas[&cual].iter().enumerate().map(una).collect()
    }
}

fn descifra(imagen: &Imagen) -> Option<Arc<Image>> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(&imagen.base64).ok()?;
    Some(Arc::new(Image::from_bytes(ImageFormat::from_mime_type(&imagen.tipo)?, bytes)))
}

fn las_apuntadas(donde: &Arc<[PathBuf]>, de: &str, cuantas: usize, nombre: &str) -> Vec<Una> {
    let una = |cual| Una {
        clave: format!("{de}#{cual}"),
        nombre: nombre.into(),
        de: DeDonde::Apuntada { donde: donde.clone(), de: de.into(), cual },
        archivo: None,
    };
    (0..cuantas).map(una).collect()
}

/// Las rutas de las imágenes que salen en un paso y, si la ha dibujado él, su dibujo.
fn las_que_toca(paso: &Paso) -> Vec<(String, Option<String>)> {
    if paso.nombre == "SendUserFile" {
        let archivos = paso.entrada["files"].as_array().into_iter().flatten().filter_map(|uno| uno.as_str());
        return archivos.filter(|ruta| es_imagen(ruta)).map(|ruta| (ruta.to_string(), None)).collect();
    }
    let ruta = texto(&paso.entrada, "file_path");
    match describe(&paso.nombre, &paso.entrada).clase {
        Clase::Lectura if es_imagen(ruta) => vec![(ruta.into(), None)],
        Clase::Edicion => match cambios(&paso.nombre, &paso.entrada).as_slice() {
            [Cambio { ruta, como: Como::Reescribe, .. }] if es_dibujo(ruta) => {
                vec![(ruta.clone(), Some(texto(&paso.entrada, "content").into()))]
            }
            _ => vec![],
        },
        _ => vec![],
    }
}

/// La ruta entera, si cae dentro del proyecto: por otra, una respuesta podría enseñar cualquier foto del ordenador a
/// quien esté mirando la pantalla.
fn dentro(proyecto: &Path, dicha: &str) -> Option<PathBuf> {
    let mut ruta = PathBuf::new();
    for parte in red::desde(proyecto, dicha)?.components() {
        match parte {
            Component::ParentDir => {
                ruta.pop();
            }
            Component::CurDir => {}
            otra => ruta.push(otra),
        }
    }
    let en_llano = |ruta: &Path| ruta.to_string_lossy().replace('\\', "/").to_lowercase();
    let (suya, casa) = (en_llano(&ruta), en_llano(proyecto));
    suya.strip_prefix(casa.trim_end_matches('/')).is_some_and(|resto| resto.starts_with('/')).then_some(ruta)
}

/// Lo que en una respuesta parece la ruta de una imagen: suelta, entre comillas de código o en un enlace. En un trozo
/// de código no se mira, que ahí puede ser un ejemplo.
fn nombradas(dicho: &str) -> Vec<String> {
    const ALREDEDOR: &[char] = &['(', ')', '[', ']', '{', '}', '<', '>', '«', '»', '“', '”', '"', '\'', '*', ',', '.', ';', ':', '!', '?', '¿', '¡', '|'];
    let mut suyas: Vec<String> = vec![];
    let mut apunta = |ruta: &str| {
        let ruta = ruta.trim();
        if es_imagen(ruta) && !ruta.contains("://") && !suyas.iter().any(|otra| otra == ruta) {
            suyas.push(ruta.into());
        }
    };
    let mut en_un_bloque = false;
    for linea in dicho.lines() {
        if ["```", "~~~"].iter().any(|valla| linea.trim_start().starts_with(valla)) {
            en_un_bloque = !en_un_bloque;
            continue;
        }
        if en_un_bloque {
            continue;
        }
        // Lo que va entre comillas de código son los trozos impares.
        for (n, trozo) in linea.split('`').enumerate() {
            if n % 2 == 1 {
                apunta(trozo);
                continue;
            }
            for enlace in trozo.split("](").skip(1) {
                apunta(&sin_codigo(enlace.split(')').next().unwrap_or_default()));
            }
            // Lo demás, palabra a palabra. Detrás de un «](» lo primero es la ruta, ya mirada.
            for (n, parte) in trozo.split("](").enumerate() {
                let suelto = if n == 0 { parte } else { parte.split_once(')').map_or("", |(_, detras)| detras) };
                suelto.split_whitespace().for_each(|palabra| apunta(palabra.trim_matches(ALREDEDOR)));
            }
        }
    }
    suyas
}

// ---------------------------------------------------------------------------------------------
// Cómo se ven

impl Conversacion {
    /// La pequeña, o por dónde va. La primera vez la pide.
    fn pequena(&mut self, ix: usize, una: &Una, cx: &mut Context<Self>) -> Pequena {
        if let Some(sabida) = self.imagenes.pequenas.get(&una.clave) {
            return sabida.clone();
        }
        self.imagenes.pequenas.insert(una.clave.clone(), Pequena::Abriendo);
        let duena = self.la_charla().piezas.get(ix).and_then(Duena::de);
        let (clave, de) = (una.clave.clone(), una.de.clone());
        let abre = cx.background_spawn(async move { imagenes::abre(de) });
        cx.spawn(async move |este, cx| {
            let mini = abre.await.map_or(Pequena::NoSePuede, Pequena::Lista);
            este.update(cx, |este, cx| {
                este.imagenes.pequenas.insert(clave, mini);
                let suya = |duena: &Duena| este.la_charla().piezas.iter().rposition(|pieza| duena.es(pieza));
                if let Some(ix) = duena.as_ref().and_then(suya) {
                    este.remide_su_tramo(ix, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        Pequena::Abriendo
    }

    /// La primera de un paso, para su ventanita.
    pub(super) fn la_del_paso(&mut self, ix: usize, cx: &mut Context<Self>) -> Option<(Una, Miniatura)> {
        let una = self.las_de(ix).into_iter().next()?;
        let mini = self.pequena(ix, &una, cx).lista()?;
        Some((una, mini))
    }

    /// Las que salen en ese tramo de trabajo, debajo de su renglón.
    pub(super) fn imagenes_de(&mut self, tanda: Tanda, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut suyas: Vec<(usize, Una)> = vec![];
        for ix in tanda.primero..=tanda.ultimo {
            for una in self.las_de(ix) {
                // La misma vuelta a mirar es una, y vale cómo ha quedado.
                suyas.retain(|(_, otra)| una.archivo.is_none() || otra.archivo != una.archivo);
                suyas.push((ix, una));
            }
        }
        let sobran = suyas.len().saturating_sub(A_LA_VISTA);
        let fila = self.en_fila(suyas.split_off(sobran), cx)?;
        let cuantas = (sobran > 0).then(|| {
            let dicho = if sobran == 1 { t!("Y una más, al abrirlo").to_string() } else { t!("Y {sobran} más, al abrirlo") };
            div().pt_1().text_sm().text_color(cx.t().lana_tenue()).child(dicho)
        });
        Some(div().pt_2().pb_1().child(fila).children(cuantas).into_any_element())
    }

    /// Las que lleva un mensaje de la persona o una respuesta. Nada, si no lleva ninguna que se pueda enseñar.
    pub(super) fn imagenes_del_mensaje(&mut self, ix: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let suyas = self.las_de(ix).into_iter().map(|una| (ix, una)).collect();
        Some(self.en_fila(suyas, cx)?.into_any_element())
    }

    fn en_fila(&mut self, unas: Vec<(usize, Una)>, cx: &mut Context<Self>) -> Option<Div> {
        let (mut listas, mut abriendo) = (vec![], false);
        for (ix, una) in unas {
            match self.pequena(ix, &una, cx) {
                Pequena::Lista(mini) => listas.push((una, mini)),
                Pequena::Abriendo => abriendo = true,
                Pequena::NoSePuede => {}
            }
        }
        if listas.is_empty() {
            return abriendo.then(div);
        }
        let sola = listas.len() == 1 && !abriendo;
        let fila = listas.into_iter().map(|(una, mini)| self.una_pequena(una, mini, sola, cx)).collect::<Vec<_>>();
        Some(div().flex().flex_wrap().items_start().gap(px(8.)).children(fila))
    }

    fn una_pequena(&self, una: Una, mini: Miniatura, sola: bool, cx: &mut Context<Self>) -> AnyElement {
        const LADOS: f32 = 56.;
        let cabe = self.hueco.map_or(imagenes::ANCHA, |hueco| f32::from(hueco.size.width) - LADOS).max(80.);
        let (ancha, alta) = if sola { (imagenes::ANCHA, imagenes::ALTA) } else { (ANCHA_EN_FILA, ALTA_EN_FILA) };
        let encoge = (ancha.min(cabe) / mini.ancho).min(alta / mini.alto).min(1.);
        let id = SharedString::from(format!("imagen-{}", una.clave));
        let clave = una.clave;
        let caja = div()
            .id(id.clone())
            .pulsable(t!("Ver en grande: {}", una.nombre))
            .flex_none()
            .cursor_pointer()
            .rounded(esquina(10.))
            .overflow_hidden()
            .hover(|caja| caja.opacity(0.88))
            .child(
                img(mini.imagen)
                    .w(px((mini.ancho * encoge).floor().max(1.)))
                    .h(px((mini.alto * encoge).floor().max(1.)))
                    .rounded(esquina(10.)),
            )
            .on_click(cx.listener(move |este, _, _, cx| {
                if !este.marcado.ha_arrastrado() {
                    este.la_ve_en_grande(&clave, cx);
                }
            }));
        if cx.reduce_motion() || self.marcado.leyendo() {
            return caja.into_any_element();
        }
        // Aparecen con suavidad, y solo la primera vez que se ven.
        caja.with_animation(id, Animation::new(Duration::from_millis(320)), |caja, va| caja.opacity(efectos::frena(va))).into_any_element()
    }

    /// Dentro de la ventanita de un paso, que ya tiene su marco: con lo que mide la de verdad.
    pub(super) fn marco_de(&self, una: Una, mini: &Miniatura, cx: &mut Context<Self>) -> Div {
        const ANCHA: f32 = 320.;
        let (t, encoge) = (cx.t(), (ANCHA / mini.ancho).min(1.));
        let clave = una.clave;
        div()
            .flex()
            .items_end()
            .gap_3()
            .px_3()
            .pb_3()
            .child(
                div()
                    .id(SharedString::from(format!("marco-{clave}")))
                    .pulsable(t!("Ver en grande: {}", una.nombre))
                    .flex_none()
                    .cursor_pointer()
                    .hover(|caja| caja.opacity(0.88))
                    .child(
                        img(mini.imagen.clone())
                            .w(px((mini.ancho * encoge).floor().max(1.)))
                            .h(px((mini.alto * encoge).floor().max(1.)))
                            .rounded(esquina(6.)),
                    )
                    .on_click(cx.listener(move |este, _, _, cx| este.la_ve_en_grande(&clave, cx))),
            )
            .child(div().text_xs().text_color(t.lana_tenue()).child(format!("{} × {}", mini.mide.0, mini.mide.1)))
    }

    /// Cuántas son, con palabras: cuando no se puede enseñar ninguna.
    pub(super) fn imagenes_dichas(&self, cuantas: usize, cx: &App) -> Option<Div> {
        let dicho = match cuantas {
            0 => return None,
            1 => t!("Una imagen").into(),
            _ => t!("{cuantas} imágenes"),
        };
        Some(div().text_sm().text_color(cx.t().lana_tenue()).child(dicho))
    }

    /// A toda la ventana, con las demás del chat a los lados. El mismo archivo mirado varias veces sale una.
    fn la_ve_en_grande(&mut self, clave: &str, cx: &mut Context<Self>) {
        let mut todas: Vec<Una> = vec![];
        for ix in 0..self.la_charla().piezas.len() {
            for una in self.las_de(ix) {
                match todas.iter_mut().find(|otra| una.archivo.is_some() && otra.archivo == una.archivo) {
                    Some(otra) if otra.clave != clave => *otra = una,
                    Some(_) => {}
                    None => todas.push(una),
                }
            }
        }
        todas.retain(|una| una.clave == clave || !matches!(self.imagenes.pequenas.get(&una.clave), Some(Pequena::NoSePuede)));
        if let Some(cual) = todas.iter().position(|una| una.clave == clave) {
            cx.emit(AvisoHilo::Imagen(todas, cual));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{dentro, nombradas};

    #[test]
    fn encuentra_las_imagenes_que_nombra_una_respuesta() {
        for (dicho, suyas) in [
            ("He dejado la portada en `web/portada.png`.", vec!["web/portada.png"]),
            ("Mira web/pan.jpg, y también (fotos/horno.webp).", vec!["web/pan.jpg", "fotos/horno.webp"]),
            ("![La portada](web/mi%20portada.png) y [el logo](logo.svg)", vec!["web/mi portada.png", "logo.svg"]),
            ("**logo.svg** y otra vez `logo.svg`", vec!["logo.svg"]),
            ("`mis fotos/el horno.png`", vec!["mis fotos/el horno.png"]),
            ("| `a.png` | b.gif |", vec!["a.png", "b.gif"]),
            ("```\nweb/portada.png\n```\ny nada más", vec![]),
            ("https://ejemplo.es/a.png y [otra](https://ejemplo.es/b.png)", vec![]),
            ("Es un .png normal, en PNG", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(nombradas(dicho), suyas, "{dicho}");
        }
    }

    #[test]
    fn solo_las_del_proyecto() {
        let obra = Path::new(r"C:\casa\obrador");
        let si = |dicha: &str| dentro(obra, dicha).map(|ruta| ruta.to_string_lossy().replace('\\', "/"));
        assert_eq!(si("web/pan.png").as_deref(), Some("C:/casa/obrador/web/pan.png"));
        assert_eq!(si("./web/../pan.png").as_deref(), Some("C:/casa/obrador/pan.png"));
        assert!(si(r"C:\Casa\Obrador\pan.png").is_some());
        for no in ["../fotos/yo.png", r"C:\casa\obrador2\pan.png", r"D:\pan.png", r"\\malo\x\pan.png", "//malo/x/pan.png", "web/../../yo.png"] {
            assert_eq!(si(no), None, "{no}");
        }
    }
}
