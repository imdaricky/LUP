// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo marcado, sin pantalla: dónde empieza, dónde acaba y qué texto sale al copiarlo.

use std::ops::Range;

/// Un texto de una vista: en qué pieza está (un mensaje, un paso) y cuál de los suyos es.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sitio {
    pub pieza: usize,
    pub trozo: usize,
}

/// Una letra de una vista.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Punto {
    pub sitio: Sitio,
    pub byte: usize,
}

/// Desde el primer texto hasta el último, sea cual sea.
pub const TODO: Range<Punto> = Punto { sitio: Sitio { pieza: 0, trozo: 0 }, byte: 0 }
    ..Punto { sitio: Sitio { pieza: usize::MAX, trozo: usize::MAX }, byte: usize::MAX };

/// De qué se va marcando: de letra en letra o, tras un doble o un triple clic, de más en más.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Letra,
    Palabra,
    Linea,
}

impl Modo {
    pub fn con_clics(cuantos: usize) -> Self {
        match cuantos {
            0 | 1 => Modo::Letra,
            2 => Modo::Palabra,
            _ => Modo::Linea,
        }
    }
}

/// La parte marcada de un texto de tantos bytes, si tiene alguna.
pub fn parte(tramo: &Range<Punto>, sitio: Sitio, largo: usize) -> Option<Range<usize>> {
    if sitio < tramo.start.sitio || sitio > tramo.end.sitio {
        return None;
    }
    let desde = if sitio == tramo.start.sitio { tramo.start.byte } else { 0 };
    let hasta = if sitio == tramo.end.sitio { tramo.end.byte.min(largo) } else { largo };
    (desde < hasta).then_some(desde..hasta)
}

/// Lo que se marca de golpe alrededor de una letra.
pub fn alrededor(texto: &str, byte: usize, modo: Modo) -> Range<usize> {
    let byte = texto.floor_char_boundary(byte);
    match modo {
        Modo::Letra => byte..byte,
        Modo::Linea => {
            let desde = texto[..byte].rfind('\n').map_or(0, |salto| salto + 1);
            let hasta = texto[byte..].find('\n').map_or(texto.len(), |salto| byte + salto);
            desde..hasta
        }
        Modo::Palabra => {
            let clase = |letra: char| (letra.is_alphanumeric() || letra == '_', letra.is_whitespace() && letra != '\n');
            // Al final de una línea no hay letra delante: cuenta la de detrás.
            let toca = texto[byte..].chars().next().filter(|letra| *letra != '\n');
            let Some(toca) = toca.or_else(|| texto[..byte].chars().next_back()).filter(|letra| *letra != '\n') else {
                return byte..byte;
            };
            let suelta = clase(toca) == (false, false);
            let igual = |letra: &char| clase(*letra) == clase(toca) && (!suelta || *letra == toca);
            let detras: usize = texto[..byte].chars().rev().take_while(igual).map(char::len_utf8).sum();
            let delante: usize = texto[byte..].chars().take_while(igual).map(char::len_utf8).sum();
            byte - detras..byte + delante
        }
    }
}

/// Lo mismo, cuando las primeras `quita` piezas se han cambiado por otras `pone`. Si empezaba en una de las que ya no
/// están, no queda nada.
pub fn corrido(tramo: &Range<Punto>, quita: usize, pone: usize) -> Option<Range<Punto>> {
    if *tramo == TODO {
        return Some(TODO);
    }
    let corre = |punto: Punto| {
        let pieza = match punto.sitio.pieza {
            usize::MAX => usize::MAX,
            pieza => pieza.checked_sub(quita)? + pone,
        };
        Some(Punto { sitio: Sitio { pieza, ..punto.sitio }, ..punto })
    };
    Some(corre(tramo.start)?..corre(tramo.end)?)
}

