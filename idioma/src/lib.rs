// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! `t!("Hola, {quien}")`: la frase en el idioma elegido. Se escribe en español en el código, y la otra sale de
//! `recursos/ingles/*.tsv`, que se leen al compilar.
//!
//! Sin llaves da un `&'static str`. Con ellas, un `String`, con lo mismo que entiende `format!`: la traducción puede
//! cambiar de orden lo que lleva nombre. De la que falte sale la española, y una prueba de Lup lo dice.

mod tabla;

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

fn tabla() -> &'static HashMap<String, String> {
    static TABLA: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLA.get_or_init(|| {
        let raiz = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let mut toda = HashMap::new();
        let sitio = Path::new(&raiz).join("recursos").join("ingles");
        for uno in std::fs::read_dir(sitio).into_iter().flatten().flatten() {
            if uno.path().extension().is_some_and(|clase| clase == "tsv") {
                toda.extend(tabla::lee(&std::fs::read_to_string(uno.path()).unwrap_or_default()));
            }
        }
        toda
    })
}

fn falla(porque: &str, donde: Span) -> TokenStream {
    let mut dice = Literal::string(porque);
    dice.set_span(donde);
    let dentro = TokenStream::from(TokenTree::from(dice));
    [
        TokenTree::from(Ident::new("compile_error", donde)),
        Punct::new('!', Spacing::Alone).into(),
        Group::new(Delimiter::Parenthesis, dentro).into(),
    ]
    .into_iter()
    .collect()
}

/// La frase en el idioma elegido.
#[proc_macro]
pub fn t(entra: TokenStream) -> TokenStream {
    let mut van = entra.into_iter();
    // Lo que llega de otra macro viene metido en un grupo que no se ve.
    let primero = match van.next() {
        Some(TokenTree::Group(grupo)) if grupo.delimiter() == Delimiter::None => grupo.stream().into_iter().next(),
        otro => otro,
    };
    let Some(TokenTree::Literal(frase)) = primero else { return falla("t! empieza por la frase, entre comillas", Span::call_site()) };
    let Some(texto) = tabla::sin_comillas(&frase.to_string()) else { return falla("t! solo entiende una frase", frase.span()) };
    let lleva: TokenStream = van.collect();
    let otra = tabla().get(&texto).map_or(texto.as_str(), String::as_str);
    let mut ingles = Literal::string(otra);
    // Así, lo que nombra entre llaves se busca donde se escribió la frase.
    ingles.set_span(frase.span());
    let con_llaves = texto.contains('{') || !lleva.is_empty();
    let escribe = |cual: Literal| -> TokenStream {
        if !con_llaves {
            return TokenTree::from(cual).into();
        }
        let dentro: TokenStream = std::iter::once(TokenTree::from(cual)).chain(lleva.clone()).collect();
        let formato: TokenStream = "::std::format!".parse().unwrap_or_default();
        formato.into_iter().chain([TokenTree::from(Group::new(Delimiter::Parenthesis, dentro))]).collect()
    };
    let caja = |dentro: TokenStream| TokenStream::from(TokenTree::from(Group::new(Delimiter::Brace, dentro)));
    let si: TokenStream = "if crate::idioma::en_ingles()".parse().unwrap_or_default();
    let no: TokenStream = "else".parse().unwrap_or_default();
    let elige: TokenStream = [si, caja(escribe(ingles)), no, caja(escribe(frase))].into_iter().flatten().collect();
    // Entre paréntesis vale en cualquier sitio, también delante de un punto.
    TokenTree::from(Group::new(Delimiter::Parenthesis, caja(elige))).into()
}
