// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una conversación con una IA: la lleva por dentro y la enseña.

mod a_mitad;
mod al_dia;
mod al_lado;
mod antes;
mod conectar;
mod conexiones;
mod copiar;
mod desde_fuera;
mod elegir;
mod en_marcha;
mod enlaces;
mod globo;
mod ha_cambiado;
mod hojas;
mod ir;
mod medidor;
mod movil;
mod nota;
mod ordenar;
mod pasos;
mod pago;
mod permiso;
mod piezas;
mod redactar;
mod retrato;
mod titulo;
mod vista;
mod volver;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use crate::agentes::Agentes;
use crate::archivo::Punto;
use crate::ayuda::{Ayuda, Preparador};
use crate::cambios::Turnos;
use crate::charla::{Charla, Pieza, Toque};
use crate::claves::{Claves, Lleva};
use crate::copias::Copias;
use crate::cuentas::{Cuentas, Paso};
use crate::efectos::{Linea, Ramas};
use crate::guardado::{self, Gusto, HiloGuardado};
use crate::hilo::Estado;
use crate::historial;
use crate::ias::{Habla, Ia, Instaladas};
use crate::listas::Listas;
use crate::marcar::{Marcado, Zona};
use crate::modelos::EL_DE_SIEMPRE;
use crate::motor::acp::Acp;
use crate::motor::claude::{self, Claude};
use crate::motor::codex::Codex;
use crate::motor::herramienta::{primera_linea, recorta};
use crate::motor::{
    Arranque, Capacidades, FALTA_ENTRAR, Imagen, Lengua, Limite, Motor, Orden, Permiso, Suceso, YA_NO_ESTA,
};
use crate::piezas::{ahora, nombre_de};
use crate::selector::{Cual, Selector};
use crate::sugerencias::{Contexto, Elegido, Sugerencias};
use crate::tema::ConTintes as _;

use medidor::Medidor;
use nota::Nota;
use volver::Volver;
pub use volver::Aparte;
use permiso::Borrador;
pub use desde_fuera::nombre_del_estado;
pub use hojas::Hoja;
pub use piezas::LADO;
pub use pasos::sitio_de;
pub use permiso::Tecla;

pub use permiso::{Dejar, Permitir};
pub use retrato::{AgenteAnterior, AgenteSiguiente, Retrato, Suyo};
pub use redactar::{
    Adjunto, Modo, SIN_PREGUNTAR, boton_de_modo, invita, modo_con, modo_para, modos, modos_de, recupera,
};

pub(crate) const FALTA_PROGRAMA: &str = "No está instalado en este ordenador.";
const MODO_DESPUES: &str = "El modo nuevo vale desde tu próximo mensaje.";
const A_MITAD: &str = "Se ha cerrado a mitad, sin decir por qué.";
/// Con menos alto que esto, la hebra va más fina y sin lobo: lo que hace falta es leer.
const HUECO_BAJO: Pixels = px(360.);
/// Con menos ancho que esto, lo que no es lo principal solo se dice al pasar por encima.
const ESTRECHA: Pixels = px(600.);

fn estrecha(hueco: Option<Bounds<Pixels>>) -> bool {
    hueco.is_some_and(|hueco| hueco.size.width < ESTRECHA)
}

/// Lo que la conversación le cuenta al taller.
pub enum AvisoHilo {
    /// Ha cambiado algo de lo que se guarda o se ve en la lista.
    Cambia,
    /// Ha pasado de un estado a otro.
    Estado(Estado),
    Limites(Vec<Limite>),
    /// Que se haga eso con esa IA: instalarla, entrar o ponerla al día. Cómo va se ve aquí mismo.
    Pide(Ia, Paso),
    /// Abrir «Tus IA»: por una, y empezando ya algo con ella.
    Conecta(Option<Ia>, Option<Paso>),
    /// Abrir «Claves y proveedores».
    Claves,
    /// Que se abra ese archivo, y en ese sitio si lo dice.
    Archivo(PathBuf, Option<Punto>),
    /// Que se vea el esquema de sus agentes en el sitio del chat, o a su lado.
    Esquema,
    EsquemaAlLado,
    /// Abrir al lado otro hilo con esa IA y lo que hay escrito aquí.
    SigueCon(Ia, Recado),
    /// El mensaje al que había que ir ya no está.
    NoSale,
    /// Enseñar lo que ha cambiado desde que se le escribió.
    VeCambios,
    /// Abrir al lado otro hilo que sigue desde un mensaje de este.
    Aparte(Box<Aparte>),
}

#[derive(Clone, Default)]
pub struct Recado {
    pub texto: String,
    pub adjuntos: Vec<Adjunto>,
}

impl Recado {
    fn vacio(&self) -> bool {
        self.texto.trim().is_empty() && self.adjuntos.is_empty()
    }
}

