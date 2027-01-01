// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El reloj de lo que se mueve. Es uno solo: lo que toca a la vez se mueve a la vez, y la ventana se pinta
//! una vez por paso aunque haya cuatro chats delante.
//!
//! Cada cosa se apunta al pintarse. Si deja de pintarse, porque ya no está a la vista o la ventana está
//! minimizada, se borra sola; cuando se vuelve a ver, se apunta otra vez.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::*;

use crate::capas;

/// Si en este rato nadie la ha pintado, es que no se ve.
const SIN_VERSE: Duration = Duration::from_millis(400);

pub trait SeMueve: Sized + 'static {
    /// Se mueve lo que dan de sí esos segundos y dice cuánto se puede esperar hasta la próxima. De avisar a la
    /// ventana se encarga el reloj.
    fn pasa(&mut self, segundos: f32) -> Duration;

    /// Si se mueve también con otra ventana delante. Lo que cuenta algo, sí; lo que solo acompaña se para, que
    /// detrás no lo mira nadie y pintarlo gasta.
    fn sigue_detras(&self) -> bool {
        true
    }
}

/// Pone algo que se mueve encima de lo quieto. Se llama al colocarlo, y con eso está vivo mientras se vea.
pub fn pon<T: SeMueve>(
    cosa: &Entity<T>,
    pinta: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    window: &Window,
    cx: &mut App,
) {
    let cosa = cosa.clone();
    let pinta = move |window: &mut Window, cx: &mut App| {
        if !cx.reduce_motion() && (capas::esta_delante(window) || cosa.read(cx).sigue_detras()) {
            apunta(&cosa, cx);
        }
        cosa.update(cx, |cosa, cx| pinta(cosa, window, cx));
    };
    capas::encima(pinta, window, cx);
}

/// Cuándo le toca a una cosa.
#[derive(Clone, Copy, Debug)]
struct Turno {
    antes: Instant,
    pintada: Instant,
    espera: Duration,
}

#[derive(Debug, PartialEq)]
enum Toca {
    AunNo,
    /// Con los segundos que han pasado.
    Ya(f32),
    NoSeVe,
}

impl Turno {
    fn nuevo(ahora: Instant) -> Self {
        Self { antes: ahora, pintada: ahora, espera: Duration::from_millis(10) }
    }

    fn cuando(&self) -> Instant {
        self.antes + self.espera
    }

    fn le_toca(&mut self, ahora: Instant) -> Toca {
        // Si le falta poco va ya, con las demás: así acaban todas al mismo paso.
        if self.cuando() > ahora + self.espera / 2 {
            return Toca::AunNo;
        }
        if ahora.duration_since(self.pintada) > SIN_VERSE {
            return Toca::NoSeVe;
        }
        // Si la ventana se atasca, sigue por donde iba: no da un salto.
        let segundos = ahora.duration_since(self.antes).as_secs_f32().min(0.1);
        self.antes = ahora;
        Toca::Ya(segundos)
    }
}

/// Mueve una cosa esos segundos y dice cuánto puede esperar, si sigue existiendo.
type Pasa = Rc<dyn Fn(f32, &mut App) -> Option<Duration>>;

struct Apuntada {
    id: EntityId,
    turno: Turno,
    pasa: Pasa,
}

#[derive(Default)]
struct Reloj {
    apuntadas: Vec<Apuntada>,
    /// A qué hora suena.
    alarma: Option<(Instant, Task<()>)>,
}

impl Global for Reloj {}

/// Se llama cada vez que se pinta algo que se mueve. Si la ventana se pinta por otra cosa y ya casi le toca,
/// se mueve en esa misma pasada: así no hay que pintarla otra vez para ella.
pub fn apunta<T: SeMueve>(cosa: &Entity<T>, cx: &mut App) {
    let (id, ahora, reloj) = (cosa.entity_id(), Instant::now(), cx.default_global::<Reloj>());
    if let Some(ix) = reloj.apuntadas.iter().position(|otra| otra.id == id) {
        let turno = &mut reloj.apuntadas[ix].turno;
        turno.pintada = ahora;
        if let Toca::Ya(segundos) = turno.le_toca(ahora) {
            let espera = cosa.update(cx, |cosa, _| cosa.pasa(segundos));
            cx.default_global::<Reloj>().apuntadas[ix].turno.espera = espera;
        }
        return;
    }
    let cosa = cosa.downgrade();
    let pasa = move |segundos, cx: &mut App| {
        let mueve = |cosa: &mut T, cx: &mut Context<T>| {
            cx.notify();
            cosa.pasa(segundos)
        };
        cosa.update(cx, mueve).ok()
    };
    reloj.apuntadas.push(Apuntada { id, turno: Turno::nuevo(ahora), pasa: Rc::new(pasa) });
    pon_la_alarma(cx);
}

/// Le acaba de pasar algo: que se mueva ya, sin acabar de esperar.
pub fn mueve<T: SeMueve>(cx: &mut Context<T>) {
    cx.notify();
    let id = cx.entity_id();
    let reloj = cx.default_global::<Reloj>();
    if let Some(apuntada) = reloj.apuntadas.iter_mut().find(|otra| otra.id == id) {
        apuntada.turno.espera = Duration::ZERO;
        pon_la_alarma(cx);
    }
}

