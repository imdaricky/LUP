// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que una IA ha puesto en marcha aparte: sus agentes y las órdenes que deja de fondo. Aquí solo está quién es cada
//! uno, qué hace ahora y cómo ha acabado; cómo se ve, en `conversacion/en_marcha.rs`.

use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::charla::{Charla, Pieza, Toque};
use crate::conversacion::sitio_de;
use crate::idioma::t;
use crate::motor::herramienta::{Clase, cambios, describe, nombre_de_archivo};
use crate::motor::{Aparte, Encargo, Final, Suceso};
use crate::piezas::con_mayuscula;

/// De cuántos se guarda todo lo que han hecho. Los que sobran se van por los más viejos ya acabados.
const TOPE: usize = 80;
/// Hasta cuántos salen todos en la barra. Con más, los que ya han acabado se cuentan y no se enseñan.
const A_LA_VISTA: usize = 5;
/// Cuántas órdenes se recuerdan por si alguna resulta que se queda de fondo.
const ORDENES: usize = 20;
const FIN_DE_SALIDA: &str = ".output";
const LO_ULTIMO: u64 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComoVa {
    EnMarcha,
    Bien,
    Mal,
    Parado,
}

pub struct Agente {
    /// El del paso con el que se encargó.
    pub id: String,
    /// Qué hace, dicho por quien lo encarga. No cambia nunca: es por lo que se le reconoce.
    pub tarea: String,
    /// De qué clase es, si es un agente. `None` es una orden.
    pub tipo: Option<String>,
    pub modelo: Option<String>,
    pub va: ComoVa,
    /// Las fichas que lleva gastadas.
    pub gastado: u64,
    /// Lo que va haciendo, como si se hablara con él.
    pub charla: Charla,
    /// Dónde escribe lo que dice, si es una orden.
    pub escribe: Option<PathBuf>,
    /// Con qué se le nombra para pararlo solo a él.
    pub para: Option<String>,
    desde: Instant,
    tardo: Option<Duration>,
    /// La IA cuenta lo que hace por dentro. De las que no, solo se sabe cuándo empieza y cuándo acaba.
    pub se_ve_por_dentro: bool,
    /// Sigue aunque ella acabe su turno.
    de_fondo: bool,
    /// Ya no está entre lo que ella tiene en marcha, y no ha dicho cómo ha acabado.
    sin_decir: bool,
}

#[derive(Default)]
pub struct Agentes {
    todos: Vec<Agente>,
    /// Los de delante son de encargos anteriores: si ya han acabado, no salen en la barra.
    de_ahora: usize,
    /// Desde aquí van los de la última vez que encargó algo: el esquema los enseña hasta que haya otros.
    de_antes: usize,
    /// Las últimas órdenes de fondo que ha mandado: al empezar solo se dice su número.
    ordenes: Vec<(String, String, Value)>,
}

impl Agente {
    pub fn en_marcha(&self) -> bool {
        self.va == ComoVa::EnMarcha
    }

    pub fn lleva(&self) -> Duration {
        self.tardo.unwrap_or_else(|| self.desde.elapsed())
    }

    /// Qué está haciendo, en una frase. Entre un paso y otro se queda la del último: si no, no daría tiempo a leerla.
    pub fn ahora(&self) -> String {
        let ultima = self.charla.piezas.iter().rev().find(|pieza| matches!(pieza, Pieza::Paso(_) | Pieza::Respuesta { .. }));
        match (self.va, ultima) {
            (ComoVa::Bien, _) => t!("Ha acabado").into(),
            (ComoVa::Mal, _) => t!("Ha fallado").into(),
            (ComoVa::Parado, _) => t!("Parado").into(),
            _ if self.tipo.is_none() && self.se_ve_por_dentro => t!("Sigue de fondo").into(),
            (_, Some(Pieza::Paso(paso))) => {
                let que = describe(&paso.nombre, &paso.entrada);
                // De una página basta con de qué sitio es: la dirección entera no cabe ni se lee.
                match sitio_de(&que.objeto) {
                    Some(sitio) => format!("{} {sitio}", que.verbo),
                    None => que.frase(),
                }
            }
            (_, Some(_)) => t!("Cuenta lo que ha visto").into(),
            (_, None) => t!("Se pone a ello").into(),
        }
    }

