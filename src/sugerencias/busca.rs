// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Qué sale en la lista: lo que hay para elegir, lo que casa con lo escrito y en qué orden.

use std::cmp::Reverse;
use std::ops::Range;
use std::path::PathBuf;

use gpui_kit::assets::IconName;

use super::archivos::{self, Indice};
use super::encierro;
use super::escrito::{AMedias, Que, nombrado, por_dentro};
use crate::conversacion::{Modo, modo_con};
use crate::flotante::{Encaje, Renglon, encaja, llano};
use crate::ias::Ia;
use crate::idioma::{di, en_ingles, t};
use crate::motor::claude::AGENTE;
use crate::motor::herramienta::{nombre_de_archivo, recorta};
use crate::motor::{Agente, DeQuien, Modelo, OrdenDeIa};
use crate::selector::para_que;

/// Cuántas salen como mucho, corriendo la lista.
const TODAS: usize = 50;
/// Las que se enseñan de cada grupo mientras no se escribe nada.
pub const POCAS: usize = 5;

/// Lo que dice quien lleva el cuadro de escribir: la conversación o el lanzador.
#[derive(Default)]
pub struct Contexto {
    pub carpeta: Option<PathBuf>,
    /// Con quién se habla.
    pub con: Vec<Ia>,
    /// Con quién se puede empezar, y si está elegida. En una conversación ya no se elige.
    pub ias: Vec<(Ia, bool)>,
    /// En una conversación, las demás de este ordenador: con ellas se sigue en otro hilo. `None` al empezar.
    pub otras: Option<Vec<Ia>>,
    /// Cuánta mano se le da, y entre cuáles se elige. No hay ninguno si es de las que solo hablan en su pantalla.
    pub modo: String,
    pub modos: &'static [Modo],
    /// A cuál se le cambia aquí el modelo, y con cuál va, como se lee.
    pub modelo: Option<(Ia, String)>,
    /// La carpeta en la que está encerrado el chat: «» si en ninguna. `None` donde no se puede encerrar nada.
    pub encierro: Option<String>,
}

/// Todo lo que hay para elegir.
pub struct Hay<'a> {
    pub contexto: &'a Contexto,
    /// Las órdenes de una IA, y cuál es.
    pub ordenes: Option<(Ia, &'a [OrdenDeIa])>,
    /// Los de la IA a la que se le cambia el modelo.
    pub modelos: &'a [Modelo],
    pub agentes: &'a [Agente],
    pub indice: &'a Indice,
}

