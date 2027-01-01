// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La mesa: columnas, y en cada una, uno o varios huecos. Hay varios escritorios y se ve uno cada vez. Aquí solo está
//! el orden; lo que hay en cada hueco lo sabe el taller.

/// Los escritorios que hay.
pub const ESCRITORIOS: usize = 3;

pub struct Mesa<T> {
    /// Las del escritorio que se ve.
    columnas: Vec<Columna<T>>,
    activo: Option<u64>,
    /// La pantalla del principio está delante: todo sigue en su sitio, pero no se ve.
    tapada: bool,
    siguiente: u64,
    /// Cuál se ve.
    escritorio: usize,
    /// Los que no se ven, como se dejaron. El sitio del que se ve está vacío.
    aparte: [Aparte<T>; ESCRITORIOS],
}

/// Un escritorio que no se ve.
struct Aparte<T> {
    columnas: Vec<Columna<T>>,
    activo: Option<u64>,
}

impl<T> Default for Aparte<T> {
    fn default() -> Self {
        Self { columnas: vec![], activo: None }
    }
}

pub struct Columna<T> {
    pub id: u64,
    pub huecos: Vec<Hueco<T>>,
}

pub struct Hueco<T> {
    pub id: u64,
    pub cosa: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Donde {
    /// En lugar de lo que hay en el hueco activo.
    Aqui,
    /// En una columna nueva, a la derecha de la activa.
    AlLado,
    /// En la misma columna, debajo del activo.
    Debajo,
    /// Al final de la última columna.
    EnLaPila,
}

impl<T> Default for Mesa<T> {
    fn default() -> Self {
        Self { columnas: vec![], activo: None, tapada: false, siguiente: 1, escritorio: 0, aparte: Default::default() }
    }
}

impl<T> Mesa<T> {
    pub fn columnas(&self) -> &[Columna<T>] {
        &self.columnas
    }

    /// Las de todos los escritorios, empezando por el que se ve.
    pub fn todas_las_columnas(&self) -> impl Iterator<Item = &Columna<T>> {
        self.columnas.iter().chain(self.aparte.iter().flat_map(|otro| &otro.columnas))
    }

    /// Los del escritorio que se ve.
    pub fn huecos(&self) -> impl Iterator<Item = &Hueco<T>> {
        self.columnas.iter().flat_map(|columna| &columna.huecos)
    }

    /// Los de todos los escritorios, empezando por el que se ve.
    pub fn todos(&self) -> impl Iterator<Item = &Hueco<T>> {
        self.todas_las_columnas().flat_map(|columna| &columna.huecos)
    }

    pub fn escritorio(&self) -> usize {
        self.escritorio
    }

    /// Las columnas de un escritorio, se vea o no.
    pub fn columnas_de(&self, escritorio: usize) -> &[Columna<T>] {
        if escritorio == self.escritorio { &self.columnas } else { &self.aparte[escritorio].columnas }
    }

    /// Pasa a otro escritorio, y deja este como está. Devuelve si ha cambiado.
    pub fn pasa_a(&mut self, escritorio: usize) -> bool {
        if escritorio == self.escritorio || escritorio >= ESCRITORIOS {
            return false;
        }
        let otro = std::mem::take(&mut self.aparte[escritorio]);
        let este = Aparte { columnas: std::mem::replace(&mut self.columnas, otro.columnas), activo: self.activo };
        self.aparte[self.escritorio] = este;
        (self.activo, self.tapada, self.escritorio) = (otro.activo, false, escritorio);
        true
    }

    /// Se lleva un hueco de los que se ven a otro escritorio, en una columna suya, y allí queda activo.
    pub fn manda_a(&mut self, id: u64, escritorio: usize) -> bool {
        if escritorio == self.escritorio || escritorio >= ESCRITORIOS || self.tapada || self.sitio(id).is_none() {
            return false;
        }
        let Some(cosa) = self.quita(id) else { return false };
        let columna = Columna { id: self.numero(), huecos: vec![Hueco { id, cosa }] };
        let otro = &mut self.aparte[escritorio];
        otro.columnas.push(columna);
        otro.activo = Some(id);
        true
    }

    pub fn cuantos(&self) -> usize {
        self.huecos().count()
    }

    pub fn activo(&self) -> Option<&Hueco<T>> {
        self.huecos().find(|hueco| Some(hueco.id) == self.activo)
    }