fn pon_la_alarma(cx: &mut App) {
    let reloj = cx.default_global::<Reloj>();
    let Some(cuando) = reloj.apuntadas.iter().map(|apuntada| apuntada.turno.cuando()).min() else { return };
    if matches!(reloj.alarma, Some((puesta, _)) if puesta <= cuando) {
        return;
    }
    let espera = cuando.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
    let suena = cx.spawn(async move |cx| {
        cx.background_executor().timer(espera).await;
        cx.update(suena);
    });
    cx.default_global::<Reloj>().alarma = Some((cuando, suena));
}

fn suena(cx: &mut App) {
    let reloj = cx.default_global::<Reloj>();
    if let Some((_, esta)) = reloj.alarma.take() {
        esta.detach();
    }
    let (ahora, mut apuntadas) = (Instant::now(), std::mem::take(&mut reloj.apuntadas));
    apuntadas.retain_mut(|apuntada| match apuntada.turno.le_toca(ahora) {
        Toca::AunNo => true,
        Toca::NoSeVe => false,
        Toca::Ya(segundos) => match (apuntada.pasa)(segundos, cx) {
            Some(espera) => {
                apuntada.turno.espera = espera;
                true
            }
            None => false,
        },
    });
    // Puede que mientras tanto se haya apuntado otra.
    let reloj = cx.default_global::<Reloj>();
    apuntadas.append(&mut reloj.apuntadas);
    reloj.apuntadas = apuntadas;
    pon_la_alarma(cx);
}

#[cfg(test)]
mod pruebas {
    use std::time::{Duration, Instant};

    use super::{Toca, Turno};

    const fn ms(cuantos: u64) -> Duration {
        Duration::from_millis(cuantos)
    }

    /// Las horas a las que suena el reloj en un segundo, con todas pintadas a cada paso.
    fn horas(turnos: &mut [Turno], cada: &[Duration], inicio: Instant) -> Vec<Duration> {
        let mut horas = vec![];
        let mut ahora = inicio;
        while ahora < inicio + ms(1_000) {
            ahora = ahora.max(turnos.iter().map(Turno::cuando).min().unwrap());
            horas.push(ahora - inicio);
            for (turno, espera) in turnos.iter_mut().zip(cada) {
                if matches!(turno.le_toca(ahora), Toca::Ya(_)) {
                    (turno.pintada, turno.espera) = (ahora, *espera);
                }
            }
        }
        horas
    }

    #[test]
    fn cuatro_a_la_vez_acaban_al_mismo_paso() {
        let inicio = Instant::now();
        let mut turnos = [0, 17, 41, 60].map(|tarde| Turno::nuevo(inicio + ms(tarde)));
        let cuantas = horas(&mut turnos, &[ms(75); 4], inicio).len();
        // Una sola se movería catorce veces.
        assert!(cuantas <= 18, "{cuantas}");
    }

    #[test]
    fn la_que_va_despacio_se_suma_a_la_que_corre() {
        let inicio = Instant::now();
        let mut turnos = [Turno::nuevo(inicio), Turno::nuevo(inicio + ms(8))];
        let cuantas = horas(&mut turnos, &[ms(33), ms(75)], inicio).len();
        assert!((30..=33).contains(&cuantas), "{cuantas}");
    }

    #[test]
    fn la_que_no_se_pinta_se_borra() {
        let inicio = Instant::now();
        let mut turno = Turno { espera: ms(75), ..Turno::nuevo(inicio) };
        assert!(matches!(turno.le_toca(inicio + ms(80)), Toca::Ya(_)));
        assert!(matches!(turno.le_toca(inicio + ms(160)), Toca::Ya(_)));
        assert_eq!(turno.le_toca(inicio + ms(500)), Toca::NoSeVe);
    }

    #[test]
    fn si_la_ventana_ya_se_pinta_se_mueve_en_esa_pasada() {
        let inicio = Instant::now();
        let mut turno = Turno { espera: ms(33), ..Turno::nuevo(inicio) };
        // Recién movida no le toca, aunque se pinte la ventana.
        assert_eq!(turno.le_toca(inicio + ms(10)), Toca::AunNo);
        assert!(matches!(turno.le_toca(inicio + ms(25)), Toca::Ya(_)));
        // Y al sonar la alarma que ya estaba puesta no hay que pintar otra vez.
        assert_eq!(turno.le_toca(inicio + ms(33)), Toca::AunNo);
    }

    #[test]
    fn un_atasco_no_da_un_salto() {
        let inicio = Instant::now();
        let mut turno = Turno { pintada: inicio + ms(2_900), ..Turno::nuevo(inicio) };
        assert_eq!(turno.le_toca(inicio + ms(3_000)), Toca::Ya(0.1));
        assert_eq!(turno.le_toca(inicio + ms(3_001)), Toca::AunNo);
    }
}
