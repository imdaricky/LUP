// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El viento que se ve: hebras de arena que corren por la ladera, rizos de polvo que salen de la cresta, la racha que
//! cruza de un lado a otro, el remolino que deja el ratón al pasar y, de vez en cuando, una estrella fugaz.
//! Aquí se sabe dónde está cada cosa; pintarla es cosa de `duna`.

use super::arena::{Suerte, filo, viento};
use super::escena::{ruido, suave};

const DE_LADERA: usize = 200;
const DEL_FILO: usize = 100;
const RIZOS_DE_LADERA: usize = 22;
const RIZOS_DEL_FILO: usize = 36;
/// Los sitios por los que ha pasado una hebra: con ellos se pinta la cola.
const COLA: usize = 15;
/// En cuántas transparencias se reparte lo que lleva: se pinta todo lo de una junta.
pub const TANTOS: usize = 7;
/// Lo más larga que se pinta una hebra, en altos.
const LARGA: f32 = 0.085;
/// Hasta dónde llega el ratón, en altos.
const ALCANZA: f32 = 0.15;
/// Lo ancha que es la escena, en altos.
const ANCHA: f32 = 2.;
/// La duna grande, que es la que da al viento.
const LA_GRANDE: std::ops::Range<f32> = -0.66..0.18;
/// Lo más alto, donde más sopla: de ahí sale más de la mitad.
const LO_ALTO: std::ops::Range<f32> = -0.22..0.18;

/// Cómo está el aire ahora mismo en cada sitio.
#[derive(Default)]
pub struct Aire {
    /// Lo que han avanzado las rachas.
    avance: f32,
    raton: Option<(f32, f32)>,
    /// El remolino sigue al ratón con retraso, y se deshace solo.
    remolino: (f32, f32),
}

impl Aire {
    pub fn pasa(&mut self, segundos: f32, sopla: f32) {
        self.avance += segundos * (0.10 + 0.34 * sopla);
        let frena = (-segundos / 0.55).exp();
        self.remolino = (self.remolino.0 * frena, self.remolino.1 * frena);
    }

    /// Dónde está el ratón, y cuánto hace que se miró.
    pub fn mueve_el_raton(&mut self, donde: Option<(f32, f32)>, segundos: f32) {
        if let (Some(antes), Some(ahora)) = (self.raton, donde)
            && segundos > 0.
        {
            let tope = |v: f32| (v / segundos).clamp(-2.2, 2.2);
            let (x, y) = (tope(ahora.0 - antes.0), tope(ahora.1 - antes.1));
            if x.hypot(y) > self.remolino.0.hypot(self.remolino.1) {
                self.remolino = (self.remolino.0 * 0.4 + x * 0.6, self.remolino.1 * 0.4 + y * 0.6);
            }
        }
        self.raton = donde;
    }

    /// Cuánto sopla ahí, de 0 a 1. Las rachas llegan en frentes que cruzan la duna.
    pub fn racha(&self, x: f32, y: f32) -> f32 {
        let (de_lado, de_alto) = (x - self.avance + y * 0.45, y * 1.7 + self.avance * 0.11);
        let grande = ruido(de_lado * 1.25, de_alto, 4096.);
        let fina = ruido(de_lado * 3.6, de_alto * 2.1 + 7.3, 4096.);
        suave(-0.34, 0.52, grande + 0.45 * fina)
    }

    /// Lo que empuja el ratón ahí, en altos por segundo.
    pub fn empuja(&self, x: f32, y: f32) -> (f32, f32) {
        let Some((rx, ry)) = self.raton else { return (0., 0.) };
        let (dx, dy) = (x - rx, y - ry);
        let cerca = (1. - dx.hypot(dy) / ALCANZA).max(0.).powi(2);
        // Además de llevarse la arena por delante, la hace girar un poco a los lados.
        let (vx, vy) = self.remolino;
        let gira = (vx * dy - vy * dx) / ALCANZA * 0.8;
        (cerca * (vx * 0.42 - dy * gira * 1.5), cerca * (vy * 0.42 + dx * gira * 1.5))
    }
}

