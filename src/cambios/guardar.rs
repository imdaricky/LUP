// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Guardar en git lo elegido, también cuando de algún archivo solo se han preparado unos trozos.
//!
//! Git sabe guardar «lo que hay en el disco de estos archivos» o «todo lo que esté preparado», y aquí hace falta mezclar:
//! unos enteros y otros a trozos, sin que se cuele lo que haya preparado de los que no se han elegido. Se junta en un
//! índice aparte y se guarda con él: hasta que no sale bien, el de verdad no se toca.

use std::path::Path;

use crate::copias::Indice;
use crate::idioma::t;
use crate::repo::{self, Elegido, Tocado, bien, lanza, literal};

/// De los que están en `a_trozos` se guarda lo preparado; de los demás, lo que hay en el disco.
pub fn guarda(raiz: &Path, elegidos: &[Tocado], a_trozos: &[String], mensaje: &str) -> anyhow::Result<()> {
    if a_trozos.is_empty() {
        return repo::guarda(raiz, elegidos, mensaje);
    }
    let texto = repo::estado(raiz, "--no-renames")?;
    let Elegido { mios, ajenos, llegan } = repo::separa(raiz, elegidos, mensaje, &texto)?;
    let es_a_trozos = |ruta: &str| a_trozos.iter().any(|otra| otra == ruta);
    anyhow::ensure!(
        a_trozos.iter().all(|ruta| mios.iter().any(|r| r.ruta == ruta && !r.marca.starts_with([' ', '?']))),
        t!("Lo preparado ha cambiado mientras tanto. Repásalo y vuelve a guardar."
    ));

    let aparte = Indice::del_repositorio(raiz)?;
    let en = |indice: Option<&Indice>, orden: &[&str], rutas: &[&str]| -> anyhow::Result<()> {
        if rutas.is_empty() {
            return Ok(());
        }
        let mut orden = repo::orden(raiz, &[orden, &["--pathspec-from-file=-", "--pathspec-file-nul"]].concat());
        if let Some(indice) = indice {
            orden.env("GIT_INDEX_FILE", indice.ruta());
        }
        let entrada: String = rutas.iter().map(|ruta| literal(ruta) + "\0").collect();
        bien(lanza(&mut orden, entrada.as_bytes())?).map(drop)
    };

    // Lo que otros tengan preparado se queda preparado, y fuera de este guardado.
    let ajenos: Vec<&str> = ajenos.iter().filter(|r| !r.marca.starts_with([' ', '?'])).map(|r| r.ruta).collect();
    let hay_guardados = repo::en_bruto(raiz, &["rev-parse", "--quiet", "--verify", "HEAD"], b"").is_ok();
    match hay_guardados {
        true => en(Some(&aparte), &["reset", "--quiet"], &ajenos)?,
        false => en(Some(&aparte), &["rm", "--cached", "--force", "--quiet"], &ajenos)?,
    }
    // Lo que sale de git pero sigue en la carpeta: «add» lo volvería a meter.
    let sale = |ruta: &str| !llegan.contains(ruta) && raiz.join(ruta).symlink_metadata().is_ok();
    let salen: Vec<&str> = mios.iter().filter(|r| sale(r.ruta) && !r.marca.starts_with('D')).map(|r| r.ruta).collect();
    let enteros = mios.iter().filter(|r| !es_a_trozos(r.ruta) && !sale(r.ruta) && !r.marca.ends_with(' '));
    let enteros: Vec<&str> = enteros.map(|r| r.ruta).collect();
    let pon = |indice: Option<&Indice>| {
        en(indice, &["rm", "--cached", "--force", "--quiet"], &salen)?;
        en(indice, &["add", "--all"], &enteros)
    };
    pon(Some(&aparte))?;

    let mut orden = repo::orden(raiz, &["commit", "--quiet", "-m", mensaje]);
    bien(lanza(orden.env("GIT_INDEX_FILE", aparte.ruta()), b"")?)?;
    // Ya está guardado: el índice de verdad se pone al día con lo mismo. Lo que iba a trozos ya lo tenía.
    pon(None).map_err(|error| anyhow::anyhow!(t!("Se ha guardado, pero git no ha podido poner al día su lista: {error}")))
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::guarda;
    use crate::cambios::indice::{prepara, prepara_entero};
    use crate::cambios::parche::lee;
    use crate::repo::pruebas::{guarda_todo, pendiente, pon, repo_de_usar_y_tirar, tocado};
    use crate::repo::{self, Estado, en_bruto};

    fn guardado(base: &Path, ruta: &str) -> String {
        String::from_utf8(en_bruto(base, &["cat-file", "blob", &format!("HEAD:{ruta}")], b"").unwrap()).unwrap()
    }

    fn en_el_ultimo(base: &Path) -> Vec<String> {
        let dicho = en_bruto(base, &["show", "--format=", "-z", "--name-only", "--no-renames", "HEAD"], b"").unwrap();
        repo::pruebas::separado(String::from_utf8(dicho).unwrap())
    }

    #[test]
    fn de_un_archivo_a_trozos_se_guarda_solo_lo_preparado() {
        let base = repo_de_usar_y_tirar("guarda-trozos");
        let largo = |uno: &str, veinte: &str| {
            let linea = |n| match n {
                1 => uno.to_string(),
                20 => veinte.to_string(),
                n => format!("línea {n}"),
            };
            (1..=20).map(|n| linea(n) + "\n").collect::<String>()
        };
        for ruta in ["a trozos.txt", "ajeno.txt", "entero.txt", "se va.txt"] {
            pon(&base, ruta, &largo("uno", "veinte"));
        }
        guarda_todo(&base, "base");
        pon(&base, "a trozos.txt", &largo("UNO", "VEINTE"));
        pon(&base, "ajeno.txt", &largo("AJENO", "veinte"));
        prepara_entero(&base, &tocado("ajeno.txt", Estado::Cambiado)).unwrap();
        pon(&base, "entero.txt", &largo("ENTERO", "ENTERO"));
        pon(&base, "también nuevo.txt", "nuevo\n");
        std::fs::remove_file(base.join("se va.txt")).unwrap();
        let a_trozos = tocado("a trozos.txt", Estado::Cambiado);
        prepara(&base, &a_trozos, &lee(&repo::parche(&base, &a_trozos).unwrap())[0]).unwrap();

        let elegidos = [
            a_trozos,
            tocado("entero.txt", Estado::Cambiado),
            tocado("se va.txt", Estado::Borrado),
            tocado("también nuevo.txt", Estado::Nuevo),
        ];
        guarda(&base, &elegidos, &["a trozos.txt".into()], "Mezclado").unwrap();
        assert_eq!(en_el_ultimo(&base), ["a trozos.txt", "entero.txt", "se va.txt", "también nuevo.txt"]);
        assert_eq!(guardado(&base, "a trozos.txt"), largo("UNO", "veinte"));
        assert_eq!(guardado(&base, "entero.txt"), largo("ENTERO", "ENTERO"));
        // Lo que no se ha preparado sigue en el disco, y lo preparado de otro, preparado.
        assert_eq!(pendiente(&base), [" M a trozos.txt", "M  ajeno.txt"]);
        assert_eq!(std::fs::read_to_string(base.join("a trozos.txt")).unwrap(), largo("UNO", "VEINTE"));
    }

    #[test]
    fn tambien_en_un_repositorio_sin_nada_guardado() {
        let base = repo_de_usar_y_tirar("guarda-primero");
        pon(&base, "a.txt", "uno\n");
        pon(&base, "b.txt", "b\n");
        for ruta in ["a.txt", "b.txt"] {
            prepara_entero(&base, &tocado(ruta, Estado::Nuevo)).unwrap();
        }
        pon(&base, "a.txt", "uno\ndos\n");
        guarda(&base, &[tocado("a.txt", Estado::Nuevo)], &["a.txt".into()], "Primero").unwrap();
        assert_eq!((en_el_ultimo(&base), guardado(&base, "a.txt")), (vec!["a.txt".into()], "uno\n".into()));
        assert_eq!(pendiente(&base), [" M a.txt", "A  b.txt"]);
    }

    #[test]
    fn si_no_se_llega_a_guardar_todo_se_queda_igual() {
        let base = repo_de_usar_y_tirar("guarda-no");
        pon(&base, "a.txt", "uno\n");
        pon(&base, "b.txt", "uno\n");
        guarda_todo(&base, "base");
        pon(&base, "a.txt", "dos\n");
        prepara_entero(&base, &tocado("a.txt", Estado::Cambiado)).unwrap();
        pon(&base, "a.txt", "tres\n");
        pon(&base, "b.txt", "tres\n");
        let antes = pendiente(&base);
        let dos = [tocado("a.txt", Estado::Cambiado), tocado("b.txt", Estado::Cambiado)];
        // El proyecto tiene un gancho que dice que no.
        pon(&base, ".git/hooks/pre-commit", "#!/bin/sh\necho faltan pruebas >&2\nexit 1\n");
        let error = guarda(&base, &dos, &["a.txt".into()], "No").unwrap_err().to_string();
        assert!(error.contains("faltan pruebas"), "{error}");
        assert_eq!(pendiente(&base), antes);
        // O ya no hay nada preparado.
        std::fs::remove_file(base.join(".git/hooks/pre-commit")).unwrap();
        en_bruto(&base, &["reset", "--quiet"], b"").unwrap();
        assert!(guarda(&base, &dos, &["a.txt".into()], "No").unwrap_err().to_string().contains("ha cambiado"));
    }
}