    /// Los archivos que ha cambiado, cada uno una vez.
    pub fn tocados(&self) -> Vec<String> {
        let mut todos: Vec<String> = vec![];
        for pieza in &self.charla.piezas {
            let Pieza::Paso(paso) = pieza else { continue };
            for cambio in cambios(&paso.nombre, &paso.entrada) {
                let nombre = nombre_de_archivo(&cambio.ruta);
                if !nombre.is_empty() && !todos.contains(&nombre) {
                    todos.push(nombre);
                }
            }
        }
        todos
    }

    fn acaba(&mut self, va: ComoVa) {
        if std::mem::take(&mut self.sin_decir) {
            self.va = va;
        } else if self.en_marcha() {
            self.tardo = Some(self.desde.elapsed());
            self.va = va;
            self.charla.cierra();
        }
    }
}

impl Agente {
    fn empieza(&mut self, encargo: &Encargo, orden: Option<(String, String, Value)>) -> Toque {
        self.se_ve_por_dentro = true;
        (self.tipo, self.para, self.de_fondo) = (encargo.tipo.clone(), encargo.para.clone(), encargo.de_fondo);
        if let Some((id, nombre, entrada)) = orden.filter(|_| encargo.tipo.is_none()) {
            return self.charla.aplica(&Suceso::Herramienta { id, nombre, entrada });
        }
        if encargo.encargo.trim().is_empty() { Toque::Nada } else { self.charla.persona(encargo.encargo.clone(), 0) }
    }

    fn le_pasa(&mut self, que: &Aparte) -> Toque {
        match que {
            Aparte::Hace(suceso) => return self.charla.aplica(suceso),
            Aparte::Modelo(modelo) => self.modelo = Some(modelo.clone()),
            Aparte::Gasta(fichas) => self.gastado = *fichas,
            Aparte::Escribe(donde) => self.escribe = Some(donde.clone()),
            Aparte::Acaba { como, .. } => self.acaba(match como {
                Final::Bien => ComoVa::Bien,
                Final::Mal => ComoVa::Mal,
                Final::Parado => ComoVa::Parado,
            }),
            Aparte::Empieza(_) => {}
        }
        Toque::Nada
    }

    /// Lo que va diciendo una orden, puesto como su resultado aunque siga.
    pub fn dice(&mut self, dicho: String) -> Toque {
        let Some(Pieza::Paso(paso)) = self.charla.piezas.first() else { return Toque::Nada };
        if paso.resultado.as_ref().is_some_and(|fin| fin.texto == dicho) {
            return Toque::Nada;
        }
        let id = paso.id.clone();
        self.charla.aplica(&Suceso::Resultado { id, texto: dicho, error: self.va == ComoVa::Mal })
    }
}

impl Agentes {
    /// Lo que pasa en el chat. Devuelve a quién le ha pasado algo y qué hay que volver a pintar de lo suyo.
    pub fn aplica(&mut self, suceso: &Suceso) -> Option<(String, Toque)> {
        match suceso {
            Suceso::Herramienta { id, nombre, entrada } => {
                let que = describe(nombre, entrada);
                match que.clase {
                    Clase::Encargo if self.el(id).is_none() => {
                        let tarea = if que.objeto.is_empty() { que.verbo } else { que.objeto };
                        self.nuevo(id, tarea);
                        Some((id.clone(), Toque::Nada))
                    }
                    Clase::Orden => {
                        self.ordenes.push((id.clone(), nombre.clone(), entrada.clone()));
                        let sobran = self.ordenes.len().saturating_sub(ORDENES);
                        self.ordenes.drain(..sobran);
                        None
                    }
                    _ => None,
                }
            }
            Suceso::Resultado { id, error, .. } => {
                let uno = self.el_mut(id).filter(|uno| !uno.se_ve_por_dentro)?;
                uno.acaba(if *error { ComoVa::Mal } else { ComoVa::Bien });
                Some((id.clone(), Toque::Nada))
            }
            Suceso::Aparte { id, que: Aparte::Empieza(encargo) } => {
                if self.el(id).is_none() {
                    self.nuevo(id, encargo.tarea.clone());
                }
                let orden = self.ordenes.iter().position(|una| una.0 == *id).map(|ix| self.ordenes.remove(ix));
                Some((id.clone(), self.el_mut(id)?.empieza(encargo, orden)))
            }
            Suceso::Aparte { id, que } => {
                let toque = self.el_mut(id)?.le_pasa(que);
                Some((id.clone(), toque))
            }
            Suceso::YaNoSigue(cual) => {
                let uno = self.todos.iter_mut().find(|uno| uno.en_marcha() && uno.para.as_ref() == Some(cual))?;
                uno.acaba(ComoVa::Bien);
                uno.sin_decir = true;
                Some((uno.id.clone(), Toque::Nada))
            }
            Suceso::FinTurno { .. } => {
                self.todos.iter_mut().filter(|uno| !uno.de_fondo).for_each(|uno| uno.acaba(ComoVa::Parado));
                None
            }
            Suceso::Cerrado(_) => {
                self.se_acabo();
                None
            }
            _ => None,
        }
    }

