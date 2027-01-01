// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La nota con la que se sigue: qué se pidió, qué se ha decidido, qué archivos y qué falta. La escribe la misma IA, que es
//! quien lo sabe; si no la escribe, la hace Lup con lo que se ve.

use crate::charla::{Hecho, Pieza};
use crate::ias::Ia;
use crate::idioma::{di, t};
use crate::motor::herramienta::{cambios, recorta};

use super::marcas::Marca;

const APARTADOS: &str = "1. Qué se ha pedido, con las palabras de la persona si importan.\n\
     2. Qué se ha decidido, y por qué. También lo que se ha probado y no ha servido.\n\
     3. Qué archivos: la ruta de cada uno y qué se ha hecho en él.\n\
     4. Qué falta, y por dónde seguir exactamente.";

/// Lo que se le dice a una IA que no ha escrito la persona, con la misma forma que lo demás que le cuenta Lup.
pub fn de_lup(dicho: &str, ia: Ia) -> String {
    if ia == Ia::Claude { format!("<system-reminder>\n{dicho}\n</system-reminder>") } else { t!("(Nota de Lup: {dicho})") }
}

fn como_es() -> String {
    t!(
        "Escríbela entre {} y {}, en el idioma de la persona, concreta y en menos de 500 palabras, con estos apartados:\n\
         {APARTADOS}\nNo pongas claves ni contraseñas.",
        Marca::Nota.abre(),
        Marca::Nota.cierra(),
        APARTADOS = di(APARTADOS)
    )
}

/// Cuando no está en nada.
pub fn pide(ia: Ia) -> String {
    de_lup(
        &t!(
            "Esta conversación ya es muy larga y va a seguir en otra limpia, en la que no recordarás nada de esta. No hagas \
             nada más ni uses herramientas: escribe solo la nota que vas a leer al empezar. {}",
            como_es()
        ),
        ia,
    )
}

/// Con el encargo a medias.
pub fn pide_que_pare(ia: Ia) -> String {
    de_lup(
        &t!(
            "Esta conversación se está quedando sin sitio y va a seguir en otra limpia, en la que no recordarás nada de esta. \
             Para en el primer buen sitio: acaba lo que tengas entre manos, sin dejar ningún archivo a medias, y no empieces \
             nada nuevo ni dejes nada de fondo. Entonces acaba tu turno con la nota que vas a leer al empezar. {}",
            como_es()
        ),
        ia,
    )
}

/// Lo que va delante de lo primero que se le diga en la limpia.
pub fn al_empezar(nota: &str) -> String {
    t!(
        "Esta conversación sigue a otra que se hizo larga. La persona la ve entera; tú solo tienes esta nota. Los archivos \
         pueden haber cambiado: míralos antes de tocarlos.\n\n{nota}"
    )
}

/// Detrás de la nota, si se le ha pedido que parara.
pub const A_MEDIAS: &str = "Estabas a mitad de eso: sigue por donde dice la nota, sin repetir lo que ya está hecho.";

/// Si la persona vuelve a la de antes después de haber seguido en la limpia.
pub const HA_VUELTO: &str = "La persona siguió un rato en otra conversación y ha vuelto a esta. Los archivos pueden haber \
     cambiado desde lo último que recuerdas: míralos antes de tocarlos.";

/// El mensaje con el que sigue ella sola. A Claude no le sale como si lo hubiera escrito la persona.
pub fn sigue(ia: Ia) -> String {
    let dicho = t!("Sigue con lo que falta. Si ya no falta nada, dilo en una línea.");
    if ia == Ia::Claude { de_lup(dicho, ia) } else { dicho.into() }
}

const LA_ANTERIOR: usize = 4_000;
const UN_PEDIDO: usize = 500;
const LO_ULTIMO: usize = 1_500;
const PEDIDOS: usize = 5;
const ARCHIVOS: usize = 30;

