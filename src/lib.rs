// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lup: un sitio para trabajar con muchas IA a la vez.
#![recursion_limit = "512"]

mod agentes;
mod arbol;
mod archivo;
mod ayuda;
mod cambios;
mod capas;
mod charla;
mod choques;
mod clase;
mod confianza;
mod claves;
mod conversacion;
mod dicho;
mod disco;
mod discord;
mod copias;
mod cuentas;
mod duna;
mod edicion;
mod efectos;
mod encierro;
mod enlace;
mod escribir;
mod esfuerzo;
mod esquema;
mod flotante;
mod gasto;
mod guardado;
mod hilo;
mod historial;
mod ias;
mod idioma;
mod imagenes;
mod lanzador;
mod largos;
mod letra;
mod listas;
mod lleno;
mod logos;
mod marca;
mod marcar;
mod mesa;
mod modelos;
mod motor;
mod otro_lado;
mod paleta;
mod papelera;
mod pestanas;
mod piezas;
mod puntos;
mod rastreo;
mod recuerdos;
mod red;
mod repo;
mod resguardo;
mod selector;
mod sistema;
mod solo;
mod sugerencias;
mod taller;
mod tema;
mod terminal;
mod tu_sistema;
mod ventana;
mod visor;
mod volver;

use std::path::PathBuf;

use gpui_kit::component::TitleBar;
use gpui_kit::*;

pub use crate::edicion::Edicion;

use crate::cambios::{Revision, Turnos};
use crate::capas::Capas;
use crate::clase::Clase;
use crate::copias::Copias;
use crate::guardado::{Cuaderno, DeAntes};
use crate::idioma::t;
use crate::puntos::Puntos;
use crate::taller::Taller;
use crate::tema::Tintes;
use crate::ventana::Ventana;

pub fn arranca(edicion: Edicion) {
    edicion::pon(edicion);
    let nombre = edicion.nombre();
    // SAFETY: es lo primero que se hace, sin más hilos en marcha.
    // Si Lup se abre desde un terminal de Claude, el Claude de dentro creería que ya hay otro.
    unsafe {
        for (variable, _) in std::env::vars_os() {
            let suya = variable.to_string_lossy();
            if suya == "CLAUDECODE" || suya == "CLAUDE_PID" || suya.starts_with("CLAUDE_CODE_") {
                std::env::remove_var(&variable);
            }
        }
    }
    let sitio = guardado::sitio();
    let abre: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .filter_map(|ruta| std::path::absolute(ruta).ok())
        .filter(|ruta| ruta.is_dir())
        .collect();

    // Lo que haya elegido la persona aún no se ha leído.
    idioma::Idioma::DeWindows.pon();
    // Mr. Lup nunca se llamó de otra manera: no hay nada suyo que traer.
    if edicion == Edicion::Lup && !trae_lo_de_antes(&sitio) {
        return;
    }
    // Dos a la vez se pisarían la memoria: si ya hay uno, se trae delante.
    std::fs::create_dir_all(&sitio).ok();
    let cerrojo = std::fs::File::create(sitio.join(guardado::ABIERTO)).ok();
    if cerrojo.as_ref().is_some_and(|cerrojo| cerrojo.try_lock().is_err()) {
        guardado::pide_abrir(&sitio, &abre);
        sistema::trae_el_abierto(nombre);
        return;
    }

    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        cx.set_app_identity(edicion.carpeta(), nombre);
        cx.set_reduce_motion(sistema::sin_animaciones());
        cx.bind_keys(taller::teclas());
        cx.bind_keys(terminal::teclas_de_la_app());
        cx.bind_keys(lanzador::teclas());
        cx.bind_keys(marcar::teclas());
        cx.bind_keys(archivo::teclas());
        cx.bind_keys(tu_sistema::teclas());
        cx.bind_keys(esquema::teclas());
        cx.bind_keys(visor::teclas());
        cx.bind_keys([
            KeyBinding::new("ctrl-enter", conversacion::Permitir, Some("Conversacion")),
            KeyBinding::new("escape", conversacion::Dejar, Some("Conversacion")),
            KeyBinding::new("ctrl-e", escribir::Ordena, Some("Conversacion")),
            KeyBinding::new("ctrl-e", escribir::Ordena, Some("Lanzador")),
            KeyBinding::new("alt-up", conversacion::AgenteAnterior, Some("Conversacion")),
            KeyBinding::new("alt-down", conversacion::AgenteSiguiente, Some("Conversacion")),
        ]);
        tema::letras(cx);
        // Una sola vez: si estaba rota, la segunda ya no lo sabría y no se avisaría a nadie.
        confianza::empieza(&sitio, cx);
        cx.set_global(Copias::abre(&sitio));
        cx.set_global(Revision::abre(&sitio));
        cx.set_global(Turnos::abre(&sitio));
        cx.set_global(Puntos::abre(&sitio));
        cx.set_global(solo::a_medias::AMedias::abre(&sitio));
        Clase::abre(&sitio, cx);
        let (cuaderno, memoria) = Cuaderno::abre(sitio);
        memoria.idioma.pon();
        tema::pon(Tintes::de(memoria.tema, true), letra::Letras::guardadas(memoria.letra, memoria.letra_codigo), cx);

        let de_prueba = de_prueba();
        let delante = de_prueba.is_none();
        let (caja, pantalla) = donde_se_abre(memoria.ventana, cx);
        let mut opciones = WindowOptions {
            window_bounds: Some(caja),
            display_id: pantalla,
            focus: delante,
            show: delante,
            window_min_size: Some(size(px(720.), px(480.))),
            app_id: Some(nombre.into()),
            ..TitleBar::window_options()
        };
        if let Some(barra) = &mut opciones.titlebar {
            barra.title = Some(nombre.into());
        }
        let abriendo = gpui_kit::open_window(opciones, cx, move |window, cx| {
            let taller = cx.new(|cx| Taller::nuevo(cuaderno, memoria, abre, window, cx));
            cx.new(|_| Capas::sobre(taller))
        });
        cx.spawn(async move |cx| {
            let (ventana, _) = abriendo.await?;
            if let Some(sitio) = de_prueba {
                let asa = ventana.update(cx, |_, window, _| sistema::asa(window))?;
                // Fuera de `update`: si no, la ventana no se entera de que ha cambiado de tamaño.
                sistema::aparta(asa, sitio);
            }
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
        if delante {
            cx.activate(true);
        }
    });
    drop(cerrojo);
}

