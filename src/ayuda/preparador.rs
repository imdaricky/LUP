//! El botón del lobo junto al de mandar y la tarjeta con la petición que propone. Vale igual en un chat que al empezar
//! uno. Aquí no se manda nada: se pone en el cuadro si la persona lo pide, y puede volver a lo suyo.

use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::peticion::{Propuesta, con_cual, no_se_puede};
use super::{Ayuda, prepara, tarjeta};
use crate::guardado::Gusto;
use crate::historial::Dicho;
use crate::ias::Ia;
use crate::marca::{self, Cara};
use crate::motor::Capacidades;
use crate::tema::ConTintes as _;

/// Con tantas letras, casi siempre dictadas, se nota que ordenarla ayuda: ahí se ofrece, una sola vez.
const LARGA: usize = 700;

pub enum AvisoPreparador {
    /// Ponerla en el cuadro. Con el modelo, solo si se ha pedido así.
    Usa { texto: String, modelo: Option<(String, Option<String>)> },
    /// Dejarlo como estaba.
    Vuelve { texto: String, gusto: Option<Gusto> },
    /// Se le ha dicho que sí a lo que ofrecía: hace falta lo que hay escrito.
    Pide,
}

#[derive(Default)]
enum Como {
    #[default]
    Nada,
    EnElLo,
    Propone(Propuesta),
    NoPuede(String),
    /// Ya está en el cuadro. Lo que había antes, por si se quiere volver.
    Puesta { texto: String, gusto: Option<Gusto> },
}

impl Como {
    /// Con lo que vale si van esas. El modelo que propone era para otra; volver al que había, si esa sigue, sí se puede.
    fn si_van(mut self, esas: &[Ia]) -> Self {
        match &mut self {
            Self::Propone(propuesta) => propuesta.modelo = None,
            Self::Puesta { gusto, .. } => _ = gusto.take_if(|gusto| !esas.contains(&gusto.ia)),
            _ => {}
        }
        self
    }
}

#[derive(Default)]
pub struct Preparador {
    como: Como,
    /// Los modelos entre los que elige.
    sabe: Arc<Capacidades>,
    /// Si lo que propone es lo que ya hay puesto, no se dice como si fuera un cambio.
    ya_va_con: Option<(String, Option<String>)>,
    /// Lo que se pidió antes ya no interesa.
    vez: u64,
    /// Las que van, si han cambiado desde que se pidió: el texto vale igual, pero el modelo era para las de antes.
    van_otras: Option<Vec<Ia>>,
}

impl EventEmitter<AvisoPreparador> for Preparador {}

/// Lo que hace falta para prepararla.
pub struct Borrador {
    pub escrito: String,
    pub antes: Vec<Dicho>,
    /// Vacío si se le va a mandar a varias a la vez: entonces no se propone modelo.
    pub sabe: Arc<Capacidades>,
    pub ya_va_con: Option<(String, Option<String>)>,
}

/// Si se le ofrece a quien nunca lo ha usado: una vez, con algo largo escrito y con Claude puesto.
fn se_ofrece(ayuda: &Ayuda, letras: usize, con_claude: bool) -> bool {
    !ayuda.peticion && !ayuda.peticion_ofrecida && con_claude && letras >= LARGA
}

/// Si no dice cuánto pensar, vale con que sea el mismo modelo.
fn ya_es_ese(propuesto: &(String, Option<String>), puesto: Option<&(String, Option<String>)>) -> bool {
    puesto.is_some_and(|puesto| puesto.0 == propuesto.0 && (propuesto.1.is_none() || propuesto.1 == puesto.1))
}

