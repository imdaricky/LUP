// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Buscar en todos los archivos del proyecto, y cambiar lo encontrado de una vez.

mod busca;
mod cambia;
mod lista;
mod patron;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use crate::archivo::{Archivo, Punto};
use crate::disco;
use crate::idioma::t;
use busca::{Hallado, busca};
use cambia::{Hecho, Motivo, cambia, vuelve_atras};
use patron::{Patron, Pide, Plantilla};

/// Lo que se espera desde la última letra: menos no se nota, y así no se empieza una búsqueda por cada una.
const EN_CALMA: Duration = Duration::from_millis(140);

pub enum AvisoRastreo {
    Abre { ruta: PathBuf, punto: Punto, al_lado: bool },
    /// Ha cambiado archivos del disco.
    HaCambiado,
    /// Con Esc: el teclado, a lo que se estuviera haciendo.
    Vuelve,
}

/// Los archivos que hay abiertos. De los que están sin guardar se busca en lo que se ve, y no se cambian.
pub type Abiertos = Rc<dyn Fn(&App) -> Vec<Entity<Archivo>>>;

enum Fila {
    Archivo(usize),
    Linea(usize, usize),
}

/// Lo que se cuenta después de cambiar, o de volver atrás.
struct Resultado {
    /// La carpeta en la que se cambió: solo se cuenta, y solo se vuelve atrás, mirándola.
    raiz: PathBuf,
    dicho: String,
    al_volver: bool,
    sin_tocar: Vec<(String, Motivo)>,
    /// Con lo que se puede volver atrás.
    hechos: Vec<Hecho>,
}

pub struct Rastreo {
    raiz: PathBuf,
    archivos: Arc<Vec<String>>,
    abiertos: Abiertos,
    cuadro: Entity<InputState>,
    por: Entity<InputState>,
    /// Se enseña el segundo cuadro, y cómo quedaría cada línea.
    con_cambio: bool,
    pide: Pide,
    mal_escrita: bool,
    hallados: Vec<Hallado>,
    sin_mirar: usize,
    hay_mas: bool,
    buscando: bool,
    /// Se están escribiendo los archivos.
    escribiendo: bool,
    plegados: HashSet<String>,
    filas: Rc<Vec<Fila>>,
    /// La fila que se ha abierto la última, o a la que se ha llegado con las flechas.
    elegida: Option<usize>,
    resultado: Option<Resultado>,
    busca: Task<()>,
    lista: UniformListScrollHandle,
    _oyen: [Subscription; 2],
}

impl EventEmitter<AvisoRastreo> for Rastreo {}

impl Focusable for Rastreo {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.cuadro.focus_handle(cx)
    }
}