/// Una cola de arena. Los sitios van de delante atrás.
struct Hebra {
    cola: [(f32, f32); COLA],
    cuantos: usize,
    lleva: f32,
    dura: f32,
    veloz: f32,
    brilla: f32,
    vuela: bool,
    vaiven: f32,
}

/// Un jirón de polvo. El dibujo es una imagen ya hecha; aquí va cuál, dónde y cuánto mide.
struct Rizo {
    x: f32,
    y: f32,
    lleva: f32,
    dura: f32,
    veloz: f32,
    mide: f32,
    cual: usize,
    brilla: f32,
    vuela: bool,
}

/// Un dibujo del viento para pintar: dónde está el centro, lo que mide de lado, hacia dónde va y cuánto se ve.
#[derive(Debug, Clone, Copy)]
pub struct Jiron {
    pub x: f32,
    pub y: f32,
    pub mide: f32,
    pub cual: usize,
    /// En radianes, hacia arriba en positivo.
    pub giro: f32,
    pub luz: f32,
}

/// Lo que se pinta junto, de menos a más visible.
#[derive(Default)]
pub struct Repartido([Vec<Jiron>; TANTOS]);

impl Repartido {
    fn de(cuales: impl Iterator<Item = Jiron>) -> Self {
        let mut este = Self::default();
        for uno in cuales {
            este.0[((uno.luz * TANTOS as f32) as usize).min(TANTOS - 1)].push(uno);
        }
        este
    }

    pub fn los(&self, tanto: usize) -> &[Jiron] {
        &self.0[tanto]
    }
}

/// Una raya que se afina: el contorno entero, y cuánto se ve.
pub struct Raya {
    pub contorno: Vec<(f32, f32)>,
    pub luz: f32,
}

struct Fugaz {
    desde: (f32, f32),
    va: (f32, f32),
    lleva: f32,
    dura: f32,
}

pub struct Viento {
    pub aire: Aire,
    hebras: Vec<Hebra>,
    rizos: Vec<Rizo>,
    fugaz: Option<Fugaz>,
    /// Lo que falta para la siguiente.
    otra: f32,
    suerte: Suerte,
    /// Lo que ha corrido la sombra de las nubes.
    pub sombras: f32,
    /// Lo que se ve ahora: el polvo de detrás de la duna, el de delante y las hebras. Se reparte al moverse, una vez.
    pub detras: Repartido,
    pub delante: Repartido,
    pub hebritas: Repartido,
}

impl Viento {
    pub fn nuevo() -> Self {
        let mut este = Self {
            aire: Aire::default(),
            hebras: vec![],
            rizos: vec![],
            fugaz: None,
            otra: 5.,
            suerte: Suerte::nueva(0xD1B5_4A32_D192_ED03),
            sombras: 0.,
            detras: Repartido::default(),
            delante: Repartido::default(),
            hebritas: Repartido::default(),
        };
        for n in 0..DE_LADERA + DEL_FILO {
            let mut hebra = este.una_hebra(n >= DE_LADERA);
            hebra.lleva = este.suerte.da() * hebra.dura;
            este.hebras.push(hebra);
        }
        for n in 0..RIZOS_DE_LADERA + RIZOS_DEL_FILO {
            let mut rizo = este.un_rizo(n >= RIZOS_DE_LADERA);
            rizo.lleva = este.suerte.da() * rizo.dura;
            este.rizos.push(rizo);
        }
        este
    }

    /// Dónde sale algo nuevo: en la arena, o justo en el filo de la duna grande.
    fn sale(&mut self, del_filo: bool) -> (f32, f32) {
        for _ in 0..16 {
            if del_filo {
                let de = if self.suerte.da() < 0.6 { LO_ALTO } else { LA_GRANDE };
                let x = de.start + self.suerte.da() * (de.end - de.start);
                if let Some(alto) = filo(x) {
                    return (x, alto);
                }
            } else {
                let (x, y) = ((self.suerte.da() - 0.5) * ANCHA, self.suerte.da() - 0.5);
                if viento(x, y).is_some() {
                    return (x, y);
                }
            }
        }
        (0., -0.3)
    }

