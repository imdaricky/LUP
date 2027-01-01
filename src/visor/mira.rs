// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Por dónde se mira una imagen: a qué tamaño y qué parte queda en medio. Solo cuentas, sin nada de la ventana.

pub type Punto = (f32, f32);

/// Lo que se deja libre a los lados, para las flechas, y arriba y abajo.
const LADOS: f32 = 68.;
const ALTOS: f32 = 22.;
/// Hasta dónde se acerca: más allá solo se ven cuadros.
const MAS: f32 = 8.;
/// Lo que se acerca con cada toque de + o de −.
pub const PASO: f32 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mira {
    mide: Punto,
    /// `None`: la que haga falta para verla entera, aunque cambie la ventana.
    escala: Option<f32>,
    /// Lo que queda en medio, en partes de la imagen.
    centro: Punto,
}

/// Dónde cae la imagen, desde la esquina del sitio que tiene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub fn dentro(&self, (x, y): Punto) -> bool {
        (self.x..self.x + self.ancho).contains(&x) && (self.y..self.y + self.alto).contains(&y)
    }
}

impl Mira {
    pub fn entera(mide: Punto) -> Self {
        Self { mide, escala: None, centro: (0.5, 0.5) }
    }

    /// La de verla entera. Una pequeña se queda como es.
    fn la_justa(&self, (ancho, alto): Punto) -> f32 {
        let cabe = |sitio: f32, libre: f32, mide: f32| (sitio - 2. * libre).max(40.) / mide;
        cabe(ancho, LADOS, self.mide.0).min(cabe(alto, ALTOS, self.mide.1)).min(1.)
    }

    pub fn escala(&self, sitio: Punto) -> f32 {
        self.escala.unwrap_or_else(|| self.la_justa(sitio))
    }

    fn la_mayor(&self, sitio: Punto) -> f32 {
        MAS.max(2. * (sitio.0 / self.mide.0).min(sitio.1 / self.mide.1))
    }

    pub fn se_ve_entera(&self) -> bool {
        self.escala.is_none()
    }

    pub fn puede_mas(&self, sitio: Punto) -> bool {
        self.escala(sitio) < self.la_mayor(sitio)
    }

    pub fn caja(&self, sitio: Punto) -> Caja {
        let escala = self.escala(sitio);
        let uno = |sitio: f32, mide: f32, centro: f32| {
            let mide = mide * escala;
            // Si cabe, en medio. Si no, sin dejar un hueco entre su borde y el de la ventana.
            let empieza = if mide <= sitio { (sitio - mide) / 2. } else { (sitio / 2. - centro * mide).clamp(sitio - mide, 0.) };
            (empieza, mide)
        };
        let ((x, ancho), (y, alto)) = (uno(sitio.0, self.mide.0, self.centro.0), uno(sitio.1, self.mide.1, self.centro.1));
        Caja { x, y, ancho, alto }
    }

    /// Si hay algo fuera de la vista a donde arrastrar.
    pub fn se_arrastra(&self, sitio: Punto) -> bool {
        let caja = self.caja(sitio);
        caja.ancho > sitio.0 + 0.5 || caja.alto > sitio.1 + 0.5
    }

    fn pon_la_esquina(&mut self, sitio: Punto, (x, y): Punto) {
        let caja = self.caja(sitio);
        self.centro = ((sitio.0 / 2. - x) / caja.ancho, (sitio.1 / 2. - y) / caja.alto);
        // Lo que de verdad ha quedado: si no, al volver de un borde habría que deshacer primero lo que se pasó.
        let queda = self.caja(sitio);
        self.centro = ((sitio.0 / 2. - queda.x) / queda.ancho, (sitio.1 / 2. - queda.y) / queda.alto);
    }

    /// Se acerca o se aleja sin que se mueva lo que hay en ese punto.
    pub fn acerca(&mut self, cuanto: f32, hacia: Punto, sitio: Punto) {
        self.pon(self.escala(sitio) * cuanto, hacia, sitio);
    }

    pub fn pon(&mut self, escala: f32, hacia: Punto, sitio: Punto) {
        let (justa, antes) = (self.la_justa(sitio), self.caja(sitio));
        if !escala.is_finite() || escala <= justa * 1.001 {
            return *self = Self::entera(self.mide);
        }
        let parte = ((hacia.0 - antes.x) / antes.ancho, (hacia.1 - antes.y) / antes.alto);
        self.escala = Some(escala.min(self.la_mayor(sitio)));
        let caja = self.caja(sitio);
        self.pon_la_esquina(sitio, (hacia.0 - parte.0 * caja.ancho, hacia.1 - parte.1 * caja.alto));
    }

