// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! «/encierra src» (o «/freeze src»): este chat solo cambia archivos de esa carpeta. «/suelta» lo quita.

use gpui_kit::component::button::Button;
use gpui_kit::*;

use super::permiso::sin_molestar;
use super::{AvisoHilo, Conversacion};
use crate::charla::Pieza;
use crate::encierro::{Encierro, Juicio, NO_ES_BARRERA};
use crate::ias::{Habla, Ia};
use crate::escribir::ajuste;
use crate::idioma::{di, t};
use crate::motor::herramienta::{Clase, describe, nombre_de_archivo, recorta};
use crate::motor::{ClaseOpcion, ClasePermiso, Orden, Permiso, Respuesta};
use crate::sugerencias::{DeEncierro, de_encierro};

impl Conversacion {
    pub(super) fn encierro(&self) -> Option<Encierro> {
        self.hilo.encierro.as_deref().map(|carpeta| Encierro::nuevo(&self.hilo.proyecto, carpeta))
    }

    /// Si lo escrito es una de estas órdenes, se hace y no se manda. Si la IA tiene una que se llama igual, es suya.
    pub(super) fn es_de_encierro(&mut self, dicho: &str, cx: &mut Context<Self>) -> bool {
        let Some((orden, que)) = de_encierro(dicho) else { return false };
        if self.sabe(cx).ordenes.iter().any(|suya| suya.nombre == orden || suya.otros.iter().any(|otro| otro == orden)) {
            return false;
        }
        match que {
            DeEncierro::Suelta => self.encierra(None, cx),
            DeEncierro::En(carpeta) => self.encierra(Some(carpeta), cx),
        }
        true
    }

    pub(super) fn encierra(&mut self, carpeta: Option<String>, cx: &mut Context<Self>) {
        let carpeta = match carpeta.map(|dicha| la_carpeta(&self.hilo.proyecto, &dicha)).transpose() {
            Ok(carpeta) => carpeta,
            Err(pega) => return self.nueva_pieza(Pieza::Aviso(pega), cx),
        };
        if self.hilo.encierro == carpeta {
            return;
        }
        let dice = match &carpeta {
            Some(carpeta) => t!(
                "Encerrado en «{carpeta}»: si quiere cambiar un archivo de fuera, se le dice que no. Las órdenes de \
                 consola te las pregunta siempre, porque pueden tocar cualquier cosa: es un aviso, no una barrera."
            ),
            None => t!("Ya no está encerrado: puede cambiar todo el proyecto.").into(),
        };
        self.hilo.encierro = carpeta;
        let desde_cuando = if self.motor.is_some() && self.trabaja() { t!(" Vale del todo desde tu próximo mensaje.") } else { "" };
        self.nueva_pieza(Pieza::Aviso(format!("{dice}{desde_cuando}")), cx);
        if let Some(motor) = self.motor.as_ref().filter(|_| self.hilo.ia != Ia::Claude) {
            motor.dice(Orden::Modo(self.modo_que_se_le_dice().into()));
        }
        self.contesta_lo_pendiente(cx);
        self.guarda(cx);
        cx.emit(AvisoHilo::Cambia);
        cx.notify();
    }

    /// Claude avisa antes de cada cosa que hace. Las demás solo avisan de lo que piden: encerradas, tienen que pedirlo
    /// todo, y lo que esté bien se les dice desde aquí.
    pub(super) fn modo_que_se_le_dice(&self) -> &str {
        match self.hilo.modo.as_str() {
            modo @ ("plan" | "default") => modo,
            modo if self.hilo.encierro.is_none() || self.hilo.ia.ficha().habla == Habla::Claude => modo,
            _ => "default",
        }
    }

    /// Lo que está abierto no sabe aún que se ha encerrado, o que ya no lo está.
    fn abierta_con_otro_encierro(&self) -> bool {
        self.motor.is_some() && self.hilo.ia == Ia::Claude && self.encierro_puesto != self.hilo.encierro
    }

    /// Hay que cerrarla y volver a abrirla para que sepa lo que se ha elegido.
    pub(super) fn se_abre_de_otra_manera(&self, cx: &App) -> bool {
        self.paga_de_otra_manera(cx) || self.abierta_con_otro_encierro()
    }

