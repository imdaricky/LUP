// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Seguir un chat largo con el contexto limpio: la IA escribe una nota, empieza otra conversación con ella y, si estaba a
//! mitad de algo, sigue. Cuándo conviene lo dice `crate::largos::cuando`, y la nota está en `crate::largos::nota`.

mod linea;
mod vuelta;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui_kit::*;
use serde_json::Value;

use super::{AvisoHilo, Conversacion, Recado};
use crate::charla::{Charla, Pieza};
use crate::enlace::secretos;
use crate::hilo::Estado;
use crate::ias::{Ia, Instaladas};
use crate::idioma::t;
use crate::largos::cache::cuanto_dura;
use crate::largos::cuando::{Medida, Toca, antes_de_enfriarse};
use crate::largos::marcas::{Marca, la_nota};
use crate::largos::{Largos, Limpieza, Manera, nota};
use crate::motor::{Orden, Respuesta, Suceso, lee_a_mitad};
use crate::piezas::ahora;

/// Así de lleno puede no caberle ni que le pidan la nota: si falla, la hace Lup.
const NO_LE_CABE: u8 = 90;

/// En qué anda lo de limpiar.
#[derive(Debug, Default)]
enum Fase {
    #[default]
    Nada,
    /// Está a mitad de un encargo, y va a parar en el primer buen sitio.
    Parando {
        /// El número del aviso, si es de las que leen sin parar.
        aviso: Option<String>,
        /// Ya lo ha leído, o ya se le ha parado.
        leido: bool,
        /// Ha acabado antes de leerlo: lo leerá al empezar el turno siguiente, que empieza ella sola.
        entre_turnos: bool,
    },
    /// Está escribiendo la nota.
    Nota { escrito: String, sigue: bool, acababa: bool },
    /// La persona lo ha dejado, o ya ha resumido ella: lo que conteste no es para nadie.
    Descarta { sigue: bool },
    /// Ya no hay que limpiar, pero se ha quedado a medias porque se lo ha pedido Lup.
    QueSiga,
}

pub(super) struct Limpio {
    fase: Fase,
    pub medida: Medida,
    /// Lo que una IA que no lo cuenta puede haber dejado en marcha, y cuántas veces ha contestado.
    dejadas: HashMap<String, u8>,
    /// Lo ha parado la persona.
    parado: bool,
    /// El turno lo ha empezado Lup: su número no es de ningún mensaje que se vea.
    sin_mensaje: bool,
    espera: Task<()>,
}

impl Default for Limpio {
    fn default() -> Self {
        Self {
            fase: Fase::Nada,
            medida: Medida::default(),
            dejadas: HashMap::new(),
            parado: false,
            sin_mensaje: false,
            espera: Task::ready(()),
        }
    }
}

impl Limpio {
    /// El programa se ha cerrado: con él se va lo que tuviera en marcha.
    pub fn sin_motor(&mut self) {
        self.dejadas.clear();
    }

    fn a_medias(&self) -> bool {
        matches!(self.fase, Fase::Parando { .. } | Fase::Nota { .. })
    }
}

/// Si lo ha puesto en marcha para que siga por detrás.
fn va_de_fondo(entrada: &Value) -> bool {
    ["background", "run_in_background"].iter().any(|cual| entrada[cual] == true)
}

/// Algún paso del último encargo que aún no ha contestado.
fn pasos_abiertos(piezas: &[Pieza]) -> impl Iterator<Item = &str> {
    let de_ahora = piezas.iter().rev().take_while(|pieza| !matches!(pieza, Pieza::Persona { .. } | Pieza::DeNuevo));
    de_ahora.filter_map(|pieza| match pieza {
        Pieza::Paso(paso) if paso.resultado.is_none() => Some(paso.id.as_str()),
        _ => None,
    })
}

/// Uno solo con todo lo que haya que contarle.
pub(super) fn juntas<const N: usize>(notas: [Option<String>; N]) -> Option<String> {
    let notas: Vec<String> = notas.into_iter().flatten().collect();
    (!notas.is_empty()).then(|| notas.join("\n\n"))
}