/// Un renglón y lo que hace al elegirlo.
#[derive(Debug, Clone, PartialEq)]
pub struct Cosa {
    pub ve: Renglon,
    pub hace: Hace,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Hace {
    /// Lo deja escrito. Tras una carpeta, o tras «/modo», no se ha acabado: se sigue eligiendo dentro.
    Escribe { texto: String, acabado: bool },
    /// Enseña entero un grupo del que solo salían unas pocas.
    Abre(Clase),
    /// Se hace en el momento: a la IA no le llega nada.
    Manda(Mando),
    Elige(Elegido),
}

impl Cosa {
    /// Lo que se leería en el cuadro con ella puesta, para enseñar en gris lo que falta.
    pub fn entera(&self) -> Option<String> {
        match &self.hace {
            Hace::Escribe { texto, .. } => Some(texto.clone()),
            Hace::Manda(_) | Hace::Elige(Elegido::Ias(_) | Elegido::Modelos(_)) => {
                Some(format!("/{}", self.ve.nombre))
            }
            Hace::Abre(_) | Hace::Elige(_) => None,
        }
    }
}

/// Lo que cambia algo de quien lleva el cuadro.
#[derive(Debug, Clone, PartialEq)]
pub enum Elegido {
    /// Al empezar se marca o, si ya lo estaba, se desmarca. En una conversación se sigue con ella en otro hilo.
    Ia(Ia),
    Modo(&'static str),
    /// Ir con ese modelo, como lo llama la IA.
    Modelo(String),
    /// Se va a elegir en su propia lista, la misma de su botón, con esto ya buscado.
    Ias(String),
    Modelos(String),
    /// Que solo cambie archivos de esa carpeta, o de todas.
    Encierra(Option<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grupo {
    /// Vacío si va todo junto.
    pub nombre: String,
    pub cosas: Vec<Cosa>,
    /// Las que no caben: solo se llega a ellas escribiendo.
    pub sobran: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clase {
    Ias,
    DelProyecto,
    Tuyas,
    De(Ia),
    DeLup,
    Agentes,
    Carpetas,
    Archivos,
}

impl Clase {
    fn nombre(self) -> String {
        match self {
            Self::Ias => t!("Con quién").into(),
            Self::DelProyecto => t!("De este proyecto").into(),
            Self::Tuyas => t!("Tuyas").into(),
            Self::De(ia) => t!("De {}", ia.nombre()),
            Self::DeLup => t!("De Lup").into(),
            Self::Agentes => t!("Agentes").into(),
            Self::Carpetas => t!("Carpetas").into(),
            Self::Archivos => t!("Archivos").into(),
        }
    }

    fn ver(self, cuantas: usize) -> String {
        match self {
            _ if cuantas > TODAS => t!("Ver más").into(),
            Self::DelProyecto => t!("Ver las {cuantas} de este proyecto"),
            Self::Tuyas => t!("Ver las {cuantas} tuyas"),
            Self::De(ia) => t!("Ver las {cuantas} de {}", ia.nombre()),
            Self::Agentes => t!("Ver los {cuantas} agentes"),
            Self::Carpetas => t!("Ver las {cuantas} carpetas"),
            Self::Archivos => t!("Ver los {cuantas} archivos sueltos"),
            Self::Ias | Self::DeLup => t!("Ver las {cuantas}"),
        }
    }
}

/// Las órdenes de Lup: tres dan a elegir y las demás hacen algo.
#[derive(Clone, Copy)]
enum DeLup {
    Ia,
    Modelo,
    Modo,
    Encierra,
    Suelta,
    /// Dejarle un encargo e irse: se escribe detrás.
    MeVoy,
    Manda(Mando),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mando {
    Hilo,
    Terminal,
    Cambios,
    Memoria,
    Foco,
    /// Explicar, apuntes, chuleta y repaso, en Mr. Lup.
    Clase,
}

struct Ficha {
    icono: IconName,
    nombre: &'static str,
    otros: &'static [&'static str],
    detalle: &'static str,
    tecla: &'static str,
}

/// Cómo se llaman en inglés, y cómo en español. Valen las dos.
const EN_LOS_DOS: [(&str, &str); 10] = [
    ("ai", "ia"),
    ("model", "modelo"),
    ("mode", "modo"),
    ("freeze", encierro::ENCIERRA.0),
    ("unfreeze", encierro::SUELTA.0),
    ("new", "hilo"),
    ("changes", "cambios"),
    ("memory", "memoria"),
    ("focus", "foco"),
    ("class", "clase"),
];

impl DeLup {
    const TODAS: [Self; 12] = [
        Self::Ia,
        Self::Modelo,
        Self::Modo,
        Self::Encierra,
        Self::Suelta,
        Self::MeVoy,
        Self::Manda(Mando::Hilo),
        Self::Manda(Mando::Terminal),
        Self::Manda(Mando::Cambios),
        Self::Manda(Mando::Memoria),
        Self::Manda(Mando::Foco),
        Self::Manda(Mando::Clase),
    ];

    fn ficha(self) -> Ficha {
        let (icono, nombre, otros, detalle, tecla): (_, _, &[&str], _, _) = match self {
            Self::Ia => (IconName::MessageCircle, "ia", &["agente", "agentes"], t!("Con quién hablas"), ""),
            Self::Modelo => {
                (IconName::Cpu, "modelo", &["effort", "esfuerzo"], t!("Con qué modelo contesta y cuánto piensa"), "")
            }
            Self::Modo => (IconName::Hand, "modo", &["mode", "permisos"], t!("Cuánta mano le das"), ""),
            Self::Encierra => {
                let (nombre, otros) = encierro::ENCIERRA;
                (IconName::FolderOpen, nombre, otros, t!("Que solo cambie archivos de una carpeta"), "")
            }
            Self::Suelta => {
                let (nombre, otros) = encierro::SUELTA;
                (IconName::Folder, nombre, otros, t!("Que pueda cambiar todo el proyecto"), "")
            }
            Self::MeVoy => {
                let otros = &["irse", "objetivo", "goal", "encargo"];
                (IconName::Footprints, "away", otros, t!("Te vas y sigue sola hasta cumplir lo que escribas"), "")
            }
            Self::Manda(Mando::Hilo) => {
                (IconName::SquarePen, "hilo", &["nuevo", "new"], t!("Empieza otra conversación"), t!("Ctrl N"))
            }
            Self::Manda(Mando::Terminal) => {
                let otros = &["consola", "powershell"];
                (IconName::SquareTerminal, "terminal", otros, t!("Abre un terminal en esta carpeta"), t!("Ctrl Mayús T"))
            }
            Self::Manda(Mando::Cambios) => {
                let otros = &["diff", "git"];
                (IconName::GitCompareArrows, "cambios", otros, t!("Lo que ha cambiado en la carpeta"), t!("Ctrl Mayús G"))
            }
            Self::Manda(Mando::Memoria) => {
                (IconName::Brain, "memoria", &["recordar", "notas"], t!("Lo que saben todos los chats de este proyecto"), "")
            }
            Self::Manda(Mando::Foco) => {
                let otros = &["focus", "zen", "solo"];
                (IconName::Minimize2, "foco", otros, t!("Solo este chat, sin nada alrededor"), "Alt C")
            }
            Self::Manda(Mando::Clase) => {
                let otros = &["explicar", "chuleta", "apuntes", "repaso"];
                (IconName::GraduationCap, "clase", otros, t!("Explicar una orden, apuntes, chuleta y repaso"), t!("Ctrl Mayús A"))
            }
        };
        Ficha { icono, nombre, otros, detalle, tecla }
    }
}

impl Ficha {
    /// Su nombre en el otro idioma.
    fn el_otro(&self) -> Option<&'static str> {
        EN_LOS_DOS.iter().find_map(|(ingles, suyo)| match self.nombre {
            uno if uno == *suyo => Some(*ingles),
            uno if uno == *ingles => Some(*suyo),
            _ => None,
        })
    }
}

/// Algo que se puede elegir, antes de decidir si sale y cómo.
#[derive(Clone, Copy)]
enum Candidata<'a> {
    Ia(Ia, bool),
    /// Otra que no es la de esta conversación.
    Otra(Ia),
    Modelo(&'a Modelo),
    Modo(&'static Modo),
    Orden(&'a OrdenDeIa),
    DeLup(DeLup),
    Agente(&'a Agente),
    /// Un archivo o, si acaba en «/», una carpeta. Y cuánto de su ruta es la carpeta en la que ya se está.
    Ruta(&'a str, usize),
}

/// Lo que sale para lo que se está escribiendo. `abierto` es el grupo que se ha pedido ver entero.
pub fn lista(escrito: &AMedias, hay: &Hay, abierto: Option<Clase>) -> Vec<Grupo> {
    match &escrito.que {
        Que::Orden(pide) if pide.is_empty() => hay.por_grupos(hay.ordenes_por_grupos(), abierto),
        Que::Orden(pide) => junto("", hay.busca_ordenes(pide)),
        Que::Detras { orden, pide } => hay.detras_de(orden, pide),
        Que::Nombre(pide) if pide.is_empty() => {
            hay.por_grupos(hay.nombres_por_grupos(escrito.trozo.start == 0), abierto)
        }
        Que::Nombre(pide) => hay.busca_nombres(pide),
    }
}

/// Cuál sale elegida al abrirse. Si lo escrito no señala ninguna, la que deja las cosas como están: el modo que
/// ya hay puesto o, entre las IA, la primera que no se quite.
pub fn de_entrada(grupos: &[Grupo]) -> usize {
    let cosas = || grupos.iter().flat_map(|grupo| &grupo.cosas);
    if cosas().next().is_some_and(|primera| !primera.ve.letras.is_empty()) {
        return 0;
    }
    let es_ia = |cosa: &Cosa| matches!(cosa.hace, Hace::Elige(Elegido::Ia(_)));
    let puesta = |cosa: &Cosa| cosa.ve.marcado == Some(true);
    let sigue_igual = cosas().position(|cosa| puesta(cosa) && !es_ia(cosa));
    sigue_igual.or_else(|| cosas().position(|cosa| !puesta(cosa))).unwrap_or(0)
}

/// Lo que pide una orden que se acaba de poner, mientras no se le escriba nada detrás.
pub fn lo_que_pide(que: &Que, ordenes: &[OrdenDeIa]) -> Option<String> {
    let Que::Detras { orden, pide } = que else { return None };
    let suya = ordenes.iter().find(|una| pide.is_empty() && una.nombre == *orden)?;
    Some(en_una_linea(&suya.pide)).filter(|pide| !pide.is_empty())
}

/// Las que casan, en un grupo solo y con las mejores delante.
fn junto(nombre: &str, mut casan: Vec<(i32, Cosa)>) -> Vec<Grupo> {
    casan.sort_by_key(|(puntos, _)| Reverse(*puntos));
    let cosas: Vec<Cosa> = casan.into_iter().take(TODAS).map(|(_, cosa)| cosa).collect();
    if cosas.is_empty() { vec![] } else { vec![Grupo { nombre: nombre.into(), cosas, sobran: 0 }] }
}

impl<'a> Hay<'a> {
    fn ordenes(&self) -> &'a [OrdenDeIa] {
        self.ordenes.map_or(&[], |(_, ordenes)| ordenes)
    }

    fn ordenes_de(&self, quien: DeQuien) -> impl Iterator<Item = &'a OrdenDeIa> {
        self.ordenes().iter().filter(move |una| una.de == quien)
    }

    /// Las de Lup que aquí sirven de algo. Si la IA tiene una que se llama igual, manda la suya.
    fn de_lup(&self) -> impl Iterator<Item = DeLup> {
        let Contexto { modelo, modos, otras, encierro, .. } = self.contexto;
        DeLup::TODAS
            .into_iter()
            .filter(move |una| match una {
                // En una conversación hace falta que haya otra con la que seguir.
                DeLup::Ia => otras.as_ref().is_none_or(|otras| !otras.is_empty()),
                DeLup::Modelo => modelo.is_some(),
                DeLup::Modo => !modos.is_empty(),
                DeLup::Encierra => encierro.is_some(),
                DeLup::Suelta => encierro.as_ref().is_some_and(|carpeta| !carpeta.is_empty()),
                // Al empezar ya se está en un hilo nuevo, y no hay chat que ver a solas.
                DeLup::Manda(Mando::Hilo | Mando::Foco) => otras.is_some(),
                DeLup::Manda(Mando::Clase) => crate::edicion::es_mr(),
                DeLup::Manda(_) | DeLup::MeVoy => true,
            })
            .filter(|una| !self.ordenes().iter().any(|suya| suya.nombre == una.ficha().nombre))
    }

    /// Con el nombre que le toca: en inglés, el suyo, si no lo tiene ya una orden de la IA o de la persona.
    fn ficha(&self, una: DeLup) -> Ficha {
        let ficha = una.ficha();
        let libre = |nombre: &&str| !self.ordenes().iter().any(|suya| suya.nombre == *nombre);
        match ficha.el_otro().filter(libre) {
            Some(ingles) if en_ingles() => Ficha { nombre: ingles, ..ficha },
            _ => ficha,
        }
    }

    /// Delante, las de Lup: son las que hacen falta en cualquier proyecto. Las de cada persona suelen ser muchas y
    /// se buscan por su nombre.
    fn ordenes_por_grupos(&self) -> Vec<(Clase, Vec<Candidata<'a>>)> {
        let de = |quien: DeQuien| self.ordenes_de(quien).map(Candidata::Orden).collect();
        let suyas = self.ordenes.map(|(ia, _)| (Clase::De(ia), de(DeQuien::Ia)));
        [
            (Clase::DeLup, self.de_lup().map(Candidata::DeLup).collect()),
            (Clase::DelProyecto, de(DeQuien::Proyecto)),
        ]
        .into_iter()
        .chain(suyas)
        .chain([(Clase::Tuyas, de(DeQuien::Tuya))])
        .collect()
    }

    /// Todo lo que se encuentra con «/», con su nombre y los otros que tenga. A igualdad, gana lo de delante.
    fn de_la_barra(&self) -> Vec<(Candidata<'a>, &'a str, Vec<&'a str>)> {
        let Contexto { ias, otras, modos, modelo, .. } = self.contexto;
        let de_lup = self.de_lup().map(|una| {
            let ficha = self.ficha(una);
            (Candidata::DeLup(una), ficha.nombre, ficha.otros.iter().copied().chain(ficha.el_otro()).collect())
        });
        let modos = modos.iter().map(|modo| (Candidata::Modo(modo), di(modo.1), vec![]));
        // Los de antes están en su lista, y «default» es el de siempre con otro nombre.
        let va_con = |cual: &Modelo| modelo.as_ref().is_some_and(|(_, nombre)| *nombre == cual.nombre);
        let modelos = self.modelos.iter().filter(|uno| uno.valor != "default" && (!uno.antiguo || va_con(uno)));
        let modelos = modelos.map(|uno| (Candidata::Modelo(uno), uno.nombre.as_str(), vec![]));
        // La que ya está no sale: un Intro la quitaría.
        let nuevas = ias.iter().filter(|(_, elegida)| !elegida).map(|(ia, _)| (Candidata::Ia(*ia, false), *ia));
        let otras = otras.iter().flatten().map(|ia| (Candidata::Otra(*ia), *ia));
        let ias = nuevas.chain(otras).map(|(una, ia)| (una, ia.nombre(), vec![]));
        let ordenes = [DeQuien::Proyecto, DeQuien::Ia, DeQuien::Tuya].into_iter().flat_map(|de| self.ordenes_de(de));
        let ordenes = ordenes.map(|una| {
            (Candidata::Orden(una), una.nombre.as_str(), una.otros.iter().map(String::as_str).collect())
        });
        de_lup.chain(modos).chain(modelos).chain(ias).chain(ordenes).collect()
    }

    fn nombres_por_grupos(&self, al_principio: bool) -> Vec<(Clase, Vec<Candidata<'a>>)> {
        let ias = (Clase::Ias, self.contexto.ias.iter().map(|(ia, elegida)| Candidata::Ia(*ia, *elegida)).collect());
        let rutas = self.indice.dentro("").map(|ruta| Candidata::Ruta(ruta, 0));
        let (carpetas, sueltos) = rutas.partition(Candidata::es_carpeta);
        let mut grupos = vec![
            (Clase::Agentes, self.agentes.iter().map(Candidata::Agente).collect()),
            (Clase::Carpetas, carpetas),
            (Clase::Archivos, sueltos),
        ];
        // En mitad de una frase lo normal es nombrar un archivo.
        grupos.insert(if al_principio { 0 } else { grupos.len() }, ias);
        grupos
    }

    fn por_grupos(&self, grupos: Vec<(Clase, Vec<Candidata>)>, abierto: Option<Clase>) -> Vec<Grupo> {
        grupos
            .into_iter()
            .filter(|(clase, todas)| !todas.is_empty() && abierto.is_none_or(|abierto| abierto == *clase))
            .map(|(clase, todas)| {
                let cuantas = todas.len();
                let salen = match abierto {
                    // Las de Lup se ven siempre todas.
                    None if cuantas > POCAS && clase != Clase::DeLup => POCAS - 1,
                    _ => TODAS,
                };
                let mut cosas: Vec<Cosa> =
                    todas.iter().take(salen).map(|una| self.cosa(una, Encaje::default())).collect();
                let sobran = cuantas - cosas.len();
                if abierto.is_none() && sobran > 0 {
                    cosas.push(ver_el_resto(clase, cuantas));
                    return Grupo { nombre: clase.nombre(), cosas, sobran: 0 };
                }
                Grupo { nombre: clase.nombre(), cosas, sobran }
            })
            .collect()
    }

    fn busca_ordenes(&self, pide: &str) -> Vec<(i32, Cosa)> {
        let todas = self.de_la_barra();
        let por_su_nombre = todas.iter().filter_map(|(una, nombre, otros)| {
            let (encaje, mote) = se_llama(pide, nombre, otros)?;
            Some((encaje.puntos, self.buscada(una, encaje, mote)))
        });
        let casan: Vec<_> = por_su_nombre.collect();
        if !casan.is_empty() {
            return casan;
        }
        let por_lo_que_explica = todas.iter().filter_map(|(una, ..)| {
            let cosa = self.buscada(una, Encaje::default(), "");
            let explica = if let Candidata::Orden(orden) = una { &orden.detalle } else { cosa.ve.detalle.as_ref() };
            lo_explica(pide, explica).then_some((0, cosa))
        });
        por_lo_que_explica.collect()
    }

    /// Buscando salen mezcladas: a la derecha se dice qué es cada una, o el otro nombre por el que ha salido.
    fn buscada(&self, una: &Candidata, encaje: Encaje, mote: &str) -> Cosa {
        let mut cosa = self.cosa(una, encaje);
        match una {
            Candidata::Ia(..) | Candidata::Otra(_) => cosa.ve.valor = "IA".into(),
            Candidata::Modelo(_) => cosa.ve.valor = t!("Modelo").into(),
            Candidata::Modo(_) => cosa.ve.valor = t!("Modo").into(),
            Candidata::Orden(_) if !mote.is_empty() => cosa.ve.valor = format!("/{mote}").into(),
            _ => {}
        }
        cosa
    }

    /// Lo que dan a elegir las de Lup que dan a elegir.
    fn detras_de(&self, orden: &str, pide: &str) -> Vec<Grupo> {
        let pide = pide.trim();
        if encierro::es(orden) && self.contexto.encierro.is_some() {
            return self.carpetas(pide);
        }
        let se_llama = |una: &DeLup| {
            let ficha = self.ficha(*una);
            ficha.nombre == orden || una.ficha().nombre == orden
        };
        let Some(suya) = self.de_lup().find(se_llama) else { return vec![] };
        let (entre, abre): (_, fn(String) -> Elegido) = match suya {
            DeLup::Ia => (t!("las IA"), Elegido::Ias),
            DeLup::Modelo => (t!("los modelos"), Elegido::Modelos),
            DeLup::Modo => return self.modos(pide),
            DeLup::Encierra | DeLup::Suelta | DeLup::MeVoy | DeLup::Manda(_) => return vec![],
        };
        let mut cosa = self.cosa(&Candidata::DeLup(suya), Encaje::default());
        if !pide.is_empty() {
            cosa.ve.detalle = t!("Busca «{pide}» entre {entre}").into();
            cosa.hace = Hace::Elige(abre(pide.into()));
        }
        junto("", vec![(0, cosa)])
    }

    /// Las carpetas en las que se le puede encerrar.
    fn carpetas(&self, pide: &str) -> Vec<Grupo> {
        let salen = encierro::carpetas(self.indice, pide).into_iter().map(|ruta| {
            let encaje = if pide.is_empty() { Encaje::default() } else { encaja_ruta(pide, ruta) };
            (0, encierro::elige(self.cosa(&Candidata::Ruta(ruta, 0), encaje), ruta))
        });
        junto(t!("En qué carpeta"), salen.collect())
    }

    fn modos(&self, pide: &str) -> Vec<Grupo> {
        const NOMBRE: &str = "Cuánta mano le das";
        let con = |modo, encaje: Encaje| (encaje.puntos, self.cosa(&Candidata::Modo(modo), encaje));
        let modos = self.contexto.modos.iter();
        let casan = modos.clone().filter(|_| !pide.is_empty()).filter_map(|modo| Some(con(modo, encaja(pide, di(modo.1))?)));
        let casan = junto(di(NOMBRE), casan.collect());
        if !casan.is_empty() {
            return casan;
        }
        // Sin escribir nada, o si no hay ninguno que se llame así, se ven todos: esto no es para mandarlo.
        junto(di(NOMBRE), modos.map(|modo| con(modo, Encaje::default())).collect())
    }

    fn busca_nombres(&self, pide: &str) -> Vec<Grupo> {
        if let Some(ultima) = pide.rfind('/')
            && let Some(carpeta) = self.indice.carpeta(&pide[..=ultima])
        {
            return self.dentro_de(carpeta, &pide[ultima + 1..]);
        }
        /// Los agentes y las IA son pocos: el que empieza así va delante, que entre miles de archivos no se vería.
        const DELANTE: i32 = 1_000_000;
        let puntos = |encaje: &Encaje| match encaje.letras[..] {
            [Range { start: 0, .. }] => encaje.puntos + DELANTE,
            _ => encaje.puntos,
        };
        let ias = self.contexto.ias.iter().filter_map(|(ia, elegida)| {
            let encaje = encaja(pide, ia.nombre())?;
            // La que ya está se quitaría: detrás de todo, para que no se la lleve un Intro.
            let puntos = if *elegida { i32::MIN } else { puntos(&encaje) };
            Some((puntos, self.cosa(&Candidata::Ia(*ia, *elegida), encaje)))
        });
        let agentes = self.agentes.iter().filter_map(|agente| {
            // Puede que ya lleve escrito lo que se le pone delante.
            let encaje = encaja(pide.strip_prefix(AGENTE).unwrap_or(pide), &agente.nombre)?;
            Some((puntos(&encaje), self.cosa(&Candidata::Agente(agente), encaje)))
        });
        junto("", ias.chain(agentes).chain(self.busca_rutas(pide, "")).collect())
    }

    fn busca_rutas(&self, pide: &str, carpeta: &str) -> impl Iterator<Item = (i32, Cosa)> {
        self.indice.busca(pide, carpeta, TODAS).into_iter().map(move |ruta| {
            let encaje = encaja_ruta(pide, &ruta[carpeta.len()..]);
            (encaje.puntos, self.cosa(&Candidata::Ruta(ruta, carpeta.len()), encaje))
        })
    }

    fn dentro_de(&self, carpeta: &str, pide: &str) -> Vec<Grupo> {
        let nombre = t!("En {}", carpeta.trim_end_matches('/'));
        if !pide.is_empty() {
            return junto(&nombre, self.busca_rutas(pide, carpeta).collect());
        }
        // Va delante para que un Intro, después de elegirla, mande el mensaje y no ponga su primer archivo.
        let entera = Cosa {
            ve: renglon(IconName::FolderOpen, t!("Toda la carpeta"), ""),
            hace: Hace::Escribe { texto: nombrado(carpeta), acabado: true },
        };
        let todas: Vec<&str> = self.indice.dentro(carpeta).collect();
        let salen = todas.iter().take(TODAS - 1).map(|ruta| Candidata::Ruta(ruta, carpeta.len()));
        let salen = salen.map(|una| self.cosa(&una, Encaje::default()));
        let cosas: Vec<Cosa> = std::iter::once(entera).chain(salen).collect();
        vec![Grupo { nombre, sobran: todas.len() + 1 - cosas.len(), cosas }]
    }

    /// Cómo se ve y qué hace.
    fn cosa(&self, una: &Candidata, encaje: Encaje) -> Cosa {
        let (ve, hace) = match *una {
            Candidata::Ia(ia, elegida) => {
                let ve = renglon(IconName::MessageCircle, ia.nombre(), if elegida { t!("Quitarla") } else { t!("Añadirla") });
                (Renglon { marcado: Some(elegida), ..ve }, Hace::Elige(Elegido::Ia(ia)))
            }
            Candidata::Otra(ia) => {
                let ve = renglon(IconName::Columns2, ia.nombre(), t!("Sigue con ella al lado, en otro hilo"));
                (ve, Hace::Elige(Elegido::Ia(ia)))
            }
            Candidata::Modelo(modelo) => {
                let puesto = self.contexto.modelo.as_ref().is_some_and(|(_, nombre)| *nombre == modelo.nombre);
                let (icono, para_que) = para_que(&modelo.detalle);
                let ve = Renglon { marcado: Some(puesto), ..renglon(icono, &modelo.nombre, para_que) };
                (ve, Hace::Elige(Elegido::Modelo(modelo.valor.clone())))
            }
            Candidata::Modo((valor, nombre, detalle, icono)) => {
                let puesto = self.contexto.modo == *valor;
                let ve = Renglon { marcado: Some(puesto), ..renglon(*icono, di(nombre), di(detalle)) };
                (ve, Hace::Elige(Elegido::Modo(valor)))
            }
            Candidata::Orden(orden) => {
                let detalle = o_si_no(&orden.detalle, de_quien_es(orden.de));
                (renglon(IconName::SquareSlash, &orden.nombre, detalle), escribe(format!("/{}", orden.nombre)))
            }
            Candidata::DeLup(cual) => {
                let Ficha { icono, nombre, detalle, tecla, .. } = self.ficha(cual);
                // De las que dan a elegir se ve lo que hay puesto.
                let (valor, hace) = match cual {
                    DeLup::Ia => (self.con_quien(), Hace::Elige(Elegido::Ias(String::new()))),
                    DeLup::Modelo => (self.modelo_puesto(), Hace::Elige(Elegido::Modelos(String::new()))),
                    DeLup::Modo => {
                        (self.modo_puesto(), Hace::Escribe { texto: format!("/{nombre} "), acabado: false })
                    }
                    DeLup::Encierra => (
                        self.contexto.encierro.clone().unwrap_or_default(),
                        Hace::Escribe { texto: format!("/{nombre} "), acabado: false },
                    ),
                    DeLup::Suelta => (String::new(), Hace::Elige(Elegido::Encierra(None))),
                    DeLup::MeVoy => (String::new(), escribe(format!("/{nombre}"))),
                    DeLup::Manda(mando) => (tecla.into(), Hace::Manda(mando)),
                };
                (Renglon { valor: valor.into(), ..renglon(icono, nombre, detalle) }, hace)
            }
            Candidata::Agente(agente) => {
                let detalle = o_si_no(&agente.detalle, t!("Un agente, para encargarle algo"));
                (renglon(IconName::Bot, &agente.nombre, detalle), escribe(format!("@{}", agente.nombre)))
            }
            Candidata::Ruta(ruta, desde) => {
                let nombre = nombre_de_archivo(ruta);
                let donde = ruta[desde..].trim_end_matches('/').strip_suffix(&nombre).unwrap_or_default();
                let donde = donde.trim_end_matches('/');
                // Dentro de una carpeta, cuál es ya lo dice el nombre del grupo.
                let donde = if desde > 0 { donde } else { o_si_no(donde, t!("En la carpeta del proyecto")) };
                if una.es_carpeta() {
                    let hace = Hace::Escribe { texto: por_dentro(ruta), acabado: false };
                    (renglon(IconName::Folder, &nombre, donde), hace)
                } else {
                    (renglon(archivos::icono(ruta), &nombre, donde), escribe(nombrado(ruta)))
                }
            }
        };
        Cosa { ve: Renglon { letras: encaje.letras, ..ve }, hace }
    }

    /// «Claude», «Claude y Codex», «Claude y 2 más».
    fn con_quien(&self) -> String {
        match &self.contexto.con[..] {
            [] => String::new(),
            [una] => una.nombre().into(),
            [una, otra] => t!("{} y {}", una.nombre(), otra.nombre()),
            [una, otras @ ..] => t!("{} y {} más", una.nombre(), otras.len()),
        }
    }

    fn modelo_puesto(&self) -> String {
        let Some((ia, modelo)) = &self.contexto.modelo else { return String::new() };
        // Con varias a la vez, se dice de cuál es.
        if self.contexto.con.len() > 1 { format!("{}, {modelo}", ia.nombre()) } else { modelo.clone() }
    }

    fn modo_puesto(&self) -> String {
        di(modo_con(&self.contexto.modo).1).into()
    }
}

impl Candidata<'_> {
    fn es_carpeta(&self) -> bool {
        matches!(self, Self::Ruta(ruta, _) if ruta.ends_with('/'))
    }
}

fn o_si_no<'a>(dicho: &'a str, si_no: &'a str) -> &'a str {
    if dicho.trim().is_empty() { si_no } else { dicho }
}

/// Lo que se dice de una orden que no se explica.
fn de_quien_es(de: DeQuien) -> &'static str {
    match de {
        DeQuien::Proyecto => t!("Una orden de este proyecto"),
        DeQuien::Ia => t!("Una orden de la IA"),
        DeQuien::Tuya => t!("Una orden tuya"),
    }
}

fn escribe(texto: String) -> Hace {
    Hace::Escribe { texto, acabado: true }
}

/// Las hay que se explican en varios párrafos: aquí cabe una línea.
fn en_una_linea(texto: &str) -> String {
    let palabras: Vec<_> = texto.split_whitespace().take(40).collect();
    recorta(&palabras.join(" "), 160)
}

fn renglon(icono: IconName, nombre: &str, detalle: &str) -> Renglon {
    Renglon {
        icono,
        nombre: nombre.to_string().into(),
        letras: vec![],
        detalle: en_una_linea(detalle).into(),
        valor: "".into(),
        marcado: None,
    }
}

fn ver_el_resto(clase: Clase, cuantas: usize) -> Cosa {
    Cosa { ve: renglon(IconName::ChevronDown, "", &clase.ver(cuantas)), hace: Hace::Abre(clase) }
}

/// Por su nombre o por otro de los suyos, y entonces dice cuál.
fn se_llama<'a>(pide: &str, nombre: &str, otros: &[&'a str]) -> Option<(Encaje, &'a str)> {
    /// Llamarse así vale más que tener un mote que casa mejor.
    const MOTE: i32 = 60;
    let suyo = casi_seguido(pide, nombre).map(|encaje| (encaje, ""));
    let motes = otros.iter().filter(|otro| !otro.ends_with(&format!(":{nombre}"))).filter_map(|otro| {
        let puntos = casi_seguido(pide, otro)?.puntos - MOTE;
        Some((Encaje { puntos, letras: vec![] }, *otro))
    });
    // A igualdad de puntos se queda el último: por eso el suyo va detrás.
    motes.chain(suyo).max_by_key(|(encaje, _)| encaje.puntos)
}

/// Que las letras vayan seguidas o, en una orden, que cada trozo empiece palabra: «cr» es «code-review», pero no
/// «clear». Con letras sueltas por cualquier sitio casi todo casa con casi todo.
fn casi_seguido(pide: &str, nombre: &str) -> Option<Encaje> {
    let encaje = encaja(pide, nombre)?;
    let trozos = &encaje.letras;
    // Los nombres para leer llevan espacios, y buscando no se escriben: «opus5» es «Opus 5.6».
    let seguidas = trozos.windows(2).all(|dos| nombre[dos[0].end..dos[1].start].trim().is_empty());
    let iniciales = !nombre.contains(' ') && trozos.iter().all(|trozo| empieza_palabra(nombre, trozo.start));
    (seguidas || iniciales).then_some(encaje)
}

/// Si lo escrito empieza alguna palabra de la explicación.
fn lo_explica(pide: &str, detalle: &str) -> bool {
    let (pide, detalle) = (llano(pide), llano(detalle));
    pide.chars().count() >= 3 && detalle.match_indices(&pide).any(|(ix, _)| empieza_palabra(&detalle, ix))
}

fn empieza_palabra(texto: &str, ix: usize) -> bool {
    texto[..ix].chars().next_back().is_none_or(|antes| !antes.is_alphanumeric())
}

/// Por el nombre o, valiendo menos, por la carpeta en la que está. Se marcan las letras que se ven.
fn encaja_ruta(pide: &str, ruta: &str) -> Encaje {
    const POR_LA_CARPETA: i32 = 100;
    let ruta = ruta.trim_end_matches('/');
    let nombre = nombre_de_archivo(ruta);
    let antes = ruta.len() - nombre.len();
    let suyo = encaja(pide, &nombre);
    let entera = encaja(pide, ruta).map(|encaje| {
        let en_el_nombre = encaje.letras.into_iter().filter(|letras| letras.end > antes);
        Encaje {
            puntos: encaje.puntos - POR_LA_CARPETA,
            letras: en_el_nombre.map(|letras| letras.start.max(antes) - antes..letras.end - antes).collect(),
        }
    });
    entera.into_iter().chain(suyo).max_by_key(|encaje| encaje.puntos).unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::conversacion::modos;
    use crate::sugerencias::escrito::a_medias;

    /// Lo que hay en un proyecto de mentira.
    struct Todo {
        contexto: Contexto,
        ordenes: Vec<OrdenDeIa>,
        modelos: Vec<Modelo>,
        agentes: Vec<Agente>,
        indice: Indice,
    }

    fn orden(nombre: &str, detalle: &str, otros: &[&str], de: DeQuien) -> OrdenDeIa {
        OrdenDeIa {
            nombre: nombre.into(),
            detalle: detalle.into(),
            otros: otros.iter().map(|otro| otro.to_string()).collect(),
            pide: String::new(),
            de,
        }
    }

    impl Todo {
        fn en_un_hilo() -> Self {
            let modelo = |valor: &str, nombre: &str, antiguo| Modelo {
                valor: valor.into(),
                nombre: nombre.into(),
                detalle: "Fastest for quick answers".into(),
                esfuerzos: vec![],
                antiguo,
            };
            let agente = |nombre: &str| Agente { nombre: nombre.into(), detalle: String::new() };
            let archivos = ["src/pan.rs", "src/motor/masa.rs", "LEEME.md", "mi carpeta/x.md"];
            let mut compacta = orden("compact", "Resume lo hablado para hacer sitio", &[], DeQuien::Ia);
            compacta.pide = "<instrucciones para resumir>".into();
            Self {
                contexto: Contexto {
                    carpeta: None,
                    con: vec![Ia::Claude],
                    ias: vec![],
                    otras: Some(vec![Ia::Codex]),
                    modo: "plan".into(),
                    modos: modos(Ia::Claude),
                    modelo: Some((Ia::Claude, "Sonnet 5.6".into())),
                    encierro: None,
                },
                modelos: vec![
                    modelo("default", "Default (recommended)", false),
                    modelo("opus", "Opus 5.6", false),
                    modelo("sonnet", "Sonnet 5.6", false),
                    modelo("claude-opus-4-6", "Opus 4.6", true),
                ],
                ordenes: vec![
                    compacta,
                    orden("clear", "Empieza de cero", &["reset", "new"], DeQuien::Ia),
                    orden("code-review", "Busca fallos", &["review"], DeQuien::Ia),
                    orden("docx", "Documentos de Word", &["anthropic-skills:docx"], DeQuien::Tuya),
                    orden("hornea", "Mete el pan", &[], DeQuien::Proyecto),
                ],
                agentes: vec![agente("panadero"), agente("pastelera")],
                indice: Indice::de(&archivos.map(String::from)),
            }
        }

        fn al_empezar() -> Self {
            let mut todo = Self::en_un_hilo();
            todo.contexto.ias = vec![(Ia::Claude, true), (Ia::Codex, false)];
            todo.contexto.otras = None;
            todo
        }

        fn hay(&self) -> Hay<'_> {
            Hay {
                contexto: &self.contexto,
                ordenes: Some((Ia::Claude, &self.ordenes)),
                modelos: &self.modelos,
                agentes: &self.agentes,
                indice: &self.indice,
            }
        }

        fn sale(&self, dicho: &str, abierto: Option<Clase>) -> Vec<Grupo> {
            let escrito = a_medias(dicho, dicho.len()).expect("no se está escribiendo nada");
            lista(&escrito, &self.hay(), abierto)
        }

        /// Los nombres de lo que sale, cada grupo con el suyo delante.
        fn nombres(&self, dicho: &str) -> Vec<String> {
            self.sale(dicho, None)
                .into_iter()
                .flat_map(|grupo| {
                    let suyo = (!grupo.nombre.is_empty()).then(|| format!("{}:", grupo.nombre));
                    suyo.into_iter().chain(grupo.cosas.into_iter().map(|cosa| visto(&cosa)))
                })
                .collect()
        }

        fn primera(&self, dicho: &str) -> Cosa {
            self.sale(dicho, None).swap_remove(0).cosas.swap_remove(0)
        }
    }

