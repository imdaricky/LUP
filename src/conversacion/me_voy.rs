// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «/away»: la persona deja un objetivo y se va. Se guarda cómo está la carpeta, la IA sigue hasta cumplirlo y se le
//! hace comprobarlo otra vez. A lo que pida permiso contesta Lup: lo de su carpeta, sí; lo demás, no, y queda apuntado.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::*;
use serde_json::json;

use super::sola::{boton_de_linea, linea};
use super::lo_hecho::Acabado;
use super::{Adjunto, Conversacion, Recado, modo_para};
use crate::charla::Pieza;
use crate::hilo::Estado;
use crate::ias::{Habla, Ia};
use crate::idioma::{di, en_los_dos, t};
use crate::motor::herramienta::{a_la_vista, cambios, describe, orden_entera, primera_linea, recorta};
use crate::encierro::Juicio;
use crate::motor::{ClaseOpcion, ClasePermiso, Orden, Permiso, Respuesta};
use crate::piezas::ahora;
use crate::puntos::Puntos;
use crate::sistema::Despierto;
use crate::solo::encargo::{self, CABE, Encargo, Fin, ORDEN, Toca, VUELTAS, sigue_por_su_cuenta};
use crate::solo::se_ve::ME_VOY;
use crate::solo::{limites, plan, tarda};
use crate::tema::ConTintes as _;

/// Lo que se espera a ver si las que persiguen su objetivo siguen solas, antes de empujarlas.
const POR_SU_CUENTA: u64 = 4;

/// Con qué se abre Claude: lo que se le pide, y lo que no le deja hacer su propio programa diga lo que diga quien mande.
/// En una sola línea, que en Windows a veces se abre desde un `.cmd`, y ahí no caben más.
pub(super) fn argumentos(encargo: &Encargo) -> Vec<String> {
    const NO: [&str; 22] = [
        "Bash(git push:*)", "Bash(git branch -D:*)", "Bash(git branch -d:*)", "Bash(git branch --delete:*)",
        "Bash(git reset --hard:*)", "Bash(git clean:*)", "Bash(git stash drop:*)", "Bash(git stash clear:*)",
        "PowerShell(git push:*)", "PowerShell(git branch -D:*)", "PowerShell(git branch -d:*)", "PowerShell(git reset --hard:*)",
        "Read(**/.env)", "Read(**/.env.local)", "Read(**/.env.production)", "Read(**/*.pem)", "Read(**/id_rsa)",
        "Read(**/id_ed25519)", "Read(~/.ssh/**)", "Edit(**/.env)", "Edit(**/.git/**)", "Edit(**/.claude/**)",
    ];
    let normas = encargo.normas().replace('\n', " ");
    let ajustes = json!({"permissions": {"deny": NO}}).to_string();
    vec!["--append-system-prompt".into(), normas, "--settings".into(), ajustes]
}

/// Hasta dónde llega, y dónde eso es solo un aviso: que la persona sepa lo que deja.
fn lo_que_puede(ia: Ia) -> String {
    let suyo = match ia.ficha().habla {
        Habla::Claude => t!("ni a lo que ya le tengas permitido siempre.").to_string(),
        Habla::Codex => t!("ni a lo que solo lea fuera de la carpeta.").to_string(),
        _ => t!("y {} no siempre pregunta antes: es sobre todo un aviso.", ia.nombre()),
    };
    t!(
        "Lup le dirá que no a subir nada, borrar ramas, salir de la carpeta y abrir claves, y te lo apunta. No llega a lo \
         que hagan por dentro los programas que lance, {suyo} Tus archivos están guardados por si quieres volver."
    )
}

impl Conversacion {
    /// Los archivos del encargo se guardan aparte de los de cada turno, para no mezclarlos.
    pub(super) fn su_punto(&self) -> u64 {
        crate::puntos::del_encargo(self.hilo.id)
    }