    fn una_hebra(&mut self, vuela: bool) -> Hebra {
        let sitio = self.sale(vuela);
        let s = &mut self.suerte;
        Hebra {
            cola: [sitio; COLA],
            cuantos: 1,
            lleva: 0.,
            dura: if vuela { 0.9 + s.da() * 1.3 } else { 1.8 + s.da() * 2.6 },
            veloz: if vuela { 0.13 + s.da() * 0.24 } else { 0.9 + s.da() * 1.5 },
            brilla: 0.25 + s.da().powi(2) * 0.75,
            vuela,
            vaiven: s.da() * std::f32::consts::TAU,
        }
    }

    fn un_rizo(&mut self, vuela: bool) -> Rizo {
        let (x, y) = self.sale(vuela);
        let s = &mut self.suerte;
        Rizo {
            x,
            y: if vuela { y - 0.004 } else { y },
            lleva: 0.,
            dura: if vuela { 1.6 + s.da() * 2.2 } else { 2.4 + s.da() * 2.8 },
            veloz: if vuela { 0.10 + s.da() * 0.15 } else { 0.9 + s.da() * 0.9 },
            mide: if vuela { 0.14 + s.da() * 0.24 } else { 0.16 + s.da() * 0.20 },
            cual: (s.da() * 64.) as usize,
            brilla: 0.45 + s.da() * 0.55,
            vuela,
        }
    }

    /// `sopla`, de 0 (calma) a 1 (Lup está trabajando), y más en una racha.
    pub fn pasa(&mut self, segundos: f32, sopla: f32) {
        self.aire.pasa(segundos, sopla);
        self.sombras += segundos * (0.012 + 0.030 * sopla);
        let fuerza = 0.22 + 0.95 * sopla;
        for n in 0..self.hebras.len() {
            let hebra = &mut self.hebras[n];
            hebra.lleva += segundos;
            let (x, y) = hebra.cola[0];
            let racha = 0.35 + 0.95 * self.aire.racha(x, y);
            let (ex, ey) = self.aire.empuja(x, y);
            let ondea = (hebra.vaiven + hebra.lleva * 2.6).sin();
            let va = if hebra.vuela {
                // Sale disparada, sube una pizca y cae detrás.
                let edad = hebra.lleva / hebra.dura;
                Some((hebra.veloz * fuerza * racha, hebra.veloz * (0.20 - 0.55 * edad + 0.10 * ondea) * fuerza * racha))
            } else {
                viento(x, y).map(|((de_lado, de_alto), _)| {
                    let corre = hebra.veloz * fuerza * racha;
                    (de_lado * corre, (de_alto + de_lado * ondea * 0.10) * corre)
                })
            };
            let Some((vx, vy)) = va.filter(|_| hebra.lleva < hebra.dura) else {
                let vuela = hebra.vuela;
                self.hebras[n] = self.una_hebra(vuela);
                continue;
            };
            hebra.cola.copy_within(0..COLA - 1, 1);
            hebra.cola[0] = (x + (vx + ex) * segundos, y + (vy + ey) * segundos);
            hebra.cuantos = (hebra.cuantos + 1).min(COLA);
        }
        for n in 0..self.rizos.len() {
            let rizo = &mut self.rizos[n];
            rizo.lleva += segundos;
            let racha = 0.4 + 0.8 * self.aire.racha(rizo.x, rizo.y);
            let (ex, ey) = self.aire.empuja(rizo.x, rizo.y);
            let edad = rizo.lleva / rizo.dura;
            let va = if rizo.vuela {
                let corre = rizo.veloz * fuerza * racha;
                Some((corre, corre * (0.16 - 0.34 * edad)))
            } else {
                viento(rizo.x, rizo.y).map(|((de_lado, de_alto), _)| {
                    let corre = rizo.veloz * fuerza * racha;
                    (de_lado * corre, de_alto * corre)
                })
            };
            let Some((vx, vy)) = va.filter(|_| edad < 1.) else {
                let vuela = rizo.vuela;
                self.rizos[n] = self.un_rizo(vuela);
                continue;
            };
            rizo.x += (vx + ex * 0.5) * segundos;
            rizo.y += (vy + ey * 0.5) * segundos;
        }
        self.pasa_la_fugaz(segundos);
        let (detras, delante) = (Repartido::de(self.jirones(true, sopla)), Repartido::de(self.jirones(false, sopla)));
        (self.detras, self.delante, self.hebritas) = (detras, delante, Repartido::de(self.rayas(sopla)));
    }

