// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! La cabecera de una habilidad o de una regla: lo que va entre las dos rayas de arriba. Solo lo que hace falta leer.

/// Lo que hay entre las rayas, si el archivo empieza por ellas.
pub fn de(texto: &str) -> Option<&str> {
    let resto = texto.trim_start_matches('\u{feff}').strip_prefix("---")?;
    resto.split_once("\n---").map(|(cabecera, _)| cabecera)
}


/// Lo que dice una clave en su misma línea, sin comillas ni comentario.
pub fn dice<'a>(cabecera: &'a str, clave: &str) -> Option<&'a str> {
    let en_su_linea = |linea: &'a str| linea.strip_prefix(clave)?.strip_prefix(':');
    let dicho = cabecera.lines().find_map(en_su_linea)?;
    Some(limpio(dicho)).filter(|dicho| !dicho.is_empty())
}

/// Lo que dice una clave que puede llevar varias cosas: con rayas debajo, entre corchetes o separadas por comas.
pub fn varias(cabecera: &str, clave: &str) -> Vec<String> {
    let juntas = match dice(cabecera, clave) {
        Some(dicho) => por_comas(dicho.trim_start_matches('[').trim_end_matches(']')),
        None => {
            let suya = |linea: &&str| linea.strip_prefix(clave).is_some_and(|resto| resto.starts_with(':'));
            let debajo = cabecera.lines().skip_while(|linea| !suya(linea)).skip(1);
            debajo.map_while(|linea| linea.trim_start().strip_prefix("- ")).collect()
        }
    };
    juntas.into_iter().map(|una| limpio(una).to_string()).filter(|una| !una.is_empty()).collect()
}

/// Por comas, menos las de dentro de unas llaves: «src/**/*.{ts,tsx}» es una sola cosa.
fn por_comas(dicho: &str) -> Vec<&str> {
    let mut dentro = 0;
    let corta = move |letra: char| {
        match letra {
            '{' => dentro += 1,
            '}' => dentro -= 1,
            _ => {}
        }
        letra == ',' && dentro <= 0
    };
    dicho.split(corta).collect()
}

fn limpio(dicho: &str) -> &str {
    let dicho = dicho.trim();
    // Entre comillas, una almohadilla es suya y no un comentario.
    if let Some(comilla) = dicho.chars().next().filter(|letra| matches!(letra, '"' | '\''))
        && let Some((entero, _)) = dicho[1..].split_once(comilla)
        && !entero.contains(',')
    {
        return entero;
    }
    let sin = if dicho.starts_with('#') { "" } else { dicho.split(" #").next().unwrap_or_default() };
    sin.trim().trim_matches(['"', '\''])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_lee_lo_justo_de_una_cabecera() {
        let texto = "\u{feff}---\r\nname: x\r\ncontext: fork # aparte\r\nagent: \"revisor\"\r\nvacia:\r\n---\r\n\r\n# Uno\r\n";
        let cabecera = de(texto).unwrap();
        assert_eq!(dice(cabecera, "context"), Some("fork"));
        assert_eq!(dice(cabecera, "agent"), Some("revisor"));
        assert_eq!((dice(cabecera, "vacia"), dice(cabecera, "cont")), (None, None));
        assert_eq!(de("# Sin nada"), None);
    }

    #[test]
    fn de_varias_maneras_se_leen_las_mismas() {
        let dos = ["src/**/*.{ts,tsx}", "web/*.css"];
        for escrito in [
            "paths:\n  - \"src/**/*.{ts,tsx}\"\n  - web/*.css # la web\nname: x",
            "paths: [\"src/**/*.{ts,tsx}\", web/*.css]",
            "paths: src/**/*.{ts,tsx}, web/*.css",
            "paths: \"src/**/*.{ts,tsx},web/*.css\"",
        ] {
            assert_eq!(varias(escrito, "paths"), dos, "{escrito}");
        }
        assert!(varias("name: x", "paths").is_empty());
    }
}
