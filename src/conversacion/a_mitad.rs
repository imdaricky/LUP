// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que se escribe mientras la IA trabaja: sale en el acto y ella lo lee sin parar, en cuanto acaba el paso en el que
//! está. Con Ctrl Intro deja lo que hace y contesta ya. A las que no saben leer a mitad les llega al acabar.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::piezas::ANCHO;
use super::{Conversacion, Recado, claude, estrecha, mientras};
use crate::hilo::Estado;
use crate::ias::Ia;
use crate::idioma::t;
use crate::motor::herramienta::recorta;
use crate::motor::{Imagen, Orden, lee_a_mitad, suelta_lo_escrito};
use crate::piezas::boton;
use crate::tema::ConTintes as _;

/// Qué se hace con un mensaje que aún no ha leído, si ella dice que no lo tiene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Luego {
    /// Sale al acabar.
    Espera,
    Fuera,
    /// Vuelve a salir, y esta vez para que lo deje todo.
    Ya,
}

struct Uno {
    id: String,
    recado: Recado,
    luego: Luego,
}

/// Los que han salido y aún no ha leído, en orden.
#[derive(Default)]
pub(super) struct DeCamino {
    van: Vec<Uno>,
    /// Ha acabado un turno y el que empieza con ellos aún no ha empezado.
    pub entre_turnos: bool,
}

impl DeCamino {
    pub fn vacio(&self) -> bool {
        self.van.is_empty()
    }

    pub fn recados(&self) -> impl Iterator<Item = &Recado> {
        self.van.iter().map(|uno| &uno.recado)
    }

    pub fn sale(&mut self, id: String, recado: Recado, ya: bool) {
        self.van.push(Uno { id, recado, luego: if ya { Luego::Ya } else { Luego::Espera } });
    }

    fn saca(&mut self, id: &str) -> Option<Uno> {
        let sitio = self.van.iter().position(|uno| uno.id == id)?;
        Some(self.van.remove(sitio))
    }

    pub fn leido(&mut self, id: &str) -> Option<Recado> {
        self.saca(id).map(|uno| uno.recado)
    }

    pub fn vuelve(&mut self, id: &str) -> Option<(Recado, Luego)> {
        self.saca(id).map(|uno| (uno.recado, uno.luego))
    }

    /// Lo que se hará con él si ella dice que no lo tiene. Devuelve si hay que pedirle que lo suelte.
    pub fn pide(&mut self, id: &str, luego: Luego) -> bool {
        let Some(uno) = self.van.iter_mut().find(|uno| uno.id == id) else { return false };
        if uno.luego == luego || uno.luego == Luego::Fuera {
            return false;
        }
        uno.luego = luego;
        true
    }

    /// El primero al que aún se le puede dar prisa.
    pub fn sin_prisa(&self) -> Option<String> {
        self.van.iter().find(|uno| uno.luego == Luego::Espera).map(|uno| uno.id.clone())
    }

    pub fn los_que_van(&self) -> impl Iterator<Item = String> {
        self.van.iter().map(|uno| uno.id.clone())
    }

