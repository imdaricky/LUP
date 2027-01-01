// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Cómo está una carpeta ahora mismo, para poder decir luego qué ha cambiado desde aquí.
//!
//! Se hace cada vez que se le escribe a una IA, así que no puede ni notarse ni llenar el disco: lo que ocupa mucho no se
//! guarda, solo se apunta cuánto medía y cuándo se tocó. No cambia nada de lo que git enseña, y lo que guarda lo borra el
//! propio git cuando hace limpieza.

use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::idioma::t;
use super::{Git, NUEVOS, dentro, instantanea_sin};

/// De aquí para arriba, un archivo no se guarda cada vez.
const GRANDE: u64 = 4 << 20;
/// Con más sin guardar en git que esto, es que hay algo que no debería estar ahí: unas dependencias, unos vídeos.
const CUANTOS: usize = 4_000;
const ENTRE_TODOS: u64 = 64 << 20;

/// Un archivo que no va en el retrato, por lo que ocupa o porque no se ha dejado leer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grande {
    pub ruta: String,
    ocupa: u64,
    tocado: u64,
}

impl Grande {
    fn de(raiz: &Path, ruta: &str) -> Option<Self> {
        let datos = dentro(raiz, ruta).symlink_metadata().ok().filter(std::fs::Metadata::is_file)?;
        let tocado = datos.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64;
        Some(Self { ruta: ruta.to_string(), ocupa: datos.len(), tocado })
    }

    /// Nadie lo ha tocado desde el retrato.
    pub fn sigue_igual(&self, raiz: &Path) -> bool {
        Self::de(raiz, &self.ruta).is_some_and(|ahora| ahora == *self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Retrato {
    /// El guardado suelto en el que está.
    pub guardado: String,
    pub grandes: Vec<Grande>,
}

pub fn retrata(raiz: &Path) -> anyhow::Result<Retrato> {
    let git = Git::en(raiz);
    let mut sin_guardar = git.trozos(&NUEVOS)?;
    anyhow::ensure!(sin_guardar.len() <= CUANTOS, t!("Hay demasiados archivos nuevos sin guardar en git."));
    sin_guardar.extend(git.trozos(&["diff-files", "--name-only", "-z"])?);
    let medidos: Vec<Grande> = sin_guardar.iter().filter_map(|ruta| Grande::de(raiz, ruta)).collect();
    let (grandes, los_demas): (Vec<Grande>, Vec<Grande>) = medidos.into_iter().partition(|uno| uno.ocupa > GRANDE);
    let ocupan: u64 = los_demas.iter().map(|uno| uno.ocupa).sum();
    anyhow::ensure!(ocupan <= ENTRE_TODOS, t!("Lo que hay sin guardar en git ocupa demasiado."));
    let fuera: Vec<String> = grandes.iter().map(|uno| uno.ruta.clone()).collect();
    let foto = instantanea_sin(&fuera, raiz, &[], t!("Lup: cómo estaba la carpeta al escribirle a una IA"))?;
    let sin_leer = foto.sin_leer.iter().filter_map(|ruta| Grande::de(raiz, ruta));
    Ok(Retrato { guardado: foto.guardado, grandes: grandes.into_iter().chain(sin_leer).collect() })
}

#[cfg(test)]
mod pruebas {
    use super::{GRANDE, retrata};
    use crate::copias::desde;
    use crate::repo::en_bruto;
    use crate::repo::pruebas::{guarda_todo, pendiente, pon, repo_de_usar_y_tirar};

    #[test]
    fn se_sabe_lo_que_cambia_desde_el_retrato_y_nada_mas() {
        let base = repo_de_usar_y_tirar("retrato");
        pon(&base, "ya cambiado.txt", "uno\ndos\n");
        pon(&base, "quieto.txt", "quieto\n");
        pon(&base, "se guarda.txt", "uno\n");
        guarda_todo(&base, "base");
        pon(&base, "ya cambiado.txt", "uno\ndos\nmío\n");
        pon(&base, "ya nuevo.txt", "mío\n");
        en_bruto(&base, &["add", "ya nuevo.txt"], b"").unwrap();
        let (antes, ramas) = (pendiente(&base), en_bruto(&base, &["for-each-ref"], b"").unwrap());
        let retrato = retrata(&base).unwrap();
        assert_eq!((pendiente(&base), en_bruto(&base, &["for-each-ref"], b"").unwrap()), (antes, ramas), "nada se entera");
        assert_eq!(desde(&base, &retrato.guardado).unwrap().foto.tocados, []);

        pon(&base, "ya cambiado.txt", "UNO\ndos\nmío\n");
        pon(&base, "ñandú nuevo.txt", "suyo\n");
        // Aunque lo guarde ella en git, lo ha cambiado.
        pon(&base, "se guarda.txt", "dos\n");
        en_bruto(&base, &["commit", "--quiet", "-m", "De la IA", "--only", "se guarda.txt"], b"").unwrap();
        let comparada = desde(&base, &retrato.guardado).unwrap();
        let rutas: Vec<&str> = comparada.foto.tocados.iter().map(|tocado| tocado.ruta.as_str()).collect();
        assert_eq!(rutas, ["se guarda.txt", "ya cambiado.txt", "ñandú nuevo.txt"]);
        let parche = String::from_utf8(comparada.parche(&comparada.foto.tocados[1]).unwrap()).unwrap();
        // Lo mío de antes sale como algo que ya estaba.
        assert!(parche.contains("-uno\n+UNO\n dos\n mío\n"), "{parche}");
        assert_eq!(comparada.total(), (3, 2));
    }

    #[test]
    fn lo_que_ocupa_mucho_no_se_guarda_y_se_sabe_si_se_toca() {
        let base = repo_de_usar_y_tirar("retrato-grande");
        pon(&base, "vídeo.bin", &"x".repeat(GRANDE as usize + 1));
        pon(&base, "a.txt", "a\n");
        let retrato = retrata(&base).unwrap();
        let [grande] = retrato.grandes.as_slice() else { panic!("tenía que haber uno") };
        assert!(grande.ruta == "vídeo.bin" && grande.sigue_igual(&base));
        let dentro = en_bruto(&base, &["ls-tree", "-r", "-z", "--name-only", &retrato.guardado], b"").unwrap();
        assert_eq!(dentro, b"a.txt\0");
        pon(&base, "vídeo.bin", &"x".repeat(GRANDE as usize + 2));
        assert!(!grande.sigue_igual(&base));
    }
}
