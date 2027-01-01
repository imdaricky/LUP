// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «Claves y proveedores»: los que tiene puestos la persona, añadir otro y probar que su clave vale.
//!
//! `Contenido` es la pieza, sin marco: vale dentro de otra ventana. `VentanaDeClaves` es ella sola con el suyo.

mod ventana;
mod vista;

pub use ventana::{AvisoClaves, VentanaDeClaves};

use std::rc::Rc;

use gpui_kit::component::input::{Enter, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::*;

use super::catalogo::{self, Hallado};
use super::clave::Clave;
use super::conocidos::CONOCIDOS;
use super::direccion::Direccion;
use super::prueba::{Probado, prueba};
use super::{Claves, Proveedor, almacen};
use crate::flotante::llano;
use crate::guardado;

/// Con muchos que casan, lo que hace falta es escribir más, no una lista más larga.
const HALLADOS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sitio {
    Puestos,
    Anade,
    /// Uno que no está en ninguna lista, con su dirección.
    Otro,
}

#[derive(Debug, Default, PartialEq)]
enum Como {
    #[default]
    Nada,
    Probando,
    Bien(String),
    Mal(String),
}

enum Catalogo {
    SinPedir,
    Pidiendo,
    Hay(Rc<Vec<Hallado>>),
    NoLlega(String),
}

/// Lo que se puede añadir, de arriba abajo.
#[derive(Debug, Clone, PartialEq)]
enum Fila {
    Uno { proveedor: Proveedor, detalle: String },
    /// Está en el catálogo, pero no le vale con una clave.
    PideMas { proveedor: Proveedor },
    Otro,
}

pub struct Contenido {
    foco: FocusHandle,
    sitio: Sitio,
    /// Por cuál se va con el teclado.
    en: usize,
    corre: ScrollHandle,
    /// El que está desplegado.
    abierto: Option<Proveedor>,
    /// Se está escribiendo otra clave para uno que ya la tiene.
    cambia: bool,
    /// Se ha pedido quitarlo, y falta decir que sí.
    quitando: bool,
    como: Como,
    /// Al soltarla, lo que se estuviera probando ya no guarda nada.
    probando: Task<()>,
    clave: Entity<InputState>,
    busca: Entity<InputState>,
    catalogo: Catalogo,
    /// Los de «Otro»: el nombre, la dirección y los modelos.
    nombre: Entity<InputState>,
    direccion: Entity<InputState>,
    modelos: Entity<InputState>,
    _oyen: [Subscription; 6],
}

impl Focusable for Contenido {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.foco.clone()
    }
}

/// Los que casan con lo escrito y aún no están puestos. Sin escribir nada, los más usados. «Otro» está siempre: es lo
/// que se hace si el que se busca no sale.
fn para_anadir(pide: &str, catalogo: &[Hallado], puestos: &[String]) -> Vec<Fila> {
    let falta = |id: &str| !puestos.iter().any(|puesto| puesto == id);
    let casa = |texto: &str| llano(texto).contains(&llano(pide.trim()));
    let mios = CONOCIDOS.iter().filter(|uno| falta(uno.id) && (casa(uno.nombre) || casa(uno.id)));
    let mut filas: Vec<Fila> = mios.map(|uno| Fila::Uno { proveedor: uno.into(), detalle: uno.para.into() }).collect();
    if !pide.trim().is_empty() {
        let otros = catalogo::busca(catalogo, pide).into_iter().filter(|uno| uno.proveedor.conocido().is_none());
        filas.extend(otros.filter(|uno| falta(&uno.proveedor.id)).take(HALLADOS).map(|uno| {
            let proveedor = uno.proveedor.clone();
            if uno.pide_mas {
                return Fila::PideMas { proveedor };
            }
            let detalle = match uno.modelos {
                1 => "Un modelo".into(),
                cuantos => format!("{cuantos} modelos"),
            };
            Fila::Uno { proveedor, detalle }
        }));
    }
    filas.push(Fila::Otro);
    filas
}

