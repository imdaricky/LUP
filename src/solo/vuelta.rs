// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Dejar la carpeta como estaba antes de un encargo. Antes se guarda cómo está ahora, así que también se puede deshacer.

use std::path::PathBuf;

use crate::disco::entera;
use crate::idioma::t;
use crate::otro_lado::enlace_hasta;
use crate::puntos::{Cambiado, Mano, Mirado};
use crate::volver::copia::Copia;
use crate::volver::vuelve::{self, Quien, los_de_lup};

/// Lo que pasaría: los que vuelven y los que no.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub vuelven: Vec<String>,
    /// Los ha cambiado otra mano, no se guardó cómo estaban o están tras un enlace a otra carpeta.
    pub se_quedan: Vec<String>,
}

impl Plan {
    pub fn de(mirado: &Mirado) -> Self {
        let vuelve = |uno: &&Cambiado| {
            matches!(uno.mano, Mano::Suya | Mano::Mientras)
                && enlace_hasta(&mirado.raiz, &entera(&mirado.raiz, &uno.ruta)).is_none()
        };
        let (vuelven, otros): (Vec<_>, Vec<_>) = mirado.cambiados.iter().partition(vuelve);
        let rutas = |unos: Vec<&Cambiado>| unos.into_iter().map(|uno| uno.ruta.clone()).collect::<Vec<_>>();
        let mut se_quedan = rutas(otros);
        se_quedan.extend(mirado.sin_guardar.iter().cloned());
        Self { vuelven: rutas(vuelven), se_quedan }
    }
}

/// Los deja como estaban y devuelve la copia con la que se deshace. Si uno falla o ha cambiado desde que se miró, todo
/// sigue como está.
pub fn vuelve(mirado: &Mirado, plan: &Plan, copias: PathBuf) -> Result<Copia, String> {
    let (archivos, _) = los_de_lup(mirado);
    let van: Vec<PathBuf> = plan.vuelven.iter().map(|ruta| entera(&mirado.raiz, ruta)).collect();
    let se_quedan: Vec<PathBuf> = archivos.iter().map(|uno| uno.ruta.clone()).filter(|ruta| !van.contains(ruta)).collect();
    let vuelto = vuelve::vuelve(&Quien::Lup(mirado.raiz.clone()), &archivos, &se_quedan, copias)?;
    Copia::abre(&vuelto.copia).ok_or_else(|| t!("Han vuelto, pero no se podrá deshacer.").into())
}

#[cfg(test)]
mod pruebas {
    use super::{Plan, vuelve};
    use crate::puntos::{Almacen, Cambiado, Mano, Mirado, huella};
    use crate::repo::pruebas::{Carpeta, pon};

    #[test]
    fn vuelve_lo_de_ella_se_queda_lo_de_otros_y_se_puede_deshacer() {
        let (datos, obra) = (Carpeta::nueva("vuelta-datos"), Carpeta::nueva("vuelta"));
        let almacen = Almacen::de(&datos, &obra);
        let era = almacen.guarda(b"precio: 2", false).unwrap();
        pon(&obra, "carta.md", "precio: 3");
        pon(&obra, "src/nuevo.rs", "fn hornea() {}");
        pon(&obra, "de-otro.md", "a mano");
        let ahora = |ruta: &str| std::fs::read(obra.join(ruta)).ok().map(|bytes| huella(&bytes));
        let uno = |ruta: &str, antes: Option<&String>, mano| {
            Cambiado { ruta: ruta.into(), antes: antes.cloned(), ahora: ahora(ruta), mano, pareja: None }
        };
        let mirado = Mirado {
            almacen,
            raiz: obra.to_path_buf(),
            cambiados: vec![
                uno("carta.md", Some(&era), Mano::Suya),
                uno("src/nuevo.rs", None, Mano::Mientras),
                uno("borrado.md", Some(&era), Mano::Suya),
                uno("de-otro.md", Some(&era), Mano::Despues),
            ],
            sin_guardar: vec!["video.mp4".into()],
            acompanada: false,
        };
        let plan = Plan::de(&mirado);
        assert_eq!(plan.vuelven, ["carta.md", "src/nuevo.rs", "borrado.md"]);
        assert_eq!(plan.se_quedan, ["de-otro.md", "video.mp4"]);
        let lee = |ruta: &str| std::fs::read_to_string(obra.join(ruta)).ok();
        let copia = vuelve(&mirado, &plan, datos.join("copia")).unwrap();
        assert_eq!([lee("carta.md"), lee("src/nuevo.rs"), lee("borrado.md"), lee("de-otro.md")],
            [Some("precio: 2".into()), None, Some("precio: 2".into()), Some("a mano".into())]);
        assert_eq!(copia.deshace().hechos.len(), 3);
        assert_eq!([lee("carta.md"), lee("src/nuevo.rs"), lee("borrado.md")],
            [Some("precio: 3".into()), Some("fn hornea() {}".into()), None]);
    }

    #[test]
    fn si_falta_una_copia_no_se_toca_nada() {
        let (datos, obra) = (Carpeta::nueva("vuelta-mal-datos"), Carpeta::nueva("vuelta-mal"));
        pon(&obra, "a.md", "uno");
        pon(&obra, "b.md", "dos");
        let ahora = |ruta: &str| std::fs::read(obra.join(ruta)).ok().map(|bytes| huella(&bytes));
        let uno = |ruta: &str, antes: Option<String>| {
            Cambiado { ruta: ruta.into(), antes, ahora: ahora(ruta), mano: Mano::Suya, pareja: None }
        };
        let mirado = Mirado {
            almacen: Almacen::de(&datos, &obra),
            raiz: obra.to_path_buf(),
            cambiados: vec![uno("a.md", None), uno("b.md", Some("no-esta".into()))],
            sin_guardar: vec![],
            acompanada: false,
        };
        let error = vuelve(&mirado, &Plan::de(&mirado), datos.join("copia")).unwrap_err();
        assert!(error.contains("b.md") && error.ends_with("Todo sigue como estaba."), "{error}");
        assert_eq!(std::fs::read_to_string(obra.join("a.md")).unwrap(), "uno");
    }
}
