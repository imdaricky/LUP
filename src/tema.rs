// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los colores y las letras de Lup.
//!
//! De noche, sobre la duna: el blanco de la luna y un solo color, el de la luz que da en la arena. Lo que importa se
//! dice con luz y con peso; el color señala: quien te espera, el cursor, lo que se ha añadido. El rojo, solo si algo
//! ha fallado. El tema blanco es para trabajar de día: liso y sin duna.

use std::borrow::Cow;
use std::rc::Rc;

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeConfig, ThemeMode};
use gpui_kit::*;
use serde_json::json;

use crate::duna::escena::{self, Luces};
use crate::edicion;
use crate::guardado::Tema;
use crate::letra::Letras;

pub const LETRA: &str = "Mona Sans";
pub const FIJA: &str = "Cascadia Mono";

/// La de los titulares: ancha y fina, y en cada edición la suya.
pub fn titular() -> &'static str {
    if edicion::es_mr() { "Hubot Sans" } else { "Mona Sans Display SemiExpanded" }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tintes {
    pub oscuro: bool,
    /// Con qué luz se pinta la duna del fondo. `None`, fondo liso.
    pub duna: Option<Luces>,
    /// El fondo de trabajo.
    pub pano: u32,
    /// La barra lateral y la de arriba.
    pub orillo: u32,
    /// Lo que está por encima: tarjetas, menús.
    pub realce: u32,
    /// Donde se escribe.
    pub hondo: u32,
    pub roce: u32,
    pub pulsado: u32,
    pub hebra: u32,
    pub hebra_fuerte: u32,
    pub lana: u32,
    /// Lo que va relleno de lana, con el ratón encima.
    pub lana_roce: u32,
    pub lana_media: u32,
    pub lana_tenue: u32,
    /// «Te toca a ti»: lo que rellena un botón y su letra.
    pub azul: u32,
    pub azul_vivo: u32,
    pub sobre_azul: u32,
    /// El mismo azul, escrito.
    pub azul_letra: u32,
    pub grana: u32,
    /// Los que piden los programas dentro de un terminal, y nadie más: verde, amarillo, malva y
    /// turquesa.
    pub de_terminal: [u32; 4],
}

pub const NEGRO: Tintes = Tintes {
    oscuro: true,
    duna: Some(escena::NOCHE),
    pano: 0x080C1A,
    orillo: 0x080C1A,
    realce: 0x10162A,
    hondo: 0x0A0F20,
    roce: 0x161D35,
    pulsado: 0x1E2743,
    hebra: 0x222B47,
    hebra_fuerte: 0x46527A,
    lana: 0xF4F6FF,
    lana_roce: 0xD9DEF2,
    lana_media: 0xBCC4DC,
    lana_tenue: 0x929CBB,
    azul: 0xB4C0FF,
    azul_vivo: 0xC6CFFF,
    sobre_azul: 0x0A0F20,
    azul_letra: 0xB4C0FF,
    grana: 0xF47C86,
    de_terminal: [0x7FC99A, 0xE0C27A, 0xC0A5EE, 0x7CC4D8],
};

pub const BLANCO: Tintes = Tintes {
    oscuro: false,
    duna: None,
    pano: 0xFFFFFF,
    orillo: 0xFFFFFF,
    realce: 0xF6F6F6,
    hondo: 0xFFFFFF,
    roce: 0xF2F2F2,
    pulsado: 0xE8E8E8,
    hebra: 0xE4E4E4,
    hebra_fuerte: 0xB4B4B4,
    lana: 0x000000,
    lana_roce: 0x2B2B2B,
    lana_media: 0x444444,
    lana_tenue: 0x626262,
    azul: 0x2B66FF,
    azul_vivo: 0x1F56E6,
    sobre_azul: 0xFFFFFF,
    azul_letra: 0x1A4FD6,
    grana: 0xB3202F,
    de_terminal: [0x1F6B3B, 0x7A5700, 0x6C49AE, 0x1B6A80],
};