    fn visto(cosa: &Cosa) -> String {
        let que = if cosa.ve.nombre.is_empty() { &cosa.ve.detalle } else { &cosa.ve.nombre };
        que.to_string()
    }

    #[test]
    fn con_solo_la_barra_salen_delante_las_de_lup_y_despues_las_demas_en_grupos() {
        let hilo = ["De Lup:", "ia", "modelo", "modo", "away", "hilo", "terminal", "cambios", "memoria", "foco", "De este proyecto:", "hornea",
            "De Claude:", "compact", "clear", "code-review", "Tuyas:", "docx"];
        assert_eq!(Todo::en_un_hilo().nombres("/"), hilo);
        // Al empezar ya se está en un hilo nuevo.
        assert_eq!(Todo::al_empezar().nombres("/")[..8], ["De Lup:", "ia", "modelo", "modo", "away", "terminal", "cambios", "memoria"]);
    }

    #[test]
    fn encerrar_da_a_elegir_carpeta_y_soltar_solo_sale_si_lo_esta() {
        let mut todo = Todo::en_un_hilo();
        assert!(todo.nombres("/encierra ").is_empty());
        todo.contexto.encierro = Some(String::new());
        assert!(!todo.nombres("/").contains(&"suelta".to_string()));
        assert_eq!(todo.nombres("/encierra "), ["En qué carpeta:", "mi carpeta", "src"]);
        // También con su nombre en inglés, y más adentro.
        assert_eq!(todo.nombres("/freeze mot"), ["En qué carpeta:", "motor"]);
        assert_eq!(todo.primera("/freeze mot").hace, Hace::Elige(Elegido::Encierra(Some("src/motor".into()))));
        todo.contexto.encierro = Some("src".into());
        assert_eq!(todo.primera("/unfreeze").hace, Hace::Elige(Elegido::Encierra(None)));
        assert_eq!(todo.primera("/encierra").ve.valor, "src");
    }

