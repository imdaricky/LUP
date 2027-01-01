// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! A OpenCode, solo la clave del proveedor del modelo que lleva ese hilo, y ninguna más.
//!
//! Lo que tiene en su entorno lo puede leer cualquier orden que ejecute. Con una sola clave dice menos modelos de los
//! que puede usar: los que faltan los sabe Lup, y aquí se juntan.

use std::collections::{BTreeMap, HashSet};

use super::conocidos::conocido;
use super::lista::Suyo;
use super::{Hallado, Puesto};
use crate::motor::{Capacidades, Modelo};

/// OpenCode llama a sus modelos «proveedor/modelo».
pub fn de_quien(modelo: &str) -> Option<&str> {
    modelo.split_once('/').map(|(quien, _)| quien).filter(|quien| !quien.is_empty())
}

/// El proveedor de Lup con el que se paga ese modelo. Sin modelo no se le da ninguno: que pague quien ella diga.
pub fn el_suyo<'a>(modelo: Option<&str>, puestos: &'a [Puesto]) -> Option<&'a Puesto> {
    let quien = de_quien(modelo?)?;
    let suyo = |puesto: &&Puesto| puesto.proveedor.id == quien;
    // Dos nombres de la misma casa buscan la clave en el mismo sitio: con la de uno, el otro también cobra.
    let variable = conocido(quien).map(|uno| uno.variable).filter(|una| !una.is_empty());
    let misma_clave = |puesto: &&Puesto| variable.is_some() && puesto.proveedor.variable() == variable;
    puestos.iter().find(suyo).or_else(|| puestos.iter().find(misma_clave)).filter(|puesto| puesto.listo())
}

/// Lo que acaba de decir, sin perder lo que dijo otra vez de los proveedores de los que ahora no tiene la clave.
pub fn sin_perder(mut dice: Capacidades, sabia: &[Modelo], puestos: &[Puesto]) -> Capacidades {
    if dice.modelos.is_empty() {
        return dice;
    }
    let ya: HashSet<String> = dice.modelos.iter().filter_map(|uno| de_quien(&uno.valor)).map(String::from).collect();
    let falta = |uno: &&Modelo| {
        de_quien(&uno.valor).is_some_and(|quien| !ya.contains(quien) && puestos.iter().any(|puesto| puesto.proveedor.id == quien && puesto.listo()))
    };
    let faltan: Vec<Modelo> = sabia.iter().filter(falta).cloned().collect();
    dice.modelos.extend(faltan);
    dice
}

/// Con los de cada proveedor puesto del que nunca ha dicho nada. De los que están en el catálogo, solo los que salen en él:
/// los demás OpenCode no los conoce. `None` si no falta ninguno.
pub fn con_los_que_faltan(propias: &Capacidades, puestos: &[Puesto], catalogo: &BTreeMap<String, Hallado>) -> Option<Capacidades> {
    let ya: HashSet<&str> = propias.modelos.iter().filter_map(|uno| de_quien(&uno.valor)).collect();
    let faltan = puestos.iter().filter(|puesto| puesto.listo() && !ya.contains(puesto.proveedor.id.as_str()));
    let modelos: Vec<Modelo> = faltan.flat_map(|puesto| los_de(puesto, catalogo.get(&puesto.proveedor.id))).collect();
    (!modelos.is_empty()).then(|| {
        let modelos = propias.modelos.iter().cloned().chain(modelos).collect();
        Capacidades { modelos, ..propias.clone() }
    })
}

fn los_de(puesto: &Puesto, sale: Option<&Hallado>) -> Vec<Modelo> {
    let proveedor = &puesto.proveedor;
    let lo_conoce = |uno: &&Suyo| sale.is_none_or(|sale| sale.precios.is_empty() || sale.conoce(&uno.id));
    let escritos = proveedor.modelos.iter().filter(|id| !puesto.modelos.iter().any(|uno| uno.id == **id)).map(|id| Suyo::llamado(id));
    let modelo = |uno: Suyo| Modelo { valor: format!("{}/{}", proveedor.id, uno.id), nombre: format!("{}/{}", proveedor.nombre, uno.nombre), ..Modelo::default() };
    puesto.modelos.iter().filter(lo_conoce).cloned().chain(escritos).map(modelo).collect()
}

#[cfg(test)]
mod pruebas {
    use std::sync::Arc;

