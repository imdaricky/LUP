// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que una copia lleva aunque git no lo siga: lo que el proyecto apunte en `.worktreeinclude` y, si la persona
//! quiere, sus claves. Sin ello muchos proyectos no arrancan, y la IA no puede probar lo que hace.

use std::fs;
use std::path::Path;

use anyhow::Context as _;

use super::leer::es_de_windows;
use super::{Copia, Git, dentro, sitios};
use crate::idioma::t;
use crate::otro_lado::{self, enlace_de_paso};

/// Una lista como la de `.gitignore`, en la carpeta de arriba. Otros programas miran la misma.
const LISTA: &str = ".worktreeinclude";

/// Los archivos que la lista del proyecto dice que vayan.
pub(super) fn apuntado(git: Git) -> anyhow::Result<Vec<String>> {
    if !git.carpeta.join(LISTA).is_file() {
        return Ok(vec![]);
    }
    let mut rutas = git.trozos(&["ls-files", "--others", "--ignored", &format!("--exclude-from={LISTA}"), "-z"])?;
    rutas.retain(|ruta| se_puede_llevar(git.carpeta, ruta));
    Ok(rutas)
}

/// Solo archivos: ni accesos a otro sitio, ni los nombres que Windows se guarda.
fn se_puede_llevar(raiz: &Path, ruta: &str) -> bool {
    !es_de_windows(ruta)
        && dentro(raiz, ruta).symlink_metadata().is_ok_and(|datos| datos.is_file())
        && enlace_de_paso(raiz, ruta).is_none()
}

/// De lo que git no sigue, los archivos de claves: «.env», «web/.env.local».
pub(super) fn claves(raiz: &Path, ignorados: &[String]) -> Vec<String> {
    let es_de_claves = |ruta: &&String| ruta.rsplit('/').next().is_some_and(|nombre| nombre.starts_with(".env"));
    ignorados.iter().filter(es_de_claves).filter(|ruta| se_puede_llevar(raiz, ruta)).cloned().collect()
}

/// Los pone en la copia. Lo que ya esté en ella no se toca.
pub(super) fn pon(de_verdad: &Path, copia: &Copia) -> anyhow::Result<()> {
    for ruta in &copia.vienen {
        let destino = dentro(&copia.raiz, ruta);
        if destino.symlink_metadata().is_ok() {
            continue;
        }
        otro_lado::comprueba(de_verdad, ruta)?;
        otro_lado::comprueba(&copia.raiz, ruta)?;
        let pon = || {
            fs::create_dir_all(destino.parent().unwrap_or(&copia.raiz))?;
            fs::copy(dentro(de_verdad, ruta), &destino)
        };
        pon().with_context(|| t!("«{ruta}» no se deja copiar"))?;
    }
    Ok(())
}

/// Lo mismo sin lo que vino de la carpeta de verdad y sigue igual que allí: eso ni lo ha hecho la IA ni se pierde.
pub(super) fn menos_lo_que_vino(copia: &Copia, mut rutas: Vec<String>) -> Vec<String> {
    if let Some(donde) = sitios(&copia.proyecto).ok().filter(|_| !copia.vienen.is_empty()) {
        let sigue_igual =
            |ruta: &String| match (fs::read(dentro(&donde.raiz, ruta)), fs::read(dentro(&copia.raiz, ruta))) {
                (Ok(alli), Ok(aqui)) => alli == aqui,
                _ => false,
            };
        rutas.retain(|ruta| !(copia.vienen.contains(ruta) && sigue_igual(ruta)));
    }
    rutas
}

#[cfg(test)]
mod pruebas {
    use std::fs;

    use crate::copias::pruebas::{lee, otro_sitio};
    use crate::copias::*;
    use crate::repo::pruebas::{Carpeta, guarda_todo, pendiente, pon, repo_de_usar_y_tirar};

    /// Un proyecto con claves en dos sitios, algo instalado y una carpeta de ajustes que git no sigue.
    fn con_claves(nombre: &str) -> (Carpeta, Carpeta) {
        let base = repo_de_usar_y_tirar(nombre);
        pon(&base, ".gitignore", ".env*\nnode_modules/\najustes/\n*.local\n");
        pon(&base, "pan.txt", "uno\n");
        pon(&base, "web/index.html", "hola\n");
        guarda_todo(&base, "primero");
        pon(&base, ".env", "CLAVE=de mentira\n");
        pon(&base, "web/.env.local", "OTRA=ñ\r\n");
        pon(&base, "node_modules/algo/.env", "de otro\n");
        pon(&base, "ajustes/mios.json", "{}\n");
        pon(&base, "web/puerto.local", "3000\n");
        (base, otro_sitio(nombre))
    }