/// Una línea en blanco entre piezas, y dentro de una misma pieza cada texto en su línea.
pub fn junta(trozos: impl IntoIterator<Item = (usize, String)>) -> String {
    let mut todo = String::new();
    let mut antes = None;
    for (pieza, texto) in trozos {
        let texto = texto.trim_end_matches('\n');
        if texto.trim().is_empty() {
            continue;
        }
        if let Some(antes) = antes.replace(pieza) {
            todo.push_str(if antes == pieza { "\n" } else { "\n\n" });
        }
        todo.push_str(texto);
    }
    todo
}

const TABULADOR: &str = "    ";

/// El tabulador no tiene dibujo: se enseña como cuatro espacios, pero se copia como es. Y las marcas que ponen los
/// programas en un terminal Windows las pinta como dibujos de colores: salen las suyas de letra, que ocupan lo mismo.
pub fn a_la_vista(texto: &str) -> String {
    let marca = |letra| match letra {
        '✔' => '✓',
        '✖' => '✗',
        'ℹ' => '›',
        otra => otra,
    };
    texto.replace('\t', TABULADOR).chars().map(marca).collect()
}

/// En qué byte se ve lo que está escrito en ese otro.
pub fn se_ve_en(texto: &str, byte: usize) -> usize {
    byte + texto[..byte].matches('\t').count() * (TABULADOR.len() - 1)
}

/// En qué byte está escrito lo que se ve en ese otro.
pub fn escrito_en(texto: &str, visto: usize) -> usize {
    let mut va = 0;
    for (byte, letra) in texto.char_indices() {
        va += if letra == '\t' { TABULADOR.len() } else { letra.len_utf8() };
        if va > visto {
            return byte;
        }
    }
    texto.len()
}

/// Un cambio en lo que se ve para que al copiarlo diga lo mismo: qué se quita y qué se pone.
pub type Arreglo = (Range<usize>, String);

/// Lo que la pantalla enseña con dibujos y no con letras: el hueco entre párrafos, la marca de cada cosa de una
/// lista y la separación entre las casillas de una tabla. `visto` dice dónde se ve un trozo de lo escrito, si se ve.
pub fn arreglos(escrito: &str, se_ve: &str, visto: impl Fn(Range<usize>) -> Option<Range<usize>>) -> Vec<Arreglo> {
    let mut arreglos = vec![];
    let (mut hueco, mut inicio) = (false, 0);
    for linea in escrito.split_inclusive('\n') {
        let empieza = inicio;
        inicio += linea.len();
        let (dicho, sangria) = (linea.trim_end(), linea.len() - linea.trim_start().len());
        if dicho.is_empty() {
            hueco = true;
            continue;
        }
        let Some(donde) = visto(empieza..empieza + dicho.len()) else { continue };
        let antes = &se_ve[..donde.start];
        if antes.is_empty() || antes.ends_with('\n') {
            let aparte = hueco && !antes.is_empty() && !antes.ends_with("\n\n");
            let marca = sangria + marca_de_lista(&dicho[sangria..]);
            let marca = if marca > sangria && visto(empieza + sangria..empieza + marca).is_none() { marca } else { 0 };
            if aparte || marca > 0 {
                let salto = if aparte { "\n" } else { "" };
                arreglos.push((donde.start..donde.start, format!("{salto}{}", &dicho[..marca])));
            }
        }
        hueco = false;
        if dicho[sangria..].starts_with('|') && visto(empieza + sangria..empieza + sangria + 1).is_none() {
            arreglos.extend(entre_casillas(&dicho[sangria..], empieza + sangria, se_ve, &visto));
        }
    }
    arreglos
}