    #[test]
    fn la_barra_nunca_sale_vacia() {
        let mut todo = Todo::en_un_hilo();
        (todo.ordenes, todo.contexto.modelo, todo.contexto.modos) = (vec![], None, &[]);
        todo.contexto.otras = Some(vec![]);
        assert_eq!(todo.nombres("/"), ["De Lup:", "away", "hilo", "terminal", "cambios", "memoria", "foco"]);
    }

    #[test]
    fn si_la_ia_tiene_una_que_se_llama_igual_manda_la_suya() {
        let mut todo = Todo::en_un_hilo();
        todo.ordenes.push(OrdenDeIa { nombre: "terminal".into(), de: DeQuien::Proyecto, ..Default::default() });
        assert_eq!(todo.nombres("/terminal"), ["terminal"]);
        assert_eq!(todo.primera("/terminal").hace, escribe("/terminal".into()));
    }

    #[test]
    fn de_un_grupo_largo_salen_pocas_y_se_puede_ver_el_resto() {
        let mut todo = Todo::en_un_hilo();
        todo.agentes = (1..=7).map(|n| Agente { nombre: format!("agente-{n}"), detalle: String::new() }).collect();
        let salen = ["Agentes:", "agente-1", "agente-2", "agente-3", "agente-4", "Ver los 7 agentes"];
        assert_eq!(todo.nombres("@")[..6], salen);
        let abierto = todo.sale("@", Some(Clase::Agentes));
        assert_eq!((abierto.len(), abierto[0].cosas.len(), abierto[0].sobran), (1, 7, 0));
        // Con cinco no hace falta: «ver el resto» ocuparía lo mismo que la que falta.
        todo.agentes.truncate(5);
        assert_eq!(todo.sale("@", None)[0].cosas.len(), 5);
        todo.agentes = (1..=70).map(|n| Agente { nombre: format!("agente-{n}"), detalle: String::new() }).collect();
        let abierto = todo.sale("@", Some(Clase::Agentes));
        assert_eq!((abierto[0].cosas.len(), abierto[0].sobran), (50, 20));
    }