/// El de Mr. Lup: negro caliente, letra de hueso y el naranja de un eclipse sobre la arena.
pub const BRASA: Tintes = Tintes {
    oscuro: true,
    duna: Some(escena::BRASA),
    pano: 0x0D0A09,
    orillo: 0x0D0A09,
    realce: 0x1A1411,
    hondo: 0x120E0C,
    roce: 0x211A16,
    pulsado: 0x2C231D,
    hebra: 0x2A211C,
    hebra_fuerte: 0x6B5140,
    lana: 0xF8F2EC,
    lana_roce: 0xE2D9CF,
    lana_media: 0xCFC1B4,
    lana_tenue: 0xA59487,
    azul: 0xFFB684,
    azul_vivo: 0xFFC59C,
    sobre_azul: 0x1A0E06,
    azul_letra: 0xFFB684,
    grana: 0xFF7A70,
    de_terminal: [0x8FD694, 0xE0C27A, 0xC0A5EE, 0x7CC4D8],
};

/// El verde de las pantallas de antes.
pub const FOSFORO: Tintes = Tintes {
    oscuro: true,
    duna: Some(escena::FOSFORO),
    pano: 0x070B08,
    orillo: 0x070B08,
    realce: 0x101711,
    hondo: 0x0B100C,
    roce: 0x162018,
    pulsado: 0x1F2C21,
    hebra: 0x1E2A20,
    hebra_fuerte: 0x4B7324,
    lana: 0xEFF5EA,
    lana_roce: 0xD6DFD0,
    lana_media: 0xB7C4B1,
    lana_tenue: 0x8B9A86,
    azul: 0xA6FF4D,
    azul_vivo: 0xB9FF74,
    sobre_azul: 0x071002,
    azul_letra: 0xA6FF4D,
    ..BRASA
};

/// El azul de Arch Linux.
pub const ARCH: Tintes = Tintes {
    oscuro: true,
    duna: Some(escena::ARCH),
    pano: 0x070B10,
    orillo: 0x070B10,
    realce: 0x0F161E,
    hondo: 0x0A0F15,
    roce: 0x151F29,
    pulsado: 0x1D2A37,
    hebra: 0x1B2733,
    hebra_fuerte: 0x235A82,
    lana: 0xECF4FA,
    lana_roce: 0xD3DEE7,
    lana_media: 0xB2C2CF,
    lana_tenue: 0x8698A6,
    azul: 0x4DB5FF,
    azul_vivo: 0x74C6FF,
    sobre_azul: 0x00101C,
    azul_letra: 0x4DB5FF,
    ..BRASA
};

impl Global for Tintes {}

impl Tintes {
    pub fn de(tema: Tema, sistema_oscuro: bool) -> Self {
        match tema {
            Tema::Negro => NEGRO,
            Tema::Blanco => BLANCO,
            Tema::Sistema if sistema_oscuro => NEGRO,
            Tema::Sistema => BLANCO,
            Tema::Fosforo => FOSFORO,
            Tema::Brasa => BRASA,
            Tema::Arch => ARCH,
        }
    }
}

macro_rules! tintes {
    ($($nombre:ident),*) => {
        /// Atajo para pintar: `cx.t().lana()`.
        #[allow(dead_code)]
        impl Tintes {
            $(pub fn $nombre(&self) -> Hsla {
                rgb(self.$nombre).into()
            })*
        }
    };
}
tintes!(
    pano, orillo, realce, hondo, roce, pulsado, hebra, hebra_fuerte, lana, lana_media, lana_tenue,
    azul, azul_vivo, sobre_azul, azul_letra, grana
);

/// Lo redonda que es una esquina. En Mr. Lup casi no lo son.
pub fn esquina(redonda: f32) -> Pixels {
    px(if edicion::es_mr() { redonda.min(3.) } else { redonda })
}

impl Tintes {
    /// El fondo de algo grande: con la duna detrás, deja ver un poco.
    pub fn fondo(&self, tapa: f32) -> Hsla {
        if self.duna.is_some() { self.pano().opacity(tapa) } else { self.pano() }
    }

