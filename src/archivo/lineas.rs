// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que hacen las teclas del editor con las líneas: moverlas, repetirlas, borrarlas y marcarlas. Aquí solo se
//! calcula, a partir del texto y de lo marcado; quien escribe es el editor.

use std::ops::Range;

/// Lo que abarca y si el cursor está delante. Va primero la que manda, como en el editor.
pub type Marca = (Range<usize>, bool);

/// Qué hay que cambiar, en orden y contado en el texto de antes, y cómo quedan las marcas en el de después.
#[derive(Debug, Clone, PartialEq)]
pub struct Retoque {
    pub cambios: Vec<(Range<usize>, String)>,
    pub marcas: Vec<Marca>,
}

/// Dónde empieza la línea en la que cae ese byte.
pub fn principio(texto: &str, byte: usize) -> usize {
    texto[..byte].rfind('\n').map_or(0, |ix| ix + 1)
}

/// Dónde acaba, sin contar el salto.
pub fn fin(texto: &str, byte: usize) -> usize {
    texto[byte..].find('\n').map_or(texto.len(), |ix| byte + ix)
}

/// Los trozos de líneas enteras que tocan las marcas, en orden. Los que se tocan son uno. Si lo marcado acaba justo al
/// empezar una línea, esa no cuenta: en la pantalla no se ve marcada.
pub fn bloques(texto: &str, marcas: &[Marca]) -> Vec<Range<usize>> {
    let mut todos: Vec<Range<usize>> = marcas
        .iter()
        .map(|(marca, _)| {
            let desde = principio(texto, marca.start);
            let acaba_al_empezar = !marca.is_empty() && principio(texto, marca.end) == marca.end;
            desde..fin(texto, if acaba_al_empezar { marca.end - 1 } else { marca.end })
        })
        .collect();
    todos.sort_by_key(|bloque| bloque.start);
    let mut juntos: Vec<Range<usize>> = vec![];
    for bloque in todos {
        match juntos.last_mut() {
            Some(ultimo) if bloque.start <= ultimo.end + 1 => ultimo.end = ultimo.end.max(bloque.end),
            _ => juntos.push(bloque),
        }
    }
    juntos
}

/// De qué línea a qué línea va lo marcado, contando desde la 1.
pub fn que_lineas(texto: &str, marca: Range<usize>) -> Option<(usize, usize)> {
    let bloque = (!marca.is_empty()).then(|| bloques(texto, &[(marca, false)])).and_then(|mut todos| todos.pop())?;
    let saltos = |trozo: &str| trozo.bytes().filter(|byte| *byte == b'\n').count();
    let primera = saltos(&texto[..bloque.start]) + 1;
    Some((primera, primera + saltos(&texto[bloque])))
}

/// Mueve cada bloque una línea. Los que ya están en el borde se quedan; si no se mueve ninguno, no hay nada que hacer.
pub fn mueve(texto: &str, marcas: &[Marca], abajo: bool) -> Option<Retoque> {
    let mut cambios = vec![];
    let mut corre: Vec<(Range<usize>, isize)> = vec![];
    for bloque in bloques(texto, marcas) {
        // La línea vacía que queda detrás del último salto no es una línea: moverse a ella se comería el salto.
        let salta = if abajo {
            let vecina = bloque.end + 1;
            (vecina < texto.len()).then(|| {
                let hasta = fin(texto, vecina);
                cambios.push((bloque.start..bloque.start, format!("{}\n", &texto[vecina..hasta])));
                cambios.push((bloque.end..hasta, String::new()));
                (hasta - bloque.end) as isize
            })
        } else {
            (bloque.start > 0 && bloque.start < texto.len()).then(|| {
                let vecina = principio(texto, bloque.start - 1);
                cambios.push((vecina..bloque.start, String::new()));
                cambios.push((bloque.end..bloque.end, format!("\n{}", &texto[vecina..bloque.start - 1])));
                vecina as isize - bloque.start as isize
            })
        };
        corre.push((bloque, salta.unwrap_or(0)));
    }
    (!cambios.is_empty()).then(|| Retoque { cambios, marcas: con_su_bloque(marcas, &corre) })
}

