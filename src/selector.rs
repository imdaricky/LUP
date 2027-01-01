// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La lista de lo que se elige con un botón: con qué IA se trabaja, con qué modelo, cuánta mano se le da y en qué
//! carpeta. Es la misma al empezar y en un chat.

mod casas;
mod todos;

use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::ElementExt as _;
use gpui_kit::component::input::{
    Enter, Escape, IndentInline, Input, InputEvent, InputState, MoveDown, MoveLeft, MoveRight, MoveUp, OutdentInline,
};
use gpui_kit::component::{Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::claves::{Claves, Forma, Tarifas, trae_los_suyos};
use crate::conversacion::{Modo, modo_con};
use crate::cuentas::{Cuentas, Paso, Situacion, Versiones, pregunta_la_de_claude, se_queda_corta};
use crate::esfuerzo::{self, Esfuerzo};
use crate::flotante::{Encaje, Junto, Renglon, cabecera, encaja, hoja, llano};
use crate::guardado::Gusto;
use crate::ias::{Ia, Instaladas};
use crate::idioma::{di, t};
use crate::listas::Listas;
use crate::modelos::{self, EL_DE_SIEMPRE, Regla, Uso};
use crate::motor::{Capacidades, Modelo, SI_HAY_RIESGO};
use crate::piezas::{Pulsable as _, nombre_de, nota};
use crate::tema::ConTintes as _;
use casas::{Monton, buscando, de_los_precios, sin_buscar};
use todos::{Estado, Fuente, Uno, fuentes, junta};

/// Para qué se ha abierto.
#[derive(Debug, Clone, PartialEq)]
pub enum Para {
    /// Con qué modelo se va en una carpeta: los de todas las IA. En un chat, con los de otra se sigue en otro hilo.
    Modelo { uso: Uso, carpeta: PathBuf, en_un_chat: bool },
    /// Con cuál más se hace lo mismo, para compararlos: los que ya van salen marcados.
    Comparar { van: Vec<Gusto>, carpeta: PathBuf },
    /// Quién recibe el recado: las que ya están elegidas.
    Quien(Vec<Ia>),
    /// Cuánta mano se le da: el modo que tiene y los que hay.
    Modo { puesto: String, entre: &'static [Modo] },
    /// En qué carpeta trabaja: entre cuáles se elige y en cuál está.
    Carpeta { entre: Vec<PathBuf>, esta: Option<PathBuf> },
    /// Con quién se sigue, en un chat con esa: cualquiera de las demás.
    Otras(Ia),
}

/// Qué lista es: cada una tiene su botón.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cual {
    Modelo(Ia),
    Comparar,
    Quien,
    Modo,
    Carpeta,
    Otras,
}

/// La de los modelos de una IA o, si no se dice de cuál, la de todas las IA.
impl From<Option<Ia>> for Cual {
    fn from(ia: Option<Ia>) -> Self {
        ia.map_or(Self::Quien, Self::Modelo)
    }
}

impl Para {
    fn cual(&self) -> Cual {
        match self {
            Para::Modelo { uso, .. } => Cual::Modelo(uso.gusto.ia),
            Para::Comparar { .. } => Cual::Comparar,
            Para::Quien(_) => Cual::Quien,
            Para::Modo { .. } => Cual::Modo,
            Para::Carpeta { .. } => Cual::Carpeta,
            Para::Otras(_) => Cual::Otras,
        }
    }

    /// Los modelos que aún no se sepan. Primero los de la IA con la que se va; los demás, de una en una. `al_abrir` es la primera
    /// vez: luego, a la que ha dicho que falta entrar no se le vuelve a preguntar hasta que se entre, o no se acabaría nunca.
    fn pide_lo_que_falta(&self, al_abrir: bool, cx: &mut App) {
        let (suya, carpeta) = match self {
            Para::Modelo { uso, carpeta, en_un_chat } => {
                let ia = uso.gusto.ia;
                if al_abrir || Cuentas::como_esta(ia, cx) != Situacion::FaltaEntrar {
                    // En un chat ya lo dice ella sola.
                    Listas::pide(ia, carpeta, !en_un_chat, cx);
                }
                (Some(ia), carpeta)
            }
            Para::Comparar { carpeta, .. } => (None, carpeta),
            Para::Modo { entre, .. } => {
                if entre.iter().any(|modo| modo.0 == SI_HAY_RIESGO) {
                    pregunta_la_de_claude(cx);
                }
                return;
            }
            _ => return,
        };
        let hay = Instaladas::cuales(cx);
        // Lo que cuestan solo importa si hay algo que se pague aparte.
        if hay.contains(&Ia::OpenCode) || !Claves::puestos(cx).is_empty() {
            Tarifas::pide(cx);
        }
        let dentro = |ia: &Ia| Some(*ia) != suya && ia.conversa() && Cuentas::como_esta(*ia, cx) != Situacion::FaltaEntrar;
        let otras: Vec<Ia> = hay.into_iter().filter(dentro).collect();
        Listas::pide_por_turnos(&otras, carpeta, cx);
    }

    /// Lo que se lee en el cuadro de buscar. En los modos no lo hay: son pocos y se ven de una vez.
    fn pista(&self) -> Option<&'static str> {
        match self {
            Para::Modelo { .. } => Some(t!("Busca un modelo, una marca o un programa")),
            Para::Comparar { .. } => Some(t!("¿Con qué otro modelo?")),
            Para::Quien(_) | Para::Otras(_) => Some(t!("Busca una IA")),
            Para::Carpeta { .. } => Some(t!("Busca una carpeta")),
            Para::Modo { .. } => None,
        }
    }
}

/// Lo que se le pide a quien la ha abierto.
#[derive(Debug, Clone, PartialEq)]
pub enum AvisoSelector {
    /// Ir con otro modelo.
    Modelo(Gusto),
    /// Ir con uno de otra IA, o pagado con otra cosa.
    Otro(Gusto),
    /// Que lo haga también ese, o que ya no.
    Compara(Gusto),
    /// Pensar más o menos, con el mismo.
    Piensa(Gusto),
    /// Pagar con otra cosa: la cuenta de la persona o una clave.
    Paga(Gusto),
    /// Abrir «Agentes» por las claves.
    Claves,
    /// Poner o quitar una IA.
    Marca(Ia),
    /// Abrir «Agentes»: por una, y empezando ya algo con ella.
    Conecta(Option<Ia>, Option<Paso>),
    /// Abrir al lado otro hilo con esa IA.
    SigueCon(Ia),
    Modo(&'static str),
    Carpeta(PathBuf),
    OtraCarpeta,
    Cierra,
}

/// Un renglón y lo que pide al elegirlo. «Más de Anthropic» no pide nada: enseña los que faltan.
struct Fila {
    renglon: Renglon,
    pide: Option<AvisoSelector>,
    abre: Option<Monton>,
}

impl Fila {
    fn nueva(
        icono: IconName,
        nombre: impl Into<SharedString>,
        detalle: impl Into<SharedString>,
        pide: Option<AvisoSelector>,
    ) -> Self {
        let (nombre, detalle) = (nombre.into(), detalle.into());
        let renglon = Renglon { icono, nombre, letras: vec![], detalle, valor: "".into(), marcado: None };
        Self { renglon, pide, abre: None }
    }

    fn marcada(mut self, si: bool) -> Self {
        self.renglon.marcado = Some(si);
        self
    }

    fn con_valor(mut self, valor: impl Into<SharedString>) -> Self {
        self.renglon.valor = valor.into();
        self
    }

