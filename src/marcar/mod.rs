// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Marcar con el ratón y copiar cualquier texto de una vista, también de un mensaje a otro.
//!
//! La librería sabe marcar, pero pierde lo marcado en cuanto el mensaje donde se empezó sale de la pantalla: de
//! una conversación larga solo está pintado lo que se ve. Aquí se apunta en qué letra de qué texto empieza y
//! acaba, y al copiar se vuelve a dibujar lo de en medio, sin pintarlo, para leer sus textos. Así lo que se
//! copia es siempre lo que se enseña.

mod pintado;
mod texto;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::AutoScroll;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Copy, SelectAll};
use gpui_kit::component::menu::{ContextMenu, ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::text::{RangeHighlight, TextView, TextViewState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::*;

use crate::idioma::t;
use crate::piezas::boton;
use crate::tema::ConTintes as _;
pub use pintado::{Resalte, Texto, funde};
use pintado::{Como, Pintado, Toque, distancia};
pub use texto::a_la_vista;
use texto::{Modo, Punto, Sitio, TODO, alrededor, corrido, junta, parte};

/// El contexto de teclado de lo que se puede marcar.
pub const CONTEXTO: &str = "Marcable";
/// Con menos que esto, el ratón ha temblado al hacer clic: no se está marcando.
const TEMBLOR: f64 = 3.;
/// Cada cuánto se desplaza la lista con el ratón en un borde.
const EMPUJON: Duration = Duration::from_millis(16);
/// Por dentro del borde de la lista hay este hueco sin nada: ni el tirador que separa las columnas ni una caja que se
/// desplace por su cuenta.
const ORILLA: Pixels = px(10.);
/// Lo que dura el aviso de que se ha copiado.
const AVISO: Duration = Duration::from_millis(1400);

pub fn teclas() -> [KeyBinding; 1] {
    [KeyBinding::new("ctrl-a", SelectAll, Some(CONTEXTO))]
}

/// Un hueco en el que se marca con el ratón. En una lista, al marcar cerca del borde se va desplazando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zona {
    Lista,
    Fija,
}

type Dibuja = Rc<dyn Fn(RangeInclusive<usize>, &mut Window, &mut App)>;

/// Lo marcado en una vista. Se reparte sin problema: todas las copias son la misma.
#[derive(Clone)]
pub struct Marcado(Rc<RefCell<Dentro>>);

struct Dentro {
    vista: EntityId,
    foco: FocusHandle,
    /// Dibuja otra vez esas piezas, para leer sus textos.
    dibuja: Dibuja,
    /// El sitio que le toca al próximo texto.
    sigue: Sitio,
    /// Los textos que van saliendo, solo mientras se leen.
    leido: Option<Vec<(Sitio, Dicho)>>,
    /// Lo que hay en la pantalla.
    pintado: Vec<Pintado>,
    zonas: Vec<(Zona, Bounds<Pixels>)>,
    /// La parte que ya se ha mandado marcar en cada texto con formato.
    resaltado: HashMap<EntityId, Range<usize>>,
    tramo: Option<Range<Punto>>,
    /// Donde se empezó a marcar, y de qué en qué se va.
    ancla: (Range<Punto>, Modo),
    arrastra: bool,
    /// Desde que se bajó el botón, el ratón se ha movido.
    movido: bool,
    bajado: Point<Pixels>,
    raton: Point<Pixels>,
    empuja: bool,
    copiado: Option<Copiado>,
    veces: usize,
}

/// Lo último que se ha copiado, mientras se avisa: con qué botón o, si no ha sido con uno, en qué sitio.
#[derive(Clone, PartialEq)]
enum Copiado {
    Boton(SharedString),
    Sitio(Point<Pixels>),
}

impl Dentro {
    /// Con el botón apretado, el ratón ya se ha movido lo bastante.
    fn marcando(&self) -> bool {
        self.arrastra && self.movido
    }
}

enum Dicho {
    Llano(SharedString),
    Formato(Entity<TextViewState>, String),
}

impl Dicho {
    /// Un texto largo recién llegado puede no estar listo: mientras, vale el que se escribió.
    fn se_ve(&self, cx: &App) -> String {
        match self {
            Dicho::Llano(texto) => texto.to_string(),
            Dicho::Formato(estado, escrito) => {
                let visto = estado.read(cx).rendered_text();
                if visto.source() == escrito { visto.as_str().to_string() } else { escrito.clone() }
            }
        }
    }

    fn saca(&self, cual: Range<usize>, cx: &App) -> String {
        let texto = self.se_ve(cx);
        let cual = texto.floor_char_boundary(cual.start)..texto.floor_char_boundary(cual.end);
        match self {
            Dicho::Formato(estado, escrito) if texto != *escrito => {
                let visto = estado.read(cx).rendered_text();
                let arreglos = texto::arreglos(escrito, &texto, |rango| visto.range_for_source(rango));
                texto::saca(&texto, cual, &arreglos)
            }
            _ => texto[cual].to_string(),
        }
    }
}

/// Un texto de la vista, con su sitio, listo para dibujarse entero o por partes.
#[derive(Clone)]
pub struct Trozo {
    marcado: Marcado,
    sitio: Sitio,
    largo: usize,
    parte: Option<Range<usize>>,
}

impl Trozo {
    /// Dibuja lo que hay a partir de ese byte.
    pub fn pinta(&self, desde: usize, escrito: impl Into<SharedString>, cx: &App) -> Texto {
        self.pinta_con(desde, escrito, vec![], cx)
    }

    /// Lo mismo con colores contados en el texto tal como es, y no como se ve.
    pub fn pinta_en_crudo(&self, desde: usize, escrito: impl Into<SharedString>, colores: &[Resalte], cx: &App) -> Texto {
        let escrito = escrito.into();
        let se_ve = |(cual, como): &Resalte| (texto::se_ve_en(&escrito, cual.start)..texto::se_ve_en(&escrito, cual.end), *como);
        let colores = colores.iter().map(se_ve).collect();
        self.pinta_con(desde, escrito, colores, cx)
    }

    /// Lo mismo con colores, contados sobre lo que se ve (`a_la_vista`). Lo marcado se ve igual por encima.
    pub fn pinta_con(
        &self,
        desde: usize,
        escrito: impl Into<SharedString>,
        colores: Vec<(Range<usize>, HighlightStyle)>,
        cx: &App,
    ) -> Texto {
        let escrito = escrito.into();
        let en_este = |byte: usize| {
            let byte = escrito.floor_char_boundary(byte.saturating_sub(desde));
            texto::se_ve_en(&escrito, byte)
        };
        let marcado = self.parte.as_ref().map(|parte| en_este(parte.start)..en_este(parte.end));
        // La letra tenue no se leería sobre el azul.
        let como = HighlightStyle {
            background_color: Some(cx.theme().selection),
            color: Some(cx.t().lana()),
            ..HighlightStyle::default()
        };
        let marcado = marcado.filter(|marcado| !marcado.is_empty()).map(|marcado| (marcado, como));
        let dibujo =
            StyledText::new(texto::a_la_vista(&escrito)).with_highlights(combine_highlights(colores, marcado));
        Texto {
            marcado: self.marcado.clone(),
            sitio: self.sitio,
            largo: self.largo,
            desde,
            escrito,
            dibujo,
            con_mano: false,
        }
    }
}

impl Marcado {
    /// `dibuja` vuelve a dibujar unas piezas de la vista. No puede llamarse con la vista a medio cambiar: por
    /// eso aquí todo lo que lee textos va fuera de ella.
    pub fn nuevo<V: 'static>(
        cx: &mut Context<V>,
        dibuja: impl Fn(&mut V, RangeInclusive<usize>, &mut Window, &mut Context<V>) + 'static,
    ) -> Self {
        let vista = cx.weak_entity();
        let dibuja = move |piezas: RangeInclusive<usize>, window: &mut Window, cx: &mut App| {
            vista.update(cx, |vista, cx| dibuja(vista, piezas, window, cx)).ok();
        };
        Self(Rc::new(RefCell::new(Dentro {
            vista: cx.entity_id(),
            foco: cx.focus_handle(),
            dibuja: Rc::new(dibuja),
            sigue: TODO.start.sitio,
            leido: None,
            pintado: vec![],
            zonas: vec![],
            resaltado: HashMap::new(),
            tramo: None,
            ancla: (TODO.start..TODO.start, Modo::Letra),
            arrastra: false,
            movido: false,
            bajado: Point::default(),
            raton: Point::default(),
            empuja: false,
            copiado: None,
            veces: 0,
        })))
    }

    // -----------------------------------------------------------------------------------------
    // Al dibujar

    /// Lo primero al dibujar la vista: lo de la pasada anterior ya no vale.
    pub fn empieza(&self) {
        let mut dentro = self.0.borrow_mut();
        dentro.pintado.clear();
        dentro.zonas.clear();
    }

    /// Se está dibujando solo para leer los textos. Fuera de la pantalla no se puede pedir otro fotograma: lo que se
    /// mueva, que no se dibuje.
    pub fn leyendo(&self) -> bool {
        self.0.borrow().leido.is_some()
    }

    /// Los textos que vengan ahora son de esa pieza.
    pub fn pieza(&self, pieza: usize) {
        self.0.borrow_mut().sigue = Sitio { pieza, trozo: 0 };
    }

    fn da_sitio(&self, dicho: impl FnOnce() -> Dicho) -> Sitio {
        let mut dentro = self.0.borrow_mut();
        let sitio = dentro.sigue;
        dentro.sigue.trozo += 1;
        if let Some(leido) = &mut dentro.leido {
            leido.push((sitio, dicho()));
        }
        sitio
    }

    fn parte(&self, sitio: Sitio, largo: usize) -> Option<Range<usize>> {
        self.0.borrow().tramo.as_ref().and_then(|tramo| parte(tramo, sitio, largo))
    }

    /// El próximo texto, entero: lo que se copia de él aunque solo se dibuje una parte.
    pub fn trozo(&self, texto: impl Into<SharedString>) -> Trozo {
        let texto = texto.into();
        let largo = texto.len();
        let sitio = self.da_sitio(|| Dicho::Llano(texto));
        Trozo { marcado: self.clone(), sitio, largo, parte: self.parte(sitio, largo) }
    }

    /// El próximo texto, que se dibuja tal cual.
    pub fn llano(&self, texto: impl Into<SharedString>, cx: &App) -> Texto {
        let texto = texto.into();
        self.trozo(texto.clone()).pinta(0, texto, cx)
    }

    /// El próximo texto, con formato. `escrito` es lo que se le ha dado a la librería.
    pub fn con_formato(&self, estado: &Entity<TextViewState>, escrito: &str, vista: TextView, cx: &mut App) -> Div {
        let sitio = self.da_sitio(|| Dicho::Formato(estado.clone(), escrito.to_string()));
        estado.update(cx, |estado, cx| estado.set_hit_testable(true, cx));
        self.resalta(estado, sitio, cx);
        let (este, estado) = (self.clone(), estado.clone());
        let apunta = move |caja: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
            let largo = estado.read(cx).rendered_text().len();
            este.se_ha_pintado(sitio, largo, caja, Como::Formato(estado), window);
        };
        div()
            .relative()
            .child(vista.selectable(false).cursor_text())
            .child(canvas(|_, _, _| {}, apunta).absolute().inset_0())
    }

    /// Marca en un texto con formato lo que le toca, solo si ha cambiado: mandarlo hace que se vuelva a pintar.
    fn resalta(&self, estado: &Entity<TextViewState>, sitio: Sitio, cx: &mut App) {
        let id = estado.entity_id();
        let marcado = self.parte(sitio, usize::MAX).and_then(|_| {
            let texto = estado.read(cx).rendered_text();
            let marcado = self.parte(sitio, texto.len())?;
            let en_letra = |byte| texto.as_str().floor_char_boundary(byte);
            Some(en_letra(marcado.start)..en_letra(marcado.end)).filter(|marcado| !marcado.is_empty())
        });
        if self.0.borrow().resaltado.get(&id) == marcado.as_ref() {
            return;
        }
        let color = cx.theme().selection;
        estado.update(cx, |estado, cx| match &marcado {
            Some(marcado) => drop(estado.set_range_highlights([RangeHighlight::new(marcado.clone(), color)], cx)),
            None => estado.clear_range_highlights(cx),
        });
        let mut dentro = self.0.borrow_mut();
        match marcado {
            Some(marcado) => dentro.resaltado.insert(id, marcado),
            None => dentro.resaltado.remove(&id),
        };
    }

    fn se_ha_pintado(&self, sitio: Sitio, largo: usize, caja: Bounds<Pixels>, como: Como, window: &Window) {
        let a_la_vista = caja.intersect(&window.content_mask().bounds);
        if a_la_vista.size.width > Pixels::ZERO && a_la_vista.size.height > Pixels::ZERO {
            self.0.borrow_mut().pintado.push(Pintado { sitio, largo, a_la_vista, como });
        }
    }

    /// Puede haber varias en la misma vista. Los cuadros de escribir se quedan fuera: marcan a su manera.
    pub fn zona(&self, cual: Zona) -> Div {
        let foco = self.0.borrow().foco.clone();
        let [baja, copia, todo, oye] = std::array::from_fn(|_| self.clone());
        div()
            .relative()
            .track_focus(&foco)
            .key_context(CONTEXTO)
            .on_mouse_down(MouseButton::Left, move |raton, window, cx| baja.baja_el_boton(raton, window, cx))
            .on_action(move |_: &Copy, window, cx| match copia.marcado(window, cx) {
                Some(texto) => copia.copia(texto, window, cx),
                None => cx.propagate(),
            })
            .on_action(move |_: &SelectAll, _, cx| todo.marca(Some(TODO), cx))
            .child(canvas(|_, _, _| {}, move |caja, _, window, _| oye.oye(cual, caja, window)).absolute().inset_0())
    }

    /// Con el botón derecho se copia lo marcado.
    pub fn con_menu(&self, zona: Div) -> ContextMenu<Div> {
        let este = self.clone();
        zona.context_menu(move |menu, window, cx| match este.marcado(window, cx) {
            Some(texto) => menu.item(este.opcion(t!("Copiar"), texto)),
            None => menu,
        })
    }

    /// Lo que copia ese texto desde un menú.
    pub fn opcion(&self, nombre: &'static str, texto: String) -> PopupMenuItem {
        let este = self.clone();
        PopupMenuItem::new(nombre)
            .icon(Icon::new(IconName::Copy))
            .on_click(move |_, window, cx| este.copia(texto.clone(), window, cx))
    }

    /// El aviso de que se ha copiado, donde está el ratón. Va suelto en la vista.
    pub fn aviso(&self, cx: &App) -> Option<AnyElement> {
        let Some(Copiado::Sitio(donde)) = self.0.borrow().copiado.clone() else { return None };
        let t = cx.t();
        let ficha = div()
            .h_flex()
            .gap_1p5()
            .px_2()
            .py_1()
            .rounded(crate::tema::esquina(7.))
            .border_1()
            .border_color(t.hebra_fuerte())
            .bg(t.realce())
            .text_sm()
            .text_color(t.lana())
            .child(Icon::new(IconName::Check).xsmall())
            .child(t!("Copiado"));
        let encima = anchored().position(donde + point(px(12.), px(12.))).snap_to_window_with_margin(px(8.));
        Some(deferred(encima.child(ficha)).into_any_element())
    }

    // -----------------------------------------------------------------------------------------
    // El ratón

    /// Estos oyentes son de la ventana entera: al marcar, el ratón se puede salir de la zona.
    fn oye(&self, cual: Zona, caja: Bounds<Pixels>, window: &mut Window) {
        let mut dentro = self.0.borrow_mut();
        dentro.zonas.push((cual, caja));
        if dentro.zonas.len() > 1 {
            return;
        }
        let [baja, mueve, sube, sigue] = std::array::from_fn(|_| self.clone());
        // Con la rueda, o si llega algo nuevo, debajo del ratón hay otra cosa sin que se haya movido.
        if dentro.marcando() {
            window.on_next_frame(move |window, cx| sigue.alarga(window, cx));
        }
        window.on_mouse_event(move |raton: &MouseDownEvent, fase, _, cx| {
            if fase.capture() {
                baja.va_a_bajar(raton.position, cx);
            }
        });
        window.on_mouse_event(move |raton: &MouseMoveEvent, fase, window, cx| {
            if fase.capture() {
                mueve.se_mueve(raton, window, cx);
            }
        });
        window.on_mouse_event(move |raton: &MouseUpEvent, fase, _, _| {
            if fase.capture() && raton.button == MouseButton::Left {
                sube.0.borrow_mut().arrastra = false;
            }
        });
    }

    fn va_a_bajar(&self, raton: Point<Pixels>, cx: &mut App) {
        let mut dentro = self.0.borrow_mut();
        (dentro.arrastra, dentro.movido, dentro.raton) = (false, false, raton);
        if dentro.copiado.take().is_some() {
            cx.notify(dentro.vista);
        }
        let fuera = !dentro.zonas.iter().any(|(_, zona)| zona.contains(&raton));
        drop(dentro);
        if fuera {
            self.desmarca(cx);
        }
    }

    fn baja_el_boton(&self, raton: &MouseDownEvent, window: &mut Window, cx: &mut App) {
        let foco = self.0.borrow().foco.clone();
        window.focus(&foco, cx);
        window.prevent_default();
        let modo = Modo::con_clics(raton.click_count);
        let Some(toque) = self.toca(raton.position, cx) else {
            self.desmarca(cx);
            return;
        };
        let aqui = self.alrededor(&toque, modo, window, cx);
        let sigue = raton.modifiers.shift && self.0.borrow().tramo.is_some();
        let mut dentro = self.0.borrow_mut();
        (dentro.arrastra, dentro.bajado) = (true, raton.position);
        if !sigue {
            dentro.ancla = (aqui.clone(), modo);
        }
        let tramo = une(&dentro.ancla.0, &aqui);
        drop(dentro);
        self.marca(Some(tramo), cx);
    }

    fn se_mueve(&self, raton: &MouseMoveEvent, window: &mut Window, cx: &mut App) {
        let mut dentro = self.0.borrow_mut();
        // Si se ha soltado fuera de la ventana, no ha llegado el aviso.
        dentro.arrastra &= raton.pressed_button == Some(MouseButton::Left);
        dentro.movido |= dentro.arrastra && (raton.position - dentro.bajado).magnitude() > TEMBLOR;
        dentro.raton = raton.position;
        drop(dentro);
        self.alarga(window, cx);
        self.empuja(window, cx);
    }

    /// Lleva lo marcado hasta donde está el ratón.
    fn alarga(&self, window: &mut Window, cx: &mut App) {
        let (raton, (ancla, modo)) = {
            let dentro = self.0.borrow();
            if !dentro.marcando() {
                return;
            }
            (dentro.raton, dentro.ancla.clone())
        };
        let Some(toque) = self.toca(raton, cx) else { return };
        let aqui = self.alrededor(&toque, modo, window, cx);
        self.marca(Some(une(&ancla, &aqui)), cx);
    }

    /// Con el ratón en el borde de arriba o de abajo, la lista se va moviendo sola.
    fn empuja(&self, window: &mut Window, cx: &mut App) {
        if self.0.borrow().empuja || self.cuanto_empuja().is_none() {
            return;
        }
        self.0.borrow_mut().empuja = true;
        let este = self.clone();
        window
            .spawn(cx, async move |cx| {
                loop {
                    cx.background_executor().timer(EMPUJON).await;
                    if !cx.update(|window, cx| este.da_un_empujon(window, cx)).unwrap_or(false) {
                        break;
                    }
                }
                este.0.borrow_mut().empuja = false;
            })
            .detach();
    }

    /// Lo que se ve de la lista, si hay una.
    fn lista(&self) -> Option<Bounds<Pixels>> {
        self.0.borrow().zonas.iter().find(|(cual, _)| *cual == Zona::Lista).map(|(_, caja)| *caja)
    }

    fn cuanto_empuja(&self) -> Option<Pixels> {
        let lista = self.lista()?;
        let dentro = self.0.borrow();
        dentro.marcando().then(|| AutoScroll::compute_delta(dentro.raton.y, lista)).flatten()
    }

    fn da_un_empujon(&self, window: &mut Window, cx: &mut App) -> bool {
        let (Some(cuanto), Some(lista)) = (self.cuanto_empuja(), self.lista()) else { return false };
        // Como si se girara la rueda: la lista ya sabe lo que tiene que hacer con ella.
        let rueda = ScrollEvent {
            position: point(lista.left() + ORILLA, lista.center().y),
            delta: ScrollDelta::Pixels(point(Pixels::ZERO, -cuanto)),
            ..ScrollEvent::default()
        };
        window.dispatch_event(rueda.to_platform_input(), cx);
        true
    }

    /// El texto más cercano a un sitio de la pantalla y la letra que toca.
    fn toca(&self, raton: Point<Pixels>, cx: &App) -> Option<Toque> {
        let lista = self.lista().unwrap_or_default();
        let dentro = self.0.borrow();
        let lejos = |pintado: &&Pintado| distancia(pintado.a_la_vista, raton);
        let cerca = dentro.pintado.iter().min_by(|uno, otro| {
            lejos(uno).partial_cmp(&lejos(otro)).unwrap_or(std::cmp::Ordering::Equal)
        })?;
        cerca.toca(raton, lista, cx)
    }

    fn alrededor(&self, toque: &Toque, modo: Modo, window: &mut Window, cx: &mut App) -> Range<Punto> {
        let Punto { sitio, byte } = toque.punto;
        if modo == Modo::Letra {
            return toque.punto..toque.punto;
        }
        let dicho = self.lee(sitio.pieza..=sitio.pieza, window, cx).into_iter().find(|(donde, _)| *donde == sitio);
        let texto = dicho.map(|(_, dicho)| dicho.se_ve(cx)).unwrap_or_default();
        let letra = if toque.la_de_antes { texto.floor_char_boundary(byte.saturating_sub(1)) } else { byte };
        let cual = alrededor(&texto, letra, modo);
        Punto { sitio, byte: cual.start }..Punto { sitio, byte: cual.end }
    }

    // -----------------------------------------------------------------------------------------
    // Lo marcado

    pub fn hay(&self) -> bool {
        self.0.borrow().tramo.as_ref().is_some_and(|tramo| !tramo.is_empty())
    }

    /// Se acaba de arrastrar: soltar el botón no es pulsar lo que haya debajo.
    pub fn ha_arrastrado(&self) -> bool {
        self.0.borrow().movido
    }

    fn marca(&self, tramo: Option<Range<Punto>>, cx: &mut App) {
        let mut dentro = self.0.borrow_mut();
        if dentro.tramo != tramo {
            dentro.tramo = tramo;
            cx.notify(dentro.vista);
        }
    }

    /// Las primeras `quita` piezas se han cambiado por otras `pone`: lo marcado se va con su mensaje.
    pub fn se_corren(&self, quita: usize, pone: usize, cx: &mut App) {
        let (tramo, ancla) = {
            let dentro = self.0.borrow();
            let corre = |tramo: &Range<Punto>| corrido(tramo, quita, pone);
            (dentro.tramo.as_ref().and_then(corre), corre(&dentro.ancla.0))
        };
        if let Some(ancla) = ancla {
            self.0.borrow_mut().ancla.0 = ancla;
        }
        self.marca(tramo, cx);
    }

    /// El teclado es de lo que se marca, y no de un botón que haya dentro.
    pub fn tiene_el_foco(&self, window: &Window) -> bool {
        self.0.borrow().foco.is_focused(window)
    }

    /// Quita lo marcado. Devuelve si había algo.
    pub fn desmarca(&self, cx: &mut App) -> bool {
        let hay = self.hay();
        self.marca(None, cx);
        hay
    }

    fn lee(&self, piezas: RangeInclusive<usize>, window: &mut Window, cx: &mut App) -> Vec<(Sitio, Dicho)> {
        let dibuja = {
            let mut dentro = self.0.borrow_mut();
            dentro.leido = Some(vec![]);
            dentro.dibuja.clone()
        };
        dibuja(piezas, window, cx);
        let mut leido = self.0.borrow_mut().leido.take().unwrap_or_default();
        leido.sort_by_key(|(sitio, _)| *sitio);
        leido
    }

    /// El texto marcado, si hay algo.
    pub fn marcado(&self, window: &mut Window, cx: &mut App) -> Option<String> {
        let tramo = self.0.borrow().tramo.clone().filter(|tramo| !tramo.is_empty())?;
        let dichos = self.lee(tramo.start.sitio.pieza..=tramo.end.sitio.pieza, window, cx);
        let trozos = dichos.iter().filter_map(|(sitio, dicho)| {
            let cual = parte(&tramo, *sitio, dicho.se_ve(cx).len())?;
            Some((sitio.pieza, dicho.saca(cual, cx)))
        });
        Some(junta(trozos)).filter(|texto| !texto.is_empty())
    }

    /// Todos los textos de una pieza.
    pub fn de_la_pieza(&self, pieza: usize, window: &mut Window, cx: &mut App) -> String {
        let dichos = self.lee(pieza..=pieza, window, cx);
        junta(dichos.iter().map(|(sitio, dicho)| (sitio.pieza, dicho.saca(0..usize::MAX, cx))))
    }

    /// La pieza en la que se pulsó el botón derecho.
    pub fn pieza_pulsada(&self, cx: &App) -> Option<usize> {
        self.toca(self.0.borrow().raton, cx).map(|toque| toque.punto.sitio.pieza)
    }

    // -----------------------------------------------------------------------------------------
    // Copiar

    /// Copia y lo dice donde esté el ratón.
    pub fn copia(&self, texto: String, window: &mut Window, cx: &mut App) {
        al_portapapeles(texto, cx);
        self.avisa(Copiado::Sitio(window.mouse_position()), window, cx);
    }

    /// Un botón que copia, y al hacerlo cambia un momento de dibujo.
    pub fn boton(&self, id: impl Into<SharedString>, nombre: &'static str, texto: impl Into<SharedString>) -> Button {
        let (id, texto, este) = (id.into(), texto.into(), self.clone());
        let hecho = self.0.borrow().copiado == Some(Copiado::Boton(id.clone()));
        let (icono, nombre) = if hecho { (IconName::Check, t!("Copiado")) } else { (IconName::Copy, nombre) };
        boton(id.clone(), icono, nombre).on_click(move |_, window, cx| {
            al_portapapeles(texto.to_string(), cx);
            este.avisa(Copiado::Boton(id.clone()), window, cx);
        })
    }

    fn avisa(&self, copiado: Copiado, window: &mut Window, cx: &mut App) {
        let mut dentro = self.0.borrow_mut();
        dentro.copiado = Some(copiado);
        dentro.veces += 1;
        let (vista, esta) = (dentro.vista, dentro.veces);
        drop(dentro);
        cx.notify(vista);
        let este = self.clone();
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(AVISO).await;
                // Si entretanto se ha copiado otra cosa, su aviso dura lo suyo.
                if este.0.borrow().veces == esta {
                    este.0.borrow_mut().copiado = None;
                    cx.update(|_, cx| cx.notify(vista)).ok();
                }
            })
            .detach();
    }
}

