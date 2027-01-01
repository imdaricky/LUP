// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! El terminal se apunta solo: cada orden con lo que ha contestado, para los apuntes de Mr. Lup. Se lee de la pantalla,
//! como lo leería una persona: vale igual para el PowerShell de Windows que para el Linux en el que se ha entrado.

use std::time::Duration;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point as Sitio};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Term, TermMode};
use gpui_kit::*;

use super::Terminal;
use crate::clase::Clase;
use crate::clase::apuntes::{Apunte, Apuntes};
use crate::clase::explica::sin_lo_de_delante;
use crate::edicion;

/// Lo que se espera a que se calle antes de mirar si ha acabado.
const CALMA: Duration = Duration::from_millis(200);

/// La línea en la que se escribe una orden.
#[derive(Debug, Clone, PartialEq)]
struct Renglon {
    /// Lo que pone la consola delante: «ana@kali:~$ ».
    delante: String,
    /// Contando desde la primera que se guarda: no cambia aunque la pantalla corra.
    fila: i64,
}

#[derive(Default)]
pub(super) struct Apuntador {
    escribe: Option<Renglon>,
    /// La orden que se ha mandado y aún no ha acabado.
    espera: Option<Renglon>,
    mirando: bool,
}

impl Terminal {
    /// Antes de que le llegue lo que se acaba de teclear. Nunca se apunta lo tecleado, solo lo que se ve: una
    /// contraseña, que no se ve, no puede llegar hasta aquí.
    pub(super) fn mira_lo_que_se_escribe(&mut self, bruto: &[u8], cx: &mut Context<Self>) {
        if !edicion::es_mr() || !Clase::puesta(cx).apunta() {
            self.apunta = Apuntador::default();
            return;
        }
        let manda = bruto.contains(&b'\r');
        if self.apunta.escribe.is_none() {
            self.mira_si_ha_acabado(cx);
            if bruto == b"\r" {
                return;
            }
            self.apunta.escribe = renglon(&self.term.lock());
        }
        if manda && let Some(mandado) = self.apunta.escribe.take() {
            self.apunta.espera = Some(mandado);
        }
    }

    /// Ha salido algo: cuando se calle se mira si ya ha acabado.
    pub(super) fn ha_salido_algo(&mut self, cx: &mut Context<Self>) {
        if self.apunta.espera.is_none() || std::mem::replace(&mut self.apunta.mirando, true) {
            return;
        }
        cx.spawn(async move |este, cx| {
            cx.background_executor().timer(CALMA).await;
            este.update(cx, |este, cx| {
                este.apunta.mirando = false;
                este.mira_si_ha_acabado(cx);
            })
            .ok();
        })
        .detach();
    }

    fn mira_si_ha_acabado(&mut self, cx: &mut Context<Self>) {
        let Some(espera) = &self.apunta.espera else { return };
        let Some(hechas) = hechas(&self.term.lock(), espera) else { return };
        let en = en_donde(&espera.delante);
        self.apunta.espera = None;
        for (orden, sale) in hechas {
            Apuntes::apunta(Apunte { en: en.clone(), orden, sale, ..Apunte::default() }, cx);
        }
    }
}

/// La línea del cursor, si es de las que esperan una orden.
fn renglon<T>(term: &Term<T>) -> Option<Renglon> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return None;
    }
    let cursor = term.grid().cursor.point;
    let primera = primera_de(term, cursor.line);
    let delante = texto(term, primera, cursor.line, Some(cursor.column));
    espera_orden(&delante).then(|| Renglon { delante, fila: i64::from(primera.0) + term.history_size() as i64 })
}

/// Las órdenes desde esa línea y lo que ha contestado cada una. `None` si aún no ha acabado, y vacío si ya no se ve.
fn hechas<T>(term: &Term<T>, desde: &Renglon) -> Option<Vec<(String, String)>> {
    let ahora = renglon(term)?;
    let historia = term.history_size() as i64;
    let mut empieza = (desde.fila - historia).max(-historia) as i32;
    let acaba = (ahora.fila - historia) as i32;
    // Con la memoria de la pantalla llena, las de arriba se van cayendo y la cuenta ya no vale.
    let se_caen = historia as usize >= super::MEMORIA;
    if se_caen {
        let suya = |linea: &i32| texto(term, Line(*linea), ultima_de(term, Line(*linea)), None).starts_with(&desde.delante);
        empieza = (-(historia as i32)..acaba).rev().find(suya)?;
    }
    if empieza >= acaba {
        // Sigue en la suya, o han limpiado la pantalla.
        return (ahora.fila < desde.fila).then(Vec::new);
    }
    let mut hechas: Vec<(String, Vec<String>)> = vec![];
    let mut linea = Line(empieza);
    while linea.0 < acaba {
        let ultima = ultima_de(term, linea);
        let dice = texto(term, linea, ultima, None);
        linea = ultima + 1;
        let con_lo_suyo = dice.strip_prefix(&desde.delante).map(str::trim).filter(|orden| !orden.is_empty());
        // Lo que se pega de golpe son varias, y con `cd` cambia lo que va delante.
        let orden = con_lo_suyo.or_else(|| if hechas.is_empty() { None } else { sin_lo_de_delante(&dice) });
        match (orden, hechas.last_mut()) {
            (Some(orden), _) => hechas.push((orden.to_string(), vec![])),
            (None, Some((_, sale))) => sale.push(dice),
            // Han cambiado el ancho, o limpiado la pantalla: ahí ya no hay una orden.
            (None, None) => return Some(vec![]),
        }
    }
    Some(hechas.into_iter().map(|(orden, sale)| (orden, sin_la_siguiente(sale))).collect())
}

