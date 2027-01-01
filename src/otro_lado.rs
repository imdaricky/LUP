// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los enlaces de carpeta: lo que se ve dentro de uno está en otro sitio del ordenador, y allí Lup no toca nada.
//!
//! Para git y para el Explorador, un archivo de dentro de un enlace parece uno más del proyecto. Por eso, antes de
//! escribir, borrar o cambiar algo, se mira carpeta por carpeta cómo se llega hasta él.

use std::path::Path;
use crate::idioma::t;

/// La carpeta del camino que lleva a otro sitio, si hay alguna. `ruta` se cuenta desde `raiz`, con «/» o con «\». La
/// `raiz` no se mira: la ha elegido la persona. Lo último de la ruta tampoco cuenta, que es la propia cosa.
pub fn enlace_de_paso(raiz: &Path, ruta: &str) -> Option<String> {
    let trozos: Vec<&str> = ruta.split(['/', '\\']).filter(|trozo| !trozo.is_empty() && *trozo != ".").collect();
    let (_, carpetas) = trozos.split_last()?;
    let mut va = raiz.to_path_buf();
    carpetas.iter().enumerate().find_map(|(ix, trozo)| {
        // Volver hacia arriba puede salirse del proyecto: tampoco es un camino de fiar.
        if *trozo == ".." {
            return Some(carpetas[..=ix].join("/"));
        }
        va.push(trozo);
        let es_enlace = va.symlink_metadata().is_ok_and(|datos| datos.is_symlink());
        es_enlace.then(|| carpetas[..=ix].join("/"))
    })
}

/// Lo mismo con una ruta entera. Lo que no está dentro de `raiz` no pasa por ningún enlace suyo.
pub fn enlace_hasta(raiz: &Path, ruta: &Path) -> Option<String> {
    enlace_de_paso(raiz, &crate::disco::dentro(ruta, raiz)?.to_string_lossy())
}

/// Que no haya que pasar por ningún enlace; si lo hay, por qué no se toca.
pub fn comprueba(raiz: &Path, ruta: &str) -> anyhow::Result<()> {
    match enlace_de_paso(raiz, ruta) {
        Some(carpeta) => anyhow::bail!(pega(ruta, &carpeta)),
        None => Ok(()),
    }
}

pub fn pega(ruta: &str, carpeta: &str) -> String {
    let nombre = ruta.rsplit(['/', '\\']).next().unwrap_or(ruta);
    t!("«{nombre}» está en otro sitio: «{carpeta}» es un enlace a otra carpeta, y ahí Lup no toca nada.")
}

#[cfg(test)]
mod pruebas {
    use super::{comprueba, enlace_de_paso, enlace_hasta};
    use crate::repo::pruebas::{Carpeta, enlaza, pon};

    #[test]
    fn se_nota_si_el_camino_pasa_por_un_enlace() {
        let (base, fuera) = (Carpeta::nueva("otro-lado"), Carpeta::nueva("otro-lado-fuera"));
        pon(&base, "web/pan/uno.txt", "uno\n");
        pon(&fuera, "pan/dos.txt", "dos\n");
        enlaza(&base.join("web").join("acceso"), &fuera);
        for bien in ["web/pan/uno.txt", "web", "web/pan/no está.txt", "no/está/nada.txt", "", "./web/pan/uno.txt"] {
            assert_eq!(enlace_de_paso(&base, bien), None, "{bien}");
        }
        for mal in ["web/acceso/pan/dos.txt", r"web\acceso\dos.txt", "web/acceso/nuevo/mas.txt"] {
            assert_eq!(enlace_de_paso(&base, mal).as_deref(), Some("web/acceso"), "{mal}");
        }
        // El enlace en sí está aquí: lo que está en otro lado es lo de dentro.
        assert_eq!(enlace_de_paso(&base, "web/acceso"), None);
        assert_eq!(enlace_de_paso(&base, "web/../../otro.txt").as_deref(), Some("web/.."));
        assert_eq!(enlace_hasta(&base, &base.join("web/acceso/pan/dos.txt")).as_deref(), Some("web/acceso"));
        assert_eq!(enlace_hasta(&base, &fuera.join("pan/dos.txt")), None);
        let dicho = comprueba(&base, "web/acceso/pan/dos.txt").unwrap_err().to_string();
        assert!(dicho.contains("«dos.txt»") && dicho.contains("«web/acceso»"), "{dicho}");
    }

    /// Si la carpeta que se abre es ella misma un enlace, es lo que la persona ha querido.
    #[test]
    fn la_carpeta_del_proyecto_puede_ser_un_enlace() {
        let (base, fuera) = (Carpeta::nueva("otro-lado-raiz"), Carpeta::nueva("otro-lado-raiz-fuera"));
        pon(&fuera, "pan/uno.txt", "uno\n");
        enlaza(&base.join("proyecto"), &fuera);
        assert_eq!(enlace_de_paso(&base.join("proyecto"), "pan/uno.txt"), None);
    }
}
