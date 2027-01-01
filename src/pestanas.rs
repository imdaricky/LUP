// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los archivos abiertos en un mismo panel, como en VS Code: cuál se ve, cuál está solo de paso y a cuál se vuelve al
//! cerrar uno. Aquí solo está el orden; lo que hay en cada pestaña lo sabe el taller.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Nunca están vacías: al cerrar la última, lo que se cierra es el panel.
#[derive(Clone)]
pub struct Pestanas<T> {
    todas: Vec<Pestana<T>>,
    activa: usize,
    /// Cuántas veces se ha ido a una: así se sabe cuál se vio después de cuál.
    veces: u64,
}

#[derive(Clone)]
pub struct Pestana<T> {
    pub cosa: T,
    /// Se está mirando: la siguiente que se abra igual ocupa su sitio.
    pub de_paso: bool,
    vista: u64,
}

impl<T> Pestanas<T> {
    pub fn con(cosa: T, de_paso: bool) -> Self {
        Self { todas: vec![Pestana { cosa, de_paso, vista: 0 }], activa: 0, veces: 0 }
    }

    pub fn todas(&self) -> &[Pestana<T>] {
        &self.todas
    }

    pub fn cosas(&self) -> impl Iterator<Item = &T> {
        self.todas.iter().map(|pestana| &pestana.cosa)
    }

    pub fn activa(&self) -> &T {
        &self.todas[self.activa].cosa
    }

    pub fn cual(&self) -> usize {
        self.activa
    }

    pub fn varias(&self) -> bool {
        self.todas.len() > 1
    }

    pub fn busca(&self, es: impl Fn(&T) -> bool) -> Option<usize> {
        self.cosas().position(es)
    }

    /// De paso, en el sitio de la que ya lo estuviera. Si no, a la derecha de la que se ve.
    pub fn abre(&mut self, cosa: T, de_paso: bool) {
        let nueva = Pestana { cosa, de_paso, vista: 0 };
        let sitio = self.todas.iter().position(|pestana| pestana.de_paso).filter(|_| de_paso);
        let sitio = match sitio {
            Some(sitio) => {
                self.todas[sitio] = nueva;
                sitio
            }
            None => {
                self.todas.insert(self.activa + 1, nueva);
                self.activa + 1
            }
        };
        self.ve_a(sitio);
    }

    pub fn ve_a(&mut self, cual: usize) {
        if let Some(pestana) = self.todas.get_mut(cual) {
            self.veces += 1;
            pestana.vista = self.veces;
            self.activa = cual;
        }
    }

    pub fn se_queda(&mut self, cual: usize) {
        if let Some(pestana) = self.todas.get_mut(cual) {
            pestana.de_paso = false;
        }
    }

    /// La última no se quita: devuelve `None`, y le toca al panel. Si era la que se veía, se vuelve a la de antes.
    pub fn quita(&mut self, cual: usize) -> Option<T> {
        if !self.varias() || cual >= self.todas.len() {
            return None;
        }
        let quitada = self.todas.remove(cual);
        if cual == self.activa {
            let ultima = self.todas.iter().enumerate().max_by_key(|(_, pestana)| pestana.vista);
            self.activa = ultima.map_or(0, |(cual, _)| cual);
        } else if cual < self.activa {
            self.activa -= 1;
        }
        Some(quitada.cosa)
    }

    /// La que está `paso` más allá, dando la vuelta.
    pub fn vecina(&self, paso: isize) -> usize {
        (self.activa as isize + paso).rem_euclid(self.todas.len() as isize) as usize
    }
}

/// Un panel con varios archivos, como se apunta de una vez para otra. En la mesa sigue yendo solo el que se ve, que es
/// lo que sabe leer un Lup de antes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Juntos {
    pub se_ve: PathBuf,
    pub todos: Vec<PathBuf>,
    #[serde(default)]
    pub de_paso: Option<PathBuf>,
}