/// Repite cada bloque justo debajo. Hacia abajo, lo marcado pasa a ser la copia.
pub fn repite(texto: &str, marcas: &[Marca], abajo: bool) -> Retoque {
    let mut cambios = vec![];
    let mut corre = vec![];
    let mut puesto = 0;
    for bloque in bloques(texto, marcas) {
        let largo = bloque.len() as isize + 1;
        cambios.push((bloque.end..bloque.end, format!("\n{}", &texto[bloque.clone()])));
        corre.push((bloque, puesto + if abajo { largo } else { 0 }));
        puesto += largo;
    }
    Retoque { cambios, marcas: con_su_bloque(marcas, &corre) }
}

fn con_su_bloque(marcas: &[Marca], corre: &[(Range<usize>, isize)]) -> Vec<Marca> {
    let movida = |(marca, delante): &Marca| {
        let suyo = corre.iter().rev().find(|(bloque, _)| bloque.start <= marca.start);
        let cuanto = suyo.map_or(0, |(_, cuanto)| *cuanto);
        (marca.start.saturating_add_signed(cuanto)..marca.end.saturating_add_signed(cuanto), *delante)
    };
    marcas.iter().map(movida).collect()
}

/// Borra las líneas enteras. El cursor se queda a la misma altura en la que ocupa su sitio.
pub fn borra(texto: &str, marcas: &[Marca]) -> Option<Retoque> {
    let cambios: Vec<(Range<usize>, String)> = bloques(texto, marcas)
        .into_iter()
        .map(|bloque| {
            if bloque.end < texto.len() {
                bloque.start..bloque.end + 1
            } else {
                // Es la última: se lleva el salto que tenía delante.
                bloque.start.saturating_sub(1)..bloque.end
            }
        })
        .filter(|borrado| !borrado.is_empty())
        .map(|borrado| (borrado, String::new()))
        .collect();
    if cambios.is_empty() {
        return None;
    }
    let mut queda = texto.to_string();
    for (borrado, _) in cambios.iter().rev() {
        queda.replace_range(borrado.clone(), "");
    }
    let marcas = marcas
        .iter()
        .map(|(marca, _)| {
            let altura = texto[principio(texto, marca.start)..marca.start].chars().count();
            let aqui = tras(&cambios, marca.start, false).min(queda.len());
            let linea = principio(&queda, aqui);
            let hasta = fin(&queda, linea);
            let cursor = queda[linea..hasta].char_indices().nth(altura).map_or(hasta, |(ix, _)| linea + ix);
            (cursor..cursor, false)
        })
        .collect();
    Some(Retoque { cambios, marcas })
}

/// Lo que se copia: lo marcado o, sin nada marcado, las líneas de los cursores enteras. Y si han sido líneas.
pub fn copia(texto: &str, marcas: &[Marca]) -> (String, bool) {
    let mut marcado: Vec<Range<usize>> = marcas.iter().map(|(marca, _)| marca.clone()).collect();
    marcado.retain(|marca| !marca.is_empty());
    if marcado.is_empty() {
        let lineas = bloques(texto, marcas).into_iter().map(|bloque| format!("{}\n", &texto[bloque]));
        return (lineas.collect(), true);
    }
    marcado.sort_unstable_by_key(|marca| marca.start);
    (marcado.into_iter().map(|marca| &texto[marca]).collect::<Vec<_>>().join("\n"), false)
}

/// Quita lo que se acaba de copiar.
pub fn corta(texto: &str, marcas: &[Marca]) -> Option<Retoque> {
    if marcas.iter().all(|(marca, _)| marca.is_empty()) {
        return borra(texto, marcas);
    }
    let mut cambios: Vec<_> = marcas.iter().map(|(marca, _)| (marca.clone(), String::new())).collect();
    cambios.sort_unstable_by_key(|(marca, _)| marca.start);
    let queda = |(marca, _): &Marca| {
        let cursor = tras(&cambios, marca.start, false);
        (cursor..cursor, false)
    };
    Some(Retoque { marcas: marcas.iter().map(queda).collect(), cambios })
}

/// Pone esas líneas enteras encima de la de cada cursor, y no en medio de ella.
pub fn pega_encima(texto: &str, marcas: &[Marca], lineas: &str) -> Retoque {
    let mut sitios: Vec<usize> = marcas.iter().map(|(marca, _)| principio(texto, marca.start)).collect();
    sitios.sort_unstable();
    sitios.dedup();
    let cambios: Vec<_> = sitios.into_iter().map(|sitio| (sitio..sitio, lineas.to_string())).collect();
    let corre = |(marca, delante): &Marca| {
        let queda = |byte| tras(&cambios, byte, true);
        (queda(marca.start)..queda(marca.end), *delante)
    };
    Retoque { marcas: marcas.iter().map(corre).collect(), cambios }
}