    /// Lo escrito en el cuadro, si es irse. Devuelve si lo era.
    pub(super) fn se_va(&mut self, texto: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(objetivo) = encargo::pedido(texto) else { return false };
        let no = if self.solo_explica() {
            Some(t!("Este chat solo explica: no puede quedarse trabajando. Para eso, abre otro.").into())
        } else if objetivo.is_empty() {
            Some(t!("Escribe detrás lo que quieres que haga. Por ejemplo: {ORDEN} que pasen todas las pruebas"))
        } else if objetivo.chars().count() > CABE {
            Some(t!("Es muy largo: que no pase de {CABE} letras. Lo demás puede ir en un archivo y se lo nombras."))
        } else if self.sola.encargo.is_some() {
            Some(t!("Ya tiene un encargo. Páralo y le dejas otro.").into())
        } else {
            None
        };
        if let Some(no) = no {
            let ya_dicho = matches!(self.charla.piezas.last(), Some(Pieza::Aviso(aviso)) if *aviso == no);
            if !ya_dicho {
                self.nueva_pieza(Pieza::Aviso(no), cx);
            }
            return true;
        }
        let objetivo = objetivo.to_string();
        let adjuntos = std::mem::take(&mut self.adjuntos);
        self.vacia_el_cuadro(window, cx);
        if self.trabaja() {
            self.sola.luego = Some(objetivo);
            self.apunta_si_esta_a_medias(cx);
            cx.notify();
        } else {
            self.empieza_el_encargo(objetivo, adjuntos, cx);
        }
        true
    }

    /// Un chat nuevo que empieza con «/away …».
    pub(super) fn empieza_yendose(&mut self, recado: &Recado, cx: &mut Context<Self>) -> bool {
        if self.solo_explica() {
            return false;
        }
        let Some(objetivo) = encargo::pedido(&recado.texto).filter(|pide| !pide.is_empty() && pide.chars().count() <= CABE) else {
            return false;
        };
        self.empieza_el_encargo(objetivo.to_string(), recado.adjuntos.clone(), cx);
        true
    }

    /// Lo que hacía ha fallado: el encargo no llega a empezar, y se dice.
    pub(super) fn no_empieza(&mut self, objetivo: &str, cx: &mut Context<Self>) {
        let dicho = t!("El encargo no ha empezado, porque lo anterior ha fallado: {}", recorta(objetivo, 200));
        self.nueva_pieza(Pieza::Aviso(dicho), cx);
    }

    pub(super) fn empieza_el_encargo(&mut self, objetivo: String, adjuntos: Vec<Adjunto>, cx: &mut Context<Self>) {
        self.deja_lo_cortado(cx);
        let encargo = Encargo::nuevo(objetivo.clone(), self.hilo.modo.clone(), ahora());
        let (suyo, carpeta) = (self.su_punto(), self.hilo.proyecto.clone());
        Puntos::empieza(suyo, &carpeta, cx);
        Puntos::numera(suyo, &carpeta, &encargo.punto, cx);
        let sale = Recado { texto: format!("{}{objetivo}", di(ME_VOY)), adjuntos };
        let lee = encargo.empieza(self.hilo.ia);
        self.va_con(encargo, sale, lee, cx);
        self.nueva_pieza(Pieza::Aviso(lo_que_puede(self.hilo.ia)), cx);
    }

    /// Se pone con él, sea nuevo o uno que se cortó.
    pub(super) fn va_con(&mut self, encargo: Encargo, sale: Recado, lee: String, cx: &mut Context<Self>) {
        // Claude tiene que abrirse de otra manera. Con lo que deje de fondo no se puede: se cierra con él.
        if self.hilo.ia == Ia::Claude && self.motor.is_some() {
            self.suelta_el_motor();
            self.permisos.clear();
            if !std::mem::take(&mut self.de_fondo).is_empty() {
                self.nueva_pieza(Pieza::Aviso(t!("Lo que tenía de fondo se ha parado para empezar el encargo.").into()), cx);
            }
        }
        let quedan = encargo.hasta.saturating_sub(ahora());
        self.sola.acabado = None;
        self.sola.fin = None;
        self.sola.encargo = Some(encargo.clone());
        self.sola.con_objetivo = sigue_por_su_cuenta(self.hilo.ia);
        self.sola.despierto = Some(Despierto::nuevo());
        self.sola.reloj = Some(cx.spawn(async move |este, cx| {
            cx.background_executor().timer(Duration::from_secs(quedan)).await;
            este.update(cx, |este, cx| este.se_acaba_el_tiempo(cx)).ok();
        }));
        // Con menos mano no avanzaría, y sin preguntar nada no habría a qué decirle que no.
        self.pon_modo(modo_para(self.hilo.ia, "acceptEdits"), cx);
        self.sola.lee = Some(lee);
        self.manda(sale, cx);
        if self.hilo.ia == Ia::Codex
            && let Some(motor) = &self.motor
        {
            motor.dice(Orden::Objetivo(Some(encargo.objetivo)));
        }
        self.apunta_si_esta_a_medias(cx);
    }