    fn nuevo(&mut self, id: &str, tarea: String) {
        // Se va el más viejo de los que ya han acabado y no están en la barra.
        if self.todos.len() >= TOPE
            && let Some(ix) = self.todos[..self.de_ahora].iter().position(|uno| !uno.en_marcha())
        {
            self.todos.remove(ix);
            self.de_ahora -= 1;
            self.de_antes -= usize::from(ix < self.de_antes);
        }
        self.todos.push(Agente {
            id: id.into(),
            tarea,
            tipo: Some(String::new()),
            modelo: None,
            va: ComoVa::EnMarcha,
            gastado: 0,
            charla: Charla::default(),
            escribe: None,
            para: None,
            desde: Instant::now(),
            tardo: None,
            se_ve_por_dentro: false,
            de_fondo: false,
            sin_decir: false,
        });
    }

    /// La persona pide otra cosa: los que ya habían acabado dejan la barra. Se pueden seguir mirando desde el chat.
    pub fn otra_cosa(&mut self) {
        // Si desde la última vez no ha encargado nada, los últimos siguen siendo los de entonces.
        if self.de_ahora < self.todos.len() {
            self.de_antes = self.de_ahora;
        }
        self.de_ahora = self.todos.len();
    }

    /// Empieza otra conversación: los de esta ya no son de nadie.
    pub fn de_nuevo(&mut self) {
        self.se_acabo();
        self.otra_cosa();
        self.de_antes = self.de_ahora;
    }

    /// El programa se ha cerrado: con él se va todo lo que tuviera en marcha.
    pub fn se_acabo(&mut self) {
        self.todos.iter_mut().for_each(|uno| uno.acaba(ComoVa::Parado));
    }

    pub fn el(&self, id: &str) -> Option<&Agente> {
        self.todos.iter().find(|uno| uno.id == id)
    }

    pub fn el_mut(&mut self, id: &str) -> Option<&mut Agente> {
        self.todos.iter_mut().find(|uno| uno.id == id)
    }

    /// Quién pide un permiso, dicho antes de contestarlo. `de` es como le llama el motor.
    pub fn quien_lo_pide(&self, de: &str) -> String {
        match self.todos.iter().find(|uno| uno.para.as_deref() == Some(de)) {
            Some(uno) => t!("Lo pide un agente: {}.", uno.tarea),
            None => t!("Lo pide un agente.").into(),
        }
    }

    /// Los del esquema: los de la barra, y los de lo último que encargó mientras no encargue otra cosa. Que no se vacíe solo
    /// lo que se está leyendo.
    pub fn del_esquema(&self) -> impl Iterator<Item = &Agente> {
        let desde = if self.todos.len() > self.de_ahora { self.de_ahora } else { self.de_antes };
        self.todos.iter().enumerate().filter(move |(ix, uno)| *ix >= desde || uno.en_marcha()).map(|(_, uno)| uno)
    }

