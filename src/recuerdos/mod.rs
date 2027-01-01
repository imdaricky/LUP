// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que conviene recordar de cada proyecto: notas cortas, las mismas para todos sus chats, sus copias y la IA que sea. Las
//! apunta la persona, o las propone la IA y la persona dice que sí. Lo que Claude y Codex recuerdan por su cuenta es suyo:
//! aquí ni se lee ni se toca.

pub mod panel;

use std::path::{Path, PathBuf};

use gpui_kit::{App, BorrowAppContext as _, Global};
use serde::{Deserialize, Serialize};

use crate::copias::Copias;
use crate::disco;
use crate::enlace::secretos;
use crate::ias::Ia;
use crate::idioma::t;
use crate::largos::marcas::Marca;
use crate::piezas::ahora;

/// Las que se le dan a un chat al empezar. Con más, cuesta más y atiende peor.
const AL_EMPEZAR: usize = 6;
/// Más largo ya no es una nota.
pub const LARGO: usize = 400;
const CUANTAS: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Nota {
    pub texto: String,
    #[serde(default)]
    pub cuando: u64,
    /// La que la propuso. Sin ninguna, la escribió la persona.
    #[serde(default, deserialize_with = "crate::guardado::si_se_conoce")]
    pub de: Option<Ia>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DelProyecto {
    proyecto: PathBuf,
    apagada: bool,
    #[serde(deserialize_with = "crate::guardado::los_conocidos")]
    notas: Vec<Nota>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Recuerdos(#[serde(deserialize_with = "crate::guardado::los_conocidos")] Vec<DelProyecto>);

impl Global for Recuerdos {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Apuntada {
    Si,
    YaEstaba,
    Vacia,
    Larga,
    NoCabenMas,
}

impl Apuntada {
    pub fn dicho(self) -> &'static str {
        match self {
            Self::Si => t!("Recordado: lo sabrán los chats nuevos de este proyecto."),
            Self::YaEstaba => t!("Eso ya estaba recordado."),
            Self::Vacia => t!("No hay nada que recordar ahí."),
            Self::Larga => t!("Es demasiado largo para una nota: déjalo en una o dos frases."),
            Self::NoCabenMas => t!("Este proyecto ya tiene muchas notas: borra alguna antes."),
        }
    }
}

/// En una línea y sin claves, que es como se guarda.
fn en_limpio(texto: &str) -> String {
    let seguido = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    secretos::tapa(seguido.trim_start_matches(['-', '*', '•', '>', '#']).trim())
}

/// Las palabras que dicen algo, sin acentos ni mayúsculas.
fn palabras(texto: &str) -> Vec<String> {
    let sin_acento = |letra: char| match letra {
        'á' | 'à' => 'a',
        'é' | 'è' => 'e',
        'í' | 'ï' => 'i',
        'ó' | 'ò' => 'o',
        'ú' | 'ü' => 'u',
        otra => otra,
    };
    let limpio: String = texto.to_lowercase().chars().map(sin_acento).collect();
    limpio.split(|letra: char| !letra.is_alphanumeric()).filter(|palabra| palabra.chars().count() > 3).map(String::from).collect()
}

/// Cuántas de las que se piden salen también en la nota. Sin la última letra: «precio» es «precios».
fn se_parece(nota: &str, pide: &[String]) -> usize {
    let suyas = palabras(nota);
    let raiz = |palabra: &str| palabra.trim_end_matches('s').to_string();
    pide.iter().filter(|palabra| suyas.iter().any(|suya| raiz(suya) == raiz(palabra))).count()
}

impl Recuerdos {
    pub fn puestos(cx: &App) -> Self {
        cx.try_global().cloned().unwrap_or_default()
    }

    pub fn cambia<R>(cx: &mut App, como: impl FnOnce(&mut Self) -> R) -> R {
        cx.default_global::<Self>();
        cx.update_global(|recuerdos: &mut Self, _| como(recuerdos))
    }

    fn del(&self, proyecto: &Path) -> Option<&DelProyecto> {
        self.0.iter().find(|uno| disco::es_la_misma(&uno.proyecto, proyecto))
    }

    fn del_mut(&mut self, proyecto: &Path) -> &mut DelProyecto {
        let sitio = self.0.iter().position(|uno| disco::es_la_misma(&uno.proyecto, proyecto)).unwrap_or_else(|| {
            self.0.push(DelProyecto { proyecto: proyecto.into(), ..DelProyecto::default() });
            self.0.len() - 1
        });
        &mut self.0[sitio]
    }

    pub fn notas(&self, proyecto: &Path) -> &[Nota] {
        self.del(proyecto).map_or(&[], |suyo| &suyo.notas)
    }

    pub fn se_usa(&self, proyecto: &Path) -> bool {
        self.del(proyecto).is_none_or(|suyo| !suyo.apagada)
    }

    pub fn enciende(&mut self, proyecto: &Path, si: bool) {
        self.del_mut(proyecto).apagada = !si;
    }

    pub fn apunta(&mut self, proyecto: &Path, texto: &str, de: Option<Ia>) -> Apuntada {
        self.pon(proyecto, None, texto, de)
    }

    pub fn corrige(&mut self, proyecto: &Path, cual: usize, texto: &str) -> Apuntada {
        self.pon(proyecto, Some(cual), texto, None)
    }

    fn pon(&mut self, proyecto: &Path, cual: Option<usize>, texto: &str, de: Option<Ia>) -> Apuntada {
        let texto = en_limpio(texto);
        if texto.is_empty() {
            return Apuntada::Vacia;
        }
        if texto.chars().count() > LARGO {
            return Apuntada::Larga;
        }
        let notas = &mut self.del_mut(proyecto).notas;
        if notas.iter().enumerate().any(|(n, otra)| Some(n) != cual && otra.texto.to_lowercase() == texto.to_lowercase()) {
            return Apuntada::YaEstaba;
        }
        let caben = notas.len() < CUANTAS;
        match cual.and_then(|cual| notas.get_mut(cual)) {
            Some(nota) if nota.texto == texto => {}
            // La ha escrito ella: ya no es lo que propuso nadie.
            Some(nota) => *nota = Nota { texto, cuando: ahora(), de: None },
            None if caben => notas.push(Nota { texto, cuando: ahora(), de }),
            None => return Apuntada::NoCabenMas,
        }
        Apuntada::Si
    }

    pub fn borra(&mut self, proyecto: &Path, cual: usize) -> Option<Nota> {
        let notas = &mut self.del_mut(proyecto).notas;
        (cual < notas.len()).then(|| notas.remove(cual))
    }

    /// Una que se acaba de borrar, donde estaba.
    pub fn devuelve(&mut self, proyecto: &Path, cual: usize, nota: Nota) {
        let notas = &mut self.del_mut(proyecto).notas;
        notas.insert(cual.min(notas.len()), nota);
    }

    /// Las que le vienen bien a lo que se pide. Si caben todas, todas; si no, las que más se parecen y, a igualdad, las
    /// últimas.
    pub fn para(&self, proyecto: &Path, pide: &str) -> Vec<&Nota> {
        let Some(suyo) = self.del(proyecto).filter(|suyo| !suyo.apagada) else { return vec![] };
        let pide = palabras(pide);
        let mut elegidas: Vec<(usize, &Nota)> = suyo.notas.iter().enumerate().collect();
        elegidas.sort_by_key(|(n, nota)| std::cmp::Reverse((se_parece(&nota.texto, &pide), nota.cuando, *n)));
        elegidas.truncate(AL_EMPEZAR);
        elegidas.sort_by_key(|(n, _)| *n);
        elegidas.into_iter().map(|(_, nota)| nota).collect()
    }
}

/// De quién son las notas de un chat: una copia de trabajo recuerda lo mismo que su proyecto.
pub fn de_quien(carpeta: &Path, cx: &App) -> PathBuf {
    Copias::proyecto_de(carpeta, cx).to_path_buf()
}

/// Lo que se le cuenta a la IA con su primer mensaje. Claude y Codex ya recuerdan cosas: eso no lo tienen que repetir.
pub fn al_empezar(notas: &[&Nota], ia: Ia) -> String {
    let suyas: String = notas.iter().map(|nota| format!("\n- {}", nota.texto)).collect();
    let ya_lo_sabe = if matches!(ia, Ia::Claude | Ia::Codex) { t!(" ni en lo que tú ya recuerdas por tu cuenta") } else { "" };
    t!(
        "La persona guarda estas notas de este proyecto para todos sus chats:{suyas}\nSi descubres algo del proyecto que haría \
         falta saber en otro chat, y no está aquí{ya_lo_sabe}, proponlo en una frase corta entre {} y {}. La persona decide \
         si se guarda. Nunca claves ni contraseñas.",
        Marca::Recuerda.abre(),
        Marca::Recuerda.cierra()
    )
}

#[cfg(test)]
mod pruebas {
    use std::path::Path;

    use super::{AL_EMPEZAR, Apuntada, LARGO, Nota, Recuerdos, al_empezar};
    use crate::ias::Ia;

    const PAN: &str = r"C:\pan";

    fn con(notas: &[&str]) -> Recuerdos {
        let mut recuerdos = Recuerdos::default();
        for nota in notas {
            assert_eq!(recuerdos.apunta(Path::new(PAN), nota, None), Apuntada::Si);
        }
        recuerdos
    }

    fn textos(notas: Vec<&Nota>) -> Vec<&str> {
        notas.into_iter().map(|nota| nota.texto.as_str()).collect()
    }

    #[test]
    fn cada_proyecto_tiene_las_suyas_y_no_se_repiten() {
        let mut recuerdos = con(&["Los precios van con coma"]);
        let pan = Path::new(PAN);
        assert_eq!(recuerdos.apunta(pan, "- los PRECIOS van\n con coma ", Some(Ia::Claude)), Apuntada::YaEstaba);
        assert_eq!(recuerdos.apunta(pan, "  ", None), Apuntada::Vacia);
        assert_eq!(recuerdos.apunta(pan, &"a ".repeat(LARGO), None), Apuntada::Larga);
        assert_eq!((recuerdos.notas(pan).len(), recuerdos.notas(Path::new(r"C:\otro")).len()), (1, 0));
        assert_eq!(recuerdos.corrige(pan, 0, "Los precios, con coma y dos decimales"), Apuntada::Si);
        let borrada = recuerdos.borra(pan, 0).unwrap();
        assert_eq!((borrada.texto.as_str(), recuerdos.borra(pan, 0)), ("Los precios, con coma y dos decimales", None));
        recuerdos.devuelve(pan, 7, borrada);
        assert_eq!(recuerdos.notas(pan).len(), 1);
    }

    #[test]
    fn las_claves_no_llegan_a_guardarse() {
        let recuerdos = con(&["La clave de la web es sk-ant-api03-AbCdEf0123456789AbCdEf0123456789"]);
        let nota = &recuerdos.notas(Path::new(PAN))[0].texto;
        assert!(nota.starts_with("La clave de la web es ") && !nota.contains("AbCdEf"), "{nota}");
    }

    #[test]
    fn a_un_chat_le_llegan_pocas_y_las_que_le_vienen_bien() {
        let notas: Vec<String> = (1..=9).map(|n| format!("Nota número {n}")).collect();
        let mut recuerdos = con(&notas.iter().map(String::as_str).collect::<Vec<_>>());
        recuerdos.0[0].notas.insert(0, Nota { texto: "El horario está en horario.md".into(), cuando: 0, de: None });
        let pan = Path::new(PAN);
        let dadas = textos(recuerdos.para(pan, "cambia los horarios del sábado"));
        assert_eq!((dadas.len(), dadas[0]), (AL_EMPEZAR, "El horario está en horario.md"));
        // Si no se parece ninguna, las últimas.
        assert_eq!(textos(recuerdos.para(pan, "hola"))[0], "Nota número 4");
        recuerdos.enciende(pan, false);
        assert!(recuerdos.para(pan, "horario").is_empty() && !recuerdos.se_usa(pan) && !recuerdos.notas(pan).is_empty());
    }

    #[test]
    fn se_le_dice_que_puede_proponer_y_que_no_repita_lo_que_ya_recuerda() {
        let recuerdos = con(&["El pan, a 2,40 €"]);
        let notas = recuerdos.para(Path::new(PAN), "");
        let dicho = al_empezar(&notas, Ia::Claude);
        assert!(dicho.contains("\n- El pan, a 2,40 €\n") && dicho.contains("<lup-recuerda>") && dicho.contains("ya recuerdas"));
        assert!(!al_empezar(&notas, Ia::OpenCode).contains("ya recuerdas"));
    }

    #[test]
    fn lo_guardado_se_lee_igual_y_lo_raro_no_borra_lo_demas() {
        let recuerdos = con(&["El pan, a 2,40 €"]);
        let escrito = serde_json::to_string(&recuerdos).unwrap();
        assert_eq!(serde_json::from_str::<Recuerdos>(&escrito).unwrap(), recuerdos);
        let raro = r#"[7,{"proyecto":"C:\\pan","algo":1,"notas":[{"texto":"El pan","de":"Una que aún no existe"},"rara"]}]"#;
        let leido: Recuerdos = serde_json::from_str(raro).unwrap();
        assert_eq!(leido.notas(Path::new(PAN)), [Nota { texto: "El pan".into(), cuando: 0, de: None }]);
    }
}
