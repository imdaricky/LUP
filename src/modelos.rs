//! Con qué modelo va una IA y cuánto piensa, dicho como se habla.

use crate::guardado::Gusto;
use crate::ias::Ia;
use crate::motor::{Capacidades, Modelo};

/// No haber elegido ninguno: el que ella use.
pub const EL_DE_SIEMPRE: &str = "El de siempre";

/// Lo mismo donde no se ve de qué IA es. Ella va delante: en una columna estrecha, lo de detrás se corta.
pub fn el_de_siempre_de(ia: Ia) -> String {
    format!("{}, el de siempre", ia.nombre())
}

/// Cuánto piensa antes de contestar: como se le pide, con el nombre que le dan ellas y dentro de una frase.
#[derive(Debug, PartialEq)]
pub struct Nivel {
    pub valor: &'static str,
    pub nombre: &'static str,
    /// El mismo, para donde hay poco sitio.
    pub corto: &'static str,
    frase: &'static str,
    /// Para qué es, en una línea.
    pub explica: &'static str,
}

/// De menos a más.
static NIVELES: [Nivel; 5] = [
    nivel("low", "Low", "Low", "poco", "Piensa poco y contesta enseguida. Para lo sencillo"),
    nivel("medium", "Medium", "Medium", "lo normal", "Piensa lo normal, sin gastar de más"),
    nivel("high", "High", "High", "bastante", "Piensa bastante. Bien para casi todo"),
    nivel("xhigh", "Extra high", "Extra", "mucho", "Piensa mucho. Para trabajos largos o difíciles"),
    nivel("max", "Max", "Max", "todo lo que puede", "Piensa todo lo que puede. Es el que más tarda y más gasta"),
];

const fn nivel(
    valor: &'static str,
    nombre: &'static str,
    corto: &'static str,
    frase: &'static str,
    explica: &'static str,
) -> Nivel {
    Nivel { valor, nombre, corto, frase, explica }
}

fn puesto(valor: &str) -> Option<usize> {
    NIVELES.iter().position(|nivel| nivel.valor == valor)
}

/// Entre qué se elige cuánto piensa. Sin pasos, con ese modelo no se elige.
#[derive(Debug, Clone, PartialEq)]
pub struct Regla {
    pub modelo: String,
    pub pasos: Vec<&'static Nivel>,
    /// En cuál está. `None` si no se sabe.
    pub en: Option<usize>,
    /// Lo ha elegido la persona. Si no, es lo suyo de siempre.
    pub a_mano: bool,
}

impl Regla {
    /// El nivel al que lleva una flecha, si lleva a otro. Sin saber en cuál está, se empieza por en medio.
    pub fn mueve(&self, paso: isize) -> Option<&'static str> {
        let ultimo = self.pasos.len().checked_sub(1)?;
        let nuevo = self.en.map_or(ultimo / 2, |en| en.saturating_add_signed(paso).min(ultimo));
        (self.en != Some(nuevo)).then(|| self.pasos[nuevo].valor)
    }
}

/// Lo elegido para una IA y, si ya está en marcha, con lo que dice que va. Manda lo segundo: puede no ser lo que
/// se le ha pedido.
#[derive(Debug, Clone, PartialEq)]
pub struct Uso {
    pub gusto: Gusto,
    pub modelo: Option<String>,
    pub esfuerzo: Option<String>,
}

impl Uso {
    pub fn sin_empezar(gusto: Gusto) -> Self {
        Self { gusto, modelo: None, esfuerzo: None }
    }

    /// Con cuál va, como lo llama ella. `None` si no se sabe.
    fn va_con<'a>(&'a self, sabe: &'a Capacidades) -> Option<&'a str> {
        let de_siempre = || sabe.de_siempre.as_ref().map(|suyo| suyo.modelo.as_str());
        self.modelo.as_deref().or(self.gusto.modelo.as_deref()).or_else(de_siempre)
    }

    /// El nombre del modelo con el que va: «Opus 5.6».
    pub fn nombre(&self, sabe: &Capacidades) -> Option<String> {
        self.va_con(sabe).map(|valor| nombre(valor, sabe))
    }

