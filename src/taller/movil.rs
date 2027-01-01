// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lup en el móvil, por el lado del taller: qué hay en cada chat, que se le cuenta al servidor, y lo que piden desde fuera.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::Path;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Icon, Sizable as _, StyledExt as _};
use gpui_kit::*;

use super::{Taller, Vivo};
use crate::conversacion::{Conversacion, SIN_PREGUNTAR, nombre_del_estado};
use crate::copias::Copias;
use crate::cuentas::{Cuentas, Situacion};
use crate::efectos::Codigo;
use crate::enlace::habla::{Acuse, Carpeta, Chat, Conectada, Hilo, Lista, Orden};
use crate::enlace::{Aviso, AvisoPanel, Clase, Enfoca, Moviles, PanelMovil, Pide, Preparado, Red, Servidor, Va, busca, detalle};
use crate::guardado::{self, Gusto};
use crate::hilo::Estado;
use crate::ias::Ia;
use crate::idioma::{di, t};
use crate::motor::herramienta::recorta;
use crate::piezas::{ahora, boton, nombre_de};
use crate::sistema::Despierto;
use crate::tema::ConTintes as _;

/// Lo que se espera a que se junten varios cambios antes de contarlos. En el móvil no se nota, y aquí ahorra trabajo.
const JUNTA: Duration = Duration::from_millis(120);
const MIRA_LA_RED: Duration = Duration::from_secs(20);
const HILOS: usize = 150;

#[derive(Default)]
pub(super) struct ConElMovil {
    servidor: Option<(Servidor, Red)>,
    codigo: Option<Codigo>,
    va: Va,
    panel: Option<(Entity<PanelMovil>, Subscription)>,
    /// Con el ordenador dormido, en el móvil no contesta nadie.
    despierto: Option<Despierto>,
    /// Los chats que alguien tiene delante allí.
    mirados: HashMap<u64, (Preparado, Option<Subscription>)>,
    dentro: usize,
    por_contar: bool,
    tareas: Vec<Task<()>>,
    oye: Vec<Subscription>,
}

impl ConElMovil {
    pub(super) fn con_panel(&self) -> bool {
        self.panel.is_some()
    }
}

/// Una carpeta sin decir su ruta, que lleva el nombre de quien usa el ordenador.
fn sena_de(carpeta: &Path) -> String {
    let mut sale = DefaultHasher::new();
    carpeta.hash(&mut sale);
    format!("{:016x}", sale.finish())
}

/// Desde el móvil nunca se empieza un hilo que no pregunte nada, aunque sea lo puesto en el ordenador.
fn modo_desde_fuera(modo: &str) -> &str {
    if modo == SIN_PREGUNTAR { "default" } else { modo }
}

impl Taller {
    // -----------------------------------------------------------------------------------------
    // Encender y apagar

    pub(super) fn abre_el_movil(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.new(|cx| PanelMovil::nuevo(self.movil.va.clone(), window, cx));
        let oye = cx.subscribe_in(&panel, window, |este, _, aviso, window, cx| match aviso {
            AvisoPanel::Pide(Pide::Enciende { aunque_sea_publica }) => este.enciende_el_movil(*aunque_sea_publica, window, cx),
            AvisoPanel::Pide(Pide::Apaga) => este.apaga_el_movil(None, cx),
            AvisoPanel::Pide(Pide::Codigo) => este.saca_un_codigo(cx),
            AvisoPanel::Pide(Pide::Cierra) => este.cierra_el_panel_del_movil(window, cx),
            AvisoPanel::Quita(movil) => {
                if let Some((servidor, _)) = &este.movil.servidor {
                    servidor.quita(movil);
                }
                este.repasa_los_moviles(cx);
            }
        });
        self.movil.panel = Some((panel, oye));
        self.repasa_los_moviles(cx);
        cx.notify();
    }

    fn cierra_el_panel_del_movil(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.movil.panel = None;
        // Un código que nadie está mirando solo sirve para que lo encuentre otro.
        if let Some((servidor, _)) = &self.movil.servidor {
            servidor.tira_el_codigo();
        }
        self.movil.codigo = None;
        if !matches!(self.movil.va, Va::Puesto { .. }) {
            self.movil.va = Va::Apagado;
        }
        self.vuelve(window, cx);
        cx.notify();
    }