    /// Donde va el código y lo que dicen los programas: se separa de lo hablado sin dibujarle una caja.
    pub fn hundido(&self) -> Hsla {
        if self.oscuro { self.hebra_fuerte().opacity(0.14) } else { self.realce() }
    }

    /// Lo que va encima de la duna sin taparla. En el tema liso, el fondo de siempre.
    pub fn nada(&self) -> Hsla {
        if self.duna.is_some() { transparent_black() } else { self.pano() }
    }
}

pub trait ConTintes {
    fn t(&self) -> Tintes;
}

impl ConTintes for App {
    fn t(&self) -> Tintes {
        *self.global::<Tintes>()
    }
}

pub fn letras(cx: &App) {
    let archivos: Vec<Cow<'static, [u8]>> = [
        include_bytes!("../recursos/letras/MonaSans-Regular.ttf").as_slice(),
        include_bytes!("../recursos/letras/MonaSans-Medium.ttf"),
        include_bytes!("../recursos/letras/MonaSans-SemiBold.ttf"),
        include_bytes!("../recursos/letras/MonaSansDisplaySemiExpanded-Light.ttf"),
        include_bytes!("../recursos/letras/MonaSansDisplaySemiExpanded-Regular.ttf"),
        include_bytes!("../recursos/letras/MonaSansDisplaySemiExpanded-Medium.ttf"),
        include_bytes!("../recursos/letras/HubotSansExpanded-Light.ttf"),
        include_bytes!("../recursos/letras/HubotSansExpanded-Regular.ttf"),
        include_bytes!("../recursos/letras/HubotSansExpanded-Medium.ttf"),
        include_bytes!("../recursos/letras/CascadiaMono-normal-400.ttf"),
        include_bytes!("../recursos/letras/CascadiaMono-normal-600.ttf"),
        include_bytes!("../recursos/letras/CascadiaMono-normal-700.ttf"),
        include_bytes!("../recursos/letras/CascadiaMono-italic-400.ttf"),
    ]
    .into_iter()
    .map(Cow::Borrowed)
    .collect();
    if let Err(error) = cx.text_system().add_fonts(archivos) {
        eprintln!("No se han podido cargar las letras: {error}");
    }
}

/// Pone los tintes en toda la app: en lo nuestro y en las piezas del kit.
pub fn pon(tintes: Tintes, letras: Letras, cx: &mut App) {
    cx.set_global(tintes);
    let modo = if tintes.oscuro { ThemeMode::Dark } else { ThemeMode::Light };
    match serde_json::from_value::<ThemeConfig>(configuracion(&tintes, letras)) {
        Ok(configuracion) => {
            let configuracion = Rc::new(configuracion);
            Theme::update(cx, |tema| {
                if tintes.oscuro {
                    tema.dark_theme = configuracion.clone();
                } else {
                    tema.light_theme = configuracion.clone();
                }
            });
            Theme::change(modo, None, cx);
        }
        Err(error) => eprintln!("El tema no se entiende: {error}"),
    }
    cx.refresh_windows();
}

/// La del código: los cambios, las órdenes y lo que contestan. Se elige aparte de la de leer.
pub fn letra_de_codigo(cx: &App) -> Pixels {
    cx.theme().mono_font_size
}

/// Lo que ocupa de alto cada una de sus líneas.
pub fn alto_de_codigo(cx: &App) -> Pixels {
    px((f32::from(letra_de_codigo(cx)) * 1.5).ceil())
}

pub fn de_codigo<T: Styled>(caja: T, cx: &App) -> T {
    caja.font_family(FIJA).text_size(letra_de_codigo(cx)).line_height(alto_de_codigo(cx))
}

fn hex(color: u32) -> String {
    format!("#{color:06X}")
}

/// El mismo color, dejando ver lo de detrás.
fn velo(color: u32, opacidad: u8) -> String {
    format!("#{color:06X}{opacidad:02X}")
}