    fn que_abre(mut self, monton: Monton) -> Self {
        self.abre = Some(monton);
        self
    }
}

struct Grupo {
    nombre: String,
    /// De qué modelos es, si es de modelos.
    monton: Option<Monton>,
    filas: Vec<Fila>,
    /// Lo que hay que saber de esos renglones, debajo.
    nota: Option<String>,
}

/// Lo que se ve con lo que se lleva escrito, en las listas que no son de modelos.
fn grupos(para: &Para, hay: &[Ia], pide: &str) -> Vec<Grupo> {
    let grupo = |nombre: &str, filas| Grupo { nombre: nombre.into(), monton: None, filas: casan(filas, pide), nota: None };
    let grupos = match para {
        Para::Modelo { .. } | Para::Comparar { .. } => vec![],
        Para::Quien(elegidas) => vec![
            grupo(t!("En este ordenador"), las_que_hay(elegidas, hay)),
            grupo(t!("Se pueden conectar"), las_que_faltan(hay)),
        ],
        Para::Modo { puesto, entre } => vec![grupo(t!("Cuánta mano le das"), cuanta_mano(puesto, entre))],
        Para::Carpeta { entre, esta } => {
            let mut carpetas = grupo(t!("Tus carpetas"), las_carpetas(entre, esta.as_deref()));
            // Sale aunque no case con lo escrito: es lo que se hace si la que se busca no está.
            carpetas.filas.push(otra_carpeta());
            vec![carpetas]
        }
        Para::Otras(ia) => vec![grupo(t!("Seguir con otra IA"), otras(*ia, hay))],
    };
    grupos.into_iter().filter(|grupo| !grupo.filas.is_empty()).collect()
}

/// Añade a los de la IA con la que se va lo que haya que hacer para que salgan todos. Buscando, no: se busca un modelo.
/// `nueva` es que hay una versión más nueva de ella: los modelos nuevos suelen llegar con ella.
fn con_su_cuenta(mut grupos: Vec<Grupo>, suya: &Fuente, nueva: bool) -> Vec<Grupo> {
    let Some(suyos) = grupos.first_mut() else { return grupos };
    let ia = suya.uso.gusto.ia;
    let (nombre, sin_saber) = (ia.nombre(), suya.sabe.modelos.is_empty());
    if suya.estado == Estado::FaltaEntrar {
        suyos.filas.push(entra_en(ia));
    } else if nueva {
        let pide = AvisoSelector::Conecta(Some(ia), Some(Paso::PonAlDia));
        let fila = Fila::nueva(IconName::Download, t!("Hay un {nombre} más nuevo"), t!("Puede traer modelos nuevos"), Some(pide));
        suyos.filas.push(fila.con_valor(t!("Poner al día")));
    }
    let nota = match suya.estado {
        Estado::FaltaEntrar => None,
        Estado::Preguntando if sin_saber => Some(t!("Preguntando a {nombre} qué modelos tiene…")),
        _ if sin_saber => Some(t!("{nombre} aún no ha dicho qué modelos tiene.")),
        _ if ia == Ia::Antigravity => Some(t!("Cuáles salen aquí lo decide Google, según tu plan.").into()),
        _ => None,
    };
    suyos.nota = nota.or(suyos.nota.take());
    grupos
}

fn entra_en(ia: Ia) -> Fila {
    let pide = AvisoSelector::Conecta(Some(ia), Some(Paso::Entra));
    let fila = Fila::nueva(IconName::Bot, t!("Entrar en {}", ia.nombre()), t!("Con tu cuenta, para ver sus modelos"), Some(pide));
    fila.con_valor(t!("Entrar"))
}

/// Lo que haría falta para que hubiera más: entrar en las que están a medias, una clave u otra IA.
fn lo_que_falta(fuentes: &[Fuente], sin_claves: bool) -> Grupo {
    let a_medias = fuentes.iter().filter(|fuente| !fuente.suya && fuente.estado == Estado::FaltaEntrar);
    let clave = Fila::nueva(
        IconName::KeyRound,
        t!("Usar tu propia clave"),
        t!("De OpenRouter, DeepSeek… Se paga por uso"),
        Some(AvisoSelector::Claves),
    );
    let otra = Fila::nueva(
        IconName::Plus,
        t!("Conectar otra IA"),
        t!("Se instala y se entra desde aquí"),
        Some(AvisoSelector::Conecta(None, None)),
    );
    let filas = a_medias.map(|fuente| entra_en(fuente.uso.gusto.ia)).chain(sin_claves.then_some(clave)).chain([otra]);
    Grupo { nombre: t!("¿Falta alguno?").into(), monton: None, filas: filas.collect(), nota: None }
}

/// Buscando una IA que aún no se puede usar, cómo se consigue.
fn la_que_se_busca(fuentes: &[Fuente], hay: &[Ia], pide: &str) -> Option<Grupo> {
    let dicho = llano(pide);
    let a_medias = fuentes.iter().filter(|fuente| !fuente.suya && fuente.estado == Estado::FaltaEntrar);
    let filas = a_medias.map(|fuente| entra_en(fuente.uso.gusto.ia)).chain(las_que_faltan(hay));
    let es_esa = |fila: &Fila| [&fila.renglon.nombre, &fila.renglon.detalle].iter().any(|texto| llano(texto).contains(&dicho));
    let filas: Vec<Fila> = filas.filter(es_esa).collect();
    (!filas.is_empty()).then(|| Grupo { nombre: t!("Se pueden conectar").into(), monton: None, filas, nota: None })
}

/// Con qué se paga, delante de los modelos, si hay más de una manera.
fn con_lo_que_se_paga(mut grupos: Vec<Grupo>, uso: &Uso, formas: Vec<Forma>) -> Vec<Grupo> {
    let ia = uso.gusto.ia;
    if formas.is_empty() {
        return grupos;
    }
    let suya = |forma: &Forma| forma.clave_de == uso.gusto.clave_de;
    let filas = formas.iter().map(|forma| {
        let mismos = !trae_los_suyos(forma.clave_de.as_deref()) && !trae_los_suyos(uso.gusto.clave_de.as_deref());
        let gusto = Gusto { clave_de: forma.clave_de.clone(), ..if mismos { uso.gusto.clone() } else { Gusto::de_serie(ia) } };
        let icono = match &forma.clave_de {
            None => IconName::CircleUserRound,
            Some(_) if forma.cobra => IconName::KeyRound,
            Some(_) => IconName::Monitor,
        };
        let fila = Fila::nueva(icono, forma.nombre.clone(), forma.detalle.clone(), Some(AvisoSelector::Paga(gusto)));
        fila.marcada(suya(forma)).con_valor(if forma.cobra { t!("Por uso") } else { "" })
    });
    let otra = Fila::nueva(IconName::Plus, t!("Añadir otra clave"), "", Some(AvisoSelector::Claves));
    let filas = filas.chain([otra]).collect();
    grupos.insert(0, Grupo { nombre: t!("Con qué se paga").into(), monton: None, filas, nota: None });
    grupos
}

/// Cómo se llama el de siempre y qué se cuenta de él. Si está en la lista es uno más, y se dice cuál.
fn con_que_nombre(suyo: Option<&Modelo>, ia: Ia, sabe: &Capacidades) -> (String, String) {
    let Some(modelo) = suyo else {
        let detalle = modelos::lo_de_siempre(sabe);
        let sin_saber = || t!("El que use {} si no se le dice otro", ia.nombre());
        return (di(EL_DE_SIEMPRE).into(), detalle.unwrap_or_else(sin_saber));
    };
    let detalle = match para_que(&modelo.detalle).1 {
        "" => di(EL_DE_SIEMPRE).into(),
        para => format!("{}. {para}", di(EL_DE_SIEMPRE)),
    };
    (modelo.nombre.clone(), detalle)
}

/// Para qué es un modelo, con su dibujo. Claude lo cuenta en inglés; lo que no se conoce se deja como viene.
pub fn para_que(detalle: &str) -> (IconName, &str) {
    match detalle {
        "For complex work and everyday tasks" => (IconName::Hammer, t!("Para lo complicado y para el día a día")),
        "For your toughest challenges" => (IconName::Mountain, t!("Para lo más difícil")),
        "Most efficient for simpler tasks" => (IconName::Feather, t!("Para lo sencillo, sin gastar de más")),
        "Fastest for quick answers" => (IconName::Zap, t!("El más rápido, para respuestas cortas")),
        otro => (IconName::Box, otro),
    }
}

/// Las demás de este ordenador, para seguir con ellas en otro hilo.
fn otras(suya: Ia, hay: &[Ia]) -> Vec<Fila> {
    let una = |ia: &Ia| {
        let como = t!("Otro hilo al lado, con lo que hayas escrito");
        Fila::nueva(IconName::Columns2, ia.nombre(), como, Some(AvisoSelector::SigueCon(*ia)))
    };
    hay.iter().filter(|ia| **ia != suya).map(una).collect()
}

fn las_que_hay(elegidas: &[Ia], hay: &[Ia]) -> Vec<Fila> {
    let una = |(n, ia): (usize, &Ia)| {
        let detalle = t!("De {}", ia.ficha().de);
        Fila::nueva(IconName::MessageSquare, ia.nombre(), detalle, Some(AvisoSelector::Marca(*ia)))
            .con_valor(format!("Ctrl {}", n + 1))
            .marcada(elegidas.contains(ia))
    };
    hay.iter().enumerate().map(una).collect()
}

fn las_que_faltan(hay: &[Ia]) -> Vec<Fila> {
    let una = |ia: Ia| {
        let (ficha, node) = (ia.ficha(), if ia.pide_node() { t!(". Necesita Node.js") } else { "" });
        let detalle = t!("De {}. {}{node}", ficha.de, ficha.cuenta);
        let pide = AvisoSelector::Conecta(Some(ia), Some(Paso::Instala));
        Fila::nueva(IconName::Download, ficha.nombre, detalle, Some(pide)).con_valor(t!("Conectar"))
    };
    Ia::TODAS.into_iter().filter(|ia| *ia != Ia::Terminal && !hay.contains(ia)).map(una).collect()
}

fn cuanta_mano(puesto: &str, entre: &'static [Modo]) -> Vec<Fila> {
    let puesto = modo_con(puesto).0;
    let filas = entre.iter().map(|(valor, nombre, detalle, icono)| {
        Fila::nueva(*icono, di(nombre), di(detalle), Some(AvisoSelector::Modo(valor))).marcada(*valor == puesto)
    });
    filas.collect()
}

fn las_carpetas(entre: &[PathBuf], esta: Option<&Path>) -> Vec<Fila> {
    let una = |ruta: &PathBuf| {
        let pide = AvisoSelector::Carpeta(ruta.clone());
        let fila = Fila::nueva(IconName::Folder, nombre_de(ruta), ruta.display().to_string(), Some(pide));
        fila.marcada(esta == Some(ruta))
    };
    entre.iter().map(una).collect()
}

fn otra_carpeta() -> Fila {
    let pide = Some(AvisoSelector::OtraCarpeta);
    Fila::nueva(IconName::FolderPlus, t!("Otra carpeta"), t!("Búscala en este ordenador"), pide)
}

/// Las que casan con lo escrito, primero las que mejor. Las que solo lo llevan en la explicación, al final.
fn casan(filas: Vec<Fila>, pide: &str) -> Vec<Fila> {
    if pide.is_empty() {
        return filas;
    }
    let al_final = || Encaje { puntos: i32::MIN, letras: vec![] };
    let casa = |mut fila: Fila| {
        let explicado = || llano(&fila.renglon.detalle).contains(&llano(pide)).then(al_final);
        let encaje = encaja(pide, &fila.renglon.nombre).or_else(explicado)?;
        fila.renglon.letras = encaje.letras;
        // Lo que se pierde por tener el nombre largo se devuelve: a igualdad manda el orden de la lista, que pone
        // antes los nuevos, y no «Opus 5» delante de «Opus 5.6».
        Some((encaje.puntos + fila.renglon.nombre.chars().count() as i32, fila))
    };
    let mut casan: Vec<(i32, Fila)> = filas.into_iter().filter_map(casa).collect();
    casan.sort_by_key(|(puntos, _)| Reverse(*puntos));
    casan.into_iter().map(|(_, fila)| fila).collect()
}

/// Dónde está pintado el botón del que cuelga la lista, o el cuadro del que no se sale.
#[derive(Clone, Default)]
pub struct Percha(Rc<Cell<Option<Bounds<Pixels>>>>);

impl Percha {
    pub fn sitio(&self) -> Option<Bounds<Pixels>> {
        self.0.get()
    }
}

/// Un botón que abre la lista. Mientras está abierta se apunta dónde queda, para que vaya con él.
pub fn colgador(percha: Option<Percha>, boton: impl IntoElement) -> Div {
    div().relative().child(boton).when_some(percha, |caja, percha| {
        caja.on_prepaint(move |sitio, window, _| {
            if percha.0.replace(Some(sitio)) != Some(sitio) {
                window.request_animation_frame();
            }
        })
    })
}

pub struct Selector {
    para: Para,
    busca: Option<Entity<InputState>>,
    /// De quién es el teclado: del cuadro de buscar o, si no lo hay, de la hoja.
    foco: FocusHandle,
    /// Por qué renglón se va, contando desde arriba. `None` hasta que se mueve de donde sale.
    en: Option<usize>,
    /// Las marcas que se han abierto enteras.
    abiertos: HashSet<Monton>,
    /// Lo que se ve y lo que había escrito al juntarlo. Pueden ser miles de modelos y se mira en cada fotograma.
    hecho: RefCell<Option<(SharedString, Rc<Vec<Grupo>>)>>,
    modelos: RefCell<Option<Rc<Modelos>>>,
    percha: Percha,
    corre: ScrollHandle,
    /// Lo más alto que han llegado a ser los renglones, si hay que guardarlo.
    alto: Pixels,
    /// Con qué ventana y con qué debajo se midió: con otra cosa, puede no caber.
    medido_con: (Size<Pixels>, Option<bool>),
    /// La regla de cuánto piensa.
    esfuerzo: Entity<Esfuerzo>,
    /// De cuáles se sabía, al abrirla, que hay una versión más nueva. Lo que se sepa después espera a la próxima: un
    /// renglón que llega solo empuja la regla justo cuando se va a tocar.
    nuevas: HashSet<Ia>,
    _oyen: Vec<Subscription>,
}

impl EventEmitter<AvisoSelector> for Selector {}

impl Focusable for Selector {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

/// Los modelos de todas las IA y de dónde salen.
struct Modelos {
    fuentes: Vec<Fuente>,
    unos: Vec<Uno>,
}

/// Lo que pide elegir un renglón.
fn que_pide(fila: &Fila) -> (Option<AvisoSelector>, Option<Monton>) {
    (fila.pide.clone(), fila.abre)
}

impl Selector {
    /// Con `pide` ya buscado.
    pub fn nuevo(para: Para, pide: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        para.pide_lo_que_falta(true, cx);
        Cuentas::mira_si_hay_nuevas(cx);
        let mut oyen = vec![
            cx.observe_global::<Cuentas>(Self::ha_cambiado_algo),
            // Cuando contesta una se pregunta a la siguiente.
            cx.observe_global::<Listas>(Self::ha_cambiado_algo),
            cx.observe_global::<Claves>(Self::ha_cambiado_algo),
            cx.observe_global::<Tarifas>(Self::ha_cambiado_algo),
            cx.observe_global::<Versiones>(Self::ha_cambiado_algo),
            // Recién abierto Lup aún no se sabe qué IA hay, y hasta entonces no se les puede preguntar.
            cx.observe_global::<Instaladas>(Self::ha_cambiado_algo),
        ];
        let busca = para.pista().map(|pista| cx.new(|cx| InputState::new(window, cx).placeholder(pista)));
        if let Some(busca) = &busca {
            if !pide.is_empty() {
                busca.update(cx, |busca, cx| busca.insert(pide.to_string(), window, cx));
            }
            oyen.push(cx.subscribe(busca, |este, _, suceso: &InputEvent, cx| {
                if let InputEvent::Change = suceso {
                    este.en = None;
                    este.corre.scroll_to_item(0);
                    cx.notify();
                }
            }));
        }
        let foco = busca.as_ref().map_or_else(|| cx.focus_handle(), |busca| busca.focus_handle(cx));
        foco.focus(window, cx);
        // El teclado se ha ido a otra parte.
        oyen.push(cx.on_blur(&foco, window, |_, _, cx| cx.emit(AvisoSelector::Cierra)));
        let (percha, corre) = (Percha::default(), ScrollHandle::new());
        let esfuerzo = cx.new(|_| Esfuerzo::nuevo());
        oyen.push(cx.subscribe(&esfuerzo, |este, _, esfuerzo::Pide(nivel), cx| este.pide_nivel(nivel, cx)));
        Self {
            para,
            busca,
            foco,
            en: None,
            abiertos: HashSet::new(),
            hecho: RefCell::default(),
            modelos: RefCell::default(),
            percha,
            corre,
            alto: px(0.),
            medido_con: Default::default(),
            esfuerzo,
            nuevas: Cuentas::con_version_nueva(cx),
            _oyen: oyen,
        }
    }

