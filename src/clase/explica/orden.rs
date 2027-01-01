// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Una orden, trozo a trozo.

use super::letras::{Pieza, parte, sin_comillas};
use super::{Clase, Trozo};
use crate::clase::chuleta::{self, Ficha, Sueltos};
use crate::idioma::{di, t};

/// Palabras de la propia consola, de las que se usan para repetir y para decidir.
const DE_LA_CONSOLA: [(&str, &str); 16] = [
    ("for", "Repite lo que sigue una vez por cada cosa de la lista"),
    ("in", "Lo que sigue es la lista"),
    ("while", "Repite mientras se cumpla"),
    ("do", "Lo que se repite empieza aquí"),
    ("done", "Lo que se repite acaba aquí"),
    ("if", "Solo si se cumple"),
    ("then", "Entonces hace esto"),
    ("else", "Y si no, esto otro"),
    ("fi", "Aquí acaba lo del «si»"),
    ("read", "Lee una línea y la guarda en una variable"),
    ("exit", "Sale de la consola"),
    ("source", "Lee ese archivo en esta misma consola"),
    ("bg", "Sigue de fondo con lo que estaba parado"),
    ("fg", "Trae delante lo que está de fondo"),
    ("set", "Cambia cómo se porta la consola"),
    ("unset", "Quita una variable"),
];

const SIGNOS: [(&str, &str); 19] = [
    ("|", "Le pasa lo que sale de la orden de antes a la de después"),
    ("||", "Lo de después, solo si lo de antes ha ido mal"),
    ("&&", "Lo de después, solo si lo de antes ha ido bien"),
    (";", "Acaba una orden y empieza otra, haya ido bien o mal"),
    (";;", "Acaba una de las opciones"),
    ("&", "La deja de fondo, y puedes seguir escribiendo"),
    ("2>&1", "Junta los errores con lo demás que sale"),
    (">&2", "Lo manda por donde salen los errores"),
    ("1>&2", "Lo manda por donde salen los errores"),
    ("&>>", "Añade a ese archivo todo lo que sale, también los errores"),
    ("2>>", "Añade los errores a ese archivo"),
    ("<<<", "Le da ese texto como si lo escribieras"),
    ("&>", "Guarda en ese archivo todo lo que sale, también los errores"),
    ("2>", "Guarda los errores en ese archivo"),
    ("1>", "Guarda lo que sale en ese archivo; lo que hubiera se borra"),
    (">>", "Añade lo que sale al final de ese archivo"),
    ("<<", "Le da las líneas que siguen, hasta que sale esa palabra"),
    (">", "Guarda lo que sale en ese archivo; lo que hubiera se borra"),
    ("<", "Lee de ese archivo en vez del teclado"),
];

/// Sitios que salen en todas las clases.
const SITIOS: [(&str, &str); 21] = [
    ("/", "la raíz: de ahí cuelga todo"),
    (".", "la carpeta en la que estás"),
    ("./", "la carpeta en la que estás"),
    ("..", "la carpeta de encima"),
    ("~", "tu carpeta personal"),
    ("/dev/null", "un pozo sin fondo: lo que cae ahí se pierde"),
    ("/etc/passwd", "la lista de usuarios, que puede leer cualquiera"),
    ("/etc/shadow", "las contraseñas cifradas, que solo lee root"),
    ("/etc/group", "la lista de grupos"),
    ("/etc/hosts", "los nombres de máquinas puestos a mano"),
    ("/etc/crontab", "las tareas con hora de toda la máquina"),
    ("/etc/sudoers", "quién puede usar sudo, y para qué"),
    ("/tmp", "la carpeta de lo de usar y tirar, donde escribe cualquiera"),
    ("/home", "donde están las carpetas de los usuarios"),
    ("/root", "la carpeta personal de root"),
    ("/etc", "donde están los ajustes de la máquina"),
    ("/var/log", "donde la máquina apunta lo que pasa"),
    ("/proc", "lo que está en marcha ahora, visto como archivos"),
    ("/bin/bash", "la consola de siempre"),
    ("/bin/sh", "la consola más sencilla"),
    ("~/.ssh", "donde están tus llaves para entrar en otras máquinas"),
];

