// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Al elegir un proyecto ya empezado, dónde se dejó: el último chat, lo que está sin guardar, lo que quedó a medias o
//! empezar de nuevo. Una línea para cada cosa. Al escribir o al elegir una, se van.

use std::path::Path;
use std::time::{Instant, UNIX_EPOCH};

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use super::{AvisoLanzador, FILA, Lanzador};
use crate::charla::{Charla, Pieza, PorDonde};
use crate::efectos;
use crate::guardado;
use crate::idioma::t;
use crate::motor::herramienta::{nombre_de_archivo, recorta};
use crate::piezas::{Pulsable as _, hace};
use crate::repo;
use crate::tema::ConTintes as _;

/// Un chat de este proyecto, con lo que hace falta para volver a él.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chat {
    pub id: u64,
    pub titulo: String,
    pub con: &'static str,
    pub cuando: u64,
    pub sesion: Option<String>,
    /// Lo que se dejó escrito sin mandar.
    pub borrador: String,
    /// Está en ello ahora mismo: no ha quedado nada a medias.
    pub trabaja: bool,
}

/// Lo que se quedó sin acabar.
#[derive(Debug, Clone, PartialEq)]
enum Pendiente {
    Pasos(PorDonde),
    SinMandar(String),
    SinContestar,
}

#[derive(Default)]
pub(super) struct DondeQuedo {
    se_ve: bool,
    /// Del más nuevo al más viejo.
    chats: Vec<Chat>,
    sin_guardar: Vec<String>,
    pendiente: Option<(Chat, Pendiente)>,
    _mira: Option<Task<()>>,
}

/// En cuántos chats se busca algo a medias: lo de hace mucho ya no está pendiente, está olvidado.
const SE_MIRAN: usize = 5;