    /// Se ha sabido algo más. Los renglones que lleguen no mueven aquel por el que se va: Intro tiene que elegir el que se ve.
    fn ha_cambiado_algo(&mut self, cx: &mut Context<Self>) {
        self.para.pide_lo_que_falta(false, cx);
        let iba = self.hecho.borrow().as_ref().zip(self.en).and_then(|((_, grupos), en)| {
            grupos.iter().flat_map(|grupo| &grupo.filas).nth(en).map(que_pide)
        });
        self.olvida();
        if let Some(iba) = iba {
            self.en = self.grupos(cx).iter().flat_map(|grupo| &grupo.filas).position(|fila| que_pide(fila) == iba);
        }
        cx.notify();
    }

    fn olvida(&self) {
        self.hecho.take();
        self.modelos.take();
    }

    pub fn cual(&self) -> Cual {
        self.para.cual()
    }

    /// Dónde se cuelga, si ese botón es el suyo.
    pub fn percha(&self, de: Cual) -> Option<Percha> {
        (self.cual() == de).then(|| self.percha.clone())
    }

    /// La lista, con lo que haya elegido ahora mismo. `junto` dice por dónde sale, según dónde esté su botón. En el
    /// primer fotograma no sale: aún no se sabe.
    pub fn flota(
        este: &Entity<Self>,
        para: Para,
        junto: impl FnOnce(Bounds<Pixels>) -> Junto,
        cx: &mut App,
    ) -> Option<Deferred> {
        este.update(cx, |este, _| {
            if este.para != para {
                este.para = para;
                este.olvida();
            }
        });
        let boton = este.read(cx).percha.sitio()?;
        Some(deferred(junto(boton).con(este.clone())))
    }