    #[test]
    fn una_orden_se_encuentra_por_su_nombre_por_otro_o_por_lo_que_explica() {
        let todo = Todo::en_un_hilo();
        assert_eq!(todo.nombres("/com")[0], "compact");
        assert_eq!(todo.primera("/com").ve.letras, [0..3]);
        let borra = todo.primera("/reset");
        assert_eq!((visto(&borra).as_str(), borra.ve.valor.as_ref()), ("clear", "/reset"));
        // Llamarse así vale más que el mote, y el mismo nombre con apellido no es un mote.
        assert_eq!(todo.primera("/review").ve.valor, "");
        assert_eq!(todo.primera("/docx").ve.valor, "");
        assert_eq!(todo.nombres("/fallos"), ["code-review"]);
        assert_eq!(todo.nombres("/sitio"), ["compact"]);
        assert!(todo.nombres("/allos").is_empty(), "eso no empieza ninguna palabra");
        assert_eq!(todo.nombres("/git"), ["cambios"]);
    }

    #[test]
    fn las_letras_sueltas_solo_valen_si_empiezan_palabra() {
        let mut todo = Todo::en_un_hilo();
        todo.modelos.clear();
        todo.ordenes.push(orden("output-style", "Su manera de contestar", &[], DeQuien::Ia));
        assert_eq!(todo.nombres("/cr"), ["code-review"]);
        assert_eq!(todo.nombres("/style"), ["output-style"]);
        assert!(todo.nombres("/opus").is_empty(), "tiene esas letras, pero nadie la busca así");
    }