    /// Con los botones, al pasar por su tamaño de verdad se para en él.
    pub fn da_un_paso(&mut self, mas: bool, sitio: Punto) {
        let ahora = self.escala(sitio);
        let luego = if mas { ahora * PASO } else { ahora / PASO };
        let pasa_por_el_suyo = (ahora - 1.) * (luego - 1.) < 0. && (ahora - 1.).abs() > 0.001;
        self.pon(if pasa_por_el_suyo { 1. } else { luego }, (sitio.0 / 2., sitio.1 / 2.), sitio);
    }

    pub fn arrastra(&mut self, (x, y): Punto, sitio: Punto) {
        if self.se_arrastra(sitio) {
            let caja = self.caja(sitio);
            self.pon_la_esquina(sitio, (caja.x + x, caja.y + y));
        }
    }

    /// Con dos clics: su tamaño de verdad ahí mismo y, si ya lo tenía o más, entera.
    pub fn alterna(&mut self, hacia: Punto, sitio: Punto) {
        if self.se_ve_entera() {
            let justa = self.la_justa(sitio);
            self.pon(if justa < 0.95 { 1. } else { 2. }, hacia, sitio);
        } else {
            *self = Self::entera(self.mide);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const SITIO: Punto = (1000., 600.);

    fn cerca(uno: f32, otro: f32) -> bool {
        (uno - otro).abs() < 0.01
    }

    #[test]
    fn de_primeras_se_ve_entera_y_en_medio() {
        let caja = Mira::entera((4000., 1000.)).caja(SITIO);
        assert!(cerca(caja.ancho, 1000. - 2. * LADOS) && cerca(caja.x, LADOS) && cerca(caja.y * 2. + caja.alto, 600.));
        let chica = Mira::entera((100., 50.)).caja(SITIO);
        assert_eq!(chica, Caja { x: 450., y: 275., ancho: 100., alto: 50. });
    }

    #[test]
    fn al_acercarse_no_se_mueve_lo_que_hay_bajo_el_raton() {
        let mut mira = Mira::entera((4000., 2000.));
        let raton = (640., 250.);
        let bajo_el_raton = |mira: &Mira| {
            let caja = mira.caja(SITIO);
            ((raton.0 - caja.x) / caja.ancho, (raton.1 - caja.y) / caja.alto)
        };
        let antes = bajo_el_raton(&mira);
        // Hasta que no cabe de alto, de alto va en medio: el primer paso ya la deja más grande que la ventana.
        mira.acerca(2.5, raton, SITIO);
        for cuanto in [1.3, 1.3, 0.9] {
            mira.acerca(cuanto, raton, SITIO);
            let ahora = bajo_el_raton(&mira);
            assert!((antes.0 - ahora.0).abs() < 0.002 && (antes.1 - ahora.1).abs() < 0.002, "{antes:?} {ahora:?}");
        }
    }

    #[test]
    fn no_se_pierde_de_vista_al_arrastrarla() {
        let mut mira = Mira::entera((4000., 2000.));
        mira.arrastra((500., 500.), SITIO);
        assert!(mira.se_ve_entera() && mira == Mira::entera((4000., 2000.)), "entera no hay a dónde");
        mira.pon(1., (500., 300.), SITIO);
        mira.arrastra((9000., -9000.), SITIO);
        let caja = mira.caja(SITIO);
        assert!(cerca(caja.x, 0.) && cerca(caja.y, 600. - 2000.));
        // Desde el borde, el primer paso de vuelta ya se nota.
        mira.arrastra((-10., 0.), SITIO);
        assert!(cerca(mira.caja(SITIO).x, -10.));
    }

    #[test]
    fn ni_se_acerca_ni_se_aleja_sin_fin() {
        let mut mira = Mira::entera((4000., 2000.));
        for _ in 0..60 {
            mira.da_un_paso(true, SITIO);
        }
        assert!(!mira.puede_mas(SITIO) && cerca(mira.escala(SITIO), MAS));
        for _ in 0..60 {
            mira.da_un_paso(false, SITIO);
        }
        assert!(mira.se_ve_entera());
    }

    #[test]
    fn los_botones_paran_en_su_tamano_de_verdad() {
        let mut mira = Mira::entera((1500., 700.));
        let pasa = (0..6).any(|_| {
            mira.da_un_paso(true, SITIO);
            mira.escala(SITIO) == 1.
        });
        assert!(pasa);
        mira.da_un_paso(true, SITIO);
        assert!(cerca(mira.escala(SITIO), PASO));
    }

    #[test]
    fn con_dos_clics_va_y_vuelve() {
        let mut grande = Mira::entera((4000., 2000.));
        grande.alterna((500., 300.), SITIO);
        assert!(cerca(grande.escala(SITIO), 1.));
        grande.alterna((500., 300.), SITIO);
        assert!(grande.se_ve_entera());
        let mut chica = Mira::entera((200., 100.));
        chica.alterna((500., 300.), SITIO);
        assert!(cerca(chica.escala(SITIO), 2.));
    }
}
