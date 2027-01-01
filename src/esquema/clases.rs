// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! De qué va lo que hace cada agente: investigar, programar, revisar… Sale de cómo se llama su clase y de las palabras
//! de su tarea, con las listas de aquí y sin preguntar a ninguna IA. Lo que no encaja se queda sin categoría.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clase {
    Investigar,
    Planear,
    Programar,
    Dibujar,
    Escribir,
    Probar,
    Revisar,
}

use Clase::*;
use crate::idioma::t;

impl Clase {
    pub fn nombre(self) -> &'static str {
        match self {
            Investigar => t!("Investigar"),
            Planear => t!("Planear"),
            Programar => t!("Programar"),
            Dibujar => t!("Dibujar"),
            Escribir => t!("Escribir"),
            Probar => t!("Probar"),
            Revisar => t!("Revisar"),
        }
    }
}

/// Las palabras de cada una, en español y en inglés, sin acentos. Con `*` vale todo lo que empiece así.
const PALABRAS: [(Clase, &str); 7] = [
    (
        Investigar,
        "busc* investig* explor* averigu* encontrar encuentra localiz* rastre* compar* estudi* analiz* analis* mirar mira \
         leer lee entender entiende recopil* listar contar resumir \
         find search* research* investigate* locate locating look analyz* analys* study* gather* understand* read map trace* \
         count learn* summar* lookup",
    ),
    (
        Planear,
        "plan planes planea* planific* pensar piensa arquitect* estrateg* propon* propuesta* idear organiz* \
         plans planning architect* strateg* propos* outline* brainstorm* think",
    ),
    (
        Programar,
        "programar programa arregl* corrig* correg* implement* constru* cambiar cambia refactor* migr* conect* quitar quita mover \
         mueve actualiz* renombr* optimiz* integr* depur* resolver resuelve mejorar mejora codigo codificar borrar borra \
         fix* build* migrat* updat* remov* renam* code coding programming debug* develop* optimi* integrat* wire port patch* upgrad* \
         replac* convert* improv* delet* resolv* solv*",
    ),
    (Dibujar, "dibuj* disen* ilustr* maquet* icono* logo logos logotipo* boceto* draw drawing design* illustrat* sketch* mockup* icon icons"),
    (
        Escribir,
        "escribir escribe redact* document* traduc* guia guias resena* articulo* \
         write writes writing draft* docs readme changelog translat* guide guides copywriting",
    ),
    (Probar, "probar proba* prueb* medir mide ejecut* test* benchmark* measur* e2e qa"),
    (Revisar, "revis* repas* comprob* verific* audit* valid* critic* review* check checks checking verif* validat* inspect* critiqu* lint*"),
];

/// Los que solo dicen que se hace algo: manda lo que se hace. «Escribir las pruebas» es probar.
const HACER: &str = "crear crea hacer haz anadir anade preparar prepara montar monta escribir escribe generar genera \
                     create make add adds prepare write set setup generate produce";

/// Lo que se hace, detrás de uno de esos. Lo demás que se crea es código.
const CODIGO: &str = "codigo funcion* componente* script* clase* modulo* boton* pantalla* pagina* formulario* api \
                      code function* component* class* module* button* screen* page* form* endpoint* feature* hook*";

/// Por cómo se llama su clase de agente. Va antes que las palabras: quien solo sabe mirar no programa.
const TIPOS: [(Clase, &str); 7] = [
    (Investigar, "explor* research* investig* search* busc* fetch* fuentes"),
    (Planear, "plan planner planning architect* arquitect*"),
    (Revisar, "review* revis* audit* critic* lint* verif* comprob*"),
    (Probar, "test* prueb* qa"),
    (Dibujar, "design* disen* illustrat*"),
    (Escribir, "writer* docs document* redact* copywriter* translat* traduct*"),
    (Programar, "debug* coder* developer* implement* refactor* program* engineer*"),
];

/// De qué va un agente. `None` si no está claro: es mejor no decirlo que equivocarse.
pub fn clase_de(tipo: &str, tarea: &str) -> Option<Clase> {
    let palabras = palabras_de(tipo);
    let del_tipo = palabras.iter().find_map(|palabra| en_cual(&TIPOS, palabra));
    del_tipo.or_else(|| clase_de_la_tarea(tarea))
}

fn clase_de_la_tarea(tarea: &str) -> Option<Clase> {
    let palabras = palabras_de(tarea);
    let (ix, hace) = palabras.iter().enumerate().find(|(_, palabra)| {
        esta_en(HACER, palabra) || en_cual(&PALABRAS, palabra).is_some()
    })?;
    if !esta_en(HACER, hace) {
        return en_cual(&PALABRAS, hace);
    }
    let detras = &palabras[ix + 1..];
    let que_se_hace = detras.iter().find_map(|palabra| match en_cual(&PALABRAS, palabra) {
        _ if esta_en(CODIGO, palabra) => Some(Programar),
        suya @ Some(Probar | Dibujar | Escribir | Planear) => suya,
        _ => None,
    });
    que_se_hace.or_else(|| en_cual(&PALABRAS, hace)).or(Some(Programar))
}

