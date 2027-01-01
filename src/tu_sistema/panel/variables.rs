// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las variables del proyecto, en la ventana: los nombres a la vista y los valores tapados. El valor solo sale de su
//! archivo a la pantalla, o al portapapeles, si la persona lo pide.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Contexto;
use super::piezas::{SeMira, de_archivo, fallo, gesto, pregunta, segmentos, tarjeta, tenue};
use crate::idioma::t;
use crate::tema::{ConTintes as _, FIJA};
use crate::tu_sistema::Donde;
use crate::tu_sistema::escribe::{self, Pega};
use crate::tu_sistema::portapapeles;
use crate::tu_sistema::variables::{self as suyas, Archivo, EnGit, Variable};

const TAPADO: &str = "••••••••";
const DE_EJEMPLO: &str = ".env.example";

/// El archivo que se está viendo.
struct Visto {
    ruta: String,
    de_ejemplo: bool,
    variables: Vec<Variable>,
    git: EnGit,
    ejemplo: Option<Ejemplo>,
}

/// Lo que habría que escribir en el de ejemplo para que esté al día.
#[derive(Clone)]
struct Ejemplo {
    ruta: String,
    antes: Option<String>,
    despues: String,
    faltan: Vec<String>,
}

/// Lo que se está haciendo. De una en una, para que no haya dos cuadros abiertos.
#[derive(Clone, PartialEq)]
enum Haciendo {
    Anade,
    Cambia(String),
    Quita(String),
    Ejemplo,
}

pub struct Vista {
    con: Contexto,
    archivos: Vec<Archivo>,
    cual: Option<String>,
    /// `None` mientras no se ha mirado; `Some(None)` si no hay ninguno.
    visto: Option<Option<Visto>>,
    a_la_vista: HashSet<String>,
    copiada: Option<String>,
    haciendo: Option<Haciendo>,
    nombre: Entity<InputState>,
    valor: Entity<InputState>,
    pega: Option<String>,
    _tarea: Task<()>,
    _hace: Task<()>,
    _copiada: Task<()>,
    _oyen: [Subscription; 2],
}

fn mira_uno(proyecto: &std::path::Path, archivos: &[Archivo], cual: Option<&str>) -> Result<Option<Visto>, Pega> {
    let Some(uno) = archivos.iter().find(|uno| Some(uno.ruta.as_str()) == cual).or(archivos.first()) else {
        return Ok(None);
    };
    let texto = escribe::lee(&proyecto.join(&uno.ruta))?.unwrap_or_default();
    let ejemplo = match uno.de_ejemplo {
        true => None,
        false => {
            let carpeta = uno.ruta.rsplit_once('/').map(|(carpeta, _)| format!("{carpeta}/")).unwrap_or_default();
            let suyo = archivos.iter().find(|otro| {
                otro.de_ejemplo
                    && otro.ruta.rsplit_once('/').map_or("", |(suya, _)| suya) == carpeta.trim_end_matches('/')
            });
            let ruta = suyo.map_or_else(|| format!("{carpeta}{DE_EJEMPLO}"), |suyo| suyo.ruta.clone());
            let antes = escribe::lee(&proyecto.join(&ruta))?;
            let faltan = suyas::las_que_faltan(antes.as_deref().unwrap_or_default(), &texto);
            let despues = suyas::ejemplo_al_dia(antes.as_deref(), &texto)?;
            (!faltan.is_empty()).then_some(Ejemplo { ruta, antes, despues, faltan })
        }
    };
    let git = if uno.de_ejemplo { EnGit::Apartado } else { suyas::mira_git(proyecto, &uno.ruta) };
    Ok(Some(Visto {
        ruta: uno.ruta.clone(),
        de_ejemplo: uno.de_ejemplo,
        variables: suyas::las_que_valen(&texto),
        git,
        ejemplo,
    }))
}