fn busca(en: &[(&str, &'static str)], nombre: &str) -> Option<&'static str> {
    en.iter().find(|(suyo, _)| *suyo == nombre).map(|(_, dice)| di(dice))
}

/// Si empieza por algo que se ejecuta: así no se explica como orden una frase cualquiera.
pub fn lo_parece(linea: &str) -> bool {
    parte(linea).iter().find_map(|pieza| match pieza {
        Pieza::Palabra(palabra) if !es_variable(palabra) => Some(palabra.clone()),
        _ => None,
    }).is_some_and(|palabra| {
        palabra.starts_with("./") || chuleta::de(nombre_de(&palabra)).is_some() || (palabra == "for" && linea.contains("do"))
    })
}

fn es_variable(palabra: &str) -> bool {
    palabra.split_once('=').is_some_and(|(nombre, _)| {
        !nombre.is_empty()
            && !nombre.starts_with(|letra: char| letra.is_ascii_digit())
            && nombre.chars().all(|letra| letra.is_ascii_alphanumeric() || letra == '_')
    })
}

/// `/usr/bin/cat` es `cat`.
fn nombre_de(palabra: &str) -> &str {
    if palabra.starts_with('/') { palabra.rsplit('/').next().unwrap_or(palabra) } else { palabra }
}

pub fn por_partes(linea: &str) -> Vec<Trozo> {
    let piezas = parte(linea);
    let mut trozos = vec![];
    let mut sigue = piezas.as_slice();
    while !sigue.is_empty() {
        let hasta = sigue.iter().position(acaba).unwrap_or(sigue.len());
        una(&sigue[..hasta], &mut trozos);
        if let Some(Pieza::Signo(signo)) = sigue.get(hasta) {
            trozos.push(Trozo::nuevo(Clase::Signo, signo.clone(), busca(&SIGNOS, signo).unwrap_or_default()));
        }
        sigue = &sigue[(hasta + 1).min(sigue.len())..];
    }
    trozos
}

/// Los signos tras los que empieza otra orden.
fn acaba(pieza: &Pieza) -> bool {
    matches!(pieza, Pieza::Signo(signo) if ["|", "||", "&&", ";", ";;", "&"].contains(&signo.as_str()))
}

/// Una orden sola, con lo que se le da y a dónde va lo que sale.
fn una(piezas: &[Pieza], trozos: &mut Vec<Trozo>) {
    let mut palabras: Vec<&str> = vec![];
    let mut van: Vec<Trozo> = vec![];
    let mut ix = 0;
    while ix < piezas.len() {
        match &piezas[ix] {
            Pieza::Palabra(palabra) => palabras.push(palabra),
            Pieza::Signo(signo) => {
                let dice = busca(&SIGNOS, signo).unwrap_or_default();
                let a_donde = match piezas.get(ix + 1) {
                    Some(Pieza::Palabra(donde)) if !signo.contains(">&") && signo != "1>&2" => {
                        ix += 1;
                        Some(donde)
                    }
                    _ => None,
                };
                van.push(match a_donde.map(String::as_str) {
                    Some("/dev/null") => {
                        let que = if signo.starts_with('2') { t!("Los errores no se ven: van") } else { t!("Lo que sale no se ve: va") };
                        Trozo::nuevo(Clase::Signo, format!("{signo}/dev/null"), t!("{que} a un pozo sin fondo"))
                    }
                    Some(donde) => Trozo::nuevo(Clase::Signo, format!("{signo} {donde}"), dice),
                    None => Trozo::nuevo(Clase::Signo, signo.clone(), dice),
                });
            }
        }
        ix += 1;
    }
    la_orden(&palabras, trozos);
    trozos.extend(van);
}

fn la_orden(palabras: &[&str], trozos: &mut Vec<Trozo>) {
    let mut palabras = palabras;
    // Lo de la consola va delante y puede haber varias: «do if …».
    while let Some((primera, resto)) = palabras.split_first() {
        if primera.starts_with('#') {
            return trozos.push(Trozo::nuevo(Clase::Parte, *primera, t!("Un comentario: la consola no le hace caso")));
        }
        if es_variable(primera) {
            let dice = if resto.is_empty() { t!("Guarda ese valor en una variable") } else { t!("Una variable, solo para esta orden") };
            trozos.push(Trozo::nuevo(Clase::Dato, *primera, dice));
        } else if let Some(dice) = busca(&DE_LA_CONSOLA, primera) {
            trozos.push(Trozo::nuevo(Clase::Orden, *primera, dice));
            if *primera == "for" && resto.len() > 2 && resto[1] == "in" {
                trozos.push(Trozo::nuevo(Clase::Dato, resto[0], t!("La variable que va tomando cada valor")));
                trozos.push(Trozo::nuevo(Clase::Dato, resto[1..].join(" "), con_lo_suyo(t!("La lista"), &resto[2..].join(" "))));
                return;
            }
            if !["do", "if", "then", "else", "while"].contains(primera) {
                trozos.extend(resto.iter().map(|dato| Trozo::nuevo(Clase::Dato, *dato, con_lo_suyo(t!("Lo que se le da"), dato))));
                return;
            }
        } else {
            break;
        }
        palabras = resto;
    }
    let Some((primera, resto)) = palabras.split_first() else { return };
    let Some(ficha) = chuleta::de(nombre_de(primera)) else {
        let dice = match *primera {
            suelto if suelto.starts_with("./") => t!("Ejecuta ese archivo, que está en esta carpeta").to_string(),
            largo if largo.starts_with('/') || largo.starts_with("~/") => t!("Ejecuta ese archivo").into(),
            otra => t!("No está en la chuleta. Mira «man {otra}», o pregúntaselo al profe"),
        };
        let clase = if primera.contains('/') { Clase::Orden } else { Clase::NoSe };
        trozos.push(Trozo::nuevo(clase, *primera, dice));
        // De una que no se conoce no se sabe qué es cada cosa: se dice junto, y no una por una.
        if !resto.is_empty() {
            trozos.push(Trozo::nuevo(Clase::Dato, resto.join(" "), t!("Lo que se le da")));
        }
        return;
    };
    let dice = if *primera == ficha.orden { di(ficha.hace).to_string() } else { t!("Es «{}»: {}", ficha.orden, en_minuscula(di(ficha.hace))) };
    trozos.push(Trozo::nuevo(Clase::Orden, *primera, dice));
    lo_que_se_le_da(ficha, resto, trozos);
}

fn lo_que_se_le_da(ficha: &Ficha, resto: &[&str], trozos: &mut Vec<Trozo>) {
    let mut sueltos: Vec<(usize, &str)> = vec![];
    let mut ix = 0;
    while ix < resto.len() {
        let palabra = resto[ix];
        ix += 1;
        if palabra == "-exec" {
            let hasta = resto[ix..].iter().position(|uno| ["\\;", "+", "';'"].contains(uno)).map_or(resto.len(), |n| ix + n);
            trozos.push(Trozo::nuevo(Clase::Opcion, "-exec", t!("Con cada uno que encuentra hace lo que sigue; {} es su nombre", "{}")));
            la_orden(&resto[ix..hasta], trozos);
            if let Some(fin) = resto.get(hasta) {
                trozos.push(Trozo::nuevo(Clase::Signo, *fin, t!("Aquí acaba lo que hace con cada uno")));
            }
            ix = hasta + 1;
            continue;
        }
        let subida = sueltos.is_empty().then(|| ficha.opcion(palabra)).flatten();
        if let Some((valor, dice)) = subida.or_else(|| palabra.starts_with(['-', '+']).then(|| ficha.opcion(palabra)).flatten()) {
            let suyo = valor.and_then(|valor| Some((valor, *resto.get(ix)?)));
            ix += usize::from(suyo.is_some());
            trozos.push(opcion(ficha, palabra, suyo, dice));
        } else if palabra.starts_with("--") && palabra.len() > 2 {
            trozos.push(larga(ficha, palabra));
        } else if palabra.len() > 1 && palabra.starts_with('-') {
            let falta = juntas(ficha, palabra, trozos);
            if let (Some((nombre, valor, dice)), Some(suyo)) = (falta, resto.get(ix)) {
                ix += 1;
                trozos.push(opcion(ficha, &nombre, Some((valor, suyo)), dice));
            }
        } else if ficha.sueltos == Sueltos::Orden {
            return la_orden(&resto[ix - 1..], trozos);
        } else {
            sueltos.push((trozos.len(), palabra));
            trozos.push(Trozo::nuevo(Clase::Dato, palabra, ""));
        }
    }
    let cuantos = sueltos.len();
    for (n, (donde, palabra)) in sueltos.into_iter().enumerate() {
        let que = match ficha.sueltos {
            Sueltos::Todos(que) => di(que),
            Sueltos::Primero(que, otro) => di(if n == 0 { que } else { otro }),
            Sueltos::Ultimo(que, otro) => if n + 1 == cuantos && cuantos > 1 { di(otro) } else { di(que) },
            Sueltos::Nada | Sueltos::Orden => t!("Lo que se le da"),
        };
        let permisos = (ficha.orden == "chmod" && n == 0).then(|| super::lineas::permisos(palabra)).flatten();
        trozos[donde].dice = permisos.unwrap_or_else(|| con_lo_suyo(que, palabra));
    }
}

/// Con lo que se le da detrás, si lleva algo.
fn opcion(ficha: &Ficha, nombre: &str, suyo: Option<(&str, &str)>, dice: &str) -> Trozo {
    let Some((_, valor)) = suyo else { return Trozo::nuevo(Clase::Opcion, nombre, dice) };
    let dice = match (ficha.orden, nombre) {
        ("find", "-perm") => {
            let suyos = super::lineas::permisos(valor.trim_start_matches(['-', '/'])).unwrap_or_default();
            match suyos.split_once(t!(". Además, ")) {
                // «-4000» pregunta solo por lo especial: de lo demás no dice nada.
                Some((_, especial)) if valor.ends_with("000") => t!("{dice}. Aquí: {especial}"),
                _ if suyos.is_empty() => dice.to_string(),
                _ => format!("{dice}. {suyos}"),
            }
        }
        _ => dice.to_string(),
    };
    Trozo::nuevo(Clase::Opcion, format!("{nombre} {valor}"), dice)
}

/// `--color=auto`, o una larga que no está en la chuleta.
fn larga(ficha: &Ficha, palabra: &str) -> Trozo {
    let nombre = palabra.split_once('=').map_or(palabra, |(nombre, _)| nombre);
    match (nombre, ficha.opcion(nombre)) {
        (_, Some((_, dice))) => Trozo::nuevo(Clase::Opcion, palabra, dice),
        ("--help", _) => Trozo::nuevo(Clase::Opcion, palabra, t!("Explica cómo se usa, y no hace nada más")),
        ("--version", _) => Trozo::nuevo(Clase::Opcion, palabra, t!("Dice qué versión es")),
        _ => no_se(ficha, palabra),
    }
}

fn no_se(ficha: &Ficha, palabra: &str) -> Trozo {
    Trozo::nuevo(Clase::NoSe, palabra, t!("Esta opción no está en la chuleta. Búscala en «man {}»", ficha.orden))
}

/// Varias en un solo guion: `-la` es `-l` y `-a`. Devuelve la última, si le falta lo que lleva detrás.
fn juntas(ficha: &Ficha, palabra: &str, trozos: &mut Vec<Trozo>) -> Option<(String, &'static str, &'static str)> {
    let letras = &palabra[1..];
    // `head -20`.
    if letras.chars().all(|letra| letra.is_ascii_digit()) {
        let dice = if ficha.orden == "kill" { t!("La señal que le manda") } else { t!("Cuántas") };
        trozos.push(Trozo::nuevo(Clase::Opcion, palabra, dice));
        return None;
    }
    let mut van: Vec<Trozo> = vec![];
    for (sitio, letra) in letras.char_indices() {
        let nombre = format!("-{letra}");
        let detras = &letras[sitio + letra.len_utf8()..];
        match ficha.opcion(&nombre) {
            Some((Some(valor), dice)) if detras.is_empty() => {
                trozos.append(&mut van);
                return Some((nombre, valor, dice));
            }
            // Pegado: `-p8080`, `-i:22`.
            Some((Some(valor), dice)) => {
                trozos.append(&mut van);
                let suyo = opcion(ficha, &nombre, Some((valor, detras)), dice);
                trozos.push(Trozo { texto: format!("{nombre}{detras}"), ..suyo });
                return None;
            }
            Some((None, dice)) => van.push(Trozo::nuevo(Clase::Opcion, nombre, dice)),
            None => {
                trozos.push(no_se(ficha, palabra));
                return None;
            }
        }
    }
    trozos.append(&mut van);
    None
}

fn en_minuscula(frase: &str) -> String {
    let mut letras = frase.chars();
    letras.next().map_or_else(String::new, |primera| primera.to_lowercase().chain(letras).collect())
}

/// Qué es, y además lo que se sepa de ello: un sitio conocido, un comodín, una variable.
fn con_lo_suyo(que: &str, palabra: &str) -> String {
    let dentro = sin_comillas(palabra);
    let sin_la_ultima = if dentro.len() > 1 { dentro.trim_end_matches('/') } else { dentro };
    if let Some(sitio) = busca(&SITIOS, dentro).or_else(|| busca(&SITIOS, sin_la_ultima)) {
        return format!("{que}: {sitio}");
    }
    // Entre comillas simples la consola no cambia nada.
    let entre_simples = palabra.starts_with('\'');
    let mas = if entre_simples {
        ""
    } else if let Some(resto) = dentro.strip_prefix("/dev/tcp/") {
        return match resto.split_once('/') {
            Some((maquina, puerto)) => t!("{que}: una conexión con {maquina}, en el puerto {puerto}"),
            None => que.to_string(),
        };
    } else if palabra.contains("$(") || palabra.starts_with('`') {
        t!("Lo de dentro se ejecuta antes, y aquí se pone lo que sale")
    } else if dentro.contains('$') {
        t!("Lo que empieza por $ se cambia por lo que vale esa variable")
    } else if !palabra.starts_with('"') && dentro.contains('*') {
        t!("El * vale por cualquier cosa")
    } else if !palabra.starts_with('"') && dentro.contains('{') && dentro.contains("..") {
        t!("Las llaves se cambian por todos los números de en medio")
    } else {
        ""
    };
    if mas.is_empty() { que.to_string() } else { format!("{que}. {mas}") }
}
