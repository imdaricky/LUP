// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La lista que sale al escribir «/» o «@», junto a lo que se está escribiendo.
//!
//! La lleva quien tiene el cuadro de escribir: le pasa las teclas y oye lo que se elige.

mod archivos;
mod busca;
mod encierro;
mod escrito;
mod gris;

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::TextareaState;
use gpui_kit::*;

use crate::flotante::{CABECERA, Junto, RENGLON, cabecera, hoja};
use crate::ias::Ia;
use crate::idioma::t;
use crate::listas::Listas;
use crate::motor::Capacidades;
use crate::piezas::Pulsable as _;
use crate::repo;
use crate::taller::{Foco, HiloNuevo, TerminalNuevo, VeCambios, VeMemoria};

use archivos::Indice;
pub use archivos::icono;
pub use busca::{Contexto, Elegido};
pub use encierro::{DeEncierro, de_encierro};
use busca::{Clase, Cosa, Grupo, Hace, Hay, Mando};
pub use escrito::{nombra, nombra_algo, nombrado, pon_aparte};
use escrito::{AMedias, Que};
pub use gris::Gris;

pub struct Sugerencias {
    entrada: Entity<TextareaState>,
    /// Con quién se habla y en qué carpeta, preguntado en el momento.
    contexto: Box<dyn Fn(&App) -> Contexto>,
    por_encima: bool,
    /// El texto y el cursor que ya se han mirado.
    visto: (SharedString, usize),
    /// Lo que se está escribiendo, si es de lo que tiene lista: puede que aún no haya nada que enseñar.
    escrito: Option<AMedias>,
    grupos: Vec<Grupo>,
    elegida: usize,
    /// La persona ya se ha movido por la lista: lo que llegue tarde no le cambia la elegida.
    tocada: bool,
    abierto: Option<Clase>,
    /// Lo que pide la orden recién puesta.
    pide: Option<SharedString>,
    /// Los archivos, y de qué carpeta son.
    archivos: (Option<PathBuf>, Indice),
    lee: Option<Task<()>>,
    corre: ScrollHandle,
    raton: Option<Point<Pixels>>,
    _mira: [Subscription; 2],
}

impl EventEmitter<Elegido> for Sugerencias {}

impl Sugerencias {
    pub fn nueva(
        entrada: &Entity<TextareaState>,
        contexto: impl Fn(&App) -> Contexto + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let _mira = [
            cx.observe(entrada, |este, _, cx| este.mira(cx)),
            // Las órdenes pueden llegar con la lista ya abierta.
            cx.observe_global::<Listas>(|este, cx| este.busca(cx)),
        ];
        Self {
            entrada: entrada.clone(),
            contexto: Box::new(contexto),
            por_encima: false,
            visto: Default::default(),
            escrito: None,
            grupos: vec![],
            elegida: 0,
            tocada: false,
            abierto: None,
            pide: None,
            archivos: Default::default(),
            lee: None,
            corre: ScrollHandle::new(),
            raton: None,
            _mira,
        }
    }

    /// Para un cuadro que está abajo del todo.
    pub fn por_encima(self) -> Self {
        Self { por_encima: true, ..self }
    }

    // -----------------------------------------------------------------------------------------
    // Qué sale