impl Lanzador {
    /// Se acaba de elegir esta carpeta, y estos son sus chats. Si no tiene ninguno, no hay a dónde volver.
    pub fn recuerda(&mut self, chats: Vec<Chat>, cx: &mut Context<Self>) {
        self.donde_quedo = DondeQuedo::default();
        let Some(proyecto) = self.proyecto.clone().filter(|_| !self.a_medias(cx)) else { return };
        self.donde_quedo.se_ve = true;
        self.donde_quedo.chats = chats.clone();
        let mira = cx.background_spawn(async move {
            let sitio = guardado::sitio();
            let a_medias = chats.into_iter().filter(|chat| !chat.trabaja).take(SE_MIRAN).find_map(|chat| {
                let que = lo_que_falta(&chat.borrador, guardado::lee_charla(&sitio, chat.id))?;
                Some((chat, que))
            });
            (sin_guardar(&proyecto), a_medias)
        });
        self.donde_quedo._mira = Some(cx.spawn(async move |este, cx| {
            let (sin_guardar, pendiente) = mira.await;
            este.update(cx, |este, cx| {
                (este.donde_quedo.sin_guardar, este.donde_quedo.pendiente) = (sin_guardar, pendiente);
                if !cx.reduce_motion() {
                    este.llegaron = Some(Instant::now());
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// Ya se ha puesto con otra cosa.
    pub(super) fn olvida_donde_quedo(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.donde_quedo.se_ve) {
            cx.notify();
        }
    }

    /// Las cuatro líneas, o las que hagan falta. Sin nada a lo que volver no sale ninguna.
    pub(super) fn donde_lo_dejaste(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let quedo = &self.donde_quedo;
        // Sus conversaciones de fuera de Lup también cuentan, si no hay nada más nuevo de aquí.
        let chat = quedo.chats.first();
        let vieja = self.viejas.first().map(|vieja| {
            (vieja, vieja.cuando.duration_since(UNIX_EPOCH).map_or(0, |desde| desde.as_secs()))
        });
        let vieja = vieja.filter(|(vieja, cuando)| {
            let es_de_lup = quedo.chats.iter().any(|chat| chat.sesion.as_deref() == Some(&vieja.id));
            !es_de_lup && chat.is_none_or(|chat| chat.cuando < *cuando)
        });
        if !quedo.se_ve || quedo._mira.is_none() || (chat.is_none() && vieja.is_none()) {
            return None;
        }
        let sigue = |titulo: &str| t!("Seguir con «{}»", recorta(titulo, 60));
        let ultimo = match (vieja, chat) {
            (Some((vieja, cuando)), _) => {
                let (nombre, detalle) = (sigue(&vieja.titulo), format!("Claude, {}", hace(cuando)));
                fila("ultimo", nombre, detalle, AvisoLanzador::Sigue(vieja.clone()), cx)
            }
            (None, Some(chat)) => {
                let aviso = AvisoLanzador::Chat { id: chat.id, escribe: None };
                fila("ultimo", sigue(&chat.titulo), format!("{}, {}", chat.con, hace(chat.cuando)), aviso, cx)
            }
            (None, None) => return None,
        };
        let cambios = (!quedo.sin_guardar.is_empty()).then(|| {
            fila("sin-guardar", t!("Ver lo que está sin guardar").into(), cuales(&quedo.sin_guardar), AvisoLanzador::Cambios, cx)
        });
        let a_medias = quedo.pendiente.as_ref().map(|(chat, que)| {
            let (detalle, escribe) = que.dicho(&chat.titulo);
            let aviso = AvisoLanzador::Chat { id: chat.id, escribe: escribe.map(Into::into) };
            fila("a-medias", t!("Acabar lo que quedó a medias").into(), detalle, aviso, cx)
        });
        let de_nuevo = la_fila("de-nuevo", t!("Empezar de nuevo").into(), t!("Un chat limpio en esta carpeta").into(), cx).on_click(
            cx.listener(|este, _, window, cx| {
                este.olvida_donde_quedo(cx);
                este.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
            }),
        );
        let se_ve = self.llegaron.map_or(1., |llegaron| efectos::frena(llegaron.elapsed().as_secs_f32() / FILA));
        let filas = div()
            .v_flex()
            .items_start()
            .opacity(se_ve)
            .child(div().pb_1().text_sm().text_color(cx.t().lana_media()).child(t!("Dónde lo dejaste")))
            .child(ultimo)
            .children(cambios)
            .children(a_medias)
            .child(de_nuevo);
        Some(filas.into_any_element())
    }
}

/// Lo que se puede hacer y, detrás y más bajo, lo que hace falta saber para elegirlo.
fn la_fila(id: &'static str, nombre: String, detalle: String, cx: &App) -> Stateful<Div> {
    let t = cx.t();
    div()
        .id(id)
        .pulsable(nombre.clone())
        .h_flex()
        .gap_4()
        .h(px(32.))
        .max_w(px(860.))
        .cursor_pointer()
        .text_color(t.lana())
        .hover(|fila| fila.text_color(t.azul_letra()))
        .child(div().min_w_0().truncate().child(nombre))
        .child(div().flex_initial().min_w_0().truncate().text_sm().text_color(t.lana_media()).child(detalle))
}

fn fila(id: &'static str, nombre: String, detalle: String, aviso: AvisoLanzador, cx: &mut Context<Lanzador>) -> Stateful<Div> {
    let aviso = std::cell::RefCell::new(Some(aviso));
    la_fila(id, nombre, detalle, cx).on_click(cx.listener(move |este, _, _, cx| {
        este.olvida_donde_quedo(cx);
        aviso.take().into_iter().for_each(|aviso| cx.emit(aviso));
    }))
}

impl Pendiente {
    /// Lo que se ve, y lo que se deja escrito en el chat al abrirlo. No se manda solo.
    fn dicho(&self, titulo: &str) -> (String, Option<&'static str>) {
        let titulo = recorta(titulo, 40);
        match self {
            Self::Pasos(PorDonde { hechas, todas, ahora }) => {
                let faltan = match todas - hechas {
                    1 => t!("falta un paso").to_string(),
                    varios => t!("faltan {varios} pasos de {todas}"),
                };
                let cual = ahora.as_deref().map(|ahora| format!(": {}", recorta(ahora, 50))).unwrap_or_default();
                (t!("En «{titulo}» {faltan}{cual}"), Some(t!("Sigue con lo que quedó pendiente.")))
            }
            Self::SinMandar(escrito) => (t!("Dejaste escrito sin mandar: «{}»", recorta(escrito, 60)), None),
            Self::SinContestar => (t!("«{titulo}» se quedó sin contestar"), Some(t!("Sigue por donde ibas."))),
        }
    }
}

/// Lo que quedó sin acabar en un chat, si algo quedó.
fn lo_que_falta(borrador: &str, piezas: Vec<Pieza>) -> Option<Pendiente> {
    if !borrador.trim().is_empty() {
        return Some(Pendiente::SinMandar(borrador.split_whitespace().collect::<Vec<_>>().join(" ")));
    }
    let cortado = piezas.iter().rev().find(|pieza| !matches!(pieza, Pieza::Aviso(_) | Pieza::Lista(_)));
    let cortado = matches!(cortado, Some(Pieza::Persona { .. } | Pieza::Error(_)));
    let pasos = Charla::con(piezas).por_donde_va().filter(|va| va.hechas < va.todas);
    pasos.map(Pendiente::Pasos).or(cortado.then_some(Pendiente::SinContestar))
}

/// Lo que git ve cambiado dentro de esta carpeta. Sin git no hay nada que decir.
fn sin_guardar(proyecto: &Path) -> Vec<String> {
    let Ok(foto) = repo::mira(proyecto) else { return vec![] };
    foto.tocados.iter().filter(|tocado| tocado.ruta.starts_with(&foto.prefijo)).map(|tocado| tocado.ruta.clone()).collect()
}

/// «3 archivos: carta.md, horario.md y uno más».
fn cuales(rutas: &[String]) -> String {
    let nombre = |ruta: &String| recorta(&nombre_de_archivo(ruta), 30);
    match rutas {
        [] => String::new(),
        [uno] => nombre(uno),
        [uno, otro] => t!("2 archivos: {} y {}", nombre(uno), nombre(otro)),
        [uno, otro, resto @ ..] => {
            let mas = if resto.len() == 1 { "uno".into() } else { resto.len().to_string() };
            t!("{} archivos: {}, {} y {mas} más", rutas.len(), nombre(uno), nombre(otro))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Pendiente, cuales, lo_que_falta};
    use crate::charla::{Hecho, Pieza};

    fn persona() -> Pieza {
        Pieza::Persona { texto: "hazlo".into(), imagenes: 0, cuando: None, numero: None }
    }

    fn respuesta() -> Pieza {
        Pieza::Respuesta { texto: "Hecho".into(), acabada: true, cuando: None }
    }

    #[test]
    fn se_sabe_lo_que_quedo_a_medias() {
        let lista = |segundo| Pieza::Lista(vec![("Leer".into(), Hecho::Hecho), ("Amasar".into(), segundo)]);
        let dicho = |borrador: &str, piezas| lo_que_falta(borrador, piezas).map(|que| que.dicho("La carta"));
        assert_eq!(dicho("", vec![persona(), respuesta()]), None);
        assert_eq!(dicho("", vec![persona(), lista(Hecho::Hecho), respuesta()]), None);
        let (falta, escribe) = dicho("", vec![persona(), lista(Hecho::Pendiente), respuesta()]).unwrap();
        assert_eq!((falta.as_str(), escribe.is_some()), ("En «La carta» falta un paso: Amasar", true));
        assert_eq!(lo_que_falta("", vec![persona()]), Some(Pendiente::SinContestar));
        assert_eq!(lo_que_falta("", vec![persona(), Pieza::Error("sin red".into())]), Some(Pendiente::SinContestar));
        // Lo que se dejó escrito es lo primero, y no se pone nada encima.
        let (falta, escribe) = dicho(" y el\n pan ", vec![persona()]).unwrap();
        assert_eq!((falta.as_str(), escribe), ("Dejaste escrito sin mandar: «y el pan»", None));
        assert_eq!(lo_que_falta("", vec![]), None);
    }

    #[test]
    fn de_lo_que_esta_sin_guardar_se_dicen_dos_y_cuantos_mas() {
        let dice = |rutas: &[&str]| cuales(&rutas.iter().map(|ruta| ruta.to_string()).collect::<Vec<_>>());
        assert_eq!(dice(&["web/a.md"]), "a.md");
        assert_eq!(dice(&["a.md", "b.md"]), "2 archivos: a.md y b.md");
        assert_eq!(dice(&["a.md", "b.md", "c.md"]), "3 archivos: a.md, b.md y uno más");
        assert_eq!(dice(&["a.md", "b.md", "c.md", "d.md"]), "4 archivos: a.md, b.md y 2 más");
    }
}