/// Los modelos escritos a mano, separados por comas o espacios.
fn separa(escrito: &str) -> Vec<String> {
    escrito.split([',', ' ', ';', '\n']).map(str::trim).filter(|uno| !uno.is_empty()).map(String::from).collect()
}

impl Contenido {
    pub fn nuevo(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cuadro = |pista: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(pista))
        };
        let clave = cx.new(|cx| InputState::new(window, cx).placeholder("Pega aquí tu clave").masked(true));
        let busca = cuadro("Busca entre todos los proveedores", window, cx);
        let nombre = cuadro("Mi servidor", window, cx);
        let direccion = cuadro("https://api.ejemplo.com/v1", window, cx);
        let modelos = cuadro("Si no los dice él: qwen3-coder, glm-5", window, cx);
        let con_intro = |cual: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>| {
            cx.subscribe_in(cual, window, |este, _, suceso: &InputEvent, window, cx| match suceso {
                InputEvent::PressEnter { .. } => este.prueba_y_guarda(false, window, cx),
                // Lo que se dijo era de lo que había escrito antes.
                InputEvent::Change if !matches!(este.como, Como::Probando | Como::Nada) => {
                    este.como = Como::Nada;
                    cx.notify();
                }
                _ => {}
            })
        };
        let _oyen = [
            con_intro(&clave, window, cx),
            con_intro(&nombre, window, cx),
            con_intro(&direccion, window, cx),
            con_intro(&modelos, window, cx),
            cx.subscribe(&busca, |este, _, suceso: &InputEvent, cx| {
                if matches!(suceso, InputEvent::Change) {
                    este.ha_buscado(cx);
                }
            }),
            cx.observe_global::<Claves>(|_, cx| cx.notify()),
        ];
        let sitio = if Claves::puestos(cx).is_empty() { Sitio::Anade } else { Sitio::Puestos };
        let este = Self {
            foco: cx.focus_handle(),
            sitio,
            en: 0,
            corre: ScrollHandle::new(),
            abierto: None,
            cambia: false,
            quitando: false,
            como: Como::Nada,
            probando: Task::ready(()),
            clave,
            busca,
            catalogo: Catalogo::SinPedir,
            nombre,
            direccion,
            modelos,
            _oyen,
        };
        este.foco.focus(window, cx);
        este
    }

    /// Vuelve un paso atrás. `false` si ya no hay dónde volver, y lo que toca es cerrar.
    pub fn escapa(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if std::mem::take(&mut self.quitando) || std::mem::take(&mut self.cambia) {
            self.foco.focus(window, cx);
            cx.notify();
            return true;
        }
        match self.sitio {
            Sitio::Otro => self.va_a(Sitio::Anade, window, cx),
            Sitio::Anade if !Claves::puestos(cx).is_empty() => self.va_a(Sitio::Puestos, window, cx),
            _ => return false,
        }
        true
    }

    fn va_a(&mut self, sitio: Sitio, window: &mut Window, cx: &mut Context<Self>) {
        (self.sitio, self.en) = (sitio, 0);
        self.despliega(None, window, cx);
        self.corre.scroll_to_item(0);
        match sitio {
            Sitio::Anade => self.busca.update(cx, |busca, cx| busca.focus(window, cx)),
            Sitio::Otro => self.nombre.update(cx, |nombre, cx| nombre.focus(window, cx)),
            Sitio::Puestos => self.foco.focus(window, cx),
        }
    }

    /// Enseña uno y recoge el que hubiera. Lo escrito para el otro no se queda.
    fn despliega(&mut self, cual: Option<Proveedor>, window: &mut Window, cx: &mut Context<Self>) {
        self.abierto = cual;
        (self.cambia, self.quitando, self.como) = (false, false, Como::Nada);
        self.probando = Task::ready(());
        self.clave.update(cx, |clave, cx| clave.set_value("", window, cx));
        if self.abierto.is_some() && self.sitio == Sitio::Anade {
            self.clave.update(cx, |clave, cx| clave.focus(window, cx));
        }
        cx.notify();
    }

    fn filas(&self, cx: &App) -> Vec<Fila> {
        let puestos: Vec<String> = Claves::puestos(cx).iter().map(|puesto| puesto.proveedor.id.clone()).collect();
        let hay = if let Catalogo::Hay(hay) = &self.catalogo { &hay[..] } else { &[] };
        para_anadir(&self.busca.read(cx).value(), hay, &puestos)
    }

    /// Solo al buscar se piden los demás, y una vez.
    fn ha_buscado(&mut self, cx: &mut Context<Self>) {
        self.en = 0;
        cx.notify();
        let pedido = matches!(self.catalogo, Catalogo::Pidiendo | Catalogo::Hay(_));
        if pedido || self.busca.read(cx).value().trim().is_empty() {
            return;
        }
        self.catalogo = Catalogo::Pidiendo;
        let trae = cx.background_spawn(async { catalogo::trae(&guardado::sitio()) });
        cx.spawn(async move |este, cx| {
            let hay = trae.await;
            este.update(cx, |este, cx| {
                este.catalogo = hay.map_or_else(Catalogo::NoLlega, |hay| Catalogo::Hay(Rc::new(hay)));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // -----------------------------------------------------------------------------------------
    // El teclado

    fn manda_en_la_lista(&self, window: &Window, cx: &App) -> bool {
        self.foco.is_focused(window) || self.busca.focus_handle(cx).is_focused(window)
    }

    fn mueve(&mut self, atras: bool, window: &Window, cx: &mut Context<Self>) {
        if self.sitio == Sitio::Otro || !self.manda_en_la_lista(window, cx) {
            return;
        }
        cx.stop_propagation();
        let cuantas = match self.sitio {
            // Detrás de todos va «Añadir otro».
            Sitio::Puestos => Claves::puestos(cx).len() + 1,
            _ => self.filas(cx).len(),
        };
        self.en = if atras { self.en.saturating_sub(1) } else { (self.en + 1).min(cuantas - 1) };
        self.corre.scroll_to_item(self.en);
        cx.notify();
    }

    fn intro(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sitio == Sitio::Otro || !self.manda_en_la_lista(window, cx) {
            return;
        }
        cx.stop_propagation();
        self.elige(self.en, window, cx);
    }

    fn elige(&mut self, en: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.en = en;
        if self.sitio == Sitio::Puestos {
            match Claves::puestos(cx).get(en).map(|puesto| puesto.proveedor.clone()) {
                Some(suyo) => self.pliega_o_despliega(suyo, window, cx),
                None => self.va_a(Sitio::Anade, window, cx),
            }
            return;
        }
        match self.filas(cx).get(en) {
            Some(Fila::Uno { proveedor, .. }) => self.pliega_o_despliega(proveedor.clone(), window, cx),
            Some(Fila::PideMas { proveedor }) => {
                let nombre = proveedor.nombre.clone();
                self.va_a(Sitio::Otro, window, cx);
                self.nombre.update(cx, |cuadro, cx| cuadro.set_value(nombre, window, cx));
            }
            Some(Fila::Otro) => self.va_a(Sitio::Otro, window, cx),
            None => {}
        }
    }

    fn pliega_o_despliega(&mut self, cual: Proveedor, window: &mut Window, cx: &mut Context<Self>) {
        let ya = self.abierto.as_ref().is_some_and(|abierto| abierto.id == cual.id);
        self.despliega((!ya).then_some(cual), window, cx);
    }

    // -----------------------------------------------------------------------------------------
    // Probar, guardar y quitar

    /// El que hay delante: el desplegado o el que se está escribiendo.
    fn el_de_delante(&self, cx: &App) -> Result<Proveedor, String> {
        if self.sitio != Sitio::Otro {
            return self.abierto.clone().ok_or_else(String::new);
        }
        let direccion = Direccion::a_mano(&self.direccion.read(cx).value()).map_err(|porque| porque.dicho().to_string())?;
        let nombre = self.nombre.read(cx).value().trim().to_string();
        let nombre = if nombre.is_empty() { direccion.servidor.clone() } else { nombre };
        let suyo = Proveedor::a_mano(&nombre, &direccion, separa(&self.modelos.read(cx).value()));
        match Claves::de(&suyo.id, cx) {
            Some(otro) => Err(format!("Ya tienes uno que se llama «{}». Ponle otro nombre.", otro.proveedor.nombre)),
            None => Ok(suyo),
        }
    }

    fn la_escrita(&self, proveedor: &Proveedor, cx: &App) -> Result<Option<Clave>, String> {
        let escrita = self.clave.read(cx).value();
        match Clave::nueva(&escrita) {
            Some(clave) => Ok(Some(clave)),
            None if !escrita.trim().is_empty() => Err("Esa clave lleva espacios o letras raras en medio. Cópiala otra vez.".into()),
            None if proveedor.necesita_clave() => Err("Falta la clave. Se saca en su página y se pega aquí.".into()),
            None => Ok(None),
        }
    }

    /// Prueba lo que hay escrito y, si vale, lo guarda. `sin_probar` es que la persona lo quiere guardar igual.
    fn prueba_y_guarda(&mut self, sin_probar: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.como == Como::Probando {
            return;
        }
        let lo_escrito = self.el_de_delante(cx).and_then(|uno| Ok((self.la_escrita(&uno, cx)?, uno)));
        cx.notify();
        let (clave, proveedor) = match lo_escrito {
            Ok(escrito) => escrito,
            Err(porque) => return self.como = Como::Mal(porque),
        };
        if sin_probar {
            let dice = "Guardada. No se ha probado: si no vale, se verá al usarla.".into();
            return self.guarda(proveedor, clave, Probado { dice, modelos: vec![] }, window, cx);
        }
        self.como = Como::Probando;
        let prueba = cx.background_spawn(async move {
            let probado = prueba_con_precios(&proveedor, clave.as_ref());
            (proveedor, clave, probado)
        });
        self.probando = cx.spawn_in(window, async move |este, cx| {
            let (proveedor, clave, probado) = prueba.await;
            este.update_in(cx, |este, window, cx| match probado {
                Ok(probado) => este.guarda(proveedor, clave, probado, window, cx),
                Err(porque) => {
                    este.como = Como::Mal(porque);
                    cx.notify();
                }
            })
            .ok();
        });
    }

    fn guarda(&mut self, proveedor: Proveedor, clave: Option<Clave>, probado: Probado, window: &mut Window, cx: &mut Context<Self>) {
        let modelos = (!probado.modelos.is_empty()).then_some(probado.modelos);
        if let Err(porque) = Claves::pon(proveedor.clone(), clave.as_ref(), modelos, cx) {
            self.como = Como::Mal(porque);
            return cx.notify();
        }
        for cuadro in [&self.nombre, &self.direccion, &self.modelos, &self.busca] {
            cuadro.update(cx, |cuadro, cx| cuadro.set_value("", window, cx));
        }
        // Se queda a la vista, con lo que ha salido.
        let en = Claves::puestos(cx).iter().position(|puesto| puesto.proveedor.id == proveedor.id).unwrap_or(0);
        (self.sitio, self.en) = (Sitio::Puestos, en);
        self.despliega(Some(proveedor), window, cx);
        self.como = Como::Bien(probado.dice);
        self.corre.scroll_to_item(en);
        self.foco.focus(window, cx);
    }

    /// Uno que ya está puesto, con la clave que tiene guardada.
    fn prueba_otra_vez(&mut self, cx: &mut Context<Self>) {
        let Some(proveedor) = self.abierto.clone().filter(|_| self.como != Como::Probando) else { return };
        self.como = Como::Probando;
        cx.notify();
        let prueba = cx.background_spawn(async move {
            let clave = almacen::lee(&proveedor.id);
            let probado = if clave.is_none() && proveedor.necesita_clave() {
                Err("Su clave ya no está en Windows. Ponla otra vez.".into())
            } else {
                prueba_con_precios(&proveedor, clave.as_ref())
            };
            (proveedor.id, probado)
        });
        self.probando = cx.spawn(async move |este, cx| {
            let (id, probado) = prueba.await;
            este.update(cx, |este, cx| {
                este.como = match probado {
                    Ok(probado) => {
                        if !probado.modelos.is_empty() {
                            Claves::trae_modelos(&id, probado.modelos, cx);
                        }
                        Como::Bien(probado.dice)
                    }
                    Err(porque) => Como::Mal(porque),
                };
                cx.notify();
            })
            .ok();
        });
    }

    fn escribe_otra(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.cambia, self.quitando, self.como) = (true, false, Como::Nada);
        self.clave.update(cx, |clave, cx| clave.focus(window, cx));
        cx.notify();
    }

    fn quita(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(suyo) = self.abierto.clone() else { return };
        if let Err(porque) = Claves::quita(&suyo.id, cx) {
            (self.quitando, self.como) = (false, Como::Mal(porque));
            return cx.notify();
        }
        let sitio = if Claves::puestos(cx).is_empty() { Sitio::Anade } else { Sitio::Puestos };
        self.va_a(sitio, window, cx);
    }
}

/// Lo que cuestan no lo dicen casi ninguno. Si se ha buscado alguna vez en el catálogo, de ahí sale.
fn prueba_con_precios(proveedor: &Proveedor, clave: Option<&Clave>) -> Result<Probado, String> {
    let mut probado = prueba(proveedor, clave)?;
    catalogo::pon_precios(&guardado::sitio(), &proveedor.id, &mut probado.modelos);
    Ok(probado)
}

#[cfg(test)]
mod pruebas {
    use super::{CONOCIDOS, Fila, Hallado, Proveedor, para_anadir, separa};

    fn nombres(filas: &[Fila]) -> Vec<&str> {
        let nombre = |fila: &Fila| match fila {
            Fila::Uno { proveedor, .. } | Fila::PideMas { proveedor } => proveedor.nombre.clone().leak() as &str,
            Fila::Otro => "Otro",
        };
        filas.iter().map(nombre).collect()
    }

    fn hallado(id: &str, nombre: &str, pide_mas: bool) -> Hallado {
        let proveedor = Proveedor::del_catalogo(id, nombre, Some("https://a.b/v1".into()), Some("X_KEY".into()), None);
        Hallado { proveedor, modelos: 2, pide_mas, precios: Default::default() }
    }

    #[test]
    fn sin_buscar_salen_los_mas_usados_que_faltan_y_otro() {
        let filas = para_anadir("", &[hallado("novita-ai", "NovitaAI", false)], &["openrouter".into()]);
        assert_eq!(filas.len(), CONOCIDOS.len(), "falta uno, que ya está puesto, y sobra «Otro»");
        assert_eq!((nombres(&filas)[0], filas.last()), ("Vercel AI Gateway", Some(&Fila::Otro)));
    }

    #[test]
    fn buscando_salen_los_del_catalogo_sin_repetir() {
        let catalogo = [hallado("groq", "Groq", false), hallado("novita-ai", "NovitaAI", false), hallado("azure", "Azure", true)];
        assert_eq!(nombres(&para_anadir("groq", &catalogo, &[])), ["Groq", "Otro"]);
        assert_eq!(nombres(&para_anadir("NOVITA", &catalogo, &[])), ["NovitaAI", "Otro"]);
        assert!(matches!(para_anadir("azu", &catalogo, &[])[0], Fila::PideMas { .. }));
        assert_eq!(nombres(&para_anadir("novita", &catalogo, &["novita-ai".into()])), ["Otro"]);
    }

    #[test]
    fn los_modelos_a_mano_se_separan_como_se_escriban() {
        assert_eq!(separa(" qwen3, glm-5  kimi;\n"), ["qwen3", "glm-5", "kimi"]);
        assert_eq!(separa("  "), Vec::<String>::new());
    }
}