    /// El que se marca en la lista. `None` es el de siempre, también si se ha elegido ese a mano.
    pub fn marcado(&self, sabe: &Capacidades) -> Option<String> {
        let en_la_lista = |valor| busca(valor, sabe).map_or(valor, |modelo| modelo.valor.as_str());
        let va_con = en_la_lista(self.va_con(sabe)?);
        let es_otro = match &sabe.de_siempre {
            // Puede haberse cambiado hablando con ella, sin pasar por aquí.
            Some(suyo) => en_la_lista(&suyo.modelo) != va_con,
            None => self.gusto.modelo.is_some(),
        };
        es_otro.then(|| va_con.to_string())
    }

    /// El gusto, con otro modelo. Cuánto piensa se queda como estaba o, si el nuevo no llega a tanto, en lo más alto
    /// que tenga. Al volver al de siempre, aunque se pida por su nombre, las dos cosas son las de siempre.
    pub fn con_modelo(&self, modelo: Option<String>, sabe: &Capacidades) -> Gusto {
        let es_otro = |valor: &String| busca(valor, sabe).is_none_or(|nuevo| Some(nuevo) != el_de_siempre(sabe));
        let modelo = modelo.filter(es_otro);
        let piensa = self.gusto.esfuerzo.clone();
        let esfuerzo = match &modelo {
            // Si ya va con ese no vuelve de otro, y lo que se le ha dicho que piense sigue en pie.
            None => piensa.filter(|_| self.marcado(sabe).is_none()),
            Some(valor) => busca(valor, sabe).and_then(|nuevo| hasta(&piensa?, &nuevo.esfuerzos)),
        };
        Gusto { ia: self.gusto.ia, modelo, esfuerzo, clave_de: self.gusto.clave_de.clone() }
    }

    /// Con cuál va, como sale en la lista, y cuánto piensa.
    pub fn va(&self, sabe: &Capacidades) -> Option<(String, Option<String>)> {
        let modelo = busca(self.va_con(sabe)?, sabe)?;
        let regla = self.regla(sabe);
        Some((modelo.valor.clone(), regla.and_then(|regla| Some(regla.pasos[regla.en?].valor.to_string()))))
    }

    /// Con ese modelo y, si se dice cuánto tiene que pensar y él lo admite, con eso.
    pub fn con_los_dos(&self, modelo: &str, esfuerzo: Option<&str>, sabe: &Capacidades) -> Gusto {
        let gusto = self.con_modelo(Some(modelo.to_string()), sabe);
        let admite = |nivel: &&str| busca(modelo, sabe).is_some_and(|suyo| suyo.esfuerzos.iter().any(|uno| uno == nivel));
        match esfuerzo.filter(admite) {
            Some(nivel) => Gusto { esfuerzo: Some(nivel.to_string()), ..gusto },
            None => gusto,
        }
    }

    /// `None` si del modelo con el que va no se sabe nada, o no si se elige.
    pub fn regla(&self, sabe: &Capacidades) -> Option<Regla> {
        let modelo = busca(self.va_con(sabe)?, sabe).filter(|modelo| !modelo.sin_abrir)?;
        let suyo = sabe.de_siempre.as_ref().filter(|suyo| busca(&suyo.modelo, sabe) == Some(modelo));
        let nivel = self.esfuerzo.as_deref().or(self.gusto.esfuerzo.as_deref());
        let nivel = nivel.or_else(|| suyo?.esfuerzo.as_deref());
        let pasos: Vec<_> = NIVELES.iter().filter(|paso| modelo.esfuerzos.iter().any(|n| n == paso.valor)).collect();
        let en = pasos.iter().position(|paso| Some(paso.valor) == nivel);
        Some(Regla { modelo: modelo.nombre.clone(), pasos, en, a_mano: self.gusto.esfuerzo.is_some() })
    }

    /// Cuánto piensa. De uno sin abrir no se sabe cuánto puede, pero sí lo que se le va a pedir.
    fn cuanto(&self, sabe: &Capacidades) -> Option<&'static Nivel> {
        if let Some(regla) = self.regla(sabe) {
            return Some(regla.pasos[regla.en?]);
        }
        let sin_abrir = busca(self.va_con(sabe)?, sabe)?.sin_abrir;
        self.gusto.esfuerzo.as_deref().filter(|_| sin_abrir).and_then(puesto).map(|nivel| &NIVELES[nivel])
    }

    /// Cuánto piensa, en una palabra: «Max». Nada, si no se sabe o con ese modelo no se elige.
    pub fn nivel(&self, sabe: &Capacidades) -> Option<&'static str> {
        self.cuanto(sabe).map(|nivel| nivel.nombre)
    }

    /// «Opus 5.6, y piensa mucho», hasta donde se sepa.
    pub fn dicho(&self, sabe: &Capacidades) -> Option<String> {
        Some(y_piensa(self.nombre(sabe)?, self.cuanto(sabe)))
    }
}