    /// Los de lo que se le ha pedido ahora, y los de antes que sigan.
    pub fn de_la_barra(&self) -> impl Iterator<Item = &Agente> {
        self.todos.iter().enumerate().filter(|(ix, uno)| *ix >= self.de_ahora || uno.en_marcha()).map(|(_, uno)| uno)
    }

    /// Los que se ven, y cuántos acabados se callan porque hay muchos.
    pub fn a_la_vista(&self, todos: bool) -> (Vec<&Agente>, usize) {
        let barra: Vec<_> = self.de_la_barra().collect();
        if todos || barra.len() <= A_LA_VISTA {
            return (barra, 0);
        }
        let (callan, ve): (Vec<_>, Vec<_>) =
            barra.into_iter().partition(|uno| matches!(uno.va, ComoVa::Bien | ComoVa::Parado));
        (ve, callan.len())
    }

    pub fn trabajando(&self) -> usize {
        self.todos.iter().filter(|uno| uno.en_marcha()).count()
    }

    /// Cuántos agentes siguen, para donde no cabe más: «3 agentes». Una orden de fondo no es alguien trabajando.
    pub fn en_corto(&self) -> Option<String> {
        let siguen = self.todos.iter().filter(|uno| uno.en_marcha() && uno.tipo.is_some()).count();
        (siguen > 0).then(|| con_mayuscula(&cuenta(siguen, t!("un agente"), t!("agentes"))))
    }

    /// «2 agentes trabajando», «Un agente y una orden de fondo», «3 agentes han acabado».
    pub fn dicho(&self) -> Option<String> {
        let barra: Vec<_> = self.de_la_barra().collect();
        let cuantos = |cual: &dyn Fn(&Agente) -> bool| barra.iter().filter(|uno| cual(uno)).count();
        let agentes = cuantos(&|uno| uno.en_marcha() && uno.tipo.is_some());
        let ordenes = cuantos(&|uno| uno.en_marcha() && uno.tipo.is_none());
        // Una orden que acaba no es un agente más: solo se cuentan si no hay agentes.
        let hay_agentes = barra.iter().any(|uno| uno.tipo.is_some());
        let mal = cuantos(&|uno| uno.va == ComoVa::Mal && uno.tipo.is_some() == hay_agentes);
        let acabados = cuantos(&|uno| !uno.en_marcha() && uno.tipo.is_some() == hay_agentes);
        let en_marcha = [
            (agentes > 0).then(|| t!("{} trabajando", cuenta(agentes, t!("un agente"), t!("agentes")))),
            (ordenes > 0).then(|| t!("{} de fondo", cuenta(ordenes, t!("una orden"), t!("órdenes")))),
        ];
        let en_marcha: Vec<String> = en_marcha.into_iter().flatten().collect();
        let mut dicho = match (en_marcha.is_empty(), acabados) {
            (true, 0) => return None,
            (true, _) => {
                let (una, varias) = if hay_agentes { (t!("un agente"), t!("agentes")) } else { (t!("una orden"), t!("órdenes")) };
                t!("{} {} acabado", cuenta(acabados, una, varias), if acabados == 1 { t!("ha") } else { t!("han") })
            }
            (_, 0) => en_marcha.join(t!(" y ")),
            (_, _) => t!("{}, {acabados} {} acabado", en_marcha.join(t!(" y ")), if acabados == 1 { t!("ha") } else { t!("han") }),
        };
        if mal > 0 {
            dicho += &if mal == acabados && mal == 1 { t!(", con un fallo").into() } else { t!(", {mal} con un fallo") };
        }
        Some(con_mayuscula(&dicho))
    }
}

/// Dónde se va escribiendo una orden de fondo, si lo dice.
pub fn donde_escribe(dicho: &str) -> Option<PathBuf> {
    let (_, detras) = dicho.split_once("Output is being written to: ")?;
    let ruta = PathBuf::from(&detras[..detras.find(FIN_DE_SALIDA)? + FIN_DE_SALIDA.len()]);
    ruta.is_absolute().then_some(ruta)
}