    /// Ella ya no está para leerlos.
    pub fn vuelven_todos(&mut self) -> Vec<Recado> {
        self.entre_turnos = false;
        let quedan = std::mem::take(&mut self.van).into_iter().filter(|uno| uno.luego != Luego::Fuera);
        quedan.map(|uno| uno.recado).collect()
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Sale {
    /// Ahora, sin esperar a que acabe el turno.
    Dentro,
    AlAcabar,
    /// Parando lo que haga.
    Parando,
}

fn como_sale(ia: Ia, ya: bool, texto: &str, hay_cola: bool) -> Sale {
    // Una orden, como «/compact», no es para leerla a mitad.
    let la_lee = lee_a_mitad(ia) && !texto.starts_with('/');
    match (ya, la_lee) {
        (true, true) if suelta_lo_escrito(ia) => Sale::Dentro,
        (true, _) => Sale::Parando,
        (false, true) if !hay_cola => Sale::Dentro,
        (false, _) => Sale::AlAcabar,
    }
}

impl Conversacion {
    /// Con ella trabajando.
    pub(super) fn le_escribe(&mut self, recado: Recado, ya: bool, cx: &mut Context<Self>) {
        match (como_sale(self.hilo.ia, ya, &recado.texto, !self.cola.is_empty()), &self.motor) {
            (Sale::Dentro, Some(motor)) => {
                let imagenes: Vec<Imagen> = recado.adjuntos.iter().map(super::Adjunto::para_mandar).collect();
                let texto = match self.hilo.ia {
                    _ if self.solo_explica() => crate::clase::profe::dicho(&recado.texto),
                    Ia::Claude => claude::con_sus_agentes(&recado.texto, &self.sabe(cx).agentes),
                    _ => recado.texto.clone(),
                };
                let id = uuid::Uuid::new_v4().to_string();
                motor.dice(Orden::AMitad { id: id.clone(), texto, imagenes, ya });
                self.de_camino.sale(id, recado, ya);
                self.linea.update(cx, |linea, cx| linea.manda(cx));
            }
            (Sale::Parando, _) => {
                self.cola.push_front(recado);
                self.para(cx);
            }
            _ => self.cola.push_back(recado),
        }
        cx.notify();
    }

    /// Desde aquí ya es parte de la conversación, y en el sitio en el que ella lo ha leído.
    pub(super) fn ha_leido(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(recado) = self.de_camino.leido(id) else { return };
        self.de_camino.entre_turnos = false;
        self.cuenta_un_mensaje(&recado.texto);
        let toque = self.charla.persona(recado.texto.clone(), recado.adjuntos.len());
        self.apunta_las_mandadas(&recado.adjuntos);
        self.repinta(toque, cx);
        self.guarda(cx);
        self.enviado = recado;
        cx.emit(super::AvisoHilo::Cambia);
    }

    pub(super) fn ha_devuelto(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((recado, luego)) = self.de_camino.vuelve(id) else { return };
        match luego {
            Luego::Espera => self.cola.push_back(recado),
            Luego::Fuera => {}
            Luego::Ya => return self.le_escribe(recado, true, cx),
        }
        // Se esperaba que siguiera con él, y no hay ningún turno en marcha.
        if self.de_camino.entre_turnos && self.de_camino.vacio() {
            self.de_camino.entre_turnos = false;
            self.desde = None;
            match self.cola.pop_front() {
                Some(recado) => self.manda(recado, cx),
                None => self.pasa_a(Estado::Lista, cx),
            }
        }
        cx.notify();
    }

    /// Ctrl Intro sin nada escrito, o «Ahora mismo»: el primero que espera pasa delante de lo que esté haciendo.
    pub(super) fn da_prisa(&mut self, cx: &mut Context<Self>) {
        let espera = self.de_camino.sin_prisa();
        match (espera, &self.motor) {
            (Some(id), Some(motor)) if suelta_lo_escrito(self.hilo.ia) => {
                if self.de_camino.pide(&id, Luego::Ya) {
                    motor.dice(Orden::Retira(id));
                }
            }
            // Al pararla, lo que no haya leído vuelve y sale en el turno siguiente.
            (Some(_), _) => self.para(cx),
            (None, _) if !self.cola.is_empty() => self.para(cx),
            _ => {}
        }
        cx.notify();
    }

    fn quita(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.de_camino.pide(id, Luego::Fuera)
            && let Some(motor) = &self.motor
        {
            motor.dice(Orden::Retira(id.to_string()));
        }
        cx.notify();
    }

    /// Encima del cuadro: lo que aún no ha leído, y cuándo lo va a leer.
    pub(super) fn sin_leer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.de_camino.vacio() && self.cola.is_empty() {
            return None;
        }
        // En una estrecha, cuándo lo lee solo se dice al pasar por encima.
        let ancha = !estrecha(self.hueco);
        let (t, se_suelta, trabaja) = (cx.t(), suelta_lo_escrito(self.hilo.ia), self.trabaja());
        let te_espera = !self.permisos.is_empty();
        let primero = self.de_camino.sin_prisa();
        let mut filas: Vec<AnyElement> = vec![];
        for (n, uno) in self.de_camino.van.iter().enumerate().filter(|(_, uno)| uno.luego != Luego::Fuera) {
            let cuando = match uno.luego {
                Luego::Ya => t!("Lo deja todo y contesta").into(),
                _ if te_espera => t!("Lo lee cuando le contestes").into(),
                _ => mientras::al_acabar_el_paso(self.lleva_este_paso()),
            };
            let id = uno.id.clone();
            let quita = se_suelta.then(|| {
                boton(("quita-escrito", n), IconName::X, t!("Quitarlo, si aún no lo ha leído"))
                    .xsmall()
                    .on_click(cx.listener(move |este, _, _, cx| este.quita(&id, cx)))
            });
            let prisa = primero.as_ref() == Some(&uno.id);
            filas.push(self.uno_sin_leer(&uno.recado, cuando, ancha, prisa, quita, cx));
        }
        for (n, recado) in self.cola.iter().enumerate() {
            let cuando = match trabaja {
                true => t!("Lo lee en cuanto acabe"),
                false if self.dudas.hay() => t!("Sale en cuanto contestes"),
                false => t!("Sale con lo próximo que mandes"),
            }
            .to_string();
            let quita = boton(("quita-cola", n), IconName::X, t!("Quitarlo")).xsmall().on_click(cx.listener(move |este, _, _, cx| {
                este.cola.remove(n);
                cx.notify();
            }));
            let prisa = trabaja && n == 0 && primero.is_none();
            filas.push(self.uno_sin_leer(recado, cuando, ancha, prisa, Some(quita), cx));
        }
        let caja = div().v_flex().w_full().max_w(ANCHO).pb_2().gap_1().text_color(t.lana());
        Some(caja.children(filas).into_any_element())
    }

    fn uno_sin_leer(
        &self,
        recado: &Recado,
        cuando: String,
        ancha: bool,
        prisa: bool,
        quita: Option<Button>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.t();
        let dicho = match recado.texto.trim() {
            "" => t!("Una imagen").to_string(),
            texto => recorta(&texto.replace('\n', " "), 200),
        };
        // Con un permiso delante, esa tecla es para permitir.
        let con_la_tecla = prisa && self.permisos.is_empty();
        let ya = prisa.then(|| {
            let tecla = if con_la_tecla { t!(" (Ctrl Intro)") } else { "" };
            Button::new("ya")
                .ghost()
                .xsmall()
                .label(t!("Ahora mismo"))
                .tooltip(t!("{cuando}. Así deja lo que hace y contesta ya{tecla}"))
                .on_click(cx.listener(|este, _, _, cx| este.da_prisa(cx)))
        });
        let tecla = (con_la_tecla && ancha).then(|| div().flex_none().text_xs().text_color(t.lana_tenue()).child(t!("Ctrl Intro")));
        div()
            .h_flex()
            .gap_2()
            .h(px(32.))
            .text_sm()
            .text_color(t.lana_media())
            .child(div().flex_1().min_w_0().truncate().child(dicho))
            .when(ancha, |fila| fila.child(div().flex_none().text_xs().text_color(t.lana_tenue()).child(cuando)))
            .children(ya)
            .children(tecla)
            .children(quita)
            .into_any_element()
    }
}

#[cfg(test)]
mod pruebas {
    use super::{DeCamino, Luego, Sale, como_sale};
    use crate::conversacion::Recado;
    use crate::ias::Ia;