    fn sabe(&self, cx: &App) -> Arc<Capacidades> {
        match &self.para {
            Para::Modelo { uso, carpeta, .. } => {
                let propias = Listas::de(uso.gusto.ia, carpeta, cx).unwrap_or_default();
                Claves::sabe(uso.gusto.ia, uso.gusto.clave_de.as_deref(), propias, cx)
            }
            _ => Arc::default(),
        }
    }

    /// Lo que se lleva escrito en el cuadro de buscar.
    fn escrito(&self, cx: &App) -> SharedString {
        self.busca.as_ref().map(|busca| busca.read(cx).value()).unwrap_or_default()
    }

    fn grupos(&self, cx: &App) -> Rc<Vec<Grupo>> {
        let pide = self.escrito(cx);
        if let Some((con, hecho)) = &*self.hecho.borrow()
            && *con == pide
        {
            return hecho.clone();
        }
        let grupos = Rc::new(self.junta_grupos(pide.trim(), cx));
        self.hecho.replace(Some((pide, grupos.clone())));
        grupos
    }

    fn junta_grupos(&self, pide: &str, cx: &App) -> Vec<Grupo> {
        match &self.para {
            Para::Modelo { uso, carpeta, en_un_chat } => {
                let al_elegir = |uno: &Uno| {
                    let gusto = uno.gusto.clone();
                    if uno.suyo { AvisoSelector::Modelo(gusto) } else { AvisoSelector::Otro(gusto) }
                };
                self.de_modelos(Some(uso), carpeta, *en_un_chat, pide, &al_elegir, cx)
            }
            Para::Comparar { carpeta, .. } => {
                self.de_modelos(None, carpeta, false, pide, &|uno| AvisoSelector::Compara(uno.gusto.clone()), cx)
            }
            Para::Modo { entre, .. } => {
                let mut grupos = grupos(&self.para, &[], pide);
                let corta = se_queda_corta(cx).filter(|_| entre.iter().any(|modo| modo.0 == SI_HAY_RIESGO));
                if let (Some(corta), Some(modos)) = (corta, grupos.first_mut()) {
                    let pide = AvisoSelector::Conecta(Some(Ia::Claude), Some(Paso::PonAlDia));
                    modos.filas.push(Fila::nueva(IconName::Download, t!("Poner Claude al día"), "", Some(pide)));
                    modos.nota = Some(corta);
                }
                grupos
            }
            _ => grupos(&self.para, &Instaladas::cuales(cx), pide),
        }
    }

    /// Los de todas las IA. `uso` es con lo que se va, si se cambia eso.
    fn de_modelos(
        &self,
        uso: Option<&Uso>,
        carpeta: &Path,
        en_un_chat: bool,
        pide: &str,
        al_elegir: &dyn Fn(&Uno) -> AvisoSelector,
        cx: &App,
    ) -> Vec<Grupo> {
        let hay = self.todos_los_modelos(uso, carpeta, en_un_chat, cx);
        let mut grupos = if pide.is_empty() {
            let mut grupos = sin_buscar(&hay.unos, &self.abiertos, al_elegir);
            let mut sin_claves = Claves::puestos(cx).is_empty();
            if let (Some(uso), Some(suya)) = (uso, hay.fuentes.first()) {
                let ia = uso.gusto.ia;
                grupos = con_su_cuenta(grupos, suya, self.nuevas.contains(&ia) && Cuentas::hay_nueva(ia, cx));
                let formas = Claves::formas(ia, &Listas::de(ia, carpeta, cx).unwrap_or_default(), cx);
                sin_claves &= formas.is_empty();
                grupos = con_lo_que_se_paga(grupos, uso, formas);
            }
            grupos.push(lo_que_falta(&hay.fuentes, sin_claves));
            grupos
        } else {
            let instaladas = Instaladas::cuales(cx);
            buscando(&hay.unos, pide, al_elegir).into_iter().chain(la_que_se_busca(&hay.fuentes, &instaladas, pide)).collect()
        };
        if let Some(precios) = de_los_precios(&grupos)
            && let Some(ultimo) = grupos.last_mut()
        {
            let antes = ultimo.nota.take().map(|nota| format!("{nota} ")).unwrap_or_default();
            ultimo.nota = Some(format!("{antes}{precios}"));
        }
        grupos
    }