/// La que hace Lup con lo que se ve desde la última raya. Nada, si no se ha hablado.
pub fn la_de_lup(piezas: &[Pieza]) -> Option<String> {
    let desde = piezas.iter().rposition(|pieza| *pieza == Pieza::DeNuevo).map_or(0, |ix| ix + 1);
    let (mut pedidos, mut archivos, mut falta, mut ultima) = (vec![], Vec::<String>::new(), vec![], None);
    let mut anterior = vec![];
    for pieza in &piezas[desde..] {
        match pieza {
            // Ya empezó con una: sin ella se perdería todo lo de más atrás.
            Pieza::Limpio(como) => anterior.push(recorta(como.nota.trim(), LA_ANTERIOR)),
            Pieza::Persona { texto, .. } if !texto.trim().is_empty() => pedidos.push(format!("- {}", recorta(texto.trim(), UN_PEDIDO))),
            Pieza::Respuesta { texto, .. } => ultima = Some(texto.trim()),
            Pieza::Paso(paso) => {
                for cambio in cambios(&paso.nombre, &paso.entrada) {
                    let ruta = format!("- {}", cambio.ruta);
                    archivos.retain(|otra| *otra != ruta);
                    archivos.push(ruta);
                }
            }
            Pieza::Lista(cosas) => {
                falta = cosas.iter().filter(|(_, hecho)| *hecho != Hecho::Hecho).map(|(cosa, _)| format!("- {cosa}")).collect();
            }
            _ => {}
        }
    }
    if pedidos.is_empty() && anterior.is_empty() {
        return None;
    }
    // Lo primero dice de qué va; lo último, por dónde se iba.
    if pedidos.len() > PEDIDOS {
        pedidos.drain(1..pedidos.len() - (PEDIDOS - 1));
    }
    archivos.drain(..archivos.len().saturating_sub(ARCHIVOS));
    let ultima = ultima.filter(|dicho| !dicho.is_empty()).map(|dicho| vec![recorta(dicho, LO_ULTIMO)]).unwrap_or_default();
    let apartados = [
        (t!("De más atrás"), anterior),
        (t!("Qué se ha pedido"), pedidos),
        (t!("Qué archivos se han cambiado"), archivos),
        (t!("Qué falta"), falta),
        (t!("Lo último que dijiste"), ultima),
    ];
    let dichos = apartados.into_iter().filter(|(_, cosas)| !cosas.is_empty());
    Some(dichos.map(|(titulo, cosas)| format!("{titulo}:\n{}", cosas.join("\n"))).collect::<Vec<_>>().join("\n\n"))
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::*;
    use crate::charla::{Charla, Paso};

    fn persona(texto: &str) -> Pieza {
        let mut charla = Charla::default();
        charla.persona(texto.into(), 0);
        charla.piezas.remove(0)
    }

    fn paso(nombre: &str, entrada: serde_json::Value) -> Pieza {
        Pieza::Paso(Paso { id: "p".into(), nombre: nombre.into(), entrada, resultado: None, ayudante: vec![] })
    }

    #[test]
    fn lo_que_le_dice_lup_no_parece_de_la_persona() {
        assert!(pide(Ia::Claude).starts_with("<system-reminder>\n") && pide(Ia::Claude).ends_with("\n</system-reminder>"));
        assert!(pide_que_pare(Ia::Codex).starts_with("(Nota de Lup: ") && pide_que_pare(Ia::Codex).ends_with(')'));
        for pide in [pide(Ia::Claude), pide_que_pare(Ia::Claude)] {
            assert!(pide.contains(Marca::Nota.abre()) && pide.contains("Qué falta"), "{pide}");
        }
        assert!(al_empezar("Pedido: pan").ends_with("\n\nPedido: pan"));
        assert!(sigue(Ia::Claude).starts_with("<system-reminder>") && sigue(Ia::Codex).starts_with("Sigue"));
    }

    #[test]
    fn si_no_la_escribe_ella_la_hace_lup_con_lo_que_se_ve() {
        let piezas = [
            persona("Esto era de antes"),
            Pieza::DeNuevo,
            persona("Pon al día la carta"),
            paso("Read", json!({"file_path": "ventas.csv"})),
            paso("Edit", json!({"file_path": "carta.md", "old_string": "higo", "new_string": "calabaza"})),
            paso("Edit", json!({"file_path": "carta.md", "old_string": "2", "new_string": "3"})),
            Pieza::Lista(vec![("La carta".into(), Hecho::Hecho), ("El horario".into(), Hecho::Pendiente)]),
            Pieza::Respuesta { texto: "La carta ya está.".into(), acabada: true, cuando: None },
        ];
        let nota = la_de_lup(&piezas).unwrap();
        assert_eq!(
            nota,
            "Qué se ha pedido:\n- Pon al día la carta\n\nQué archivos se han cambiado:\n- carta.md\n\nQué falta:\n- El horario\n\n\
             Lo último que dijiste:\nLa carta ya está."
        );
        assert_eq!(la_de_lup(&piezas[..2]), None);
    }

    #[test]
    fn la_segunda_vez_no_se_pierde_lo_de_la_primera() {
        let como = crate::largos::Limpieza { nota: "Pedido: pan".into(), de_lup: false, sesion: None, lleno: None };
        let edita = paso("Edit", json!({"file_path": "carta.md", "old_string": "a", "new_string": "b"}));
        let nota = la_de_lup(&[Pieza::DeNuevo, Pieza::Limpio(como), edita]).unwrap();
        assert_eq!(nota, "De más atrás:\nPedido: pan\n\nQué archivos se han cambiado:\n- carta.md");
    }

    #[test]
    fn de_muchos_encargos_se_queda_con_el_primero_y_los_ultimos() {
        let piezas: Vec<Pieza> = (1..=9).map(|n| persona(&format!("encargo {n}"))).collect();
        let nota = la_de_lup(&piezas).unwrap();
        assert_eq!(nota, "Qué se ha pedido:\n- encargo 1\n- encargo 6\n- encargo 7\n- encargo 8\n- encargo 9");
    }
}
