// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que no sale por esta puerta aunque el móvil sea de la persona: las claves y los `.env`.
//!
//! Lo que habla la IA va cifrado, pero acaba en una pantalla que se deja encima de una mesa. Aquí solo se tapa lo que es
//! una clave sin duda: tapar de más estropearía el código que se está leyendo.

use serde_json::Value;

const TAPADA: &str = "[clave tapada]";
/// Cómo empiezan las claves más corrientes.
const EMPIEZAN: [&str; 20] = [
    "sk-", "sk_live_", "sk_test_", "rk_live_", "whsec_", "ghp_", "gho_", "ghu_", "ghs_", "github_pat_", "glpat-", "xoxb-",
    "xoxp-", "xapp-", "AKIA", "AIza", "npm_", "hf_", "sbp_", "ya29.",
];
const SE_LLAMAN: [&str; 7] = ["KEY", "TOKEN", "SECRET", "PASS", "PWD", "CLAVE", "CREDENTIAL"];
/// Lo que va dentro de un archivo, y no dice cuál se toca.
const DE_DENTRO: [&str; 7] = ["content", "old_string", "new_string", "edits", "new_source", "description", "lineas"];

pub fn tapa(texto: &str) -> String {
    let texto = tapa_las_de_varias_lineas(texto);
    texto.split_inclusive(char::is_whitespace).map(tapa_una).collect()
}

fn tapa_las_de_varias_lineas(texto: &str) -> String {
    let (mut sale, mut queda) = (String::with_capacity(texto.len()), texto);
    while let Some(empieza) = queda.find("-----BEGIN ").filter(|i| queda[*i..].lines().next().is_some_and(|l| l.contains("PRIVATE KEY"))) {
        sale.push_str(&queda[..empieza]);
        sale.push_str(TAPADA);
        let dentro = &queda[empieza..];
        // Sin final es que aún está llegando, o que se ha cortado: se tapa hasta donde haya.
        let acaba = dentro.find("-----END ").and_then(|fin| Some(fin + 9 + dentro[fin + 9..].find("-----")? + 5));
        queda = acaba.map_or("", |acaba| &dentro[acaba..]);
    }
    sale + queda
}

fn tapa_una(trozo: &str) -> String {
    let palabra = trozo.trim_end();
    let blanco = &trozo[palabra.len()..];
    let de_sobra = |c: char| matches!(c, '"' | '\'' | '`' | ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>');
    let limpia = palabra.trim_matches(de_sobra);
    if limpia.is_empty() {
        return trozo.into();
    }
    if es_una_clave(limpia) {
        return palabra.replace(limpia, TAPADA) + blanco;
    }
    // NOMBRE=valor, como en un `.env`. En minúsculas es código: `token=lee()`.
    if let Some((nombre, valor)) = limpia.split_once('=') {
        let es_nombre = nombre.len() >= 3 && nombre.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == ':' || c == '$');
        let valor = valor.trim_matches(de_sobra);
        if (es_nombre && valor.len() >= 6 && SE_LLAMAN.iter().any(|una| nombre.contains(una))) || es_una_clave(valor) {
            return palabra.replace(valor, TAPADA) + blanco;
        }
    }
    trozo.into()
}

fn es_una_clave(palabra: &str) -> bool {
    if palabra.len() < 16 {
        return false;
    }
    let de_clave = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let conocida = palabra.len() >= 20 && palabra.chars().all(de_clave) && EMPIEZAN.iter().any(|una| palabra.starts_with(una)) && palabra.chars().any(|c| c.is_ascii_digit());
    // Un pase firmado (JWT): tres trozos, y el primero empieza siempre igual.
    let pase = palabra.starts_with("eyJ") && palabra.len() >= 40 && palabra.matches('.').count() >= 2;
    // Un sitio con el usuario y la contraseña delante.
    let en_un_sitio = palabra.split_once("://").is_some_and(|(_, resto)| {
        resto.split(['/', '?']).next().and_then(|casa| casa.rsplit_once('@')).is_some_and(|(quien, _)| quien.contains(':'))
    });
    conocida || pase || en_un_sitio
}

