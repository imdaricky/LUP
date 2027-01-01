// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Buscarlo todo desde un sitio: hilos, órdenes de la app, archivos y lo que se dijo.

mod lo_dicho;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::archivo::{Punto, separa_punto};
use crate::dicho::Hallazgo;
use crate::flotante::llano;
use crate::guardado::Tema;
use crate::hilo::{Estado, glifo_quieto};
use crate::idioma::{Idioma, t};
use crate::tema::ConTintes as _;
pub use lo_dicho::LoDicho;

/// Lo que se puede pedir a la app con su nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mando {
    Principio,
    HiloNuevo,
    TerminalNuevo,
    Buscar,
    Cambios,
    Esquema,
    OtraCarpeta,
    TusIas,
    Claves,
    Ayuda,
    Largos,
    Memoria,
    TuSistema,
    Movil,
    Lateral,
    Tema(Tema),
    Idioma(Idioma),
    LetraMas,
    LetraMenos,
    /// La hoja con las dos.
    Letra,
    CierraHueco,
    Agranda,
    /// Solo el chat de delante.
    Foco,
    /// Ir a ese escritorio, contando desde cero.
    Escritorio(usize),
    /// Llevarse allí lo que se tiene delante.
    Manda(usize),
    /// De la clase de Mr. Lup: una de sus hojas, el sitio en el que se está y el rato sin IA.
    Clase(crate::clase::panel::Hoja),
    Sitio,
    SinRed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Eleccion {
    Hilo(u64),
    Mando(Mando),
    Proyecto(PathBuf),
    /// Y a qué línea ir, si se ha escrito «tema.rs:42».
    Archivo(String, Option<Punto>),
    /// Las copias del proyecto que empezaron en ese encargo.
    Comparar(u64),
}

#[derive(Clone)]
pub enum Dibujo {
    Icono(IconName),
    Hebra(Estado),
}

#[derive(Clone)]
pub struct Cosa {
    pub dibujo: Dibujo,
    pub nombre: String,
    pub detalle: String,
    /// Otras palabras con las que alguien lo buscaría.
    pub palabras: &'static str,
    pub tecla: &'static str,
    pub eleccion: Eleccion,
}

impl Cosa {
    pub fn se_busca_con(&self, pide: &str) -> bool {
        casa(pide, &self.nombre, &self.detalle, self.palabras)
    }
}

#[derive(Clone)]
pub struct Grupo {
    pub nombre: &'static str,
    pub cosas: Vec<Cosa>,
}

pub enum AvisoPaleta {
    Elige(Eleccion),
    /// Ir a ese mensaje, en su conversación.
    VeA(Rc<Hallazgo>),
    Cierra,
}

pub struct Paleta {
    estado: Entity<CommandState>,
    grupos: Vec<Grupo>,
    archivos: Arc<Vec<String>>,
    solo_archivos: bool,
    vistos: Vec<Grupo>,
    dicho: LoDicho,
}

impl EventEmitter<AvisoPaleta> for Paleta {}

const ARCHIVOS: usize = 12;

impl Paleta {
    pub fn nueva(
        grupos: Vec<Grupo>,
        archivos: Arc<Vec<String>>,
        solo_archivos: bool,
        dicho: LoDicho,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let estado = cx.new(|cx| CommandState::new(window, cx));
        estado.update(cx, |estado, cx| estado.focus(window, cx));
        let mut este = Self { estado, grupos, archivos, solo_archivos, vistos: vec![], dicho };
        este.busca("");
        este
    }

    pub fn pon_archivos(&mut self, archivos: Arc<Vec<String>>, cx: &mut Context<Self>) {
        self.archivos = archivos;
        let pide = self.estado.read(cx).query(cx);
        self.busca(&pide);
        cx.notify();
    }

    /// Lo que se dijo va en el último grupo, detrás de los de siempre.
    fn elegido(&self, grupo: usize, fila: usize) -> Option<AvisoPaleta> {
        match self.vistos.get(grupo) {
            Some(grupo) => Some(AvisoPaleta::Elige(grupo.cosas.get(fila)?.eleccion.clone())),
            None => Some(AvisoPaleta::VeA(self.dicho.hallados.get(fila)?.clone())),
        }
    }