    #[test]
    fn lo_que_explican_solo_cuenta_si_nada_se_llama_asi() {
        let mut todo = Todo::en_un_hilo();
        assert_eq!(todo.nombres("/pan"), ["hornea"]);
        todo.ordenes.push(orden("pan-de-molde", "", &[], DeQuien::Tuya));
        assert_eq!(todo.nombres("/pan"), ["pan-de-molde"]);
    }

    #[test]
    fn una_ia_un_modelo_o_un_modo_se_eligen_escribiendo_su_nombre() {
        let todo = Todo::en_un_hilo();
        let sale = |todo: &Todo, dicho: &str| {
            let cosa = todo.primera(dicho);
            (visto(&cosa), cosa.ve.valor.to_string(), cosa.hace)
        };
        let elige = |nombre: &str, que: &str, elegido| (nombre.into(), que.into(), Hace::Elige(elegido));
        assert_eq!(sale(&todo, "/opus"), elige("Opus 5.6", "Modelo", Elegido::Modelo("opus".into())));
        assert_eq!(sale(&todo, "/planea"), elige("Solo planea", "Modo", Elegido::Modo("plan")));
        assert_eq!(sale(&todo, "/codex"), elige("Codex", "IA", Elegido::Ia(Ia::Codex)));
        let marcados = ["/sonnet", "/opus", "/planea", "/codex"].map(|dicho| todo.primera(dicho).ve.marcado);
        assert_eq!(marcados, [Some(true), Some(false), Some(true), None]);
        // Los de antes están en su lista, buscándolos allí, y «default» es el de siempre con otro nombre.
        assert_eq!(["/opus", "/opus5"].map(|dicho| todo.nombres(dicho)), [["Opus 5.6"], ["Opus 5.6"]]);
        assert!(todo.nombres("/default").is_empty());
        // Al empezar se añade. La que ya está no sale: un Intro la quitaría.
        let todo = Todo::al_empezar();
        assert_eq!(todo.primera("/codex").ve.detalle, "Añadirla");
        assert!(todo.nombres("/claude").is_empty());
    }