    use super::*;
    use crate::claves::proveedor::Proveedor;

    fn puesto(id: &str, tapada: Option<&str>, modelos: &[&str]) -> Puesto {
        let modelos = modelos.iter().map(|uno| Suyo::llamado(uno)).collect();
        Puesto { proveedor: conocido(id).unwrap().into(), tapada: tapada.map(Into::into), modelos: Arc::new(modelos) }
    }

    fn dice(modelos: &[&str]) -> Capacidades {
        let modelo = |valor: &&str| Modelo { valor: valor.to_string(), ..Modelo::default() };
        Capacidades { modelos: modelos.iter().map(modelo).collect(), ..Capacidades::default() }
    }

    fn valores(sabe: &Capacidades) -> Vec<&str> {
        sabe.modelos.iter().map(|uno| uno.valor.as_str()).collect()
    }

    #[test]
    fn a_cada_modelo_le_toca_la_clave_de_su_proveedor_y_a_ninguno_la_de_otro() {
        let puestos = [puesto("openrouter", Some("••••1"), &[]), puesto("groq", Some("••••2"), &[]), puesto("zai", None, &[])];
        let toca = |modelo| el_suyo(modelo, &puestos).map(|puesto| puesto.proveedor.id.as_str());
        assert_eq!(toca(Some("groq/openai/gpt-oss-120b")), Some("groq"));
        // Lo que manda es quién lo sirve, no quién lo hace.
        assert_eq!(toca(Some("openrouter/groq/pan")), Some("openrouter"));
        for ninguno in [None, Some("opencode/big-pickle"), Some("zai/glm-5.4"), Some("sin-barra"), Some("/pan")] {
            assert_eq!(toca(ninguno), None, "{ninguno:?}");
        }
    }

    #[test]
    fn lo_que_no_dice_por_no_tener_la_clave_no_se_pierde() {
        let puestos = [puesto("openrouter", Some("••••1"), &[]), puesto("groq", Some("••••2"), &[])];
        let sabia = dice(&["opencode/viejo", "groq/pan", "openrouter/viejo", "mistral/pan"]).modelos;
        // Esta vez iba con la de OpenRouter: de ese y de los suyos vale lo que dice ahora.
        let queda = sin_perder(dice(&["opencode/big-pickle", "openrouter/nuevo"]), &sabia, &puestos);
        assert_eq!(valores(&queda), ["opencode/big-pickle", "openrouter/nuevo", "groq/pan"]);
        // Si solo cuenta sus órdenes, los modelos ni se tocan.
        assert!(sin_perder(dice(&[]), &sabia, &puestos).modelos.is_empty());
        // Y al quitar la clave se van con ella.
        assert_eq!(valores(&sin_perder(dice(&["opencode/big-pickle"]), &sabia, &[])), ["opencode/big-pickle"]);
    }

    #[test]
    fn de_uno_recien_puesto_salen_los_suyos_aunque_opencode_no_los_haya_dicho() {
        let casa = crate::claves::direccion::Direccion::de("http://127.0.0.1:9000/v1").unwrap();
        let a_mano = Puesto { proveedor: Proveedor::a_mano("Mi casa", &casa, vec!["hogaza".into()]), tapada: None, modelos: Arc::default() };
        let puestos = [puesto("groq", Some("••••2"), &["pan", "recien-salido"]), a_mano, puesto("zai", None, &["glm-5.4"])];
        let en_el_catalogo = Hallado { precios: [("pan".to_string(), (1., 2.))].into(), ..Hallado::default() };
        let catalogo = BTreeMap::from([("groq".to_string(), en_el_catalogo)]);
        let juntos = con_los_que_faltan(&dice(&["opencode/big-pickle"]), &puestos, &catalogo).unwrap();
        assert_eq!(valores(&juntos), ["opencode/big-pickle", "groq/pan", "mio-mi-casa/hogaza"]);
        assert_eq!(juntos.modelos[2].nombre, "Mi casa/hogaza");
        // Sin catálogo, todos.
        assert_eq!(valores(&con_los_que_faltan(&dice(&[]), &puestos[..1], &BTreeMap::new()).unwrap()), ["groq/pan", "groq/recien-salido"]);
        assert_eq!(con_los_que_faltan(&dice(&["groq/pan"]), &puestos[..1], &catalogo), None, "de ese ya lo ha dicho ella");
    }
}
