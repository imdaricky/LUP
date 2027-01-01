// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cuándo se están dando vueltas: se pegan errores que son casi el mismo una y otra vez.

use std::collections::HashSet;

/// Cuántos parecidos seguidos hacen falta para decirlo, y de cuántos se acuerda.
const MUCHOS: usize = 3;
const MEMORIA: usize = 6;
/// Qué parte de sus palabras tienen que compartir.
const PARECIDO: f32 = 0.6;

#[derive(Default)]
pub struct Vueltas {
    errores: Vec<HashSet<String>>,
}

impl Vueltas {
    /// Apunta uno más. Dice cuántos parecidos lleva, si ya son muchos.
    pub fn otro(&mut self, error: &str) -> Option<usize> {
        let este = huella(error);
        if este.is_empty() {
            return None;
        }
        self.errores.push(este);
        if self.errores.len() > MEMORIA {
            self.errores.remove(0);
        }
        let este = self.errores.last()?;
        let iguales = self.errores.iter().filter(|otro| se_parecen(este, otro)).count();
        (iguales >= MUCHOS).then_some(iguales)
    }

    pub fn olvida(&mut self) {
        self.errores.clear();
    }
}

/// Las palabras de sus líneas de error, sin lo que cambia de una vez a otra: números, rutas y nombres.
fn huella(error: &str) -> HashSet<String> {
    error
        .lines()
        .filter(|linea| super::explica::parece_error(linea))
        .flat_map(|linea| linea.split(|letra: char| !letra.is_alphanumeric() && letra != '/'))
        .filter(|palabra| palabra.chars().count() > 2 && !palabra.contains(|letra: char| letra.is_ascii_digit() || letra == '/'))
        .map(str::to_lowercase)
        .collect()
}

fn se_parecen(uno: &HashSet<String>, otro: &HashSet<String>) -> bool {
    let juntas = uno.intersection(otro).count() as f32;
    juntas / uno.union(otro).count().max(1) as f32 >= PARECIDO
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn a_la_tercera_del_mismo_error_se_dice() {
        let mut vueltas = Vueltas::default();
        assert_eq!(vueltas.otro("ls: cannot access '/opt/uno': Permission denied"), None);
        assert_eq!(vueltas.otro("ls: cannot access '/opt/dos': Permission denied"), None);
        assert_eq!(vueltas.otro("ls: cannot access '/tmp/3': Permission denied"), Some(3));
        vueltas.olvida();
        assert_eq!(vueltas.otro("ls: cannot access '/tmp/3': Permission denied"), None);
    }

    #[test]
    fn errores_distintos_son_avanzar() {
        let mut vueltas = Vueltas::default();
        for error in [
            "ssh: connect to host 10.0.0.2 port 22: Connection refused",
            "ana@10.0.0.2: Permission denied (publickey).",
            "bash: zumba: command not found",
            "cat: nota: No such file or directory",
        ] {
            assert_eq!(vueltas.otro(error), None, "{error}");
        }
        // Una pregunta normal no cuenta.
        assert!((0..5).all(|_| vueltas.otro("¿qué hace grep?").is_none()));
    }
}