impl Juntos {
    /// Si solo hay uno, y se queda, no hay nada que apuntar.
    pub fn de<T>(pestanas: &Pestanas<T>, ruta: impl Fn(&T) -> PathBuf) -> Option<Self> {
        let de_paso = pestanas.todas.iter().find(|pestana| pestana.de_paso).map(|pestana| ruta(&pestana.cosa));
        (pestanas.varias() || de_paso.is_some()).then(|| Self {
            se_ve: ruta(pestanas.activa()),
            todos: pestanas.cosas().map(&ruta).collect(),
            de_paso,
        })
    }

    /// Los que se veían con ese, menos los que ya no están. `None`: no queda ninguno.
    pub fn con(se_ve: &Path, apuntados: &[Self], esta: impl Fn(&Path) -> bool) -> Option<Self> {
        let suyos = apuntados.iter().find(|juntos| juntos.se_ve == se_ve && juntos.todos.contains(&juntos.se_ve));
        let suelto = Self { se_ve: se_ve.into(), todos: vec![se_ve.into()], de_paso: None };
        let mut juntos = suyos.cloned().unwrap_or(suelto);
        juntos.todos.retain(|ruta| esta(ruta));
        if !juntos.todos.contains(&juntos.se_ve) {
            juntos.se_ve = juntos.todos.first()?.clone();
        }
        Some(juntos)
    }
}

/// Lo que se lee en cada pestaña. Si dos archivos se llaman igual, también la carpeta que los distingue.
pub fn letreros(rutas: &[PathBuf]) -> Vec<(String, Option<String>)> {
    let nombre = |ruta: &Path| crate::piezas::nombre_de(ruta);
    let igual = |a: &Path, b: &Path| nombre(a).to_lowercase() == nombre(b).to_lowercase();
    let letrero = |(cual, ruta): (usize, &PathBuf)| {
        let tocayos = rutas.iter().enumerate().filter(|(otro, otra)| *otro != cual && igual(ruta, otra));
        let tocayos: Vec<&PathBuf> = tocayos.map(|(_, otra)| otra).collect();
        let carpeta = (!tocayos.is_empty()).then(|| {
            let hondo = ruta.components().count();
            let distingue = |cuantas: &usize| tocayos.iter().all(|otra| final_de(otra, *cuantas) != final_de(ruta, *cuantas));
            final_de(ruta, (1..hondo).find(distingue).unwrap_or(hondo))
        });
        (nombre(ruta), carpeta)
    };
    rutas.iter().enumerate().map(letrero).collect()
}