    /// Ha cambiado algo en el cuadro: puede ser el texto, el cursor o solo que parpadea.
    fn mira(&mut self, cx: &mut Context<Self>) {
        let entrada = self.entrada.read(cx);
        let ahora = (entrada.value(), entrada.cursor());
        let ha_escrito = ahora.0 != self.visto.0;
        // Pasar por encima de algo ya escrito no abre nada, y Esc la quita hasta que se toque el texto.
        let sigue = ha_escrito || (self.escrito.is_some() && ahora.1 != self.visto.1);
        self.visto = ahora;
        if !sigue {
            return;
        }
        // Un archivo que ya es una sola pieza no se está escribiendo, aunque el cursor le toque detrás.
        let es_una_pieza = |cursor| self.entrada.read(cx).tokens().iter().any(|una| una.range().end == cursor);
        self.escrito = escrito::a_medias(&self.visto.0, self.visto.1).filter(|_| !es_una_pieza(self.visto.1));
        (self.elegida, self.tocada, self.abierto, self.raton) = (0, false, None, None);
        self.corre.set_offset(Point::default());
        if let Some(AMedias { que: Que::Nombre(pide), .. }) = &self.escrito {
            // Al empezar a nombrar uno se vuelve a mirar cuáles hay: la IA puede haber hecho alguno.
            let empieza = pide.is_empty();
            self.lee_archivos(empieza, cx);
        }
        if let Some(empieza) = encierro::pide_carpetas(self.escrito.as_ref()) {
            self.lee_archivos(empieza, cx);
        }
        self.busca(cx);
    }

    fn lee_archivos(&mut self, de_nuevo: bool, cx: &mut Context<Self>) {
        let contexto = (self.contexto)(cx);
        // A la que solo explica no se le nombran archivos: no los puede leer.
        let carpeta = contexto.carpeta.filter(|_| contexto.modo != crate::clase::MODO);
        if self.archivos.0 != carpeta {
            (self.archivos, self.lee) = ((carpeta.clone(), Indice::default()), None);
        }
        let toca = self.lee.is_none() && (de_nuevo || self.archivos.1.vacio());
        let Some(carpeta) = carpeta.filter(|_| toca) else { return };
        let lee = cx.background_spawn(async move { Indice::de(&repo::archivos(&carpeta)) });
        self.lee = Some(cx.spawn(async move |este, cx| {
            let indice = lee.await;
            este.update(cx, |este, cx| {
                (este.archivos.1, este.lee) = (indice, None);
                este.busca(cx);
            })
            .ok();
        }));
    }

    /// Lo que sale para lo escrito. Se repite si llega algo tarde, sin mover a la persona de donde está.
    fn busca(&mut self, cx: &mut Context<Self>) {
        let Some(escrito) = &self.escrito else {
            return self.cierra(cx);
        };
        let contexto = (self.contexto)(cx);
        let sabe = |ia: &Ia| Some((*ia, Listas::de(*ia, contexto.carpeta.as_deref()?, cx)?));
        let saben: Vec<(Ia, Arc<Capacidades>)> = contexto.con.iter().filter_map(sabe).collect();
        let solo_explica = contexto.modo == crate::clase::MODO;
        // Con varias elegidas, las órdenes son las de la primera que las tenga.
        let con_ordenes = saben.iter().find(|(_, sabe)| !sabe.ordenes.is_empty()).filter(|_| !solo_explica);
        let de = |cual: Ia| saben.iter().find(|(ia, _)| *ia == cual).map(|(_, sabe)| sabe);
        let hay = Hay {
            contexto: &contexto,
            ordenes: con_ordenes.map(|(ia, sabe)| (*ia, sabe.ordenes.as_slice())),
            modelos: contexto.modelo.as_ref().and_then(|(ia, _)| de(*ia)).map_or(&[], |sabe| &sabe.modelos),
            agentes: de(Ia::Claude).filter(|_| !solo_explica).map_or(&[], |sabe| &sabe.agentes),
            indice: &self.archivos.1,
        };
        let estaba = self.cosa(self.elegida).filter(|_| self.tocada).map(|cosa| cosa.hace.clone());
        self.pide = busca::lo_que_pide(&escrito.que, hay.ordenes.map_or(&[], |(_, suyas)| suyas)).map(Into::into);
        self.grupos = busca::lista(escrito, &hay, self.abierto);
        match estaba.and_then(|estaba| self.cosas().position(|cosa| cosa.hace == estaba)) {
            // Le han salido otras por delante: que se siga viendo.
            Some(ix) if ix != self.elegida => self.va_a(ix, false),
            Some(_) => {}
            None => self.elegida = busca::de_entrada(&self.grupos),
        }
        cx.notify();
    }