fn y_piensa(modelo: String, nivel: Option<&Nivel>) -> String {
    let Some(nivel) = nivel else { return modelo };
    format!("{modelo}, y piensa {}", nivel.frase)
}

/// El modelo que usa si no se le elige ninguno, si está en la lista.
pub fn el_de_siempre(sabe: &Capacidades) -> Option<&Modelo> {
    busca(&sabe.de_siempre.as_ref()?.modelo, sabe)
}

/// Cómo lo llama ella: el de la lista o, si no está ahí, como lo haya dicho.
pub fn cual_es_el_de_siempre(sabe: &Capacidades) -> Option<String> {
    let suyo = &sabe.de_siempre.as_ref()?.modelo;
    Some(busca(suyo, sabe).map_or(suyo, |modelo| &modelo.valor).clone())
}

/// «Opus 5.6, y piensa mucho», de lo que usa si no se le elige nada.
pub fn lo_de_siempre(sabe: &Capacidades) -> Option<String> {
    let suyo = sabe.de_siempre.as_ref()?;
    let nivel = suyo.esfuerzo.as_deref().and_then(puesto).map(|nivel| &NIVELES[nivel]);
    Some(y_piensa(nombre(&suyo.modelo, sabe), nivel))
}

/// El modelo y lo que piensa, como hay que pedírselos a una IA que ya está en marcha. «El de siempre» no es un nombre
/// que ellas entiendan: se les pide el que sea, si se sabe.
pub fn para_pedir(gusto: &Gusto, sabe: &Capacidades) -> (Option<String>, Option<String>) {
    let suyo = sabe.de_siempre.as_ref().filter(|_| gusto.modelo.is_none());
    let modelo = gusto.modelo.clone().or_else(|| Some(suyo?.modelo.clone()));
    (modelo, gusto.esfuerzo.clone().or_else(|| suyo?.esfuerzo.clone()))
}

/// El nivel más alto que haya sin pasarse del que se pide.
fn hasta(pide: &str, hay: &[String]) -> Option<String> {
    let tope = puesto(pide)?;
    hay.iter().filter(|nivel| puesto(nivel).is_some_and(|n| n <= tope)).max_by_key(|nivel| puesto(nivel)).cloned()
}

/// El que se llama así. Claude lo elige con un nombre corto y luego dice el largo: «opus», «claude-opus-5-6».
fn busca<'a>(valor: &str, sabe: &'a Capacidades) -> Option<&'a Modelo> {
    let con = |cual: &dyn Fn(&Modelo) -> bool| sabe.modelos.iter().find(|modelo| cual(modelo));
    con(&|modelo| modelo.valor == valor).or_else(|| con(&|modelo| modelo.nombre == legible(valor)))
}

/// «high» → «High».
pub fn nombre_del_nivel(valor: &str) -> Option<&'static str> {
    puesto(valor).map(|nivel| NIVELES[nivel].nombre)
}

/// OpenCode los llama «DeepSeek / DeepSeek V4.1 Flash»: quién lo da y cuál es. En las demás, una barra es parte del nombre.
pub fn quien_y_cual(ia: Ia, nombre: &str) -> (Option<&str>, &str) {
    let partes = nombre.split_once(" / ").or_else(|| nombre.split_once('/')).filter(|_| ia == Ia::OpenCode);
    partes.map_or((None, nombre), |(quien, cual)| (Some(quien.trim()).filter(|quien| !quien.is_empty()), cual.trim()))
}

pub fn nombre(valor: &str, sabe: &Capacidades) -> String {
    busca(valor, sabe).map_or_else(|| legible(valor), |modelo| modelo.nombre.clone())
}