impl SeMira for Vista {
    fn mira(&mut self, cx: &mut Context<Self>) {
        if self.con.donde == Donde::ParaTodo {
            return;
        }
        let (proyecto, cual) = (self.con.sitios.proyecto.clone(), self.cual.clone());
        let mira = cx.background_spawn(async move {
            let archivos = suyas::busca(&proyecto);
            let visto = mira_uno(&proyecto, &archivos, cual.as_deref());
            (archivos, visto)
        });
        self._tarea = cx.spawn(async move |este, cx| {
            let (archivos, visto) = mira.await;
            este.update(cx, |este, cx| {
                este.archivos = archivos;
                match visto {
                    Ok(visto) => este.visto = Some(visto),
                    Err(pega) => este.pega = Some(pega.dicha().into()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn no_ha_salido(&mut self, porque: Option<String>) {
        self.pega = porque;
    }
}

impl Vista {
    pub fn nueva(con: Contexto, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nombre = cx.new(|cx| InputState::new(window, cx).placeholder(t!("NOMBRE")));
        let valor = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Su valor")).masked(true));
        let guarda = |este: &mut Self,
                      _: &Entity<InputState>,
                      suceso: &InputEvent,
                      window: &mut Window,
                      cx: &mut Context<Self>| {
            if matches!(suceso, InputEvent::PressEnter { .. }) {
                este.guarda(window, cx);
            }
        };
        let _oyen = [cx.subscribe_in(&nombre, window, guarda), cx.subscribe_in(&valor, window, guarda)];
        let mut este = Self {
            con,
            archivos: vec![],
            cual: None,
            visto: None,
            a_la_vista: HashSet::new(),
            copiada: None,
            haciendo: None,
            nombre,
            valor,
            pega: None,
            _tarea: Task::ready(()),
            _hace: Task::ready(()),
            _copiada: Task::ready(()),
            _oyen,
        };
        este.mira(cx);
        este
    }

    fn visto(&self) -> Option<&Visto> {
        self.visto.as_ref()?.as_ref()
    }

    fn ruta(&self) -> Option<PathBuf> {
        Some(self.con.sitios.proyecto.join(&self.visto()?.ruta))
    }

    fn cambia_de_archivo(&mut self, n: usize, cx: &mut Context<Self>) {
        self.cual = self.archivos.get(n).map(|uno| uno.ruta.clone());
        self.a_la_vista.clear();
        self.haciendo = None;
        self.pega = None;
        self.mira(cx);
        cx.notify();
    }

    fn empieza(&mut self, que: Haciendo, window: &mut Window, cx: &mut Context<Self>) {
        self.pega = None;
        for cuadro in [&self.nombre, &self.valor] {
            cuadro.update(cx, |cuadro, cx| cuadro.set_value("", window, cx));
        }
        self.valor.update(cx, |valor, cx| valor.set_masked(true, window, cx));
        let primero = if que == Haciendo::Anade { &self.nombre } else { &self.valor };
        if matches!(que, Haciendo::Anade | Haciendo::Cambia(_)) {
            primero.update(cx, |cuadro, cx| cuadro.focus(window, cx));
        }
        self.haciendo = Some(que);
        cx.notify();
    }

    fn deja(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.haciendo = None;
        // Lo escrito no se queda en la memoria de la ventana.
        self.valor.update(cx, |valor, cx| valor.set_value("", window, cx));
        cx.notify();
    }

    /// Escribe la nueva o el valor cambiado. El resto del archivo se queda como estaba.
    fn guarda(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ruta) = self.ruta() else { return };
        let valor = self.valor.read(cx).value().to_string();
        let nombre = match &self.haciendo {
            Some(Haciendo::Anade) => self.nombre.read(cx).value().trim().to_string(),
            Some(Haciendo::Cambia(nombre)) => nombre.clone(),
            _ => return,
        };
        let es_nueva = self.haciendo == Some(Haciendo::Anade);
        if es_nueva && self.visto().is_some_and(|visto| visto.variables.iter().any(|una| una.nombre == nombre)) {
            self.pega = Some(t!("{nombre} ya está. Cámbiala en su fila."));
            return cx.notify();
        }
        let trabajo = move || escribe::cambia(&ruta, |texto| suyas::pon(texto, &nombre, &valor));
        self._hace = Self::hace_y_cierra(window, cx, trabajo);
    }

    /// Como `hace`, y si sale bien cierra lo que estaba abierto y olvida lo escrito.
    fn hace_y_cierra(
        window: &mut Window,
        cx: &mut Context<Self>,
        trabajo: impl FnOnce() -> Result<(), Pega> + Send + 'static,
    ) -> Task<()> {
        let trabajo = cx.background_spawn(async move { trabajo() });
        cx.spawn_in(window, async move |este, cx| {
            let hecho = trabajo.await;
            este.update_in(cx, |este, window, cx| {
                este.pega = hecho.err().map(|pega| pega.dicha().into());
                if este.pega.is_none() {
                    este.deja(window, cx);
                }
                este.mira(cx);
                cx.notify();
            })
            .ok();
        })
    }

    fn quita(&mut self, nombre: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ruta) = self.ruta() else { return };
        self._hace =
            Self::hace_y_cierra(window, cx, move || escribe::cambia(&ruta, |texto| Ok(suyas::quita(texto, &nombre))));
    }

    fn escribe_el_ejemplo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ejemplo) = self.visto().and_then(|visto| visto.ejemplo.clone()) else { return };
        let ruta = self.con.sitios.proyecto.join(&ejemplo.ruta);
        self._hace = Self::hace_y_cierra(window, cx, move || {
            escribe::cambia_lo_visto(&ruta, ejemplo.antes.as_deref(), &ejemplo.despues)
        });
    }

    fn aparta(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ruta) = self.visto().map(|visto| visto.ruta.clone()) else { return };
        let proyecto = self.con.sitios.proyecto.clone();
        self._hace = Self::hace_y_cierra(window, cx, move || suyas::aparta(&proyecto, &ruta));
    }

    /// El primero del proyecto. Se aparta de git antes de que tenga nada dentro.
    fn crea(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let proyecto = self.con.sitios.proyecto.clone();
        self._hace = Self::hace_y_cierra(window, cx, move || {
            escribe::crea(&proyecto.join(".env"), "")?;
            match suyas::mira_git(&proyecto, ".env") {
                EnGit::NoHay | EnGit::Apartado => Ok(()),
                EnGit::Seguido | EnGit::SinApartar => suyas::aparta(&proyecto, ".env"),
            }
        });
    }

    fn copia(&mut self, una: &Variable, cx: &mut Context<Self>) {
        match portapapeles::copia(&una.valor) {
            Ok(()) => {
                self.copiada = Some(una.nombre.clone());
                self._copiada = cx.spawn(async move |este, cx| {
                    cx.background_executor().timer(Duration::from_millis(1600)).await;
                    este.update(cx, |este, cx| {
                        este.copiada = None;
                        cx.notify();
                    })
                    .ok();
                });
            }
            Err(porque) => self.pega = Some(t!("No he podido copiarla: {porque}.")),
        }
        cx.notify();
    }

    fn una(&self, n: usize, una: &Variable, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let nombre = una.nombre.clone();
        if self.haciendo == Some(Haciendo::Quita(nombre.clone())) {
            let este = cx.entity().downgrade();
            let otra = este.clone();
            return pregunta(
                t!("¿Quito {nombre}?"),
                t!("Se borra su línea del archivo, con el valor. Si no lo tienes en otro sitio, cópialo antes."),
                t!("Quitarla"),
                move |_, window, cx| {
                    este.update(cx, |este, cx| este.quita(nombre.clone(), window, cx)).ok();
                },
                move |_, window, cx| {
                    otra.update(cx, |este, cx| este.deja(window, cx)).ok();
                },
                cx,
            );
        }
        let cambia = self.haciendo == Some(Haciendo::Cambia(nombre.clone()));
        let se_ve = self.a_la_vista.contains(&nombre);
        let copiada = self.copiada.as_ref() == Some(&nombre);
        let (vacia, valor) = (una.valor.is_empty(), una.valor.replace('\n', "↵"));
        let dice = if vacia {
            t!("vacía").to_string()
        } else if se_ve {
            valor
        } else {
            TAPADO.into()
        };
        let gestos = (!cambia).then(|| {
            let (para_ver, para_copiar) = (nombre.clone(), una.clone());
            let (para_cambiar, para_quitar) = (nombre.clone(), nombre.clone());
            let ojo = if se_ve { IconName::EyeOff } else { IconName::Eye };
            let verbo = if se_ve { t!("Tapar") } else { t!("Ver") };
            let copia = if copiada { IconName::Check } else { IconName::Copy };
            div()
                .h_flex()
                .flex_none()
                .gap(px(2.))
                .when(!vacia, |fila| {
                    fila.child(gesto(("ve", n), ojo, format!("{verbo} {nombre}")).on_click(cx.listener(
                        move |este, _, _, cx| {
                            if !este.a_la_vista.remove(&para_ver) {
                                este.a_la_vista.insert(para_ver.clone());
                            }
                            cx.notify();
                        },
                    )))
                    .child(
                        gesto(("copia", n), copia, if copiada { t!("Copiada").into() } else { t!("Copiar {nombre}") })
                            .on_click(cx.listener(move |este, _, _, cx| este.copia(&para_copiar, cx))),
                    )
                })
                .child(gesto(("cambia", n), IconName::PencilLine, t!("Cambiar {nombre}")).on_click(cx.listener(
                    move |este, _, window, cx| este.empieza(Haciendo::Cambia(para_cambiar.clone()), window, cx),
                )))
                .child(gesto(("quita", n), IconName::Trash, t!("Quitar {nombre}")).on_click(cx.listener(
                    move |este, _, window, cx| este.empieza(Haciendo::Quita(para_quitar.clone()), window, cx),
                )))
        });
        let suyo = if cambia {
            self.cuadro_del_valor(t!("Guardar"), cx)
        } else {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(if vacia {
                    t.lana_tenue().opacity(0.8)
                } else if se_ve {
                    t.lana()
                } else {
                    t.lana_tenue()
                })
                .when(!vacia, |caja| caja.font_family(FIJA).text_size(rems(0.82)))
                .when(vacia, |caja| caja.text_sm())
                .child(dice)
        };
        div()
            .h_flex()
            .flex_none()
            .min_h(px(38.))
            .gap(px(12.))
            .px(px(8.))
            .border_b_1()
            .border_color(t.hebra())
            .child(
                div()
                    .w(px(210.))
                    .flex_shrink(1.)
                    .min_w(px(90.))
                    .truncate()
                    .font_family(FIJA)
                    .text_size(rems(0.82))
                    .child(una.nombre.clone()),
            )
            .child(suyo)
            .children(gestos)
    }

    fn cuadro_del_valor(&self, hazlo: &'static str, cx: &mut Context<Self>) -> Div {
        div()
            .h_flex()
            .flex_1()
            .min_w(px(200.))
            .gap(px(6.))
            .child(div().flex_1().min_w_0().child(Input::new(&self.valor).small().mask_toggle()))
            .child(
                Button::new("guarda")
                    .small()
                    .primary()
                    .label(hazlo)
                    .on_click(cx.listener(|este, _, window, cx| este.guarda(window, cx))),
            )
            .child(
                gesto("deja", IconName::X, t!("Dejarlo"))
                    .on_click(cx.listener(|este, _, window, cx| este.deja(window, cx))),
            )
    }

    /// Lo que hace git con el archivo, solo si hay algo que arreglar.
    fn aviso_de_git(&self, visto: &Visto, cx: &mut Context<Self>) -> Option<Div> {
        let (que, detalle) = match visto.git {
            EnGit::Seguido => (
                t!("Git está guardando {}", visto.ruta),
                t!("Quien tenga el proyecto tiene estas claves. Puedo ponerlo en .gitignore y que git deje de seguirlo; el archivo se queda \
                 aquí. Lo ya guardado sigue en la historia: si lo has subido a algún sitio, cambia esas claves."),
            ),
            EnGit::SinApartar => (
                t!("{} no está apartado de git", visto.ruta),
                t!("Entraría en tu próximo guardado, con sus claves. Se arregla con una línea en .gitignore."),
            ),
            EnGit::NoHay | EnGit::Apartado => return None,
        };
        let t = cx.t();
        Some(
            tarjeta(cx)
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            Icon::new(IconName::CircleAlert).size(px(16.)).flex_none().mt(px(3.)).text_color(t.grana()),
                        )
                        .child(div().min_w_0().font_weight(FontWeight::SEMIBOLD).child(que)),
                )
                .child(tenue(detalle, cx))
                .child(
                    div().h_flex().child(
                        Button::new("aparta")
                            .small()
                            .primary()
                            .label(t!("Arreglarlo"))
                            .on_click(cx.listener(|este, _, window, cx| este.aparta(window, cx))),
                    ),
                ),
        )
    }