    #[test]
    fn las_de_lup_dicen_su_tecla_o_lo_que_hay_puesto() {
        let mut todo = Todo::en_un_hilo();
        let valores = |todo: &Todo| ["/hilo", "/ia", "/modelo", "/modo"].map(|dicho| todo.primera(dicho).ve.valor);
        assert_eq!(valores(&todo), ["Ctrl N", "Claude", "Sonnet 5.6", "Solo planea"]);
        // Con varias a la vez, el modelo es de una.
        todo.contexto.con.push(Ia::Codex);
        assert_eq!(valores(&todo)[1..3], ["Claude y Codex", "Claude, Sonnet 5.6"]);
        todo.contexto.con.push(Ia::Gemini);
        assert_eq!(valores(&todo)[1], "Claude y 2 más");
        assert_eq!(todo.primera("/hilo").hace, Hace::Manda(Mando::Hilo));
        assert_eq!(todo.primera("/modo").hace, Hace::Escribe { texto: "/modo ".into(), acabado: false });
        // En gris se enseña cómo sigue, aunque al ponerla no quede nada escrito.
        assert_eq!(todo.primera("/hi").entera().as_deref(), Some("/hilo"));
        assert_eq!(todo.primera("/mod").entera().as_deref(), Some("/modo "));
        assert_eq!(todo.primera("/model").entera().as_deref(), Some("/modelo"));
        assert_eq!(todo.primera("/modo plan").entera(), None);
    }

    #[test]
    fn el_modo_se_elige_en_la_misma_lista() {
        let todo = Todo::en_un_hilo();
        let modos = todo.sale("/modo ", None);
        // Con Claude son cinco: también la de mirar si hay riesgo.
        assert_eq!((modos[0].cosas.len(), modos[0].cosas[3].ve.marcado), (5, Some(true)));
        assert_eq!(todo.primera("/modo planea").hace, Hace::Elige(Elegido::Modo("plan")));
        // Si no casa ninguno se ven todos.
        assert_eq!(todo.nombres("/modo zzz"), todo.nombres("/modo "));
        assert!(todo.nombres("/compact ").is_empty());
    }

    #[test]
    fn el_modelo_abre_la_lista_de_su_boton_con_lo_que_se_lleve_escrito() {
        let mut todo = Todo::en_un_hilo();
        let abre = |pide: &str| Hace::Elige(Elegido::Modelos(pide.into()));
        for dicho in ["/modelo", "/model", "/effort", "/esfuerzo", "/piensa", "/modelo "] {
            assert_eq!(todo.primera(dicho).hace, abre(""), "{dicho}");
        }
        let buscado = todo.primera("/modelo  haiku ");
        assert_eq!((buscado.ve.detalle.as_ref(), &buscado.hace), ("Busca «haiku» entre los modelos", &abre("haiku")));
        // Si la IA tiene una suya que se llama igual, lo de detrás es para ella.
        todo.ordenes.push(OrdenDeIa { nombre: "modelo".into(), de: DeQuien::Proyecto, ..Default::default() });
        assert!(todo.nombres("/modelo haiku").is_empty());
    }

    #[test]
    fn las_ia_tambien_abren_su_lista() {
        let abre = |pide: &str| Hace::Elige(Elegido::Ias(pide.into()));
        for todo in [Todo::en_un_hilo(), Todo::al_empezar()] {
            for dicho in ["/ia", "/agente", "/agentes", "/ia "] {
                assert_eq!(todo.primera(dicho).hace, abre(""), "{dicho}");
            }
            let buscada = todo.primera("/ia cod");
            assert_eq!((buscada.ve.detalle.as_ref(), &buscada.hace), ("Busca «cod» entre las IA", &abre("cod")));
        }
        // En una conversación, si no hay otra en el ordenador, no hay con quién seguir. Al empezar se pueden instalar.
        let mut todo = Todo::en_un_hilo();
        todo.contexto.otras = Some(vec![]);
        assert!(!todo.nombres("/").contains(&"ia".to_string()));
        let mut todo = Todo::al_empezar();
        todo.contexto.ias.clear();
        assert_eq!(todo.nombres("/")[1], "ia");
    }

    #[test]
    fn una_orden_recien_puesta_dice_lo_que_pide() {
        let mut todo = Todo::en_un_hilo();
        // Lo escribe quien hizo la orden, y puede ocupar varias líneas.
        todo.ordenes[4].pide = "<qué pan>\n  <cuántos>\n".into();
        let pide = |dicho: &str| lo_que_pide(&a_medias(dicho, dicho.len()).unwrap().que, &todo.ordenes);
        assert_eq!(pide("/compact ").as_deref(), Some("<instrucciones para resumir>"));
        assert_eq!(pide("/hornea ").as_deref(), Some("<qué pan> <cuántos>"));
        assert_eq!(pide("/compact lo de hoy"), None);
        assert_eq!(pide("/compact"), None);
        assert_eq!(pide("/clear "), None);
    }

    #[test]
    fn con_solo_la_arroba_salen_agentes_carpetas_y_archivos() {
        let todas = ["Agentes:", "panadero", "pastelera", "Carpetas:", "mi carpeta", "src", "Archivos:", "LEEME.md"];
        assert_eq!(Todo::en_un_hilo().nombres("@"), todas);
        let todo = Todo::al_empezar();
        assert_eq!(todo.nombres("@")[..4], ["Con quién:", "Claude", "Codex", "Agentes:"]);
        // A mitad de una frase lo normal es nombrar un archivo.
        assert_eq!(todo.nombres("mira @")[..8], todas);
        assert_eq!(todo.nombres("mira @")[8..], ["Con quién:", "Claude", "Codex"]);
    }