    fn pasa_la_fugaz(&mut self, segundos: f32) {
        if let Some(fugaz) = &mut self.fugaz {
            fugaz.lleva += segundos;
            if fugaz.lleva > fugaz.dura {
                self.fugaz = None;
            }
            return;
        }
        self.otra -= segundos;
        if self.otra > 0. {
            return;
        }
        let s = &mut self.suerte;
        self.otra = 14. + s.da() * 30.;
        let lado = if s.da() < 0.5 { -1. } else { 1. };
        let (baja, corre) = (0.20 + s.da() * 0.35, 0.55 + s.da() * 0.35);
        self.fugaz = Some(Fugaz {
            desde: ((s.da() - 0.5) * 1.2, 0.30 + s.da() * 0.18),
            va: (lado * corre, -baja * corre),
            lleva: 0.,
            dura: 0.75 + s.da() * 0.45,
        });
    }

    /// Las hebras, ya con su cola.
    fn rayas(&self, sopla: f32) -> impl Iterator<Item = Jiron> + '_ {
        let cuanto = (0.26 + 0.74 * sopla).min(1.35);
        self.hebras.iter().filter(|hebra| hebra.cuantos > 3).filter_map(move |hebra| {
            let edad = (hebra.lleva / hebra.dura).clamp(0., 1.);
            let (x, y) = hebra.cola[0];
            // Un dibujo recto: si es largo se le nota, así que de la cola solo va el trozo de cerca.
            let cabe = |sitio: &&(f32, f32)| (sitio.0 - x).hypot(sitio.1 - y) < LARGA;
            let (fx, fy) = *hebra.cola[..hebra.cuantos].iter().rfind(cabe)?;
            let mide = (x - fx).hypot(y - fy);
            let racha = self.aire.racha(x, y);
            let luz = hebra.brilla * (edad * std::f32::consts::PI).sin() * cuanto * (0.10 + 0.90 * racha) * 0.62;
            // Una que apenas corre sería un punto, y de puntos ya hay bastantes.
            let se_ve = luz > 0.03 && mide > 0.014;
            let (x, y, giro) = ((x + fx) / 2., (y + fy) / 2., (y - fy).atan2((x - fx).max(1e-4)));
            se_ve.then_some(Jiron { x, y, mide, cual: 0, giro, luz: luz.min(0.95) })
        })
    }

    /// Los rizos del filo (`vuela`), que van por detrás de la duna, o los de la ladera, que van por delante.
    fn jirones(&self, vuela: bool, sopla: f32) -> impl Iterator<Item = Jiron> + '_ {
        let cuanto = (0.22 + 0.78 * sopla).min(1.4);
        self.rizos.iter().filter(move |rizo| rizo.vuela == vuela).filter_map(move |rizo| {
            let edad = (rizo.lleva / rizo.dura).clamp(0., 1.);
            let giro = match viento(rizo.x, rizo.y) {
                Some(((de_lado, de_alto), _)) if !vuela => de_alto.atan2(de_lado.max(1e-4)),
                _ => 0.10 - 0.30 * edad,
            };
            let racha = self.aire.racha(rizo.x, rizo.y);
            let luz = rizo.brilla * suave(0., 0.25, edad) * suave(1., 0.45, edad) * cuanto * (0.15 + 0.85 * racha);
            let mide = rizo.mide * (0.55 + 0.9 * edad);
            (luz > 0.02).then_some(Jiron { x: rizo.x, y: rizo.y, mide, cual: rizo.cual, giro, luz: luz.min(1.) })
        })
    }

    pub fn fugaz(&self) -> Option<Raya> {
        let una = self.fugaz.as_ref()?;
        let edad = una.lleva / una.dura;
        let en = |segundos: f32| (una.desde.0 + una.va.0 * segundos, una.desde.1 + una.va.1 * segundos);
        // La cola se estira al salir y se recoge al apagarse.
        let larga = 0.26 * suave(0., 0.35, edad) * suave(1., 0.55, edad);
        let cola: Vec<_> = (0..8).map(|n| en(una.lleva - larga * n as f32 / 7.)).collect();
        Some(Raya { contorno: afilada(&cola, 0.0011), luz: 0.95 * suave(0., 0.15, edad) * suave(1., 0.6, edad) })
    }
}