/// Lo último que ha escrito una orden de fondo. Puede haber escrito muchísimo: solo hace falta el final.
pub fn lo_ultimo(ruta: &Path) -> Option<String> {
    let mut archivo = File::open(ruta).ok()?;
    let largo = archivo.metadata().ok()?.len();
    archivo.seek(SeekFrom::Start(largo.saturating_sub(LO_ULTIMO))).ok()?;
    let mut bytes = vec![];
    archivo.take(LO_ULTIMO).read_to_end(&mut bytes).ok()?;
    let dicho = String::from_utf8_lossy(&bytes);
    // Cortado por donde caiga, la primera línea no está entera.
    let entero = if largo > LO_ULTIMO { dicho.split_once('\n').map_or("", |(_, resto)| resto) } else { &dicho };
    Some(entero.trim_end().to_string())
}

fn cuenta(cuantos: usize, uno: &str, varios: &str) -> String {
    if cuantos == 1 { uno.into() } else { format!("{cuantos} {varios}") }
}

#[cfg(test)]
mod pruebas {
    use std::path::PathBuf;

    use serde_json::json;

    use super::{Agentes, ComoVa, donde_escribe};
    use crate::charla::{Pieza, Toque};
    use crate::motor::{Aparte, Encargo, Final, Suceso};

    fn aparte(id: &str, que: Aparte) -> Suceso {
        Suceso::Aparte { id: id.into(), que }
    }

    fn encarga(id: &str, tarea: &str) -> Suceso {
        Suceso::Herramienta { id: id.into(), nombre: "Agent".into(), entrada: json!({"description": tarea, "prompt": "Todo"}) }
    }

    fn empieza(id: &str, tarea: &str, tipo: Option<&str>, de_fondo: bool) -> Suceso {
        aparte(id, Aparte::Empieza(Encargo {
            tarea: tarea.into(),
            tipo: tipo.map(Into::into),
            encargo: "Cuenta los panes".into(),
            para: Some(format!("t-{id}")),
            de_fondo,
        }))
    }

    fn hace(id: &str, nombre: &str, entrada: serde_json::Value) -> Suceso {
        aparte(id, Aparte::Hace(Box::new(Suceso::Herramienta { id: format!("{id}-{nombre}"), nombre: nombre.into(), entrada })))
    }

    fn acaba(id: &str, como: Final) -> Suceso {
        aparte(id, Aparte::Acaba { como, dice: "Hay tres panes".into() })
    }

    fn con(sucesos: &[Suceso]) -> Agentes {
        let mut todos = Agentes::default();
        sucesos.iter().for_each(|suceso| {
            todos.aplica(suceso);
        });
        todos
    }

    #[test]
    fn lo_que_ya_no_esta_en_su_lista_no_sigue_en_marcha() {
        let empezados = [encarga("a", "Contar"), empieza("a", "Contar", Some("Explore"), true), empieza("b", "Compilar", None, true)];
        let mut a = con(&empezados);
        let va = |a: &Agentes, id: &str| a.el(id).unwrap().va;
        a.aplica(&Suceso::YaNoSigue("t-a".into()));
        assert_eq!((va(&a, "a"), va(&a, "b")), (ComoVa::Bien, ComoVa::EnMarcha));
        // Cómo ha acabado puede decirlo después. Al acabar el turno ya no cambia.
        a.aplica(&acaba("a", Final::Mal));
        assert_eq!(va(&a, "a"), ComoVa::Mal);
        a.aplica(&acaba("b", Final::Mal));
        a.aplica(&Suceso::YaNoSigue("t-b".into()));
        assert_eq!(va(&a, "b"), ComoVa::Mal);
    }

