// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La vista entera por partes: qué se mira, la lista o por qué no la hay, y lo de debajo.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Icon, Selectable as _, Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::{AvisoCambios, Cambios, Mira, Mirado, Turnos};
use crate::idioma::t;
use crate::marcar::Zona;
use crate::piezas::{es_ahora, es_ayer, hace, nombre_de};
use crate::taller::enumera;
use crate::tema::ConTintes as _;

/// Con menos ancho que esto hay que decir lo mismo con menos.
const ESTRECHA: Pixels = px(420.);

impl Cambios {
    pub(super) fn pantalla(&self, cx: &mut Context<Self>) -> Div {
        let caja = div().v_flex().size_full();
        let cuerpo = match (self.vacio(cx), &self.mirado) {
            (Some(vacio), _) => vacio,
            (None, Mirado::Foto) => self.la_lista(cx).into_any_element(),
            (None, _) => div().flex_1().into_any_element(),
        };
        if self.copia.is_some() || matches!(self.mirado, Mirado::SinGit(_)) {
            return caja.child(cuerpo);
        }
        caja.child(self.que_se_mira(cx)).children(self.encima(cx)).child(cuerpo).child(self.el_pie(cx))
    }

    /// Lo que se dice en el sitio de la lista, si no la hay.
    pub(super) fn vacio(&self, cx: &App) -> Option<AnyElement> {
        let sin_git = |error: &str| error.contains("not a git repository");
        let (titulo, detalle) = match &self.mirado {
            Mirado::Mirando => return None,
            Mirado::SinGit(error) if self.copia.is_some() => (t!("Esta copia no se puede mirar").into(), error.clone()),
            Mirado::SinGit(error) if sin_git(error) => {
                (t!("Esta carpeta no usa git").into(), t!("Sin git no se puede saber qué ha cambiado.").into())
            }
            Mirado::SinGit(error) => (t!("Git no ha contestado").into(), error.clone()),
            Mirado::Foto if self.filas.is_empty() => self.por_que_no_hay_nada(cx),
            Mirado::Foto => return None,
        };
        self.marcado.pieza(1);
        let (titulo, detalle) = (self.marcado.llano(titulo, cx), self.marcado.llano(detalle, cx));
        let centro = self
            .marcado
            .zona(Zona::Fija)
            .v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap_2()
            .px_6()
            .text_center()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(titulo))
            .child(div().max_w(px(420.)).text_sm().text_color(cx.t().lana_tenue()).child(detalle));
        Some(self.marcado.con_menu(centro).into_any_element())
    }

    fn por_que_no_hay_nada(&self, cx: &App) -> (String, String) {
        if self.copia.is_some() {
            return (t!("Nada por ahora").into(), t!("Aquí sale lo que vaya cambiando en su copia.").into());
        }
        match (self.mira, self.turno(cx)) {
            (Mira::Todo, _) => {
                let donde = t!("{}, en la rama {}.", nombre_de(&self.proyecto), self.foto.rama);
                (t!("No hay nada sin guardar").into(), donde)
            }
            (Mira::LoUltimo(_), None) => (
                t!("Aún no hay nada que enseñar").into(),
                t!("Aquí sale lo que cambie una IA desde el último mensaje que le escribas en un chat de esta carpeta.").into(),
            ),
            (Mira::LoUltimo(_), Some(turno)) if turno.acabo.is_none() => {
                (t!("{} aún no ha cambiado nada", self.la_ia(cx)), t!("Aquí va saliendo lo que cambie.").into())
            }
            (Mira::LoUltimo(_), Some(_)) => {
                let detalle = t!("Desde tu último mensaje en ese chat, no ha cambiado ningún archivo que git siga.");
                (t!("{} no ha cambiado nada", self.la_ia(cx)), detalle.into())
            }
        }
    }

    /// El nombre de la IA del chat que se mira, o del que se miraría. Sin ninguno, la del que se abriría.
    pub(super) fn la_ia(&self, cx: &App) -> &'static str {
        let hilo = match self.mira {
            Mira::LoUltimo(Some(hilo)) => Some(hilo),
            _ => self.el_ultimo(cx),
        };
        hilo.and_then(|hilo| self.chat(hilo)).or(self.chats.first()).map_or(self.nuevo, |chat| chat.ia).nombre()
    }

    /// Lo que mide la lista se sabe desde que se ha visto una vez.
    pub(super) fn mira_si_es_estrecha(&mut self) {
        let ancho = self.lista.viewport_bounds().size.width;
        if ancho > px(0.) {
            self.estrecha = ancho < ESTRECHA;
        }
    }

    /// El último chat al que se le ha escrito en esta carpeta, de los que siguen en la lista.
    fn el_ultimo(&self, cx: &App) -> Option<u64> {
        Turnos::de(&self.foto.raiz, cx).into_iter().map(|turno| turno.hilo).find(|hilo| self.chat(*hilo).is_some())
    }

    // -----------------------------------------------------------------------------------------
    // Lo de encima de la lista

    fn que_se_mira(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.t();
        let todo = self.mira == Mira::Todo;
        let una = |id: &'static str, nombre: String, aqui: bool| {
            Button::new(id)
                .ghost()
                .small()
                .selected(aqui)
                .accessibility_label(nombre.clone())
                .text_color(if aqui { t.lana() } else { t.lana_tenue() })
                .child(div().min_w_0().truncate().child(nombre))
        };
        let sin_mandar = self.sin_mandar().len();
        let (lo_ultimo, manda) = match self.estrecha {
            true => (t!("Lo último").to_string(), t!("Mandar ({sin_mandar})")),
            false => {
                let ia = self.la_ia(cx);
                (t!("Lo último de {ia}"), t!("Mandar a {ia} ({sin_mandar})"))
            }
        };
        let vistos = self.tocados.iter().filter(|tocado| self.vistos.contains(&tocado.ruta)).count();
        let vistos = (vistos > 0).then(|| t!("{vistos} de {} vistos", self.tocados.len()));
        div()
            .h_flex()
            .flex_none()
            .gap_2()
            .px_3()
            .pt_2()
            .pb_1()
            .text_sm()
            .child(
                div()
                    .h_flex()
                    .min_w_0()
                    .p(px(2.))
                    .rounded(crate::tema::esquina(9.))
                    .border_1()
                    .border_color(t.hebra())
                    .child(una("mira-todo", t!("Todo").into(), todo).flex_none().on_click(cx.listener(|este, _, _, cx| {
                        este.pasa_a_mirar(Mira::Todo, cx);
                    })))
                    .child(una("mira-lo-ultimo", lo_ultimo, !todo).on_click(cx.listener(
                        |este, _, _, cx| {
                            let hilo = este.el_ultimo(cx);
                            if este.mira == Mira::Todo {
                                este.pasa_a_mirar(Mira::LoUltimo(hilo), cx);
                            }
                        },
                    ))),
            )
            .children(self.otros_chats(cx))
            .child(div().flex_1().min_w_0().truncate().text_right().text_xs().text_color(t.lana_tenue()).children(vistos))
            .children((sin_mandar > 0).then(|| {
                Button::new("manda-los-comentarios")
                    .primary()
                    .small()
                    .icon(Icon::new(IconName::MessageSquare))
                    .label(manda)
                    .tooltip(t!("Manda tus comentarios. Antes ves lo que se manda y a qué chat"))
                    .on_click(cx.listener(|este, _, window, cx| {
                        cx.emit(AvisoCambios::QueChats);
                        este.prepara_el_envio(window, cx);
                    }))
            }))
    }

    /// Si en la carpeta trabajan varios chats, de cuál se mira lo último.
    fn otros_chats(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Mira::LoUltimo(Some(este_hilo)) = self.mira else { return None };
        let con_turno: Vec<_> = Turnos::de(&self.foto.raiz, cx)
            .iter()
            .filter_map(|turno| self.chat(turno.hilo).map(|chat| (turno.hilo, chat.titulo.clone())))
            .collect();
        if con_turno.len() < 2 {
            return None;
        }
        let suyo = con_turno.iter().find(|(hilo, _)| *hilo == este_hilo).map(|(_, titulo)| titulo.clone())?;
        let este = cx.entity().downgrade();
        let boton = Button::new("de-que-chat").ghost().small().label(suyo).tooltip(t!("De qué chat"));
        Some(boton.dropdown_caret(true).dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
            con_turno.iter().fold(menu, |menu, (hilo, titulo)| {
                let (este, hilo) = (este.clone(), *hilo);
                let opcion = PopupMenuItem::new(titulo.clone()).checked(hilo == este_hilo);
                menu.item(opcion.on_click(move |_, _, cx| drop(este.update(cx, |este, cx| este.mira_lo_ultimo(hilo, cx)))))
            })
        }))
    }

    /// Lo que conviene saber de lo que se está viendo. Nada, si no hay nada que avisar.
    pub(super) fn encima(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.marcado.pieza(0);
        let frases = self.lo_que_no_se_ve(cx);
        if frases.is_empty() || !matches!(self.mirado, Mirado::Foto) {
            return None;
        }
        let zona = self.marcado.zona(Zona::Fija).v_flex().flex_none().gap_0p5().px_4().pt_1().pb_2();
        let frases = frases.into_iter().map(|frase| div().child(self.marcado.llano(frase, cx)));
        Some(self.marcado.con_menu(zona.text_xs().text_color(cx.t().lana_tenue()).children(frases)).into_any_element())
    }

    fn lo_que_no_se_ve(&self, cx: &App) -> Vec<String> {
        let mut frases = vec![];
        if self.mira == Mira::Todo {
            // El proyecto es una parte del repositorio, y aquí sale entero.
            if !self.foto.prefijo.is_empty() {
                frases.push(t!("Se ve todo «{}», no solo «{}».", nombre_de(&self.foto.raiz), nombre_de(&self.proyecto)));
            }
            return frases;
        }
        let Some(turno) = self.turno(cx) else { return frases };
        let cuando = match (turno.acabo, hace(turno.empezo)) {
            (_, rato) if es_ahora(&rato) => t!("Desde tu último mensaje, hace un momento").into(),
            (_, rato) if es_ayer(&rato) => t!("Desde tu último mensaje, ayer").into(),
            (_, rato) => t!("Desde tu último mensaje, hace {rato}"),
        };
        let sigue = if turno.acabo.is_none() { t!(". Sigue trabajando") } else { "" };
        frases.push(format!("{cuando}{sigue}."));
        if !turno.listo {
            return frases;
        }
        if self.comparada.is_none() {
            let porque = if turno.tarde { t!("Empezó antes de que se pudiera guardar") } else { t!("No se guardó") };
            frases.push(t!(
                "{porque} cómo estaba la carpeta: salen los archivos que ha tocado, con todo lo que cambia desde lo último guardado."
            ));
        } else if turno.tarde {
            frases.push(t!("Lanzó una orden antes de que se guardara cómo estaba todo: puede faltar lo que cambiara con ella.").into());
        }
        let fuera = turno.no_salen(&self.tocados);
        if !fuera.is_empty() {
            let son = if fuera.len() == 1 { t!("está igual que antes, o git no lo sigue") } else { t!("están igual que antes, o git no los sigue") };
            frases.push(t!("También ha tocado {}, que no sale aquí: {son}.", enumera(&fuera)));
        }
        let sin_leer = self.sin_leer();
        if !sin_leer.is_empty() {
            frases.push(t!("Ocupa mucho o no se deja leer, y no se compara: {}.", enumera(sin_leer)));
        }
        frases
    }
}
