// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La conversación vista desde fuera, para el esquema: quién manda, con qué va y qué hace cada uno de sus agentes.

use std::time::Duration;

use gpui_kit::*;

use super::Conversacion;
use super::en_marcha::como_se_dibuja;
use crate::agentes::{Agente, ComoVa};
use crate::charla::{Charla, Pieza};
use crate::hilo::Estado;
use crate::idioma::t;
use crate::logos::Casa;
use crate::modelos;
use crate::motor::herramienta::{Clase, describe};

actions!(conversacion, [AgenteAnterior, AgenteSiguiente]);

/// Quién encarga el trabajo.
pub struct QuienManda {
    pub casa: Casa,
    /// «Opus 5.6» o, si no se sabe, el nombre de la IA.
    pub modelo: String,
    pub nivel: Option<&'static str>,
    pub hace: String,
    pub estado: Estado,
}

/// Uno de los suyos.
pub struct Suyo {
    pub id: String,
    /// Fija: es por lo que se le reconoce.
    pub tarea: String,
    /// `None` es una orden que sigue de fondo.
    pub tipo: Option<String>,
    pub ahora: String,
    pub estado: Estado,
    /// Solo si no es el de quien manda.
    pub modelo: Option<(Casa, String)>,
    pub lleva: Duration,
    /// Se puede mirar por dentro.
    pub se_ve: bool,
}

impl Suyo {
    pub fn sigue(&self) -> bool {
        matches!(self.estado, Estado::Trabaja | Estado::Espera)
    }

    pub fn te_espera(&self) -> bool {
        self.estado == Estado::Espera
    }
}

pub struct Retrato {
    pub manda: QuienManda,
    pub suyos: Vec<Suyo>,
    /// «2 agentes trabajando, 3 han acabado».
    pub dicho: Option<String>,
    /// El que se está mirando en el chat.
    pub se_mira: Option<String>,
}

/// Qué tiene entre manos quien manda. Mientras los suyos trabajan, lo normal es que esté esperando.
fn que_hace(charla: &Charla, estado: Estado, trabajan: usize) -> String {
    let espera = if trabajan == 1 { t!("Espera a que acabe") } else { t!("Espera a que acaben") };
    match estado {
        Estado::Espera => return t!("Te pide permiso").into(),
        Estado::Fallo => return t!("Ha fallado").into(),
        Estado::Trabaja => {}
        _ if trabajan > 0 => return espera.into(),
        _ => return t!("Ha terminado").into(),
    }
    let ultima = charla.piezas.iter().rev().find(|pieza| !matches!(pieza, Pieza::Lista(_)));
    match ultima {
        Some(Pieza::Paso(paso)) => {
            let que = describe(&paso.nombre, &paso.entrada);
            if que.clase == Clase::Encargo && trabajan > 0 { espera.into() } else { que.frase() }
        }
        Some(Pieza::Respuesta { .. }) => t!("Te contesta").into(),
        _ => t!("Piensa").into(),
    }
}

impl Conversacion {
    /// Si ha encargado algo que enseñar.
    pub fn tiene_agentes(&self) -> bool {
        self.agentes.del_esquema().next().is_some()
    }

    /// Si hay algo a la espera de que la persona conteste, sea de quien sea.
    pub fn te_pide_algo(&self) -> bool {
        !self.permisos.is_empty()
    }

    /// Si ese espera a que la persona le conteste.
    pub(super) fn te_espera(&self, agente: &Agente) -> bool {
        agente.en_marcha() && self.permisos.iter().any(|permiso| permiso.de.is_some() && permiso.de == agente.para)
    }