    /// El que tienes delante: el activo, si no lo tapa la pantalla del principio.
    pub fn delante(&self) -> Option<&Hueco<T>> {
        self.activo().filter(|_| !self.tapada)
    }

    pub fn tapada(&self) -> bool {
        self.tapada
    }

    /// Pone delante la pantalla del principio sin tocar nada. Si en la mesa no hay más que ella, no tapa nada.
    pub fn tapa(&mut self, es_ella: impl Fn(&T) -> bool) {
        let hay_mas = self.huecos().any(|hueco| !es_ella(&hueco.cosa));
        self.tapada = hay_mas;
    }

    /// Y si estaba tapada, la destapa; si está en otro escritorio, pasa a él. Devuelve si ha cambiado lo que se tiene
    /// delante.
    pub fn activa(&mut self, id: u64) -> bool {
        if let Some(otro) = self.escritorio_de(id) {
            self.pasa_a(otro);
            self.activo = Some(id);
            return true;
        }
        let cambia = (self.tapada || self.activo != Some(id)) && self.sitio(id).is_some();
        if cambia {
            (self.activo, self.tapada) = (Some(id), false);
        }
        cambia
    }

    pub fn cosa_mut(&mut self, id: u64) -> Option<&mut T> {
        let suyas = self.aparte.iter_mut().flat_map(|otro| &mut otro.columnas);
        self.columnas.iter_mut().chain(suyas).flat_map(|columna| &mut columna.huecos).find(|hueco| hueco.id == id).map(|hueco| &mut hueco.cosa)
    }

    /// En cualquier escritorio; antes, en el que se ve.
    pub fn busca(&self, es: impl Fn(&T) -> bool) -> Option<u64> {
        self.todos().find(|hueco| es(&hueco.cosa)).map(|hueco| hueco.id)
    }

    /// Solo en el que se ve.
    pub fn busca_aqui(&self, es: impl Fn(&T) -> bool) -> Option<u64> {
        self.huecos().find(|hueco| es(&hueco.cosa)).map(|hueco| hueco.id)
    }

    /// En qué escritorio está, si no es el que se ve.
    fn escritorio_de(&self, id: u64) -> Option<usize> {
        let esta = |otro: &Aparte<T>| otro.columnas.iter().flat_map(|columna| &columna.huecos).any(|hueco| hueco.id == id);
        self.aparte.iter().position(esta)
    }

    fn sitio(&self, id: u64) -> Option<(usize, usize)> {
        self.columnas.iter().enumerate().find_map(|(c, columna)| {
            columna.huecos.iter().position(|hueco| hueco.id == id).map(|h| (c, h))
        })
    }

    fn numero(&mut self) -> u64 {
        self.siguiente += 1;
        self.siguiente
    }

    /// Pone algo en la mesa y lo deja activo. Devuelve su hueco y lo que había, si se ha cambiado.
    pub fn pone(&mut self, cosa: T, donde: Donde) -> (u64, Option<T>) {
        let id = self.numero();
        let activo = self.activo.and_then(|id| self.sitio(id));
        (self.activo, self.tapada) = (Some(id), false);
        let hueco = Hueco { id, cosa };
        match (activo, donde) {
            (Some((c, h)), Donde::Aqui) => {
                let antes = std::mem::replace(&mut self.columnas[c].huecos[h], hueco);
                (id, Some(antes.cosa))
            }
            (Some((c, h)), Donde::Debajo) => {
                self.columnas[c].huecos.insert(h + 1, hueco);
                (id, None)
            }
            (Some(_), Donde::EnLaPila) => {
                let ultima = self.columnas.len() - 1;
                self.columnas[ultima].huecos.push(hueco);
                (id, None)
            }
            (activo, _) => {
                let columna = Columna { id: self.numero(), huecos: vec![hueco] };
                self.columnas.insert(activo.map_or(self.columnas.len(), |(c, _)| c + 1), columna);
                (id, None)
            }
        }
    }