/// El contorno de una raya que empieza con ese ancho y acaba en punta.
fn afilada(cola: &[(f32, f32)], ancha: f32) -> Vec<(f32, f32)> {
    let ultimo = cola.len() - 1;
    let lado = |n: usize, hacia: f32| {
        let (a, b) = (cola[n.saturating_sub(1)], cola[(n + 1).min(ultimo)]);
        let (dx, dy) = (a.0 - b.0, a.1 - b.1);
        let largo = dx.hypot(dy).max(1e-6);
        // Delante también se afina un poco, para que no acabe en un corte.
        let parte = n as f32 / ultimo as f32;
        let medio = ancha * 0.5 * (1. - parte).powf(0.7) * suave(-0.10, 0.14, parte);
        (cola[n].0 - dy / largo * medio * hacia, cola[n].1 + dx / largo * medio * hacia)
    };
    (0..=ultimo).map(|n| lado(n, 1.)).chain((0..=ultimo).rev().map(|n| lado(n, -1.))).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn al_cabo_de(pasos: usize, sopla: f32) -> Viento {
        let mut viento = Viento::nuevo();
        (0..pasos).for_each(|_| viento.pasa(0.04, sopla));
        viento
    }

    #[test]
    fn con_mas_aire_se_ve_mas_arena_y_corre_mas() {
        let (calma, fuerte) = (al_cabo_de(200, 0.05), al_cabo_de(200, 1.));
        let luz = |de: &Viento, sopla| de.rayas(sopla).map(|raya| raya.luz).sum::<f32>();
        assert!(luz(&fuerte, 1.) > luz(&calma, 0.05) * 2.);
        let largo = |de: &Viento| de.hebras.iter().map(|h| (h.cola[0].0 - h.cola[h.cuantos - 1].0).abs()).sum::<f32>();
        assert!(largo(&fuerte) > largo(&calma) * 2.);
    }

    #[test]
    fn no_se_acaba_ni_se_escapa_nada() {
        let viento = al_cabo_de(1500, 1.4);
        assert_eq!((viento.hebras.len(), viento.rizos.len()), (DE_LADERA + DEL_FILO, RIZOS_DE_LADERA + RIZOS_DEL_FILO));
        for raya in viento.rayas(1.) {
            assert!(raya.x.is_finite() && raya.x.abs() < 2. && raya.y.abs() < 1. && raya.mide <= LARGA, "{raya:?}");
            assert!((0. ..=1.).contains(&raya.luz));
        }
        assert!(viento.jirones(true, 1.).chain(viento.jirones(false, 1.)).all(|uno| uno.giro.abs() < 1.6 && uno.luz <= 1.));
    }

    #[test]
    fn el_raton_empuja_la_arena_y_al_pararse_se_le_pasa() {
        let mut aire = Aire::default();
        aire.mueve_el_raton(Some((0., 0.)), 0.04);
        assert_eq!(aire.empuja(0.01, 0.), (0., 0.));
        aire.mueve_el_raton(Some((0.05, 0.)), 0.04);
        assert!(aire.empuja(0.06, 0.).0 > 0.1);
        assert_eq!(aire.empuja(0.05 + ALCANZA, 0.), (0., 0.), "lejos no llega");
        (0..120).for_each(|_| {
            aire.pasa(0.04, 0.);
            aire.mueve_el_raton(Some((0.05, 0.)), 0.04);
        });
        assert!(aire.empuja(0.06, 0.).0 < 0.001);
    }

    #[test]
    fn de_vez_en_cuando_pasa_una_estrella() {
        let mut viento = Viento::nuevo();
        let pasos = 60 * 25;
        let vistas = (0..pasos).filter(|_| {
            viento.pasa(0.04, 0.4);
            viento.fugaz().is_some()
        });
        let parte = vistas.count() as f32 / pasos as f32;
        assert!(parte > 0. && parte < 0.15, "{parte}");
    }
}
