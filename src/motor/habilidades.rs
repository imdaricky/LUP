// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las habilidades de Claude que van aparte (`context: fork`): las lleva un ayudante, y como tal se tienen que ver. Lo
//! que hace llega dicho como del paso que la usó. Si va en el mismo turno, acaba con el resultado de ese paso; si va de
//! fondo, que es lo normal desde la 2.1.218, ella misma avisa de cuándo empieza y cuándo acaba.

use serde_json::Value;

use super::herramienta::describe;
use super::{Aparte, Encargo, Final, Suceso};

/// Cuántas se recuerdan por si alguna resulta que va aparte.
const TOPE: usize = 20;

#[derive(Default)]
pub struct Habilidades(Vec<Usada>);

struct Usada {
    id: String,
    nombre: String,
    /// Lo que se le pide, si se le pide algo.
    con: String,
    frase: String,
    va: Va,
}

#[derive(PartialEq)]
enum Va {
    /// En el mismo chat, mientras no se vea otra cosa.
    Aqui,
    Aparte,
    DeFondo,
}

impl Usada {
    fn nueva(id: &str, entrada: &Value) -> Self {
        let dice = |clave: &str| entrada[clave].as_str().unwrap_or_default().trim().to_string();
        let frase = describe("Skill", entrada).objeto;
        Self { id: id.into(), nombre: dice("skill"), con: dice("args"), frase, va: Va::Aqui }
    }

    fn encargo(&self) -> Encargo {
        Encargo {
            tarea: self.frase.clone(),
            tipo: Some("habilidad".into()),
            encargo: self.con.clone(),
            para: None,
            de_fondo: false,
        }
    }
}

impl Habilidades {
    /// Repasa lo que acaba de contar Claude, y añade lo que falta para que una que va aparte se vea como un ayudante.
    pub fn repasa(&mut self, sucesos: Vec<Suceso>) -> Vec<Suceso> {
        // Casi siempre no hay ninguna, y por aquí pasa cada letra que escribe.
        let usa_una = |suceso: &Suceso| matches!(suceso, Suceso::Herramienta { nombre, .. } if nombre == "Skill");
        if self.0.is_empty() && !sucesos.iter().any(usa_una) {
            return sucesos;
        }
        sucesos.into_iter().flat_map(|suceso| self.uno(suceso)).collect()
    }