    /// Quita un hueco. Si era el activo, pasa a serlo el de al lado.
    pub fn quita(&mut self, id: u64) -> Option<T> {
        if let Some(otro) = self.escritorio_de(id) {
            // Se hace como si se viera, y se vuelve.
            let (aqui, tapada) = (self.escritorio, self.tapada);
            self.pasa_a(otro);
            let quitado = self.quita(id);
            self.pasa_a(aqui);
            self.tapada = tapada;
            return quitado;
        }
        let (c, h) = self.sitio(id)?;
        let quitado = self.columnas[c].huecos.remove(h);
        if self.columnas[c].huecos.is_empty() {
            self.columnas.remove(c);
        }
        if self.activo == Some(id) {
            let columna = self.columnas.get(c.min(self.columnas.len().saturating_sub(1)));
            self.activo = columna.and_then(|columna| {
                columna.huecos.get(h.min(columna.huecos.len().saturating_sub(1))).map(|hueco| hueco.id)
            });
        }
        Some(quitado.cosa)
    }

    /// El que va `paso` huecos más allá, dando la vuelta. Tapada, el mismo que se dejó: primero se vuelve a él.
    pub fn vecino(&self, paso: isize) -> Option<u64> {
        let paso = if self.tapada { 0 } else { paso };
        let ids: Vec<u64> = self.huecos().map(|hueco| hueco.id).collect();
        let aqui = ids.iter().position(|id| Some(*id) == self.activo)? as isize;
        ids.get((aqui + paso).rem_euclid(ids.len() as isize) as usize).copied()
    }

    /// El de ese lado: a izquierda y derecha, otra columna, a la misma altura; arriba y abajo, la misma. No da la vuelta.
    /// Tapada, el mismo que se dejó.
    pub fn hacia(&self, columnas: isize, filas: isize) -> Option<u64> {
        let (c, h) = self.activo.and_then(|id| self.sitio(id))?;
        if self.tapada {
            return self.activo;
        }
        let otra = self.columnas.get(c.checked_add_signed(columnas)?)?;
        let altura = if columnas == 0 {
            h.checked_add_signed(filas)?
        } else {
            h * otra.huecos.len() / self.columnas[c].huecos.len()
        };
        otra.huecos.get(altura).map(|hueco| hueco.id)
    }

