//! Deshacer un parche sobre lo que hay, para saber cómo estaba un archivo antes. Es lo que cuenta Codex.

/// Cómo estaba un archivo antes de un parche, con lo que hay ahora.
///
/// O cuadra todo, línea a línea y en su sitio, o nada: media vuelta atrás sería peor que ninguna.
pub fn deshaz_el_parche(parche: &str, hay: &str) -> Option<String> {
    let suelta = |linea: &str| linea.trim_end_matches('\n').trim_end_matches('\r').to_string();
    let mut lineas: Vec<String> = hay.split_inclusive('\n').map(String::from).collect();
    let final_ = if hay.contains("\r\n") { "\r\n" } else { "\n" };
    let trozos = trozos_de(parche)?;
    // Del último al primero: así no se mueve el sitio de los que faltan.
    for trozo in trozos.iter().rev() {
        let mut va = trozo.desde;
        for linea in &trozo.lineas {
            let esta = || lineas.get(va).is_some_and(|hay| suelta(hay) == suelta(&linea.texto) && hay.ends_with('\n') != linea.sin_final);
            match linea.signo {
                ' ' if esta() => va += 1,
                '+' if esta() => {
                    lineas.remove(va);
                }
                '-' => {
                    let final_ = if linea.sin_final { "" } else { final_ };
                    lineas.insert(va, format!("{}{final_}", suelta(&linea.texto)));
                    va += 1;
                }
                _ => return None,
            }
        }
    }
    Some(lineas.concat())
}

struct DeParche {
    /// En qué línea de lo de ahora empieza, contando desde cero.
    desde: usize,
    lineas: Vec<Linea>,
}

struct Linea {
    signo: char,
    texto: String,
    /// Es la última del archivo, y no acaba en salto de línea.
    sin_final: bool,
}

/// Los trozos de un parche de los de siempre. Nada, si no tiene ninguno o sus números no salen.
fn trozos_de(parche: &str) -> Option<Vec<DeParche>> {
    let mut trozos: Vec<DeParche> = vec![];
    let (mut antes, mut ahora) = (0, 0);
    for linea in parche.split_terminator('\n') {
        if let Some(ultima) = trozos.last_mut().and_then(|trozo| trozo.lineas.last_mut()).filter(|_| linea.starts_with("\\ ")) {
            ultima.sin_final = true;
        } else if (antes, ahora) == (0, 0) {
            // Entre un trozo y otro solo puede haber cabeceras.
            if let Some(numeros) = linea.strip_prefix("@@ ") {
                let mut partes = numeros.split(' ');
                let mut lee = |marca| numeros_de(partes.next()?.strip_prefix(marca)?);
                let ((_, de_antes), (empieza, de_ahora)) = (lee('-')?, lee('+')?);
                (antes, ahora) = (de_antes, de_ahora);
                // Sin ninguna línea, dice la que va delante.
                let desde = if de_ahora == 0 { empieza } else { empieza.checked_sub(1)? };
                trozos.push(DeParche { desde, lineas: vec![] });
            }
        } else {
            // Una vacía es de las que no cambian, sin su espacio delante.
            let signo = linea.chars().next().filter(|letra| *letra != '\r').unwrap_or(' ');
            let texto = linea.strip_prefix(signo).unwrap_or(linea).to_string();
            antes = if signo == '+' { antes } else { antes.checked_sub(1)? };
            ahora = if signo == '-' { ahora } else { ahora.checked_sub(1)? };
            trozos.last_mut()?.lineas.push(Linea { signo, texto, sin_final: false });
        }
    }
    (!trozos.is_empty() && (antes, ahora) == (0, 0)).then_some(trozos)
}

/// «12,3» → (12, 3). Sin la coma es una sola línea.
fn numeros_de(dicho: &str) -> Option<(usize, usize)> {
    let (desde, cuantas) = dicho.split_once(',').unwrap_or((dicho, "1"));
    Some((desde.parse().ok()?, cuantas.parse().ok()?))
}

#[cfg(test)]
mod pruebas {
    use super::deshaz_el_parche;

    #[test]
    fn un_parche_se_deshace_solo_si_cuadra_linea_a_linea() {
        let hay = "uno\r\nDOS\r\ntres\r\ncuatro\r\nmás\r\ncinco";
        let parche = "@@ -1,3 +1,3 @@\n uno\n-dos\n-y medio\n+DOS\n tres\n@@ -5,2 +4,3 @@\n cuatro\n+más\n cinco\n\\ No newline at end of file\n";
        let malo = |parche: &str, hay: &str| assert_eq!(deshaz_el_parche(parche, hay), None, "{parche}");
        // La cabecera dice tres líneas y trae otras: no es de fiar.
        malo(&parche.replace("-1,3", "-1,2"), hay);
        let parche = parche.replace("-1,3", "-1,4").replace("-5,2", "-5,2");
        assert_eq!(deshaz_el_parche(&parche, hay).as_deref(), Some("uno\r\ndos\r\ny medio\r\ntres\r\ncuatro\r\ncinco"));
        // Alguien ha tocado una línea de las que nombra, o ya no hay tantas.
        malo(&parche, &hay.replace("tres", "3"));
        malo(&parche, "uno\r\nDOS\r\n");
        malo("esto no es un parche", hay);
        malo("", hay);
        // Al principio de un archivo que estaba vacío, y quitando el final de la última línea.
        assert_eq!(deshaz_el_parche("@@ -0,0 +1,2 @@\n+a\n+b\n", "a\nb\n").as_deref(), Some(""));
        assert_eq!(deshaz_el_parche("@@ -1 +0,0 @@\n-a\n", "").as_deref(), Some("a\n"));
        let sin_final = "@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+a\n";
        assert_eq!(deshaz_el_parche(sin_final, "a\n").as_deref(), Some("a"));
        // Quitar «-- nota» se escribe «--- nota».
        assert_eq!(deshaz_el_parche("@@ -1,2 +1 @@\n--- nota\n b\n", "b\n").as_deref(), Some("-- nota\nb\n"));
    }
}