    /// La que ha elegido la persona, corriendo la lista hasta que se vea.
    fn va_a(&mut self, ix: usize, sube: bool) {
        (self.elegida, self.tocada) = (ix, true);
        self.corre.scroll_to_item(sitio_de(&self.grupos, ix, sube));
    }

    fn cosas(&self) -> impl Iterator<Item = &Cosa> {
        self.grupos.iter().flat_map(|grupo| &grupo.cosas)
    }

    fn cosa(&self, ix: usize) -> Option<&Cosa> {
        self.cosas().nth(ix)
    }

    // -----------------------------------------------------------------------------------------
    // Las teclas y el ratón. Dicen si la lista las ha usado; si no, o si no se ve, son de otro.

    pub fn mueve(&mut self, paso: isize, window: &Window, cx: &mut Context<Self>) -> bool {
        if !self.se_ve(window, cx) {
            return false;
        }
        let cuantas = self.cosas().count() as isize;
        self.va_a((self.elegida as isize + paso).rem_euclid(cuantas) as usize, paso < 0);
        cx.notify();
        true
    }

    /// Pone la elegida. Si con eso no cambiaría nada de lo escrito, se quita y el Intro manda el mensaje.
    pub fn intro(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.se_ve(window, cx) {
            return false;
        }
        let (Some(cosa), Some(escrito)) = (self.cosa(self.elegida), &self.escrito) else { return false };
        if let Hace::Escribe { texto, acabado } = &cosa.hace
            && !escrito::cambia_algo(&self.visto.0, &escrito.trozo, texto, *acabado)
        {
            self.cierra(cx);
            return false;
        }
        self.pone(self.elegida, window, cx)
    }

    pub fn tabulador(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.se_ve(window, cx) && self.pone(self.elegida, window, cx)
    }

    pub fn escapa(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        let se_veia = self.se_ve(window, cx);
        self.cierra(cx);
        se_veia
    }

    /// Lo que hay escrito lo ha puesto Lup de una vez, y no abre la lista aunque empiece por «/» o acabe en un «@».
    pub fn da_por_visto(&mut self, cx: &mut Context<Self>) {
        let entrada = self.entrada.read(cx);
        self.visto = (entrada.value(), entrada.cursor());
        self.cierra(cx);
    }

    pub fn cierra(&mut self, cx: &mut Context<Self>) {
        self.escrito = None;
        if !self.grupos.is_empty() || self.pide.is_some() {
            (self.grupos, self.pide) = (vec![], None);
            cx.notify();
        }
    }

    fn pasa_el_raton(&mut self, ix: usize, donde: Point<Pixels>, cx: &mut Context<Self>) {
        // Si la lista sale o corre por debajo de un ratón quieto, no ha elegido nadie.
        let antes = self.raton.replace(donde);
        if antes.is_some_and(|antes| antes != donde) && self.elegida != ix {
            (self.elegida, self.tocada) = (ix, true);
            cx.notify();
        }
    }

    fn pone(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(hace) = self.cosa(ix).map(|cosa| cosa.hace.clone()) else { return false };
        match hace {
            Hace::Escribe { texto, acabado } => self.escribe(&texto, acabado, window, cx),
            Hace::Abre(clase) => {
                // Quien lleva el cuadro puede estar en medio de pasarnos la tecla: se le pregunta después.
                let este = cx.entity();
                cx.defer(move |cx| este.update(cx, |este, cx| este.abre(clase, cx)));
            }
            Hace::Manda(mando) => {
                self.escribe("", false, window, cx);
                window.dispatch_action(accion(mando), cx);
            }
            Hace::Elige(elegido) => {
                self.escribe("", false, window, cx);
                cx.emit(elegido);
            }
        }
        true
    }

    /// Cambia lo que se estaba escribiendo por lo elegido. Se deshace de un solo Ctrl+Z.
    fn escribe(&self, puesto: &str, acabado: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(escrito) = &self.escrito else { return };
        let (trozo, puesto) = escrito::cambio(&self.visto.0, &escrito.trozo, puesto, acabado);
        self.entrada.update(cx, |entrada, cx| {
            entrada.set_selected_range(trozo, cx);
            entrada.replace(puesto, window, cx);
            entrada.focus(window, cx);
        });
    }