    #[test]
    fn el_nombre_de_su_tarea_no_cambia_y_lo_que_hace_si() {
        let mut a = con(&[encarga("a", "Contar los panes"), empieza("a", "Otra cosa", Some("Explore"), true)]);
        let ve = |a: &Agentes| a.el("a").map(|uno| (uno.tarea.clone(), uno.ahora())).unwrap();
        assert_eq!(ve(&a), ("Contar los panes".into(), "Se pone a ello".into()));
        a.aplica(&hace("a", "Read", json!({"file_path": "C:/horno/pan.md"})));
        assert_eq!(ve(&a), ("Contar los panes".into(), "Lee pan.md".into()));
        // Entre un paso y otro se queda lo último: que dé tiempo a leerlo.
        a.aplica(&aparte("a", Aparte::Hace(Box::new(Suceso::Resultado { id: "a-Read".into(), texto: "pan".into(), error: false }))));
        a.aplica(&aparte("a", Aparte::Hace(Box::new(Suceso::Pensando(String::new())))));
        assert_eq!(ve(&a).1, "Lee pan.md");
        a.aplica(&hace("a", "WebFetch", json!({"url": "https://www.pan.es/masa/madre?dia=2"})));
        assert_eq!(ve(&a).1, "Abre pan.es");
        a.aplica(&aparte("a", Aparte::Hace(Box::new(Suceso::Texto("Hay tres".into())))));
        assert_eq!(ve(&a).1, "Cuenta lo que ha visto");
        a.aplica(&acaba("a", Final::Bien));
        assert_eq!((ve(&a).1.as_str(), a.el("a").unwrap().va), ("Ha acabado", ComoVa::Bien));
    }

    #[test]
    fn el_esquema_ensena_los_ultimos_hasta_que_encargue_a_otros() {
        let quienes = |a: &Agentes| a.del_esquema().map(|uno| uno.id.clone()).collect::<Vec<_>>();
        let mut a = con(&[encarga("a", "Uno"), encarga("b", "Dos"), empieza("b", "Dos", Some("Explore"), true), acaba("b", Final::Bien)]);
        a.aplica(&Suceso::Resultado { id: "a".into(), texto: String::new(), error: false });
        assert_eq!(quienes(&a), ["a", "b"]);
        // Se le pide otra cosa, y otra: mientras no encargue nada, siguen ahí aunque la barra ya esté vacía.
        a.otra_cosa();
        a.otra_cosa();
        assert_eq!((quienes(&a), a.de_la_barra().count()), (vec!["a".to_string(), "b".into()], 0));
        a.aplica(&encarga("c", "Tres"));
        assert_eq!(quienes(&a), ["c"]);
        // Al empezar de nuevo no queda ninguno.
        a.de_nuevo();
        assert!(quienes(&a).is_empty());
    }

    #[test]
    fn de_cada_uno_se_ve_lo_que_se_le_pidio_y_todo_lo_que_hace() {
        let mut a = con(&[encarga("a", "Contar"), empieza("a", "Contar", Some("Explore"), true)]);
        assert_eq!(a.aplica(&hace("a", "Read", json!({"file_path": "pan.md"}))), Some(("a".into(), Toque::Nueva(1))));
        a.aplica(&aparte("a", Aparte::Modelo("claude-haiku-5-5".into())));
        a.aplica(&aparte("a", Aparte::Gasta(22_880)));
        let uno = a.el("a").unwrap();
        assert!(matches!(&uno.charla.piezas[..], [Pieza::Persona { texto, .. }, Pieza::Paso(_)] if texto == "Cuenta los panes"));
        assert_eq!((uno.modelo.as_deref(), uno.gastado, uno.se_ve_por_dentro), (Some("claude-haiku-5-5"), 22_880, true));
        // De alguien que no se sabe quién es no se apunta nada.
        assert_eq!(a.aplica(&hace("z", "Read", json!({}))), None);
    }

    #[test]
    fn lo_que_cambia_se_cuenta_por_archivos() {
        let edita = |ruta: &str| hace("a", "Edit", json!({"file_path": ruta, "old_string": "1", "new_string": "2"}));
        let a = con(&[encarga("a", "Amasar"), empieza("a", "Amasar", Some("x"), true), edita("pan.md"), hace("a", "Write", json!({"file_path": "horno/sal.md", "content": "3"}))]);
        assert_eq!(a.el("a").unwrap().tocados(), ["pan.md", "sal.md"]);
    }

