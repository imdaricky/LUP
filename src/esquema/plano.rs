// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Dónde va cada cosa del esquema: las bandas, las fichas y por dónde baja cada hebra. Son solo cuentas.
//!
//! Lo que manda aquí es que nada baile: un agente se queda en su banda, en su fila y en su columna aunque lleguen más,
//! y las hebras no se cruzan nunca.

use gpui_kit::{Point, point};

use super::clases::Clase;

/// Con estos o menos, cada uno va suelto: las categorías sobran.
const SUELTOS: usize = 3;
/// Con más que estos, las fichas se quedan en lo justo para que quepan.
const MUCHOS: usize = 12;

/// Lo que se junta en una banda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    /// Un agente solo, sin categoría que decir.
    Suelto,
    De(Clase),
    /// Los que no se sabe de qué van.
    LoDemas,
    /// Las órdenes que siguen por su cuenta.
    DeFondo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Banda {
    pub que: Que,
    /// Quiénes van en ella, por su número en la lista.
    pub quienes: Vec<usize>,
}

/// Lo que hay que saber de cada uno para colocarlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uno {
    Agente(Option<Clase>),
    Orden,
}

/// Las bandas van en el orden en que llega el primero de cada una, y ahí se quedan.
pub fn bandas(unos: &[Uno]) -> Vec<Banda> {
    let agentes = unos.iter().filter(|uno| **uno != Uno::Orden).count();
    let mut salen: Vec<Banda> = vec![];
    for (ix, uno) in unos.iter().enumerate() {
        let que = match uno {
            Uno::Orden => Que::DeFondo,
            Uno::Agente(_) if agentes <= SUELTOS => Que::Suelto,
            Uno::Agente(Some(clase)) => Que::De(*clase),
            Uno::Agente(None) => Que::LoDemas,
        };
        match salen.iter_mut().find(|banda| banda.que == que && que != Que::Suelto) {
            Some(banda) => banda.quienes.push(ix),
            None => salen.push(Banda { que, quienes: vec![ix] }),
        }
    }
    salen
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    fn acaba(self) -> f32 {
        self.y + self.alto
    }

    fn medio(self) -> f32 {
        self.x + self.ancho / 2.
    }
}