    fn uno(&mut self, suceso: Suceso) -> Vec<Suceso> {
        match suceso {
            Suceso::Herramienta { ref id, ref nombre, ref entrada } if nombre == "Skill" => {
                let sobran = (self.0.len() + 1).saturating_sub(TOPE);
                self.0.drain(..sobran);
                self.0.push(Usada::nueva(id, entrada));
                vec![suceso]
            }
            Suceso::Aparte { id, que } => {
                let Some(una) = self.0.iter_mut().find(|una| una.id == id) else {
                    return vec![Suceso::Aparte { id, que }];
                };
                let suyo = una.encargo();
                match que {
                    Aparte::Empieza(encargo) => {
                        una.va = if encargo.de_fondo { Va::DeFondo } else { Va::Aparte };
                        let tarea = if una.nombre.is_empty() { encargo.tarea.clone() } else { suyo.tarea };
                        let encargo_entero = if encargo.encargo.is_empty() { suyo.encargo } else { encargo.encargo };
                        // Sin decir de qué clase es se tomaría por una orden de consola.
                        let tipo = encargo.tipo.or(suyo.tipo);
                        let encargo = Encargo { tarea, tipo, encargo: encargo_entero, ..encargo };
                        vec![Suceso::Aparte { id, que: Aparte::Empieza(encargo) }]
                    }
                    // Dónde escribe lo que dice se sabe por el resultado: eso no quiere decir que vaya aparte.
                    Aparte::Escribe(_) => vec![Suceso::Aparte { id, que }],
                    que if una.va == Va::Aqui => {
                        una.va = Va::Aparte;
                        let empieza = Suceso::Aparte { id: id.clone(), que: Aparte::Empieza(suyo) };
                        vec![empieza, Suceso::Aparte { id, que }]
                    }
                    que => vec![Suceso::Aparte { id, que }],
                }
            }
            Suceso::Resultado { ref id, ref texto, error } => {
                let Some(una) = self.0.iter().position(|una| una.id == *id) else { return vec![suceso] };
                // La de fondo contesta nada más empezar, y sigue.
                if self.0[una].va == Va::DeFondo {
                    return vec![suceso];
                }
                let acaba = (self.0.remove(una).va == Va::Aparte).then(|| {
                    let como = if error { Final::Mal } else { Final::Bien };
                    Suceso::Aparte { id: id.clone(), que: Aparte::Acaba { como, dice: texto.clone() } }
                });
                [suceso].into_iter().chain(acaba).collect()
            }
            _ => vec![suceso],
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::agentes::{Agentes, ComoVa};
    use serde_json::json;

    fn usa(id: &str) -> Suceso {
        let entrada = json!({"skill": "revisa-la-carta", "args": "los precios de otoño"});
        Suceso::Herramienta { id: id.into(), nombre: "Skill".into(), entrada }
    }

    fn lee(id: &str) -> Suceso {
        let paso = Suceso::Herramienta { id: "x".into(), nombre: "Read".into(), entrada: json!({"file_path": "a"}) };
        Suceso::Aparte { id: id.into(), que: Aparte::Hace(Box::new(paso)) }
    }

    fn contesta(id: &str, error: bool) -> Suceso {
        Suceso::Resultado { id: id.into(), texto: "Listo".into(), error }
    }

    /// Lo que se vería en el esquema después de contar todo eso.
    fn se_ven(sucesos: Vec<Suceso>) -> Vec<(String, ComoVa)> {
        let (mut suyas, mut agentes) = (Habilidades::default(), Agentes::default());
        for suceso in sucesos {
            suyas.repasa(vec![suceso]).iter().for_each(|suceso| drop(agentes.aplica(suceso)));
        }
        agentes.del_esquema().map(|uno| (uno.tarea.clone(), uno.va)).collect()
    }

    #[test]
    fn la_que_va_aparte_se_ve_como_un_ayudante_y_acaba_con_su_paso() {
        let carta = || "revisa-la-carta".to_string();
        assert_eq!(se_ven(vec![usa("a"), lee("a")]), [(carta(), ComoVa::EnMarcha)]);
        assert_eq!(se_ven(vec![usa("a"), lee("a"), lee("a"), contesta("a", false)]), [(carta(), ComoVa::Bien)]);
        assert_eq!(se_ven(vec![usa("a"), lee("a"), contesta("a", true)]), [(carta(), ComoVa::Mal)]);
    }

    #[test]
    fn la_que_va_en_el_mismo_chat_es_un_paso_y_nada_mas() {
        assert!(se_ven(vec![usa("a"), contesta("a", false)]).is_empty());
        // Ni la de otro ayudante, que no es de este chat.
        assert!(se_ven(vec![lee("otro")]).is_empty());
    }

    #[test]
    fn la_que_va_de_fondo_sigue_aunque_su_paso_ya_haya_contestado() {
        let empieza = |de_fondo| {
            let encargo = Encargo { tarea: "skill".into(), tipo: None, encargo: String::new(), para: Some("t1".into()), de_fondo };
            Suceso::Aparte { id: "a".into(), que: Aparte::Empieza(encargo) }
        };
        let fin = Suceso::FinTurno { error: None };
        let sigue = se_ven(vec![usa("a"), empieza(true), contesta("a", false), fin, lee("a")]);
        assert_eq!(sigue, [("revisa-la-carta".to_string(), ComoVa::EnMarcha)]);
        let acaba = Suceso::Aparte { id: "a".into(), que: Aparte::Acaba { como: Final::Bien, dice: String::new() } };
        assert_eq!(se_ven(vec![usa("a"), empieza(true), contesta("a", false), acaba])[0].1, ComoVa::Bien);
        assert_eq!(se_ven(vec![usa("a"), empieza(false), contesta("a", false)])[0].1, ComoVa::Bien);
    }
}