fn configuracion(t: &Tintes, letras: Letras) -> serde_json::Value {
    let codigo = |color: u32| json!({"color": hex(color)});
    json!({
        "name": if t.oscuro { "Negro" } else { "Blanco" },
        "mode": if t.oscuro { "dark" } else { "light" },
        "font.size": letras.texto,
        "font.family": LETRA,
        "mono_font.family": FIJA,
        "mono_font.size": letras.codigo,
        "radius": f32::from(esquina(7.)) as u32,
        "radius.lg": f32::from(esquina(11.)) as u32,
        "shadow": false,
        "colors": {
            "background": hex(t.pano),
            "foreground": hex(t.lana),
            "border": hex(t.hebra),
            "input.border": if t.duna.is_some() { velo(t.lana_tenue, 0x3A) } else { hex(t.hebra) },
            "ring": hex(t.lana_media),
            "caret": hex(t.azul_letra),
            "selection.background": velo(t.azul_letra, 0x55),
            "accent.background": hex(t.pulsado),
            "accent.foreground": hex(t.lana),
            "muted.background": hex(t.realce),
            "muted.foreground": hex(t.lana_tenue),
            "primary.background": hex(t.lana),
            "primary.hover.background": hex(t.lana_roce),
            "primary.active.background": hex(t.lana_media),
            "primary.foreground": hex(t.pano),
            "secondary.background": hex(t.realce),
            "secondary.hover.background": hex(t.roce),
            "secondary.active.background": hex(t.pulsado),
            "secondary.foreground": hex(t.lana),
            "popover.background": hex(t.realce),
            "popover.foreground": hex(t.lana),
            "sidebar.background": hex(t.orillo),
            "sidebar.foreground": hex(t.lana),
            "sidebar.border": hex(t.hebra),
            "sidebar.accent.background": hex(t.roce),
            "sidebar.accent.foreground": hex(t.lana),
            "title_bar.background": velo(t.orillo, if t.duna.is_some() { 0 } else { 0xFF }),
            "title_bar.border": velo(t.orillo, if t.duna.is_some() { 0 } else { 0xFF }),
            "list.background": hex(t.pano),
            "list.hover.background": hex(t.roce),
            "list.active.background": hex(t.pulsado),
            "list.active.border": hex(t.pulsado),
            "link": hex(t.azul_letra),
            "link.hover": hex(t.azul_letra),
            "link.active": hex(t.azul_letra),
            "danger.background": hex(t.grana),
            "danger.hover.background": hex(t.grana),
            "danger.active.background": hex(t.grana),
            "danger.foreground": hex(t.orillo),
            "success.background": hex(t.lana),
            "success.foreground": hex(t.orillo),
            "warning.background": hex(t.lana),
            "warning.foreground": hex(t.pano),
            "info.background": hex(t.azul_letra),
            "info.foreground": hex(t.pano),
            "button.info.background": hex(t.azul),
            "button.info.hover.background": hex(t.azul_vivo),
            "button.info.active.background": hex(t.azul_vivo),
            "button.info.foreground": hex(t.sobre_azul),
            "scrollbar.background": velo(t.pano, 0),
            "scrollbar.thumb.background": velo(t.lana_tenue, 0x55),
            "scrollbar.thumb.hover.background": velo(t.lana_tenue, 0x99),
            "skeleton.background": hex(t.roce),
            "drag.border": hex(t.lana_media),
            "drop_target.background": velo(t.lana, 0x18),
            "overlay": velo(0x0B100E, if t.oscuro { 0x99 } else { 0x55 }),
            "tab_bar.background": hex(t.orillo),
            "window.border": hex(t.hebra),
            "base.red": hex(t.grana),
            "base.green": hex(t.de_terminal[0]),
            "base.blue": hex(t.azul_letra),
            "base.yellow": hex(t.de_terminal[1]),
            "base.magenta": hex(t.de_terminal[2]),
            "base.cyan": hex(t.de_terminal[3]),
        },
        "highlight": {
            "editor.background": hex(t.pano),
            "editor.foreground": hex(t.lana),
            // Como `roce`, pero deja ver lo de debajo: la línea del cursor puede estar encendida.
            "editor.active_line.background": velo(t.lana, if t.oscuro { 0x18 } else { 0x0D }),
            "editor.line_number": hex(t.lana_tenue),
            "editor.active_line_number": hex(t.lana),
            "editor.invisible": velo(t.lana_tenue, 0x55),
            "error": hex(t.grana), "warning": hex(t.lana_media), "info": hex(t.azul_letra),
            "hint": hex(t.azul_letra), "success": hex(t.lana), "created": hex(t.azul_letra),
            "deleted": hex(t.grana), "modified": hex(t.lana_media),
            "syntax": {
                "attribute": codigo(t.lana_media),
                "boolean": codigo(t.azul_letra),
                "comment": {"color": hex(t.lana_tenue), "font_style": "italic"},
                "comment.doc": {"color": hex(t.lana_tenue), "font_style": "italic"},
                "constant": codigo(t.azul_letra),
                "constructor": codigo(t.lana),
                "function": {"color": hex(t.lana), "font_weight": 600},
                "keyword": codigo(t.azul_letra),
                "link_text": codigo(t.azul_letra),
                "link_uri": codigo(t.azul_letra),
                "number": codigo(t.azul_letra),
                "property": codigo(t.lana),
                "string": codigo(t.lana_media),
                "string.escape": codigo(t.azul_letra),
                "string.regex": codigo(t.azul_letra),
                "string.special": codigo(t.azul_letra),
                "tag": codigo(t.azul_letra),
                "text.literal": codigo(t.lana_media),
                "title": {"color": hex(t.lana), "font_weight": 600},
                "type": codigo(t.lana),
                "variable.special": codigo(t.azul_letra),
            },
        },
    })
}