pub struct Conversacion {
    pub hilo: HiloGuardado,
    pub estado: Estado,
    charla: Charla,
    /// El texto con formato de cada respuesta, hecho la primera vez que se ve.
    textos: HashMap<usize, piezas::Escrito>,
    abiertas: HashSet<usize>,
    marcado: Marcado,
    /// Los pasos seguidos que se juntan en una línea, y las imágenes que han salido en ellos.
    tandas: pasos::Tandas,
    miniaturas: pasos::Miniaturas,
    /// Las imágenes que se le han mandado desde aquí, por cuándo y con qué texto.
    mandadas: HashMap<(u64, String), Vec<Adjunto>>,
    /// Cuándo empezó el tramo de trabajo que está a la vista.
    de_ahora: pasos::DeAhora,
    /// Si en su sitio se ve lo hablado o el esquema de sus agentes.
    hojas: hojas::Hojas,
    lista: Entity<MessageScrollerState>,
    /// El mensaje al que se va desde el buscador.
    ida: ir::Ida,
    /// El hilo de la conversación, dibujado, y el hueco en el que está, desde que se coloca por primera vez.
    linea: Entity<Linea>,
    /// Los hilos que salen de quien manda a cada uno de sus agentes.
    ramas: Entity<Ramas>,
    /// Es el que se tiene delante: los demás, en la mesa, dejan los ajustes recogidos.
    delante: bool,
    hueco: Option<Bounds<Pixels>>,
    entrada: Entity<TextareaState>,
    /// Lo que dice el cuadro cuando está vacío.
    dice: SharedString,
    adjuntos: Vec<Adjunto>,
    /// Lo que se le ha escrito mientras trabaja y aún no ha leído, y lo que sale cuando acabe.
    de_camino: a_mitad::DeCamino,
    cola: VecDeque<Recado>,
    /// Lo último que se mandó, para devolverlo si no llegó a nada.
    enviado: Recado,
    nota: Nota,
    motor: Option<Motor>,
    /// Con qué se paga lo que está abierto: si se ha elegido otra cosa, vale desde el próximo mensaje.
    abierta_con: Option<String>,
    /// Qué claves se le dieron al abrirla, sin decirlas: para saber si ahora son otras.
    claves_dadas: String,
    escucha: Task<()>,
    conexion: conectar::Conexion,
    /// La última vez no ha podido abrirse: no se prueba otra vez a cada letra, sino al mandar.
    se_resiste: bool,
    permisos: VecDeque<Permiso>,
    borrador: Borrador,
    /// Lo que la IA tiene en marcha por detrás, cada cosa con su frase.
    de_fondo: Vec<String>,
    /// Lo mismo, y sus agentes, con todo lo que se sabe de cada uno.
    agentes: Agentes,
    en_marcha: en_marcha::EnMarcha,
    tecla: Tecla,
    /// La lista que sale al escribir «/» o «@».
    sugerencias: Entity<Sugerencias>,
    /// La lista para cambiar de modelo o de IA, mientras está abierta.
    selector: Option<(Entity<Selector>, Subscription)>,
    medidor: Medidor,
    movil: movil::ConElMovil,
    conexiones: conexiones::Conexiones,
    /// Con cuál dice que está y cuánto dice que piensa: puede no ser lo que se le ha pedido.
    modelo_en_uso: Option<String>,
    esfuerzo_en_uso: Option<String>,
    /// Lo que estaba elegido la última vez que se supo con cuál iba. Ahí se vuelve si dice que no a un cambio.
    antes: Gusto,
    desde: Option<Instant>,
    /// Los segundos del último turno, si ha sido de esperar.
    tardo: Option<u64>,
    cargando: bool,
    /// Ya se ha dicho que no se puede guardar.
    sin_guardar: bool,
    /// Se le está buscando un título.
    titulando: bool,
    /// Lo que ha pasado mientras no había nadie delante, si se ofrece o ya está contado.
    al_dia: al_dia::AlDia,
    /// Cuánto ha cambiado en el último turno.
    ha_cambiado: ha_cambiado::HaCambiado,
    /// Lo escrito, ordenado antes de mandarlo.
    preparador: Entity<Preparador>,
    /// El programa que tiene abierta esta misma conversación. Mientras la tenga, aquí no se escribe:
    /// se mezclarían las dos.
    abierta_en: Option<&'static str>,
    de_todos_modos: bool,
    /// Se están llevando sus cambios de una carpeta a otra: hasta que acabe no se manda nada.
    de_mudanza: bool,
    /// Lo que se está enseñando de volver atrás.
    volver: Volver,
    _oyen: [Subscription; 8],
}

impl EventEmitter<AvisoHilo> for Conversacion {}

impl Focusable for Conversacion {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.entrada.focus_handle(cx)
    }
}

