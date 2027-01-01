// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las copias del proyecto, vistas desde el taller: hacerlas al empezar, llevar a la carpeta de verdad los cambios de
//! una y quitarlas. Lo que se le pide a git está en `crate::copias`.

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use super::{Puesto, Taller, Vivo, enumera, pregunta, que_se_corta};
use crate::cambios::archivos;
use crate::conversacion::Recado;
use crate::copias::{self, Copia, Copias, Dentro, Hecho, NoSePuede};
use crate::guardado::{Gusto, HiloGuardado};
use crate::historial;
use crate::ias::Ia;
use crate::idioma::t;
use crate::lanzador::Lanzador;
use crate::mesa::Donde;
use crate::motor::herramienta::{primera_linea, recorta};
use crate::piezas::{nombre_de, peso};

/// Un hilo que cambia de carpeta.
#[derive(Clone)]
struct Viaje {
    id: u64,
    /// Las de Claude, también la de antes de empezar de nuevo: son las únicas que dependen de la carpeta.
    sesiones: Vec<String>,
    de: PathBuf,
    a: PathBuf,
}

impl Viaje {
    fn lleva_la_charla(&self) -> Option<String> {
        let muda = |sesion: &String| historial::muda(sesion, &self.de, &self.a).err();
        // Se intenta con todas, aunque falle una.
        let error = self.sesiones.iter().filter_map(muda).next_back()?;
        let dicho = t!("Una conversación de Claude no ha podido cambiar de carpeta: al volver puede salir vacía.");
        Some(format!("{dicho} {error}"))
    }
}

/// Lo que se le cuenta a la persona de una copia.
pub(super) struct Dicho {
    pub texto: String,
    pub archivos: Vec<String>,
    /// Se había pedido algo y no se ha hecho.
    pub ha_fallado: bool,
}

/// Algo que se está haciendo con las copias.
pub(super) struct EnMarcha {
    /// La copia cuyos cambios van o vienen. `None`: se están quitando.
    pub mueve: Option<PathBuf>,
    pub si_se_cierra: String,
}

impl EnMarcha {
    fn mueve(copia: &Copia, los_quita: bool) -> Self {
        let (de, donde) = (&copia.de, nombre_de(&copia.proyecto));
        let hace = if los_quita { t!("sacando de") } else { t!("llevando a") };
        let si_se_corta = t!("Si se corta a mitad, al volver a abrir Lup esa carpeta queda como estaba.");
        let si_se_cierra = t!("Se están {hace} «{donde}» los cambios de {de}. {si_se_corta}");
        Self { mueve: Some(copia.raiz.clone()), si_se_cierra }
    }

    fn quita() -> Self {
        Self { mueve: None, si_se_cierra: t!("Se están quitando copias. Lo que falte se puede quitar después.").into() }
    }
}

impl Taller {
    /// La carpeta de lo que se mira: la del proyecto o, si el hilo trabaja en una copia, la de su copia.
    pub(super) fn donde_se_mira(&self) -> Option<PathBuf> {
        self.en_copia.as_ref().map(Copia::carpeta).or_else(|| self.memoria.proyecto.clone())
    }