/// `claude-opus-5-6` → «Opus 5.6».
fn legible(modelo: &str) -> String {
    // Detrás puede ir una nota entre corchetes, de cuánto le cabe.
    let entero = modelo.split('[').next().unwrap_or(modelo);
    let Some(corto) = entero.strip_prefix("claude-") else { return modelo.to_string() };
    let es_numero = |parte: &&str| parte.bytes().all(|b| b.is_ascii_digit());
    // El número largo del final es la fecha en que salió.
    let numeros: Vec<&str> = corto.split('-').filter(es_numero).filter(|parte| parte.len() < 6).collect();
    let mut nombre = corto.split('-').next().unwrap_or(corto).to_string();
    if let Some(primera) = nombre.get_mut(0..1) {
        primera.make_ascii_uppercase();
    }
    if numeros.is_empty() { nombre } else { format!("{nombre} {}", numeros.join(".")) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::motor::DeSiempre;

    #[test]
    fn quien_da_el_modelo_se_separa_del_modelo() {
        let de_opencode = |nombre| quien_y_cual(Ia::OpenCode, nombre);
        assert_eq!(de_opencode("DeepSeek / DeepSeek V4.1 Flash"), (Some("DeepSeek"), "DeepSeek V4.1 Flash"));
        assert_eq!(de_opencode("OpenRouter / z-ai/glm-5"), (Some("OpenRouter"), "z-ai/glm-5"));
        assert_eq!(de_opencode("OpenRouter/z-ai/glm-5"), (Some("OpenRouter"), "z-ai/glm-5"));
        assert_eq!(de_opencode("Big Pickle"), (None, "Big Pickle"));
        assert_eq!(quien_y_cual(Ia::Claude, "z-ai/glm-5"), (None, "z-ai/glm-5"));
    }

    #[test]
    fn de_uno_sin_abrir_no_se_dice_cuanto_piensa() {
        let modelo = |valor: &str, esfuerzos: &[&str], sin_abrir| Modelo {
            valor: valor.into(),
            nombre: valor.into(),
            esfuerzos: esfuerzos.iter().map(ToString::to_string).collect(),
            sin_abrir,
            ..Default::default()
        };
        let mut sabe = Capacidades { modelos: vec![modelo("grande", &["low", "high"], false), modelo("rapido", &[], true)], ..Default::default() };
        let con = |cual: &str| Uso::sin_empezar(Gusto { modelo: Some(cual.into()), ..Gusto::de_serie(Ia::OpenCode) });
        assert_eq!(con("grande").regla(&sabe).unwrap().pasos.len(), 2);
        assert_eq!(con("rapido").regla(&sabe), None, "ni que se elige ni que no");
        // Pero si la persona ya le ha dicho cuánto, se le va a pedir, y eso sí se dice.
        let mut a_mano = con("rapido");
        assert_eq!(a_mano.nivel(&sabe), None);
        a_mano.gusto.esfuerzo = Some("max".into());
        assert_eq!((a_mano.nivel(&sabe), a_mano.dicho(&sabe).as_deref()), (Some("Max"), Some("rapido, y piensa todo lo que puede")));
        // Al ponerlo lo dice, y al volver al otro no se olvida.
        sabe.junta(Capacidades { modelos: vec![modelo("grande", &[], true), modelo("rapido", &["max"], false)], ..Default::default() });
        assert_eq!(con("rapido").regla(&sabe).unwrap().pasos.len(), 1);
        assert_eq!(con("grande").regla(&sabe).unwrap().pasos.len(), 2);
    }

    /// Tres de los que dice la 2.1.358, y con qué va si no se le elige nada.
    fn sabe() -> Capacidades {
        let modelo = |valor: &str, nombre: &str, esfuerzos: &str| Modelo {
            valor: valor.into(),
            nombre: nombre.into(),
            esfuerzos: esfuerzos.split_whitespace().map(String::from).collect(),
            ..Default::default()
        };
        Capacidades {
            modelos: vec![
                modelo("opus", "Opus 5.6", "low medium high xhigh max"),
                modelo("claude-opus-4-6", "Opus 4.6", "low medium high max"),
                modelo("claude-haiku-4-5-20251001", "Haiku 4.5", ""),
            ],
            de_siempre: Some(DeSiempre { modelo: "claude-opus-5-6".into(), esfuerzo: Some("xhigh".into()) }),
            ..Default::default()
        }
    }

    fn elige(modelo: Option<&str>, esfuerzo: Option<&str>) -> Uso {
        let gusto = Gusto { ia: Ia::Claude, modelo: modelo.map(Into::into), esfuerzo: esfuerzo.map(Into::into), clave_de: None };
        Uso::sin_empezar(gusto)
    }

    /// En qué palabra está la regla, y si la ha puesto la persona.
    fn piensa(uso: &Uso) -> Option<(&'static str, bool)> {
        let regla = uso.regla(&sabe())?;
        Some((regla.pasos[regla.en?].nombre, regla.a_mano))
    }

    #[test]
    fn se_ponen_los_dos_a_la_vez_si_ese_modelo_los_admite() {
        let gusto = |uso: Uso, modelo, esfuerzo| {
            let gusto = uso.con_los_dos(modelo, esfuerzo, &sabe());
            (gusto.modelo, gusto.esfuerzo)
        };
        let texto = |dicho: &str| Some(dicho.to_string());
        assert_eq!(gusto(elige(None, None), "claude-opus-4-6", Some("low")), (texto("claude-opus-4-6"), texto("low")));
        assert_eq!(gusto(elige(None, Some("max")), "claude-haiku-4-5-20251001", Some("high")), (texto("claude-haiku-4-5-20251001"), None));
        // El de siempre no se fija por su nombre, pero lo que piensa sí puede ser otra cosa.
        assert_eq!(gusto(elige(Some("claude-opus-4-6"), None), "opus", Some("medium")), (None, texto("medium")));
        assert_eq!(elige(None, None).va(&sabe()), Some(("opus".into(), texto("xhigh"))));
        assert_eq!(elige(Some("claude-haiku-4-5-20251001"), None).va(&sabe()), Some(("claude-haiku-4-5-20251001".into(), None)));
    }

    #[test]
    fn un_modelo_se_lee_aunque_no_este_en_la_lista() {
        for (modelo, dicho) in [
            ("claude-opus-5-6", "Opus 5.6"),
            ("claude-opus-5-6[1m]", "Opus 5.6"),
            ("claude-haiku-4-5-20251001", "Haiku 4.5"),
            ("claude-sonnet-5", "Sonnet 5"),
            ("gpt-6", "gpt-6"),
        ] {
            assert_eq!(legible(modelo), dicho);
        }
    }

    #[test]
    fn dice_con_cual_va() {
        assert_eq!(elige(Some("opus"), None).nombre(&sabe()).as_deref(), Some("Opus 5.6"));
        // Sin elegir nada, el de siempre se dice con su nombre, si se sabe.
        assert_eq!(elige(None, None).nombre(&sabe()).as_deref(), Some("Opus 5.6"));
        assert_eq!(elige(None, None).nombre(&Capacidades::default()), None);
        // En marcha manda lo que diga ella, no lo que se le haya pedido.
        let uso = Uso { modelo: Some("claude-sonnet-5-6".into()), ..elige(Some("opus"), None) };
        assert_eq!(uso.nombre(&sabe()).as_deref(), Some("Sonnet 5.6"));
        // Y en una frase, con cuánto piensa.
        assert_eq!(uso.dicho(&sabe()).as_deref(), Some("Sonnet 5.6"));
        assert_eq!(elige(Some("opus"), Some("xhigh")).nivel(&sabe()), Some("Extra high"));
        assert_eq!(elige(Some("claude-haiku-4-5-20251001"), Some("max")).nivel(&sabe()), None);
        let a_tope = elige(Some("opus"), Some("max")).dicho(&sabe());
        assert_eq!(a_tope.as_deref(), Some("Opus 5.6, y piensa todo lo que puede"));
        assert_eq!(elige(None, None).dicho(&Capacidades::default()), None);
    }

    #[test]
    fn marca_el_de_siempre_mientras_no_se_cambie() {
        assert_eq!(elige(None, None).marcado(&sabe()), None);
        // Elegirlo a mano es quedarse con él, con cualquiera de sus dos nombres.
        assert_eq!(elige(Some("opus"), None).marcado(&sabe()), None);
        assert_eq!(elige(Some("claude-opus-5-6"), None).marcado(&sabe()), None);
        assert_eq!(elige(Some("claude-opus-4-6"), None).marcado(&sabe()).as_deref(), Some("claude-opus-4-6"));
        let dice = |modelo: &str| Uso { modelo: Some(modelo.into()), ..elige(None, None) };
        assert_eq!(dice("claude-opus-5-6").marcado(&sabe()), None);
        assert_eq!(dice("claude-opus-4-6").marcado(&sabe()).as_deref(), Some("claude-opus-4-6"));
        // Si no se sabe cuál es, el de siempre es no haber elegido ninguno.
        let nada = Capacidades::default();
        assert_eq!(dice("claude-opus-4-6").marcado(&nada), None);
        assert_eq!(elige(Some("opus"), None).marcado(&nada).as_deref(), Some("opus"));
    }

    #[test]
    fn la_regla_dice_cuanto_piensa_y_quien_lo_ha_puesto() {
        assert_eq!(piensa(&elige(None, None)), Some(("Extra high", false)));
        assert_eq!(piensa(&elige(Some("opus"), None)), Some(("Extra high", false)));
        assert_eq!(piensa(&elige(None, Some("low"))), Some(("Low", true)));
        // De otro modelo no se sabe cuánto piensa hasta que lo dice.
        let otro = elige(Some("claude-opus-4-6"), None);
        assert_eq!(piensa(&otro), None);
        assert_eq!(piensa(&Uso { esfuerzo: Some("high".into()), ..otro }), Some(("High", false)));
        // Con este no se elige; y de uno que no está en la lista no se sabe nada.
        let sin_pasos = elige(Some("claude-haiku-4-5-20251001"), None).regla(&sabe());
        assert_eq!(sin_pasos.map(|regla| regla.pasos), Some(vec![]));
        assert_eq!(elige(Some("otro"), None).regla(&sabe()), None);
    }

    #[test]
    fn las_flechas_llevan_de_un_paso_a_otro_sin_salirse() {
        let regla = |en| Regla { en, ..elige(Some("claude-opus-4-6"), None).regla(&sabe()).unwrap() };
        assert_eq!((regla(Some(2)).mueve(1), regla(Some(2)).mueve(-1)), (Some("max"), Some("medium")));
        assert_eq!((regla(Some(3)).mueve(1), regla(Some(0)).mueve(-1)), (None, None));
        assert_eq!((regla(None).mueve(1), regla(None).mueve(-1)), (Some("medium"), Some("medium")));
        assert_eq!(Regla { pasos: vec![], ..regla(None) }.mueve(1), None);
    }

    #[test]
    fn al_cambiar_de_modelo_piensa_lo_mismo_o_lo_mas_que_pueda() {
        let cambia = |de: Option<&str>, a: Option<&str>, esfuerzo| {
            let gusto = elige(de, Some(esfuerzo)).con_modelo(a.map(Into::into), &sabe());
            assert_eq!(gusto.modelo.as_deref(), a);
            gusto.esfuerzo
        };
        assert_eq!(cambia(Some("opus"), Some("claude-opus-4-6"), "max").as_deref(), Some("max"));
        assert_eq!(cambia(Some("opus"), Some("claude-opus-4-6"), "xhigh").as_deref(), Some("high"));
        assert_eq!(cambia(Some("opus"), Some("claude-haiku-4-5-20251001"), "low"), None);
        // Volver al de siempre es volver a lo de siempre; con quien ya iba con él no cambia nada.
        assert_eq!(cambia(Some("claude-opus-4-6"), None, "low"), None);
        assert_eq!(cambia(Some("opus"), None, "low").as_deref(), Some("low"));
        assert_eq!(cambia(None, None, "low").as_deref(), Some("low"));
        // Con «/opus» se pide por su nombre, y es lo mismo que elegirlo en la lista: no se fija ninguno.
        let vuelve = elige(Some("claude-opus-4-6"), Some("low")).con_modelo(Some("opus".into()), &sabe());
        assert_eq!((vuelve.modelo, vuelve.esfuerzo), (None, None));
    }

    #[test]
    fn a_la_que_ya_esta_en_marcha_se_le_pide_el_de_siempre_por_su_nombre() {
        let pide = |modelo, esfuerzo| {
            let (modelo, esfuerzo) = para_pedir(&elige(modelo, esfuerzo).gusto, &sabe());
            (modelo.unwrap_or_default(), esfuerzo.unwrap_or_default())
        };
        assert_eq!(pide(None, None), ("claude-opus-5-6".into(), "xhigh".into()));
        assert_eq!(pide(None, Some("low")), ("claude-opus-5-6".into(), "low".into()));
        // Con otro, lo que no se haya elegido se lo pone ella.
        assert_eq!(pide(Some("claude-opus-4-6"), None), ("claude-opus-4-6".into(), "".into()));
        assert_eq!(para_pedir(&elige(None, None).gusto, &Capacidades::default()), (None, None));
    }

    #[test]
    fn el_de_siempre_se_cuenta_en_una_frase() {
        assert_eq!(lo_de_siempre(&sabe()).as_deref(), Some("Opus 5.6, y piensa mucho"));
        let sin_nivel = Some(DeSiempre { modelo: "gpt-6".into(), esfuerzo: None });
        assert_eq!(lo_de_siempre(&Capacidades { de_siempre: sin_nivel, ..sabe() }).as_deref(), Some("gpt-6"));
        assert_eq!(lo_de_siempre(&Capacidades::default()), None);
    }
}