    /// Enseña un grupo entero y sigue por donde iba.
    fn abre(&mut self, clase: Clase, cx: &mut Context<Self>) {
        self.abierto = Some(clase);
        self.busca(cx);
        self.va_a(busca::POCAS - 1, false);
    }

    // -----------------------------------------------------------------------------------------
    // Cómo se ve

    /// Si se está escribiendo en otro sitio, aquí no flota nada.
    fn escribe_aqui(&self, window: &Window, cx: &App) -> bool {
        self.entrada.focus_handle(cx).is_focused(window)
    }

    fn se_ve(&self, window: &Window, cx: &App) -> bool {
        self.cosas().next().is_some() && self.escribe_aqui(window, cx)
    }

    /// Lo que va en gris por delante del cursor, si está al final de lo escrito.
    fn gris(&self) -> Option<SharedString> {
        let (texto, cursor) = &self.visto;
        if *cursor != texto.len() {
            return None;
        }
        let (Some(cosa), Some(escrito)) = (self.cosa(self.elegida), &self.escrito) else { return self.pide.clone() };
        let entera = cosa.entera()?;
        let resto = entera.strip_prefix(&texto[escrito.trozo.clone()])?.trim_end();
        (!resto.is_empty()).then(|| resto.to_string().into())
    }

    fn lista(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let escrito = self.escrito.as_ref().filter(|_| !self.grupos.is_empty())?;
        let mut ix = 0;
        let mut hijos: Vec<AnyElement> = vec![];
        for grupo in &self.grupos {
            if !grupo.nombre.is_empty() {
                hijos.push(cabecera(grupo.nombre.clone(), cx).into_any_element());
            }
            for cosa in &grupo.cosas {
                hijos.push(self.renglon(ix, cosa, cx).into_any_element());
                ix += 1;
            }
            if grupo.sobran > 0 {
                hijos.push(cabecera(t!("Y {} más, escribiendo su nombre", grupo.sobran), cx).into_any_element());
            }
        }
        let renglones = div()
            .id("renglones")
            .v_flex()
            .min_h_0()
            .max_h(alto(&self.grupos))
            .overflow_y_scroll()
            .track_scroll(&self.corre)
            .children(hijos);
        let junto = Junto::al_cursor(&self.entrada).desde(self.visto.0[escrito.trozo.clone()].to_string());
        let junto = if self.por_encima { junto.por_encima() } else { junto };
        Some(deferred(junto.con(hoja(cx).child(renglones))))
    }

    fn renglon(&self, ix: usize, cosa: &Cosa, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let nombre = if cosa.ve.nombre.is_empty() { &cosa.ve.detalle } else { &cosa.ve.nombre };
        cosa.ve
            .pinta(ix == self.elegida, cx)
            .id(("renglon", ix))
            .pulsable(nombre.clone())
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |este, raton: &MouseMoveEvent, _, cx| {
                este.pasa_el_raton(ix, raton.position, cx);
            }))
            .on_click(cx.listener(move |este, _, window, cx| {
                este.pone(ix, window, cx);
            }))
    }
}

impl Render for Sugerencias {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let aqui = self.escribe_aqui(window, cx);
        let gris = self.gris().filter(|_| aqui).map(|gris| deferred(Gris::nuevo(&self.entrada, gris)));
        let lista = if aqui { self.lista(cx) } else { None };
        // Ocupa todo el hueco, sin tapar nada, para que lo que flota sepa cuánto mide.
        div().absolute().inset_0().children(gris).children(lista)
    }
}

fn accion(mando: Mando) -> Box<dyn Action> {
    match mando {
        Mando::Hilo => Box::new(HiloNuevo),
        Mando::Terminal => Box::new(TerminalNuevo),
        Mando::Cambios => Box::new(VeCambios),
        Mando::Memoria => Box::new(VeMemoria),
        Mando::Foco => Box::new(Foco),
        Mando::Clase => Box::new(crate::taller::VeClase),
    }
}

