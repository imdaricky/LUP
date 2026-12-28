//! Quien va apuntando cómo estaban los archivos mientras la IA trabaja. Lee y escribe en el disco, así que va aparte y de
//! una cosa en una, en el orden en que pasan.

use gpui_kit::App;
use smol::channel::Sender;

use super::super::Conversacion;
use crate::guardado;
use crate::ias::Habla;
use crate::motor::Suceso;
use crate::volver::diario::Diario;

type Encargo = Box<dyn FnOnce(&mut Diario) + Send>;

pub struct Apuntador(Sender<Encargo>);

impl Apuntador {
    fn nuevo(hilo: u64, cx: &App) -> Self {
        let (manda, llegan) = smol::channel::unbounded::<Encargo>();
        cx.background_executor()
            .spawn(async move {
                let mut diario = None;
                while let Ok(encargo) = llegan.recv().await {
                    encargo(diario.get_or_insert_with(|| Diario::abre(&guardado::sitio(), hilo)));
                }
            })
            .detach();
        Self(manda)
    }

    pub fn haz(&self, encargo: impl FnOnce(&mut Diario) + Send + 'static) {
        self.0.try_send(Box::new(encargo)).ok();
    }
}

impl Conversacion {
    /// Claude guarda él cómo estaban los archivos.
    pub(in crate::conversacion) fn lleva_diario(&self) -> bool {
        self.hilo.ia.ficha().habla != Habla::Claude
    }

    pub(in crate::conversacion) fn apuntador(&mut self, cx: &App) -> &Apuntador {
        let hilo = self.hilo.id;
        self.apuntador.get_or_insert_with(|| Apuntador::nuevo(hilo, cx))
    }

    /// Se le acaba de mandar un mensaje. Las de la lengua común no le ponen número: se lo pone Lup, para poder volver a él.
    pub(in crate::conversacion) fn empieza_a_apuntar(&mut self, cx: &App) {
        if matches!(self.hilo.ia.ficha().habla, Habla::Comun(_)) {
            let numero = Suceso::Numero(uuid::Uuid::new_v4().to_string());
            self.apunta_lo_que_hace(&numero, cx);
            self.charla.aplica(&numero);
        }
    }

    pub(in crate::conversacion) fn apunta_lo_que_hace(&mut self, suceso: &Suceso, cx: &App) {
        if !self.lleva_diario() {
            return;
        }
        match suceso {
            Suceso::Numero(numero) => {
                let numero = numero.clone();
                self.apuntador(cx).haz(move |diario| diario.mensaje(&numero));
            }
            Suceso::Herramienta { id, nombre, entrada } => {
                let (id, nombre, entrada, carpeta) = (id.clone(), nombre.clone(), entrada.clone(), self.hilo.proyecto.clone());
                self.apuntador(cx).haz(move |diario| diario.va_a(&id, &nombre, &entrada, &carpeta));
            }
            Suceso::Resultado { id, error, .. } => {
                let (id, error) = (id.clone(), *error);
                self.apuntador(cx).haz(move |diario| diario.hecho(&id, error));
            }
            Suceso::FinTurno { .. } | Suceso::Cerrado(_) => self.apuntador(cx).haz(|diario| diario.acaba()),
            _ => {}
        }
    }

    /// Trabaja ahora en otra carpeta: lo apuntado es de la de antes.
    pub(in crate::conversacion) fn olvida_lo_apuntado(&mut self, cx: &App) {
        if self.lleva_diario() {
            self.apuntador(cx).haz(|diario| diario.olvida());
        }
    }
}
