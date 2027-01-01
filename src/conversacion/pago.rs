// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Con qué se paga este chat: la cuenta de la persona o una clave suya. Lo segundo cobra por uso, y se tiene que ver.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;
use gpui_kit::*;

use super::elegir::lo_elegido;
use super::{Conversacion, Toque};
use crate::charla::Pieza;
use crate::claves::{Claves, LA_DE_WINDOWS};
use crate::guardado::Gusto;
use crate::ias::Ia;
use crate::idioma::{di, t};
use crate::listas::Listas;
use crate::motor::{Capacidades, FALTA_ENTRAR, Suceso};
use crate::tema::ConTintes as _;

/// Así empieza lo que se dice al cambiarlo. Si se cambia otra vez sin haber escrito, se corrige en su sitio.
const DESDE_AHORA: &str = "Desde tu próximo mensaje, ";

/// Lo que dice una IA cuando a quien le habla no le vale la clave, o se ha quedado sin saldo. Cada una con sus palabras.
fn que_le_pasa_a_la_clave(error: &str) -> Option<bool> {
    let dice = |partes: &[&str]| partes.iter().any(|parte| error.contains(parte));
    if error == FALTA_ENTRAR || dice(&["401", "/login", "Invalid API key", "invalid_api_key", "Unauthorized", "authentication_error"]) {
        return Some(false);
    }
    dice(&["402", "Credit balance is too low", "insufficient_quota", "Insufficient Balance"]).then_some(true)
}

/// Lo que contesta Claude a lo que se le manda sin haber entrado. Las demás lo dicen nada más abrirse, y ya se entiende.
fn falta_la_cuenta(ia: Ia, error: &str) -> bool {
    ia == Ia::Claude && error.ends_with("Please run /login") && !error.starts_with("Invalid API key")
}

impl Conversacion {
    /// «Con tu clave de OpenRouter (••••1234): se paga por uso», si es que sí.
    pub(super) fn por_uso(&self, cx: &App) -> Option<String> {
        let (uso, sabe) = (self.uso(), self.sabe(cx));
        let modelo = uso.modelo.clone().or_else(|| uso.va(&sabe).map(|(modelo, _)| modelo));
        // Lo de sus ajustes lo dice ella, y no la lista de un proveedor.
        let propias = Listas::de(self.hilo.ia, &self.hilo.proyecto, cx).unwrap_or_default();
        Claves::por_uso(self.hilo.ia, self.hilo.clave_de.as_deref(), modelo.as_deref(), &propias, cx)
    }