    fn se_acaba_el_tiempo(&mut self, cx: &mut Context<Self>) {
        self.sola.fin.get_or_insert(Fin::Tiempo);
        if self.trabaja() {
            self.para(cx);
        } else {
            self.acaba_el_encargo(cx);
            self.pasa_a(Estado::Lista, cx);
        }
    }

    /// Ha acabado un turno con el encargo en marcha. Devuelve si sigue.
    pub(super) fn sigue_con_el_encargo(&mut self, error: Option<&str>, cerrado: bool, cx: &mut Context<Self>) -> bool {
        if self.sola.fin.is_some() {
            self.acaba_el_encargo(cx);
            return false;
        }
        if let Some(error) = error {
            let sin_plan = plan::se_ha_acabado(error);
            let hora = self.hora_del_plan(cx).filter(|_| sin_plan && !cerrado);
            if let (Some(hora), Some(encargo)) = (hora, self.sola.encargo.as_mut().filter(|uno| !uno.ha_esperado)) {
                encargo.ha_esperado = true;
                self.espera_hasta(hora, cx);
                return true;
            }
            self.sola.fin = Some(if sin_plan { Fin::SinPlan } else { Fin::Fallo(primera_linea(&a_la_vista(error))) });
            self.acaba_el_encargo(cx);
            return false;
        }
        // Lo que le haya escrito la persona va antes; y con sus agentes en marcha, sigue ella cuando acaben.
        if !self.de_camino.vacio() || !self.cola.is_empty() || self.agentes.en_corto().is_some() {
            return false;
        }
        let espera = if sigue_por_su_cuenta(self.hilo.ia) { tarda("LUP_RESPIRO", POR_SU_CUENTA) } else { 0 };
        self.sola.respiro = Some(cx.spawn(async move |este, cx| {
            cx.background_executor().timer(Duration::from_millis(300 + espera * 1_000)).await;
            este.update(cx, |este, cx| este.da_otra_vuelta(cx)).ok();
        }));
        true
    }

    fn da_otra_vuelta(&mut self, cx: &mut Context<Self>) {
        if let Some(este) = self.sola.respiro.take() {
            este.detach();
        }
        if self.trabaja() {
            return;
        }
        let (dicho, ha_cambiado) = self.lo_del_ultimo_turno();
        let Some(encargo) = self.sola.encargo.as_mut() else { return };
        let toca = encargo.que_toca(&dicho, ha_cambiado, ahora());
        if let Some((se_ve, lee)) = encargo.mensaje(&toca) {
            self.sola.lee = Some(lee);
            self.manda(Recado { texto: se_ve.into(), adjuntos: vec![] }, cx);
            return self.apunta_si_esta_a_medias(cx);
        }
        if let Toca::Acaba(fin) = toca {
            self.sola.fin = Some(fin);
            self.acaba_el_encargo(cx);
            self.pasa_a(Estado::Lista, cx);
        }
    }

    /// Lo último que ha dicho, y si en ese turno ha cambiado algún archivo.
    fn lo_del_ultimo_turno(&self) -> (String, bool) {
        let suyas = || self.charla.piezas.iter().rev().take_while(|pieza| !matches!(pieza, Pieza::Persona { .. }));
        let dicho = suyas().find_map(|pieza| match pieza {
            Pieza::Respuesta { texto, .. } if !texto.trim().is_empty() => Some(texto.clone()),
            _ => None,
        });
        let cambia = suyas().any(|pieza| match pieza {
            Pieza::Paso(paso) => {
                paso.resultado.as_ref().is_none_or(|fin| !fin.error) && !cambios(&paso.nombre, &paso.entrada).is_empty()
            }
            _ => false,
        });
        (dicho.unwrap_or_default(), cambia)
    }