/// Qué hijo de la lista hay que enseñar para ver el renglón `ix`, contando los nombres de los grupos. Al
/// subir hasta el primero de un grupo se ve también cómo se llama.
fn sitio_de(grupos: &[Grupo], ix: usize, sube: bool) -> usize {
    let (mut sitio, mut quedan) = (0, ix);
    for grupo in grupos {
        let nombre = usize::from(!grupo.nombre.is_empty());
        if quedan < grupo.cosas.len() {
            let con_nombre = quedan == 0 && (sube || ix == 0);
            return if con_nombre { sitio } else { sitio + nombre + quedan };
        }
        quedan -= grupo.cosas.len();
        sitio += nombre + grupo.cosas.len() + usize::from(grupo.sobran > 0);
    }
    sitio
}

/// Ocho renglones a la vista, con los nombres de sus grupos. Si hay más, se asoma el siguiente.
fn alto(grupos: &[Grupo]) -> Pixels {
    const A_LA_VISTA: usize = 8;
    let (mut quedan, mut alto) = (A_LA_VISTA, px(0.));
    for grupo in grupos {
        if quedan == 0 {
            return alto + RENGLON / 2.;
        }
        let salen = grupo.cosas.len().min(quedan);
        quedan -= salen;
        alto += RENGLON * salen as f32 + if grupo.nombre.is_empty() { px(0.) } else { CABECERA };
        if salen < grupo.cosas.len() || grupo.sobran > 0 {
            return alto + RENGLON / 2.;
        }
    }
    alto
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::px;

    use super::busca::{Clase, Cosa, Grupo, Hace};
    use super::{alto, sitio_de};
    use crate::flotante::Renglon;

    fn grupo(nombre: &str, cuantas: usize, sobran: usize) -> Grupo {
        let ve = Renglon {
            icono: gpui_kit::assets::IconName::File,
            nombre: "x".into(),
            letras: vec![],
            detalle: "".into(),
            valor: "".into(),
            marcado: None,
        };
        let cosa = Cosa { ve, hace: Hace::Abre(Clase::Archivos) };
        Grupo { nombre: nombre.into(), cosas: vec![cosa; cuantas], sobran }
    }

    #[test]
    fn se_ven_ocho_renglones_y_se_asoma_el_siguiente() {
        assert_eq!(alto(&[grupo("", 3, 0)]), px(96.));
        assert_eq!(alto(&[grupo("", 8, 0)]), px(256.));
        assert_eq!(alto(&[grupo("", 50, 0)]), px(272.));
        assert_eq!(alto(&[grupo("a", 5, 0), grupo("b", 5, 0)]), px(8. * 32. + 2. * 26. + 16.));
        assert_eq!(alto(&[grupo("a", 5, 0), grupo("b", 3, 0), grupo("c", 1, 0)]), px(8. * 32. + 2. * 26. + 16.));
        assert_eq!(alto(&[grupo("a", 2, 0), grupo("b", 1, 0)]), px(3. * 32. + 2. * 26.));
    }

    #[test]
    fn al_moverse_se_corre_hasta_la_elegida_y_se_ve_su_grupo() {
        let grupos = [grupo("a", 5, 0), grupo("b", 5, 3), grupo("", 2, 0)];
        // Bajando basta con que se vea ella; subiendo, también cómo se llama su grupo.
        assert_eq!((sitio_de(&grupos, 5, false), sitio_de(&grupos, 5, true)), (7, 6));
        assert_eq!((sitio_de(&grupos, 7, false), sitio_de(&grupos, 7, true)), (9, 9));
        // Al dar la vuelta se llega al principio del todo.
        assert_eq!((sitio_de(&grupos, 0, false), sitio_de(&grupos, 0, true)), (0, 0));
        // Entre un grupo y otro va la línea que dice cuántas faltan.
        assert_eq!(sitio_de(&grupos, 10, false), 13);
    }
}