    /// Lo que se contesta a un permiso sin preguntarle a la persona, si no hace falta.
    pub(super) fn contesta_sola(&self, permiso: &mut Permiso) -> Option<Respuesta> {
        let encierro = self.encierro().filter(|_| permiso.clase == ClasePermiso::Accion && !self.solo_explica());
        let Some(encierro) = encierro else { return sin_molestar(&self.hilo.modo, permiso) };
        match encierro.mira(&permiso.herramienta, &permiso.entrada) {
            Juicio::No(porque) => Some(Respuesta::No(porque)),
            Juicio::Pregunta => {
                // Un «siempre» no valdría: se va a volver a preguntar.
                permiso.opciones.retain(|opcion| opcion.clase != ClaseOpcion::PermitirSiempre);
                let aviso = t!("Encerrado en «{}», pero esto {NO_ES_BARRERA}", self.hilo.encierro.as_deref()?, NO_ES_BARRERA = di(NO_ES_BARRERA));
                if !permiso.avisos.contains(&aviso) {
                    permiso.avisos.push(aviso);
                }
                None
            }
            Juicio::Deja => {
                let edita = describe(&permiso.herramienta, &permiso.entrada).clase == Clase::Edicion;
                let si = permiso.opciones.iter().find(|opcion| opcion.clase == ClaseOpcion::Permitir);
                match si.filter(|_| edita && self.hilo.modo == "acceptEdits") {
                    Some(si) => Some(Respuesta::Opcion(si.id.clone())),
                    None => sin_molestar(&self.hilo.modo, permiso),
                }
            }
        }
    }

    /// A Claude el porqué le llega y lo cuenta. Las demás solo oyen que no: lo que ha pasado se dice aquí.
    pub(super) fn cuenta_lo_negado(&mut self, permiso: &Permiso, cx: &mut Context<Self>) {
        let Some(carpeta) = self.hilo.encierro.as_deref().filter(|_| self.hilo.ia != Ia::Claude) else { return };
        let que = describe(&permiso.herramienta, &permiso.entrada).objeto;
        let dice = t!("No se le ha dejado cambiar «{}»: el chat está encerrado en «{carpeta}».", recorta(&que, 60));
        self.nueva_pieza(Pieza::Aviso(dice), cx);
    }

    pub(super) fn donde_esta_encerrado(&self, cx: &mut Context<Self>) -> Option<Button> {
        let carpeta = self.hilo.encierro.as_deref()?;
        let corto = recorta(&nombre_de_archivo(carpeta), 24);
        let boton = ajuste("encierro", true, cx)
            .label(t!("Solo en {corto}"))
            .tooltip(t!("Solo cambia archivos de «{carpeta}», y pregunta por cada orden. Tócalo para soltarlo"));
        Some(boton.on_click(cx.listener(|este, _, _, cx| este.encierra(None, cx))))
    }
}

/// La carpeta que se ha dicho, desde el proyecto y como se llama de verdad.
fn la_carpeta(proyecto: &std::path::Path, dicha: &str) -> Result<String, String> {
    let limpia = dicha.trim().trim_start_matches('@').trim_matches('"').replace('\\', "/");
    let limpia = limpia.trim_end_matches('/').trim_start_matches("./");
    if limpia.is_empty() {
        return Err(t!("Di en qué carpeta: «/encierra src».").into());
    }
    let no_esta = || t!("No hay ninguna carpeta «{}» en este proyecto.", recorta(limpia, 60));
    let sitio = crate::red::desde(proyecto, limpia).filter(|sitio| sitio.is_dir()).ok_or_else(no_esta)?;
    let corta = crate::disco::dentro(&sitio, proyecto).ok_or_else(no_esta)?.to_string_lossy().replace('\\', "/");
    if corta.is_empty() || corta.split('/').any(|trozo| trozo == "..") {
        return Err(no_esta());
    }
    Ok(corta)
}

#[cfg(test)]
mod pruebas {
    use super::la_carpeta;
    use crate::repo::pruebas::{Carpeta, pon};

    #[test]
    fn la_carpeta_se_dice_como_salga() {
        let base = Carpeta::nueva("encierra");
        pon(&base, "src/motor/uno.rs", "uno\n");
        for dicha in ["src/motor", "src/motor/", r"src\motor", "@src/motor/", "\"src/motor\"", " ./src/motor "] {
            assert_eq!(la_carpeta(&base, dicha).as_deref(), Ok("src/motor"), "{dicha}");
        }
        for mal in ["", "no-esta", "src/motor/uno.rs", "..", "src/../..", r"C:\Windows", "."] {
            assert!(la_carpeta(&base, mal).is_err(), "{mal}");
        }
    }
}