impl Conversacion {
    pub fn nueva(mut hilo: HiloGuardado, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let entrada = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 10).submit_on_enter(true));
        recupera(&std::mem::take(&mut hilo.borrador), &entrada, window, cx);
        let oye_entrada = cx.subscribe_in(&entrada, window, |este, _, suceso: &InputEvent, window, cx| {
            match suceso {
                InputEvent::PressEnter { shift: false, secondary } => este.envia(*secondary, window, cx),
                InputEvent::Change => {
                    este.pellizca(cx);
                    este.ha_escrito(cx);
                }
                _ => {}
            }
        });
        // Ahí se sabe cómo se llama el modelo con el que va.
        let mira_listas = cx.observe_global::<Listas>(|_, cx| cx.notify());
        let mira_cuentas = cx.observe_global::<Cuentas>(Self::mira_su_cuenta);
        let mira_claves = cx.observe_global::<Claves>(|_, cx| cx.notify());
        let este = cx.weak_entity();
        let contexto = move |cx: &App| este.read_with(cx, |este, cx| este.para_la_lista(cx)).unwrap_or_default();
        let sugerencias = cx.new(|cx| Sugerencias::nueva(&entrada, contexto, cx).por_encima());
        let oye_sugerencias = cx.subscribe_in(&sugerencias, window, |este, _, elegido, window, cx| match elegido {
            Elegido::Modo(modo) => este.pon_modo(modo, cx),
            Elegido::Modelo(valor) => {
                let gusto = este.uso().con_modelo(Some(valor.clone()), &este.sabe(cx));
                este.pon_modelo(&gusto, cx);
            }
            Elegido::Ia(ia) => este.sigue_con(*ia, cx),
            Elegido::Modelos(pide) => este.abre(Cual::Modelo(este.hilo.ia), pide, window, cx),
            Elegido::Ias(pide) => este.abre(Cual::Otras, pide, window, cx),
        });
        let preparador = cx.new(|_| Preparador::default());
        let oye_preparador = cx.subscribe_in(&preparador, window, Self::oye_al_preparador);
        let mira_preparador = cx.observe(&preparador, |_, _, cx| cx.notify());
        // Al encender o apagar algo de lo que hace el lobo, su botón sale o se va.
        let mira_ayuda = cx.observe_global::<Ayuda>(|_, cx| cx.notify());
        let de_antes = hilo.sesion.is_some() || !hilo.antes.is_empty() || guardado::hay_charla(&guardado::sitio(), hilo.id);
        Listas::recuerda(hilo.ia, &hilo.proyecto, cx);
        let lista = cx.new(|cx| MessageScrollerState::new(0, cx));
        cx.observe(&lista, |_, _, cx| cx.notify()).detach();
        let linea = cx.new(|_| Linea::nueva(hilo.id, !de_antes));
        let ramas = cx.new(|_| Ramas::default());
        let mut este = Self {
            estado: if de_antes { Estado::Duerme } else { Estado::Quieta },
            charla: Charla::default(),
            textos: HashMap::new(),
            abiertas: HashSet::new(),
            marcado: Marcado::nuevo(cx, Self::dibuja),
            tandas: pasos::Tandas::default(),
            miniaturas: pasos::Miniaturas::default(),
            mandadas: HashMap::new(),
            de_ahora: pasos::DeAhora::default(),
            hojas: hojas::Hojas::default(),
            lista,
            ida: ir::Ida::default(),
            linea,
            ramas,
            delante: true,
            hueco: None,
            entrada,
            dice: "".into(),
            adjuntos: vec![],
            de_camino: a_mitad::DeCamino::default(),
            cola: VecDeque::new(),
            enviado: Recado::default(),
            nota: Nota::default(),
            motor: None,
            abierta_con: None,
            claves_dadas: String::new(),
            escucha: Task::ready(()),
            conexion: conectar::Conexion::default(),
            se_resiste: false,
            permisos: VecDeque::new(),
            borrador: Borrador::default(),
            de_fondo: vec![],
            agentes: Agentes::default(),
            en_marcha: en_marcha::EnMarcha::default(),
            tecla: Tecla::default(),
            sugerencias,
            selector: None,
            medidor: Medidor::de(hilo.lleno, cx),
            movil: movil::ConElMovil::default(),
            conexiones: conexiones::Conexiones::default(),
            modelo_en_uso: None,
            esfuerzo_en_uso: None,
            antes: elegir::lo_elegido(&hilo),
            desde: None,
            tardo: None,
            cargando: false,
            sin_guardar: false,
            titulando: false,
            al_dia: al_dia::AlDia::default(),
            ha_cambiado: ha_cambiado::HaCambiado::default(),
            preparador,
            abierta_en: None,
            de_todos_modos: false,
            de_mudanza: false,
            volver: Volver::default(),
            _oyen: [oye_entrada, mira_listas, mira_cuentas, mira_claves, oye_sugerencias, oye_preparador, mira_preparador, mira_ayuda],
            hilo,
        };
        if de_antes {
            este.trae_lo_de_antes(cx);
            este.la_tiene_otro(cx);
        } else if este.hilo.mudado.is_none() {
            este.empieza_sin_saber_nada(cx);
        }
        este
    }

    /// Mira si otro programa tiene abierta esta conversación.
    fn la_tiene_otro(&mut self, cx: &mut Context<Self>) -> bool {
        if self.motor.is_some() || self.hilo.ia != Ia::Claude || self.de_todos_modos {
            return false;
        }
        let antes = self.abierta_en;
        // Si va a seguir en otra que sale de esta, no se mezcla nada.
        let suya = self.hilo.sesion.as_deref().filter(|_| self.hilo.corte.is_none());
        self.abierta_en = suya.and_then(historial::abierta_en);
        if self.abierta_en != antes {
            cx.notify();
        }
        if antes.is_none() && self.abierta_en.is_some() {
            // Al cerrarla allí, aquí se puede seguir sin tener que tocar nada.
            cx.spawn(async move |este, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    if !matches!(este.update(cx, |este, cx| este.la_tiene_otro(cx)), Ok(true)) {
                        return;
                    }
                }
            })
            .detach();
        }
        self.abierta_en.is_some()
    }

    pub(super) fn sigue_de_todos_modos(&mut self, cx: &mut Context<Self>) {
        self.de_todos_modos = true;
        self.abierta_en = None;
        cx.notify();
    }

    pub fn trabaja(&self) -> bool {
        self.desde.is_some()
    }

    /// Si hay algún tiempo corriendo en lo que se ve: el suyo o el de un agente.
    pub fn corre_el_tiempo(&self) -> bool {
        self.trabaja() || self.agentes.trabajando() > 0
    }

    /// Si cerrarla ahora cortaría algo: está en ello, espera una respuesta o tiene cosas de fondo.
    pub fn ocupada(&self) -> bool {
        self.trabaja() || !self.permisos.is_empty() || !self.de_fondo.is_empty()
    }

    /// Cómo se ve desde fuera. Con agentes en marcha sigue trabajando, aunque ella haya acabado de hablar.
    pub fn por_fuera(&self) -> Estado {
        match self.estado {
            Estado::Quieta | Estado::Lista if self.agentes.en_corto().is_some() => Estado::Trabaja,
            otro => otro,
        }
    }

    /// Lo mismo en una o dos palabras. De quien tiene agentes, cuántos son.
    pub fn en_corto(&self) -> String {
        let estado = self.por_fuera();
        let suyos = self.agentes.en_corto().filter(|_| estado == Estado::Trabaja);
        suyos.unwrap_or_else(|| estado.palabra().into())
    }

    /// Una línea para la lista: lo que hace o lo último que dijo.
    pub fn resumen(&self) -> String {
        let palabra = self.estado.palabra();
        if let (Some(dicho), Estado::Trabaja) = (self.agentes.dicho(), self.por_fuera())
            && self.agentes.trabajando() > 0
        {
            dicho
        } else if let (Some(de_fondo), Estado::Lista | Estado::Quieta) = (self.dicho_de_fondo(), self.estado) {
            de_fondo
        } else if palabra.is_empty() {
            self.charla.ultima_frase().map(|f| recorta(f, 80)).unwrap_or_default()
        } else {
            palabra.to_string()
        }
    }

    /// «Sigue de fondo: npm run dev».
    fn dicho_de_fondo(&self) -> Option<String> {
        match self.de_fondo.as_slice() {
            [] => None,
            [una] => Some(format!("Sigue de fondo: {}", recorta(&primera_linea(una), 80))),
            varias => Some(format!("Sigue con {} cosas de fondo", varias.len())),
        }
    }

    /// Quien mira ya lo ha visto: deja de llamar.
    pub fn vista(&mut self, cx: &mut Context<Self>) {
        if matches!(self.estado, Estado::Lista | Estado::Fallo) {
            self.pasa_a(Estado::Quieta, cx);
        }
    }

    fn pasa_a(&mut self, estado: Estado, cx: &mut Context<Self>) {
        if self.estado != estado {
            self.estado = estado;
            self.linea.update(cx, |linea, cx| linea.pasa_a(estado, cx));
            cx.emit(AvisoHilo::Estado(estado));
            cx.notify();
        }
    }

    // -----------------------------------------------------------------------------------------
    // El motor

    /// Pone en marcha la IA si no lo está. Devuelve si hay con quién hablar.
    fn arranca(&mut self, cx: &mut Context<Self>) -> bool {
        if self.motor.is_some() {
            return true;
        }
        if self.la_tiene_otro(cx) || self.la_estan_cambiando(cx) {
            return false;
        }
        self.se_resiste = !self.la_abre(cx);
        !self.se_resiste
    }

    /// La IA se cierra y ya no se la oye. Con el mensaje siguiente se abre otra vez.
    fn suelta_el_motor(&mut self) {
        self.motor = None;
        self.escucha = Task::ready(());
        self.sin_el_movil();
    }

    fn la_abre(&mut self, cx: &mut Context<Self>) -> bool {
        Instaladas::asegura(cx);
        let Some(encontrada) = Instaladas::de(self.hilo.ia, cx) else {
            self.nueva_pieza(Pieza::Error(FALTA_PROGRAMA.into()), cx);
            return false;
        };
        let (ia, clave_de) = (self.hilo.ia, self.hilo.clave_de.as_deref());
        let lleva = Claves::que_lleva(ia, clave_de, self.hilo.modelo.as_deref(), &self.hilo.proyecto, cx);
        let Lleva { paga, delante, modelo } = match lleva {
            Ok(lleva) => lleva,
            Err(porque) => {
                self.nueva_pieza(Pieza::Error(porque), cx);
                return false;
            }
        };
        let (retoma, modelo) = (self.hilo.retoma(), modelo.as_deref());
        let esfuerzo = self.hilo.esfuerzo.as_deref();
        let (proyecto, modo) = (self.hilo.proyecto.to_string_lossy().into_owned(), self.hilo.modo.as_str());
        let (argumentos, lengua): (Vec<String>, Box<dyn Lengua>) = match self.hilo.ia.ficha().habla {
            Habla::Claude => {
                let elegido = retoma.is_some() || modelo.is_some() || esfuerzo.is_some();
                (claude::argumentos(retoma, modelo, esfuerzo, modo), Box::new(Claude::nueva(elegido)))
            }
            Habla::Codex => {
                let argumentos = delante.into_iter().chain(["app-server".into()]).collect();
                (argumentos, Box::new(Codex::nueva(&proyecto, retoma, modelo.map(Into::into), modo)))
            }
            Habla::Comun(argumentos) => {
                (argumentos.iter().map(|a| a.to_string()).collect(), Box::new(Acp::nueva(&proyecto, retoma.map(|retoma| retoma.sesion.into()))))
            }
            Habla::SoloTerminal => return false,
        };
        let entorno = if self.hilo.ia == Ia::Claude { claude::entorno(Ayuda::puesta(cx).pasos) } else { vec![] };
        let arranque =
            Arranque { programa: encontrada.programa, argumentos, entorno, paga, carpeta: self.hilo.proyecto.clone() };
        let (motor, sucesos) = match Motor::arranca(&arranque, lengua) {
            Ok(motor) => motor,
            Err(error) => {
                let carpeta = &self.hilo.proyecto;
                let porque = if carpeta.is_dir() {
                    format!("No ha podido abrirse: {error}")
                } else {
                    format!("Ya no está la carpeta de este hilo: {}", carpeta.display())
                };
                self.nueva_pieza(Pieza::Error(porque), cx);
                return false;
            }
        };
        // Claude ya lo lleva en sus argumentos; las demás se lo guardan hasta que están listas.
        if self.hilo.ia != Ia::Claude {
            let modelo = self.hilo.modelo.clone().map(Orden::Modelo);
            let esfuerzo = self.hilo.esfuerzo.clone().map(Orden::Esfuerzo);
            modelo.into_iter().chain(esfuerzo).for_each(|orden| motor.dice(orden));
        }
        // Codex también ha nacido sabiéndolo.
        let se_le_dice = matches!(self.hilo.ia.ficha().habla, Habla::Comun(_)) && redactar::se_le_dice_el_modo(self.hilo.ia);
        if se_le_dice && self.hilo.modo != "default" {
            motor.dice(Orden::Modo(self.hilo.modo.clone()));
        }
        self.motor = Some(motor);
        self.abierta_con = self.hilo.clave_de.clone();
        self.claves_dadas = Claves::huella(self.hilo.ia, self.hilo.clave_de.as_deref(), cx);
        self.pide_el_movil();
        self.escucha = cx.spawn(async move |este, cx| {
            while let Ok(primero) = sucesos.recv().await {
                let mut lote = vec![primero];
                while let Ok(otro) = sucesos.try_recv() {
                    lote.push(otro);
                }
                let sigue = este.update(cx, |este, cx| {
                    for suceso in lote {
                        este.pasa(suceso, cx);
                    }
                    cx.notify();
                });
                if sigue.is_err() {
                    return;
                }
                cx.background_executor().timer(std::time::Duration::from_millis(16)).await;
            }
        });
        true
    }

    fn pasa(&mut self, suceso: Suceso, cx: &mut Context<Self>) {
        let suceso = match suceso {
            // Aunque se vaya sin quejarse, lo que se le mandó se queda sin contestar.
            Suceso::Cerrado(None) if self.trabaja() => Suceso::Cerrado(Some(A_MITAD.into())),
            otro => otro,
        };
        if suceso == Suceso::DeNuevo {
            self.apunta_de_donde_viene();
        }
        let suceso = self.si_es_de_la_clave(suceso, cx);
        Turnos::hace(self.hilo.id, &suceso, cx);
        let toque = self.charla.aplica(&suceso);
        if toque != Toque::Nada {
            self.linea.update(cx, |linea, cx| linea.llega(cx));
        }
        self.repinta(toque, cx);
        if let Some((id, toque)) = self.agentes.aplica(&suceso) {
            self.le_ha_pasado(&id, toque, cx);
        }
        match suceso {
            Suceso::Lista(dice) => self.dice_lo_que_sabe(dice, cx),
            Suceso::Sesion(id) => {
                self.ya_esta_dentro(cx);
                if self.hilo.sesion.as_deref() != Some(&id) {
                    self.hilo.esta_en(id);
                    cx.emit(AvisoHilo::Cambia);
                }
            }
            Suceso::Modo(modo) if self.hace_caso_al_modo(&modo) => {
                self.hilo.modo = modo;
                cx.emit(AvisoHilo::Cambia);
            }
            Suceso::Modelo(modelo) => self.modelo_en_uso = Some(modelo),
            Suceso::Esfuerzo(nivel) => self.esfuerzo_en_uso = nivel,
            Suceso::Rechaza(cambio) => self.ha_dicho_que_no(&cambio, cx),
            Suceso::Limites(limites) => cx.emit(AvisoHilo::Limites(limites)),
            Suceso::Lleno(lleno) => self.se_llena(lleno, cx),
            Suceso::DeNuevo => {
                self.se_ha_vaciado(cx);
                self.empieza_otro_archivo();
                self.empieza_sin_saber_nada(cx);
            }
            Suceso::Persona { texto, imagenes } => self.ha_escrito_fuera(texto, imagenes, cx),
            Suceso::Movil(como) => self.va_el_movil(como, cx),
            Suceso::Conexiones(dicho) => self.dice_sus_conexiones(dicho, cx),
            Suceso::Permiso(permiso) => self.pide_permiso(permiso, cx),
            Suceso::PermisoRetirado(id) => {
                self.permisos.retain(|permiso| permiso.id != id);
                self.siguiente_permiso(cx);
            }
            Suceso::Leido(id) => self.ha_leido(&id, cx),
            Suceso::Devuelto(id) => self.ha_devuelto(&id, cx),
            Suceso::Empieza => {
                self.de_camino.entre_turnos = false;
                self.ya_no_se_deshace(cx);
                self.desde.get_or_insert_with(Instant::now);
                self.pasa_a(self.en_marcha(), cx);
            }
            Suceso::DeFondo(cosas) => {
                self.de_fondo = cosas;
                cx.emit(AvisoHilo::Cambia);
            }
            Suceso::FinTurno { error } => self.acaba(error, false, cx),
            Suceso::Cerrado(error) => {
                self.se_ha_cerrado(error.as_deref());
                self.motor = None;
                self.sin_el_movil();
                self.se_resiste = error.is_some();
                if self.ocupada() || error.is_some() {
                    self.acaba(error, true, cx);
                }
            }
            _ => {}
        }
    }

    /// La IA dice con qué modo está. Si se ha pedido que no pregunte nada, eso no lo cambia ella: Claude puede ponerse
    /// a planear por su cuenta y quedarse luego en otro. Las del protocolo común los llaman de otra manera.
    fn hace_caso_al_modo(&self, modo: &str) -> bool {
        let suyo = self.hilo.modo.as_str();
        suyo != modo && suyo != SIN_PREGUNTAR && modos(self.hilo.ia).iter().any(|uno| uno.0 == modo)
    }

    /// Lo que esta IA sabe hacer aquí. Vacío si aún no lo ha dicho nunca.
    fn sabe(&self, cx: &App) -> Arc<Capacidades> {
        let propias = Listas::de(self.hilo.ia, &self.hilo.proyecto, cx).unwrap_or_default();
        Claves::sabe(self.hilo.ia, self.hilo.clave_de.as_deref(), propias, cx)
    }

    /// Lo que la lista de «/» y «@» necesita saber de esta conversación.
    fn para_la_lista(&self, cx: &App) -> Contexto {
        let ia = self.hilo.ia;
        Contexto {
            carpeta: Some(self.hilo.proyecto.clone()),
            con: vec![ia],
            ias: vec![],
            otras: Some(Instaladas::cuales(cx).into_iter().filter(|otra| *otra != ia).collect()),
            modo: self.hilo.modo.clone(),
            modos: modos(ia),
            modelo: Some((ia, self.uso().nombre(&self.sabe(cx)).unwrap_or_else(|| EL_DE_SIEMPRE.into()))),
        }
    }

    /// Con el turno en marcha: trabajando, o esperándote si hay algo que contestar.
    fn en_marcha(&self) -> Estado {
        if self.permisos.is_empty() { Estado::Trabaja } else { Estado::Espera }
    }

    fn acaba(&mut self, error: Option<String>, cerrado: bool, cx: &mut Context<Self>) {
        let segundos = self.desde.take().map(|desde| desde.elapsed().as_secs());
        self.tardo = segundos.filter(|segundos| error.is_none() && *segundos >= 5);
        self.hilo.cuando = ahora();
        self.acaba_su_turno(cx);
        let falta_entrar = error.as_deref() == Some(FALTA_ENTRAR);
        let ya_no_esta = error.as_deref() == Some(YA_NO_ESTA);
        if falta_entrar || ya_no_esta {
            // Así no sirve: al volver a mandar, arranca otra vez.
            self.suelta_el_motor();
            self.se_resiste = falta_entrar;
        }
        // Con una clave, lo que no vale es la clave: de la cuenta no se sabe nada.
        if falta_entrar && self.hilo.clave_de.is_none() {
            Cuentas::ha_dicho(self.hilo.ia, false, cx);
        }
        self.nota.acaba_el_turno(error.is_none() && !cerrado, &mut self.hilo);
        if ya_no_esta {
            // Si era de volver a un punto que ya no encuentra, lo hablado sigue estando en el suyo.
            if self.hilo.corte.is_some() {
                self.hilo.empieza_otra();
            }
            (self.hilo.sesion, self.hilo.lleno) = (None, None);
            self.empieza_sin_saber_nada(cx);
        }
        // Lo que Claude ha dejado de fondo puede seguir preguntando con el turno ya acabado.
        let cerrado = cerrado || falta_entrar || ya_no_esta;
        if cerrado || self.hilo.ia != Ia::Claude {
            self.permisos.clear();
        }
        if cerrado {
            self.de_fondo.clear();
            // Lo que no ha llegado a leer no se pierde: sale cuando se vuelva a abrir.
            for recado in self.de_camino.vuelven_todos().into_iter().rev() {
                self.cola.push_front(recado);
            }
        }
        self.remide_las_tandas(cx);
        self.si_no_lo_ha_dicho(cx);
        self.prepara(cx);
        self.guarda(cx);
        self.busca_su_nombre(cx);
        if error.is_none() {
            self.pide_un_titulo(cx);
        }
        cx.emit(AvisoHilo::Cambia);
        if !self.de_camino.vacio() {
            // Sigue ella sola con lo que se le ha escrito mientras tanto.
            self.de_camino.entre_turnos = true;
            (self.desde, self.tardo) = (Some(Instant::now()), None);
            self.pasa_a(self.en_marcha(), cx);
        } else if error.is_some() {
            self.pasa_a(self.como_se_queda(), cx);
        } else if let Some(recado) = self.cola.pop_front() {
            self.manda(recado, cx);
        } else if !self.permisos.is_empty() {
            self.pasa_a(Estado::Espera, cx);
        } else if self.agentes.en_corto().is_some() {
            // Aún no ha terminado: cuando acaben sus agentes sigue ella sola.
            self.pasa_a(Estado::Quieta, cx);
        } else {
            self.pasa_a(Estado::Lista, cx);
        }
    }

    /// Lo que no guarda Claude lo guarda Lup. Si no puede, se dice aquí mismo una vez, no en cada turno.
    fn guarda(&mut self, cx: &mut Context<Self>) {
        if self.hilo.ia == Ia::Claude {
            return;
        }
        let (id, piezas) = (self.hilo.id, self.charla.piezas.clone());
        let guarda = cx.background_spawn(async move { guardado::guarda_charla(&guardado::sitio(), id, &piezas) });
        cx.spawn(async move |este, cx| {
            let fallo = guarda.await.err();
            este.update(cx, |este, cx| {
                let ya_dicho = std::mem::replace(&mut este.sin_guardar, fallo.is_some());
                if let (Some(fallo), false) = (fallo, ya_dicho) {
                    let aviso = format!("Lo que se habla aquí no se está guardando: se pierde al cerrar Lup. {fallo}");
                    este.nueva_pieza(Pieza::Aviso(aviso), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Al cerrar Lup con el turno a medias, lo dicho hasta ahí también se queda.
    pub fn guarda_a_medias(&self) {
        if self.ocupada() && self.hilo.ia != Ia::Claude {
            guardado::guarda_charla(&guardado::sitio(), self.hilo.id, &self.charla.piezas).ok();
        }
    }

    fn nueva_pieza(&mut self, pieza: Pieza, cx: &mut Context<Self>) {
        self.charla.piezas.push(pieza);
        self.repinta(Toque::Nueva(self.charla.piezas.len() - 1), cx);
    }

    fn repinta(&mut self, toque: Toque, cx: &mut Context<Self>) {
        match toque {
            Toque::Nada => {}
            Toque::Nueva(_) => {
                self.lista.update(cx, |lista, cx| {
                    lista.append(1, cx);
                });
                self.remide_las_tandas(cx);
            }
            Toque::Cambia(ix) => {
                if let (Some(texto), Some(Pieza::Respuesta { texto: dicho, .. })) =
                    (self.textos.get_mut(&ix), self.charla.piezas.get(ix))
                {
                    texto.cambia(dicho, cx);
                }
                self.lista.update(cx, |lista, cx| {
                    lista.remeasure_items(ix..ix + 1, cx);
                });
            }
        }
        cx.notify();
    }

    // -----------------------------------------------------------------------------------------
    // Lo que pide la persona

    /// Manda algo desde fuera (el lanzador), sin pasar por el cuadro de escribir.
    pub fn encarga(&mut self, recado: Recado, cx: &mut Context<Self>) {
        if !recado.vacio() {
            self.manda(recado, cx);
        }
    }

    /// Lo que hay en el cuadro. Con `ya`, si está trabajando lo deja y contesta.
    fn envia(&mut self, ya: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.de_mudanza || self.la_tiene_otro(cx) {
            return;
        }
        let texto = self.entrada.read(cx).value().trim().to_string();
        let recado = Recado { texto, adjuntos: std::mem::take(&mut self.adjuntos) };
        if recado.vacio() {
            if ya {
                self.da_prisa(cx);
            }
            return;
        }
        self.vacia_el_cuadro(window, cx);
        // Con algo ya mandado, lo que enseñaba el lobo es de antes.
        while self.quita_lo_del_lobo(cx) {}
        self.entrega(recado, ya, cx);
    }

    /// Venga de donde venga: del cuadro o del móvil.
    fn entrega(&mut self, recado: Recado, ya: bool, cx: &mut Context<Self>) {
        // Lo que se le escriba a mitad lo pagaría lo de antes: si se ha elegido otra cosa, espera a que acabe.
        if self.trabaja() && !self.la_estan_cambiando(cx) && !self.paga_de_otra_manera(cx) {
            return self.le_escribe(recado, ya, cx);
        }
        // Si algo ha fallado puede quedar cola: lo que se escribió antes sale antes.
        self.cola.push_back(recado);
        if self.trabaja() || self.la_estan_cambiando(cx) {
            cx.notify();
        } else if let Some(primero) = self.cola.pop_front() {
            self.manda(primero, cx);
        }
    }

    fn vacia_el_cuadro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.entrada.update(cx, |entrada, cx| entrada.set_value("", window, cx));
        self.linea.update(cx, |linea, cx| linea.escribe(None, false, cx));
    }

    fn manda(&mut self, recado: Recado, cx: &mut Context<Self>) {
        self.suelta_si_paga_de_otra_manera(cx);
        self.empieza_su_turno(cx);
        self.cuenta_un_mensaje(&recado.texto);
        self.hilo.cuando = ahora();
        let toque = self.charla.persona(recado.texto.clone(), recado.adjuntos.len());
        self.apunta_las_mandadas(&recado.adjuntos);
        self.repinta(toque, cx);
        self.guarda(cx);
        self.lista.update(cx, |lista, cx| lista.scroll_to_end(cx));
        self.enviado = recado.clone();
        self.deja_de_mirar(cx);
        self.agentes.otra_cosa();
        self.en_marcha.otra_cosa();
        self.se_ha_enterado(cx);
        cx.emit(AvisoHilo::Cambia);
        let imagenes: Vec<Imagen> = recado.adjuntos.iter().map(Adjunto::para_mandar).collect();
        let texto = match self.hilo.ia {
            Ia::Claude => claude::con_sus_agentes(&recado.texto, &self.sabe(cx).agentes),
            _ => recado.texto,
        };
        let texto = self.nota.delante_de(&texto, &self.hilo);
        self.le_manda(Orden::Mensaje { texto, imagenes }, cx);
    }

    /// Vuelve a intentar lo último que no llegó a nada.
    fn repite(&mut self, cx: &mut Context<Self>) {
        if self.de_mudanza || self.la_tiene_otro(cx) {
            return;
        }
        let recado = std::mem::take(&mut self.enviado);
        if !recado.vacio() && !self.trabaja() {
            self.manda(recado, cx);
        }
    }

    pub fn para(&mut self, cx: &mut Context<Self>) {
        let Some(motor) = self.motor.as_ref().filter(|_| self.trabaja()) else { return };
        if self.de_camino.entre_turnos {
            // Aún no ha empezado con lo que se le escribió: no hay nada que parar, solo que no empiece.
            self.de_camino.los_que_van().for_each(|id| motor.dice(Orden::Retira(id)));
            self.cola.extend(self.de_camino.vuelven_todos());
            self.desde = None;
            return self.pasa_a(Estado::Quieta, cx);
        }
        let abierta = motor.abierta();
        motor.dice(Orden::Interrumpir);
        if !abierta {
            // Aún no atiende, y puede que no llegue a hacerlo nunca: se suelta y el turno se acaba aquí.
            self.suelta_el_motor();
            self.acaba(None, true, cx);
        }
        cx.notify();
    }

    fn para_lo_de_fondo(&mut self, cx: &mut Context<Self>) {
        if let Some(motor) = &self.motor {
            motor.dice(Orden::PararFondo);
            cx.notify();
        }
    }

    pub fn pon_modo(&mut self, modo: &str, cx: &mut Context<Self>) {
        if self.hilo.modo == modo {
            return;
        }
        self.hilo.modo = modo.to_string();
        if let Some(motor) = self.motor.as_ref().filter(|_| redactar::se_le_dice_el_modo(self.hilo.ia)) {
            motor.dice(Orden::Modo(modo.to_string()));
        }
        if modo == SIN_PREGUNTAR && !self.permisos.is_empty() {
            self.contesta_lo_pendiente(cx);
        }
        // Codex lleva el modo en cada mensaje: el que está contestando sigue con el que tenía.
        let ya_dicho = matches!(self.charla.piezas.last(), Some(Pieza::Aviso(aviso)) if aviso == MODO_DESPUES);
        if self.hilo.ia == Ia::Codex && self.trabaja() && !ya_dicho {
            self.nueva_pieza(Pieza::Aviso(MODO_DESPUES.into()), cx);
        }
        cx.emit(AvisoHilo::Cambia);
        cx.notify();
    }

    pub fn titulo(&self) -> String {
        if self.hilo.titulo.is_empty() {
            format!("Hilo nuevo con {}", self.hilo.ia.nombre())
        } else {
            self.hilo.titulo.clone()
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Cambiar de carpeta

impl Conversacion {
    /// Suelta el programa de la IA, que tiene abierta su carpeta, y deja de mandar hasta que se diga dónde sigue.
    /// Solo si no está en nada.
    pub fn empieza_la_mudanza(&mut self, cx: &mut Context<Self>) -> bool {
        if self.ocupada() {
            return false;
        }
        self.suelta_el_motor();
        self.de_mudanza = true;
        cx.notify();
        true
    }

    /// Al final se queda donde estaba.
    pub fn no_se_muda(&mut self, cx: &mut Context<Self>) {
        self.de_mudanza = false;
        cx.notify();
    }

    /// Sigue en otra carpeta con todo lo hablado. `dice` es para la persona, y `nota` para la IA.
    pub fn se_muda(&mut self, carpeta: PathBuf, dice: String, nota: String, cx: &mut Context<Self>) {
        self.de_mudanza = false;
        // Lo contaba de la otra carpeta.
        self.ha_cambiado = ha_cambiado::HaCambiado::default();
        self.hilo.proyecto = carpeta;
        self.hilo.mudado = Some(nota);
        self.nueva_pieza(Pieza::Aviso(dice), cx);
        self.guarda(cx);
        // Quien lo sigue en el móvil no está aquí para volver a abrirlo.
        if self.sigue_en_el_movil() {
            self.arranca(cx);
        }
        cx.emit(AvisoHilo::Cambia);
    }

    /// No se acuerda de nada de antes. Si trabaja en una copia del proyecto, hay que decírselo.
    fn empieza_sin_saber_nada(&mut self, cx: &App) {
        self.hilo.mudado = Copias::de(&self.hilo.proyecto, cx).map(nota::al_empezar_en);
    }
}


impl Render for Conversacion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.marcado.empieza();
        let este = cx.entity().downgrade();
        let mide = move |hueco: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            este.update(cx, |este, cx| este.mide(hueco, window, cx)).ok();
        };
        let hoja = self.la_hoja(cx);
        div()
            .relative()
            .v_flex()
            .size_full()
            .key_context("Conversacion")
            .on_key_down(cx.listener(Self::escribe_desde_fuera))
            .capture_action(cx.listener(Self::sube))
            .capture_action(cx.listener(Self::baja))
            .capture_action(cx.listener(Self::acepta))
            .capture_action(cx.listener(Self::acepta_con_tabulador))
            .capture_action(cx.listener(Self::escapa))
            .capture_key_up(cx.listener(|este, _, _, _| este.tecla.suelta()))
            .on_action(cx.listener(Self::permitir))
            .on_action(cx.listener(|este, _: &Dejar, window, cx| este.deja(window, cx)))
            .on_action(cx.listener(|este, _: &AgenteAnterior, _, cx| este.mira_al_otro(false, cx)))
            .on_action(cx.listener(|este, _: &AgenteSiguiente, _, cx| este.mira_al_otro(true, cx)))
            .child(canvas(mide, |_, _, _, _| {}).absolute().size_full())
            .children(self.cabecera_del_que_se_mira(cx))
            .child(div().relative().v_flex().flex_1().min_h_0().child(hoja).children(self.los_de_al_lado_del_chat(cx)))
            .child(self.pie(window, cx))
            .child(self.sugerencias.clone())
            .children(self.selector_abierto(cx))
            .children(self.globo_abierto(cx))
            .children(self.movil_abierto(cx))
            .children(self.marcado.aviso(cx))
    }
}

impl Conversacion {
    /// Lo que mide el hueco se sabe al colocarlo: si pasa a ser bajo o estrecho, se nota en la pasada siguiente.
    fn mide(&mut self, hueco: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let antes = self.es_bajo();
        self.hueco = Some(hueco);
        if self.es_bajo() != antes || self.invitacion(window, cx) != self.dice {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
    }

    fn es_bajo(&self) -> bool {
        self.hueco.is_some_and(|hueco| hueco.size.height < HUECO_BAJO)
    }

    /// Lo hablado, o lo de un agente, que se puede marcar y copiar.
    fn lo_hablado(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let hablado = self.marcado.zona(Zona::Lista).size_full().child(self.hablado(cx));
        self.se_copia(hablado, cx).into_any_element()
    }

    fn hablado(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.la_charla().piezas.is_empty() && !self.cargando && self.se_ve_lo_hablado() {
            return self.sin_empezar(cx).into_any_element();
        }
        let este = cx.entity().downgrade();
        MessageScroller::new(("charla", self.la_lista().entity_id()), self.la_lista().clone(), move |ix, window, cx| {
            este.update(cx, |este, cx| este.fila(ix, window, cx)).unwrap_or_else(|_| Empty.into_any_element())
        })
        .with_row_style(StyleRefinement::default().px(piezas::LADO).pb_0())
        .with_jump_button_label("Ir al final")
        .with_bottom_fade(cx.t().fondo(0.85))
        .into_any_element()
    }

    fn sin_empezar(&self, cx: &App) -> impl IntoElement {
        let t = cx.t();
        let (donde, puede) = match Copias::de(&self.hilo.proyecto, cx) {
            Some(copia) => (
                format!("una copia de {}", nombre_de(&copia.proyecto)),
                "Tu carpeta no se toca hasta que te quedes con sus cambios.",
            ),
            None => (nombre_de(&self.hilo.proyecto), "Puede leer y cambiar lo que hay en esa carpeta."),
        };
        div()
            .v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .px(piezas::LADO)
            .text_center()
            .child(
                div()
                    .max_w_full()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{} está en {donde}", self.hilo.ia.nombre())),
            )
            .child(
                div()
                    .max_w_full()
                    .text_sm()
                    .text_color(t.lana_tenue())
                    .child(puede),
            )
    }

}