    /// Los archivos que dice ella que ha cambiado desde que se le dejó solo.
    fn lo_tocado(&self) -> Vec<String> {
        let empieza = |pieza: &&Pieza| matches!(pieza, Pieza::Persona { texto, .. } if en_los_dos(ME_VOY).iter().any(|una| texto.starts_with(una)));
        let suyas = self.charla.piezas.iter().rev().take_while(|pieza| !empieza(pieza));
        let pasos = suyas.filter_map(|pieza| match pieza {
            Pieza::Paso(paso) => Some(cambios(&paso.nombre, &paso.entrada)),
            _ => None,
        });
        pasos.flatten().map(|cambio| cambio.ruta).collect()
    }

    /// Cumplido o no, aquí se acaba. Por qué está en `fin`.
    pub(super) fn acaba_el_encargo(&mut self, cx: &mut Context<Self>) {
        let fin = self.sola.fin.take().unwrap_or(Fin::Vuelta);
        let Some(encargo) = self.sola.encargo.take() else { return };
        (self.sola.respiro, self.sola.reloj, self.sola.despierto, self.sola.lee) = (None, None, None, None);
        self.sola.plan.olvida();
        let (suyo, carpeta, tocados) = (self.su_punto(), self.hilo.proyecto.clone(), self.lo_tocado());
        Puntos::acaba(suyo, &carpeta, &tocados, cx);
        // A Claude se le quita al abrirlo otra vez; a Codex, ya.
        if self.hilo.ia == Ia::Codex && std::mem::take(&mut self.sola.con_objetivo)
            && let Some(motor) = &self.motor
        {
            motor.dice(Orden::Objetivo(None));
        }
        let (modo, tardo) = (encargo.modo.clone(), ahora().saturating_sub(encargo.empezo));
        self.sola.acabado = Some(Acabado::nuevo(encargo, fin, Some(tardo)));
        self.pon_modo(&modo, cx);
        self.mira_si_puede_volver(cx);
        self.apunta_si_esta_a_medias(cx);
        cx.notify();
    }

    // -----------------------------------------------------------------------------------------
    // Los permisos

    /// Con nadie delante contesta Lup. Devuelve el permiso si es para la persona.
    pub(super) fn contesta_por_ti(&mut self, permiso: Permiso, cx: &mut Context<Self>) -> Option<Permiso> {
        // Encerrada en una carpeta, lo que se le preguntaría a la persona es que no: no está.
        let encerrada = self.encierro().filter(|_| permiso.clase == ClasePermiso::Accion);
        let cabe = encerrada.is_none_or(|encierro| encierro.mira(&permiso.herramienta, &permiso.entrada) == Juicio::Deja);
        let (Some(encargo), Some(motor)) = (&mut self.sola.encargo, &self.motor) else { return Some(permiso) };
        let si = permiso.opciones.iter().find(|opcion| opcion.clase == ClaseOpcion::Permitir).map(|opcion| opcion.id.clone());
        let puede = limites::mira(&permiso, &self.hilo.proyecto)
            .and_then(|()| if cabe { Ok(()) } else { Err(limites::Motivo::Encerrada) })
            .and_then(|()| si.ok_or(limites::Motivo::NoSeSabe));
        let respuesta = match puede {
            Ok(si) => Respuesta::Opcion(si),
            Err(motivo) => {
                encargo.niega(que_queria(&permiso), motivo);
                Respuesta::No(motivo.para_ella())
            }
        };
        let negado = matches!(respuesta, Respuesta::No(_));
        motor.dice(Orden::Responder { permiso, respuesta });
        if negado {
            self.apunta_si_esta_a_medias(cx);
            cx.notify();
        }
        None
    }

    // -----------------------------------------------------------------------------------------
    // Lo que se ve

