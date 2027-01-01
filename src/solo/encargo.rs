// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El encargo que la persona deja con «/away»: qué se le dice a la IA, cuándo está cumplido y cuándo se para aunque no
//! lo esté. Lo mismo para todas: lo que cada una tenga por su cuenta para perseguir un objetivo va por debajo.

use serde::{Deserialize, Serialize};

use super::limites::Motivo;
use super::se_ve::{COMPRUEBA, SE_ACABA, SIGUE};
use crate::ias::{Habla, Ia};
use crate::idioma::{di, t};

pub const ORDEN: &str = "/away";
/// Claude no admite más de 4.000 letras en un objetivo, y detrás va cuándo se para.
pub const CABE: usize = 3_000;
/// Las veces que se le manda seguir o comprobar.
pub const VUELTAS: u32 = 15;
pub const DURA: u64 = 4 * 3_600;

const CUMPLIDO: &str = "OBJETIVO CUMPLIDO";
const NO_SE_PUEDE: &str = "NO SE PUEDE";

/// Lo que va en `after-restart.json` mientras dura, y de donde sale luego el resumen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Encargo {
    pub objetivo: String,
    /// Segundos desde 1970.
    pub empezo: u64,
    pub hasta: u64,
    pub vueltas: u32,
    /// Ha dicho que está, y lo está comprobando otra vez.
    pub comprueba: bool,
    /// Ya se ha esperado una vez a que se reinicie el plan.
    pub ha_esperado: bool,
    /// Con qué nombre se guardó cómo estaba la carpeta.
    pub punto: String,
    /// El modo que tenía el chat, para dejárselo igual.
    pub modo: String,
    /// Lo que ha querido hacer y no se le ha dejado: qué, y por qué.
    pub negados: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fin {
    /// Cumplido y comprobado otra vez.
    Cumplido,
    /// Lo dice ella, y por qué.
    NoPuede(String),
    Vueltas,
    Tiempo,
    /// La persona ha vuelto, o lo ha parado.
    Vuelta,
    SinPlan,
    Fallo(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Toca {
    Sigue,
    Comprueba,
    Acaba(Fin),
}

impl Encargo {
    pub fn nuevo(objetivo: String, modo: String, ahora: u64) -> Self {
        // Sin dos iguales: al volver hay que encontrar el suyo.
        let punto = format!("me-voy-{ahora}");
        Self { objetivo, empezo: ahora, hasta: ahora + DURA, punto, modo, ..Self::default() }
    }

    /// Con el turno acabado: lo último que ha dicho, y si en él ha cambiado algún archivo.
    pub fn que_toca(&mut self, dicho: &str, ha_cambiado: bool, ahora: u64) -> Toca {
        match marca(dicho) {
            Some(Marca::NoPuede(porque)) => return Toca::Acaba(Fin::NoPuede(porque)),
            // Si al comprobarlo ha tenido que arreglar algo, no estaba: se vuelve a mirar.
            Some(Marca::Cumplido) if self.comprueba && !ha_cambiado => return Toca::Acaba(Fin::Cumplido),
            _ => {}
        }
        if ahora >= self.hasta {
            return Toca::Acaba(Fin::Tiempo);
        }
        if self.vueltas >= VUELTAS {
            return Toca::Acaba(Fin::Vueltas);
        }
        self.vueltas += 1;
        self.comprueba = marca(dicho).is_some();
        if self.comprueba { Toca::Comprueba } else { Toca::Sigue }
    }

    pub fn niega(&mut self, que: String, motivo: Motivo) {
        let uno = (que, motivo.dicho().to_string());
        // Suelen insistir: con decirlo una vez basta. Y un archivo no puede crecer sin fin.
        if !self.negados.contains(&uno) && self.negados.len() < 40 {
            self.negados.push(uno);
        }
    }

    /// El primer mensaje. Con Claude es su propia orden, y lo que no puede hacer se le dice al abrirlo.
    pub fn empieza(&self, ia: Ia) -> String {
        let objetivo = &self.objetivo;
        if ia == Ia::Claude {
            return t!(
                "/goal {objetivo}\n\n{SE_ACABA} «{CUMPLIDO}» o empiece por «{NO_SE_PUEDE}», or stop after {VUELTAS} turns.",
                SE_ACABA = di(SE_ACABA)
            );
        }
        t!("{}\n\nEl objetivo:\n{objetivo}", self.normas())
    }

    /// Lo que se le pide. Lo que además se puede impedir lo impide `limites`.
    pub fn normas(&self) -> String {
        t!(
            "La persona se ha ido y te deja un objetivo. Sigue hasta cumplirlo sin preguntar: no hay nadie para contestar. \
             Si dudas, elige lo más prudente y cuéntalo al acabar.\n\
             Trabaja solo dentro de esta carpeta. No uses git push, no borres ramas, no tires trabajo con git reset --hard \
             ni nada parecido, y no abras archivos de claves. Si Lup te dice que no a algo, sigue sin eso y no busques \
             otra manera de hacerlo.\n\
             Antes de darlo por acabado, compruébalo de verdad: pasa las pruebas, ejecútalo o vuelve a leerlo.\n\
             Cuando esté cumplido y comprobado, cuenta en pocas frases qué has hecho y escribe en la última línea: {CUMPLIDO}\n\
             Si no se puede cumplir, escribe en la última línea: {NO_SE_PUEDE}: y el motivo."
        )
    }

    /// Lo que se ve en el chat y lo que lee ella.
    pub fn mensaje(&self, toca: &Toca) -> Option<(&'static str, String)> {
        let objetivo = &self.objetivo;
        match toca {
            Toca::Sigue => Some((
                di(SIGUE.1),
                t!(
                    "{}\n\n{objetivo}\n\n\
                     Cuando esté cumplido y comprobado, escribe en la última línea: {CUMPLIDO}\n\
                     Si no se puede, escribe en la última línea: {NO_SE_PUEDE}: y el motivo.",
                    di(SIGUE.0)
                ),
            )),
            Toca::Comprueba => Some((
                di(COMPRUEBA.1),
                t!(
                    "{} que el objetivo está cumplido, como si lo hubiera hecho otra persona y no te fiaras.\n\n{objetivo}\n\n\
                     Vuelve a pasar las pruebas o a leer lo que has hecho, y si falta algo, arréglalo. Si está todo, di en \
                     una o dos frases cómo lo has comprobado y escribe en la última línea: {CUMPLIDO}\n\
                     Si no se puede, escribe en la última línea: {NO_SE_PUEDE}: y el motivo.",
                    di(COMPRUEBA.0)
                ),
            )),
            Toca::Acaba(_) => None,
        }
    }
}

/// Las que traen su propia manera de perseguir un objetivo: al acabar un turno pueden empezar otro sin que nadie lo pida.
pub fn sigue_por_su_cuenta(ia: Ia) -> bool {
    matches!(ia.ficha().habla, Habla::Claude | Habla::Codex)
}

impl Fin {
    pub fn dicho(&self) -> String {
        match self {
            Self::Cumplido => t!("Está hecho, y comprobado dos veces.").into(),
            Self::NoPuede(porque) if porque.is_empty() => t!("Dice que no se puede.").into(),
            Self::NoPuede(porque) => t!("Dice que no se puede: {porque}"),
            Self::Vueltas => t!("Se ha parado: llevaba {VUELTAS} vueltas y no lo daba por acabado."),
            Self::Tiempo => t!("Se ha parado: han pasado {} horas.", DURA / 3_600),
            Self::Vuelta => t!("Se ha quedado donde iba.").into(),
            Self::SinPlan => t!("Se ha acabado el plan.").into(),
            Self::Fallo(porque) => t!("Se ha parado por un error: {porque}"),
        }
    }
}

enum Marca {
    Cumplido,
    NoPuede(String),
}

/// La última línea manda: que lo nombre de pasada no es que lo haya acabado.
fn marca(dicho: &str) -> Option<Marca> {
    let adorno = |letra: char| letra.is_whitespace() || "*_`#>«»\"".contains(letra);
    let ultima = dicho.lines().rev().map(|linea| linea.trim_matches(adorno)).find(|linea| !linea.is_empty())?;
    let alta = ultima.to_uppercase();
    if alta.trim_end_matches(['.', '!']) == CUMPLIDO {
        return Some(Marca::Cumplido);
    }
    let detras = alta.strip_prefix(NO_SE_PUEDE)?;
    // «No se puede negar que…» no es la marca.
    if !detras.is_empty() && !detras.starts_with([':', '.']) {
        return None;
    }
    let porque: String = ultima.chars().skip(NO_SE_PUEDE.chars().count()).collect();
    Some(Marca::NoPuede(porque.trim_matches([':', '.', ' ']).to_string()))
}

/// Lo que se escribe detrás de «/away». Nada, si no es esa orden.
pub fn pedido(texto: &str) -> Option<&str> {
    let detras = texto.trim().strip_prefix(ORDEN)?;
    (detras.is_empty() || detras.starts_with(char::is_whitespace)).then(|| detras.trim())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn nuevo() -> Encargo {
        Encargo::nuevo("Que pasen las pruebas".into(), "default".into(), 1_000)
    }

    #[test]
    fn se_cumple_cuando_lo_dice_dos_veces_y_la_segunda_sin_tocar_nada() {
        let mut uno = nuevo();
        assert_eq!(uno.que_toca("Voy por la mitad.", true, 1_100), Toca::Sigue);
        assert_eq!(uno.que_toca("Ya pasan.\n\nOBJETIVO CUMPLIDO", true, 1_200), Toca::Comprueba);
        // Al comprobarlo ha encontrado algo: no vale hasta que lo mire sin tener que arreglar nada.
        assert_eq!(uno.que_toca("Faltaba una.\n**OBJETIVO CUMPLIDO.**", true, 1_300), Toca::Comprueba);
        assert_eq!(uno.que_toca("Todo pasa.\nObjetivo cumplido", false, 1_400), Toca::Acaba(Fin::Cumplido));
        // Si al comprobarlo no lo da por bueno, vuelta a empezar.
        let mut otro = nuevo();
        assert_eq!(otro.que_toca("OBJETIVO CUMPLIDO", false, 1_100), Toca::Comprueba);
        assert_eq!(otro.que_toca("Pues no, falta la carta.", false, 1_200), Toca::Sigue);
        assert_eq!(otro.que_toca("OBJETIVO CUMPLIDO", false, 1_300), Toca::Comprueba);
    }

    #[test]
    fn no_sigue_para_siempre() {
        let mut uno = nuevo();
        for _ in 0..VUELTAS {
            assert_eq!(uno.que_toca("Sigo.", true, 1_100), Toca::Sigue);
        }
        assert_eq!(uno.que_toca("Sigo.", true, 1_100), Toca::Acaba(Fin::Vueltas));
        assert_eq!(nuevo().que_toca("Sigo.", true, 1_000 + DURA), Toca::Acaba(Fin::Tiempo));
        // Si justo acaba de cumplirse, cumplido está.
        let mut justo = Encargo { comprueba: true, vueltas: VUELTAS, ..nuevo() };
        assert_eq!(justo.que_toca("OBJETIVO CUMPLIDO", false, 1_000 + DURA), Toca::Acaba(Fin::Cumplido));
    }

    #[test]
    fn solo_cuenta_la_ultima_linea() {
        let toca = |dicho: &str| nuevo().que_toca(dicho, false, 1_100);
        assert_eq!(toca("Cuando acabe diré OBJETIVO CUMPLIDO y ya está."), Toca::Sigue);
        assert_eq!(toca("OBJETIVO CUMPLIDO\nAunque falta mirar la carta."), Toca::Sigue);
        assert_eq!(toca("No se puede negar que va bien."), Toca::Sigue);
        assert_eq!(toca(""), Toca::Sigue);
        assert_eq!(toca("He mirado.\nNO SE PUEDE: falta la clave de la API."), Toca::Acaba(Fin::NoPuede("falta la clave de la API".into())));
        assert_eq!(toca("NO SE PUEDE"), Toca::Acaba(Fin::NoPuede(String::new())));
    }

    #[test]
    fn a_cada_una_se_le_dice_a_su_manera_y_lo_mismo() {
        let uno = nuevo();
        let claude = uno.empieza(Ia::Claude);
        assert!(claude.starts_with("/goal Que pasen las pruebas") && claude.contains("stop after 15 turns"), "{claude}");
        let largo = Encargo { objetivo: "ñ".repeat(CABE), ..nuevo() };
        assert!(largo.empieza(Ia::Claude).chars().count() <= 4_000 + "/goal ".len());
        for ia in [Ia::Codex, Ia::OpenCode] {
            let dicho = uno.empieza(ia);
            assert!(dicho.contains("git push") && dicho.ends_with("Que pasen las pruebas") && dicho.contains(CUMPLIDO), "{dicho}");
        }
        // Lo que se ve en el chat dice quién lo manda.
        for toca in [Toca::Sigue, Toca::Comprueba] {
            let (se_ve, lee) = uno.mensaje(&toca).unwrap();
            assert!(se_ve.starts_with("Lup:") && lee.contains("lo manda Lup") && lee.contains(&uno.objetivo));
        }
        assert_eq!(uno.mensaje(&Toca::Acaba(Fin::Cumplido)), None);
    }

    #[test]
    fn la_orden_es_esa_y_no_otra_que_empiece_igual() {
        assert_eq!(pedido("/away  que pasen las pruebas "), Some("que pasen las pruebas"));
        assert_eq!(pedido("/away"), Some(""));
        assert_eq!((pedido("/awayday hola"), pedido("me voy /away"), pedido("hola")), (None, None, None));
    }

    #[test]
    fn lo_negado_se_apunta_una_vez() {
        let mut uno = nuevo();
        for _ in 0..3 {
            uno.niega("git push".into(), Motivo::Publica);
        }
        assert_eq!(uno.negados, [("git push".to_string(), "saca cosas de este ordenador".to_string())]);
    }
}