/// Las casillas de una fila se ven seguidas, con un espacio: con tabuladores se pega bien en una hoja de cálculo.
fn entre_casillas(
    fila: &str,
    inicio: usize,
    se_ve: &str,
    visto: &impl Fn(Range<usize>) -> Option<Range<usize>>,
) -> Vec<Arreglo> {
    let mut arreglos = vec![];
    let (mut va, mut cuantas) = (inicio, 0);
    for casilla in fila.split('|') {
        let empieza = va;
        va += casilla.len() + 1;
        let sitio = visto(empieza..empieza + casilla.len()).filter(|_| !casilla.trim().is_empty());
        if let Some(sitio) = sitio {
            let antes = sitio.start.saturating_sub(cuantas);
            if antes < sitio.start && se_ve[antes..sitio.start].bytes().all(|letra| letra == b' ') {
                arreglos.push((antes..sitio.start, "\t".repeat(cuantas)));
            }
            cuantas = 0;
        }
        // Lo de delante de la primera raya no es una casilla.
        cuantas += usize::from(empieza > inicio);
    }
    arreglos
}

/// Cuánto ocupa la marca con la que empieza una cosa de una lista: «- », «12. », «- [x] ».
fn marca_de_lista(linea: &str) -> usize {
    let cifras = linea.bytes().take_while(u8::is_ascii_digit).count();
    let signo = match linea.as_bytes().get(cifras) {
        Some(b'-' | b'*' | b'+') if cifras == 0 => 1,
        Some(b'.' | b')') if cifras > 0 => cifras + 1,
        _ => return 0,
    };
    let resto = linea[signo..].trim_start_matches(' ');
    let marca = linea.len() - resto.len();
    match (marca > signo, resto.get(..4)) {
        (false, _) => 0,
        (true, Some("[ ] " | "[x] " | "[X] ")) => marca + 4,
        (true, _) => marca,
    }
}

