// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que Lup le cuenta a la IA y no ha escrito la persona: en qué carpeta trabaja y qué ha pasado con sus cambios. Va
//! delante del siguiente mensaje, y en la conversación no sale.

use crate::copias::Copia;
use crate::guardado::HiloGuardado;
use crate::ias::Ia;
use crate::idioma::t;

/// Lo que hay que contarle está en `HiloGuardado::mudado`. Aquí, si el mensaje que se está contestando lo lleva: hasta
/// que no acaba bien no se da por leído, porque su programa puede cerrarse antes, y entonces tiene que volver a ir.
#[derive(Default)]
pub(super) struct Nota {
    va: bool,
}

impl Nota {
    /// El mensaje, con la nota delante si hay alguna.
    pub fn delante_de(&mut self, texto: &str, hilo: &HiloGuardado) -> String {
        // Una orden tiene que ir la primera: lo que haya que decirle espera al mensaje siguiente.
        let nota = hilo.mudado.as_deref().filter(|_| !texto.starts_with('/'));
        self.va = nota.is_some();
        con_la_nota(nota, texto, hilo.ia)
    }

    pub fn acaba_el_turno(&mut self, bien: bool, hilo: &mut HiloGuardado) {
        if std::mem::take(&mut self.va) && bien {
            hilo.mudado = None;
        }
    }
}

/// Claude tiene una marca para lo que no ha escrito la persona, y luego no se enseña.
fn con_la_nota(nota: Option<&str>, texto: &str, ia: Ia) -> String {
    match nota {
        None => texto.to_string(),
        Some(nota) if ia == Ia::Claude => format!("<system-reminder>\n{nota}\n</system-reminder>\n\n{texto}"),
        Some(nota) => t!("(Nota de Lup: {nota})\n\n{texto}"),
    }
}

/// Lo que tiene que saber quien empieza en una copia. Cada una tiene su carpeta y su rama, pero lo que se aparta con
/// «git stash» va a un montón común, y otra IA podría recogerlo en la suya.
pub(super) fn al_empezar_en(copia: &Copia) -> String {
    let (suya, de_verdad) = (copia.carpeta(), &copia.proyecto);
    let puerto = copia.puerto.map(|puerto| {
        t!(
            " Si pones en marcha un servidor para probar algo, usa el puerto {puerto}, que es solo tuyo: lo tienes en las \
             variables LUP_PORT y PORT."
        )
    });
    t!(
        "Trabajas en una copia del proyecto que Lup ha hecho para ti: {}, en la rama {}. La carpeta de verdad es {}, \
         y ahí no cambies nada: la persona decide luego si se lleva tus cambios. No uses «git stash»: es el mismo para \
         todas las copias y para la carpeta de verdad, y se mezclaría lo de unos con lo de otros. Si tienes que \
         apartar algo, guárdalo en tu rama.{}",
        suya.display(),
        copia.rama,
        de_verdad.display(),
        puerto.unwrap_or_default()
    )
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::{Nota, al_empezar_en};
    use crate::copias::Copia;
    use crate::copias::pruebas::de_mentira;
    use crate::guardado::HiloGuardado;
    use crate::ias::Ia;

    fn hilo(ia: Ia, nota: Option<&str>) -> HiloGuardado {
        let hilo = json!({"id": 7, "ia": ia, "proyecto": "C:\\pan", "titulo": "Carta", "modo": "", "cuando": 0});
        HiloGuardado { mudado: nota.map(String::from), ..serde_json::from_value(hilo).unwrap() }
    }

    #[test]
    fn lo_que_hay_que_decirle_va_delante_del_mensaje() {
        let dice = |ia, nota| Nota::default().delante_de("hola", &hilo(ia, nota));
        assert_eq!(dice(Ia::Claude, None), "hola");
        // Lo que va así, Claude lo sabe y al volver a leer la conversación no sale.
        let a_claude = dice(Ia::Claude, Some("Estás en otra carpeta."));
        assert_eq!(a_claude, "<system-reminder>\nEstás en otra carpeta.\n</system-reminder>\n\nhola");
        let a_otra = dice(Ia::Codex, Some("Estás en otra carpeta."));
        assert_eq!(a_otra, "(Nota de Lup: Estás en otra carpeta.)\n\nhola");
    }

    /// Si su programa se cierra antes de leerla, al repetir el mensaje tiene que volver a ir.
    #[test]
    fn la_nota_va_hasta_que_contesta_a_un_mensaje_que_la_llevaba() {
        let (mut nota, mut hilo) = (Nota::default(), hilo(Ia::Codex, Some("Estás en otra carpeta.")));
        let con_ella = "(Nota de Lup: Estás en otra carpeta.)\n\nsigue";
        assert_eq!(nota.delante_de("sigue", &hilo), con_ella);
        nota.acaba_el_turno(false, &mut hilo);
        assert_eq!(nota.delante_de("sigue", &hilo), con_ella);
        nota.acaba_el_turno(true, &mut hilo);
        assert_eq!(nota.delante_de("sigue", &hilo), "sigue");
        // Una orden va sola, y que acabe bien no quiere decir que se la haya leído.
        hilo.mudado = Some("Y ahora en otra.".into());
        assert_eq!(nota.delante_de("/compact", &hilo), "/compact");
        nota.acaba_el_turno(true, &mut hilo);
        assert!(nota.delante_de("sigue", &hilo).contains("Y ahora en otra."));
    }

    #[test]
    fn al_empezar_en_una_copia_sabe_donde_esta_y_que_no_es_solo_suyo() {
        let copia = de_mentira("Claude", 3);
        let dicho = al_empezar_en(&copia);
        for dato in [r"C:\copias\pan\claude-3", r"C:\pan", "lup/claude-3", "«git stash»"] {
            assert!(dicho.contains(dato), "{dato}: {dicho}");
        }
        assert!(!dicho.contains("PORT"));
        let dicho = al_empezar_en(&Copia { puerto: Some(4101), ..copia });
        assert!(dicho.contains("el puerto 4101") && dicho.contains("LUP_PORT"), "{dicho}");
    }
}