impl Rastreo {
    pub fn nuevo(abiertos: Abiertos, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cuadro = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar en los archivos")));
        let por = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Cambiar por")));
        let _oyen = [
            cx.subscribe(&cuadro, |este, _, suceso: &InputEvent, cx| match suceso {
                InputEvent::Change => este.ha_escrito(cx),
                // Sin nada elegido, vuelve a mirar: puede que hayan cambiado desde entonces.
                InputEvent::PressEnter { .. } => match este.elegida {
                    Some(fila) => este.abre(fila, false, cx),
                    None => este.busca(Duration::ZERO, cx),
                },
                _ => {}
            }),
            cx.subscribe(&por, |_, _, suceso: &InputEvent, cx| {
                if matches!(suceso, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            raiz: PathBuf::new(),
            archivos: Arc::default(),
            abiertos,
            cuadro,
            por,
            con_cambio: false,
            pide: Pide::default(),
            mal_escrita: false,
            hallados: vec![],
            sin_mirar: 0,
            hay_mas: false,
            buscando: false,
            escribiendo: false,
            plegados: HashSet::new(),
            filas: Rc::default(),
            elegida: None,
            resultado: None,
            busca: Task::ready(()),
            lista: UniformListScrollHandle::new(),
            _oyen,
        }
    }

    /// Dónde se busca. En otra carpeta, lo que se había encontrado ya no vale.
    pub fn mira_en(&mut self, raiz: PathBuf, archivos: Arc<Vec<String>>, cx: &mut Context<Self>) {
        let otra = self.raiz != raiz;
        let primera_vez = self.archivos.is_empty() && !archivos.is_empty();
        (self.raiz, self.archivos) = (raiz, archivos);
        if otra {
            self.vacia();
        }
        if otra || primera_vez {
            self.busca(Duration::ZERO, cx);
        }
    }

    /// Se pone a buscar. `marcado`: lo que hubiera marcado en el editor.
    pub fn empieza(&mut self, marcado: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.cuadro.update(cx, |cuadro, cx| {
            if let Some(marcado) = marcado {
                cuadro.set_value(marcado, window, cx);
            }
            cuadro.focus(window, cx);
            cuadro.select_all(window, cx);
        });
        self.ha_escrito(cx);
    }

    fn ha_escrito(&mut self, cx: &mut Context<Self>) {
        let texto = self.cuadro.read(cx).value().to_string();
        if texto != self.pide.texto {
            self.pide.texto = texto;
            self.busca(EN_CALMA, cx);
        }
    }

    fn vacia(&mut self) {
        self.hallados.clear();
        self.filas = Rc::default();
        self.elegida = None;
        (self.sin_mirar, self.hay_mas) = (0, false);
    }

    /// La búsqueda que estuviera en marcha se deja.
    fn busca(&mut self, espera: Duration, cx: &mut Context<Self>) {
        self.mal_escrita = false;
        self.buscando = !self.pide.texto.is_empty();
        cx.notify();
        if !self.buscando {
            self.busca = Task::ready(());
            return self.vacia();
        }
        self.busca = cx.spawn(async move |este, cx| {
            cx.background_executor().timer(espera).await;
            let Ok(Some(entrada)) = este.update(cx, |este, cx| este.lanza(cx)) else { return };
            // Lo de antes se queda hasta que sale algo: si no, la lista parpadea con cada letra.
            let mut nueva = true;
            while let Ok(tanda) = entrada.recv().await {
                let sigue = este.update(cx, |este, cx| {
                    if nueva && !tanda.hallados.is_empty() {
                        nueva = false;
                        este.vacia();
                    }
                    este.hallados.extend(tanda.hallados);
                    este.sin_mirar += tanda.sin_mirar;
                    este.hay_mas |= tanda.hay_mas;
                    este.pon_las_filas();
                    cx.notify();
                });
                if sigue.is_err() {
                    return;
                }
            }
            este.update(cx, |este, cx| {
                if nueva {
                    este.vacia();
                }
                este.buscando = false;
                cx.notify();
            })
            .ok();
        });
    }

    fn lanza(&mut self, cx: &mut Context<Self>) -> Option<smol::channel::Receiver<busca::Tanda>> {
        let Some(patron) = Patron::de(&self.pide) else {
            (self.mal_escrita, self.buscando) = (true, false);
            self.vacia();
            cx.notify();
            return None;
        };
        let mut a_medias = HashMap::new();
        for archivo in (self.abiertos)(cx) {
            let archivo = archivo.read(cx);
            if let (true, Some(corta), Some(texto)) =
                (archivo.sin_guardar, corta(&archivo.ruta, &self.raiz), archivo.escrito(cx))
            {
                a_medias.insert(corta.to_lowercase(), texto.to_string());
            }
        }
        let (raiz, archivos) = (self.raiz.clone(), self.archivos.clone());
        // Con sitio para poco: si la ventana no da abasto, la búsqueda la espera.
        let (salida, entrada) = smol::channel::bounded(2);
        cx.background_spawn(async move { busca(&raiz, &archivos, &a_medias, &patron, &salida) }).detach();
        Some(entrada)
    }

    fn pon_las_filas(&mut self) {
        let mut filas = vec![];
        for (cual, hallado) in self.hallados.iter().enumerate() {
            filas.push(Fila::Archivo(cual));
            if !self.plegados.contains(&hallado.ruta) {
                filas.extend((0..hallado.lineas.len()).map(|linea| Fila::Linea(cual, linea)));
            }
        }
        self.filas = Rc::new(filas);
    }

    fn cuantos(&self) -> usize {
        self.hallados.iter().flat_map(|hallado| &hallado.lineas).map(|linea| linea.sitios.len()).sum()
    }

    fn abre(&mut self, fila: usize, al_lado: bool, cx: &mut Context<Self>) {
        let Some(Fila::Linea(cual, linea)) = self.filas.get(fila) else { return };
        let hallado = &self.hallados[*cual];
        let linea = &hallado.lineas[*linea];
        let punto = Punto { letra: linea.letra, largo: linea.lo_primero().chars().count(), ..Punto::en(linea.numero) };
        self.elegida = Some(fila);
        cx.emit(AvisoRastreo::Abre { ruta: self.raiz.join(&hallado.ruta), punto, al_lado });
        cx.notify();
    }

    /// Con las flechas se va de línea en línea, sin soltar el cuadro.
    fn mueve(&mut self, abajo: bool, cx: &mut Context<Self>) {
        let es_linea = |fila: &usize| matches!(self.filas.get(*fila), Some(Fila::Linea(..)));
        let nueva = match (self.elegida, abajo) {
            (None, true) => (0..self.filas.len()).find(es_linea),
            (Some(esta), true) => (esta + 1..self.filas.len()).find(es_linea).or(Some(esta)),
            // Hacia arriba desde la primera se vuelve al cuadro.
            (esta, false) => esta.and_then(|esta| (0..esta).rev().find(es_linea)),
        };
        self.elegida = nueva;
        if let Some(fila) = nueva {
            self.lista.scroll_to_item(fila, ScrollStrategy::Center);
        }
        cx.notify();
    }

    // -----------------------------------------------------------------------------------------
    // Cambiar

    fn plantilla(&self, cx: &App) -> Plantilla {
        Plantilla::de(&self.por.read(cx).value(), self.pide.expresion)
    }

    /// Quita de la lista un archivo o una línea: eso no se cambia.
    fn quita(&mut self, fila: usize, cx: &mut Context<Self>) {
        match self.filas.get(fila) {
            Some(Fila::Archivo(cual)) => {
                self.hallados.remove(*cual);
            }
            Some(Fila::Linea(cual, linea)) => {
                self.hallados[*cual].lineas.remove(*linea);
                self.hallados.retain(|hallado| !hallado.lineas.is_empty());
            }
            None => return,
        }
        self.elegida = None;
        self.pon_las_filas();
        cx.notify();
    }

    fn sin_guardar(&self, cx: &App) -> Vec<PathBuf> {
        let abiertos = (self.abiertos)(cx);
        abiertos.iter().map(|uno| uno.read(cx)).filter(|uno| uno.sin_guardar).map(|uno| uno.ruta.clone()).collect()
    }

    fn cambia_todo(&mut self, cx: &mut Context<Self>) {
        if self.buscando || self.escribiendo || self.hallados.is_empty() {
            return;
        }
        self.escribiendo = true;
        // La lista se queda como está hasta que se acabe: las filas que se ven salen de ella.
        let (raiz, hallados) = (self.raiz.clone(), self.hallados.clone());
        let (por, sin_guardar, pedido) = (self.plantilla(cx), self.sin_guardar(cx), self.pide.clone());
        let escribe = cx.background_spawn(async move {
            let cambiado = cambia(&raiz, &hallados, &por, &sin_guardar);
            (raiz, cambiado, hallados)
        });
        self.al_acabar(cx, escribe, move |este, (raiz, cambiado, mut hallados), cx| {
            if este.buscando || este.pide != pedido || este.raiz != raiz {
                // Mientras se escribía se ha pedido otra cosa, y puede haber leído archivos a medio cambiar.
                este.busca(Duration::ZERO, cx);
            } else {
                // Los que no se han tocado siguen en la lista. Si los ha cambiado alguien, hay que volver a mirarlos.
                hallados.retain(|hallado| cambiado.sin_tocar.iter().any(|(ruta, _)| *ruta == hallado.ruta));
                este.vacia();
                este.hallados = hallados;
                este.pon_las_filas();
            }
            let cuanto = lista::veces_y_archivos(cambiado.veces, cambiado.hechos.len());
            let dicho = match cambiado.veces {
                0 => t!("No se ha cambiado nada.").to_string(),
                1 => t!("Se ha cambiado {cuanto}."),
                _ => t!("Se han cambiado {cuanto}."),
            };
            let (sin_tocar, hechos) = (cambiado.sin_tocar, cambiado.hechos);
            este.resultado = Some(Resultado { raiz, dicho, al_volver: false, sin_tocar, hechos });
            cx.emit(AvisoRastreo::HaCambiado);
        });
    }

    /// Se están escribiendo archivos: mientras, no se les puede cambiar el nombre ni borrar.
    pub fn esta_escribiendo(&self) -> bool {
        self.escribiendo
    }

    /// Algo ha cambiado de nombre desde Lup. Lo encontrado se sigue pudiendo abrir y cambiar, y lo cambiado, deshacer.
    pub fn se_muda(&mut self, de: &Path, a: &Path, cx: &mut Context<Self>) {
        let muda = |raiz: &Path, ruta: &mut String| {
            if let Some(nueva) = disco::mudada(&raiz.join(&*ruta), de, a).and_then(|nueva| corta(&nueva, raiz)) {
                *ruta = nueva;
            }
        };
        self.hallados.iter_mut().for_each(|hallado| muda(&self.raiz, &mut hallado.ruta));
        let plegados = std::mem::take(&mut self.plegados).into_iter();
        let plegados = plegados.map(|mut ruta| {
            muda(&self.raiz, &mut ruta);
            ruta
        });
        self.plegados = plegados.collect();
        if let Some(resultado) = &mut self.resultado {
            resultado.hechos.iter_mut().for_each(|hecho| muda(&resultado.raiz, &mut hecho.ruta));
            resultado.sin_tocar.iter_mut().for_each(|(ruta, _)| muda(&resultado.raiz, ruta));
        }
        cx.notify();
    }

    /// Se ha borrado desde Lup: ya no hay nada que abrir ahí.
    pub fn se_borra(&mut self, ruta: &Path, cx: &mut Context<Self>) {
        self.hallados.retain(|hallado| disco::dentro(&self.raiz.join(&hallado.ruta), ruta).is_none());
        self.elegida = None;
        self.pon_las_filas();
        cx.notify();
    }

    fn deshace(&mut self, cx: &mut Context<Self>) {
        let Some(resultado) = self.resultado.take_if(|_| !self.escribiendo) else { return };
        self.escribiendo = true;
        let sin_guardar = self.sin_guardar(cx);
        let escribe = cx.background_spawn(async move {
            let Resultado { raiz, mut hechos, .. } = resultado;
            let quedan = vuelve_atras(&raiz, &hechos, &sin_guardar);
            let devueltos = hechos.len() - quedan.len();
            // Con los que están sin guardar o cogidos por otro programa se puede volver a probar.
            hechos.retain(|hecho| quedan.iter().any(|(ruta, no)| *ruta == hecho.ruta && *no != Motivo::YaNoEsIgual));
            (raiz, devueltos, quedan, hechos)
        });
        self.al_acabar(cx, escribe, |este, (raiz, devueltos, sin_tocar, hechos), cx| {
            let dicho = match (devueltos, sin_tocar.len()) {
                (_, 0) => t!("Todo está otra vez como antes.").to_string(),
                (0, _) => t!("No se ha devuelto ninguno.").to_string(),
                (1, _) => t!("Se ha devuelto 1 archivo a como estaba.").to_string(),
                (varios, _) => t!("Se han devuelto {varios} archivos a como estaban."),
            };
            este.resultado = Some(Resultado { raiz, dicho, al_volver: true, sin_tocar, hechos });
            este.busca(Duration::ZERO, cx);
            cx.emit(AvisoRastreo::HaCambiado);
        });
    }

    /// Lo que tenga que escribir acaba aunque se cierre la lista: a medias sería peor.
    fn al_acabar<T: 'static>(
        &mut self,
        cx: &mut Context<Self>,
        escribe: Task<T>,
        sigue: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        cx.spawn(async move |este, cx| {
            let hecho = escribe.await;
            este.update(cx, |este, cx| {
                este.escribiendo = false;
                sigue(este, hecho, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

/// Desde la carpeta en la que se busca, y con «/».
fn corta(ruta: &Path, raiz: &Path) -> Option<String> {
    Some(disco::dentro(ruta, raiz)?.to_string_lossy().replace('\\', "/"))
}

/// La carpeta de un archivo, desde la del proyecto.
fn carpeta_de(ruta: &str) -> String {
    Path::new(ruta).parent().map(|carpeta| carpeta.to_string_lossy().into_owned()).unwrap_or_default()
}