    fn todos_los_modelos(&self, uso: Option<&Uso>, carpeta: &Path, en_un_chat: bool, cx: &App) -> Rc<Modelos> {
        let junta = || {
            let fuentes = fuentes(uso, carpeta, cx);
            let coste = |ia, clave_de: Option<&str>, modelo: Option<&str>, cobra| Claves::coste(ia, clave_de, modelo, cobra, cx);
            let proveedor = |id: &str| todos::el_de(id, cx);
            let mut unos = junta(&fuentes, &todos::Cuenta { coste: &coste, proveedor: &proveedor, en_un_chat });
            if let Para::Comparar { van, .. } = &self.para {
                let va = |uno: &Uno| van.iter().any(|gusto| es_el_mismo(gusto, &uno.gusto));
                unos.iter_mut().for_each(|uno| uno.marcado = va(uno));
            }
            Rc::new(Modelos { fuentes, unos })
        };
        self.modelos.borrow_mut().get_or_insert_with(junta).clone()
    }

    fn regla(&self, cx: &App) -> Option<Regla> {
        match &self.para {
            Para::Modelo { uso, .. } => uso.regla(&self.sabe(cx)),
            _ => None,
        }
    }

    /// Por cuál se va: al abrirse, el marcado; buscando, el primero.
    fn elegido(&self, grupos: &[Grupo], cx: &App) -> usize {
        let comparando = matches!(self.para, Para::Comparar { .. });
        let marcado = || {
            // Lo que se viene a cambiar es el modelo, y no con qué se paga. Y para comparar, el primero que aún no vaya.
            let es_de_pagar = |fila: &Fila| matches!(fila.pide, Some(AvisoSelector::Paga(_)));
            let mut filas = grupos.iter().flat_map(|grupo| &grupo.filas);
            filas.position(|fila| fila.renglon.marcado == Some(!comparando) && !es_de_pagar(fila))
        };
        self.en.or_else(|| if self.buscando(cx) { None } else { marcado() }).unwrap_or(0)
    }

    fn buscando(&self, cx: &App) -> bool {
        !self.escrito(cx).is_empty()
    }

    fn mueve(&mut self, paso: isize, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let grupos = self.grupos(cx);
        let cuantos: usize = grupos.iter().map(|grupo| grupo.filas.len()).sum();
        if cuantos > 0 {
            let en = (self.elegido(&grupos, cx) as isize + paso).rem_euclid(cuantos as isize) as usize;
            self.en = Some(en);
            self.corre.scroll_to_item(entre_todo(&grupos, en));
            cx.notify();
        }
    }

    fn elige(&mut self, en: usize, cx: &mut Context<Self>) {
        let Some((pide, abre)) = self.grupos(cx).iter().flat_map(|grupo| &grupo.filas).nth(en).map(que_pide) else { return };
        self.en = Some(en);
        if let Some(monton) = abre {
            self.abre(monton, cx);
        } else if let Some(aviso) = pide {
            cx.emit(aviso);
        }
        cx.notify();
    }

    /// Enseña todos los de una marca. Si ya se veía alguno, los demás salen debajo y se sigue donde se estaba; si era un
    /// renglón cerrado, se va al primero.
    fn abre(&mut self, monton: Monton, cx: &mut Context<Self>) {
        let donde = |grupos: &[Grupo]| {
            let cual = grupos.iter().position(|grupo| grupo.monton == Some(monton))?;
            Some(grupos[..cual].iter().map(|grupo| grupo.filas.len()).sum::<usize>())
        };
        let ya_estaba = donde(&self.grupos(cx)).is_some();
        self.abiertos.insert(monton);
        self.hecho.take();
        if !ya_estaba {
            let grupos = self.grupos(cx);
            self.en = donde(&grupos);
            self.corre.scroll_to_item(self.en.map_or(0, |en| entre_todo(&grupos, en)));
        }
    }

    fn elige_en_el_que_va(&mut self, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let en = self.elegido(&self.grupos(cx), cx);
        self.elige(en, cx);
    }

    /// Las flechas de los lados mueven la regla. Buscando, o si no la hay, son del cursor, como en cualquier texto.
    fn piensa(&mut self, paso: isize, cx: &mut Context<Self>) {
        if self.buscando(cx) {
            return;
        }
        let Some(regla) = self.regla(cx).filter(|regla| !regla.pasos.is_empty()) else { return };
        cx.stop_propagation();
        match regla.mueve(paso) {
            Some(nivel) => self.pide_nivel(nivel, cx),
            None => self.esfuerzo.update(cx, |esfuerzo, cx| esfuerzo.topa(paso, cx)),
        }
    }

    fn pide_nivel(&self, nivel: &str, cx: &mut Context<Self>) {
        if let Para::Modelo { uso, .. } = &self.para {
            cx.emit(AvisoSelector::Piensa(Gusto { esfuerzo: Some(nivel.into()), ..uso.gusto.clone() }));
        }
    }

    fn al_apretar(&mut self, tecla: &KeyDownEvent, cx: &mut Context<Self>) {
        // Donde un espacio no es parte de lo que se busca, marca, como en cualquier lista.
        let marca = matches!(self.para, Para::Quien(_) | Para::Modo { .. });
        if marca && tecla.keystroke.key == "space" && !tecla.keystroke.modifiers.modified() {
            cx.stop_propagation();
            if !tecla.is_held {
                self.elige_en_el_que_va(cx);
            }
        }
    }
}

/// Qué puesto ocupa un renglón entre todo lo que corre: también van los nombres de los grupos y sus notas.
fn entre_todo(grupos: &[Grupo], en: usize) -> usize {
    let (mut antes, mut quedan) = (0, en);
    for grupo in grupos {
        if quedan < grupo.filas.len() {
            // Del primero de todos se enseña también el nombre de su grupo.
            return if en == 0 { 0 } else { antes + 1 + quedan };
        }
        quedan -= grupo.filas.len();
        antes += 1 + grupo.filas.len() + grupo.nota.is_some() as usize;
    }
    antes
}

impl Render for Selector {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (grupos, regla) = (self.grupos(cx), self.regla(cx));
        let con_que = (window.viewport_size(), regla.as_ref().map(|regla| regla.pasos.is_empty()));
        self.alto = if con_que == self.medido_con { self.alto_que_guarda() } else { px(0.) };
        self.medido_con = con_que;
        let regla = regla.map(|regla| self.pinta_regla(regla, cx));
        // Con las claves delante, los modelos quedarían abajo del todo.
        let alta = if matches!(self.para, Para::Modelo { .. } | Para::Comparar { .. }) { px(600.) } else { px(470.) };
        hoja(cx)
            .id("selector")
            .max_w(px(560.))
            .max_h(alta)
            // Sin cuadro de buscar, las teclas las recibe la hoja, que se hace pasar por uno: son las mismas.
            .when(self.busca.is_none(), |hoja| hoja.track_focus(&self.foco).key_context("Input"))
            .capture_action(cx.listener(|este, _: &MoveUp, _, cx| este.mueve(-1, cx)))
            .capture_action(cx.listener(|este, _: &MoveDown, _, cx| este.mueve(1, cx)))
            .capture_action(cx.listener(|este, _: &MoveLeft, _, cx| este.piensa(-1, cx)))
            .capture_action(cx.listener(|este, _: &MoveRight, _, cx| este.piensa(1, cx)))
            .capture_action(cx.listener(|este, _: &Enter, _, cx| este.elige_en_el_que_va(cx)))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| cierra(cx)))
            .capture_action(cx.listener(|_, _: &IndentInline, _, cx| cierra(cx)))
            .capture_action(cx.listener(|_, _: &OutdentInline, _, cx| cierra(cx)))
            .capture_key_down(cx.listener(|este, tecla, _, cx| este.al_apretar(tecla, cx)))
            .on_mouse_down_out(cx.listener(|este, raton: &MouseDownEvent, _, cx| {
                // Al botón que la abre le toca a él cerrarla: si no, el mismo toque la cerraría y la volvería a abrir.
                if !este.percha.sitio().is_some_and(|sitio| sitio.contains(&raton.position)) {
                    cx.emit(AvisoSelector::Cierra);
                }
            }))
            .children(self.pinta_busqueda(cx))
            .child(self.pinta_filas(&grupos, cx))
            .children(regla)
    }
}

