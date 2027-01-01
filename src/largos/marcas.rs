// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que la IA escribe para Lup y no para la persona: va entre dos marcas, y de lo que se lee se aparta. Llega a trozos,
//! y una marca puede venir partida.

use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marca {
    /// Lo que hace falta para seguir con el contexto limpio.
    Nota,
    /// Algo que propone recordar de este proyecto.
    Recuerda,
}

impl Marca {
    const TODAS: [Self; 2] = [Self::Nota, Self::Recuerda];

    pub fn abre(self) -> &'static str {
        match self {
            Self::Nota => "<lup-nota>",
            Self::Recuerda => "<lup-recuerda>",
        }
    }

    pub fn cierra(self) -> &'static str {
        match self {
            Self::Nota => "</lup-nota>",
            Self::Recuerda => "</lup-recuerda>",
        }
    }
}

/// Separa lo uno de lo otro según va llegando.
#[derive(Debug, Default)]
pub struct Colador {
    /// Lo último que ha llegado, si puede ser el principio de una marca.
    espera: String,
    dentro: Option<(Marca, String)>,
    apartado: Vec<(Marca, String)>,
}

/// Cuántos bytes del final pueden ser el principio de eso.
fn a_medias(texto: &str, marca: &str) -> usize {
    (1..marca.len()).rev().find(|cuantos| texto.ends_with(&marca[..*cuantos])).unwrap_or(0)
}

impl Colador {
    /// Lo que se puede enseñar de ese trozo.
    pub fn pasa<'a>(&mut self, trozo: &'a str) -> Cow<'a, str> {
        // Casi siempre no hay nada que mirar.
        if self.espera.is_empty() && self.dentro.is_none() && !trozo.contains('<') {
            return Cow::Borrowed(trozo);
        }
        let mut queda = std::mem::take(&mut self.espera) + trozo;
        let mut se_ve = String::new();
        loop {
            if let Some((marca, dicho)) = &mut self.dentro {
                let Some(fin) = queda.find(marca.cierra()) else {
                    self.espera = queda.split_off(queda.len() - a_medias(&queda, marca.cierra()));
                    dicho.push_str(&queda);
                    return Cow::Owned(se_ve);
                };
                dicho.push_str(&queda[..fin]);
                queda.drain(..fin + marca.cierra().len());
                self.apartado.extend(self.dentro.take());
                continue;
            }
            let primera = Marca::TODAS.into_iter().filter_map(|marca| Some((queda.find(marca.abre())?, marca))).min_by_key(|(en, _)| *en);
            let Some((en, marca)) = primera else {
                let espera = Marca::TODAS.into_iter().map(|marca| a_medias(&queda, marca.abre())).max().unwrap_or(0);
                self.espera = queda.split_off(queda.len() - espera);
                return Cow::Owned(se_ve + &queda);
            };
            se_ve.push_str(&queda[..en]);
            queda.drain(..en + marca.abre().len());
            self.dentro = Some((marca, String::new()));
        }
    }

    /// Ya no llega más: lo que parecía una marca no lo era, y una sin cerrar se queda con lo que haya.
    pub fn acaba(&mut self) -> String {
        let espera = std::mem::take(&mut self.espera);
        match self.dentro.take() {
            Some((marca, dicho)) => {
                self.apartado.push((marca, dicho));
                String::new()
            }
            None => espera,
        }
    }

    /// Lo apartado desde la última vez.
    pub fn apartado(&mut self) -> Vec<(Marca, String)> {
        std::mem::take(&mut self.apartado)
    }
}

/// Un texto entero, sin lo que era para Lup.
pub fn sin_ellas(texto: &str) -> Cow<'_, str> {
    let mut colador = Colador::default();
    match colador.pasa(texto) {
        Cow::Borrowed(igual) => Cow::Borrowed(igual),
        Cow::Owned(se_ve) => Cow::Owned(se_ve + &colador.acaba()),
    }
}

/// Lo que hay entre las marcas de la nota. Si no las ha puesto, todo lo que ha dicho.
pub fn la_nota(texto: &str) -> String {
    let mut colador = Colador::default();
    colador.pasa(texto);
    colador.acaba();
    let mut notas = colador.apartado().into_iter().filter(|(marca, _)| *marca == Marca::Nota).map(|(_, dicho)| dicho);
    notas.next_back().unwrap_or_else(|| texto.to_string()).trim().to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn a_trozos(texto: &str, de: usize) -> (String, Vec<(Marca, String)>) {
        let mut colador = Colador::default();
        let letras: Vec<char> = texto.chars().collect();
        let mut se_ve = String::new();
        for trozo in letras.chunks(de) {
            se_ve += &colador.pasa(&trozo.iter().collect::<String>());
        }
        se_ve += &colador.acaba();
        (se_ve, colador.apartado())
    }

    #[test]
    fn lo_de_lup_se_aparta_venga_como_venga() {
        let texto = "Hecho: añadí el pan.\n<lup-recuerda>El pan se cuece a 220 °C</lup-recuerda>Y <b>ya</b>.<lup-nota>uno\ndos</lup-nota>";
        for de in 1..40 {
            let (se_ve, apartado) = a_trozos(texto, de);
            assert_eq!(se_ve, "Hecho: añadí el pan.\nY <b>ya</b>.", "de {de} en {de}");
            assert_eq!(apartado, [(Marca::Recuerda, "El pan se cuece a 220 °C".into()), (Marca::Nota, "uno\ndos".into())]);
        }
        assert_eq!(sin_ellas(texto), "Hecho: añadí el pan.\nY <b>ya</b>.");
    }

    #[test]
    fn lo_que_solo_se_parece_se_ve() {
        for igual in ["a < b y c > d", "<lup", "<lup-otra>x</lup-otra>", "if x <", "ñ<", ""] {
            for de in 1..6 {
                assert_eq!(a_trozos(igual, de), (igual.to_string(), vec![]), "{igual}");
            }
        }
    }

    #[test]
    fn si_se_corta_a_mitad_no_se_ve_la_marca() {
        assert_eq!(a_trozos("Vale.<lup-nota>uno", 4), ("Vale.".into(), vec![(Marca::Nota, "uno".into())]));
    }

    #[test]
    fn la_nota_es_lo_de_dentro_o_todo_si_no_la_ha_marcado() {
        assert_eq!(la_nota("Aquí va:\n<lup-nota>\nPedido: pan\n</lup-nota>\nListo."), "Pedido: pan");
        assert_eq!(la_nota(" Pedido: pan\n"), "Pedido: pan");
        assert_eq!(la_nota(""), "");
    }
}