    fn con(ids: &[&str]) -> DeCamino {
        let mut van = DeCamino::default();
        for id in ids {
            van.sale(id.to_string(), Recado { texto: format!("mensaje {id}"), adjuntos: vec![] }, false);
        }
        van
    }

    #[test]
    fn al_dar_a_intro_lo_lee_mientras_trabaja_la_que_sabe() {
        for ia in [Ia::Claude, Ia::Codex] {
            assert_eq!(como_sale(ia, false, "y esto", false), Sale::Dentro);
        }
        assert_eq!(como_sale(Ia::Antigravity, false, "y esto", false), Sale::AlAcabar);
        // Una orden no es para leerla a mitad, y lo que se escribe detrás de ella va detrás.
        assert_eq!(como_sale(Ia::Claude, false, "/compact", false), Sale::AlAcabar);
        assert_eq!(como_sale(Ia::Claude, false, "y esto", true), Sale::AlAcabar);
    }

    #[test]
    fn con_ctrl_intro_contesta_ya_cualquiera() {
        assert_eq!(como_sale(Ia::Claude, true, "y esto", false), Sale::Dentro);
        assert_eq!(como_sale(Ia::Claude, true, "y esto", true), Sale::Dentro);
        assert_eq!(como_sale(Ia::Claude, true, "/compact", false), Sale::Parando);
        for ia in [Ia::Codex, Ia::Antigravity, Ia::Copilot] {
            assert_eq!(como_sale(ia, true, "y esto", false), Sale::Parando);
        }
    }

    #[test]
    fn cada_uno_se_va_cuando_lo_lee_y_solo_una_vez() {
        let mut van = con(&["a", "b"]);
        assert_eq!(van.leido("a").map(|recado| recado.texto).as_deref(), Some("mensaje a"));
        assert!(van.leido("a").is_none() && !van.vacio());
        assert_eq!(van.vuelve("b").map(|(recado, luego)| (recado.texto, luego)), Some(("mensaje b".into(), Luego::Espera)));
        assert!(van.vacio());
    }

    #[test]
    fn el_que_se_quita_o_se_adelanta_no_se_pide_dos_veces() {
        let mut van = con(&["a", "b"]);
        assert_eq!(van.sin_prisa().as_deref(), Some("a"));
        assert!(van.pide("a", Luego::Ya) && !van.pide("a", Luego::Ya) && !van.pide("no está", Luego::Ya));
        assert_eq!(van.sin_prisa().as_deref(), Some("b"));
        // Aunque ya se haya pedido que se adelante, se puede quitar.
        assert!(van.pide("a", Luego::Fuera) && !van.pide("a", Luego::Ya));
        assert_eq!(van.vuelve("a").map(|(_, luego)| luego), Some(Luego::Fuera));
        // Uno que ya ha salido con prisa no tiene más que dar.
        van.sale("c".into(), Recado::default(), true);
        van.pide("b", Luego::Fuera);
        assert_eq!(van.sin_prisa(), None);
    }

    #[test]
    fn si_se_cierra_a_mitad_no_se_pierde_ninguno_salvo_los_quitados() {
        let mut van = con(&["a", "b", "c"]);
        van.pide("b", Luego::Fuera);
        van.entre_turnos = true;
        let vuelven: Vec<String> = van.vuelven_todos().into_iter().map(|recado| recado.texto).collect();
        assert_eq!(vuelven, ["mensaje a", "mensaje c"]);
        assert!(van.vacio() && !van.entre_turnos);
    }
}