fn cierra(cx: &mut Context<Selector>) {
    cx.stop_propagation();
    cx.emit(AvisoSelector::Cierra);
}

/// Lo que mete la hoja por cada lado: las rayas de arriba y de abajo llegan hasta el borde.
const MARGEN: Pixels = px(6.);

impl Selector {
    /// Al buscar salen menos renglones. Si la hoja va por encima de su botón y encogiera, se movería el sitio en el que
    /// se está escribiendo; por debajo no se mueve, y guardar la altura solo dejaría un hueco.
    fn alto_que_guarda(&self) -> Pixels {
        let filas = self.corre.bounds();
        let por_encima = self.percha.sitio().is_some_and(|boton| filas.bottom() <= boton.top());
        if por_encima { self.alto.max(filas.size.height) } else { px(0.) }
    }

    fn pinta_busqueda(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let (busca, t) = (self.busca.as_ref()?, cx.t());
        let linea = div()
            .h_flex()
            .flex_none()
            .gap(px(10.))
            .h(px(36.))
            .mx(-MARGEN)
            .mt(-MARGEN)
            .mb(px(2.))
            .pl(px(17.))
            .pr(px(10.))
            .border_b_1()
            .border_color(t.hebra())
            .child(Icon::new(IconName::Search).size(px(15.)).flex_none().text_color(t.lana_tenue()))
            .child(Input::new(busca).appearance(false).px_0());
        Some(linea)
    }

    fn pinta_filas(&self, grupos: &[Grupo], cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let nota = |dicho: String, cx: &App| {
            div().flex_none().px(px(11.)).py(px(8.)).text_sm().text_color(cx.t().lana_tenue()).child(dicho)
        };
        let elegido = self.elegido(grupos, cx);
        let mut filas: Vec<AnyElement> = vec![];
        let mut en = 0;
        for grupo in grupos {
            filas.push(pinta_cabecera(grupo, cx).into_any_element());
            for fila in &grupo.filas {
                filas.push(self.pinta_fila(en, fila, en == elegido, cx));
                en += 1;
            }
            filas.extend(grupo.nota.clone().map(|dicho| nota(dicho, cx).into_any_element()));
        }
        let nada = grupos.is_empty().then(|| nota(t!("No hay nada que se llame así.").into(), cx));
        div()
            .id("filas")
            .v_flex()
            .min_h(self.alto)
            .overflow_y_scroll()
            .track_scroll(&self.corre)
            .children(filas)
            .children(nada)
    }

    fn pinta_fila(&self, en: usize, fila: &Fila, elegida: bool, cx: &mut Context<Self>) -> AnyElement {
        let renglon = match fila.pide {
            // Lo que se le permite hay que leerlo entero antes de elegir.
            Some(AvisoSelector::Modo(_)) => fila.renglon.pinta_explicado(elegida, cx),
            // Lo que distingue una ruta de otra es el final.
            Some(AvisoSelector::Carpeta(_)) => fila.renglon.pinta(elegida, cx).text_ellipsis_start(),
            _ => fila.renglon.pinta(elegida, cx),
        };
        renglon
            .id(("fila", en))
            .pulsable(fila.renglon.nombre.clone())
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |este, _, _, cx| {
                if este.en != Some(en) {
                    este.en = Some(en);
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |este, _, _, cx| este.elige(en, cx)))
            .into_any_element()
    }

    /// Cuánto piensa, si con ese modelo se elige.
    fn pinta_regla(&self, regla: Regla, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let pie = div()
            .flex_none()
            .mx(-MARGEN)
            .mb(-MARGEN)
            .mt(px(3.))
            .px(px(17.))
            .pt(px(9.))
            .pb(px(10.))
            .border_t_1()
            .border_color(cx.t().hebra());
        if regla.pasos.is_empty() {
            return pie.child(nota(t!("Con {} no se elige cuánto piensa.", regla.modelo), cx));
        }
        // En una columna estrecha los nombres no caben tan lejos de los bordes.
        let estrecha = self.corre.bounds().size.width < px(360.);
        self.esfuerzo.update(cx, |esfuerzo, _| esfuerzo.pon(regla, estrecha));
        pie.child(self.esfuerzo.clone())
    }
}

/// El mismo modelo, con el mismo programa y pagado con lo mismo. Cuánto piense no cuenta.
pub fn es_el_mismo(uno: &Gusto, otro: &Gusto) -> bool {
    (uno.ia, &uno.modelo, &uno.clave_de) == (otro.ia, &otro.modelo, &otro.clave_de)
}

/// El nombre del grupo, con el dibujo de la marca si lo tiene.
fn pinta_cabecera(grupo: &Grupo, cx: &App) -> Div {
    let nombre = cabecera(grupo.nombre.clone(), cx);
    let Some(casa) = grupo.monton.and_then(Monton::logo) else { return nombre };
    let logo = div().flex_none().pt(px(3.)).pl(px(10.)).child(casa.logo(12., cx.t().lana_tenue()));
    div().h_flex().flex_none().child(logo).child(nombre.pl(px(7.)))
}

#[cfg(test)]
mod pruebas {
    use std::collections::HashSet;
    use std::path::PathBuf;
    use std::sync::Arc;

    use super::todos::pruebas::{fuente, junta_de_mentira, modelo};
    use super::{
        AvisoSelector, Estado, Fila, Fuente, Grupo, Para, Uno, con_lo_que_se_paga, con_su_cuenta, entre_todo, es_el_mismo, grupos,
        la_que_se_busca, lo_que_falta, sin_buscar,
    };
    use crate::claves::Forma;
    use crate::conversacion::modos;
    use crate::cuentas::Paso;
    use crate::guardado::Gusto;
    use crate::ias::Ia;
    use crate::modelos::Uso;
    use crate::motor::{Capacidades, DeSiempre, Modelo};

    /// Claude con dos modelos de ahora y dos de antes.
    fn claude(elegido: Option<&str>, de_siempre: &str) -> Fuente {
        let con = |valor: &str, nombre: &str, detalle: &str, antiguo| Modelo { detalle: detalle.into(), antiguo, ..modelo(valor, nombre) };
        let modelos = vec![
            con("default", "Default (recommended)", "Opus 5.6 · For complex work", false),
            con("opus", "Opus 5.6", "For complex work and everyday tasks", false),
            con("haiku", "Haiku 5.5", "Fastest for quick answers", false),
            con("claude-opus-5", "Opus 5", "For complex work and everyday tasks", true),
            con("claude-haiku-4-5", "Haiku 4.5", "Fastest for quick answers", true),
        ];
        let de_siempre = Some(DeSiempre { modelo: de_siempre.into(), esfuerzo: Some("high".into()) });
        let gusto = Gusto { modelo: elegido.map(Into::into), esfuerzo: Some("high".into()), ..Gusto::de_serie(Ia::Claude) };
        let sabe = Arc::new(Capacidades { modelos, de_siempre, ..Default::default() });
        Fuente { uso: Uso::sin_empezar(gusto), sabe, ..fuente(Ia::Claude, None, true, vec![]) }
    }