/// Las últimas carpetas en las que está: «estilos», o «web/estilos» si se piden dos.
fn final_de(ruta: &Path, cuantas: usize) -> String {
    let carpetas = ruta.parent().into_iter().flat_map(Path::components);
    let mut ultimas: Vec<_> = carpetas.rev().take(cuantas).map(|parte| parte.as_os_str().to_string_lossy()).collect();
    ultimas.reverse();
    ultimas.join("/")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Con «*» la que se ve, y entre paréntesis la que está de paso.
    fn dibujo(pestanas: &Pestanas<&str>) -> String {
        let una = |(cual, pestana): (usize, &Pestana<&str>)| {
            let nombre = if pestana.de_paso { format!("({})", pestana.cosa) } else { pestana.cosa.to_string() };
            if cual == pestanas.cual() { format!("*{nombre}") } else { nombre }
        };
        pestanas.todas().iter().enumerate().map(una).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn lo_que_se_abre_de_paso_ocupa_el_sitio_de_lo_que_se_abrio_de_paso() {
        let mut pestanas = Pestanas::con("a", true);
        pestanas.abre("b", true);
        assert_eq!(dibujo(&pestanas), "*(b)");
        // Se ha escrito en él, o se le ha dado dos veces: se queda.
        pestanas.se_queda(0);
        pestanas.abre("c", true);
        assert_eq!(dibujo(&pestanas), "b *(c)");
        pestanas.ve_a(0);
        pestanas.abre("d", true);
        assert_eq!(dibujo(&pestanas), "b *(d)");
        // Uno que se queda no echa a nadie, y sale al lado del que se ve.
        pestanas.ve_a(0);
        pestanas.abre("e", false);
        assert_eq!(dibujo(&pestanas), "b *e (d)");
        assert!(pestanas.varias() && pestanas.busca(|cosa| *cosa == "d") == Some(2));
    }

    #[test]
    fn al_cerrar_la_que_se_ve_se_vuelve_a_la_que_se_veia_antes() {
        let mut pestanas = Pestanas::con("a", false);
        for cosa in ["b", "c", "d"] {
            pestanas.abre(cosa, false);
        }
        pestanas.ve_a(1);
        pestanas.ve_a(3);
        assert_eq!((pestanas.quita(3), dibujo(&pestanas).as_str()), (Some("d"), "a *b c"));
        // Cerrar otra no cambia la que se ve, esté a un lado o al otro.
        assert_eq!((pestanas.quita(0), dibujo(&pestanas).as_str()), (Some("a"), "*b c"));
        assert_eq!((pestanas.quita(1), dibujo(&pestanas).as_str()), (Some("c"), "*b"));
        assert_eq!((pestanas.quita(0), pestanas.quita(7), dibujo(&pestanas).as_str()), (None, None, "*b"));
    }

    #[test]
    fn se_pasa_de_una_a_otra_dando_la_vuelta() {
        let mut pestanas = Pestanas::con("a", false);
        assert_eq!([pestanas.vecina(1), pestanas.vecina(-1)], [0, 0]);
        pestanas.abre("b", false);
        pestanas.abre("c", false);
        assert_eq!([pestanas.vecina(1), pestanas.vecina(-1)], [0, 1]);
    }

    #[test]
    fn dos_que_se_llaman_igual_llevan_la_carpeta_que_los_distingue() {
        let rutas = [r"C:\pan\web\a.css", r"C:\pan\tienda\A.css", r"C:\pan\b.css"].map(PathBuf::from);
        let dicen = |rutas: &[PathBuf]| -> Vec<Option<String>> { letreros(rutas).into_iter().map(|(_, donde)| donde).collect() };
        assert_eq!(dicen(&rutas), [Some("web".into()), Some("tienda".into()), None]);
        // La carpeta también se llama igual: hace falta la de encima.
        let rutas = [r"C:\pan\uno\src\mod.rs", r"C:\pan\dos\src\mod.rs", r"C:\pan\mod.rs"].map(PathBuf::from);
        assert_eq!(dicen(&rutas), [Some("uno/src".into()), Some("dos/src".into()), Some("pan".into())]);
        assert_eq!(letreros(&rutas[..1]), [("mod.rs".to_string(), None)]);
    }

    #[test]
    fn se_apuntan_y_vuelven_como_estaban() {
        let mut pestanas = Pestanas::con("a", false);
        assert_eq!(Juntos::de(&pestanas, |ruta| PathBuf::from(*ruta)), None);
        pestanas.abre("b", false);
        pestanas.abre("c", true);
        pestanas.ve_a(1);
        let juntos = Juntos::de(&pestanas, |ruta| PathBuf::from(*ruta)).unwrap();
        assert_eq!((juntos.se_ve.as_path(), juntos.de_paso.as_deref()), (Path::new("b"), Some(Path::new("c"))));
        let vuelve = |se_ve: &str, faltan: &[&str]| {
            let esta = |ruta: &Path| !faltan.iter().any(|falta| Path::new(falta) == ruta);
            Juntos::con(Path::new(se_ve), std::slice::from_ref(&juntos), esta)
        };
        assert_eq!(vuelve("b", &[]), Some(juntos.clone()));
        // Entre medias se ha borrado el que se veía: se ve otro.
        let sin_b = vuelve("b", &["b"]).unwrap();
        assert_eq!((sin_b.se_ve.as_path(), sin_b.todos.len()), (Path::new("a"), 2));
        assert_eq!(vuelve("b", &["a", "b", "c"]), None);
        // Un Lup de antes ha dejado otro delante: lo apuntado ya no vale.
        assert_eq!(vuelve("z", &[]).unwrap().todos, [PathBuf::from("z")]);
    }
}