    /// Lo que se pone junto al modelo si cuesta dinero. En OpenCode, sin saber cuál es, no se puede asegurar.
    pub(super) fn lo_que_cobra(&self, cx: &App) -> Option<&'static str> {
        let no_se_sabe = || self.hilo.ia == Ia::OpenCode && self.uso().nombre(&self.sabe(cx)).is_none();
        self.por_uso(cx).map(|_| if no_se_sabe() { t!("Puede costar") } else { t!("Por uso") })
    }

    /// El modelo, por su nombre, y si cuesta dinero: lo que no es igual en dos chats con la misma IA.
    pub fn con_que_va(&self, cx: &App) -> (Option<String>, Option<&'static str>) {
        (self.uso().nombre(&self.sabe(cx)), self.lo_que_cobra(cx))
    }

    /// Lo que cuenta de sí misma al abrirse. Si resulta que cobra por uso y no se sabía, se dice en el chat.
    pub(super) fn dice_lo_que_sabe(&mut self, mut dice: Capacidades, cx: &mut Context<Self>) {
        let (ia, proyecto) = (self.hilo.ia, self.hilo.proyecto.clone());
        let ya_se_sabia = Listas::de(ia, &proyecto, cx).is_some_and(|sabe| sabe.cobra == Some(true));
        if self.abierta_con.is_none() && dice.cobra == Some(true) && !ya_se_sabia {
            let nombre = ia.nombre();
            let dicho = t!("{nombre} lleva una clave puesta en sus ajustes: este chat se paga por uso, no con tu plan.");
            self.nueva_pieza(Pieza::Aviso(dicho), cx);
        }
        if ia == Ia::OpenCode && !self.claves_dadas.is_empty() {
            // Con la clave de un proveedor delante puede empezar con uno de los suyos, y sin ella sería otro.
            dice.de_siempre = None;
        }
        Listas::apunta(ia, &proyecto, Claves::sin_lo_de_la_clave(self.abierta_con.as_deref(), dice), cx);
    }

    /// Se ha elegido pagar con otra cosa. Lo que esté haciendo ahora lo acaba como empezó.
    pub(super) fn paga_con(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        self.cambia_de_pago(gusto, cx);
        let como = match self.por_uso(cx) {
            Some(dicho) => a_media_frase(&dicho),
            None if self.hilo.clave_de.is_some() => t!("con el modelo de tu ordenador, que no cobra nadie").into(),
            None => t!("con tu cuenta de {}", self.hilo.ia.nombre()),
        };
        let corta = match self.de_fondo.len() {
            0 => String::new(),
            _ => t!(" Al mandarlo se cierra lo que tiene de fondo.").into(),
        };
        self.di_desde_cuando(format!("{}{como}.{corta}", di(DESDE_AHORA)), cx);
    }

    fn cambia_de_pago(&mut self, gusto: &Gusto, cx: &mut Context<Self>) {
        (self.hilo.modelo, self.hilo.esfuerzo) = (gusto.modelo.clone(), gusto.esfuerzo.clone());
        self.hilo.clave_de = gusto.clave_de.clone();
        self.antes = lo_elegido(&self.hilo);
        (self.modelo_en_uso, self.esfuerzo_en_uso) = (None, None);
        self.se_resiste = false;
        cx.emit(super::AvisoHilo::Cambia);
        cx.notify();
    }

    fn di_desde_cuando(&mut self, dicho: String, cx: &mut Context<Self>) {
        let ultima = self.charla.piezas.len().checked_sub(1);
        // En uno sin empezar ya lo dice el botón.
        let Some(ultima) = ultima else { return };
        match &mut self.charla.piezas[ultima] {
            Pieza::Aviso(antes) if antes.starts_with(di(DESDE_AHORA)) => {
                *antes = dicho;
                self.repinta(Toque::Cambia(ultima), cx);
            }
            _ => self.nueva_pieza(Pieza::Aviso(dicho), cx),
        }
    }

    /// Lo que está abierto lleva una clave que ya no es la que toca, o le falta una.
    pub(super) fn paga_de_otra_manera(&self, cx: &App) -> bool {
        self.motor.is_some() && (self.abierta_con != self.hilo.clave_de || self.claves_dadas != self.la_que_toca(cx))
    }

    /// Qué clave lleva este chat con lo que hay elegido, sin decirla.
    pub(super) fn la_que_toca(&self, cx: &App) -> String {
        Claves::huella(self.hilo.ia, self.hilo.clave_de.as_deref(), self.hilo.modelo.as_deref(), cx)
    }

    /// Se cierra, y al mandar se abre con lo nuevo.
    pub(super) fn suelta_si_paga_de_otra_manera(&mut self, cx: &App) {
        if self.se_abre_de_otra_manera(cx) {
            self.suelta_el_motor();
            self.de_fondo.clear();
            self.permisos.clear();
        }
    }

    /// Un fallo que es de la clave, o de no haber entrado, dicho en llano y con lo que toca hacer.
    pub(super) fn si_es_de_la_clave(&self, suceso: Suceso, cx: &App) -> Suceso {
        let en_llano = |error: String| match self.abierta_con.as_deref() {
            None if falta_la_cuenta(self.hilo.ia, &error) => FALTA_ENTRAR.into(),
            None => error,
            Some(clave_de) => match que_le_pasa_a_la_clave(&error) {
                Some(sin_saldo) => Claves::no_vale(clave_de, sin_saldo, cx),
                None => error,
            },
        };
        match suceso {
            Suceso::FinTurno { error: Some(error) } => Suceso::FinTurno { error: Some(en_llano(error)) },
            Suceso::Cerrado(Some(error)) => Suceso::Cerrado(Some(en_llano(error))),
            otro => otro,
        }
    }

    /// Sin cuenta, pero con una clave en Windows: se puede seguir con ella si la persona lo dice, sabiendo que cobra.
    pub(super) fn o_con_la_de_windows(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.hilo.ia != Ia::Claude || !Claves::hay_en_windows() {
            return None;
        }
        let usa = Button::new("con-la-de-windows").small().outline().label(t!("Usar esa clave")).on_click(cx.listener(|este, _, _, cx| {
            let gusto = Gusto { clave_de: Some(LA_DE_WINDOWS.into()), ..lo_elegido(&este.hilo) };
            // Acaba de leer que cobra, y es para lo que ya ha escrito: en el chat no hay nada que añadir.
            este.cambia_de_pago(&gusto, cx);
            este.repite_en_su_sitio(cx);
        }));
        let dicho = t!("O sin cuenta: en las variables de Windows tienes una clave de Anthropic. Con ella se paga por uso.");
        Some(
            div()
                .h_flex()
                .flex_wrap()
                .gap(px(10.))
                .text_sm()
                .child(div().flex_1().min_w(px(240.)).text_color(cx.t().lana_media()).child(dicho))
                .child(usa),
        )
    }
}

/// «Con tu clave…» → «con tu clave…», para seguir una frase.
fn a_media_frase(dicho: &str) -> String {
    let mut letras = dicho.chars();
    letras.next().map(|primera| primera.to_lowercase().chain(letras).collect()).unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::{FALTA_ENTRAR, a_media_frase, falta_la_cuenta, que_le_pasa_a_la_clave};
    use crate::ias::Ia;

    #[test]
    fn se_reconoce_cuando_el_fallo_es_de_la_clave() {
        for no_vale in [FALTA_ENTRAR, "Invalid API key · Please run /login", "API Error: 401 {\"type\":\"error\"}", "unexpected status 401 Unauthorized"] {
            assert_eq!(que_le_pasa_a_la_clave(no_vale), Some(false), "{no_vale}");
        }
        for sin_saldo in ["Credit balance is too low", "API Error: 402 Insufficient credits", "unexpected status 402 Payment Required"] {
            assert_eq!(que_le_pasa_a_la_clave(sin_saldo), Some(true), "{sin_saldo}");
        }
        assert_eq!(que_le_pasa_a_la_clave("API Error: 500 algo"), None);
    }

    #[test]
    fn sin_cuenta_claude_lo_dice_a_su_manera() {
        for falta in ["Not logged in · Please run /login", "Login expired · Please run /login"] {
            assert!(falta_la_cuenta(Ia::Claude, falta), "{falta}");
        }
        // Eso es de una clave que tiene en sus ajustes: entrar otra vez no la arregla.
        assert!(!falta_la_cuenta(Ia::Claude, "Invalid API key · Please run /login"));
        assert!(!falta_la_cuenta(Ia::Claude, "API Error: 500 algo") && !falta_la_cuenta(Ia::Codex, "Please run /login"));
    }

    #[test]
    fn sigue_una_frase() {
        assert_eq!(a_media_frase("Con tu clave"), "con tu clave");
        assert_eq!(a_media_frase(""), "");
    }
}