    /// Cada grupo en una línea. Los marcados llevan un asterisco, y lo de la derecha va entre paréntesis si no es cómo se paga.
    fn se_ve(grupos: &[Grupo]) -> Vec<String> {
        let fila = |fila: &Fila| {
            let marca = if fila.renglon.marcado == Some(true) { "*" } else { "" };
            let valor = &fila.renglon.valor;
            let valor = if valor.is_empty() || valor == "Tu cuenta" { String::new() } else { format!(" ({valor})") };
            format!("{}{marca}{valor}", fila.renglon.nombre)
        };
        let linea = |grupo: &Grupo| {
            format!("{}: {}", grupo.nombre, grupo.filas.iter().map(fila).collect::<Vec<_>>().join(", "))
        };
        grupos.iter().map(linea).collect()
    }

    fn pide(uno: &Uno) -> AvisoSelector {
        AvisoSelector::Modelo(uno.gusto.clone())
    }

    fn modelos(fuentes: &[Fuente]) -> Vec<Grupo> {
        sin_buscar(&junta_de_mentira(fuentes, false), &HashSet::new(), &pide)
    }

    #[test]
    fn el_de_siempre_va_primero_con_su_nombre_y_los_de_antes_se_piden_aparte() {
        // Es el mismo renglón, y el marcado, tanto si no se ha elegido nada como si se ha elegido ese.
        for elegido in [None, Some("opus")] {
            let vistos = modelos(&[claude(elegido, "claude-opus-5-6")]);
            assert_eq!(se_ve(&vistos), ["Anthropic: Opus 5.6*, Haiku 5.5, Más de Anthropic (2)"]);
            assert_eq!(vistos[0].filas[0].renglon.detalle, "El de siempre. Para lo complicado y para el día a día");
            assert_eq!(vistos[0].filas[1].renglon.detalle, "El más rápido, para respuestas cortas");
            assert_eq!(vistos[0].filas[1].renglon.valor, "Tu cuenta");
        }
        // Uno de antes que se está usando no se esconde.
        let vistos = modelos(&[claude(Some("claude-haiku-4-5"), "claude-opus-5-6")]);
        assert_eq!(se_ve(&vistos), ["Anthropic: Opus 5.6, Haiku 5.5, Haiku 4.5*, Más de Anthropic (1)"]);
    }

    #[test]
    fn el_de_siempre_puede_ser_de_los_de_antes_o_no_estar_en_la_lista() {
        let vistos = modelos(&[claude(None, "claude-haiku-4-5")]);
        assert_eq!(se_ve(&vistos), ["Anthropic: Haiku 4.5*, Opus 5.6, Haiku 5.5, Más de Anthropic (1)"]);
        let vistos = modelos(&[claude(None, "claude-sonnet-5-6")]);
        assert_eq!(se_ve(&vistos), ["Anthropic: El de siempre*, Opus 5.6, Haiku 5.5, Más de Anthropic (2)"]);
        assert_eq!(vistos[0].filas[0].renglon.detalle, "Sonnet 5.6, y piensa bastante");
    }

    #[test]
    fn elegir_un_modelo_lleva_lo_que_piensa_y_volver_al_de_siempre_lo_quita() {
        let pide = |elegido, en: usize| match &modelos(&[claude(elegido, "claude-opus-5-6")])[0].filas[en].pide {
            Some(AvisoSelector::Modelo(gusto)) => Some((gusto.modelo.clone(), gusto.esfuerzo.clone())),
            _ => None,
        };
        let (nada, bastante) = (None::<String>, Some("high".to_string()));
        assert_eq!(pide(Some("claude-haiku-4-5"), 1), Some((Some("haiku".into()), bastante.clone())));
        assert_eq!(pide(Some("claude-haiku-4-5"), 0), Some((None, nada)));
        // Con el que ya lleva no se vuelve de ninguna parte: subirle lo que piensa y dar a Intro no lo deshace.
        for elegido in [None, Some("opus")] {
            assert_eq!(pide(elegido, 0), Some((None, bastante.clone())));
        }
        assert_eq!(pide(None, 2), None);
    }

    #[test]
    fn si_hay_una_version_nueva_o_falta_entrar_se_arregla_desde_la_misma_lista() {
        let suya = || claude(None, "claude-opus-5-6");
        let con_ella = |suya: Fuente, nueva| con_su_cuenta(modelos(std::slice::from_ref(&suya)), &suya, nueva);
        assert_eq!(se_ve(&con_ella(suya(), false)), se_ve(&modelos(&[suya()])));

        let nueva = con_ella(suya(), true);
        let ultima = nueva[0].filas.last().unwrap();
        assert_eq!(ultima.renglon.nombre, "Hay un Claude más nuevo");
        assert_eq!(ultima.pide, Some(AvisoSelector::Conecta(Some(Ia::Claude), Some(Paso::PonAlDia))));

        // Sin haber entrado no dice sus modelos: lo que toca es entrar, no esperar.
        let sin_saber = |estado| Fuente { sabe: Arc::default(), estado, ..suya() };
        let fuera = con_ella(sin_saber(Estado::FaltaEntrar), true);
        assert_eq!(se_ve(&fuera), ["Anthropic: El de siempre*, Entrar en Claude (Entrar)"]);
        assert_eq!(fuera[0].nota, None);
        let pregunta = con_ella(sin_saber(Estado::Preguntando), false);
        assert_eq!(pregunta[0].nota.as_deref(), Some("Preguntando a Claude qué modelos tiene…"));
        let calla = con_ella(sin_saber(Estado::Bien), false);
        assert_eq!(calla[0].nota.as_deref(), Some("Claude aún no ha dicho qué modelos tiene."));
        assert_eq!(calla[0].filas[0].renglon.detalle, "El que use Claude si no se le dice otro");
    }

    #[test]
    fn al_final_va_como_conseguir_mas_y_buscando_solo_la_que_se_busca() {
        let codex = Fuente { estado: Estado::FaltaEntrar, ..fuente(Ia::Codex, None, false, vec![]) };
        let fuentes = [claude(None, "claude-opus-5-6"), codex];
        assert_eq!(se_ve(&[lo_que_falta(&fuentes, true)]), [
            "¿Falta alguno?: Entrar en Codex (Entrar), Usar tu propia clave, Conectar otra IA",
        ]);
        assert_eq!(se_ve(&[lo_que_falta(&fuentes[..1], false)]), ["¿Falta alguno?: Conectar otra IA"]);
        let busca = |pide| la_que_se_busca(&fuentes, &[Ia::Claude, Ia::Codex], pide).map(|grupo| se_ve(&[grupo]).remove(0));
        assert_eq!(busca("codex").as_deref(), Some("Se pueden conectar: Entrar en Codex (Entrar)"));
        assert_eq!(busca("grok").as_deref(), Some("Se pueden conectar: Grok (Conectar)"));
        assert_eq!(busca("opus"), None);
    }