    fn el_de_ejemplo(&self, visto: &Visto, cx: &mut Context<Self>) -> Option<Div> {
        let ejemplo = visto.ejemplo.as_ref()?;
        let abierto = self.haciendo == Some(Haciendo::Ejemplo);
        let nombre = ejemplo.ruta.clone();
        let (que, hazlo) = match (&ejemplo.antes, ejemplo.faltan.len()) {
            (None, _) => (
                t!("Los mismos nombres sin ningún valor, para quien use tu proyecto. Ese sí puede ir en git.").to_string(),
                t!("Crearlo"),
            ),
            (_, 1) => (t!("Le falta {}.", ejemplo.faltan[0]), t!("Ponerla")),
            (_, cuantas) => (t!("Le faltan {cuantas} de las que tienes aquí."), t!("Ponerlas")),
        };
        let cabeza = div()
            .h_flex()
            .flex_wrap()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .v_flex()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(nombre))
                    .child(tenue(que, cx)),
            )
            .when(!abierto, |fila| {
                fila.child(
                    Button::new("ver-ejemplo")
                        .small()
                        .outline()
                        .label(t!("Ver cómo quedaría"))
                        .on_click(cx.listener(|este, _, window, cx| este.empieza(Haciendo::Ejemplo, window, cx))),
                )
            });
        Some(tarjeta(cx).child(cabeza).when(abierto, |caja| {
            caja.child(de_archivo(&ejemplo.despues, 14, cx)).child(
                div()
                    .h_flex()
                    .gap(px(6.))
                    .child(
                        Button::new("escribe-ejemplo")
                            .small()
                            .primary()
                            .label(hazlo)
                            .on_click(cx.listener(|este, _, window, cx| este.escribe_el_ejemplo(window, cx))),
                    )
                    .child(
                        Button::new("deja-ejemplo")
                            .small()
                            .ghost()
                            .label(t!("Dejarlo"))
                            .on_click(cx.listener(|este, _, window, cx| este.deja(window, cx))),
                    ),
            )
        }))
    }

    fn el_archivo(&self, visto: &Visto, cx: &mut Context<Self>) -> Div {
        let filas: Vec<Div> = visto.variables.iter().enumerate().map(|(n, una)| self.una(n, una, cx)).collect();
        let anade = if self.haciendo == Some(Haciendo::Anade) {
            div()
                .h_flex()
                .flex_wrap()
                .gap(px(8.))
                .px(px(8.))
                .child(div().w(px(202.)).child(Input::new(&self.nombre).small()))
                .child(self.cuadro_del_valor(t!("Añadir"), cx))
        } else {
            div()
                .h_flex()
                .justify_between()
                .child(
                    Button::new("anade")
                        .small()
                        .ghost()
                        .icon(Icon::new(IconName::Plus))
                        .label(t!("Añadir una"))
                        .on_click(cx.listener(|este, _, window, cx| este.empieza(Haciendo::Anade, window, cx))),
                )
                .children(self.ruta().map(|ruta| {
                    Button::new("abre-env")
                        .small()
                        .ghost()
                        .label(t!("Abrir el archivo"))
                        .text_color(cx.t().lana_tenue())
                        .on_click(cx.listener(move |este, _, _, cx| este.con.abre(ruta.clone(), cx)))
                }))
        };
        let nada = visto.variables.is_empty().then(|| tenue(t!("Está vacío."), cx).px(px(8.)));
        let ejemplo =
            visto.de_ejemplo.then(|| tenue(t!("Este es el de ejemplo: aquí no pongas claves de verdad."), cx).px(px(8.)));
        div()
            .v_flex()
            .gap(px(10.))
            .children(self.aviso_de_git(visto, cx))
            .children(ejemplo)
            .child(div().v_flex().children(filas).children(nada))
            .child(anade)
            .children(self.pega.clone().map(|porque| fallo(porque, cx)))
            .children(self.el_de_ejemplo(visto, cx))
    }
}

