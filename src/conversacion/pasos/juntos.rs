// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que hace la IA entre una frase y la siguiente es un solo renglón: «Ha leído un archivo y ejecutado 3 comandos».
//! Mientras está en ello dice lo que hace ahora. Se abre y salen los pasos de uno en uno; así, lo hablado se lee
//! seguido y el detalle está a un toque.

use crate::charla::{Paso, Pieza};
use crate::idioma::t;
use crate::motor::ACABA_DE_FONDO;
use crate::motor::herramienta::{Cambio, Clase, cambios, describe};
use crate::motor::texto;
use crate::piezas::{con_mayuscula, seguido};

use crate::imagenes::es_imagen;

/// Unos pasos que van juntos: del primero al último, los dos incluidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tanda {
    pub primero: usize,
    pub ultimo: usize,
    /// Cuántas herramientas ha usado, y cuántas cosas de fondo han acabado. Sin ninguna, solo ha pensado.
    pub pasos: usize,
    pub avisos: usize,
}

impl Tanda {
    /// Solo ha pensado: mientras lo hace se dice, y después no deja nada.
    pub fn solo_piensa(&self) -> bool {
        self.pasos == 0 && self.avisos == 0
    }
}

/// Las tandas de lo que se ve, puestas al día solo cuando hay algo nuevo.
#[derive(Default)]
pub struct Tandas {
    /// De quién son (de un agente o de lo hablado), cuántas piezas había y cómo se llamaba la última.
    de: Option<(Option<String>, usize, String)>,
    todas: Vec<Tanda>,
}

impl Tandas {
    pub fn al_dia(&mut self, quien: Option<&str>, piezas: &[Pieza]) {
        let ultima = match piezas.last() {
            Some(Pieza::Paso(paso)) => paso.nombre.as_str(),
            _ => "",
        };
        let igual = self.de.as_ref().is_some_and(|(de, cuantas, nombre)| {
            de.as_deref() == quien && *cuantas == piezas.len() && nombre == ultima
        });
        if !igual {
            self.de = Some((quien.map(Into::into), piezas.len(), ultima.into()));
            self.todas = tandas(piezas);
        }
    }

    /// Desde qué pieza van las dos últimas: solo esas pueden cambiar al llegar algo.
    pub fn de_las_ultimas(&self) -> Option<usize> {
        self.todas.iter().rev().take(2).next_back().map(|tanda| tanda.primero)
    }

    /// En la que va esa pieza, si va en una.
    pub fn la_de(&self, ix: usize) -> Option<Tanda> {
        let cual = self.todas.partition_point(|tanda| tanda.ultimo < ix);
        self.todas.get(cual).copied().filter(|tanda| tanda.primero <= ix)
    }
}

/// Lo que se le pregunta a la persona y el plan que se le enseña son parte de lo hablado: no se esconden.
fn va_aparte(paso: &Paso) -> bool {
    matches!(paso.nombre.as_str(), "AskUserQuestion" | "ExitPlanMode")
}

fn tandas(piezas: &[Pieza]) -> Vec<Tanda> {
    let mut salen = vec![];
    let mut va: Option<Tanda> = None;
    for (ix, pieza) in piezas.iter().enumerate() {
        let (pasos, avisos) = match pieza {
            Pieza::Pensado { .. } => (0, 0),
            Pieza::Paso(paso) if !va_aparte(paso) => (1, 0),
            // Que algo de fondo ha ido bien no interrumpe lo que se lee. Si ha fallado, sí.
            Pieza::Aviso(aviso) if aviso.starts_with(ACABA_DE_FONDO) => (0, 1),
            _ => {
                salen.extend(va.take());
                continue;
            }
        };
        let tanda = va.get_or_insert(Tanda { primero: ix, ultimo: ix, pasos: 0, avisos: 0 });
        (tanda.ultimo, tanda.pasos, tanda.avisos) = (ix, tanda.pasos + pasos, tanda.avisos + avisos);
    }
    salen.extend(va);
    salen
}

/// El renglón de una tanda.
#[derive(Debug, Default, PartialEq)]
pub struct Dicho {
    pub dicho: String,
    /// Las líneas que pone y las que quita.
    pub cuenta: (usize, usize),
    pub mal: usize,
}