/// Lo marcado de un texto con formato, ya con sus arreglos.
pub fn saca(se_ve: &str, parte: Range<usize>, arreglos: &[Arreglo]) -> String {
    let varias_lineas = se_ve[parte.clone()].trim_end().contains('\n');
    let mut sale = String::new();
    let mut va = parte.start;
    for (donde, pone) in arreglos {
        // Quien marca solo un renglón de una lista quiere lo que dice, no su marca.
        let al_principio = donde.start == parte.start;
        if donde.start < va || donde.end > parte.end || donde.start == parte.end || (al_principio && !varias_lineas) {
            continue;
        }
        sale.push_str(&se_ve[va..donde.start]);
        sale.push_str(if al_principio { pone.trim_start_matches('\n') } else { pone });
        va = donde.end;
    }
    sale.push_str(&se_ve[va..parte.end]);
    sale
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn punto(pieza: usize, trozo: usize, byte: usize) -> Punto {
        Punto { sitio: Sitio { pieza, trozo }, byte }
    }

    #[test]
    fn de_un_mensaje_a_otro_se_marca_todo_lo_de_en_medio() {
        let tramo = punto(1, 0, 5)..punto(3, 1, 4);
        let de = |pieza, trozo, largo| parte(&tramo, Sitio { pieza, trozo }, largo);
        assert_eq!(de(0, 0, 10), None);
        assert_eq!(de(1, 0, 10), Some(5..10));
        assert_eq!(de(1, 1, 10), Some(0..10));
        assert_eq!(de(2, 0, 10), Some(0..10));
        assert_eq!(de(3, 1, 10), Some(0..4));
        assert_eq!(de(3, 1, 2), Some(0..2));
        assert_eq!(de(3, 2, 10), None);
        // Un clic sin arrastrar no marca nada, y un texto vacío tampoco.
        assert_eq!(parte(&(punto(1, 0, 5)..punto(1, 0, 5)), Sitio { pieza: 1, trozo: 0 }, 10), None);
        assert_eq!(de(2, 0, 0), None);
        assert_eq!(parte(&TODO, Sitio { pieza: 7, trozo: 3 }, 10), Some(0..10));
    }

    #[test]
    fn lo_marcado_sigue_a_su_mensaje_cuando_llegan_otros_por_delante() {
        let tramo = punto(3, 0, 5)..punto(4, 1, 2);
        assert_eq!(corrido(&tramo, 0, 7), Some(punto(10, 0, 5)..punto(11, 1, 2)));
        assert_eq!(corrido(&tramo, 3, 1), Some(punto(1, 0, 5)..punto(2, 1, 2)));
        // Lo que se había traído para otro mensaje se ha ido, y con ello lo marcado.
        assert_eq!(corrido(&tramo, 4, 9), None);
        // La tarjeta de un permiso va siempre al final, y todo sigue siendo todo.
        assert_eq!(corrido(&(punto(2, 0, 0)..punto(usize::MAX, 0, 3)), 0, 5), Some(punto(7, 0, 0)..punto(usize::MAX, 0, 3)));
        assert_eq!(corrido(&TODO, 2, 5), Some(TODO));
    }

    #[test]
    fn doble_clic_coge_la_palabra_y_triple_la_linea() {
        let texto = "Abre src/mi_año.rs, ya\nY otra";
        let coge = |byte, modo| &texto[alrededor(texto, byte, modo)];
        assert_eq!(coge(1, Modo::Palabra), "Abre");
        assert_eq!(coge(4, Modo::Palabra), " ");
        assert_eq!(coge(11, Modo::Palabra), "mi_año");
        assert_eq!(coge(8, Modo::Palabra), "/");
        // A la derecha del final de una línea se coge la última palabra, sin pasar a la siguiente.
        let fin = texto.find('\n').unwrap();
        assert_eq!(coge(fin, Modo::Palabra), "ya");
        assert_eq!(coge(texto.len(), Modo::Palabra), "otra");
        assert_eq!(coge(3, Modo::Linea), "Abre src/mi_año.rs, ya");
        assert_eq!(coge(fin, Modo::Linea), "Abre src/mi_año.rs, ya");
        assert_eq!(coge(fin + 1, Modo::Linea), "Y otra");
        assert_eq!(alrededor("", 0, Modo::Palabra), 0..0);
        assert_eq!(alrededor("a\n\nb", 2, Modo::Palabra), 2..2);
        // Un sitio que ha quedado en mitad de una letra no rompe nada.
        assert_eq!(alrededor("ñ", 1, Modo::Letra), 0..0);
    }

    #[test]
    fn entre_mensajes_queda_una_linea_en_blanco() {
        let trozos = [(0, "Hola\n"), (1, "Lee a.rs"), (1, "uno\ndos"), (2, " \n"), (4, "Adiós")];
        let junto = junta(trozos.map(|(pieza, texto)| (pieza, texto.to_string())));
        assert_eq!(junto, "Hola\n\nLee a.rs\nuno\ndos\n\nAdiós");
        assert_eq!(junta([]), "");
    }

    #[test]
    fn los_tabuladores_se_ven_como_espacios_y_se_copian_como_son() {
        let texto = "\tsi\tñ";
        assert_eq!(a_la_vista(texto), "    si    ñ");
        assert_eq!(a_la_vista("✔ pasa"), "✓ pasa");
        for (escrito, visto) in [(0, 0), (1, 4), (3, 6), (4, 10), (6, 12)] {
            assert_eq!(se_ve_en(texto, escrito), visto);
            assert_eq!(escrito_en(texto, visto), escrito);
        }
        // Un clic en mitad del hueco de un tabulador es ese tabulador.
        assert_eq!(escrito_en(texto, 2), 0);
        assert_eq!(escrito_en(texto, 99), texto.len());
    }

    /// Lo que se ve de un texto con formato, con dónde cae cada letra de lo escrito.
    struct Dibujo {
        escrito: &'static str,
        se_ve: &'static str,
        sitios: Vec<Option<usize>>,
    }

    /// Empareja en orden: las letras de `escrito` que no están en `se_ve` son marcas que no se pintan.
    fn dibujo(escrito: &'static str, se_ve: &'static str, no_se_pinta: &[&str]) -> Dibujo {
        let mut sitios = vec![None; escrito.len()];
        let (mut e, mut v) = (0, 0);
        let (letras, vistas) = (escrito.as_bytes(), se_ve.as_bytes());
        while e < letras.len() {
            if let Some(marca) = no_se_pinta.iter().find(|marca| escrito[e..].starts_with(**marca)) {
                e += marca.len();
            } else if letras[e] != b'\n' && vistas.get(v) == Some(&letras[e]) {
                sitios[e] = Some(v);
                (e, v) = (e + 1, v + 1);
            } else if letras[e] == b'\n' || v >= vistas.len() {
                e += 1;
            } else {
                assert!(matches!(vistas[v], b'\n' | b' '), "{:?} no casa con {:?}", &escrito[e..], &se_ve[v..]);
                v += 1;
            }
        }
        Dibujo { escrito, se_ve, sitios }
    }

    impl Dibujo {
        fn copia(&self, parte: Range<usize>) -> String {
            let visto = |rango: Range<usize>| {
                let vistos: Vec<usize> = self.sitios[rango].iter().flatten().copied().collect();
                Some(*vistos.first()?..vistos.last()? + 1)
            };
            saca(self.se_ve, parte, &arreglos(self.escrito, self.se_ve, visto))
        }

        fn entero(&self) -> String {
            self.copia(0..self.se_ve.len())
        }
    }

    #[test]
    fn una_respuesta_copiada_conserva_sus_parrafos_y_sus_listas() {
        let d = dibujo(
            "Hecho.\n\nHe tocado:\n\n- uno\n  - dos\n1. tres\n- [x] cuatro\n\nFin.",
            "Hecho.\nHe tocado:\nuno\ndos\ntres\ncuatro\nFin.\n",
            &["  - ", "- [x] ", "- ", "1. "],
        );
        assert_eq!(d.entero(), "Hecho.\n\nHe tocado:\n\n- uno\n  - dos\n1. tres\n- [x] cuatro\n\nFin.\n");
        // Con un solo renglón de la lista marcado sale lo que dice; con varios, cada uno lleva su marca.
        let uno = d.se_ve.find("uno").unwrap();
        assert_eq!(d.copia(uno..uno + 3), "uno");
        assert_eq!(d.copia(uno..uno + 7), "- uno\n  - dos");
        assert_eq!(d.copia(uno + 1..uno + 7), "no\n  - dos");
    }

    #[test]
    fn el_codigo_se_copia_tal_cual() {
        let d = dibujo(
            "Mira:\n\n```sh\n- no es lista\n\n  ls | wc\n| tee x\n```\nYa",
            "Mira:\n- no es lista\n\n  ls | wc\n| tee x\nYa\n",
            &["```sh", "```"],
        );
        assert_eq!(d.entero(), "Mira:\n\n- no es lista\n\n  ls | wc\n| tee x\nYa\n");
    }

    #[test]
    fn una_tabla_se_puede_pegar_en_una_hoja_de_calculo() {
        let d = dibujo(
            "| Pan | Precio |\n|---|---|\n| De molde | 2 |\n",
            "Pan Precio\nDe molde 2\n\n",
            &["|---|---|", " | ", "| ", " |"],
        );
        assert_eq!(d.entero(), "Pan\tPrecio\nDe molde\t2\n\n");
        let fila = "| a | | c |";
        let visto = |rango: Range<usize>| match &fila[rango] {
            " a " => Some(0..1),
            " c " => Some(3..4),
            entera if entera == fila => Some(0..4),
            _ => None,
        };
        assert_eq!(saca("a  c\n", 0..5, &arreglos(fila, "a  c\n", visto)), "a\t\tc\n");
    }

    #[test]
    fn solo_es_marca_de_lista_lo_que_lleva_un_espacio_detras() {
        for (linea, marca) in [("- a", 2), ("*   a", 4), ("12. a", 4), ("3) a", 3), ("- [ ] a", 6)] {
            assert_eq!(marca_de_lista(linea), marca, "{linea}");
        }
        for linea in ["**a** b", "-a", "2026", "1.5 kg", "a", "-", ""] {
            assert_eq!(marca_de_lista(linea), 0, "{linea}");
        }
    }
}