/// Hasta el 27 de diciembre de 2026 se llamaba Llop. Abrirse vacío parecería que se han perdido los hilos: si no se
/// pueden traer, se dice y no se abre.
fn trae_lo_de_antes(sitio: &std::path::Path) -> bool {
    let antes = guardado::sitio_de_antes(sitio);
    loop {
        let dice = match guardado::trae_lo_de_antes(&antes, sitio) {
            Ok(DeAntes::Traido | DeAntes::NoHaceFalta) => return true,
            Ok(DeAntes::SigueAbierto) => t!("Llop ahora se llama Lup, y el de antes sigue abierto.\n\n\
                 Ciérralo y pulsa «Reintentar»: tus hilos, tus carpetas y tus gustos pasan solos.")
                .to_string(),
            Err(error) => t!(
                "Llop ahora se llama Lup, y no se ha podido traer lo que recordaba. No se ha perdido nada: sigue en \
                 {}\n\nEl motivo: {error}",
                antes.display()
            ),
        };
        if !sistema::avisa_y_reintenta(edicion::nombre(), &dice) {
            return false;
        }
    }
}

/// Para las pruebas: «x,y,ancho,alto», por ejemplo fuera de la pantalla. Así no se pone delante.
fn de_prueba() -> Option<[i32; 4]> {
    let sitio = std::env::var("LUP_VENTANA").ok()?;
    let n: Vec<i32> = sitio.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    n.try_into().ok()
}

/// El sitio y en qué pantalla está: si no se le dice cuál, el motor gráfico solo mira en la principal.
fn donde_se_abre(guardada: Option<Ventana>, cx: &App) -> (WindowBounds, Option<DisplayId>) {
    let principal = cx.primary_display();
    let otras = cx.displays().into_iter().filter(|otra| principal.as_ref().is_none_or(|p| p.id() != otra.id()));
    let pantallas: Vec<_> = principal.iter().cloned().chain(otras).collect();
    let cajas: Vec<_> = pantallas.iter().map(|pantalla| pantalla.visible_bounds()).collect();
    let caja = ventana::donde(guardada, &cajas);
    let centro = caja.get_bounds().center();
    let cual = pantallas.iter().find(|pantalla| pantalla.bounds().contains(&centro));
    (caja, cual.map(|pantalla| pantalla.id()))
}