pub fn los_pasos(tanda: Tanda, piezas: &[Pieza]) -> impl DoubleEndedIterator<Item = &Paso> {
    piezas[tanda.primero..=tanda.ultimo].iter().filter_map(|pieza| match pieza {
        Pieza::Paso(paso) => Some(paso),
        _ => None,
    })
}

/// Lo que ha hecho, en el orden en el que empezó cada cosa.
pub fn dicho(tanda: Tanda, piezas: &[Pieza]) -> Dicho {
    #[derive(PartialEq, Clone, Copy)]
    enum Cosa {
        Lee,
        Mira,
        Busca,
        Ejecuta,
        Edita,
        Internet,
        Abre,
        Encarga,
        Usa,
    }
    let (mut cosas, mut sale): (Vec<(Cosa, Vec<String>)>, Dicho) = (vec![], Dicho::default());
    for (ix, paso) in los_pasos(tanda, piezas).enumerate() {
        let que = describe(&paso.nombre, &paso.entrada);
        sale.mal += usize::from(paso.resultado.as_ref().is_some_and(|fin| fin.error && !fin.es_un_no()));
        // El mismo archivo leído a trozos es un archivo; de lo demás cuenta cada vez.
        let (cosa, cual) = match que.clase {
            Clase::Orden => (Cosa::Ejecuta, ix.to_string()),
            Clase::Edicion => {
                let suyos = cambios(&paso.nombre, &paso.entrada);
                let suma = suyos.iter().map(Cambio::cuenta).fold(sale.cuenta, |a, b| (a.0 + b.0, a.1 + b.1));
                sale.cuenta = suma;
                (Cosa::Edita, que.objeto)
            }
            Clase::Lectura if es_imagen(texto(&paso.entrada, "file_path")) => (Cosa::Mira, que.objeto),
            Clase::Lectura => (Cosa::Lee, que.objeto),
            Clase::Busqueda => (Cosa::Busca, ix.to_string()),
            Clase::Web if paso.nombre == "WebSearch" => (Cosa::Internet, ix.to_string()),
            Clase::Web => (Cosa::Abre, que.objeto),
            Clase::Encargo => (Cosa::Encarga, ix.to_string()),
            // Prepararse no es hacer nada que haya que contar.
            _ if paso.nombre == "ToolSearch" => continue,
            _ => (Cosa::Usa, ix.to_string()),
        };
        match cosas.iter_mut().find(|(otra, _)| *otra == cosa) {
            Some((_, suyas)) if suyas.contains(&cual) => {}
            Some((_, suyas)) => suyas.push(cual),
            None => cosas.push((cosa, vec![cual])),
        }
    }
    let frase = |(cosa, suyas): &(Cosa, Vec<String>)| {
        let cuantos = |verbo: &str, uno: &str, varios: &str| match suyas.len() {
            1 => format!("{verbo} {uno}"),
            n => format!("{verbo} {n} {varios}"),
        };
        match cosa {
            Cosa::Lee => cuantos(t!("leído"), t!("un archivo"), t!("archivos")),
            Cosa::Mira => cuantos(t!("mirado"), t!("una imagen"), t!("imágenes")),
            Cosa::Busca => cuantos(t!("buscado"), t!("en los archivos"), t!("veces en los archivos")),
            Cosa::Ejecuta => cuantos(t!("ejecutado"), t!("un comando"), t!("comandos")),
            // De uno solo se dice cuál: es lo que más interesa.
            Cosa::Edita => cuantos(t!("editado"), &suyas[0], t!("archivos")),
            Cosa::Internet => cuantos(t!("buscado"), t!("en internet"), t!("veces en internet")),
            Cosa::Abre => cuantos(t!("abierto"), t!("una página"), t!("páginas")),
            Cosa::Encarga => cuantos(t!("encargado"), t!("una tarea"), t!("tareas")),
            Cosa::Usa => cuantos(t!("usado"), t!("una herramienta"), t!("herramientas")),
        }
    };
    sale.dicho = match (cosas.is_empty(), tanda.avisos) {
        (false, _) => con_mayuscula(&t!("Ha {}", seguido(cosas.iter().map(frase).collect()))),
        (true, 0) if tanda.pasos == 0 => t!("Lo ha pensado").into(),
        (true, 0) => t!("Ha preparado sus herramientas").into(),
        (true, _) => t!("Ha acabado lo que hacía de fondo").into(),
    };
    sale
}