#[cfg(test)]
mod pruebas {
    use super::{ARCH, BLANCO, BRASA, FOSFORO, Letras, NEGRO, ThemeConfig, Tintes, configuracion};

    const TODOS: [(&str, Tintes); 5] =
        [("Negro", NEGRO), ("Blanco", BLANCO), ("Fósforo", FOSFORO), ("Brasa", BRASA), ("Arch", ARCH)];

    fn luz(color: u32) -> f64 {
        let canal = |c: u32| {
            let c = f64::from(c & 0xFF) / 255.;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * canal(color >> 16) + 0.7152 * canal(color >> 8) + 0.0722 * canal(color)
    }

    fn contraste(a: u32, b: u32) -> f64 {
        let (a, b) = (luz(a).max(luz(b)), luz(a).min(luz(b)));
        (a + 0.05) / (b + 0.05)
    }

    #[test]
    fn todo_lo_que_se_lee_se_lee_bien() {
        for (tema, t) in TODOS {
            let fondos = [
                ("paño", t.pano), ("orillo", t.orillo), ("realce", t.realce), ("hondo", t.hondo),
                ("roce", t.roce),
            ];
            let mut letras = vec![
                ("lana", t.lana), ("media", t.lana_media), ("tenue", t.lana_tenue),
                ("azul", t.azul_letra), ("grana", t.grana),
            ];
            letras.extend(t.de_terminal.iter().map(|h| ("de terminal", *h)));
            for (fondo, f) in fondos {
                for (letra, l) in &letras {
                    let c = contraste(*l, f);
                    assert!(c >= 4.5, "{tema}: {letra} {l:06X} sobre {fondo}: {c:.2}");
                }
            }
            for (letra, l) in [("lana", t.lana), ("media", t.lana_media)] {
                let c = contraste(l, t.pulsado);
                assert!(c >= 4.5, "{tema}: {letra} sobre lo elegido: {c:.2}");
            }
            for boton in [t.azul, t.azul_vivo] {
                assert!(contraste(t.sobre_azul, boton) >= 4.5, "{tema}: la letra del botón");
            }
        }
    }

    #[test]
    fn el_kit_entiende_todos_los_temas() {
        for (_, t) in TODOS {
            serde_json::from_value::<ThemeConfig>(configuracion(&t, Letras::de_serie())).unwrap();
        }
    }
}