    #[test]
    fn la_de_todas_separa_las_que_hay_de_las_que_faltan() {
        let hay = [Ia::Claude, Ia::Copilot];
        let vistos = grupos(&Para::Quien(vec![Ia::Copilot]), &hay, "");
        assert_eq!(se_ve(&vistos), [
            "En este ordenador: Claude (Ctrl 1), Copilot* (Ctrl 2)",
            "Se pueden conectar: Codex (Conectar), Antigravity (Conectar), OpenCode (Conectar), Grok (Conectar), \
             Gemini (Conectar)",
        ]);
        assert_eq!(vistos[0].filas[1].pide, Some(AvisoSelector::Marca(Ia::Copilot)));
        assert_eq!(vistos[1].filas[0].pide, Some(AvisoSelector::Conecta(Some(Ia::Codex), Some(Paso::Instala))));
        assert_eq!(vistos[1].filas[2].renglon.detalle, "De código abierto. Sin cuenta: trae modelos gratis. Necesita Node.js");
        // Quien no sabe cómo se llama la de ChatGPT la encuentra igual.
        assert_eq!(se_ve(&grupos(&Para::Quien(vec![]), &hay, "chatgpt")), ["Se pueden conectar: Codex (Conectar)"]);
    }

    #[test]
    fn de_cuanta_mano_se_le_da_se_marca_lo_mismo_que_dice_su_boton() {
        let de = |ia, puesto: &str| grupos(&Para::Modo { puesto: puesto.into(), entre: modos(ia) }, &[], "");
        let con = |puesto: &str| de(Ia::Claude, puesto);
        let vistos = con("plan");
        assert_eq!(se_ve(&vistos), [
            "Cuánta mano le das: Pregunta antes, Edita sin preguntar, Pregunta solo si hay riesgo, Solo planea*, No pregunta nada",
        ]);
        assert_eq!(vistos[0].filas[1].pide, Some(AvisoSelector::Modo("acceptEdits")));
        assert_eq!(vistos[0].filas[2].pide, Some(AvisoSelector::Modo("auto")));
        assert_eq!(vistos[0].filas[3].renglon.detalle, "Lee y propone, sin tocar nada");
        // Uno que no se conoce, en el botón se lee como el primero.
        assert_eq!(con("otro")[0].filas[0].renglon.marcado, Some(true));
        // Las que solo saben preguntar: o se les contesta a mano, o lo hace Lup.
        let vistos = de(Ia::Copilot, "bypassPermissions");
        assert_eq!(se_ve(&vistos), ["Cuánta mano le das: Pregunta antes, No pregunta nada*"]);
    }

    #[test]
    fn las_carpetas_se_buscan_por_su_ruta_y_siempre_se_puede_pedir_otra() {
        let entre = ["C:\\webs\\panaderia", "C:\\webs\\museo", "D:\\copias\\museo"].map(PathBuf::from);
        let para = Para::Carpeta { entre: entre.to_vec(), esta: Some(entre[1].clone()) };
        let busca = |pide| grupos(&para, &[], pide);
        assert_eq!(se_ve(&busca("")), ["Tus carpetas: panaderia, museo*, museo, Otra carpeta"]);
        assert_eq!(se_ve(&busca("museo")), ["Tus carpetas: museo*, museo, Otra carpeta"]);
        let vistos = busca("copias");
        assert_eq!(se_ve(&vistos), ["Tus carpetas: museo, Otra carpeta"]);
        assert_eq!(vistos[0].filas[0].renglon.detalle, "D:\\copias\\museo");
        assert_eq!(vistos[0].filas[0].pide, Some(AvisoSelector::Carpeta(entre[2].clone())));
        assert_eq!(vistos[0].filas[1].pide, Some(AvisoSelector::OtraCarpeta));
        assert_eq!(se_ve(&busca("no está")), ["Tus carpetas: Otra carpeta"]);
    }

    #[test]
    fn con_la_orden_de_las_ia_en_un_chat_solo_salen_las_demas() {
        let hay = [Ia::Claude, Ia::Codex, Ia::Copilot];
        let busca = |pide| se_ve(&grupos(&Para::Otras(Ia::Claude), &hay, pide));
        assert_eq!(busca(""), ["Seguir con otra IA: Codex, Copilot"]);
        assert_eq!(busca("cop"), ["Seguir con otra IA: Copilot"]);
        assert!(busca("opus").is_empty());
    }

    #[test]
    fn al_correr_la_lista_cuentan_los_nombres_de_los_grupos() {
        let codex = || fuente(Ia::Codex, None, false, vec![modelo("gpt-6.3-astra", "GPT-6.3 Astra"), modelo("gpt-6.3-sol", "GPT-6.3 Sol")]);
        let suya = claude(None, "claude-opus-5-6");
        let vistos = modelos(&[claude(None, "claude-opus-5-6"), codex()]);
        // Tres del primer grupo y dos del segundo.
        let puestos: Vec<usize> = (0..5).map(|en| entre_todo(&vistos, en)).collect();
        assert_eq!(puestos, [0, 2, 3, 5, 6]);
        // Uno, su nota y los otros dos.
        let sin_saber = Fuente { sabe: Arc::default(), ..suya };
        let vistos = con_su_cuenta(modelos(&[Fuente { sabe: Arc::default(), ..claude(None, "") }, codex()]), &sin_saber, false);
        let puestos: Vec<usize> = (0..3).map(|en| entre_todo(&vistos, en)).collect();
        assert_eq!(puestos, [0, 4, 5]);
    }

    fn formas() -> Vec<Forma> {
        let una = |clave_de: Option<&str>, nombre: &str, cobra| Forma {
            clave_de: clave_de.map(Into::into),
            nombre: nombre.into(),
            detalle: String::new(),
            cobra,
        };
        vec![
            una(None, "Tu suscripción", false),
            una(Some("anthropic"), "Tu clave de Anthropic", true),
            una(Some("openrouter"), "Tu clave de OpenRouter", true),
        ]
    }

    #[test]
    fn delante_de_los_modelos_va_con_que_se_paga_si_hay_mas_de_una_manera() {
        let uso = Uso::sin_empezar(Gusto { clave_de: Some("openrouter".into()), ..Gusto::de_serie(Ia::Claude) });
        assert_eq!(se_ve(&con_lo_que_se_paga(vec![], &uso, formas())), [
            "Con qué se paga: Tu suscripción, Tu clave de Anthropic (Por uso), Tu clave de OpenRouter* (Por uso), Añadir otra clave",
        ]);
        assert!(con_lo_que_se_paga(vec![], &uso, vec![]).is_empty());
    }

    #[test]
    fn el_modelo_solo_se_queda_si_con_eso_tambien_lo_hay() {
        let gusto = Gusto { modelo: Some("opus".into()), esfuerzo: Some("high".into()), ..Gusto::de_serie(Ia::Claude) };
        let vistos = con_lo_que_se_paga(vec![], &Uso::sin_empezar(gusto.clone()), formas());
        let pide = |n: usize| match &vistos[0].filas[n].pide {
            Some(AvisoSelector::Paga(gusto)) => gusto.clone(),
            otro => panic!("{otro:?}"),
        };
        assert_eq!(pide(1), Gusto { clave_de: Some("anthropic".into()), ..gusto });
        assert_eq!(pide(2), Gusto { clave_de: Some("openrouter".into()), ..Gusto::de_serie(Ia::Claude) });
    }

    #[test]
    fn es_el_mismo_aunque_piense_otra_cosa() {
        let gusto = |modelo: Option<&str>, esfuerzo: Option<&str>| {
            Gusto { modelo: modelo.map(Into::into), esfuerzo: esfuerzo.map(Into::into), ..Gusto::de_serie(Ia::Claude) }
        };
        assert!(es_el_mismo(&gusto(Some("opus"), None), &gusto(Some("opus"), Some("max"))));
        assert!(!es_el_mismo(&gusto(Some("opus"), None), &gusto(Some("haiku"), None)));
        assert!(!es_el_mismo(&gusto(None, None), &Gusto { clave_de: Some("anthropic".into()), ..gusto(None, None) }));
    }
}