/// Si lo que quiere hacer toca un `.env`, por su ruta o dentro de una orden.
pub fn toca_un_env(entrada: &Value) -> bool {
    match entrada {
        Value::String(texto) => nombra_un_env(texto),
        Value::Array(cosas) => cosas.iter().any(toca_un_env),
        Value::Object(campos) => campos.iter().any(|(clave, valor)| !DE_DENTRO.contains(&clave.as_str()) && toca_un_env(valor)),
        _ => false,
    }
}

fn nombra_un_env(texto: &str) -> bool {
    let corta = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '=' | ';' | '|' | '&' | '<' | '>' | '(' | ')' | ',' | '/' | '\\' | '{' | '}' | '@' | ':');
    texto.split(corta).any(|palabra| {
        let palabra = palabra.to_lowercase();
        let es = palabra == ".env" || palabra.starts_with(".env.") || palabra.starts_with(".env*") || palabra.ends_with(".env") || palabra.ends_with(".envrc");
        // `process.env` es código, y los de ejemplo no llevan nada.
        let no = palabra.ends_with("process.env") || palabra.ends_with("import.meta.env") || [".example", ".sample", ".template"].iter().any(|fin| palabra.ends_with(fin));
        es && !no
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn las_claves_se_tapan_y_lo_demas_se_queda_igual() {
        // Inventadas, con la pinta de las de verdad.
        assert_eq!(tapa("usa sk-abcdefghij0123456789 y ya"), "usa [clave tapada] y ya");
        assert_eq!(tapa("API_KEY=\"0a1b2c3d4e\"\nPUERTO=8080"), "API_KEY=\"[clave tapada]\"\nPUERTO=8080");
        assert_eq!(tapa("$env:GITHUB_TOKEN=ghp_0123456789abcdefghij"), "$env:GITHUB_TOKEN=[clave tapada]");
        assert_eq!(tapa("postgres://pan:horno99@casa.com/pan"), "[clave tapada]");
        let larga = "antes\n-----BEGIN RSA PRIVATE KEY-----\nAAAA\nBBBB\n-----END RSA PRIVATE KEY-----\ndespués";
        assert_eq!(tapa(larga), "antes\n[clave tapada]\ndespués");
        assert_eq!(tapa("-----BEGIN PRIVATE KEY-----\nAAAA"), "[clave tapada]");
    }

    #[test]
    fn el_codigo_normal_no_se_toca() {
        for igual in [
            "let token = lee_el_token(&mut horno);",
            "token=siguiente()",
            "sk-learn no es esto, ni sk-una-cosa-larguisima-sin-numeros",
            "43b795261859066fc528b547e0104a1e00524eb3",
            "https://github.com/DavidHDev/react-bits?a=1#b",
            "PAN=blanco MONKEY_BARS=1",
            "  dos  espacios\n\n\ty un tabulador ",
            "",
        ] {
            assert_eq!(tapa(igual), igual);
        }
    }

    #[test]
    fn se_sabe_si_toca_un_env() {
        for si in [
            json!({"file_path": "C:\\pan\\.env"}),
            json!({"file_path": "/pan/.env.local"}),
            json!({"file_path": "prod.env"}),
            json!({"command": "cat .env | grep CLAVE"}),
            json!({"command": "type \".ENV\""}),
            json!({"command": "cat .env*"}),
            json!({"archivos": [{"ruta": "pan.md"}, {"ruta": ".env"}]}),
        ] {
            assert!(toca_un_env(&si), "{si}");
        }
        for no in [
            json!({"file_path": "src/environment.ts"}),
            json!({"file_path": ".env.example"}),
            json!({"command": "node -e \"console.log(process.env)\""}),
            json!({"file_path": "LEEME.md", "content": "copia .env.example a .env"}),
            Value::Null,
        ] {
            assert!(!toca_un_env(&no), "{no}");
        }
    }
}