/// Cada marca, estirada a sus líneas enteras con su salto. Si ya lo estaba, coge también la siguiente.
pub fn lineas_enteras(texto: &str, marcas: &[Marca]) -> Vec<Marca> {
    let entera = |(marca, _): &Marca| {
        let hasta = (fin(texto, marca.end) + 1).min(texto.len());
        (principio(texto, marca.start)..hasta, false)
    };
    marcas.iter().map(entera).collect()
}

/// La palabra en la que está el cursor, o la que acaba en él.
pub fn palabra_en(texto: &str, byte: usize) -> Range<usize> {
    let hasta = texto[byte..].find(|letra| !es_de_palabra(letra)).map_or(texto.len(), |ix| byte + ix);
    let desde = texto[..byte].char_indices().rev().find(|(_, letra)| !es_de_palabra(*letra));
    desde.map_or(0, |(ix, letra)| ix + letra.len_utf8())..hasta
}

fn es_de_palabra(letra: char) -> bool {
    letra.is_alphanumeric() || letra == '_'
}

/// Lo siguiente que es igual que lo marcado y aún no lo está, dando la vuelta al llegar al final. `entera`: solo si es
/// una palabra suelta, porque así se empezó.
pub fn siguiente_igual(texto: &str, marcas: &[Marca], entera: bool) -> Option<Range<usize>> {
    let (manda, _) = marcas.first()?;
    let busca = texto.get(manda.clone()).filter(|busca| !busca.is_empty())?;
    let vale = |sitio: &Range<usize>| {
        let suelta = !entera || palabra_en(texto, sitio.start) == *sitio;
        suelta && marcas.iter().all(|(marca, _)| sitio.end <= marca.start || marca.end <= sitio.start)
    };
    let sitios = |desde: usize, hasta: usize| {
        texto[desde..hasta].match_indices(busca).map(move |(ix, _)| desde + ix..desde + ix + busca.len())
    };
    sitios(manda.end, texto.len()).find(vale).or_else(|| sitios(0, manda.start).find(vale))
}

/// Dónde queda un sitio del texto de antes después de los cambios. `detras`: si justo ahí se ha puesto algo, detrás.
pub fn tras(cambios: &[(Range<usize>, String)], sitio: usize, detras: bool) -> usize {
    let mut queda = sitio as isize;
    for (quita, pone) in cambios {
        if quita.end < sitio || (quita.end == sitio && (detras || !quita.is_empty())) {
            queda += pone.len() as isize - quita.len() as isize;
        } else if quita.start < sitio {
            // Estaba en medio de lo que se quita.
            queda += quita.start as isize + pone.len() as isize - sitio as isize;
        }
    }
    queda.max(0) as usize
}

#[cfg(test)]
pub mod pruebas {
    use super::*;

    /// Un texto con los cursores en «|» y lo marcado entre «[» y «]». Manda el primero.
    pub fn lee(dibujo: &str) -> (String, Vec<Marca>) {
        let (mut texto, mut marcas, mut abierta) = (String::new(), vec![], 0);
        for letra in dibujo.chars() {
            match letra {
                '|' => marcas.push((texto.len()..texto.len(), false)),
                '[' => abierta = texto.len(),
                ']' => marcas.push((abierta..texto.len(), false)),
                otra => texto.push(otra),
            }
        }
        (texto, marcas)
    }

    pub fn pinta(texto: &str, marcas: &[Marca]) -> String {
        let mut signos: Vec<(usize, u8, char)> = vec![];
        for (marca, _) in marcas {
            if marca.is_empty() {
                signos.push((marca.start, 1, '|'));
            } else {
                signos.extend([(marca.start, 2, '['), (marca.end, 0, ']')]);
            }
        }
        signos.sort_unstable();
        signos.dedup();
        let mut dibujo = texto.to_string();
        signos.into_iter().rev().for_each(|(donde, _, signo)| dibujo.insert(donde, signo));
        dibujo
    }