/// Lo que ha salido, sin la primera mitad de una consola de dos líneas, como la de Kali.
fn sin_la_siguiente(mut sale: Vec<String>) -> String {
    while sale.last().is_some_and(|linea| linea.trim().is_empty() || linea.starts_with("┌──") || linea.starts_with("╭─")) {
        sale.pop();
    }
    sale.join("\n")
}

/// Si lo que hay hasta el cursor es lo que pone una consola cuando espera una orden.
fn espera_orden(hasta_el_cursor: &str) -> bool {
    let dicho = hasta_el_cursor.trim_end();
    // Python también acaba en «>», pero lo que se le escribe no son órdenes.
    if dicho.ends_with(">>>") || dicho.chars().count() > 200 {
        return false;
    }
    let mut del_final = dicho.chars().rev();
    match del_final.next() {
        // «50%» es cuánto lleva una descarga.
        Some('%') => del_final.next().is_some_and(|antes| !antes.is_ascii_digit()),
        Some('$' | '#' | '>' | '❯' | '➜' | 'λ' | '»' | '✗' | '\u{e0a0}'..='\u{e0d4}') => true,
        _ => dicho.starts_with('➜'),
    }
}

/// En qué máquina, si se lee en lo que va delante.
fn en_donde(delante: &str) -> String {
    let dicho = delante.trim();
    if dicho.starts_with("PS ") {
        return "Windows".into();
    }
    let quien = dicho.trim_start_matches(['[', '(', '┌', '─']);
    let fin = quien.find([':', ' ', '$', '#', '%', ')', ']']).unwrap_or(quien.len());
    if quien[..fin].contains('@') { quien[..fin].to_string() } else { String::new() }
}

/// Una línea larga sigue en la de abajo: de dónde a dónde va la que pasa por ahí.
fn primera_de<T>(term: &Term<T>, mut linea: Line) -> Line {
    while linea > term.topmost_line() && sigue(term, linea - 1) {
        linea -= 1;
    }
    linea
}

fn ultima_de<T>(term: &Term<T>, mut linea: Line) -> Line {
    while linea < term.bottommost_line() && sigue(term, linea) {
        linea += 1;
    }
    linea
}

fn sigue<T>(term: &Term<T>, linea: Line) -> bool {
    term.grid()[Sitio::new(linea, term.last_column())].flags.contains(Flags::WRAPLINE)
}

fn texto<T>(term: &Term<T>, desde: Line, hasta: Line, tope: Option<Column>) -> String {
    let mut dicho = String::new();
    for linea in desde.0..=hasta.0 {
        let fin = tope.filter(|_| linea == hasta.0).map_or(term.columns(), |columna| columna.0);
        for columna in 0..fin {
            let casilla = &term.grid()[Sitio::new(Line(linea), Column(columna))];
            if !casilla.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                dicho.push(casilla.c);
            }
        }
    }
    // Hasta el cursor cuentan los espacios: son los de delante de la orden.
    if tope.is_some() { dicho } else { dicho.trim_end().to_string() }
}

#[cfg(test)]
mod pruebas {
    use super::{Renglon, en_donde, espera_orden, hechas, renglon};
    use crate::terminal::{Config, Medida, Term};
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    struct Pantalla {
        term: Term<VoidListener>,
        lee: Processor<StdSyncHandler>,
    }

    impl Pantalla {
        fn nueva(columnas: usize) -> Self {
            let medida = Medida { filas: 8, columnas };
            let con = Config { scrolling_history: super::super::MEMORIA, ..Default::default() };
            Self { term: Term::new(con, &medida, VoidListener), lee: Processor::new() }
        }

        fn sale(&mut self, texto: &str) -> &mut Self {
            self.lee.advance(&mut self.term, texto.replace('\n', "\r\n").as_bytes());
            self
        }

        fn renglon(&self) -> Option<Renglon> {
            renglon(&self.term)
        }

        fn hechas(&self, desde: &Renglon) -> Option<Vec<(String, String)>> {
            hechas(&self.term, desde)
        }
    }

    fn una(orden: &str, sale: &str) -> Option<Vec<(String, String)>> {
        Some(vec![(orden.into(), sale.into())])
    }

