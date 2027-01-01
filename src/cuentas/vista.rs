// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se ve de conectar una IA: su camino, una frase que dice qué toca y sus botones. Es lo mismo en un chat al que
//! le falta la cuenta que en «Agentes».

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::camino::Camino;
use super::{Cuentas, Gestion, Paso, Situacion};
use crate::ias::{Entra, Ia, Instaladas};
use crate::idioma::t;
use crate::marcar::al_portapapeles;
use crate::tema::{ConTintes as _, FIJA};

/// El botón que hace avanzar: lo que pone y lo que empieza. `None` si no hay nada que hacer, o ya se está en ello.
pub(super) fn lo_siguiente(ia: Ia, como: Situacion, nueva: bool) -> Option<(&'static str, Paso)> {
    match como {
        Situacion::NoEsta if ia.ficha().entra == Entra::SinCuenta => Some((t!("Instalar"), Paso::Instala)),
        Situacion::NoEsta => Some((t!("Conectar"), Paso::Instala)),
        Situacion::FaltaEntrar | Situacion::NoSeSabe => Some((t!("Entrar con mi cuenta"), Paso::Entra)),
        Situacion::HaFallado(paso) => Some((t!("Probar otra vez"), paso)),
        Situacion::Lista if nueva => Some((t!("Poner al día"), Paso::PonAlDia)),
        Situacion::Lista | Situacion::EnMarcha(_) => None,
    }
}

/// Qué pasa y qué toca, en una frase o dos.
fn frase(ia: Ia, como: Situacion, nueva: bool, hay_npm: bool, gestion: Option<&Gestion>) -> String {
    let nombre = ia.nombre();
    let sin_cuenta = ia.ficha().entra == Entra::SinCuenta;
    match como {
        // Google ha llevado a Antigravity las cuentas de cada uno, también las de pago.
        Situacion::NoEsta | Situacion::FaltaEntrar | Situacion::NoSeSabe | Situacion::HaFallado(Paso::Entra)
            if ia == Ia::Gemini =>
        {
            let falta = if como == Situacion::NoEsta { t!(" Necesita además Node.js, un programa gratis.") } else { "" };
            t!(
                "En Gemini ya solo se entra con una cuenta de empresa.{} Con la tuya de siempre, usa Antigravity, que \
                 también es de Google.",
                if hay_npm { "" } else { falta }
            )
        }
        Situacion::NoEsta if ia.pide_node() && !hay_npm => t!(
            "{nombre} necesita además Node.js, un programa gratis. Se instalan los dos, y Windows te pedirá permiso para el segundo."
        ),
        Situacion::NoEsta if sin_cuenta => t!("{nombre} se instala sola y se puede usar sin cuenta: trae modelos gratis."),
        Situacion::NoEsta => t!("{nombre} se instala sola. Después se abre tu navegador para que entres con tu cuenta."),
        Situacion::FaltaEntrar => t!("Falta entrar en {nombre}. Se hace en tu navegador, con tu cuenta de siempre."),
        Situacion::NoSeSabe => {
            t!("{nombre} está en este ordenador. Si aún no has entrado con tu cuenta, se hace en tu navegador.")
        }
        Situacion::Lista if nueva => t!("Hay un {nombre} más nuevo, y puede traer modelos nuevos."),
        Situacion::Lista => t!("{nombre} está lista. Elígela y empieza."),
        Situacion::EnMarcha(Paso::Instala) => t!("Instalando {nombre}. Mientras, puedes seguir a lo tuyo."),
        Situacion::EnMarcha(Paso::PonAlDia) => t!("Poniendo {nombre} al día. Lo que tengas hablado con ella no se pierde."),
        Situacion::EnMarcha(Paso::Entra) if gestion.is_some_and(|gestion| gestion.codigo.is_some()) => {
            t!("Escribe este código en la página que se ha abierto, y vuelve. Esto sigue solo.").into()
        }
        Situacion::EnMarcha(Paso::Entra) => {
            t!("Se abre tu navegador. Entra allí con tu cuenta y vuelve: esto sigue solo.").into()
        }
        Situacion::HaFallado(paso) => {
            let que = match paso {
                Paso::Instala => t!("No se ha podido instalar {nombre}."),
                Paso::Entra => t!("No se ha podido entrar en {nombre}."),
                Paso::PonAlDia => t!("No se ha podido poner {nombre} al día."),
            };
            let porque = gestion.and_then(|gestion| gestion.fallo.as_deref()).unwrap_or_default();
            [que.as_str(), porque].join(" ").trim().to_string()
        }
    }
}

type AlPedir = Rc<dyn Fn(Paso, &mut Window, &mut App)>;

/// Con `al_pedir` se empieza cada paso: poner una IA al día es cosa del taller, que antes tiene que cerrarla.
#[derive(IntoElement)]
pub struct Conexion {
    id: ElementId,
    ia: Ia,
    al_pedir: AlPedir,
}

pub fn conexion(
    id: impl Into<ElementId>,
    ia: Ia,
    al_pedir: impl Fn(Paso, &mut Window, &mut App) + 'static,
) -> Conexion {
    Conexion { id: id.into(), ia, al_pedir: Rc::new(al_pedir) }
}