    /// La copia de un hilo: en la que trabaja, o de la que salió cuando la persona se quedó con sus cambios.
    pub(super) fn copia_de<'a>(hilo: &HiloGuardado, cx: &'a App) -> Option<&'a Copia> {
        let suya = |copia: &&Copia| copia.hilos.contains(&hilo.id);
        Copias::de(&hilo.proyecto, cx).or_else(|| Copias::todas(cx).iter().find(suya))
    }

    /// Al abrir Lup: si se cerró a mitad de algo, se deja como estaba; y si ya estaba hecho, se acaba de apuntar.
    pub(super) fn repasa_las_copias(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let todas = Copias::todas(cx).to_vec();
        if todas.is_empty() {
            return;
        }
        let repasa = cx.background_spawn(async move {
            let mut proyectos: Vec<&PathBuf> = todas.iter().map(|copia| &copia.proyecto).collect();
            proyectos.sort_unstable();
            proyectos.dedup();
            let (mut cortado, mut sin_apuntar) = (vec![], vec![]);
            for proyecto in proyectos.into_iter().filter(|proyecto| proyecto.is_dir()) {
                let nombre = nombre_de(proyecto);
                match copias::recupera(proyecto) {
                    Ok(repaso) => {
                        cortado.extend(repaso.a_un_lado.iter().map(|aqui| {
                            t!(
                                "Lup se cerró mientras llevaba los cambios de una copia a «{nombre}». La carpeta \
                                 vuelve a estar como estaba. Si entre medias tocaste algo ahí, búscalo en {}",
                                aqui.display()
                            )
                        }));
                        sin_apuntar.extend(repaso.sin_apuntar.into_iter().map(|hecho| (proyecto.clone(), hecho)));
                    }
                    Err(error) => cortado.push(t!("Lup no ha podido repasar las copias de «{nombre}». {error}")),
                }
            }
            let deshecha = |copia: &&Copia| copia.a_medias && copias::deshaz(copia).is_ok();
            (cortado, sin_apuntar, todas.iter().filter(deshecha).cloned().collect::<Vec<_>>())
        });
        cx.spawn_in(window, async move |este, cx| {
            let (cortado, sin_apuntar, deshechas) = repasa.await;
            este.update_in(cx, |este, window, cx| {
                for aviso in cortado {
                    este.avisa(Notification::error(aviso).autohide(false), cx);
                }
                for (proyecto, hecho) in sin_apuntar {
                    este.apunta_lo_hecho(&proyecto, hecho, window, cx);
                }
                if !deshechas.is_empty() {
                    Copias::olvida(&deshechas, cx).ok();
                    este.mira_el_proyecto(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    // -----------------------------------------------------------------------------------------
    // Hacerlas

    /// Hasta que no están todas no empieza ninguna IA: o salen todas o no queda nada, y lo escrito sigue en su sitio.
    pub(super) fn empieza_en_copias(
        &mut self,
        ias: Vec<Gusto>,
        recado: Recado,
        proyecto: PathBuf,
        modo: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(lanzador) = self.lanzador.clone() else { return };
        let para = lanzador.read(cx).como_se_llaman(&ias, cx);
        let titulo = recorta(&primera_linea(&recado.texto), 90);
        let con_claves = lanzador.read(cx).copias.llevan_las_claves(&proyecto);
        cx.spawn_in(window, async move |este, cx| {
            let hechas = hazlas(proyecto, para, titulo, con_claves, &lanzador, cx).await;
            este.update_in(cx, |este, window, cx| match hechas {
                Ok(copias) => {
                    lanzador.update(cx, |lanzador, cx| lanzador.ha_empezado(window, cx));
                    let ias = ias.into_iter().zip(copias.iter().map(Copia::carpeta)).collect();
                    let aqui = este.mesa.busca_aqui(Puesto::es_el_lanzador);
                    if let Some(hueco) = aqui {
                        este.mesa.activa(hueco);
                    }
                    if aqui.is_some() || este.mesa.tapada() {
                        este.empieza(ias, &recado, modo, este.sitio_para_un_hilo(), window, cx);
                    } else {
                        // Mientras se hacían se ha puesto con otra cosa: van al lado, y el teclado no se mueve.
                        let estaba = este.mesa.activo().map(|hueco| hueco.id);
                        este.empieza(ias, &recado, modo, Donde::AlLado, window, cx);
                        if let Some(hueco) = estaba {
                            este.enfoca(hueco, window, cx);
                        }
                    }
                    // Todas salen de lo mismo.
                    let faltan = copias.first().map_or(&[][..], |copia| &copia.sin_leer);
                    if !faltan.is_empty() {
                        let dicho = no_se_lee(faltan, t!("lo que tenga ahora no va en la copia"));
                        este.avisa(Notification::info(dicho).autohide(false), cx);
                    }
                }
                Err(error) => lanzador.update(cx, |lanzador, cx| lanzador.no_ha_podido(format!("{error:#}"), cx)),
            })
            .ok();
        })
        .detach();
    }

    // -----------------------------------------------------------------------------------------
    // Quedarse con una

    pub(super) fn hilos_de(&self, copia: &Copia) -> Vec<&HiloGuardado> {
        let suyo = |hilo: &&HiloGuardado| hilo.proyecto.starts_with(&copia.raiz) || copia.hilos.contains(&hilo.id);
        self.memoria.hilos.iter().filter(suyo).collect()
    }

    /// Por qué ahora no se puede mover nada de esas copias, si no se puede.
    fn pega_en(&self, copias: &[Copia], cx: &App) -> Option<String> {
        let ocupado = copias.iter().flat_map(|copia| self.hilos_de(copia)).find(|hilo| self.ocupado(hilo.id, cx));
        if let Some(hilo) = ocupado {
            return Some(t!("{} aún está en ello. Espera a que acabe, o páralo en su chat.", hilo.ia.nombre()));
        }
        let nombre = self.sin_guardar_en(copias, cx).into_iter().next()?;
        Some(t!("«{nombre}» tiene cambios sin guardar en esta copia. Guárdalo antes."))
    }

    /// Los archivos de esas copias que están abiertos y a medio cambiar.
    fn sin_guardar_en(&self, copias: &[Copia], cx: &App) -> Vec<String> {
        self.sin_guardar_donde(|ruta| copias.iter().any(|copia| ruta.starts_with(&copia.raiz)), cx)
    }

    /// Los hilos de una copia que se van a la carpeta de verdad, o los que vuelven de ella.
    fn viajes(&self, copia: &Copia, a_la_de_verdad: bool) -> Vec<Viaje> {
        let toca = |hilo: &&HiloGuardado| match a_la_de_verdad {
            true => hilo.proyecto.starts_with(&copia.raiz),
            false => copia.hilos.contains(&hilo.id) && hilo.proyecto == copia.proyecto,
        };
        let a = if a_la_de_verdad { copia.proyecto.clone() } else { copia.carpeta() };
        let que_hablan = self.memoria.hilos.iter().filter(|hilo| hilo.ia.conversa()).filter(toca);
        que_hablan
            .map(|hilo| Viaje {
                id: hilo.id,
                sesiones: match hilo.ia {
                    Ia::Claude => hilo.sesiones(),
                    _ => vec![],
                },
                de: hilo.proyecto.clone(),
                a: a.clone(),
            })
            .collect()
    }

    fn charla_de(&self, id: u64) -> Option<Entity<crate::conversacion::Conversacion>> {
        match self.vivos.get(&id) {
            Some(Vivo::Charla(charla)) => Some(charla.clone()),
            _ => None,
        }
    }

    /// Los que van a la carpeta de verdad con los cambios de una copia, y los que vuelven de ella a la suya.
    fn viajes_al_mover(&self, copia: &Copia, otra: Option<&Copia>, los_quita: bool) -> [Vec<Viaje>; 2] {
        if los_quita {
            return [vec![], self.viajes(copia, false)];
        }
        [self.viajes(copia, true), otra.map_or(vec![], |otra| self.viajes(otra, false))]
    }

    fn se_preparan(&self, viajes: &[Viaje], cx: &mut Context<Self>) {
        for charla in viajes.iter().filter_map(|viaje| self.charla_de(viaje.id)) {
            charla.update(cx, |charla, cx| charla.empieza_la_mudanza(cx));
        }
    }

    fn se_quedan(&self, viajes: &[Viaje], cx: &mut Context<Self>) {
        for charla in viajes.iter().filter_map(|viaje| self.charla_de(viaje.id)) {
            charla.update(cx, |charla, cx| charla.no_se_muda(cx));
        }
    }

    /// `dice` es para la persona, y `nota` para la IA, que la recibe con el próximo mensaje.
    fn se_mudan(&mut self, viajes: &[Viaje], dice: &str, nota: impl Fn(&Viaje) -> String, cx: &mut Context<Self>) {
        for viaje in viajes {
            if let Some(hilo) = self.guardado_mut(viaje.id) {
                hilo.proyecto = viaje.a.clone();
                hilo.mudado = Some(nota(viaje));
            }
            if let Some(charla) = self.charla_de(viaje.id) {
                charla.update(cx, |charla, cx| charla.se_muda(viaje.a.clone(), dice.into(), nota(viaje), cx));
            }
        }
        self.guarda(cx);
    }

    /// Si el hilo que se mira ha pasado de la copia al proyecto, o al revés, se mira donde está ahora.
    fn sigue_al_hilo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Puesto::Hilo(id)) = self.mesa.activo().map(|hueco| &hueco.cosa) else { return };
        let Some(carpeta) = self.guardado(*id).map(|hilo| hilo.proyecto.clone()) else { return };
        if self.memoria.proyecto.as_deref() == Some(Copias::proyecto_de(&carpeta, cx)) {
            self.mira_proyecto(carpeta, window, cx);
        }
    }

    /// Lleva los cambios de una copia a la carpeta de verdad y, si ya estaban los de otra del mismo encargo, los
    /// cambia por estos. Con `los_quita`, al revés: los saca de ella.
    pub(super) fn mueve_los_cambios(
        &mut self,
        copia: Copia,
        los_quita: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.moviendo.is_some() {
            return;
        }
        let puesta = Copias::del_encargo(copia.encargo, cx).into_iter().find(|otra| otra.llevada.is_some());
        let otra = puesta.filter(|_| !los_quita);
        let implicadas: Vec<Copia> = [copia.clone()].into_iter().chain(otra.clone()).collect();
        if let Some(pega) = self.pega_en(&implicadas, cx) {
            let dicho = Dicho { texto: pega, archivos: vec![], ha_fallado: false };
            return self.dice_de(&copia, dicho, window, cx);
        }
        let viajes = self.viajes_al_mover(&copia, otra.as_ref(), los_quita);
        viajes.iter().for_each(|suyos| self.se_preparan(suyos, cx));
        self.moviendo = Some(EnMarcha::mueve(&copia, los_quita));
        self.olvida_lo_dicho(&copia.raiz);
        let mueve = cx.background_spawn({
            let (copia, otra, viajes) = (copia.clone(), otra.clone(), viajes.concat());
            async move {
                let hecho = if los_quita { copias::devuelve(&copia) } else { copias::lleva(&copia, otra.as_ref()) };
                let fallo = hecho.is_ok().then(|| viajes.iter().find_map(Viaje::lleva_la_charla)).flatten();
                (hecho, fallo)
            }
        });
        cx.spawn_in(window, async move |este, cx| {
            let (hecho, fallo) = mueve.await;
            este.update_in(cx, |este, window, cx| {
                este.moviendo = None;
                match hecho {
                    Ok(hecho) => este.movidos(&copia, otra.as_ref(), hecho, &viajes, window, cx),
                    Err(porque) => {
                        viajes.iter().for_each(|suyos| este.se_quedan(suyos, cx));
                        este.dice_de(&copia, por_que_no(porque, los_quita), window, cx);
                    }
                }
                if let Some(fallo) = fallo {
                    este.avisa(Notification::error(fallo).autohide(false), cx);
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Lup se cerró con los cambios ya en su sitio y sin haberlo apuntado: se acaba ahora.
    fn apunta_lo_hecho(&mut self, proyecto: &Path, hecho: Hecho, window: &mut Window, cx: &mut Context<Self>) {
        let suya = |nombre: &str| {
            Copias::todas(cx).iter().find(|copia| copia.proyecto == proyecto && copia.nombre() == nombre).cloned()
        };
        let Some(copia) = suya(&hecho.copia) else { return };
        let otra = hecho.en_vez_de.as_deref().and_then(suya);
        let viajes = self.viajes_al_mover(&copia, otra.as_ref(), hecho.llevada.is_none());
        if copia.llevada == hecho.llevada && viajes.iter().all(Vec::is_empty) {
            // Estaba apuntado, y lo que faltaba era olvidar la nota.
            return olvida_la_nota(&copia, hecho, cx);
        }
        viajes.iter().for_each(|suyos| self.se_preparan(suyos, cx));
        let muda = cx.background_spawn({
            let viajes = viajes.concat();
            async move { viajes.iter().find_map(Viaje::lleva_la_charla) }
        });
        cx.spawn_in(window, async move |este, cx| {
            let fallo = muda.await;
            este.update_in(cx, |este, window, cx| {
                let (de, donde) = (&copia.de, nombre_de(&copia.proyecto));
                let dicho = match hecho.llevada {
                    Some(_) => t!("llevar los cambios de {de} a «{donde}». Están ahí, y se pueden deshacer."),
                    None => t!("sacar de «{donde}» los cambios de {de}. Ya no están ahí."),
                };
                let dicho = t!("Lup se cerró justo al acabar de {dicho}");
                este.avisa(Notification::info(dicho).autohide(false), cx);
                este.movidos(&copia, otra.as_ref(), hecho, &viajes, window, cx);
                if let Some(fallo) = fallo {
                    este.avisa(Notification::error(fallo).autohide(false), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn movidos(
        &mut self,
        copia: &Copia,
        otra: Option<&Copia>,
        hecho: Hecho,
        [van, vuelven]: &[Vec<Viaje>; 2],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let suyos: Vec<u64> = van.iter().map(|viaje| viaje.id).collect();
        let apuntado = Copias::cambia(cx, |una| {
            if una.raiz == copia.raiz {
                una.llevada = hecho.llevada.clone();
                // Si se estaba acabando de apuntar, alguno puede haber llegado ya.
                una.hilos.retain(|id| hecho.llevada.is_some() && !suyos.contains(id));
                una.hilos.extend(if hecho.llevada.is_some() { &suyos[..] } else { &[] });
            } else if otra.is_some_and(|otra| otra.raiz == una.raiz) {
                (una.llevada, una.hilos) = (None, vec![]);
            }
        });
        let donde = nombre_de(&copia.proyecto);
        let ya_estan =
            t!("Sus cambios ya están en «{donde}», sin guardar en git. Desde ahora este hilo trabaja ahí.");
        self.se_mudan(
            van,
            &ya_estan,
            |viaje| {
                let (de, a) = (viaje.de.display(), viaje.a.display());
                t!(
                    "Los cambios que hiciste en tu copia del proyecto ({de}) ya están en la carpeta de verdad, {a}, \
                     sin guardar en git. Desde ahora trabajas en {a}: no cambies nada más en la copia."
                )
            },
            cx,
        );
        let (sigue_ahi, y_a_la_ia) = lo_de_despues(&hecho.se_queda);
        let y_vuelve = t!("Este hilo vuelve a trabajar en su copia.");
        let ya_no = t!("Sus cambios ya no están en «{donde}».{sigue_ahi} {y_vuelve}");
        self.se_mudan(
            vuelven,
            &ya_no,
            |viaje| {
                let (de, a) = (viaje.de.display(), viaje.a.display());
                t!(
                    "Los cambios que se llevaron de tu copia se han sacado de {de}.{y_a_la_ia} Vuelves a trabajar en \
                     tu copia del proyecto, {a}, donde siguen como estaban al llevarlos."
                )
            },
            cx,
        );
        if !hecho.se_queda.is_empty() {
            let de = otra.map_or(&copia.de, |otra| &otra.de);
            let texto = t!("Lo de {de} ya no está en «{donde}», pero lo que se cambió allí después sigue:");
            self.dice_de(copia, Dicho { texto, archivos: hecho.se_queda.clone(), ha_fallado: false }, window, cx);
        }
        // En el momento: hasta que no esté escrito dónde sigue cada hilo no se olvida lo que se ha hecho.
        self.escribe(cx);
        match apuntado {
            Ok(()) => olvida_la_nota(copia, hecho, cx),
            Err(error) => {
                let dicho = t!("Está hecho, pero no se ha podido apuntar. Se vuelve a probar al abrir Lup otra vez.");
                self.avisa(Notification::error(format!("{dicho} {error}")).autohide(false), cx);
            }
        }
        self.sigue_al_hilo(window, cx);
        self.refresca(window, cx);
    }

    // -----------------------------------------------------------------------------------------
    // Quitarlas

    /// Mira antes qué se perdería, y lo dice.
    pub(super) fn pregunta_por_las_copias(&mut self, encargo: u64, window: &mut Window, cx: &mut Context<Self>) {
        let copias = Copias::del_encargo(encargo, cx);
        if self.moviendo.is_some() || copias.is_empty() {
            return;
        }
        let ocupado = copias.iter().flat_map(|copia| self.hilos_de(copia)).find(|hilo| self.ocupado(hilo.id, cx));
        if let Some(hilo) = ocupado {
            let dicho = t!("aún está trabajando en su copia. Espera a que acabe, o páralo en su chat.");
            return window.push_notification(Notification::info(format!("{} {dicho}", hilo.ia.nombre())), cx);
        }
        let mira = cx.background_spawn(async move {
            // La que no se deje mirar no impide quitar las demás.
            let (mut vistas, mut a_ciegas) = (vec![], vec![]);
            for copia in copias {
                match copias::que_lleva(&copia) {
                    Ok(visto) => vistas.push((visto, copia)),
                    Err(error) => {
                        let dicho = t!("no se ha podido mirar qué hay en su copia, y así no se quita");
                        a_ciegas.push(format!("{}: {dicho}. {error:#}", copia.de));
                    }
                }
            }
            (vistas, a_ciegas)
        });
        cx.spawn_in(window, async move |este, cx| {
            let (vistas, a_ciegas) = mira.await;
            este.update_in(cx, |este, window, cx| {
                for dicho in a_ciegas {
                    window.push_notification(Notification::error(dicho).autohide(false), cx);
                }
                if !vistas.is_empty() {
                    este.pregunta_si_se_quitan(vistas, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn pregunta_si_se_quitan(&self, vistas: Vec<(Dentro, Copia)>, window: &mut Window, cx: &mut Context<Self>) {
        let copias: Vec<Copia> = vistas.iter().map(|(_, copia)| copia.clone()).collect();
        let suyos = copias.iter().flat_map(|copia| self.hilos_de(copia));
        let en_marcha: Vec<_> = suyos.filter_map(|hilo| self.en_marcha(hilo.id, cx)).collect();
        let corta = que_se_corta(&[], &self.sin_guardar_en(&copias, cx), 0, &en_marcha);
        let detalle = [Some(lo_que_se_pierde(&vistas)), corta].into_iter().flatten().collect::<Vec<_>>().join("\n");
        let (titulo, hazlo) = match copias.as_slice() {
            [una] => (t!("¿Quitar la copia de {}?", una.de), t!("Quitarla")),
            varias => (t!("¿Quitar las {} copias?", varias.len()), t!("Quitarlas")),
        };
        let este = cx.entity().downgrade();
        pregunta(titulo, detalle, hazlo, window, cx, move |window, cx| {
            este.update(cx, |este, cx| este.quita_las_copias(vistas.clone(), window, cx)).ok();
        });
    }

    fn quita_las_copias(&mut self, vistas: Vec<(Dentro, Copia)>, window: &mut Window, cx: &mut Context<Self>) {
        let copias: Vec<Copia> = vistas.iter().map(|(_, copia)| copia.clone()).collect();
        let ocupada = copias.iter().flat_map(|copia| self.hilos_de(copia)).any(|hilo| self.ocupado(hilo.id, cx));
        if self.moviendo.is_some() || ocupada {
            return;
        }
        self.cierra_lo_que_es_de(&copias, window, cx);
        let viajes: Vec<Vec<Viaje>> = copias.iter().map(|copia| self.viajes(copia, true)).collect();
        viajes.iter().for_each(|suyos| self.se_preparan(suyos, cx));
        self.moviendo = Some(EnMarcha::quita());
        let quita = cx.background_spawn({
            let viajes = viajes.clone();
            async move {
                let quitada = |((visto, copia), viajes): (&(Dentro, Copia), &Vec<Viaje>)| {
                    let quedan = copias::quita(copia, visto)?;
                    Ok((quedan, viajes.iter().find_map(Viaje::lleva_la_charla)))
                };
                vistas.iter().zip(&viajes).map(quitada).collect::<Vec<anyhow::Result<_>>>()
            }
        });
        cx.spawn_in(window, async move |este, cx| {
            let dichos = quita.await;
            este.update_in(cx, |este, window, cx| {
                este.moviendo = None;
                let mut quitadas = vec![];
                for ((copia, viajes), dicho) in copias.into_iter().zip(&viajes).zip(dichos) {
                    let avisos: Vec<String> = match dicho {
                        Ok((quedan, fallo)) => {
                            este.se_queda_sin_copia(&copia, viajes, cx);
                            quitadas.push(copia);
                            let quedan = quedan.map(|carpeta| {
                                let dicho = t!("Git ya no reconocía una copia, y Lup no borra carpetas a mano. Sigue en");
                                format!("{dicho} {}", carpeta.display())
                            });
                            quedan.into_iter().chain(fallo).collect()
                        }
                        Err(error) => {
                            este.se_quedan(viajes, cx);
                            vec![t!("La copia de {} no se ha quitado. {error:#}", copia.de)]
                        }
                    };
                    for aviso in avisos {
                        este.avisa(Notification::error(aviso).autohide(false), cx);
                    }
                }
                este.ya_no_estan(&quitadas, window, cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Lo que está abierto dentro de una copia no deja que se quite, y sin ella no sirve de nada.
    fn cierra_lo_que_es_de(&mut self, copias: &[Copia], window: &mut Window, cx: &mut Context<Self>) {
        let suya = |ruta: &Path| copias.iter().any(|copia| ruta.starts_with(&copia.raiz));
        let pantallas: Vec<(u64, Ia)> = self
            .memoria
            .hilos
            .iter()
            .filter(|hilo| !hilo.ia.conversa() && suya(&hilo.proyecto))
            .map(|hilo| (hilo.id, hilo.ia))
            .collect();
        self.quita_los_archivos(suya, window, cx);
        for (id, ia) in pantallas {
            if ia == Ia::Terminal {
                self.quita_de_verdad(id, window, cx);
                continue;
            }
            // Las que solo hablan en su pantalla se vuelven a abrir en la carpeta de verdad.
            self.vivos.remove(&id);
            if let Some(hueco) = self.hueco_de(id) {
                self.quita_hueco(hueco, window, cx);
            }
            if let Some(hilo) = self.guardado_mut(id)
                && let Some(copia) = copias.iter().find(|copia| hilo.proyecto.starts_with(&copia.raiz))
            {
                hilo.proyecto = copia.proyecto.clone();
            }
        }
    }

    fn se_queda_sin_copia(&mut self, copia: &Copia, viajes: &[Viaje], cx: &mut Context<Self>) {
        let donde = nombre_de(&copia.proyecto);
        let dicho = t!("Se ha quitado su copia, con los cambios que hizo en ella. Desde ahora este hilo trabaja en");
        let dice = format!("{dicho} «{donde}».");
        let nota = |viaje: &Viaje| {
            t!(
                "Se ha quitado la copia del proyecto en la que trabajabas. Ahora estás en la carpeta de verdad, {}, y \
                 los cambios que hiciste en la copia no están.",
                viaje.a.display()
            )
        };
        self.se_mudan(viajes, &dice, nota, cx);
    }

    fn ya_no_estan(&mut self, quitadas: &[Copia], window: &mut Window, cx: &mut Context<Self>) {
        if quitadas.is_empty() {
            return cx.notify();
        }
        if let Err(error) = Copias::olvida(quitadas, cx) {
            let aviso = t!("Las copias se han quitado, pero no se ha podido apuntar. {error}");
            self.avisa(Notification::error(aviso), cx);
        }
        let es_una = |raiz: &Path| quitadas.iter().any(|copia| copia.raiz == raiz);
        if self.en_copia.as_ref().is_some_and(|copia| es_una(&copia.raiz)) {
            self.en_copia = None;
            self.lista.olvida();
        }
        self.deja_de_comparar(quitadas, window, cx);
        self.sigue_al_hilo(window, cx);
        let dicho = match quitadas {
            [una] => t!("La copia de {} ya no está.", una.de),
            varias => t!("Las {} copias ya no están.", varias.len()),
        };
        window.push_notification(Notification::success(dicho), cx);
        self.refresca(window, cx);
    }
}

async fn hazlas(
    proyecto: PathBuf,
    para: Vec<String>,
    titulo: String,
    con_claves: bool,
    lanzador: &Entity<Lanzador>,
    cx: &mut AsyncWindowContext,
) -> anyhow::Result<Vec<Copia>> {
    let encargo = cx.update(|_, cx| Copias::encargo_nuevo(cx))?;
    let prepara = cx.background_spawn({
        let para = para.clone();
        async move {
            let para: Vec<&str> = para.iter().map(String::as_str).collect();
            copias::prepara(&proyecto, &para, &titulo, encargo, con_claves)
        }
    });
    let nuevas = prepara.await?;
    // Apuntadas antes de crearlas: si Lup se cierra a mitad, la próxima vez sabe qué tiene que deshacer.
    cx.update(|_, cx| Copias::apunta(&nuevas, cx))??;
    let (dice, oye) = smol::channel::unbounded();
    let haz = cx.background_spawn({
        let nuevas = nuevas.clone();
        async move {
            copias::haz(&nuevas, |cual| {
                dice.try_send(cual).ok();
            })
        }
    });
    while let Ok(cual) = oye.recv().await {
        let va = match para.len() {
            1 => t!("Haciendo la copia").to_string(),
            todas => t!("Haciendo la copia {} de {todas}", cual + 1),
        };
        lanzador.update(cx, |lanzador, cx| lanzador.va_por(va, cx));
    }
    let es_una = |copia: &Copia| nuevas.iter().any(|nueva| nueva.raiz == copia.raiz);
    let hecho = match haz.await {
        Ok(()) => {
            let apunta = cx.update(|_, cx| Copias::cambia(cx, |copia| copia.a_medias &= !es_una(copia)))?;
            apunta.context(t!("No se han podido apuntar las copias"))
        }
        Err(error) => Err(error),
    };
    let Err(error) = hecho else { return Ok(nuevas) };
    // Las que no se dejen deshacer siguen apuntadas: se vuelve a probar al abrir Lup.
    let deshaz = async move { nuevas.into_iter().filter(|copia| copias::deshaz(copia).is_ok()).collect::<Vec<_>>() };
    let deshechas = cx.background_spawn(deshaz).await;
    cx.update(|_, cx| Copias::olvida(&deshechas, cx))?.ok();
    Err(error)
}

/// Lo que se ha hecho con una copia ya está escrito en la lista, y no hay que recordarlo aparte.
fn olvida_la_nota(copia: &Copia, hecho: Hecho, cx: &App) {
    let proyecto = copia.proyecto.clone();
    // Si no se puede, al abrir Lup se ve que ya estaba apuntado y se olvida entonces.
    cx.background_spawn(async move { copias::ya_apuntado(&proyecto, &hecho).ok() }).detach();
}

/// Al sacar los cambios de una copia, lo que se hizo después en la carpeta no se va con ellos: ni lo de la persona ni
/// lo que siguiera haciendo la IA. Para la persona, y para la IA.
fn lo_de_despues(se_queda: &[String]) -> (String, String) {
    if se_queda.is_empty() {
        return Default::default();
    }
    const CABEN: usize = 20;
    let cuales = se_queda.iter().take(CABEN).cloned().collect::<Vec<_>>().join(", ");
    let y_mas = se_queda.len().checked_sub(CABEN + 1).map_or(String::new(), |mas| t!(" y {} más", mas + 1));
    (
        t!(" Lo que se cambió allí después sigue: {}.", enumera(se_queda)),
        t!(
            " Lo que se cambió allí después de llevarlos, también lo tuyo, no se ha sacado y no está en tu copia: \
             {cuales}{y_mas}."
        ),
    )
}

/// Los tiene cogidos otro programa, o Windows se guarda ese nombre.
pub(super) fn no_se_lee(archivos: &[String], y: &str) -> String {
    let no = if archivos.len() == 1 { t!("no se deja leer") } else { t!("no se dejan leer") };
    format!("{} {no}: {y}.", enumera(archivos))
}

fn por_que_no(porque: NoSePuede, los_quita: bool) -> Dicho {
    let (texto, archivos) = match porque {
        NoSePuede::Chocan(archivos) if los_quita => (
            t!("No se puede deshacer, porque después ha cambiado lo mismo en tu carpeta. No se ha tocado nada:").into(),
            archivos,
        ),
        NoSePuede::Chocan(archivos) => {
            let dicho = t!("Choca con lo que hay ahora en tu carpeta, y no se ha tocado nada. Para llevarlo, deja esto \
                         como estaba al empezar o pasa lo suyo a mano:");
            (dicho.into(), archivos)
        }
        NoSePuede::Porque(porque) => (t!("No se ha tocado nada. {porque}"), vec![]),
        NoSePuede::AMedias(porque) => {
            (t!("Ha fallado a mitad, y tu carpeta no ha quedado del todo como estaba. {porque}"), vec![])
        }
    };
    Dicho { texto, archivos, ha_fallado: true }
}

/// Una línea por copia, y detrás lo que les pasa a todas.
fn lo_que_se_pierde(vistas: &[(Dentro, Copia)]) -> String {
    let mut lineas: Vec<String> = vistas.iter().flat_map(|(visto, copia)| lo_de_una(visto, copia)).collect();
    let todos = |cuales: fn(&Dentro) -> &Vec<String>| {
        let mut distintos: Vec<String> = vec![];
        for nombre in vistas.iter().flat_map(|(visto, _)| cuales(visto)) {
            if !distintos.contains(nombre) {
                distintos.push(nombre.clone());
            }
        }
        distintos
    };
    let (fuera, sin_leer) = (todos(|visto| &visto.fuera_de_git), todos(|visto| &visto.sin_leer));
    if !fuera.is_empty() {
        lineas.push(t!("También se va lo que hay en ellas y git no sigue: {}.", enumera(&fuera)));
    }
    if !sin_leer.is_empty() {
        lineas.push(t!("También se va lo que no se deja leer: {}.", enumera(&sin_leer)));
    }
    if vistas.iter().any(|(_, copia)| copia.llevada.is_some()) {
        lineas.push(t!("Lo que te quedaste sigue en tu carpeta, pero ya no se podrá deshacer.").into());
    }
    let ocupan: u64 = vistas.iter().filter(|(visto, _)| !visto.ya_no_esta()).map(|(_, copia)| copia.ocupa).sum();
    if ocupan >= 100_000_000 {
        lineas.push(t!("Quedan libres {} más en el disco.", peso(ocupan)));
    }
    lineas.push(match vistas {
        [_] => t!("El chat no se quita: sigue en tu carpeta.").into(),
        _ => t!("Los chats no se quitan: siguen en tu carpeta.").into(),
    });
    for (visto, copia) in vistas {
        let sitio = match &visto.rescatado[..] {
            [] => continue,
            [uno] => uno.as_path(),
            // Están todos juntos.
            [uno, ..] => uno.parent().unwrap_or(uno),
        };
        let dicho = t!("lo que se apartó cuando Lup se cerró a mitad no se quita. Está en");
        lineas.push(format!("{}: {dicho} {}", copia.de, sitio.display()));
    }
    lineas.join("\n")
}

fn lo_de_una(visto: &Dentro, copia: &Copia) -> Vec<String> {
    let de = &copia.de;
    let en_la_carpeta = match (visto.sin_llevar, &copia.llevada) {
        _ if visto.a_medio_quitar => t!("{de}: quedan restos de su copia, que no se pudo quitar entera."),
        _ if visto.ya_no_esta() => t!("{de}: su copia ya no está en el disco, o git no la reconoce."),
        (0, Some(_)) => t!("{de}: sus cambios ya están en «{}».", nombre_de(&copia.proyecto)),
        (0, None) if visto.guardados > 0 => String::new(),
        (0, None) => t!("{de}: no ha cambiado nada."),
        (cuantos, _) => t!("{de}: se pierde lo que ha cambiado en {}.", archivos(cuantos)),
    };
    let en_su_rama = match visto.guardados {
        0 => String::new(),
        1 => t!("{de}: se pierde lo que guardó en git en su copia y ya no se ve en ella."),
        veces => t!("{de}: se pierde lo que guardó en git {veces} veces en su copia y ya no se ve en ella."),
    };
    [en_la_carpeta, en_su_rama].into_iter().filter(|linea| !linea.is_empty()).collect()
}

#[cfg(test)]
mod pruebas {
    use std::path::PathBuf;

    use super::{EnMarcha, lo_de_despues, lo_que_se_pierde, no_se_lee, por_que_no};
    use crate::copias::pruebas::{con_dentro, de_mentira, llevada};
    use crate::copias::{Copia, Dentro, NoSePuede};

    #[test]
    fn antes_de_quitarlas_se_dice_que_se_pierde_de_cada_una() {
        let grande = Copia { ocupa: 1_200_000_000, ..de_mentira("Codex", 1) };
        let vistas = [
            (con_dentro(3, &["node_modules"]), de_mentira("Claude", 1)),
            (con_dentro(0, &["node_modules", ".env"]), llevada(grande)),
            (con_dentro(1, &[]), llevada(de_mentira("Pi", 1))),
            (con_dentro(0, &[]), de_mentira("Grok", 1)),
            (Dentro::default(), de_mentira("Copilot", 1)),
        ];
        assert_eq!(
            lo_que_se_pierde(&vistas),
            "Claude: se pierde lo que ha cambiado en 3 archivos.\n\
             Codex: sus cambios ya están en «pan».\n\
             Pi: se pierde lo que ha cambiado en 1 archivo.\n\
             Grok: no ha cambiado nada.\n\
             Copilot: su copia ya no está en el disco, o git no la reconoce.\n\
             También se va lo que hay en ellas y git no sigue: «node_modules» y «.env».\n\
             Lo que te quedaste sigue en tu carpeta, pero ya no se podrá deshacer.\n\
             Quedan libres 1,2 GB más en el disco.\n\
             Los chats no se quitan: siguen en tu carpeta."
        );
        let una = [(con_dentro(0, &[]), de_mentira("Claude", 1))];
        assert_eq!(
            lo_que_se_pierde(&una),
            "Claude: no ha cambiado nada.\nEl chat no se quita: sigue en tu carpeta."
        );
    }

    #[test]
    fn antes_de_quitarlas_se_dice_tambien_lo_que_no_se_ve() {
        let cortado = |cual: &str| PathBuf::from(r"C:\pan\.git\lup").join(cual);
        let (mut claude, mut codex, mut pi) = (con_dentro(0, &[]), con_dentro(2, &[]), Dentro::default());
        (claude.sin_leer, claude.guardados) = (vec!["nul".into()], 1);
        (codex.guardados, codex.rescatado) = (3, vec![cortado("codex-1\\cortado-a"), cortado("codex-1\\cortado-b")]);
        (pi.a_medio_quitar, pi.rescatado) = (true, vec![cortado("pi-1\\cortado-c")]);
        let vistas = [("Claude", claude), ("Codex", codex), ("Pi", pi)].map(|(de, visto)| (visto, de_mentira(de, 1)));
        assert_eq!(
            lo_que_se_pierde(&vistas),
            "Claude: se pierde lo que guardó en git en su copia y ya no se ve en ella.\n\
             Codex: se pierde lo que ha cambiado en 2 archivos.\n\
             Codex: se pierde lo que guardó en git 3 veces en su copia y ya no se ve en ella.\n\
             Pi: quedan restos de su copia, que no se pudo quitar entera.\n\
             También se va lo que no se deja leer: «nul».\n\
             Los chats no se quitan: siguen en tu carpeta.\n\
             Codex: lo que se apartó cuando Lup se cerró a mitad no se quita. Está en C:\\pan\\.git\\lup\\codex-1\n\
             Pi: lo que se apartó cuando Lup se cerró a mitad no se quita. Está en \
             C:\\pan\\.git\\lup\\pi-1\\cortado-c"
        );
    }

    /// Ni a la persona ni a la IA se les dice que no queda nada si algo queda.
    #[test]
    fn al_sacar_sus_cambios_se_dice_lo_que_se_queda() {
        assert_eq!(lo_de_despues(&[]), (String::new(), String::new()));
        let (persona, ia) = lo_de_despues(&["web/horno.html".into()]);
        assert_eq!(persona, " Lo que se cambió allí después sigue: «web/horno.html».");
        assert!(ia.contains("no se ha sacado") && ia.ends_with(": web/horno.html."));
        let (_, muchos) = lo_de_despues(&(1..=23).map(|n| format!("{n}.txt")).collect::<Vec<_>>());
        assert!(muchos.ends_with(", 20.txt y 3 más."));
    }

    #[test]
    fn si_se_cierra_mientras_se_mueve_algo_dice_como_queda() {
        let copia = de_mentira("Claude", 1);
        assert_eq!(
            EnMarcha::mueve(&copia, false).si_se_cierra,
            "Se están llevando a «pan» los cambios de Claude. Si se corta a mitad, al volver a abrir Lup esa carpeta \
             queda como estaba."
        );
        assert!(EnMarcha::mueve(&copia, true).si_se_cierra.starts_with("Se están sacando de «pan» los cambios"));
        assert_eq!(no_se_lee(&["a".into(), "b".into()], "se quedan"), "«a» y «b» no se dejan leer: se quedan.");
    }

    #[test]
    fn cuando_no_se_puede_dice_como_ha_quedado_la_carpeta() {
        let choca = por_que_no(NoSePuede::Chocan(vec!["carta.md".into()]), false);
        assert!(choca.texto.contains("no se ha tocado nada") && choca.archivos == ["carta.md"]);
        assert!(por_que_no(NoSePuede::Porque("Motivo.".into()), false).texto.starts_with("No se ha tocado nada."));
        assert!(por_que_no(NoSePuede::AMedias("Motivo.".into()), true).texto.contains("no ha quedado del todo"));
    }
}