    #[test]
    fn de_las_que_no_cuentan_nada_se_sabe_cuando_acaban() {
        let fin = |error| Suceso::Resultado { id: "a".into(), texto: "".into(), error };
        let va = |a: &Agentes| a.el("a").unwrap().va;
        assert_eq!(va(&con(&[encarga("a", "Contar"), fin(false)])), ComoVa::Bien);
        assert_eq!(va(&con(&[encarga("a", "Contar"), fin(true)])), ComoVa::Mal);
        assert_eq!(va(&con(&[encarga("a", "Contar"), Suceso::FinTurno { error: None }])), ComoVa::Parado);
        // Claude contesta en el acto que ya lo ha lanzado: el agente sigue, también si ella acaba.
        let lanzado = con(&[encarga("a", "Contar"), empieza("a", "Contar", None, true), fin(false), Suceso::FinTurno { error: None }]);
        assert_eq!(va(&lanzado), ComoVa::EnMarcha);
        // El que hace delante de ella no sigue si la paran.
        assert_eq!(va(&con(&[empieza("a", "Contar", None, false), Suceso::FinTurno { error: None }])), ComoVa::Parado);
    }

    #[test]
    fn una_orden_de_fondo_dice_que_ejecuta_y_donde_escribe() {
        let mut a = con(&[
            Suceso::Herramienta { id: "o".into(), nombre: "Bash".into(), entrada: json!({"command": "npm run dev", "description": "Arranca la web", "run_in_background": true}) },
            aparte("o", Aparte::Empieza(Encargo { tarea: "Arranca la web".into(), tipo: None, encargo: String::new(), para: Some("b1".into()), de_fondo: true })),
        ]);
        let uno = a.el("o").unwrap();
        assert_eq!((uno.tarea.as_str(), uno.ahora().as_str()), ("Arranca la web", "Sigue de fondo"));
        assert!(matches!(&uno.charla.piezas[..], [Pieza::Paso(paso)] if paso.entrada["command"] == "npm run dev"));
        a.aplica(&aparte("o", Aparte::Escribe("C:/t/b1.output".into())));
        assert_eq!(a.el("o").unwrap().escribe, Some(PathBuf::from("C:/t/b1.output")));
    }

    #[test]
    fn la_barra_se_queda_con_los_de_ahora_y_con_los_que_siguen() {
        let mut a = con(&[empieza("a", "Uno", Some("x"), true), empieza("b", "Dos", Some("x"), true), acaba("a", Final::Bien)]);
        let barra = |a: &Agentes| a.de_la_barra().map(|uno| uno.id.clone()).collect::<Vec<_>>();
        assert_eq!(barra(&a), ["a", "b"]);
        a.otra_cosa();
        assert_eq!(barra(&a), ["b"]);
        a.aplica(&empieza("c", "Tres", Some("x"), true));
        assert_eq!(barra(&a), ["b", "c"]);
        a.se_acabo();
        assert_eq!((a.trabajando(), a.el("c").unwrap().va), (0, ComoVa::Parado));
        assert!(a.el("a").is_some());
    }

    #[test]
    fn con_muchos_los_que_han_acabado_se_cuentan_y_no_estorban() {
        let ids = ["a", "b", "c", "d", "e", "f"];
        let mut a = con(&ids.map(|id| empieza(id, id, Some("x"), true)));
        assert_eq!((a.a_la_vista(false).0.len(), a.a_la_vista(false).1), (6, 0));
        a.aplica(&acaba("b", Final::Bien));
        a.aplica(&acaba("d", Final::Bien));
        // El que ha fallado se queda: hay que verlo.
        a.aplica(&acaba("e", Final::Mal));
        let ve = |todos| a.a_la_vista(todos).0.iter().map(|uno| uno.id.clone()).collect::<Vec<_>>();
        assert_eq!((ve(false), a.a_la_vista(false).1), (["a", "c", "e", "f"].map(String::from).to_vec(), 2));
        assert_eq!(ve(true), ids);
    }