    #[test]
    fn se_apunta_la_orden_y_lo_que_contesta() {
        let mut pantalla = Pantalla::nueva(40);
        let va = pantalla.sale("Bienvenida\nana@kali:~$ ").renglon().unwrap();
        pantalla.sale("ls -l\n");
        assert_eq!(pantalla.hechas(&va), None, "aún no ha acabado");
        pantalla.sale("total 4\n-rw-r--r-- nota\n");
        assert_eq!(pantalla.hechas(&va), None);
        pantalla.sale("ana@kali:~$ ");
        assert_eq!(pantalla.hechas(&va), una("ls -l", "total 4\n-rw-r--r-- nota"));
    }

    #[test]
    fn vale_aunque_la_pantalla_corra_y_la_linea_se_doble() {
        let mut pantalla = Pantalla::nueva(20);
        let va = pantalla.sale("PS C:\\casa> ").renglon().unwrap();
        pantalla.sale("Get-ChildItem C:\\casa\\clase\n");
        let larga = (1..30).map(|numero| format!("cosa {numero}")).collect::<Vec<_>>().join("\n");
        pantalla.sale(&format!("{larga}\nPS C:\\casa> "));
        assert_eq!(pantalla.hechas(&va), una("Get-ChildItem C:\\casa\\clase", &larga));
    }

    #[test]
    fn en_kali_la_consola_ocupa_dos_lineas() {
        let mut pantalla = Pantalla::nueva(40);
        let va = pantalla.sale("┌──(ana㉿kali)-[~]\n└─$ ").renglon().unwrap();
        pantalla.sale("id\nuid=1000(ana)\n\n┌──(ana㉿kali)-[~]\n└─$ ");
        assert_eq!(pantalla.hechas(&va), una("id", "uid=1000(ana)"));
    }

    #[test]
    fn varias_pegadas_de_golpe_son_varias() {
        let mut pantalla = Pantalla::nueva(40);
        let va = pantalla.sale("ana@kali:~$ ").renglon().unwrap();
        pantalla.sale("cd /tmp\nana@kali:/tmp$ pwd\n/tmp\nana@kali:/tmp$ ");
        assert_eq!(pantalla.hechas(&va), Some(vec![("cd /tmp".into(), String::new()), ("pwd".into(), "/tmp".into())]));
    }

    /// La contraseña no se ve al escribirla, así que no está en ninguna parte de la que se pueda leer.
    #[test]
    fn lo_que_no_se_ve_no_se_apunta() {
        let mut pantalla = Pantalla::nueva(60);
        let va = pantalla.sale("ana@kali:~$ ").renglon().unwrap();
        pantalla.sale("sudo id\n[sudo] password for ana: ");
        assert_eq!((pantalla.renglon(), pantalla.hechas(&va)), (None, None));
        pantalla.sale("\nuid=0(root)\nana@kali:~$ ");
        assert_eq!(pantalla.hechas(&va), una("sudo id", "[sudo] password for ana:\nuid=0(root)"));
    }

    #[test]
    fn al_limpiar_la_pantalla_o_en_un_programa_entero_no_se_inventa_nada() {
        let mut pantalla = Pantalla::nueva(40);
        pantalla.sale("ana@kali:~$ ls\nnota\n");
        let va = pantalla.sale("ana@kali:~$ ").renglon().unwrap();
        pantalla.sale("clear\n\x1b[H\x1b[2J\x1b[3Jana@kali:~$ ");
        assert_eq!(pantalla.hechas(&va), Some(vec![]));
        pantalla.sale("\x1b[?1049h~$ ");
        assert_eq!(pantalla.renglon(), None, "en less no se escriben órdenes");
    }

    #[test]
    fn con_la_memoria_llena_se_sigue_apuntando() {
        let mut pantalla = Pantalla::nueva(20);
        pantalla.sale(&"algo\n".repeat(super::super::MEMORIA + 50));
        let va = pantalla.sale("ana@kali:~$ ").renglon().unwrap();
        pantalla.sale("id\nuno\ndos\nana@kali:~$ ");
        assert_eq!(pantalla.hechas(&va), una("id", "uno\ndos"));
    }

    #[test]
    fn se_sabe_cuando_espera_una_orden() {
        for si in ["ana@kali:~$ ", "root@1f2e:/# ", "PS C:\\casa> ", "└─$ ", "❯ ", "➜  clase ", "kali% ", "$ "] {
            assert!(espera_orden(si), "{si}");
        }
        for no in ["", "Password: ", "[sudo] password for ana: ", ">>> ", "Descargando 50%", "¿Seguro? [S/n] ", "total 4"] {
            assert!(!espera_orden(no), "{no}");
        }
        assert_eq!(en_donde("ana@kali:~$ "), "ana@kali");
        assert_eq!(en_donde("[root@casa ~]# "), "root@casa");
        assert_eq!((en_donde("PS C:\\casa> "), en_donde("└─$ ")), ("Windows".into(), String::new()));
    }
}
