// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las copias que ha hecho Lup, para reconocerlas de una vez para otra.
//!
//! Van en un archivo aparte de la memoria: un Lup de antes, que no sabe de copias, no las borra al guardar la suya. Y
//! solo se quita del disco lo que esté apuntado aquí.

use std::path::{Path, PathBuf};

use gpui_kit::{App, Global};

use super::Copia;
use crate::guardado::{Lectura, escribe_json, lee_json};
use crate::idioma::t;

#[derive(Default)]
pub struct Copias {
    ruta: PathBuf,
    copias: Vec<Copia>,
    /// Lo que hay que contar de cómo ha ido al leerlas.
    aviso: Option<String>,
}

impl Global for Copias {}

impl Copias {
    pub fn abre(sitio: &Path) -> Self {
        let ruta = sitio.join("copias.json");
        let (copias, aviso) = match lee_json(&ruta) {
            Lectura::Bien(copias) => (copias, None),
            Lectura::NoHay => (vec![], None),
            Lectura::Rota(apartada) => {
                let dicho = t!("La lista de las copias del proyecto estaba estropeada. Las copias siguen en el disco, en");
                (vec![], Some(t!("{dicho} {}. La lista está en {}", super::sitio().display(), apartada.display())))
            }
            Lectura::Cogida(error) => {
                (vec![], Some(t!("Windows no deja leer la lista de las copias del proyecto. El motivo: {error}")))
            }
        };
        Self { ruta, copias, aviso }
    }

    pub fn aviso(&mut self) -> Option<String> {
        self.aviso.take()
    }

    pub fn todas(cx: &App) -> &[Copia] {
        cx.try_global::<Self>().map_or(&[], |este| &este.copias)
    }

    /// La copia en la que está esa carpeta, si es de una.
    pub fn de<'a>(carpeta: &Path, cx: &'a App) -> Option<&'a Copia> {
        la_de(carpeta, Self::todas(cx))
    }

    /// La carpeta de verdad: la misma, si no es de una copia.
    pub fn proyecto_de<'a>(carpeta: &'a Path, cx: &'a App) -> &'a Path {
        Self::de(carpeta, cx).map_or(carpeta, |copia| &copia.proyecto)
    }

    /// Las que empezaron a la vez.
    pub fn del_encargo(encargo: u64, cx: &App) -> Vec<Copia> {
        Self::todas(cx).iter().filter(|copia| copia.encargo == encargo).cloned().collect()
    }

    pub fn encargo_nuevo(cx: &App) -> u64 {
        Self::todas(cx).iter().map(|copia| copia.encargo).max().unwrap_or(0) + 1
    }

    pub fn apunta(nuevas: &[Copia], cx: &mut App) -> anyhow::Result<()> {
        let mut nuevas = nuevas.to_vec();
        super::puerto::reparte(&mut nuevas, Self::todas(cx));
        cx.default_global::<Self>().con(|copias| copias.extend(nuevas))
    }

    /// Pasa por todas, y se escribe una vez.
    pub fn cambia(cx: &mut App, como: impl FnMut(&mut Copia)) -> anyhow::Result<()> {
        cx.default_global::<Self>().con(|copias| copias.iter_mut().for_each(como))
    }

    pub fn olvida(cuales: &[Copia], cx: &mut App) -> anyhow::Result<()> {
        let se_queda = |copia: &Copia| !cuales.iter().any(|otra| otra.raiz == copia.raiz);
        cx.default_global::<Self>().con(|copias| copias.retain(se_queda))
    }

    /// Se escribe en el momento: si algo se corta después, ya está apuntado. Si no se puede escribir, no cambia nada.
    fn con(&mut self, haz: impl FnOnce(&mut Vec<Copia>)) -> anyhow::Result<()> {
        let mut copias = self.copias.clone();
        haz(&mut copias);
        escribe_json(&self.ruta, &copias)?;
        self.copias = copias;
        Ok(())
    }
}

fn la_de<'a>(carpeta: &Path, copias: &'a [Copia]) -> Option<&'a Copia> {
    copias.iter().find(|copia| carpeta.starts_with(&copia.raiz))
}

#[cfg(test)]
mod pruebas {
    use std::fs;
    use std::path::Path;

    use super::{Copias, la_de};
    use crate::copias::pruebas::de_mentira;
    use crate::repo::pruebas::Carpeta;

    #[test]
    fn vuelven_igual_que_se_apuntaron() {
        let sitio = Carpeta::nueva("apuntadas");
        let mut copias = Copias::abre(&sitio);
        assert_eq!((copias.copias.len(), copias.aviso()), (0, None));
        let dos = [de_mentira("Claude", 3), de_mentira("Pi", 3)];
        copias.con(|todas| todas.extend(dos.iter().cloned())).unwrap();
        let mut otra_vez = Copias::abre(&sitio);
        assert_eq!(otra_vez.aviso(), None);
        assert_eq!(otra_vez.copias, dos);
    }

    /// Lo que apunte uno de mañana no puede dejar a este sin saber cuáles son suyas, ni al revés.
    #[test]
    fn se_entiende_con_otras_versiones() {
        let sitio = Carpeta::nueva("apuntadas-otras");
        let escrito = r#"[{"raiz":"C:\\c\\pan\\claude-1","proyecto":"C:\\pan","rama":"lup/claude-1","base":"0f",
            "encargo":1,"de":"Claude","de_manana":{"algo":[1]}}]"#;
        fs::write(sitio.join("copias.json"), escrito).unwrap();
        let mut copias = Copias::abre(&sitio);
        assert_eq!(copias.aviso(), None);
        let [copia] = copias.copias.as_slice() else { panic!("tenía que haber una") };
        assert_eq!((copia.nombre(), copia.carpeta().as_path()), ("claude-1", Path::new(r"C:\c\pan\claude-1")));
        assert!(!copia.a_medias && copia.llevada.is_none() && copia.hilos.is_empty());
    }

    #[test]
    fn si_la_lista_se_estropea_se_aparta_y_se_dice() {
        let sitio = Carpeta::nueva("apuntadas-rota");
        fs::write(sitio.join("copias.json"), "[{a medias").unwrap();
        let mut copias = Copias::abre(&sitio);
        let aviso = copias.aviso().expect("se avisa");
        assert!(aviso.contains("siguen en el disco") && aviso.contains(".roto"), "{aviso}");
        assert_eq!(copias.aviso(), None, "una sola vez");
    }

    /// Si no se puede apuntar, no se cuenta con ella: después no se sabría que es de Lup.
    #[test]
    fn si_no_se_puede_escribir_no_cambia_nada() {
        let sitio = Carpeta::nueva("apuntadas-cogida");
        fs::create_dir(sitio.join("copias.json")).unwrap();
        let mut copias = Copias { ruta: sitio.join("copias.json"), ..Default::default() };
        copias.con(|todas| todas.push(de_mentira("Claude", 1))).unwrap_err();
        assert_eq!(copias.copias, []);
    }

    #[test]
    fn se_sabe_de_que_copia_es_una_carpeta() {
        let dos = [de_mentira("Claude", 1), de_mentira("Pi", 1)];
        let de = |ruta: &str| la_de(Path::new(ruta), &dos).map(|copia| copia.de.as_str());
        assert_eq!(de(r"C:\copias\pan\claude-1\src\a.md"), Some("Claude"));
        assert_eq!(de(r"C:\copias\pan\pi-1"), Some("Pi"));
        // Ni la de verdad, ni una que empieza igual.
        assert_eq!((de(r"C:\pan"), de(r"C:\copias\pan\pi-10")), (None, None));
    }
}