/// Si la conversación de ahora empezó con una nota de la de antes, esa.
pub(super) fn la_que_lleva(charla: &Charla) -> Option<&Limpieza> {
    let raya = charla.piezas.iter().rposition(|pieza| *pieza == Pieza::DeNuevo)?;
    match charla.piezas.get(raya + 1) {
        Some(Pieza::Limpio(como)) => Some(como),
        _ => None,
    }
}

impl Conversacion {
    pub(super) fn limpiando(&self) -> bool {
        self.limpio.a_medias()
    }

    /// Si aún tiene guardado lo que ha leído: mientras trabaja, seguro.
    fn esta_caliente(&self) -> bool {
        self.trabaja() || cuanto_dura(self.hilo.ia, self.medidor.cache()).is_some_and(|dura| self.hace_que_hablo() < dura)
    }

    fn hace_que_hablo(&self) -> Duration {
        Duration::from_secs(ahora().saturating_sub(self.hilo.cuando))
    }

    /// Si se puede limpiar ahora. Si no, por qué, cuando a la persona le sirve saberlo.
    pub(super) fn se_puede_limpiar(&self) -> Result<(), &'static str> {
        let deja_algo = !self.de_fondo.is_empty() || self.agentes.trabajando() > 0;
        if self.limpiando() || !self.permisos.is_empty() || self.de_mudanza || !self.charla.se_ha_hablado() {
            Err("")
        } else if self.hilo.corte.is_some() || self.abierta_en.is_some() || !self.de_camino.vacio() {
            Err("")
        } else if self.sola.ocupada() {
            // El objetivo que persigue es de esta conversación: en otra se perdería.
            Err(t!("Mientras se ocupa de lo que le has dejado no se puede seguir con el contexto limpio."))
        } else if deja_algo {
            Err(t!("Para seguir con el contexto limpio, antes tiene que acabar lo que sigue de fondo."))
        } else if self.motor.is_some() && !self.limpio.dejadas.is_empty() {
            Err(t!("Ha dejado una orden en marcha: hasta que acabe no se puede seguir con el contexto limpio."))
        } else {
            Ok(())
        }
    }

    fn toca_limpiar(&self) -> Toca {
        match self.hilo.lleno {
            Some(lleno) if self.se_puede_limpiar().is_ok() => self.limpio.medida.toca(lleno.tanto(), self.esta_caliente()),
            _ => Toca::No,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Cuándo

    /// Cada vez que dice cuánto lleva.
    pub(super) fn mira_si_limpia(&mut self, tanto: u8, cx: &mut Context<Self>) {
        self.limpio.medida.lleva(tanto);
        // Recién abierto no: puede que solo se quiera leer.
        if self.motor.is_none() {
            return;
        }
        match self.toca_limpiar() {
            Toca::No => {}
            Toca::Espera => self.espera_a_que_se_enfrie(cx),
            Toca::Ya if Largos::puesto(cx).limpia != Manera::Solo => {}
            Toca::Ya if self.trabaja() => self.pide_que_pare(cx),
            // Frío, sale igual de caro al mandarle algo, y puede que no se le mande nada.
            Toca::Ya if self.esta_caliente() => {
                self.pide_la_nota(false, false, cx);
            }
            Toca::Ya => {}
        }
    }

    /// Si lo decide Lup, limpia un poco antes de que se le olvide lo que tiene guardado. Si pregunta, lo pregunta cuando ya
    /// se le ha olvidado.
    fn espera_a_que_se_enfrie(&mut self, cx: &mut Context<Self>) {
        let Some(dura) = cuanto_dura(self.hilo.ia, self.medidor.cache()).filter(|_| !self.trabaja()) else { return };
        let (hace, hablo) = (self.hace_que_hablo(), self.hilo.cuando);
        let falta = match Largos::puesto(cx).limpia {
            Manera::Nunca => return,
            Manera::Solo => antes_de_enfriarse(dura, hace),
            Manera::Pregunta => dura.saturating_sub(hace) + Duration::from_secs(1),
        };
        self.limpio.espera = cx.spawn(async move |este, cx| {
            cx.background_executor().timer(falta).await;
            este.update(cx, |este, cx| {
                let sigue_igual = este.hilo.cuando == hablo && !este.trabaja() && este.toca_limpiar() != Toca::No;
                if sigue_igual && Largos::puesto(cx).limpia == Manera::Solo {
                    este.pide_la_nota(false, false, cx);
                }
                cx.notify();
            })
            .ok();
        });
    }

    /// Antes de mandarle algo que le haría leerlo todo otra vez. Lo que se le ha escrito espera en la cola.
    pub(super) fn limpia_antes(&mut self, cx: &mut Context<Self>) -> bool {
        let toca = Largos::puesto(cx).limpia == Manera::Solo && self.toca_limpiar() == Toca::Ya;
        toca && self.pide_la_nota(false, false, cx)
    }

    /// Cuando lo pide la persona: desde el globo, o al decir que sí.
    pub(super) fn limpia(&mut self, cx: &mut Context<Self>) {
        if self.se_puede_limpiar().is_err() || self.la_tiene_otro(cx) {
            return;
        }
        if self.trabaja() {
            self.pide_que_pare(cx);
        } else {
            self.pide_la_nota(false, false, cx);
            self.lista.update(cx, |lista, cx| lista.scroll_to_end(cx));
        }
    }

    pub(super) fn ahora_no_limpia(&mut self, cx: &mut Context<Self>) {
        self.limpio.medida.ahora_no(self.hilo.lleno.map_or(0, |lleno| lleno.tanto()));
        cx.notify();
    }

    // -----------------------------------------------------------------------------------------
    // Cómo

    /// A las que no leen a mitad se las para cuando acaben un paso, que es un buen sitio.
    fn pide_que_pare(&mut self, cx: &mut Context<Self>) {
        self.charla.para_lup();
        let aviso = self.motor.as_ref().filter(|_| lee_a_mitad(self.hilo.ia)).map(|motor| {
            let id = uuid::Uuid::new_v4().to_string();
            let texto = nota::pide_que_pare(self.hilo.ia);
            motor.dice(Orden::AMitad { id: id.clone(), texto, imagenes: vec![], ya: false });
            id
        });
        self.limpio.fase = Fase::Parando { aviso, leido: false, entre_turnos: false };
        cx.notify();
    }

    /// Cuando no está en nada. `sigue`, si se ha quedado a mitad de algo; `acababa`, si aún no se ha dicho que ha acabado.
    fn pide_la_nota(&mut self, sigue: bool, acababa: bool, cx: &mut Context<Self>) -> bool {
        // Si falla no hay mensaje que volver a mandar.
        self.enviado = Recado::default();
        self.limpio.espera = Task::ready(());
        self.limpio.fase = Fase::Nota { escrito: String::new(), sigue, acababa };
        let va = self.le_manda(Orden::Mensaje { texto: nota::pide(self.hilo.ia), imagenes: vec![] }, cx);
        if !va {
            self.limpio.fase = Fase::Nada;
        }
        cx.notify();
        va
    }

    /// Lo que llega, antes de que lo vea nadie: la nota no es de la conversación, y lo que haga para escribirla tampoco.
    pub(super) fn mientras_limpia(&mut self, suceso: Suceso, cx: &mut Context<Self>) -> Option<Suceso> {
        match &suceso {
            Suceso::Resumido(_) | Suceso::DeNuevo => self.ya_no_hace_falta(),
            Suceso::Cerrado(_) => self.limpio.sin_motor(),
            Suceso::Numero(_) if std::mem::take(&mut self.limpio.sin_mensaje) => return None,
            _ => {}
        }
        match &mut self.limpio.fase {
            Fase::Nada => Some(suceso),
            Fase::Parando { aviso, leido, entre_turnos } => {
                let suyo = |id: &String| aviso.as_ref() == Some(id);
                match &suceso {
                    Suceso::Leido(id) if suyo(id) => {
                        if *entre_turnos {
                            self.limpio.fase = Fase::Nota { escrito: String::new(), sigue: false, acababa: true };
                        } else {
                            *leido = true;
                        }
                        None
                    }
                    // Detrás de haberlo leído lo repite, y no es el número de lo último que ha dicho la persona.
                    Suceso::Numero(id) if suyo(id) => None,
                    Suceso::Devuelto(id) if suyo(id) => {
                        *aviso = None;
                        if *entre_turnos {
                            self.desde = None;
                            self.pide_la_nota(false, true, cx);
                        }
                        None
                    }
                    _ => Some(suceso),
                }
            }
            Fase::QueSiga => Some(suceso),
            fase @ (Fase::Nota { .. } | Fase::Descarta { .. }) => {
                match &suceso {
                    Suceso::Texto(trozo) => {
                        if let Fase::Nota { escrito, .. } = fase {
                            escrito.push_str(trozo);
                        }
                    }
                    Suceso::FinTexto
                    | Suceso::Pensando(_)
                    | Suceso::Herramienta { .. }
                    | Suceso::Resultado { .. }
                    | Suceso::Aparte { .. }
                    | Suceso::Numero(_) => {}
                    Suceso::Permiso(permiso) => {
                        if let Some(motor) = &self.motor {
                            let respuesta = Respuesta::No(t!("Ahora solo la nota, sin usar nada.").into());
                            motor.dice(Orden::Responder { permiso: permiso.clone(), respuesta });
                        }
                    }
                    _ => return Some(suceso),
                }
                None
            }
        }
    }

    /// Ha resumido ella sola, o ha empezado de nuevo: limpiar además sería hacerlo dos veces.
    fn ya_no_hace_falta(&mut self) {
        self.limpio.medida.de_nuevo();
        self.limpio.espera = Task::ready(());
        self.limpio.fase = match std::mem::take(&mut self.limpio.fase) {
            Fase::Nota { sigue, .. } | Fase::Descarta { sigue } => Fase::Descarta { sigue },
            Fase::Parando { aviso: Some(id), leido: false, .. } => {
                if let Some(motor) = &self.motor {
                    motor.dice(Orden::Retira(id));
                }
                Fase::Nada
            }
            Fase::Parando { leido: true, .. } | Fase::QueSiga => Fase::QueSiga,
            Fase::Parando { .. } | Fase::Nada => Fase::Nada,
        };
    }

    /// Lo que llega, ya en la conversación: qué deja en marcha, y el buen sitio para parar a la que no lee a mitad.
    pub(super) fn tras_cada_cosa(&mut self, suceso: &Suceso) {
        match suceso {
            // Claude dice él mismo lo que tiene de fondo.
            Suceso::Herramienta { id, entrada, .. } if self.hilo.ia != Ia::Claude && va_de_fondo(entrada) => {
                self.limpio.dejadas.entry(id.clone()).or_default();
            }
            Suceso::Resultado { id, .. } => {
                // La primera vez solo dice que está en marcha.
                if let Some(veces) = self.limpio.dejadas.get_mut(id) {
                    *veces += 1;
                    if *veces > 1 {
                        self.limpio.dejadas.remove(id);
                    }
                }
                let en_un_buen_sitio = self.limpio.dejadas.is_empty() && pasos_abiertos(&self.charla.piezas).next().is_none();
                if let (Fase::Parando { aviso: None, leido: leido @ false, .. }, Some(motor), true) =
                    (&mut self.limpio.fase, &self.motor, en_un_buen_sitio)
                {
                    *leido = true;
                    motor.dice(Orden::Interrumpir);
                }
            }
            _ => {}
        }
    }

    /// Esc, o «Dejarlo». Lo que hubiera en marcha lo para quien llama.
    pub(super) fn deja_de_limpiar(&mut self) {
        self.limpio.parado = self.trabaja();
        match std::mem::take(&mut self.limpio.fase) {
            Fase::Nada | Fase::QueSiga => {}
            Fase::Parando { aviso, leido, .. } => {
                if let (Some(id), Some(motor), false) = (aviso, &self.motor, leido) {
                    motor.dice(Orden::Retira(id));
                }
                self.limpio.medida.ahora_no(self.hilo.lleno.map_or(0, |lleno| lleno.tanto()));
            }
            Fase::Nota { .. } | Fase::Descarta { .. } => self.limpio.fase = Fase::Descarta { sigue: false },
        }
    }

    /// Al acabar un turno. Devuelve si de lo que viene se encarga esto.
    pub(super) fn acaba_para_limpiar(&mut self, bien: bool, cerrado: bool, cx: &mut Context<Self>) -> bool {
        self.limpio.sin_mensaje = false;
        let parado = std::mem::take(&mut self.limpio.parado);
        let mut escrita = None;
        for (marca, dicho) in self.charla.para_lup() {
            match marca {
                Marca::Nota => escrita = Some(dicho).filter(|dicho| !dicho.trim().is_empty()),
                Marca::Recuerda => self.le_propone(&dicho, cx),
            }
        }
        if bien && !parado && self.hilo.ia != Ia::Claude && !matches!(self.limpio.fase, Fase::Parando { .. }) {
            // Ha acabado de hablar y un paso sigue abierto: se ha quedado en marcha.
            let quedan: Vec<String> = pasos_abiertos(&self.charla.piezas).map(String::from).collect();
            self.limpio.dejadas.extend(quedan.into_iter().map(|id| (id, 1)));
        }
        if cerrado {
            self.limpio.fase = Fase::Nada;
            return false;
        }
        match std::mem::take(&mut self.limpio.fase) {
            Fase::Nada if bien && !parado => match self.toca_limpiar() {
                Toca::Ya if Largos::puesto(cx).limpia == Manera::Solo => self.pide_la_nota(false, true, cx),
                Toca::Espera => {
                    self.espera_a_que_se_enfrie(cx);
                    false
                }
                _ => false,
            },
            Fase::Nada => false,
            Fase::Parando { aviso: Some(id), leido: false, .. } if bien => {
                self.limpio.fase = Fase::Parando { aviso: Some(id), leido: false, entre_turnos: true };
                (self.desde, self.tardo) = (Some(Instant::now()), None);
                self.pasa_a(self.en_marcha(), cx);
                true
            }
            Fase::Parando { leido, .. } if bien && self.de_camino.vacio() => match escrita {
                Some(nota) if leido => {
                    self.sigue_limpio(nota, false, true, false, cx);
                    true
                }
                _ => self.pide_la_nota(leido, !leido, cx),
            },
            Fase::Parando { .. } => false,
            Fase::Nota { escrito, sigue, acababa } if bien => {
                let suya = Some(la_nota(&escrito)).filter(|nota| !nota.trim().is_empty());
                self.con_la_nota(suya, sigue, acababa, cx)
            }
            Fase::Nota { sigue, acababa, .. } => {
                let apurado = self.hilo.lleno.is_some_and(|lleno| lleno.tanto() >= NO_LE_CABE);
                if apurado {
                    return self.con_la_nota(None, sigue, acababa, cx);
                }
                self.ahora_no_limpia(cx);
                false
            }
            Fase::Descarta { sigue: true } | Fase::QueSiga if bien && self.cola.is_empty() => self.que_siga(cx),
            Fase::Descarta { .. } | Fase::QueSiga => {
                self.ahora_no_limpia(cx);
                false
            }
        }
    }

    fn con_la_nota(&mut self, suya: Option<String>, sigue: bool, acababa: bool, cx: &mut Context<Self>) -> bool {
        let de_lup = suya.is_none();
        let Some(nota) = suya.or_else(|| nota::la_de_lup(&self.charla.piezas)) else { return false };
        self.sigue_limpio(nota, de_lup, sigue, acababa, cx);
        true
    }

    /// Ya hay nota: otra conversación, que empieza con ella. La de antes no se borra.
    fn sigue_limpio(&mut self, nota: String, de_lup: bool, sigue: bool, acababa: bool, cx: &mut Context<Self>) {
        let como = Limpieza {
            nota: secretos::tapa(nota.trim()),
            de_lup,
            sesion: self.hilo.sesion.clone(),
            lleno: self.hilo.lleno,
        };
        let pendiente = self.hilo.mudado.take();
        self.suelta_el_motor();
        self.ya_no_se_deshace(cx);
        self.agentes.de_nuevo();
        self.enviado = Recado::default();
        self.pasa(Suceso::DeNuevo, cx);
        if let Some(tramo) = self.hilo.antes.last_mut().filter(|_| self.hilo.ia == Ia::Claude) {
            tramo.limpio = Some(como.clone());
        }
        (self.hilo.sesion, self.hilo.corte) = (None, None);
        let toque = self.charla.aplica(&Suceso::Limpio(como));
        self.repinta(toque, cx);
        self.empieza_sin_saber_nada(cx);
        if let Some(pendiente) = pendiente.filter(|una| self.hilo.mudado.as_ref().is_none_or(|ya| !ya.contains(una.as_str()))) {
            self.hilo.mudado = juntas([self.hilo.mudado.take(), Some(pendiente)]);
        }
        if sigue {
            self.hilo.mudado = juntas([self.hilo.mudado.take(), Some(nota::A_MEDIAS.into())]);
        }
        (self.desde, self.tardo) = (None, None);
        self.guarda(cx);
        self.lista.update(cx, |lista, cx| lista.scroll_to_end(cx));
        cx.emit(AvisoHilo::Cambia);
        match self.cola.pop_front() {
            Some(recado) => self.manda(recado, cx),
            None if sigue => {
                self.empieza_recordando("", cx);
                self.que_siga(cx);
            }
            None => {
                self.pasa_a(if acababa { Estado::Lista } else { Estado::Quieta }, cx);
                if Instaladas::de(self.hilo.ia, cx).is_some() {
                    self.arranca(cx);
                }
            }
        }
    }

    /// Nadie le ha escrito nada: se le dice que siga, y en la conversación no sale.
    fn que_siga(&mut self, cx: &mut Context<Self>) -> bool {
        let texto = self.nota.delante_de(&nota::sigue(self.hilo.ia), &self.hilo);
        self.limpio.sin_mensaje = true;
        self.le_manda(Orden::Mensaje { texto, imagenes: vec![] }, cx)
    }

    /// También a mitad de un encargo, si aprieta.
    fn se_ofrece(&self, cx: &App) -> Option<u8> {
        let toca = Largos::puesto(cx).limpia == Manera::Pregunta && self.toca_limpiar() == Toca::Ya;
        self.hilo.lleno.filter(|_| toca).map(|lleno| lleno.tanto())
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::{la_que_lleva, pasos_abiertos, va_de_fondo};
    use crate::charla::Charla;
    use crate::largos::Limpieza;
    use crate::motor::Suceso;

    fn paso(id: &str) -> Suceso {
        Suceso::Herramienta { id: id.into(), nombre: "Bash".into(), entrada: json!({"command": "npm test"}) }
    }

    #[test]
    fn se_sabe_que_ha_dejado_algo_en_marcha() {
        assert!(va_de_fondo(&json!({"command": "npm run dev", "background": true})));
        assert!(va_de_fondo(&json!({"command": "npm run dev", "run_in_background": true})));
        assert!(!va_de_fondo(&json!({"command": "npm run dev", "background": false})) && !va_de_fondo(&json!("background")));
        let mut charla = Charla::default();
        charla.aplica(&paso("de antes"));
        charla.persona("sigue".into(), 0);
        for id in ["a", "b"] {
            charla.aplica(&paso(id));
        }
        charla.aplica(&Suceso::Resultado { id: "a".into(), texto: "Bien".into(), error: false });
        assert_eq!(pasos_abiertos(&charla.piezas).collect::<Vec<_>>(), ["b"]);
    }

    #[test]
    fn la_nota_que_lleva_es_la_de_la_conversacion_de_ahora() {
        let como = Limpieza { nota: "Pan".into(), de_lup: false, sesion: Some("a".into()), lleno: None };
        let mut charla = Charla::default();
        charla.persona("hola".into(), 0);
        assert_eq!(la_que_lleva(&charla), None);
        charla.aplica(&Suceso::DeNuevo);
        charla.aplica(&Suceso::Limpio(como.clone()));
        charla.persona("sigue".into(), 0);
        assert_eq!(la_que_lleva(&charla), Some(&como));
        charla.aplica(&Suceso::DeNuevo);
        assert_eq!(la_que_lleva(&charla), None);
    }
}