/// Lo que está haciendo en este momento. Si no usa nada, es que piensa.
pub fn ahora(tanda: Tanda, piezas: &[Pieza]) -> String {
    let sin_acabar: Vec<&Paso> = los_pasos(tanda, piezas).filter(|paso| paso.resultado.is_none()).collect();
    let Some(ultimo) = sin_acabar.last() else { return t!("Pensando").into() };
    let clase = |paso: &Paso| describe(&paso.nombre, &paso.entrada).clase;
    let suya = clase(ultimo);
    let cuantos = sin_acabar.iter().filter(|paso| clase(paso) == suya).count();
    let dice = |verbo: &str, uno: &str, varios: &str| {
        if cuantos == 1 { format!("{verbo} {uno}") } else { format!("{verbo} {cuantos} {varios}") }
    };
    match suya {
        Clase::Orden => dice(t!("Ejecutando"), t!("un comando"), t!("comandos")),
        Clase::Edicion => dice(t!("Editando"), &describe(&ultimo.nombre, &ultimo.entrada).objeto, t!("archivos")),
        Clase::Lectura if es_imagen(texto(&ultimo.entrada, "file_path")) => dice(t!("Mirando"), t!("una imagen"), t!("imágenes")),
        Clase::Lectura => dice(t!("Leyendo"), t!("un archivo"), t!("archivos")),
        Clase::Busqueda => t!("Buscando en los archivos").into(),
        Clase::Web if ultimo.nombre == "WebSearch" => t!("Buscando en internet").into(),
        Clase::Web => dice(t!("Abriendo"), t!("una página"), t!("páginas")),
        Clase::Encargo => dice(t!("Repartiendo"), t!("una tarea"), t!("tareas")),
        _ if ultimo.nombre == "ToolSearch" => t!("Preparando sus herramientas").into(),
        _ => dice(t!("Usando"), t!("una herramienta"), t!("herramientas")),
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::{Value, json};

    use super::*;
    use crate::charla::Fin;

    fn paso(nombre: &str, entrada: Value) -> Pieza {
        Pieza::Paso(Paso { id: nombre.into(), nombre: nombre.into(), entrada, resultado: None, ayudante: vec![] })
    }

    fn lee(ruta: &str) -> Pieza {
        paso("Read", json!({"file_path": ruta}))
    }

    fn orden(que: &str) -> Pieza {
        paso("Bash", json!({"command": que}))
    }

    fn cambia(ruta: &str) -> Pieza {
        paso("Edit", json!({"file_path": ruta, "old_string": "a", "new_string": "b\nc"}))
    }

    fn piensa() -> Pieza {
        Pieza::Pensado { texto: String::new(), acabado: true }
    }

    fn dice() -> Pieza {
        Pieza::Respuesta { texto: "Voy".into(), acabada: true, cuando: None }
    }

    fn con_fin(mut pieza: Pieza, error: bool) -> Pieza {
        if let Pieza::Paso(paso) = &mut pieza {
            paso.resultado = Some(Fin { texto: "Exit code 1".into(), error });
        }
        pieza
    }

    fn ve(piezas: &[Pieza]) -> Vec<(usize, usize)> {
        tandas(piezas).iter().map(|tanda| (tanda.primero, tanda.ultimo)).collect()
    }

    #[test]
    fn todo_lo_que_hace_entre_dos_frases_va_junto() {
        assert_eq!(ve(&[piensa(), lee("a.rs"), piensa(), orden("x"), cambia("b.rs"), piensa(), dice()]), [(0, 5)]);
        assert_eq!(ve(&[lee("a.rs"), dice(), lee("b.rs")]), [(0, 0), (2, 2)]);
        assert_eq!(ve(&[dice(), orden("a"), lee("pan.png"), dice(), dice()]), [(1, 2)]);
    }

    #[test]
    fn lo_que_le_pregunta_a_la_persona_no_se_esconde() {
        let pregunta = || paso("AskUserQuestion", json!({"questions": []}));
        assert_eq!(ve(&[lee("a"), pregunta(), lee("b")]), [(0, 0), (2, 2)]);
        assert_eq!(ve(&[paso("ExitPlanMode", json!({}))]), []);
    }

    #[test]
    fn lo_de_fondo_que_acaba_bien_no_interrumpe_y_lo_que_falla_si() {
        let bien = || Pieza::Aviso(format!("{ACABA_DE_FONDO}: compilar"));
        let mal = Pieza::Aviso("Ha fallado lo que hacía de fondo: compilar".into());
        assert_eq!(ve(&[lee("a"), bien(), lee("b"), mal, lee("c")]), [(0, 2), (4, 4)]);
        let solo = [bien()];
        assert_eq!(dicho(tandas(&solo)[0], &solo).dicho, "Ha acabado lo que hacía de fondo");
    }

    #[test]
    fn si_solo_ha_pensado_se_sabe() {
        let piezas = [dice(), piensa(), piensa(), dice()];
        assert!(tandas(&piezas)[0].solo_piensa());
        assert!(!tandas(&[piensa(), lee("a")])[0].solo_piensa());
    }

    #[test]
    fn el_renglon_dice_lo_que_ha_hecho_en_su_orden() {
        let de = |piezas: &[Pieza]| dicho(tandas(piezas)[0], piezas).dicho;
        assert_eq!(de(&[lee("x/a.rs"), lee("b.rs"), lee("x/a.rs")]), "Ha leído 2 archivos");
        assert_eq!(
            de(&[lee("a.rs"), orden("uno"), orden("uno"), orden("dos"), cambia("x/tema.rs"), cambia("x/tema.rs")]),
            "Ha leído un archivo, ejecutado 3 comandos y editado tema.rs"
        );
        assert_eq!(
            de(&[paso("WebSearch", json!({"query": "pan"})), paso("WebFetch", json!({"url": "https://a.es"})), paso("WebFetch", json!({"url": "https://b.es"}))]),
            "Ha buscado en internet y abierto 2 páginas"
        );
        assert_eq!(de(&[paso("ToolSearch", json!({})), lee("pan.png")]), "Ha mirado una imagen");
        assert_eq!(de(&[paso("ToolSearch", json!({}))]), "Ha preparado sus herramientas");
        assert_eq!(de(&[paso("Agent", json!({})), paso("Agent", json!({}))]), "Ha encargado 2 tareas");
    }

    #[test]
    fn cuenta_las_lineas_y_lo_que_ha_salido_mal() {
        let piezas = [cambia("a.rs"), cambia("b.rs"), con_fin(orden("x"), true), con_fin(orden("y"), false)];
        let sale = dicho(tandas(&piezas)[0], &piezas);
        assert_eq!((sale.cuenta, sale.mal), ((4, 2), 1));
    }

    #[test]
    fn mientras_trabaja_dice_lo_de_ahora() {
        let de = |piezas: &[Pieza]| ahora(tandas(piezas)[0], piezas);
        assert_eq!(de(&[con_fin(lee("a"), false), orden("x")]), "Ejecutando un comando");
        assert_eq!(de(&[lee("a"), orden("x"), orden("y")]), "Ejecutando 2 comandos");
        assert_eq!(de(&[cambia("x/tema.rs")]), "Editando tema.rs");
        assert_eq!(de(&[con_fin(orden("x"), false), piensa()]), "Pensando");
    }

    #[test]
    fn se_sabe_en_cual_va_cada_una_y_se_pone_al_dia_sola() {
        let mut todas = Tandas::default();
        let mut piezas = vec![dice(), lee("a"), lee("b"), dice()];
        todas.al_dia(None, &piezas);
        assert_eq!([0, 1, 2, 3].map(|ix| todas.la_de(ix).map(|tanda| tanda.primero)), [None, Some(1), Some(1), None]);
        piezas.extend([lee("c"), lee("d")]);
        todas.al_dia(None, &piezas);
        assert_eq!(todas.la_de(5).map(|tanda| (tanda.primero, tanda.ultimo)), Some((4, 5)));
        // Lo de un agente es otra lista, aunque tenga las mismas piezas.
        todas.al_dia(Some("a"), &[dice(), dice(), dice(), dice(), dice(), dice()]);
        assert_eq!(todas.la_de(5), None);
    }
}