    pub fn aplica(texto: &str, retoque: &Retoque) -> String {
        let mut queda = texto.to_string();
        assert!(retoque.cambios.windows(2).all(|par| par[0].0.end <= par[1].0.start), "{retoque:?}");
        for (donde, pone) in retoque.cambios.iter().rev() {
            queda.replace_range(donde.clone(), pone);
        }
        queda
    }

    fn con(dibujo: &str, haz: impl Fn(&str, &[Marca]) -> Option<Retoque>) -> Option<String> {
        let (texto, marcas) = lee(dibujo);
        let retoque = haz(&texto, &marcas)?;
        Some(pinta(&aplica(&texto, &retoque), &retoque.marcas))
    }

    fn baja(dibujo: &str) -> Option<String> {
        con(dibujo, |texto, marcas| mueve(texto, marcas, true))
    }

    fn sube(dibujo: &str) -> Option<String> {
        con(dibujo, |texto, marcas| mueve(texto, marcas, false))
    }

    #[test]
    fn una_linea_se_mueve_con_su_cursor() {
        assert_eq!(baja("u|no\ndos\ntres\n").unwrap(), "dos\nu|no\ntres\n");
        assert_eq!(sube("uno\ndos\ntr|es\n").unwrap(), "uno\ntr|es\ndos\n");
        assert_eq!(baja("añ|o 🥖\nñu\n").unwrap(), "ñu\nañ|o 🥖\n");
    }

    #[test]
    fn la_primera_no_sube_y_la_ultima_no_baja() {
        assert_eq!(sube("u|no\ndos\n"), None);
        assert_eq!(baja("uno\nd|os\n"), None);
        assert_eq!(baja("uno\nd|os"), None);
        assert_eq!(baja("|"), None);
        // Sin salto al final, no aparece uno ni se pierde el que hay.
        assert_eq!(baja("u|no\ndos").unwrap(), "dos\nu|no");
        assert_eq!(sube("uno\nd|os").unwrap(), "d|os\nuno");
        // La línea vacía de detrás del último salto no es una línea.
        assert_eq!(sube("uno\ndos\n|"), None);
    }

    #[test]
    fn lo_marcado_de_varias_lineas_va_junto() {
        assert_eq!(baja("a[b\ncd\ne]f\ngh\n").unwrap(), "gh\na[b\ncd\ne]f\n");
        // Marcada hasta el principio de la siguiente, esa no se mueve.
        assert_eq!(sube("ab\n[cd\n]ef\n").unwrap(), "[cd\n]ab\nef\n");
    }

    #[test]
    fn con_varios_cursores_cada_uno_mueve_la_suya() {
        assert_eq!(baja("a|\nb\nc|\nd\n").unwrap(), "b\na|\nd\nc|\n");
        assert_eq!(sube("a\nb|\nc\nd|\n").unwrap(), "b|\na\nd|\nc\n");
        // La última ya no puede; la otra sí.
        assert_eq!(baja("a|\nb\nc|\n").unwrap(), "b\na|\nc|\n");
        // Dos seguidas van juntas.
        assert_eq!(baja("a|\nb|\nc\n").unwrap(), "c\na|\nb|\n");
    }

    #[test]
    fn repetir_deja_el_cursor_en_la_copia_que_toca() {
        let repite = |dibujo: &str, abajo| con(dibujo, |texto, marcas| Some(repite(texto, marcas, abajo))).unwrap();
        assert_eq!(repite("u|no\ndos", true), "uno\nu|no\ndos");
        assert_eq!(repite("u|no\ndos", false), "u|no\nuno\ndos");
        assert_eq!(repite("uno\nd|os", true), "uno\ndos\nd|os");
        assert_eq!(repite("[a\nb]\nc|\n", true), "a\nb\nc\n[a\nb]\nc|\n");
        assert_eq!(repite("a|\nb\nc|\n", true), "a\na|\nb\nc\nc|\n");
        assert_eq!(repite("a|\nb\nc|\n", false), "a|\na\nb\nc|\nc\n");
    }