impl Preparador {
    pub fn pide(&mut self, borrador: Borrador, cx: &mut Context<Self>) {
        let Borrador { escrito, antes, sabe, ya_va_con } = borrador;
        self.vez += 1;
        (self.sabe, self.ya_va_con, self.van_otras) = (sabe, ya_va_con, None);
        cx.notify();
        if let Some(porque) = no_se_puede(&escrito) {
            self.como = Como::NoPuede(porque.into());
            return;
        }
        let quien = match Ayuda::quien(cx) {
            Ok(quien) => quien,
            Err(porque) => return self.como = Como::NoPuede(porque),
        };
        self.como = Como::EnElLo;
        let (vez, ayuda, sabe) = (self.vez, Ayuda::puesta(cx), self.sabe.clone());
        let pide = cx.background_spawn(async move { prepara(&quien, &ayuda, &escrito, &antes, &sabe.modelos) });
        cx.spawn(async move |este, cx| {
            let traido = pide.await;
            este.update(cx, |este, cx| {
                // Aunque ya no interese, se ha gastado.
                Ayuda::cambia(cx, |ayuda| ayuda.apunta(&traido));
                if este.vez == vez {
                    este.como = match traido {
                        Ok(traido) => traido.que.map_or_else(
                            || Como::NoPuede("No le ha salido una petición que valga. Lo tuyo sigue en el cuadro.".into()),
                            Como::Propone,
                        ),
                        Err(porque) => Como::NoPuede(porque),
                    };
                    if let Some(esas) = &este.van_otras {
                        este.como = std::mem::take(&mut este.como).si_van(esas);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Ya está puesta. Se guarda lo que había para poder volver.
    pub fn ha_puesto(&mut self, texto: String, gusto: Option<Gusto>, cx: &mut Context<Self>) {
        self.como = Como::Puesta { texto, gusto };
        cx.notify();
    }

    /// Se han elegido otras IA: lo que proponga de texto sigue valiendo, y el modelo no.
    pub fn van_otras(&mut self, esas: &[Ia], cx: &mut Context<Self>) {
        self.van_otras = Some(esas.to_vec());
        self.como = std::mem::take(&mut self.como).si_van(esas);
        cx.notify();
    }

    /// Deja de enseñar nada. Devuelve si había algo que quitar.
    pub fn olvida(&mut self, cx: &mut Context<Self>) -> bool {
        self.vez += 1;
        let habia = !matches!(std::mem::take(&mut self.como), Como::Nada);
        if habia {
            cx.notify();
        }
        habia
    }

    /// El botón, si la persona lo ha encendido.
    pub fn boton(cx: &App) -> Option<Button> {
        const DICE: &str = "Ordenar lo escrito con el lobo. No se manda nada";
        Ayuda::puesta(cx).peticion.then(|| {
            Button::new("ordena-la-peticion")
                .ghost()
                .small()
                .child(marca::lobo(18., Cara::Tranquila, cx))
                .tooltip(DICE)
                .accessibility_label(DICE)
        })
    }

    /// Lo que se enseña encima del cuadro, con `letras` ya escritas en él.
    pub fn tarjeta(este: &Entity<Self>, letras: usize, cx: &mut App) -> Option<AnyElement> {
        let ayuda = Ayuda::puesta(cx);
        let cierra = |nombre| {
            let este = este.clone();
            let al_cerrar = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                este.update(cx, |este, cx| {
                    este.olvida(cx);
                });
            };
            (nombre, Box::new(al_cerrar) as Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>)
        };
        let avisa = |boton: Button, que: fn(&mut Self, &mut Context<Self>)| {
            let este = este.clone();
            boton.on_click(move |_, _, cx| este.update(cx, que)).into_any_element()
        };
        Some(match &este.read(cx).como {
            Como::Nada => {
                if !se_ofrece(&ayuda, letras, Ayuda::se_puede(cx)) {
                    return None;
                }
                let dicho = format!(
                    "¿Te la ordeno antes de mandarla? La lee {}, y no se manda hasta que tú quieras.",
                    ayuda.de_quien()
                );
                let prueba = avisa(Button::new("prueba-a-ordenar").xsmall().outline().label("Ordénala"), |_, cx| {
                    Ayuda::cambia(cx, |ayuda| (ayuda.peticion, ayuda.peticion_ofrecida) = (true, true));
                    cx.emit(AvisoPreparador::Pide);
                });
                let no = Box::new(|_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    Ayuda::cambia(cx, |ayuda| ayuda.peticion_ofrecida = true);
                });
                tarjeta::linea(dicho, vec![prueba], ("No, gracias", no), cx)
            }
            Como::EnElLo => tarjeta::linea("El lobo la está ordenando…", vec![], cierra("Dejarlo (Esc)"), cx),
            Como::NoPuede(porque) => tarjeta::linea(porque.clone(), vec![], cierra("Cerrar (Esc)"), cx),
            Como::Puesta { .. } => {
                let vuelve = avisa(Button::new("vuelve-a-lo-mio").xsmall().outline().label("Volver a lo mío"), |este, cx| {
                    if let Como::Puesta { texto, gusto } = std::mem::take(&mut este.como) {
                        cx.emit(AvisoPreparador::Vuelve { texto, gusto });
                    }
                    cx.notify();
                });
                tarjeta::linea("Es la del lobo. Cámbiala o mándala con Intro.", vec![vuelve], cierra("Cerrar (Esc)"), cx)
            }
            Como::Propone(propuesta) => {
                let (propuesta, suyo) = (propuesta.clone(), este.read(cx));
                let otro = propuesta.modelo.as_ref().filter(|modelo| !ya_es_ese(modelo, suyo.ya_va_con.as_ref()));
                let otro = otro.map(|modelo| con_cual(modelo, &suyo.sabe));
                let dentro = lo_que_propone(&propuesta, otro.as_deref(), cx);
                let botones = los_botones(este, otro);
                tarjeta::hoja("Así la pediría el lobo", dentro, Some(botones), cierra("").1, cx)
            }
        })
    }

    fn usa(&mut self, con_modelo: bool, cx: &mut Context<Self>) {
        if let Como::Propone(propuesta) = std::mem::take(&mut self.como) {
            cx.emit(AvisoPreparador::Usa { texto: propuesta.texto, modelo: propuesta.modelo.filter(|_| con_modelo) });
        }
        cx.notify();
    }
}

fn lo_que_propone(propuesta: &Propuesta, otro: Option<&str>, cx: &App) -> Div {
    let t = cx.t();
    let porque = otro.map(|otro| match propuesta.porque.trim_end_matches('.') {
        "" => format!("La haría con {otro}."),
        porque => format!("La haría con {otro}: {porque}."),
    });
    let falta = (!propuesta.falta.is_empty()).then(|| format!("Ojo: ya no nombra {}.", propuesta.falta.join(", ")));
    div()
        .v_flex()
        .gap_2()
        .child(div().v_flex().children(propuesta.texto.lines().map(|linea| {
            // Un renglón vacío también ocupa: separa los párrafos.
            div().min_h(rems(0.7)).child(linea.to_string())
        })))
        .children(falta.map(|dicho| div().font_weight(FontWeight::MEDIUM).child(dicho)))
        .children(porque.map(|dicho| div().text_color(t.lana_tenue()).child(dicho)))
}

fn los_botones(este: &Entity<Preparador>, otro: Option<String>) -> Div {
    let usa = |boton: Button, con_modelo| {
        let este = este.clone();
        boton.small().on_click(move |_, _, cx| este.update(cx, |este, cx| este.usa(con_modelo, cx)))
    };
    let con_otro = otro.is_some();
    let entera = otro.map_or("Usarla".into(), |otro| format!("Usarla con {otro}"));
    div()
        .h_flex()
        .flex_wrap()
        .gap_2()
        .child(usa(Button::new("usa-la-del-lobo").primary().label(entera), con_otro))
        .when(con_otro, |fila| fila.child(usa(Button::new("solo-el-texto").ghost().label("Solo el texto"), false)))
}

#[cfg(test)]
mod pruebas {
    use super::{Ayuda, Como, LARGA, Propuesta, se_ofrece, ya_es_ese};
    use crate::guardado::Gusto;
    use crate::ias::Ia;

    #[test]
    fn al_elegir_otra_ia_se_queda_el_texto_y_no_el_modelo() {
        let propuesta = Propuesta { texto: "Quita el helado".into(), modelo: Some(("opus".into(), None)), porque: String::new(), falta: vec![] };
        let Como::Propone(queda) = Como::Propone(propuesta).si_van(&[Ia::OpenCode]) else { panic!() };
        assert_eq!((queda.texto.as_str(), queda.modelo), ("Quita el helado", None));
        // Volver a lo suyo no le cambia el modelo a la que ya no va. Si solo se ha añadido otra, sí.
        let vuelve = |esas: &[Ia]| {
            let puesta = Como::Puesta { texto: "a ver".into(), gusto: Some(Gusto::de_serie(Ia::Claude)) };
            let Como::Puesta { texto, gusto } = puesta.si_van(esas) else { panic!() };
            (texto, gusto.is_some())
        };
        assert_eq!(vuelve(&[Ia::OpenCode]), ("a ver".into(), false));
        assert_eq!(vuelve(&[Ia::Claude, Ia::Codex]), ("a ver".into(), true));
    }

    #[test]
    fn el_que_ya_esta_puesto_no_es_un_cambio() {
        let con = |modelo: &str, nivel: Option<&str>| (modelo.to_string(), nivel.map(String::from));
        let puesto = con("opus", Some("high"));
        assert!(ya_es_ese(&con("opus", None), Some(&puesto)) && ya_es_ese(&puesto, Some(&puesto)));
        assert!(!ya_es_ese(&con("opus", Some("low")), Some(&puesto)) && !ya_es_ese(&con("haiku", None), Some(&puesto)));
        assert!(!ya_es_ese(&puesto, None));
    }

    #[test]
    fn se_ofrece_una_vez_y_solo_con_algo_largo() {
        let ayuda = Ayuda::default();
        assert!(se_ofrece(&ayuda, LARGA, true) && !se_ofrece(&ayuda, LARGA - 1, true) && !se_ofrece(&ayuda, LARGA, false));
        assert!(!se_ofrece(&Ayuda { peticion: true, ..Ayuda::default() }, LARGA, true));
        let mut vista = Ayuda::default();
        vista.ya_lo_ha_visto();
        assert!(!se_ofrece(&vista, LARGA, true));
    }
}