    #[test]
    fn se_cuenta_en_una_frase() {
        let uno = |id: &str| empieza(id, id, Some("x"), true);
        let orden = |id: &str| empieza(id, id, None, true);
        let dice = |sucesos: &[Suceso]| con(sucesos).dicho().unwrap_or_default();
        assert_eq!(dice(&[]), "");
        assert_eq!(dice(&[uno("a")]), "Un agente trabajando");
        assert_eq!(dice(&[uno("a"), uno("b"), orden("c")]), "2 agentes trabajando y una orden de fondo");
        assert_eq!(dice(&[orden("c"), orden("d")]), "2 órdenes de fondo");
        assert_eq!(dice(&[uno("a"), uno("b"), acaba("a", Final::Bien)]), "Un agente trabajando, 1 ha acabado");
        assert_eq!(dice(&[uno("a"), uno("b"), acaba("a", Final::Bien), acaba("b", Final::Bien)]), "2 agentes han acabado");
        assert_eq!(dice(&[uno("a"), acaba("a", Final::Bien)]), "Un agente ha acabado");
        assert_eq!(dice(&[uno("a"), uno("b"), acaba("a", Final::Bien), acaba("b", Final::Mal)]), "2 agentes han acabado, 1 con un fallo");
        // Una orden que acaba no es un agente más.
        assert_eq!(dice(&[uno("a"), uno("b"), orden("c"), acaba("c", Final::Parado)]), "2 agentes trabajando");
        assert_eq!(dice(&[uno("a"), orden("c"), acaba("a", Final::Bien), acaba("c", Final::Mal)]), "Un agente ha acabado");
        assert_eq!(dice(&[orden("c"), orden("d"), acaba("c", Final::Mal), acaba("d", Final::Bien)]), "2 órdenes han acabado, 1 con un fallo");
    }

    #[test]
    fn en_la_lista_de_chats_solo_se_dice_cuantos_agentes_siguen() {
        let uno = |id: &str| empieza(id, id, Some("x"), true);
        let dice = |sucesos: &[Suceso]| con(sucesos).en_corto();
        assert_eq!(dice(&[uno("a"), uno("b"), empieza("c", "c", None, true)]).as_deref(), Some("2 agentes"));
        assert_eq!(dice(&[uno("a"), uno("b"), acaba("a", Final::Mal)]).as_deref(), Some("Un agente"));
        assert_eq!(dice(&[uno("a"), acaba("a", Final::Bien), empieza("c", "c", None, true)]), None);
    }

    #[test]
    fn un_permiso_dice_que_agente_lo_pide_por_su_tarea() {
        let a = con(&[empieza("a", "Contar los panes", Some("Explore"), true), empieza("b", "Amasar", Some("x"), true)]);
        assert_eq!(a.quien_lo_pide("t-b"), "Lo pide un agente: Amasar.");
        // Uno que ha lanzado otro agente no está en la barra.
        assert_eq!(a.quien_lo_pide("t-z"), "Lo pide un agente.");
    }

    #[test]
    fn solo_se_lee_de_donde_dice_la_ia_que_escribe() {
        let dicho = "Command running in background with ID: b3. Output is being written to: C:\\Temp\\claude\\tasks\\b3.output. You will be notified when it completes. To check interim output, use Read on that file path.";
        assert_eq!(donde_escribe(dicho), Some(PathBuf::from("C:\\Temp\\claude\\tasks\\b3.output")));
        assert_eq!(donde_escribe("Output is being written to: ..\\secreto.output. Y ya"), None);
        assert_eq!(donde_escribe("Output is being written to: C:\\Users\\clave.txt. Y ya"), None);
        assert_eq!(donde_escribe("hecho"), None);
    }

    #[test]
    fn de_los_mas_viejos_no_se_guarda_todo_para_siempre() {
        let mut a = Agentes::default();
        a.aplica(&empieza("sigue", "Sigue", Some("x"), true));
        for n in 0..super::TOPE + 20 {
            a.aplica(&empieza(&n.to_string(), "Uno", Some("x"), true));
            a.aplica(&acaba(&n.to_string(), Final::Bien));
            a.otra_cosa();
        }
        assert!(a.todos.len() <= super::TOPE && a.el("sigue").is_some() && a.el("0").is_none());
        assert_eq!(a.de_la_barra().map(|uno| uno.id.as_str()).collect::<Vec<_>>(), ["sigue"]);
    }
}