    #[test]
    fn borrar_una_linea_deja_el_cursor_a_su_altura() {
        let borra = |dibujo: &str| con(dibujo, borra);
        assert_eq!(borra("uno\nd|os\ntres\n").unwrap(), "uno\nt|res\n");
        assert_eq!(borra("uno\ndo|s").unwrap(), "un|o");
        assert_eq!(borra("ñañ|a\nñ\n").unwrap(), "ñ|\n");
        assert_eq!(borra("u|no").unwrap(), "|");
        assert_eq!(borra("|"), None);
        assert_eq!(borra("a|\nb\nc|\nd\n").unwrap(), "b|\nd|\n");
        assert_eq!(borra("[a\nb\n]c\n").unwrap(), "|c\n");
    }

    #[test]
    fn marcar_la_linea_y_luego_la_siguiente() {
        let (texto, marcas) = lee("u|no\ndos\ntres");
        let una = lineas_enteras(&texto, &marcas);
        assert_eq!(pinta(&texto, &una), "[uno\n]dos\ntres");
        let dos = lineas_enteras(&texto, &una);
        assert_eq!(pinta(&texto, &dos), "[uno\ndos\n]tres");
        assert_eq!(pinta(&texto, &lineas_enteras(&texto, &dos)), "[uno\ndos\ntres]");
    }

    #[test]
    fn sin_nada_marcado_se_copia_y_se_corta_la_linea() {
        let copia = |dibujo: &str| {
            let (texto, marcas) = lee(dibujo);
            copia(&texto, &marcas)
        };
        assert_eq!(copia("uno\nd|os"), ("dos\n".into(), true));
        assert_eq!(copia("[uno]\ndos [ñu]"), ("uno\nñu".into(), false));
        assert_eq!(con("uno\nd|os\ntres", corta).unwrap(), "uno\nt|res");
        assert_eq!(con("[uno] 🥖\ndos [ñu]", corta).unwrap(), "| 🥖\ndos |");
    }

    #[test]
    fn una_linea_copiada_se_pega_encima_y_no_en_medio() {
        let pega = |dibujo: &str| con(dibujo, |texto, marcas| Some(pega_encima(texto, marcas, "ñu\n"))).unwrap();
        assert_eq!(pega("uno\nd|os"), "uno\nñu\nd|os");
        assert_eq!(pega("|uno"), "ñu\n|uno");
        assert_eq!(pega("u|n|o\nd|os"), "ñu\nu|n|o\nñu\nd|os");
    }

    #[test]
    fn de_que_linea_a_que_linea_va_lo_marcado() {
        let lineas = |dibujo: &str| {
            let (texto, marcas) = lee(dibujo);
            que_lineas(&texto, marcas[0].0.clone())
        };
        assert_eq!(lineas("uno\n[dos]\ntres"), Some((2, 2)));
        assert_eq!(lineas("u[no\ndos\ntr]es"), Some((1, 3)));
        // La que solo se toca al empezar no se ve marcada.
        assert_eq!(lineas("[ñu\ndos\n]tres"), Some((1, 2)));
        assert_eq!(lineas("uno\nd|os"), None);
    }

    #[test]
    fn la_palabra_del_cursor() {
        let palabra = |dibujo: &str| {
            let (texto, marcas) = lee(dibujo);
            texto[palabra_en(&texto, marcas[0].0.start)].to_string()
        };
        assert_eq!(palabra("la pa|nadería_2 abre"), "panadería_2");
        assert_eq!(palabra("la |pan"), "pan");
        assert_eq!(palabra("pan| y"), "pan");
        assert_eq!(palabra("a + | b"), "");
    }

    #[test]
    fn lo_siguiente_igual_da_la_vuelta_y_se_acaba() {
        let otra = |dibujo: &str, entera| {
            let (texto, mut marcas) = lee(dibujo);
            marcas.push((siguiente_igual(&texto, &marcas, entera)?, false));
            Some(pinta(&texto, &marcas))
        };
        assert_eq!(otra("[pan] panadero pan", false).unwrap(), "[pan] [pan]adero pan");
        assert_eq!(otra("[pan] panadero pan", true).unwrap(), "[pan] panadero [pan]");
        assert_eq!(otra("pan y [pan]", true).unwrap(), "[pan] y [pan]");
        assert_eq!(otra("Pan y [pan]", true), None);
        assert_eq!(otra("|pan pan", true), None);
        // Las que ya están marcadas no salen otra vez.
        assert_eq!(otra("[ñu] [ñu] ñu", false).unwrap(), "[ñu] [ñu] [ñu]");
        assert_eq!(otra("[ñu] [ñu]", false), None);
    }
}