    /// Lo lleva una columna más allá, o lo saca de su pila a una columna suya. Tapada no se mueve nada: no se vería.
    pub fn mueve(&mut self, id: u64, a_la_derecha: bool) -> bool {
        let Some((c, h)) = self.sitio(id).filter(|_| !self.tapada) else { return false };
        if self.columnas[c].huecos.len() > 1 {
            let hueco = self.columnas[c].huecos.remove(h);
            let columna = Columna { id: self.numero(), huecos: vec![hueco] };
            self.columnas.insert(if a_la_derecha { c + 1 } else { c }, columna);
            return true;
        }
        let otra = if a_la_derecha { c + 1 } else { c.wrapping_sub(1) };
        if otra >= self.columnas.len() {
            return false;
        }
        self.columnas.swap(c, otra);
        true
    }
}

/// Dónde se abre lo que va al lado, como en los gestores de ventanas de Linux: la segunda, al lado de la primera, y
/// las demás se apilan a la derecha mientras quepan. `en_la_ultima`, las que ya hay en la última columna.
pub fn al_lado(columnas: usize, en_la_ultima: usize, alto: f32) -> Donde {
    /// Por debajo de esto, en un chat no se lee nada.
    const ALTO: f32 = 260.;
    if columnas >= 2 && alto / (en_la_ultima + 1) as f32 >= ALTO { Donde::EnLaPila } else { Donde::AlLado }
}

/// Cómo repartir `cuantos` huecos nuevos si en la ventana caben `caben` columnas: cuántos van en
/// cada una.
pub fn reparte(cuantos: usize, caben: usize) -> Vec<usize> {
    let columnas = caben.clamp(1, cuantos.max(1));
    (0..columnas).map(|c| cuantos / columnas + usize::from(c < cuantos % columnas)).collect()
}

/// Lo que hay que correr la mesa para ver entera una columna, corriendo lo menos posible.
/// `corrida` y lo que sale son cero o menos, como en el motor gráfico.
pub fn corre_hasta(corrida: f32, ancho: f32, izquierda: f32, derecha: f32) -> f32 {
    corrida.min(ancho - derecha).max(-izquierda)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_mesa_corre_lo_justo_para_ver_la_columna() {
        for (corrida, izquierda, derecha, queda) in [
            (0., 300., 600., 0.),      // ya se ve
            (0., 900., 1200., -200.),  // asoma por la derecha
            (-500., 300., 600., -300.), // se ha quedado a la izquierda
            (0., 600., 1900., -600.),  // no cabe entera: manda su principio
        ] {
            assert_eq!(corre_hasta(corrida, 1000., izquierda, derecha), queda, "{izquierda}-{derecha}");
        }
    }

    fn dibujo(mesa: &Mesa<&'static str>) -> String {
        mesa.columnas()
            .iter()
            .map(|c| {
                c.huecos
                    .iter()
                    .map(|h| if Some(h.id) == mesa.activo { format!("[{}]", h.cosa) } else { h.cosa.to_string() })
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn se_pone_se_cambia_y_se_quita() {
        let mut mesa = Mesa::default();
        let (a, _) = mesa.pone("a", Donde::Aqui);
        mesa.pone("b", Donde::AlLado);
        let (c, _) = mesa.pone("c", Donde::Debajo);
        assert_eq!(dibujo(&mesa), "a b/[c]");
        mesa.activa(a);
        let (d, antes) = mesa.pone("d", Donde::Aqui);
        assert_eq!((dibujo(&mesa).as_str(), antes), ("[d] b/c", Some("a")));
        mesa.pone("e", Donde::AlLado);
        assert_eq!(dibujo(&mesa), "d [e] b/c");
        mesa.activa(c);
        mesa.quita(c);
        assert_eq!(dibujo(&mesa), "d e [b]");
        mesa.quita(d);
        assert_eq!(dibujo(&mesa), "e [b]");
        for hueco in [mesa.activo, mesa.vecino(1)] {
            mesa.quita(hueco.unwrap());
        }
        assert_eq!((dibujo(&mesa).as_str(), mesa.activo.is_none()), ("", true));
    }

    #[test]
    fn se_pasea_y_se_mueve() {
        let mut mesa = Mesa::default();
        mesa.pone("a", Donde::Aqui);
        mesa.pone("b", Donde::AlLado);
        let (c, _) = mesa.pone("c", Donde::Debajo);
        let a = mesa.vecino(1).unwrap();
        assert!(mesa.activa(a) && !mesa.activa(a) && !mesa.activa(99));
        assert_eq!(mesa.vecino(-1), Some(c));
        assert!(mesa.mueve(c, true));
        assert_eq!(dibujo(&mesa), "[a] b c");
        assert!(mesa.mueve(c, false) && !mesa.mueve(a, false));
        assert_eq!(dibujo(&mesa), "[a] c b");
    }

    /// Dos hilos y estás en el segundo, con la pantalla del principio delante.
    fn tapada() -> Mesa<&'static str> {
        let mut mesa = Mesa::default();
        mesa.pone("a", Donde::Aqui);
        mesa.pone("b", Donde::AlLado);
        mesa.tapa(|cosa| *cosa == "lanzador");
        mesa
    }

    #[test]
    fn tapada_no_se_ve_nada_y_todo_sigue_en_su_sitio() {
        let mesa = tapada();
        assert!(mesa.tapada() && mesa.delante().is_none());
        assert_eq!(dibujo(&mesa), "a [b]");
    }

    #[test]
    fn si_solo_hay_un_lanzador_no_hay_nada_que_tapar() {
        let mut mesa = Mesa::default();
        mesa.pone("lanzador", Donde::Aqui);
        mesa.tapa(|cosa| *cosa == "lanzador");
        assert!(!mesa.tapada() && mesa.delante().is_some());
        mesa.pone("a", Donde::AlLado);
        mesa.tapa(|cosa| *cosa == "lanzador");
        assert!(mesa.tapada());
    }

    #[test]
    fn se_destapa_al_ir_a_cualquier_sitio() {
        let mut mesa = tapada();
        // Volver a donde se estaba también es cambiar: hasta ahora no se veía.
        let b = mesa.activo().unwrap().id;
        assert!(mesa.activa(b) && !mesa.tapada() && !mesa.activa(b));
        assert_eq!(dibujo(&mesa), "a [b]");
        let mut mesa = tapada();
        assert!(!mesa.activa(99) && mesa.tapada());
        mesa.pone("c", Donde::AlLado);
        assert_eq!((dibujo(&mesa).as_str(), mesa.tapada()), ("a b [c]", false));
    }

    #[test]
    fn tapada_no_se_mueve_nada_a_escondidas() {
        let mut mesa = tapada();
        let b = mesa.activo().unwrap().id;
        assert!(!mesa.mueve(b, false));
        assert_eq!(dibujo(&mesa), "a [b]");
        // La primera vez se vuelve a donde se estaba; de ahí ya se pasa a los demás.
        assert_eq!([mesa.vecino(1), mesa.vecino(-1)], [Some(b); 2]);
    }

    #[test]
    fn si_se_quita_algo_de_debajo_sigue_tapada() {
        let mut mesa = tapada();
        let b = mesa.activo().unwrap().id;
        assert_eq!(mesa.quita(b), Some("b"));
        assert_eq!((dibujo(&mesa).as_str(), mesa.tapada()), ("[a]", true));
    }

    #[test]
    fn cada_escritorio_guarda_lo_suyo() {
        let mut mesa = Mesa::default();
        let (a, _) = mesa.pone("a", Donde::Aqui);
        mesa.pone("b", Donde::AlLado);
        assert!(mesa.pasa_a(1) && !mesa.pasa_a(1) && !mesa.pasa_a(ESCRITORIOS));
        assert_eq!((dibujo(&mesa).as_str(), mesa.cuantos(), mesa.todos().count()), ("", 0, 2));
        let (c, _) = mesa.pone("c", Donde::Aqui);
        // Ir a algo que está en otro lleva hasta él.
        assert!(mesa.activa(a));
        assert_eq!((mesa.escritorio(), dibujo(&mesa).as_str()), (0, "[a] b"));
        assert_eq!((mesa.busca(|cosa| *cosa == "c"), mesa.busca_aqui(|cosa| *cosa == "c")), (Some(c), None));
        // Se puede quitar sin ir.
        assert_eq!(mesa.quita(c), Some("c"));
        assert_eq!((mesa.escritorio(), mesa.columnas_de(1).len(), dibujo(&mesa).as_str()), (0, 0, "[a] b"));
    }

    #[test]
    fn se_manda_uno_a_otro_escritorio() {
        let mut mesa = Mesa::default();
        mesa.pone("a", Donde::Aqui);
        let (b, _) = mesa.pone("b", Donde::AlLado);
        assert!(!mesa.manda_a(b, 0) && !mesa.manda_a(99, 1));
        assert!(mesa.manda_a(b, 2));
        assert_eq!(dibujo(&mesa), "[a]");
        assert!(mesa.pasa_a(2));
        assert_eq!(dibujo(&mesa), "[b]");
    }

    #[test]
    fn la_segunda_va_al_lado_y_las_demas_se_apilan() {
        let mut mesa = Mesa::default();
        mesa.pone("a", Donde::Aqui);
        for cosa in ["b", "c", "d"] {
            let ultima = mesa.columnas().last().map_or(0, |columna| columna.huecos.len());
            let donde = al_lado(mesa.columnas().len(), ultima, 900.);
            mesa.pone(cosa, donde);
        }
        assert_eq!(dibujo(&mesa), "a b/c/[d]");
        // Una más ya no cabe debajo.
        assert_eq!(al_lado(2, 3, 900.), Donde::AlLado);
    }

    #[test]
    fn con_las_flechas_se_va_a_ese_lado() {
        let mut mesa = Mesa::default();
        let (a, _) = mesa.pone("a", Donde::Aqui);
        let (b, _) = mesa.pone("b", Donde::AlLado);
        let (c, _) = mesa.pone("c", Donde::Debajo);
        assert_eq!([mesa.hacia(0, -1), mesa.hacia(0, 1), mesa.hacia(1, 0), mesa.hacia(-1, 0)], [Some(b), None, None, Some(a)]);
        mesa.activa(a);
        assert_eq!([mesa.hacia(1, 0), mesa.hacia(0, 1)], [Some(b), None]);
        mesa.tapa(|cosa| *cosa == "lanzador");
        assert_eq!(mesa.hacia(1, 0), Some(a));
        assert_eq!(mesa.quita(c), Some("c"));
    }

    #[test]
    fn reparte_en_lo_que_cabe() {
        assert_eq!(reparte(3, 5), [1, 1, 1]);
        assert_eq!(reparte(5, 2), [3, 2]);
        assert_eq!(reparte(2, 0), [2]);
    }
}