fn en_cual(listas: &[(Clase, &str)], palabra: &str) -> Option<Clase> {
    listas.iter().find(|(_, lista)| esta_en(lista, palabra)).map(|(clase, _)| *clase)
}

fn esta_en(lista: &str, palabra: &str) -> bool {
    lista.split_whitespace().any(|una| match una.strip_suffix('*') {
        Some(empieza) => palabra.starts_with(empieza),
        None => palabra == una,
    })
}

/// En minúsculas, sin acentos y separadas también donde van pegadas: «code-reviewer», «GeneralPurpose».
fn palabras_de(dicho: &str) -> Vec<String> {
    let mut palabras = vec![String::new()];
    let mut era_minuscula = false;
    for letra in dicho.chars() {
        if !letra.is_alphanumeric() || (letra.is_uppercase() && era_minuscula) {
            palabras.push(String::new());
        }
        era_minuscula = letra.is_lowercase();
        if letra.is_alphanumeric()
            && let Some(ultima) = palabras.last_mut()
        {
            ultima.extend(letra.to_lowercase().map(|letra| match letra {
                'á' | 'à' => 'a',
                'é' | 'è' => 'e',
                'í' => 'i',
                'ó' | 'ò' => 'o',
                'ú' | 'ü' => 'u',
                'ñ' => 'n',
                otra => otra,
            }));
        }
    }
    palabras.retain(|palabra| !palabra.is_empty());
    palabras
}

#[cfg(test)]
mod pruebas {
    use super::Clase::{self, *};
    use super::clase_de;

    fn salen(cuales: &[(&str, &str, Option<Clase>)]) {
        for (tipo, tarea, clase) in cuales {
            assert_eq!(clase_de(tipo, tarea), *clase, "«{tarea}» ({tipo})");
        }
    }

    #[test]
    fn la_clase_de_agente_manda_si_dice_a_que_se_dedica() {
        salen(&[
            ("Explore", "Quejas de quien usa terminales", Some(Investigar)),
            ("Plan", "Pensar el esquema en vivo", Some(Planear)),
            ("code-reviewer", "Los cambios del carrito", Some(Revisar)),
            ("pr-review-toolkit:silent-failure-hunter", "Mira el carrito", Some(Revisar)),
            ("test-runner", "Arreglar el horario", Some(Probar)),
            // Uno que vale para todo no dice nada: se mira la tarea.
            ("general-purpose", "Arreglar el horario del sábado", Some(Programar)),
        ]);
    }

    #[test]
    fn en_espanol_sale_de_lo_que_se_le_pide() {
        salen(&[
            ("", "Comparar con OpenCode función a función", Some(Investigar)),
            ("", "Arreglar el horario del sábado", Some(Programar)),
            ("", "Pasar las pruebas de la tienda", Some(Probar)),
            ("", "Revisar los cambios del carrito", Some(Revisar)),
            ("", "Escribir la guía de inicio", Some(Escribir)),
            ("", "Dibujar el icono del pan", Some(Dibujar)),
            ("", "Diseño de la portada", Some(Dibujar)),
            ("", "Añadir el botón de pagar", Some(Programar)),
            ("", "Averiguar por qué tarda", Some(Investigar)),
            ("", "Plan para pasar a la versión 2", Some(Planear)),
        ]);
    }

    #[test]
    fn en_ingles_tambien() {
        salen(&[
            ("", "Find where prices are calculated", Some(Investigar)),
            ("", "Implement the login form", Some(Programar)),
            ("", "Review auth changes", Some(Revisar)),
            ("", "Run the checkout tests", Some(Probar)),
            ("", "Draft release notes", Some(Escribir)),
            ("", "Fix flaky test in cart", Some(Programar)),
            ("", "Design the settings page", Some(Dibujar)),
            ("", "Outline the migration", Some(Planear)),
        ]);
    }

    #[test]
    fn al_crear_algo_manda_lo_que_se_crea() {
        salen(&[
            ("", "Escribir las pruebas del pago", Some(Probar)),
            ("", "Write unit tests for the cart", Some(Probar)),
            ("", "Escribir la función que suma", Some(Programar)),
            ("", "Crear el icono de la tienda", Some(Dibujar)),
            ("", "Create the README", Some(Escribir)),
            ("", "Crear el carrito", Some(Programar)),
            ("", "Escribir a los clientes", Some(Escribir)),
        ]);
    }

    #[test]
    fn lo_que_no_esta_claro_se_queda_sin_categoria() {
        salen(&[
            ("", "Panadería, segunda parte", None),
            ("general-purpose", "", None),
            ("", "Problemas del horno", None),
            ("", "La planta de arriba", None),
            ("", "Mapas y listados", None),
            // Empiezan como otra cosa, pero no lo son.
            ("", "Checkout page", None),
            ("", "Logout", None),
            ("", "Cuenta de usuario", None),
        ]);
    }
}