    pub fn retrato(&self, cx: &App) -> Retrato {
        let (uso, sabe, ia) = (self.uso(), self.sabe(cx), self.hilo.ia);
        let modelo = uso.nombre(&sabe);
        let casa = Casa::de(ia, modelo.as_deref());
        let modelo = modelo.unwrap_or_else(|| ia.nombre().into());
        let suyos: Vec<Suyo> = self
            .agentes
            .del_esquema()
            .map(|uno| {
                let te_espera = self.te_espera(uno);
                let suyo = uno.modelo.as_deref().map(|suyo| modelos::nombre(suyo, &sabe)).filter(|suyo| *suyo != modelo);
                Suyo {
                    id: uno.id.clone(),
                    tarea: uno.tarea.clone(),
                    tipo: uno.tipo.clone(),
                    ahora: if te_espera { t!("Te pide permiso").into() } else { uno.ahora() },
                    estado: if te_espera { Estado::Espera } else { como_se_dibuja(uno.va) },
                    modelo: suyo.map(|suyo| (Casa::de(ia, Some(&suyo)), suyo)),
                    lleva: uno.lleva(),
                    se_ve: uno.se_ve_por_dentro,
                }
            })
            .collect();
        // Si quien pide permiso es uno de los suyos, ella sigue a lo suyo.
        let lo_pide_ella = self.permisos.iter().any(|permiso| permiso.de.is_none());
        let estado = match self.estado {
            Estado::Espera if !lo_pide_ella => Estado::Trabaja,
            otro => otro,
        };
        let trabajan = self.agentes.de_la_barra().filter(|uno| uno.en_marcha() && uno.va != ComoVa::Parado).count();
        let hace = que_hace(&self.charla, estado, trabajan);
        let estado = if trabajan > 0 && estado != Estado::Espera && estado != Estado::Fallo { Estado::Trabaja } else { estado };
        Retrato {
            manda: QuienManda { casa, modelo, nivel: uso.nivel(&sabe), hace, estado },
            suyos,
            dicho: self.agentes.dicho(),
            se_mira: self.a_quien_se_mira().map(str::to_string),
        }
    }

    /// Enseña lo que hace ese. Con `None`, lo hablado con quien manda.
    pub fn mira_solo_a(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        match id {
            Some(id) if self.a_quien_se_mira() == Some(id) => {}
            Some(id) => self.mira_a(id, cx),
            None => self.deja_de_mirar(cx),
        }
    }

    /// Los que se pueden mirar, en el orden en que llegaron, y por cuál se va.
    pub(super) fn por_cual_se_va(&self) -> Option<(Vec<&Agente>, usize)> {
        let mira = self.a_quien_se_mira()?;
        let todos: Vec<&Agente> = self.agentes.del_esquema().filter(|uno| uno.se_ve_por_dentro).collect();
        let va = todos.iter().position(|uno| uno.id == mira)?;
        Some((todos, va))
    }

    /// Pasa al de al lado sin volver al chat. En las puntas da la vuelta.
    pub(super) fn mira_al_otro(&mut self, adelante: bool, cx: &mut Context<Self>) {
        // Sin agentes, esas teclas llevan al panel de arriba o al de abajo.
        let Some((todos, va)) = self.por_cual_se_va() else { return cx.propagate() };
        let otro = (va + if adelante { 1 } else { todos.len() - 1 }) % todos.len();
        let id = todos[otro].id.clone();
        self.mira_solo_a(Some(&id), cx);
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::que_hace;
    use crate::charla::Charla;
    use crate::hilo::Estado;
    use crate::motor::Suceso;

    #[test]
    fn de_quien_manda_se_dice_lo_que_hace_o_a_quien_espera() {
        let mut charla = Charla::default();
        assert_eq!(que_hace(&charla, Estado::Trabaja, 0), "Piensa");
        let hace = |nombre: &str, entrada| Suceso::Herramienta { id: nombre.into(), nombre: nombre.into(), entrada };
        charla.aplica(&hace("Read", json!({"file_path": "C:/horno/pan.md"})));
        assert_eq!(que_hace(&charla, Estado::Trabaja, 2), "Lee pan.md");
        charla.aplica(&hace("Agent", json!({"description": "Contar los panes", "prompt": "Todo"})));
        assert_eq!(que_hace(&charla, Estado::Trabaja, 2), "Espera a que acaben");
        // Aunque ya haya dicho lo suyo, sigue pendiente de ellos.
        charla.aplica(&Suceso::Texto("Los he puesto a ello".into()));
        assert_eq!(que_hace(&charla, Estado::Trabaja, 1), "Te contesta");
        assert_eq!(que_hace(&charla, Estado::Quieta, 1), "Espera a que acabe");
        assert_eq!(que_hace(&charla, Estado::Lista, 0), "Ha terminado");
        assert_eq!(que_hace(&charla, Estado::Espera, 3), "Te pide permiso");
    }
}