    fn busca(&mut self, pide: &str) {
        self.vistos = if self.solo_archivos {
            vec![]
        } else {
            self.grupos
                .iter()
                .map(|grupo| Grupo {
                    nombre: grupo.nombre,
                    cosas: grupo.cosas.iter().filter(|cosa| cosa.se_busca_con(pide)).cloned().collect(),
                })
                .filter(|grupo| !grupo.cosas.is_empty())
                .collect()
        };
        if self.solo_archivos || !pide.trim().is_empty() {
            let cosas = archivos_con(&self.archivos, pide, if self.solo_archivos { 40 } else { ARCHIVOS });
            if !cosas.is_empty() {
                self.vistos.push(Grupo { nombre: t!("Archivos"), cosas });
            }
        }
    }
}

fn casa(pide: &str, nombre: &str, detalle: &str, palabras: &str) -> bool {
    let donde = llano(&format!("{nombre} {detalle} {palabras}"));
    llano(pide).split_whitespace().all(|palabra| donde.contains(palabra))
}

fn archivos_con(archivos: &[String], pide: &str, cuantos: usize) -> Vec<Cosa> {
    // Con los dos puntos puestos y el número aún por escribir, la lista no se vacía.
    let (pide, punto) = separa_punto(pide.trim().trim_end_matches(':'));
    let pide = llano(pide);
    let palabras: Vec<&str> = pide.split_whitespace().collect();
    let mut hallados: Vec<(u8, usize, &String)> = archivos
        .iter()
        // Una carpeta con su propio git llega acabada en «/», y no se abre como un archivo.
        .filter(|ruta| !ruta.ends_with('/'))
        .filter_map(|ruta| {
            let bajas = llano(ruta);
            if !palabras.iter().all(|palabra| bajas.contains(palabra)) {
                return None;
            }
            let nombre = bajas.rsplit('/').next().unwrap_or(&bajas);
            let puesto = match palabras.first() {
                Some(primera) if nombre.starts_with(primera) => 0,
                Some(_) if palabras.iter().all(|palabra| nombre.contains(palabra)) => 1,
                _ => 2,
            };
            Some((puesto, ruta.len(), ruta))
        })
        .collect();
    hallados.sort();
    hallados
        .into_iter()
        .take(cuantos)
        .map(|(_, _, ruta)| {
            let (carpeta, nombre) = ruta.rsplit_once('/').unwrap_or(("", ruta));
            Cosa {
                dibujo: Dibujo::Icono(IconName::FileText),
                nombre: nombre.to_string(),
                detalle: match punto {
                    Some(punto) if carpeta.is_empty() => t!("línea {}", punto.linea),
                    Some(punto) => t!("{carpeta}, línea {}", punto.linea),
                    None => carpeta.to_string(),
                },
                palabras: "",
                tecla: "",
                eleccion: Eleccion::Archivo(ruta.clone(), punto),
            }
        })
        .collect()
}

fn renglon(cosa: &Cosa) -> CommandItem {
    let cosa = cosa.clone();
    CommandItem::new().label(cosa.nombre.clone()).child(move |_, cx| {
        let t = cx.t();
        div()
            .h_flex()
            .w_full()
            .gap_3()
            .child(div().h_flex().justify_center().w(px(22.)).flex_none().map(|hueco| match &cosa.dibujo {
                Dibujo::Icono(icono) => hueco.child(Icon::new(*icono).small().text_color(t.lana_tenue())),
                Dibujo::Hebra(estado) => hueco.child(glifo_quieto(*estado, estado.color(&t))),
            }))
            .child(div().flex_none().max_w(relative(0.7)).truncate().child(cosa.nombre.clone()))
            .child(div().flex_1().min_w_0().truncate().text_sm().text_color(t.lana_media()).child(cosa.detalle.clone()))
            .child(div().flex_none().text_sm().text_color(t.lana_media()).child(cosa.tecla))
    })
}