    #[test]
    fn en_cuanto_se_escribe_sale_lo_que_mejor_casa_de_todo() {
        let todo = Todo::al_empezar();
        assert_eq!(todo.nombres("@rs"), ["pan.rs", "masa.rs"]);
        assert_eq!(todo.nombres("@cod"), ["Codex"]);
        assert_eq!(todo.nombres("@agent-pan"), ["panadero"]);
        assert_eq!(todo.primera("@agent-pan").ve.letras, [0..3]);
        assert_eq!(todo.nombres("@motor/ma"), ["masa.rs"]);
        assert!(todo.nombres("@zzz").is_empty());
    }

    #[test]
    fn el_agente_o_la_ia_que_empieza_asi_va_delante_de_los_archivos() {
        let mut todo = Todo::al_empezar();
        assert_eq!(todo.nombres("@pan"), ["panadero", "pan.rs"]);
        // Si solo lleva esas letras por en medio, cuenta como uno más.
        assert_eq!(todo.nombres("@era").last().unwrap(), "pastelera");
        todo.indice = Indice::de(&["cod.js", "a/code.js", "b/codo.js"].map(String::from));
        assert_eq!(todo.nombres("@cod"), ["Codex", "cod.js", "code.js", "codo.js"]);
    }

    #[test]
    fn la_que_sale_elegida_no_quita_ni_cambia_nada() {
        let elegida = |todo: &Todo, dicho: &str| {
            let grupos = todo.sale(dicho, None);
            visto(grupos.iter().flat_map(|grupo| &grupo.cosas).nth(de_entrada(&grupos)).unwrap())
        };
        let mut todo = Todo::al_empezar();
        // Claude ya está: lo primero es añadir otra y, si no hay más, lo siguiente de la lista.
        assert_eq!(elegida(&todo, "@"), "Codex");
        todo.contexto.ias.pop();
        assert_eq!(elegida(&todo, "@"), "panadero");
        // Buscándola por su nombre, detrás de lo demás.
        todo.agentes.push(Agente { nombre: "claude-de-pruebas".into(), detalle: String::new() });
        assert_eq!(todo.nombres("@claude"), ["claude-de-pruebas", "Claude"]);
        // El modo empieza en el que hay puesto, hasta que se escribe otro.
        let todo = Todo::en_un_hilo();
        assert_eq!(["/modo ", "/modo zzz"].map(|dicho| elegida(&todo, dicho)), ["Solo planea", "Solo planea"]);
        assert_eq!(elegida(&todo, "/modo pregunta"), "Pregunta antes");
        assert_eq!(elegida(&todo, "/"), "ia");
    }

    #[test]
    fn cada_cosa_se_pone_como_la_entiende_la_ia() {
        let todo = Todo::al_empezar();
        assert_eq!(todo.primera("@panad").hace, escribe("@panadero".into()));
        assert_eq!(todo.primera("@leeme").hace, escribe("@LEEME.md".into()));
        assert_eq!(todo.primera("@x.md").hace, escribe("@\"mi carpeta/x.md\"".into()));
        assert_eq!(todo.primera("@src").hace, Hace::Escribe { texto: "@src/".into(), acabado: false });
        assert_eq!(todo.primera("@\"mi c").hace, Hace::Escribe { texto: "@\"mi carpeta/".into(), acabado: false });
        assert_eq!(todo.primera("@codex").hace, Hace::Elige(Elegido::Ia(Ia::Codex)));
        assert_eq!((todo.primera("@codex").ve.marcado, todo.primera("@claude").ve.marcado), (Some(false), Some(true)));
    }

    #[test]
    fn dentro_de_una_carpeta_se_ve_lo_que_lleva_y_ella_entera() {
        let todo = Todo::en_un_hilo();
        assert_eq!(todo.nombres("@src/"), ["En src:", "Toda la carpeta", "motor", "pan.rs"]);
        assert_eq!(todo.primera("@src/").hace, escribe("@src/".into()));
        assert_eq!(todo.nombres("@src/ma"), ["En src:", "masa.rs"]);
        assert_eq!(todo.primera("@src/ma").ve.detalle, "motor");
        assert_eq!(todo.primera("@\"mi carpeta/").hace, escribe("@\"mi carpeta/\"".into()));
    }

    #[test]
    fn se_marcan_las_letras_que_se_ven() {
        let casa = |pide: &str, ruta: &str| {
            let encaje = encaja_ruta(pide, ruta);
            let nombre = nombre_de_archivo(ruta);
            encaje.letras.into_iter().map(|letras| nombre[letras].to_string()).collect::<Vec<_>>()
        };
        assert_eq!(casa("masa", "src/motor/masa.rs"), ["masa"]);
        assert_eq!(casa("motor/ma", "src/motor/masa.rs"), ["ma"]);
        assert_eq!(casa("moto", "src/motor/"), ["moto"]);
        assert!(casa("motor", "src/motor/pan.rs").is_empty());
    }

    /// Aquí va sin optimizar, unas diez veces más lento que el programa de verdad: solo avisa si se dispara.
    /// Con `-- --nocapture` dice cuánto tarda cada una.
    #[test]
    fn con_cincuenta_mil_archivos_no_se_nota() {
        use std::time::{Duration, Instant};
        let carpetas = ["componentes", "servicios", "pantallas", "utilidades", "recursos/iconos", "pruebas/fotos"];
        let archivo = |n| {
            let (modulo, carpeta) = (n % 700, carpetas[n % carpetas.len()]);
            format!("paquetes/modulo-{modulo}/{carpeta}/archivo_de_prueba_{n}.tsx")
        };
        let mut todo = Todo::al_empezar();
        let empieza = Instant::now();
        todo.indice = Indice::de(&(0..50_000).map(archivo).collect::<Vec<_>>());
        println!("prepararlos, por detrás: {:?}", empieza.elapsed());
        let dichos = "@ @a @archivo @prueba_49 @servicios/arc @mdlprb @zzz @paquetes/ @paquetes/p";
        for dicho in dichos.split(' ') {
            let empieza = Instant::now();
            todo.sale(dicho, None);
            let tarda = empieza.elapsed();
            println!("{dicho}: {tarda:?}");
            assert!(tarda < Duration::from_millis(400), "{dicho}: {tarda:?}");
        }
    }

    #[test]
    fn de_todo_se_dice_que_es_aunque_no_venga_explicado() {
        let mut todo = Todo::en_un_hilo();
        todo.ordenes.push(orden("amasa", "", &[], DeQuien::Proyecto));
        let dice = |dicho: &str| todo.primera(dicho).ve.detalle.to_string();
        assert_eq!(dice("/hornea"), "Mete el pan");
        assert_eq!(dice("/amasa"), "Una orden de este proyecto");
        assert_eq!(dice("@panadero"), "Un agente, para encargarle algo");
        // De un archivo, su carpeta. Dentro de una ya se sabe cuál es.
        assert_eq!(dice("@masa"), "src/motor");
        assert_eq!(dice("@leeme"), "En la carpeta del proyecto");
        assert_eq!(todo.sale("@src/", None)[0].cosas[2].ve.detalle, "");
    }

    #[test]
    fn una_explicacion_larga_se_queda_en_una_linea() {
        let larga = renglon(IconName::Bot, "x", &"varias\n\n  líneas ".repeat(300)).detalle;
        assert!(larga.starts_with("varias líneas varias") && larga.chars().count() <= 161, "{larga}");
    }
}