    fn va_el_movil(&mut self, va: Va, cx: &mut Context<Self>) {
        self.movil.va = va.clone();
        if let Some((panel, _)) = &self.movil.panel {
            panel.update(cx, |panel, cx| panel.pon(va, cx));
        }
        cx.notify();
    }

    fn enciende_el_movil(&mut self, aunque_sea_publica: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.movil.servidor.is_some() || matches!(self.movil.va, Va::Buscando) {
            return;
        }
        self.va_el_movil(Va::Buscando, cx);
        let mira = cx.background_spawn(async { busca() });
        cx.spawn_in(window, async move |este, cx| {
            let red = mira.await;
            este.update_in(cx, |este, window, cx| este.enciende_en(red, aunque_sea_publica, window, cx)).ok();
        })
        .detach();
    }

    fn enciende_en(&mut self, red: Option<Red>, aunque_sea_publica: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.movil.va, Va::Buscando) {
            // Se ha cerrado el panel mientras se miraba: ya no se quiere.
            return;
        }
        let Some(red) = red else {
            let porque = t!("No encuentro una red de casa. Conecta este ordenador a la wifi o al cable y prueba otra vez.");
            return self.va_el_movil(Va::NoPuede(porque.into()), cx);
        };
        if red.clase != Clase::DeCasa && !aunque_sea_publica {
            return self.va_el_movil(Va::RedPublica(red.nombre), cx);
        }
        let moviles = Moviles::abre(guardado::sitio(), ahora());
        let sin_ninguno = moviles.apuntados().is_empty();
        let ordenador = std::env::var("COMPUTERNAME").unwrap_or_else(|_| t!("este ordenador").into());
        let (servidor, avisos) = match Servidor::enciende(red.casa, ordenador, moviles) {
            Ok(va) => va,
            Err(error) => return self.va_el_movil(Va::NoPuede(t!("No se ha podido encender: {error}")), cx),
        };
        self.movil.servidor = Some((servidor, red));
        let oye = cx.spawn_in(window, async move |este, cx| {
            while let Ok(aviso) = avisos.recv().await {
                if este.update_in(cx, |este, window, cx| este.oye_al_movil(aviso, window, cx)).is_err() {
                    return;
                }
            }
        });
        let vigila = cx.spawn(async move |este, cx| {
            loop {
                cx.background_executor().timer(MIRA_LA_RED).await;
                let red = cx.background_spawn(async { busca() }).await;
                if este.update(cx, |este, cx| este.mira_si_es_la_misma(red, cx)).is_err() {
                    return;
                }
            }
        });
        self.movil.tareas = vec![oye, vigila];
        self.movil.oye = vec![cx.observe_self(|este, cx| este.hay_que_contar(cx))];
        if sin_ninguno {
            self.saca_un_codigo(cx);
        } else {
            self.repasa_los_moviles(cx);
        }
        self.cuenta_al_movil(window, cx);
    }

    /// En otra red, la dirección es de otros y no se ha preguntado por ella. Sin ninguna, puede ser un corte: se espera.
    fn mira_si_es_la_misma(&mut self, ahora: Option<Red>, cx: &mut Context<Self>) {
        let (Some((_, antes)), Some(ahora)) = (&self.movil.servidor, ahora) else { return };
        if ahora != *antes {
            let porque = t!("Este ordenador ha cambiado de red o de dirección, y se ha apagado. Al encenderlo aquí, el móvil necesitará un \
                          código nuevo.");
            self.apaga_el_movil(Some(porque.into()), cx);
        }
    }

    /// Con `porque`, no lo ha pedido la persona y hay que decírselo.
    pub(super) fn apaga_el_movil(&mut self, porque: Option<String>, cx: &mut Context<Self>) {
        self.movil.tareas.clear();
        self.movil.oye.clear();
        self.movil.mirados.clear();
        (self.movil.servidor, self.movil.codigo, self.movil.despierto, self.movil.dentro) = (None, None, None, 0);
        if let Some(porque) = &porque
            && self.movil.panel.is_none()
        {
            self.avisa(Notification::warning(t!("Lup en el móvil. {porque}")).autohide(false), cx);
        }
        self.va_el_movil(porque.map_or(Va::Apagado, Va::NoPuede), cx);
    }

    fn saca_un_codigo(&mut self, cx: &mut Context<Self>) {
        let Some((servidor, _)) = &self.movil.servidor else { return };
        let enlace = servidor.saca_codigo();
        if cfg!(feature = "manejo") {
            // En las pruebas nadie puede enfocar la pantalla.
            std::fs::write(guardado::sitio().join("codigo-de-prueba.txt"), &enlace).ok();
        }
        self.movil.codigo = Codigo::de(&enlace);
        // Se cuenta lo que le queda, y al caducar se quita de la vista.
        let cuenta = cx.spawn(async move |este, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let sigue = este.update(cx, |este, cx| {
                    este.repasa_los_moviles(cx);
                    este.movil.codigo.is_some()
                });
                if !matches!(sigue, Ok(true)) {
                    return;
                }
            }
        });
        self.movil.tareas.truncate(2);
        self.movil.tareas.push(cuenta);
        self.repasa_los_moviles(cx);
    }

    /// Quién hay dentro, y qué se enseña en el panel y en la barra.
    fn repasa_los_moviles(&mut self, cx: &mut Context<Self>) {
        let Some((servidor, _)) = &self.movil.servidor else { return };
        let (moviles, queda, sitio) = (servidor.moviles(), servidor.codigo_vivo(), servidor.sitio().to_string());
        self.movil.dentro = moviles.iter().filter(|uno| uno.dentro).count();
        if self.movil.dentro == 0 {
            self.movil.despierto = None;
        } else {
            self.movil.despierto.get_or_insert_with(Despierto::nuevo);
        }
        if queda.is_none() {
            self.movil.codigo = None;
        }
        let codigo = self.movil.codigo.clone().zip(queda).map(|(dibujo, queda)| Enfoca { dibujo, queda });
        self.va_el_movil(Va::Puesto { sitio, codigo, moviles }, cx);
    }

    // -----------------------------------------------------------------------------------------
    // Contarle cómo está todo

    /// Un poco después, y una vez por muchos cambios que haya.
    fn hay_que_contar(&mut self, cx: &mut Context<Self>) {
        if self.movil.dentro == 0 || std::mem::replace(&mut self.movil.por_contar, true) {
            return;
        }
        cx.spawn(async move |este, cx| {
            cx.background_executor().timer(JUNTA).await;
            este.update(cx, |este, cx| {
                este.movil.por_contar = false;
                let quien = cx.entity();
                cx.defer(move |cx| {
                    cx.with_window(quien.entity_id(), |window, cx| quien.update(cx, |este, cx| este.cuenta_al_movil(window, cx)));
                });
            })
            .ok();
        })
        .detach();
    }

    fn cuenta_al_movil(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((servidor, _)) = &self.movil.servidor else { return };
        let miran = servidor.que_miran();
        servidor.publica_la_lista(self.lista_para_el_movil(cx));
        self.movil.mirados.retain(|hilo, _| miran.contains_key(hilo));
        for (hilo, desde) in &miran {
            let chat = self.chat_para_el_movil(*hilo, *desde, window, cx);
            if let Some((servidor, _)) = &self.movil.servidor {
                servidor.publica_un_chat(*hilo, chat);
            }
        }
        if let Some((servidor, _)) = &self.movil.servidor {
            servidor.solo_estos_chats(&miran);
        }
    }

    fn lista_para_el_movil(&self, cx: &App) -> Lista {
        let suya = |carpeta: &Path| nombre_de(Copias::proyecto_de(carpeta, cx));
        let mut hilos: Vec<_> = self.memoria.hilos.iter().filter(|hilo| hilo.ia.conversa()).collect();
        hilos.sort_by_key(|hilo| std::cmp::Reverse(hilo.cuando));
        let hilos = hilos.into_iter().take(HILOS).map(|hilo| Hilo {
            id: hilo.id.to_string(),
            titulo: recorta(&self.titulo(hilo.id, cx), 120),
            ia: hilo.ia.nombre().into(),
            carpeta: suya(&hilo.proyecto),
            estado: nombre_del_estado(self.estado(hilo.id, cx)),
            dicho: self.palabra(hilo.id, cx),
            cuando: hilo.cuando,
        });
        let carpetas = self.memoria.proyectos.iter().map(|carpeta| Carpeta { id: sena_de(carpeta), nombre: nombre_de(carpeta) });
        let ias = self.las_conectadas(cx).into_iter().map(|ia| Conectada { id: format!("{ia:?}"), nombre: ia.nombre().into() });
        Lista { hilos: hilos.collect(), carpetas: carpetas.collect(), ias: ias.collect() }
    }

    /// Las que ya se sabe que contestan. De algunas no se puede saber: esas, si ya se ha hablado con ellas aquí.
    fn las_conectadas(&self, cx: &App) -> Vec<Ia> {
        let ya_ha_hablado = |ia: Ia| self.memoria.hilos.iter().any(|hilo| hilo.ia == ia && hilo.sesion.is_some());
        let vale = |ia: &Ia| match Cuentas::como_esta(*ia, cx) {
            Situacion::Lista => true,
            Situacion::NoSeSabe => ya_ha_hablado(*ia),
            _ => false,
        };
        Ia::TODAS.into_iter().filter(|ia| ia.conversa()).filter(vale).collect()
    }

    fn la_charla_de(&mut self, hilo: u64, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Conversacion>> {
        if !self.guardado(hilo)?.ia.conversa() || !self.despierta(hilo, window, cx) {
            return None;
        }
        match self.vivos.get(&hilo)? {
            Vivo::Charla(charla) => Some(charla.clone()),
            Vivo::Terminal { .. } => None,
        }
    }

    fn chat_para_el_movil(&mut self, hilo: u64, desde: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> Option<Chat> {
        let charla = self.la_charla_de(hilo, window, cx)?;
        if self.estado(hilo, cx) == Estado::Lista {
            // Lo está viendo allí: aquí ya no hace falta que llame.
            self.vista(hilo, cx);
        }
        let (titulo, carpeta) = (self.titulo(hilo, cx), nombre_de(Copias::proyecto_de(&charla.read(cx).hilo.proyecto, cx)));
        let (preparado, mira) = self.movil.mirados.entry(hilo).or_default();
        mira.get_or_insert_with(|| cx.observe(&charla, |este, _, cx| este.hay_que_contar(cx)));
        let charla = charla.read(cx);
        Some(preparado.al_dia(charla.cabecera_para_fuera(titulo, carpeta, cx), charla.piezas(), desde))
    }

    // -----------------------------------------------------------------------------------------
    // Lo que piden desde allí

    fn oye_al_movil(&mut self, aviso: Aviso, window: &mut Window, cx: &mut Context<Self>) {
        match aviso {
            Aviso::Nuevo(nombre) => {
                self.repasa_los_moviles(cx);
                if self.movil.panel.is_none() {
                    self.avisa(Notification::info(t!("Ha entrado «{nombre}» en Lup. Si no es tuyo, quítalo en «Lup en el móvil».")), cx);
                }
            }
            Aviso::Cambian => {
                let antes = self.movil.dentro;
                self.repasa_los_moviles(cx);
                if self.movil.dentro > 0 || antes > 0 {
                    self.cuenta_al_movil(window, cx);
                }
            }
            Aviso::Orden { movil, sena, orden } => {
                let (bien, dicho, hilo) = match self.hace_lo_del_movil(orden, window, cx) {
                    Ok(hilo) => (true, String::new(), hilo.map(|hilo| hilo.to_string())),
                    Err(dicho) => (false, dicho, None),
                };
                // Primero cómo ha quedado y luego el acuse: así, cuando llega, ya se ve.
                self.cuenta_al_movil(window, cx);
                if let Some((servidor, _)) = &self.movil.servidor {
                    servidor.acusa(&movil, Acuse { sena, bien, dicho, hilo });
                }
            }
            Aviso::Detalle { conexion, hilo, pieza } => {
                let charla = self.la_charla_de(hilo, window, cx);
                let detalle = detalle(hilo, pieza, charla.as_ref().and_then(|charla| charla.read(cx).piezas().get(pieza)));
                if let Some((servidor, _)) = &self.movil.servidor {
                    servidor.detalla(conexion, detalle);
                }
            }
            Aviso::SeHaCaido => self.apaga_el_movil(Some(t!("Se ha cortado y se ha apagado. Puedes volver a encenderlo.").into()), cx),
        }
    }

    /// Lo que se puede y lo que no lo decide cada chat (`conversacion/desde_fuera.rs`). Aquí, dónde y con quién.
    fn hace_lo_del_movil(&mut self, orden: Orden, window: &mut Window, cx: &mut Context<Self>) -> Result<Option<u64>, String> {
        const YA_NO_ESTA: &str = "Ese chat ya no está en Lup.";
        let mut con = |hilo: &str, hace: &mut dyn FnMut(&mut Conversacion, &mut Context<Conversacion>) -> Result<(), String>| {
            let charla = hilo.parse().ok().and_then(|hilo| self.la_charla_de(hilo, window, cx)).ok_or(di(YA_NO_ESTA))?;
            charla.update(cx, |charla, cx| hace(charla, cx)).map(|()| None)
        };
        match &orden {
            Orden::Escribe { hilo, texto, ya } => con(hilo, &mut |charla, cx| charla.le_escriben(texto, *ya, cx)),
            Orden::Para { hilo } => con(hilo, &mut |charla, cx| {
                charla.para(cx);
                Ok(())
            }),
            Orden::Permite { hilo, permiso } => con(hilo, &mut |charla, cx| charla.le_permiten(permiso, cx)),
            Orden::Niega { hilo, permiso, porque } => con(hilo, &mut |charla, cx| charla.le_niegan(permiso, porque, cx)),
            Orden::Responde { hilo, permiso, respuestas } => con(hilo, &mut |charla, cx| charla.le_responden(permiso, respuestas, cx)),
            Orden::Empieza { carpeta, ia, texto } => self.empieza_desde_fuera(carpeta, ia, texto, window, cx).map(Some),
        }
    }

    /// Solo en una carpeta que ya esté en Lup y con una IA que ya esté conectada. No mueve nada de la mesa.
    fn empieza_desde_fuera(&mut self, carpeta: &str, ia: &str, texto: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<u64, String> {
        let carpeta = self.memoria.proyectos.iter().find(|una| sena_de(una) == *carpeta).cloned();
        let carpeta = carpeta.filter(|una| una.is_dir()).ok_or(t!("Esa carpeta ya no está en Lup."))?;
        let ia = self.las_conectadas(cx).into_iter().find(|una| format!("{una:?}") == ia).ok_or(t!("Esa IA no está conectada en Lup."))?;
        let modo = modo_desde_fuera(&self.memoria.modo).to_string();
        let id = self.apunta(Gusto::de(ia, &self.memoria.gustos), carpeta, modo);
        let Some(charla) = self.la_charla_de(id, window, cx) else {
            self.memoria.hilos.retain(|hilo| hilo.id != id);
            return Err(t!("No se ha podido empezar.").into());
        };
        self.guarda(cx);
        charla.update(cx, |charla, cx| charla.le_escriben(texto, false, cx))?;
        Ok(id)
    }

    // -----------------------------------------------------------------------------------------
    // Que se vea

    /// En la barra, solo mientras está encendido: cuántos hay dentro, y apagarlo de un toque.
    pub(super) fn el_movil_en_la_barra(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        self.movil.servidor.as_ref()?;
        let (t, dentro) = (cx.t(), self.movil.dentro);
        let dicho = match dentro {
            0 => t!("Lup en el móvil: encendido, y no hay ninguno dentro").to_string(),
            1 => t!("Lup en el móvil: hay uno dentro").into(),
            n => t!("Lup en el móvil: hay {n} dentro"),
        };
        let icono = Icon::new(IconName::Smartphone).text_color(if dentro > 0 { t.azul_letra() } else { t.lana_media() });
        let abre = Button::new("movil-encendido")
            .ghost()
            .small()
            .icon(icono)
            .label(dentro.to_string())
            .accessibility_label(dicho.clone())
            .tooltip(dicho)
            .on_click(cx.listener(|este, _, window, cx| este.abre_el_movil(window, cx)));
        let apaga = boton("movil-fuera", IconName::Power, t!("Apagar Lup en el móvil"))
            .on_click(cx.listener(|este, _, _, cx| este.apaga_el_movil(None, cx)));
        Some(div().h_flex().flex_none().child(abre).child(apaga))
    }

    pub(super) fn el_panel_del_movil(&self) -> Option<impl IntoElement + use<>> {
        let (panel, _) = self.movil.panel.as_ref()?;
        Some(deferred(panel.clone()).with_priority(1))
    }
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{SIN_PREGUNTAR, modo_desde_fuera, sena_de};

    #[test]
    fn desde_el_movil_no_se_empieza_nada_que_no_pregunte() {
        assert_eq!(modo_desde_fuera(SIN_PREGUNTAR), "default");
        assert_eq!(modo_desde_fuera("plan"), "plan");
    }

    #[test]
    fn la_ruta_de_una_carpeta_no_sale_de_aqui() {
        let sena = sena_de(Path::new("C:/Users/alguien/pan"));
        assert_eq!((sena.len(), sena.contains("alguien")), (16, false));
        assert_ne!(sena, sena_de(Path::new("C:/Users/alguien/bollos")));
    }
}