    pub(super) fn linea_del_encargo(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.t();
        let Some(encargo) = &self.sola.encargo else {
            let objetivo = recorta(self.sola.luego.as_deref().unwrap_or_default(), 160);
            let deja = boton_de_linea("no-me-voy", t!("Quitar")).on_click(cx.listener(|este, _, _, cx| {
                este.sola.luego = None;
                este.apunta_si_esta_a_medias(cx);
                cx.notify();
            }));
            return linea(IconName::Moon, t!("En cuanto acabe, se pone con esto: {objetivo}"), [deja], cx).into_any_element();
        };
        let como = match (encargo.vueltas, encargo.comprueba) {
            (_, true) => t!("Lo está comprobando otra vez").to_string(),
            (0, _) => t!("Sigue sola").to_string(),
            (vueltas, _) => t!("Sigue sola, vuelta {} de {VUELTAS}", vueltas + 1),
        };
        let noes = match encargo.negados.len() {
            0 => String::new(),
            1 => t!(" Le ha dicho que no a una cosa.").to_string(),
            otras => t!(" Le ha dicho que no a {otras} cosas."),
        };
        let dicho = div()
            .child(t!("{como}, como mucho hasta las {}.{noes}", plan::a_las(encargo.hasta)))
            .child(div().truncate().text_color(t.lana_tenue()).child(primera_linea(&encargo.objetivo)));
        let vuelto = boton_de_linea("he-vuelto", t!("Ya he vuelto"))
            .tooltip(t!("Para lo que está haciendo y deja el encargo"))
            .on_click(cx.listener(|este, _, _, cx| este.para(cx)));
        linea(IconName::Moon, dicho, [vuelto], cx).into_any_element()
    }

}

/// «git push», «Edita .env».
fn que_queria(permiso: &Permiso) -> String {
    let dicho = orden_entera(&permiso.herramienta, &permiso.entrada).map(|orden| primera_linea(&orden));
    let dicho = dicho.unwrap_or_else(|| {
        let que = describe(&permiso.herramienta, &permiso.entrada);
        format!("{} {}", que.verbo, que.objeto)
    });
    recorta(a_la_vista(&dicho).trim(), 120)
}

#[cfg(test)]
mod pruebas {
    use serde_json::{Value, json};

    use super::{argumentos, lo_que_puede, que_queria};
    use crate::ias::Ia;
    use crate::motor::{ClasePermiso, Permiso};
    use crate::solo::encargo::Encargo;

    #[test]
    fn claude_se_abre_sin_poder_empujar_ni_leer_claves_y_en_una_sola_linea() {
        let suyos = argumentos(&Encargo::nuevo("Uno\ny dos".into(), "default".into(), 1));
        // En un .cmd, una línea nueva no deja ni abrirlo.
        assert!(suyos.iter().all(|uno| !uno.contains('\n')), "{suyos:?}");
        let ajustes: Value = serde_json::from_str(&suyos[3]).unwrap();
        let no = ajustes["permissions"]["deny"].as_array().unwrap();
        for una in ["Bash(git push:*)", "Read(**/.env)"] {
            assert!(no.contains(&json!(una)), "{una}");
        }
    }

    #[test]
    fn se_dice_hasta_donde_llega_con_cada_una() {
        for (ia, dice) in [(Ia::Claude, "permitido siempre"), (Ia::Codex, "solo lea fuera"), (Ia::OpenCode, "sobre todo un aviso")] {
            assert!(lo_que_puede(ia).contains(dice), "{}", ia.nombre());
        }
    }

    #[test]
    fn de_lo_que_queria_hacer_se_dice_la_orden_tal_cual() {
        let pide = |herramienta: &str, entrada: Value| Permiso {
            id: "1".into(), herramienta: herramienta.into(), entrada, opciones: vec![], clase: ClasePermiso::Accion,
            de: None, avisos: vec![], delicado: false, para_contestar: Value::Null,
        };
        // Lo que dice de sí misma no cuenta: cuenta la orden.
        let orden = json!({"command": "git push -f\nls", "description": "Guardar los cambios"});
        assert_eq!(que_queria(&pide("Bash", orden)), "git push -f");
        assert_eq!(que_queria(&pide("Edit", json!({"file_path": "C:\\otra\\a.rs"}))), "Edita a.rs");
    }
}