impl Render for Paleta {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.t();
        let este = cx.entity().downgrade();
        let (al_buscar, al_elegir, al_cerrar) = (este.clone(), este.clone(), este);
        let (que, nada) = if self.solo_archivos {
            (t!("Nombre del archivo"), t!("No hay nada que se llame así."))
        } else {
            (
                t!("Busca un hilo, un archivo, algo que hacer o algo que se dijo"),
                t!("No hay nada que se llame así, ni sale en lo que se dijo."),
            )
        };
        // Mientras se mira en lo que se dijo, aún no se sabe.
        let nada = if self.dicho.sigue_mirando() { "" } else { nada };
        let orden = self.vistos.iter().fold(Command::new(&self.estado), |orden, grupo| {
            orden.group(CommandGroup::new().label(grupo.nombre).items(grupo.cosas.iter().map(renglon)))
        });
        // Va el último: lo de siempre sale al momento, y esto cuando llega.
        let orden = self.dicho.grupo().into_iter().fold(orden, Command::group);
        let al_pie = self.dicho.al_pie(self.vistos.is_empty(), cx);
        div()
            .id("velo")
            .absolute()
            .inset_0()
            .occlude()
            .bg(black().opacity(if t.oscuro { 0.35 } else { 0.18 }))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(AvisoPaleta::Cierra)))
            .child(
                div()
                    .mx_auto()
                    .mt(px(88.))
                    .w(px(640.))
                    .max_w(relative(0.94))
                    .rounded(crate::tema::esquina(11.))
                    .border_1()
                    .border_color(t.hebra_fuerte())
                    .bg(t.realce())
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        orden
                            .filterable(false)
                            .bordered(false)
                            // Sin esto, su fondo asoma por las esquinas.
                            .rounded(crate::tema::esquina(10.))
                            .placeholder(que)
                            .max_h(px(440.))
                            .empty(move |_, _, cx| {
                                let hueco = div().px_4().text_center().text_color(cx.t().lana_tenue());
                                hueco.when(!nada.is_empty(), |hueco| hueco.py_6().child(nada))
                            })
                            .on_query(move |pide, _, cx| {
                                al_buscar
                                    .update(cx, |este, cx| {
                                        este.busca(pide);
                                        este.busca_en_lo_dicho(pide, cx);
                                        cx.notify();
                                    })
                                    .ok();
                            })
                            .on_confirm(move |sitio, _, cx| {
                                al_elegir
                                    .update(cx, |este, cx| {
                                        if let Some(aviso) = este.elegido(sitio.section, sitio.row) {
                                            cx.emit(aviso);
                                        }
                                    })
                                    .ok();
                            })
                            .on_cancel(move |_, cx| {
                                al_cerrar.update(cx, |_, cx| cx.emit(AvisoPaleta::Cierra)).ok();
                            }),
                    )
                    .children(al_pie),
            )
    }
}

#[cfg(test)]
mod pruebas {
    use super::{archivos_con, casa};

    #[test]
    fn se_busca_sin_acentos_y_en_cualquier_orden() {
        assert!(casa("camb nav", "Arreglar la navegación", "Claude, cambios", ""));
        assert!(casa("", "lo que sea", "", ""));
        assert!(casa("oscuro", "Tema Negro", "", "oscuro noche"));
        assert!(!casa("grok", "Arreglar", "Claude", ""));
    }

    #[test]
    fn los_archivos_que_se_llaman_asi_van_primero() {
        let archivos: Vec<String> =
            ["tema/otro.rs", "src/mi_tema.rs", "src/tema.rs", "x/y.md"].map(String::from).to_vec();
        let nombres: Vec<String> = archivos_con(&archivos, "tema", 9).into_iter().map(|c| c.nombre).collect();
        assert_eq!(nombres, ["tema.rs", "mi_tema.rs", "otro.rs"]);
        assert_eq!(archivos_con(&archivos, "src tema", 9).len(), 2);
    }

    #[test]
    fn con_la_linea_detras_se_va_a_ella() {
        let archivos: Vec<String> = ["src/tema.rs", "src/otro.rs"].map(String::from).to_vec();
        let sale = |busca: &str| -> Vec<(String, String)> {
            archivos_con(&archivos, busca, 9).into_iter().map(|c| (c.nombre, c.detalle)).collect()
        };
        assert_eq!(sale("tema.rs:42"), [("tema.rs".to_string(), "src, línea 42".to_string())]);
        assert_eq!(sale("tema.rs:"), sale("tema.rs"));
        assert_eq!(sale("tema.rs:42:"), sale("tema.rs:42"));
    }

    #[test]
    fn una_carpeta_con_su_propio_git_no_se_ofrece_como_archivo() {
        let archivos: Vec<String> = ["aparte/", "aparte.md"].map(String::from).to_vec();
        let nombres: Vec<String> = archivos_con(&archivos, "aparte", 9).into_iter().map(|c| c.nombre).collect();
        assert_eq!(nombres, ["aparte.md"]);
    }
}