/// De qué manera se reparten las bandas por el hueco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forma {
    /// Una debajo de otra, y las fichas de cada una en filas. Es la buena si casi todos hacen lo mismo.
    ALoAncho,
    /// En tantas columnas, y las fichas una debajo de otra. Es la buena si cada uno hace una cosa.
    Columnas(usize),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plano {
    /// Una por banda. La de un suelto es la de su ficha.
    pub marcos: Vec<Caja>,
    /// Una por agente, con su mismo número.
    pub fichas: Vec<Caja>,
    /// Lo que hace la de cada banda debajo de quien manda, hasta donde empieza lo que corre.
    pub salen: Vec<Vec<Point<f32>>>,
    /// Y por dónde sigue, de arriba a su punta.
    pub hebras: Vec<Vec<Point<f32>>>,
    pub alto: f32,
    /// Son muchos: en cada ficha va solo lo justo.
    pub apretado: bool,
    /// No cabe todo en una línea ni yendo sueltos: las fichas de los sueltos son como las demás.
    pub estrecho: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hacia {
    Arriba,
    Abajo,
    Izquierda,
    Derecha,
}

// Todo se mide en letras: al agrandar la letra crece con ella.

/// Donde está el logo de quien manda: de debajo de él salen las hebras.
pub const LOGO: f32 = 2.4;
/// Lo que ocupa quien manda, que no se mueve al correr lo demás. Por abajo pasan las hebras.
pub const QUIEN_MANDA: f32 = 6.8;
/// Desde dónde hasta dónde pueden ir de lado: por debajo de lo que dice de quien manda.
const DE_LADO: (f32, f32) = (4.55, 6.2);
/// Lo que hay a los lados de todo.
pub const LADO: f32 = 1.07;
/// Lo que se separan las hebras unas de otras, y la primera de su banda.
const ENTRE_HEBRAS: f32 = 0.34;
const PRIMERA: f32 = 1.05;
/// Las hebras que caben a la izquierda de una columna, y lo que ocupan. Su sitio está guardado, y así una nueva no mueve las
/// que ya están. Bandas no puede haber más de nueve; con varias columnas, les tocan menos a cada una.
const fn para_las_hebras(columnas: usize) -> (usize, f32) {
    if columnas == 1 { (9, 3.9) } else { (6, 2.9) }
}
/// Lo que mide la esquina de una hebra al girar hacia su banda.
const GIRO: f32 = 1.5;
/// Hasta dónde llega: deja un poco de aire delante de la banda.
const PUNTA: f32 = 0.35;

const ARRIBA: f32 = 0.9;
const ENTRE_BANDAS: f32 = 1.2;
const ENTRE_COLUMNAS: f32 = 0.4;
pub const TITULO: f32 = 2.3;
const DENTRO: f32 = 0.6;
const ENTRE_FICHAS: f32 = 0.55;
/// Lo mínimo para leer una tarea en dos líneas sin cansarse.
const FICHA: f32 = 14.;
const COLUMNAS: usize = 4;
const ALTO: f32 = 6.7;
const ALTO_JUSTO: f32 = 3.9;
const ALTO_SUELTO: f32 = 4.8;
/// Más ancha que esto, la ficha de uno solo se lee mal. Y más estrecha que lo otro, su tarea no cabe en una línea.
const ANCHO_SUELTO: f32 = 46.;
const JUSTO_SUELTO: f32 = 24.;

/// Lo más ancho que llega a ser todo. Con los sueltos, lo mismo que lo hablado: quien manda queda donde empieza el chat.
pub fn a_lo_sumo(bandas: &[Banda]) -> f32 {
    if bandas.iter().any(|banda| matches!(banda.que, Que::De(_) | Que::LoDemas)) { 88. } else { 55.4 }
}

impl Plano {
    /// La manera en la que ocupan menos alto, que es la que deja ver más a la vez.
    pub fn mejor_forma(bandas: &[Banda], ancho: f32, letra: f32) -> Forma {
        let de_ancho = 2. * DENTRO + para_las_hebras(2).1 + FICHA + ENTRE_COLUMNAS;
        let caben = ((ancho / letra - 2. * LADO + ENTRE_COLUMNAS) / de_ancho) as usize;
        if caben < 2 || bandas.iter().any(|banda| banda.que == Que::Suelto) {
            return Forma::ALoAncho;
        }
        let alto = |forma| Self::de(bandas, forma, ancho, letra).alto;
        let columnas = Forma::Columnas(caben.min(COLUMNAS));
        if alto(columnas) < alto(Forma::ALoAncho) { columnas } else { Forma::ALoAncho }
    }

    pub fn de(bandas: &[Banda], forma: Forma, ancho: f32, letra: f32) -> Self {
        let cuantos = bandas.iter().map(|banda| banda.quienes.len()).sum();
        let de_uno = |banda: &Banda| banda.que == Que::Suelto;
        let (columnas, donde) = match forma {
            Forma::ALoAncho => (1, vec![0; bandas.len()]),
            Forma::Columnas(columnas) => (columnas, reparte(bandas, columnas)),
        };
        let (entre, (sitios, margen)) = (ENTRE_COLUMNAS * letra, para_las_hebras(columnas));
        let cada = (ancho - 2. * LADO * letra - entre * (columnas - 1) as f32) / columnas as f32;
        let mut plano = Self { fichas: vec![Caja::default(); cuantos], apretado: cuantos > MUCHOS, ..Self::default() };
        let mut bajan = vec![(ARRIBA * letra, 0_usize); columnas];
        for (banda, columna) in bandas.iter().zip(donde) {
            let (y, puesto) = bajan[columna];
            let x = LADO * letra + columna as f32 * (cada + entre) + margen * letra;
            let sitio = Caja { x, y, ancho: cada - margen * letra, alto: 0. };
            plano.estrecho = sitio.ancho < JUSTO_SUELTO * letra;
            let marco = if de_uno(banda) {
                let alto = if plano.estrecho { ALTO } else { ALTO_SUELTO } * letra;
                let caja = Caja { ancho: sitio.ancho.min(ANCHO_SUELTO * letra), alto, ..sitio };
                plano.fichas[banda.quienes[0]] = caja;
                caja
            } else {
                plano.llena(banda, sitio, columnas > 1, letra)
            };
            plano.marcos.push(marco);
            bajan[columna] = (marco.acaba() + ENTRE_BANDAS * letra, puesto + 1);
            let entra = if de_uno(banda) { marco.alto / 2. } else { TITULO * letra / 2. };
            // La primera cuelga más a la derecha: así las de debajo pasan por fuera de ella.
            let puesto = puesto.min(sitios - 1);
            let cuelga = x - (PRIMERA + puesto as f32 * ENTRE_HEBRAS) * letra;
            let orden = (columna + 1) * sitios - 1 - puesto;
            plano.salen.push(sale((orden as f32 + 0.5) / (columnas * sitios) as f32, cuelga, letra));
            plano.hebras.push(baja(cuelga, x - PUNTA * letra, marco.y + entra, letra));
        }
        plano.alto = bajan.iter().map(|(y, _)| *y).fold(0., f32::max) + ARRIBA * letra / 2.;
        plano
    }

    /// Las fichas de una banda, en filas. El marco se ciñe a las que hay: crece hacia la derecha y luego hacia abajo.
    /// Con `de_a_uno`, una debajo de otra.
    fn llena(&mut self, banda: &Banda, sitio: Caja, de_a_uno: bool, letra: f32) -> Caja {
        let (dentro, entre) = (DENTRO * letra, ENTRE_FICHAS * letra);
        let libre = sitio.ancho - 2. * dentro;
        let caben = (((libre + entre) / (FICHA * letra + entre)) as usize).clamp(1, COLUMNAS);
        let columnas = if de_a_uno { 1 } else { caben };
        let ancho = (libre - entre * (columnas - 1) as f32) / columnas as f32;
        let alto = if self.apretado { ALTO_JUSTO } else { ALTO } * letra;
        let empieza = sitio.y + TITULO * letra;
        for (puesto, quien) in banda.quienes.iter().enumerate() {
            let (fila, columna) = (puesto / columnas, puesto % columnas);
            self.fichas[*quien] = Caja {
                x: sitio.x + dentro + columna as f32 * (ancho + entre),
                y: empieza + fila as f32 * (alto + entre),
                ancho,
                alto,
            };
        }
        let filas = banda.quienes.len().div_ceil(columnas);
        let usadas = banda.quienes.len().min(columnas) as f32;
        Caja {
            ancho: usadas * ancho + (usadas - 1.) * entre + 2. * dentro,
            alto: TITULO * letra + filas as f32 * (alto + entre) - entre + dentro,
            ..sitio
        }
    }

    /// A quién se va con una flecha. `None` es quien manda, que está encima de todos.
    pub fn vecino(&self, desde: Option<usize>, hacia: Hacia) -> Option<usize> {
        let Some(desde) = desde else {
            // Las fichas van numeradas por cuando llegaron, y no por dónde están.
            return if hacia == Hacia::Arriba { None } else { self.en_orden().first().copied() };
        };
        let mia = *self.fichas.get(desde)?;
        let las_demas = self.fichas.iter().enumerate().filter(|(ix, _)| *ix != desde);
        let lejos = |otra: &Caja| ((otra.medio() - mia.medio()).abs(), (otra.y - mia.y).abs());
        let de_lado = |lado: f32| {
            let suyas = las_demas.clone().filter(|(_, otra)| (otra.x - mia.x) * lado > 1.);
            // Primero la columna de al lado, y en ella la que quede enfrente.
            let cuesta = |otra: &Caja| lejos(otra).0 * 100. + lejos(otra).1;
            suyas.min_by(|a, b| cuesta(a.1).total_cmp(&cuesta(b.1))).map(|(ix, _)| ix).or(Some(desde))
        };
        let de_arriba_abajo = |lado: f32| {
            let suyas = las_demas.clone().filter(|(_, otra)| (otra.y - mia.y) * lado > 1.);
            // La más cercana, sin salirse de la columna si no hace falta.
            let cuesta = |otra: &Caja| lejos(otra).1 + 0.55 * lejos(otra).0;
            suyas.min_by(|a, b| cuesta(a.1).total_cmp(&cuesta(b.1))).map(|(ix, _)| ix)
        };
        match hacia {
            Hacia::Izquierda => de_lado(-1.),
            Hacia::Derecha => de_lado(1.),
            Hacia::Arriba => de_arriba_abajo(-1.),
            Hacia::Abajo => de_arriba_abajo(1.).or(Some(desde)),
        }
    }

    /// La ficha que no se puede mover al recolocar: la que se mira, si está a la vista, o la primera que se ve entera.
    pub fn ancla(&self, se_mira: Option<usize>, corrido: f32, alto: f32) -> Option<usize> {
        let se_ve = |ix: &usize| {
            let ficha = self.fichas[*ix];
            ficha.y >= corrido - 1. && ficha.acaba() <= corrido + alto + 1.
        };
        se_mira.filter(|ix| *ix < self.fichas.len()).filter(se_ve).or_else(|| self.en_orden().into_iter().find(se_ve))
    }

    /// Como se leen: de arriba abajo y de izquierda a derecha.
    fn en_orden(&self) -> Vec<usize> {
        let mut todas: Vec<usize> = (0..self.fichas.len()).collect();
        todas.sort_by(|a, b| {
            let (a, b) = (self.fichas[*a], self.fichas[*b]);
            a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
        });
        todas
    }
}

/// En qué columna va cada banda: al llegar su primer agente se pone en la que lleva menos, y ahí se queda. Se cuenta por
/// orden de llegada: que venga otro después no cambia lo que ya se había decidido.
fn reparte(bandas: &[Banda], columnas: usize) -> Vec<usize> {
    const DE_TITULO: f32 = 0.6;
    let cuantos = bandas.iter().map(|banda| banda.quienes.len()).sum();
    let mut donde: Vec<Option<usize>> = vec![None; bandas.len()];
    let mut llevan = vec![0_f32; columnas];
    for quien in 0..cuantos {
        let Some(banda) = bandas.iter().position(|banda| banda.quienes.contains(&quien)) else { continue };
        let columna = *donde[banda].get_or_insert_with(|| {
            // De las que llevan lo mismo, la primera.
            let menos = (0..columnas).fold(0, |menos, otra| if llevan[otra] < llevan[menos] { otra } else { menos });
            llevan[menos] += DE_TITULO;
            menos
        });
        llevan[columna] += 1.;
    }
    donde.into_iter().map(Option::unwrap_or_default).collect()
}

/// De debajo del logo hasta su columna. `parte` dice en qué orden va a colgar, de izquierda a derecha, y en ese mismo salen.
/// Gira antes la que va más lejos hacia su lado: así ninguna pasa por encima de otra.
fn sale(parte: f32, cuelga: f32, letra: f32) -> Vec<Point<f32>> {
    let x = (LADO + LOGO / 2. + (parte - 0.5) * LOGO * 0.72) * letra;
    let (arriba, abajo) = ((LADO + LOGO) * letra, QUIEN_MANDA * letra);
    let espera = if cuelga < x { parte } else { 1. - parte };
    let gira = (DE_LADO.0 + (DE_LADO.1 - DE_LADO.0) * espera) * letra;
    vec![point(x, arriba), point(x, gira), point(cuelga, gira), point(cuelga, abajo)]
}

/// Una hebra que baja, gira y llega a su punta. No va recta del todo: es un hilo, no un cable.
fn baja(x: f32, hasta: f32, y: f32, letra: f32) -> Vec<Point<f32>> {
    let gira = (y - 2. * GIRO * letra).max(0.);
    let trozo = 7. * letra;
    let mut puntos = vec![point(x, 0.)];
    let ondas = (gira / trozo).floor().max(0.) as usize;
    puntos.extend((1..=ondas).map(|n| {
        let lado = if n % 2 == 0 { 1. } else { -1. };
        point(x + lado * 0.07 * letra, n as f32 * trozo)
    }));
    if gira - ondas as f32 * trozo > letra {
        puntos.push(point(x, gira));
    }
    puntos.extend([point(x, y), point(hasta, y)]);
    puntos
}

/// Hasta dónde se corre la lista para que no se mueva lo que se lee, si eso ha bajado tanto. Arriba del todo no se corre
/// por un título que sale: lo dejaría escondido.
pub fn corre_con(corrido: f32, baja: f32, letra: f32) -> f32 {
    let solo_un_titulo = corrido < 1. && baja <= TITULO * letra + 1.;
    if solo_un_titulo { 0. } else { (corrido + baja).max(0.) }
}

#[cfg(test)]
mod pruebas {
    use super::Uno::{Agente, Orden};
    use super::*;
    use crate::esquema::clases::Clase::*;

    const LETRA: f32 = 15.;

    fn varios(cuantos: usize) -> Vec<Uno> {
        // Desordenados, como llegan de verdad.
        let clases = [Some(Investigar), Some(Programar), None, Some(Investigar), Some(Revisar), Some(Probar), Some(Programar)];
        (0..cuantos).map(|n| if n % 11 == 10 { Orden } else { Agente(clases[n * 5 % 7]) }).collect()
    }

    fn plano(unos: &[Uno], ancho: f32) -> Plano {
        Plano::de(&bandas(unos), Forma::ALoAncho, ancho, LETRA)
    }

    /// Un ancho y las maneras de repartirlo que se pueden dar en él.
    const HUECOS: [(f32, &[Forma]); 5] = [
        (300., &[Forma::ALoAncho]),
        (420., &[Forma::ALoAncho]),
        (657., &[Forma::ALoAncho, Forma::Columnas(2)]),
        (940., &[Forma::ALoAncho, Forma::Columnas(3)]),
        (1_500., &[Forma::ALoAncho, Forma::Columnas(4)]),
    ];

    fn maneras() -> impl Iterator<Item = (f32, Forma)> {
        HUECOS.into_iter().flat_map(|(ancho, formas)| formas.iter().map(move |forma| (ancho, *forma)))
    }

    #[test]
    fn se_reparten_de_la_manera_que_deja_ver_mas() {
        let elige = |unos: &[Uno], ancho| Plano::mejor_forma(&bandas(unos), ancho, LETRA);
        let todos_a_una = [Agente(Some(Investigar)); 10];
        assert_eq!(elige(&todos_a_una, 657.), Forma::ALoAncho);
        let cada_uno = [Investigar, Planear, Programar, Probar, Revisar, Escribir].map(|clase| Agente(Some(clase)));
        assert_eq!(elige(&cada_uno, 657.), Forma::Columnas(2));
        assert_eq!(elige(&cada_uno, 1_000.), Forma::Columnas(3));
        // Donde no caben dos columnas, y con los sueltos, no hay nada que elegir.
        assert_eq!(elige(&cada_uno, 420.), Forma::ALoAncho);
        assert_eq!(elige(&cada_uno[..3], 1_000.), Forma::ALoAncho);
    }

    #[test]
    fn con_tres_o_menos_cada_uno_va_suelto() {
        let salen = bandas(&[Agente(Some(Investigar)), Orden, Agente(Some(Investigar)), Agente(None)]);
        let que: Vec<Que> = salen.iter().map(|banda| banda.que).collect();
        assert_eq!(que, [Que::Suelto, Que::DeFondo, Que::Suelto, Que::Suelto]);
        assert!(bandas(&[]).is_empty());
    }

    #[test]
    fn la_lista_corre_con_lo_que_se_lee_y_arriba_del_todo_no_esconde_el_titulo() {
        // Al llegar el cuarto salen las categorías, y todos bajan lo que ocupa un título.
        let baja = plano(&[Agente(None); 4], 420.).fichas[0].y - plano(&[Agente(None); 3], 420.).fichas[0].y;
        assert_eq!(baja, TITULO * LETRA);
        assert_eq!(corre_con(0., baja, LETRA), 0.);
        assert_eq!(corre_con(200., baja, LETRA), 200. + baja);
        // Si lo que se mira baja una ficha entera, sí se va con ello.
        assert_eq!(corre_con(0., 108., LETRA), 108.);
        assert_eq!(corre_con(50., -90., LETRA), 0.);
    }

    #[test]
    fn donde_no_cabe_en_una_linea_la_ficha_de_un_suelto_es_mas_alta() {
        let alto = |ancho| plano(&[Agente(None); 2], ancho).fichas[0].alto;
        assert!(alto(300.) > alto(657.));
        assert_eq!(alto(657.), alto(1_200.));
    }

    #[test]
    fn con_mas_van_por_categorias_en_el_orden_en_que_llegan() {
        let salen = bandas(&[
            Agente(Some(Programar)),
            Agente(None),
            Agente(Some(Investigar)),
            Agente(Some(Programar)),
            Orden,
            Agente(None),
        ]);
        let van: Vec<(Que, &[usize])> = salen.iter().map(|banda| (banda.que, banda.quienes.as_slice())).collect();
        assert_eq!(
            van,
            [
                (Que::De(Programar), &[0, 3][..]),
                (Que::LoDemas, &[1, 5]),
                (Que::De(Investigar), &[2]),
                (Que::DeFondo, &[4]),
            ]
        );
    }

    #[test]
    fn al_llegar_otro_los_que_estaban_siguen_en_su_sitio_dentro_de_su_banda() {
        for (ancho, forma) in maneras() {
            let plano = |unos: &[Uno]| Plano::de(&bandas(unos), forma, ancho, LETRA);
            // De 4 en adelante: antes no hay bandas. Y sin pasar de donde las fichas se aprietan.
            for cuantos in 5..12 {
                let (antes, luego) = (varios(cuantos), varios(cuantos + 1));
                let (b_antes, b_luego) = (bandas(&antes), bandas(&luego));
                let (p_antes, p_luego) = (plano(&antes), plano(&luego));
                let crece = b_luego.iter().position(|banda| banda.quienes.contains(&cuantos)).unwrap();
                for (n, banda) in b_antes.iter().enumerate() {
                    assert_eq!(banda.que, b_luego[n].que);
                    assert_eq!(p_antes.salen[n], p_luego.salen[n], "la hebra cuelga de donde colgaba");
                    assert_eq!(p_antes.marcos[n].x, p_luego.marcos[n].x, "sigue en su columna");
                    let dentro = |plano: &Plano, quien: usize| {
                        let (ficha, marco) = (plano.fichas[quien], plano.marcos[n]);
                        (ficha.x, (ficha.y - marco.y).round(), ficha.ancho, ficha.alto)
                    };
                    banda.quienes.iter().for_each(|quien| assert_eq!(dentro(&p_antes, *quien), dentro(&p_luego, *quien)));
                    // Las de encima de la que crece, y las de otras columnas, ni se enteran.
                    let debajo = p_luego.marcos[crece].x == p_luego.marcos[n].x && n > crece;
                    assert!(debajo || n == crece || p_antes.marcos[n] == p_luego.marcos[n], "{forma:?} {cuantos}: {n}");
                }
            }
        }
    }

    #[test]
    fn treinta_caben_en_cualquier_ancho_sin_pisarse() {
        for (ancho, forma) in maneras() {
            for cuantos in [4, 9, 30, 80] {
                let bandas = bandas(&varios(cuantos));
                let plano = Plano::de(&bandas, forma, ancho, LETRA);
                for (n, banda) in bandas.iter().enumerate() {
                    let marco = plano.marcos[n];
                    assert!(marco.x + marco.ancho <= ancho && marco.acaba() <= plano.alto, "{ancho} {cuantos}");
                    for quien in &banda.quienes {
                        let ficha = plano.fichas[*quien];
                        assert!(ficha.x >= marco.x && ficha.x + ficha.ancho <= marco.x + marco.ancho + 0.1, "{ancho} {cuantos}");
                        assert!(ficha.y >= marco.y && ficha.acaba() <= marco.acaba() + 0.1);
                        assert!(ficha.ancho > 13. * LETRA || ancho < 420., "{ancho}: {}", ficha.ancho);
                    }
                }
                let pisa = |a: Caja, b: Caja| {
                    a.x < b.x + b.ancho && b.x < a.x + a.ancho && a.y < b.acaba() && b.y < a.acaba()
                };
                for (n, una) in plano.fichas.iter().enumerate() {
                    assert!(plano.fichas[n + 1..].iter().all(|otra| !pisa(*una, *otra)));
                }
                for (n, una) in plano.marcos.iter().enumerate() {
                    assert!(plano.marcos[n + 1..].iter().all(|otra| !pisa(*una, *otra)));
                }
            }
        }
    }

    /// Si dos tramos rectos se cortan. Al redondear las esquinas, las curvas van por dentro de ellos.
    fn se_cruzan(una: &[Point<f32>], otra: &[Point<f32>]) -> bool {
        let lado = |a: Point<f32>, b: Point<f32>, c: Point<f32>| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        una.windows(2).any(|a| {
            otra.windows(2).any(|b| {
                lado(a[0], a[1], b[0]) * lado(a[0], a[1], b[1]) < 0. && lado(b[0], b[1], a[0]) * lado(b[0], b[1], a[1]) < 0.
            })
        })
    }

    #[test]
    fn las_hebras_no_se_cruzan_y_acaban_delante_de_su_banda() {
        for (ancho, forma) in maneras() {
            for cuantos in [4, 9, 30] {
                let plano = Plano::de(&bandas(&varios(cuantos)), forma, ancho, LETRA);
                for (n, hebra) in plano.hebras.iter().enumerate() {
                    let (marco, punta) = (plano.marcos[n], hebra[hebra.len() - 1]);
                    assert!(punta.x < marco.x && punta.y > marco.y && hebra[0].x > 0.);
                    // Sigue justo donde la deja la de arriba.
                    let deja = plano.salen[n][plano.salen[n].len() - 1];
                    assert_eq!((deja.x, deja.y, hebra[0].y), (hebra[0].x, QUIEN_MANDA * LETRA, 0.));
                    for otra in n + 1..plano.hebras.len() {
                        assert!(!se_cruzan(hebra, &plano.hebras[otra]), "{forma:?} {cuantos}: {n} y {otra}");
                        assert!(!se_cruzan(&plano.salen[n], &plano.salen[otra]), "{forma:?} {cuantos}: {n} y {otra}, arriba");
                    }
                    // Ni pasan por encima de ninguna banda.
                    let pisa = |marco: &Caja| {
                        hebra.windows(2).any(|t| {
                            let (de, a) = (t[0].x.min(t[1].x), t[0].x.max(t[1].x));
                            a > marco.x && de < marco.x + marco.ancho && t[1].y > marco.y && t[0].y < marco.acaba()
                        })
                    };
                    assert!(!plano.marcos.iter().any(pisa), "{forma:?} {cuantos}: {n}");
                }
            }
        }
    }

    #[test]
    fn lo_que_se_esta_leyendo_no_se_mueve_al_llegar_otro() {
        let plano = plano(&varios(30), 420.);
        let orden = plano.en_orden();
        // Arriba del todo manda la primera, que no se mueve nunca.
        assert_eq!(plano.ancla(None, 0., 500.), Some(orden[0]));
        // Corrido hasta la mitad, la que se mira si está a la vista; si no, la primera entera.
        let corrido = plano.fichas[orden[12]].y - 30.;
        assert_eq!(plano.ancla(Some(orden[13]), corrido, 500.), Some(orden[13]));
        assert_eq!(plano.ancla(Some(orden[2]), corrido, 500.), Some(orden[12]));
        assert_eq!(Plano::default().ancla(Some(3), 0., 500.), None);
    }

    #[test]
    fn con_las_flechas_se_va_al_de_al_lado() {
        // Dos columnas: Investigar con 0, 1 y 2, y Programar con 3.
        let unos = [Agente(Some(Investigar)), Agente(Some(Investigar)), Agente(Some(Investigar)), Agente(Some(Programar))];
        let plano = plano(&unos, 620.);
        assert_eq!(plano.fichas[0].y, plano.fichas[1].y);
        for (desde, hacia, a) in [
            (None, Hacia::Abajo, Some(0)),
            (None, Hacia::Arriba, None),
            (Some(0), Hacia::Derecha, Some(1)),
            (Some(1), Hacia::Derecha, Some(1)),
            (Some(1), Hacia::Izquierda, Some(0)),
            (Some(0), Hacia::Abajo, Some(2)),
            (Some(2), Hacia::Abajo, Some(3)),
            (Some(3), Hacia::Abajo, Some(3)),
            (Some(3), Hacia::Arriba, Some(2)),
            (Some(1), Hacia::Arriba, None),
        ] {
            assert_eq!(plano.vecino(desde, hacia), a, "{desde:?} {hacia:?}");
        }
        // En columnas: Investigar a la izquierda con 0 y 1, Programar a la derecha con 2 y debajo Probar con 3.
        let unos = [Investigar, Investigar, Programar, Probar].map(|clase| Agente(Some(clase)));
        let plano = Plano::de(&bandas(&unos), Forma::Columnas(2), 657., LETRA);
        for (desde, hacia, a) in [
            (0, Hacia::Abajo, Some(1)),
            (0, Hacia::Derecha, Some(2)),
            (2, Hacia::Abajo, Some(3)),
            (3, Hacia::Izquierda, Some(1)),
            (3, Hacia::Arriba, Some(2)),
            (2, Hacia::Arriba, None),
        ] {
            assert_eq!(plano.vecino(Some(desde), hacia), a, "{desde:?} {hacia:?}, en columnas");
        }
    }
}