impl Render for Vista {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caja = div().v_flex().gap(px(12.));
        if self.con.donde == Donde::ParaTodo {
            return caja
                .child(tenue(t!("Cada proyecto tiene las suyas, en un archivo que se llama .env. Para todo a la vez no hay ninguno."), cx))
                .children(self.con.hay_proyecto.then(|| div().h_flex().child(
                    Button::new("a-las-del-proyecto").small().outline().label(t!("Ver las de este proyecto")).on_click(cx.listener(
                        |este, _, window, cx| este.con.clone().cambia_a(Donde::Proyecto, window, cx),
                    )),
                )));
        }
        match &self.visto {
            None => caja.children(self.pega.clone().map(|porque| fallo(porque, cx))),
            Some(None) => caja
                .child(
                    tarjeta(cx)
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(t!("Este proyecto no tiene variables")))
                        .child(tenue(
                            t!("Van en un archivo que se llama .env, uno por proyecto. Lo creo vacío y, si usas git, lo aparto en .gitignore para \
                             que no se suba."),
                            cx,
                        ))
                        .child(div().h_flex().child(Button::new("crea-env").small().primary().label(t!("Crear .env")).on_click(
                            cx.listener(|este, _, window, cx| este.crea(window, cx)),
                        ))),
                )
                .children(self.pega.clone().map(|porque| fallo(porque, cx))),
            Some(Some(visto)) => {
                let este = cx.entity().downgrade();
                let elige = (self.archivos.len() > 1).then(|| {
                    let cuales = self.archivos.iter().map(|uno| (uno.ruta.clone().into(), uno.ruta == visto.ruta)).collect();
                    let al_elegir = move |n: usize, _: &mut Window, cx: &mut App| {
                        este.update(cx, |este, cx| este.cambia_de_archivo(n, cx)).ok();
                    };
                    div().flex().child(segmentos("archivo", cuales, al_elegir, cx))
                });
                caja.children(elige).child(self.el_archivo(visto, cx))
            }
        }
    }
}