/// Desde donde se empezó hasta donde se está, sea hacia abajo o hacia arriba.
fn une(ancla: &Range<Punto>, aqui: &Range<Punto>) -> Range<Punto> {
    ancla.start.min(aqui.start)..ancla.end.max(aqui.end)
}

/// En las pruebas, lo copiado va a un archivo: el portapapeles es de quien está usando el ordenador.
pub fn al_portapapeles(texto: String, cx: &mut App) {
    if cfg!(feature = "manejo") {
        std::fs::write(crate::guardado::sitio().join("copiado.txt"), texto).ok();
    } else {
        cx.write_to_clipboard(ClipboardItem::new_string(texto));
    }
}

#[cfg(test)]
mod pruebas {
    use super::texto::{Punto, Sitio};
    use super::une;

    #[test]
    fn hacia_arriba_se_marca_igual_que_hacia_abajo_y_la_palabra_de_partida_no_se_pierde() {
        let punto = |byte| Punto { sitio: Sitio { pieza: 1, trozo: 0 }, byte };
        let palabra = punto(10)..punto(14);
        assert_eq!(une(&palabra, &(punto(20)..punto(25))), punto(10)..punto(25));
        assert_eq!(une(&palabra, &(punto(2)..punto(5))), punto(2)..punto(14));
        assert_eq!(une(&palabra, &(punto(11)..punto(11))), palabra);
    }
}