impl RenderOnce for Conexion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (ia, como) = (self.ia, Cuentas::como_esta(self.ia, cx));
        let camino = window.use_keyed_state(self.id.clone(), cx, |_, _| Camino::nuevo(ia, como));
        camino.update(cx, |camino, cx| camino.va(ia, como, cx));
        let (t, nueva) = (cx.t(), Cuentas::hay_nueva(ia, cx));
        let gestion = Cuentas::gestion(ia, cx);
        let dicho = frase(ia, como, nueva, Instaladas::npm(cx).is_some(), gestion);
        let en_marcha = matches!(como, Situacion::EnMarcha(_));
        let (enlace, codigo) = gestion.map(|g| (g.enlace.clone(), g.codigo.clone())).unwrap_or_default();
        let orden = gestion.filter(|_| en_marcha).map(|gestion| gestion.orden.clone());
        let queda_el_codigo = en_marcha && gestion.is_some_and(|gestion| gestion.le_queda_el_codigo(ia));
        let mal = matches!(como, Situacion::HaFallado(_));

        let siguiente = lo_siguiente(ia, como, nueva).map(|(nombre, paso)| {
            let al_pedir = self.al_pedir.clone();
            Button::new("siguiente").primary().small().label(nombre).on_click(move |_, window, cx| al_pedir(paso, window, cx))
        });
        let copia = |que: String, id: &'static str, nombre: &'static str| {
            Button::new(id).small().outline().label(nombre).on_click(move |_, _, cx| {
                al_portapapeles(que.clone(), cx);
            })
        };
        let abre = enlace.clone().filter(|_| en_marcha).map(|enlace| {
            Button::new("abre").small().outline().label(t!("Abrir otra vez")).on_click(move |_, _, cx| cx.open_url(&enlace))
        });
        let copia_el_enlace = enlace.filter(|_| en_marcha && codigo.is_none()).map(|enlace| copia(enlace, "copia", t!("Copiar el enlace")));
        let copia_el_codigo = codigo.clone().filter(|_| en_marcha).map(|codigo| copia(codigo, "copia-codigo", t!("Copiar el código")));
        let con_codigo = queda_el_codigo.then(|| {
            Button::new("con-codigo")
                .small()
                .ghost()
                .label(t!("No se abre"))
                .tooltip(t!("Entrar con un código, en este ordenador o en el móvil"))
                .on_click(move |_, _, cx| Cuentas::entra_con_codigo(ia, cx))
        });
        let deja = (en_marcha || mal).then(|| {
            let nombre = if mal { t!("Dejarlo") } else { t!("Cancelar") };
            Button::new("deja").small().ghost().label(nombre).on_click(move |_, _, cx| Cuentas::cancela(ia, cx))
        });
        let hay_botones = siguiente.is_some() || en_marcha || mal;
        div()
            .id(self.id)
            .v_flex()
            .w_full()
            .min_w_0()
            .gap(px(10.))
            .child(div().max_w(px(420.)).child(camino))
            .child(div().min_w_0().line_height(rems(1.4)).when(mal, |frase| frase.text_color(t.grana())).child(dicho))
            .children(codigo.filter(|_| en_marcha).map(|codigo| {
                div().font_family(FIJA).text_size(rems(1.7)).line_height(rems(2.1)).text_color(t.azul_letra()).child(codigo)
            }))
            .when(hay_botones, |caja| {
                let botones = div().h_flex().flex_wrap().gap_2().children(siguiente).children(copia_el_codigo).children(abre);
                caja.child(botones.children(copia_el_enlace).children(con_codigo).children(deja))
            })
            .children(orden.map(|orden| {
                div().min_w_0().truncate().font_family(FIJA).text_xs().text_color(t.lana_tenue()).child(orden)
            }))
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Paso, Situacion, frase, lo_siguiente};
    use crate::ias::Ia;

    #[test]
    fn siempre_se_sabe_que_boton_sigue() {
        let sigue = |ia, como, nueva| lo_siguiente(ia, como, nueva).map(|(nombre, _)| nombre);
        assert_eq!(sigue(Ia::Claude, Situacion::NoEsta, false), Some("Conectar"));
        assert_eq!(sigue(Ia::OpenCode, Situacion::NoEsta, false), Some("Instalar"));
        assert_eq!(sigue(Ia::Claude, Situacion::FaltaEntrar, true), Some("Entrar con mi cuenta"));
        assert_eq!(sigue(Ia::Claude, Situacion::Lista, true), Some("Poner al día"));
        assert_eq!(sigue(Ia::Claude, Situacion::Lista, false), None);
        assert_eq!(sigue(Ia::Claude, Situacion::EnMarcha(Paso::Entra), true), None);
        assert_eq!(lo_siguiente(Ia::Claude, Situacion::HaFallado(Paso::Entra), false), Some(("Probar otra vez", Paso::Entra)));
    }

    #[test]
    fn si_hace_falta_otro_programa_se_dice_antes_de_empezar() {
        let dice = |ia, hay_npm| frase(ia, Situacion::NoEsta, false, hay_npm, None);
        assert!(dice(Ia::Gemini, false).contains("Node.js"));
        assert!(!dice(Ia::Gemini, true).contains("Node.js") && !dice(Ia::Claude, false).contains("Node.js"));
        assert!(dice(Ia::OpenCode, true).contains("sin cuenta"));
    }
}