    fn una(sitio: &Carpeta, proyecto: &Path, con_claves: bool) -> Copia {
        let copias = prepara_en(sitio, proyecto, &["Claude"], "Pon un pan nuevo", 7, con_claves).unwrap();
        haz(&copias, |_| {}).unwrap();
        Copia { a_medias: false, ..copias[0].clone() }
    }

    #[test]
    fn las_claves_van_solo_si_se_pide() {
        let (base, sitio) = con_claves("equipaje-claves");
        let cabida = mira_si_se_puede(&base, &sitio).unwrap();
        // Las de dentro de lo instalado no son de la persona.
        assert_eq!(cabida.claves, [".env", "web/.env.local"]);
        assert!(cabida.vienen.is_empty());

        let sin = una(&sitio, &base, false);
        assert!(!sin.raiz.join(".env").exists() && sin.vienen.is_empty());

        let con = una(&sitio, &base, true);
        assert_eq!(lee(&con.raiz, ".env"), "CLAVE=de mentira\n");
        assert_eq!(lee(&con.raiz, "web/.env.local"), "OTRA=ñ\r\n");
        assert!(!con.raiz.join("node_modules").exists() && !con.raiz.join("web/puerto.local").exists());
        // Git tampoco las sigue allí: no pueden acabar guardadas sin querer.
        assert_eq!(pendiente(&con.raiz), Vec::<String>::new());
    }

    #[test]
    fn va_lo_que_el_proyecto_apunta_en_su_lista() {
        let (base, sitio) = con_claves("equipaje-lista");
        pon(
            &base,
            ".worktreeinclude",
            "# Para que arranque\najustes/\n*.local\n!web/.env.local\nno-existe.txt\npan.txt\n",
        );
        let cabida = mira_si_se_puede(&base, &sitio).unwrap();
        assert_eq!(cabida.vienen, ["ajustes/mios.json", "web/puerto.local"]);
        assert_eq!(cabida.claves, [".env", "web/.env.local"]);
        // Lo que va deja de salir entre lo que falta, y cuenta en lo que ocupa.
        assert_eq!(cabida.sin, [".env", ".env.local", "node_modules"]);
        let pesa = |ruta: &str| base.join(ruta).metadata().unwrap().len();
        let todo =
            [".gitignore", ".worktreeinclude", "pan.txt", "web/index.html", "ajustes/mios.json", "web/puerto.local"];
        assert_eq!(cabida.ocupa, todo.into_iter().map(pesa).sum::<u64>());

        let copia = una(&sitio, &base, false);
        assert_eq!(copia.vienen, cabida.vienen);
        assert_eq!(lee(&copia.raiz, "ajustes/mios.json"), "{}\n");
        assert_eq!(lee(&copia.raiz, "web/puerto.local"), "3000\n");
        assert!(!copia.raiz.join(".env").exists());
        // Con las dos cosas, cada una una vez.
        pon(&base, ".worktreeinclude", "/.env\n");
        let cabida = mira_si_se_puede(&base, &sitio).unwrap();
        assert_eq!((cabida.vienen, cabida.claves), (vec![".env".to_string()], vec!["web/.env.local".to_string()]));
        assert_eq!(una(&sitio, &base, true).vienen, [".env", "web/.env.local"]);
    }

    #[test]
    fn no_se_cuenta_como_hecho_por_la_ia_hasta_que_lo_cambia() {
        let (base, sitio) = con_claves("equipaje-cuenta");
        let copia = una(&sitio, &base, true);
        assert_eq!(que_lleva(&copia).unwrap().fuera_de_git, Vec::<String>::new());
        pon(&copia.raiz, "pan.txt", "dos\n");
        let sin = |copia: &Copia| lleva(copia, None).unwrap().llevada.unwrap().sin;
        assert_eq!(sin(&copia), Vec::<String>::new());

        // Si la IA toca una, se queda en la copia y se dice. La de la persona no cambia.
        let otra = una(&sitio, &base, true);
        pon(&otra.raiz, "pan.txt", "tres\n");
        pon(&otra.raiz, ".env", "CLAVE=otra\n");
        assert_eq!(que_lleva(&otra).unwrap().fuera_de_git, [".env"]);
        assert_eq!(sin(&otra), [".env"]);
        assert_eq!(lee(&base, ".env"), "CLAVE=de mentira\n");
    }

    #[test]
    fn si_una_no_se_deja_copiar_no_queda_nada_a_medias() {
        let (base, sitio) = con_claves("equipaje-falla");
        let copias = prepara_en(&sitio, &base, &["Claude"], "Pan", 7, true).unwrap();
        fs::remove_file(base.join(".env")).unwrap();
        let dicho = haz(&copias, |_| {}).unwrap_err().to_string();
        assert!(dicho.contains("«.env»"), "{dicho}");
        assert!(!copias[0].raiz.exists());
    }
}
