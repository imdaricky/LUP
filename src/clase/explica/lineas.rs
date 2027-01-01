// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Las líneas que no son una orden y salen en las primeras clases: los permisos de `ls -l`, las tareas de cron, los
//! usuarios de `/etc/passwd`. Y lo que pone la consola delante de lo que se escribe.

use crate::idioma::{di, t};
use super::{Clase, Trozo, errores};

/// La línea por partes, si es de las que se conocen. `None` si puede ser una orden.
pub fn de_otra_cosa(linea: &str) -> Option<Vec<Trozo>> {
    let limpia = linea.trim();
    de_ls(limpia).or_else(|| de_cron(limpia)).or_else(|| de_passwd(limpia)).or_else(|| errores::por_partes(limpia))
}

/// Lo que se ha escrito, sin lo que la consola pone delante: «ana@kali:~$ ls» es «ls». `None` si no lleva nada suyo.
pub fn sin_lo_de_delante(linea: &str) -> Option<&str> {
    let linea = linea.trim_start();
    let tras = |donde: usize| Some(linea[donde..].trim()).filter(|orden| !orden.is_empty());
    if let Some(resto) = linea.strip_prefix("PS ") {
        return resto.find("> ").and_then(|fin| tras(3 + fin + 2));
    }
    for marca in ["└─$ ", "└─# ", "╰─$ ", "╰─# ", "❯ ", "➜ ", "$ ", "# "] {
        // «# algo» suelto es un comentario, pero pegado de una consola es root: aquí vale más lo segundo si se conoce.
        if let Some(resto) = linea.strip_prefix(marca) {
            let conocida = marca != "# " || super::orden::lo_parece(resto);
            return Some(resto.trim()).filter(|orden| conocida && !orden.is_empty());
        }
    }
    // «ana@kali:~/clase$ », «[ana@kali ~]$ », «root@1f2e:/# ».
    let fin = ["$ ", "# ", "% "].iter().filter_map(|signo| linea.find(signo)).min()?;
    let delante = &linea[..fin];
    let de_consola = delante.contains('@') && !delante.contains(['"', '\'', '|']) && delante.split_whitespace().count() <= 3;
    let sencilla = ["bash-", "sh-"].iter().any(|uno| delante.starts_with(uno)) && !delante.contains(' ');
    (de_consola || sencilla).then(|| tras(fin + 2)).flatten()
}

fn nombra(n: u32) -> &'static str {
    match n {
        0 => t!("nada"),
        1 => t!("ejecutar"),
        2 => t!("escribir"),
        3 => t!("escribir y ejecutar"),
        4 => t!("leer"),
        5 => t!("leer y ejecutar"),
        6 => t!("leer y escribir"),
        _ => t!("leer, escribir y ejecutar"),
    }
}

/// `750`, `4755` o `u+x`, dicho con palabras.
pub fn permisos(modo: &str) -> Option<String> {
    let cifras: Vec<u32> = modo.chars().map(|letra| letra.to_digit(8)).collect::<Option<_>>().unwrap_or_default();
    if let [especial @ .., dueno, grupo, demas] = cifras.as_slice()
        && especial.len() <= 1
    {
        let normales =
            t!("El dueño puede {}; el grupo, {}; los demás, {}", nombra(*dueno), nombra(*grupo), nombra(*demas));
        let mas = especial.first().map_or(String::new(), |n| {
            let suyos = [
                (4, t!("se ejecuta con los permisos de su dueño (SUID)")),
                (2, t!("se ejecuta con los de su grupo (SGID)")),
                (1, t!("en esa carpeta cada uno solo borra lo suyo (sticky bit)")),
            ];
            let dichos: Vec<&str> = suyos.iter().filter(|(cual, _)| n & cual != 0).map(|(_, dice)| *dice).collect();
            if dichos.is_empty() { String::new() } else { t!(". Además, {}", dichos.join(", y ")) }
        });
        return Some(format!("{normales}{mas}"));
    }
    con_letras(modo)
}

/// `u+x,go-w`.
fn con_letras(modo: &str) -> Option<String> {
    let mut dichos = vec![];
    for trozo in modo.split(',') {
        let signo = trozo.find(['+', '-', '='])?;
        let (quien, resto) = trozo.split_at(signo);
        let (hace, que) = (resto.chars().next()?, &resto[1..]);
        if !quien.chars().all(|letra| "ugoa".contains(letra)) || que.is_empty() || !que.chars().all(|letra| "rwxst".contains(letra)) {
            return None;
        }
        let junta = |letras: &str, nombra: fn(char) -> &'static str| {
            let dichos: Vec<&str> = letras.chars().map(nombra).collect();
            match dichos.as_slice() {
                [antes @ .., ultimo] if !antes.is_empty() => t!("{} y {ultimo}", antes.join(", ")),
                otros => otros.concat(),
            }
        };
        let a_quien = if quien.is_empty() { t!("todos").to_string() } else {
            junta(quien, |letra| match letra {
                'u' => t!("el dueño"),
                'g' => t!("el grupo"),
                'o' => t!("los demás"),
                _ => t!("todos"),
            })
        };
        let permiso = junta(que, |letra| match letra {
            'r' => t!("leer"),
            'w' => t!("escribir"),
            'x' => t!("ejecutar"),
            's' => t!("ejecutarlo con los permisos del dueño o del grupo"),
            _ => t!("que cada uno solo borre lo suyo"),
        });
        let verbo = match hace {
            '+' => t!("Añade"),
            '-' => t!("Quita"),
            _ => t!("Deja solo"),
        };
        dichos.push(t!("{verbo} el permiso de {permiso} para {a_quien}"));
    }
    Some(dichos.join(". "))
}

/// Las tres letras de uno: `rwx`, `r-x`, `rws`.
fn tres(letras: &str) -> String {
    let n = letras.chars().zip([4, 2, 1]).filter(|(letra, _)| !['-', 'S', 'T'].contains(letra)).map(|(_, vale)| vale).sum();
    let especial = match letras.chars().last() {
        Some('s' | 'S') => t!(". La s: se ejecuta con los permisos de quien lo tiene, no con los de quien lo abre"),
        Some('t' | 'T') => t!(". La t: en esta carpeta cada uno solo borra lo suyo"),
        _ => "",
    };
    let puede = if n == 0 { t!("No pueden nada").to_string() } else { t!("Pueden {}", nombra(n)) };
    format!("{puede}{especial}")
}

/// Una línea de `ls -l`, o solo sus diez primeras letras.
fn de_ls(linea: &str) -> Option<Vec<Trozo>> {
    let mut palabras = linea.split_whitespace();
    let modo = palabras.next()?;
    let letras = modo.trim_end_matches(['+', '.', '@']);
    let clase = letras.chars().next()?;
    let suyas = letras.len() == 10
        && "-dlcbps".contains(clase)
        && letras[1..].chars().enumerate().all(|(n, letra)| match n % 3 {
            0 => "r-".contains(letra),
            1 => "w-".contains(letra),
            _ => "x-sStT".contains(letra),
        });
    if !suyas {
        return None;
    }
    let es = match clase {
        'd' => t!("Es una carpeta"),
        'l' => t!("Es un enlace a otro sitio"),
        'c' | 'b' => t!("Es un aparato, como un disco o un teclado"),
        'p' | 's' => t!("Es un conducto entre programas"),
        _ => t!("Es un archivo"),
    };
    let parte = |texto: &str, dice: String| Trozo::nuevo(Clase::Parte, texto, dice);
    let mut trozos = vec![
        parte(&letras[..1], es.into()),
        parte(&letras[1..4], t!("Su dueño. {}", tres(&letras[1..4]).replace(t!("No pueden"), t!("No puede")).replace(t!("Pueden"), t!("Puede")))),
        parte(&letras[4..7], t!("Su grupo. {}", tres(&letras[4..7]))),
        parte(&letras[7..10], t!("Los demás. {}", tres(&letras[7..10]))),
    ];
    let resto: Vec<&str> = palabras.collect();
    if let [enlaces, dueno, grupo, tamano, mes, dia, hora, nombre @ ..] = resto.as_slice()
        && enlaces.parse::<u32>().is_ok()
    {
        trozos.push(parte(enlaces, t!("Cuántos nombres tiene en el disco").into()));
        trozos.push(parte(dueno, t!("De quién es").into()));
        trozos.push(parte(grupo, t!("De qué grupo es").into()));
        trozos.push(parte(tamano, t!("Lo que ocupa, en bytes si no dice otra cosa").into()));
        trozos.push(parte(&format!("{mes} {dia} {hora}"), t!("Cuándo cambió por última vez").into()));
        if !nombre.is_empty() {
            let dice = if nombre.contains(&"->") { t!("Cómo se llama y, tras la flecha, a dónde lleva") } else { t!("Cómo se llama") };
            trozos.push(parte(&nombre.join(" "), dice.into()));
        }
    }
    Some(trozos)
}

const MESES: [&str; 12] =
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
const DIAS: [&str; 8] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];

/// Una línea de cron: cinco sitios y la orden. En las de la máquina entera va un usuario en medio.
fn de_cron(linea: &str) -> Option<Vec<Trozo>> {
    if let Some(resto) = linea.strip_prefix('@') {
        let (cuando, orden) = resto.split_once(char::is_whitespace)?;
        let dice = match cuando {
            "reboot" => t!("Cada vez que se enciende la máquina"),
            "hourly" => t!("Cada hora"),
            "daily" | "midnight" => t!("Cada día, a medianoche"),
            "weekly" => t!("Cada semana"),
            "monthly" => t!("Cada mes"),
            "yearly" | "annually" => t!("Cada año"),
            _ => return None,
        };
        let mut trozos = vec![Trozo::nuevo(Clase::Parte, format!("@{cuando}"), dice)];
        trozos.extend(la_tarea(orden.trim()));
        return Some(trozos);
    }
    let mut resto = linea;
    let mut sitios = vec![];
    for _ in 0..5 {
        resto = resto.trim_start();
        let (sitio, sigue) = resto.split_once(char::is_whitespace)?;
        let vale = sitio.chars().all(|letra| letra.is_ascii_alphanumeric() || "*/,-".contains(letra))
            && sitio.contains(|letra: char| letra == '*' || letra.is_ascii_digit());
        if !vale {
            return None;
        }
        sitios.push(sitio);
        resto = sigue;
    }
    // Cinco números seguidos también los hay en otras partes: que al menos uno sea de los de cron.
    if !sitios.iter().any(|sitio| sitio.contains('*')) || resto.trim().is_empty() {
        return None;
    }
    let dicen = [
        dicho(sitios[0], t!("Cada minuto"), t!("En el minuto"), t!("minutos"), &[]),
        dicho(sitios[1], t!("Cada hora"), t!("A la hora"), t!("horas"), &[]),
        dicho(sitios[2], t!("Cada día del mes"), t!("El día"), t!("días"), &[]),
        dicho(sitios[3], t!("Cada mes"), t!("En"), t!("meses"), &MESES),
        dicho(sitios[4], t!("Cualquier día de la semana"), t!("Solo los"), t!("días de la semana"), &DIAS),
    ];
    let mut trozos: Vec<Trozo> =
        sitios.iter().zip(dicen).map(|(sitio, dice)| Trozo::nuevo(Clase::Parte, *sitio, dice)).collect();
    trozos.extend(la_tarea(resto.trim()));
    Some(trozos)
}

fn dicho(sitio: &str, siempre: &str, en: &str, cada: &str, nombres: &[&'static str]) -> String {
    // Los meses se cuentan desde uno y los días de la semana desde cero.
    let nombra = |n: &str| match n.parse::<usize>() {
        Ok(n) if nombres.len() == 12 => nombres.get(n.wrapping_sub(1)).map_or_else(|| n.to_string(), |mes| di(mes).to_string()),
        Ok(n) => nombres.get(n).map_or_else(|| n.to_string(), |dia| di(dia).to_string()),
        Err(_) => n.to_string(),
    };
    match sitio.split_once('/') {
        Some(("*", n)) => return t!("Cada {n} {cada}"),
        Some((entre, n)) => return t!("Cada {n} {cada}, entre {}", entre.replace('-', t!(" y "))),
        None if sitio == "*" => return siempre.to_string(),
        None => {}
    }
    if let Some((de, a)) = sitio.split_once('-').filter(|_| !sitio.contains(',')) {
        let que = if nombres.is_empty() { t!("{}{} de", cada[..1].to_uppercase(), &cada[1..]) } else { t!("De").into() };
        return format!("{que} {} a {}", nombra(de), nombra(a));
    }
    let dichos: Vec<String> = sitio
        .split(',')
        .map(|uno| uno.split_once('-').map_or_else(|| nombra(uno), |(de, a)| t!("de {} a {}", nombra(de), nombra(a))))
        .collect();
    format!("{en} {}", dichos.join(", "))
}

/// Lo que se ejecuta y, si lo lleva, con qué usuario.
fn la_tarea(orden: &str) -> Vec<Trozo> {
    let (primera, resto) = orden.split_once(char::is_whitespace).unwrap_or((orden, ""));
    let es_un_nombre = !resto.trim().is_empty()
        && !super::orden::lo_parece(primera)
        && primera.chars().all(|letra| letra.is_ascii_lowercase() || letra.is_ascii_digit() || "_-".contains(letra));
    if es_un_nombre {
        let mut trozos = vec![Trozo::nuevo(Clase::Parte, primera, t!("Con qué usuario se ejecuta"))];
        trozos.extend(super::orden::por_partes(resto.trim()));
        return trozos;
    }
    super::orden::por_partes(orden)
}

/// Una línea de `/etc/passwd`.
fn de_passwd(linea: &str) -> Option<Vec<Trozo>> {
    let partes: Vec<&str> = linea.split(':').collect();
    let [nombre, clave, numero, grupo, datos, carpeta, consola] = partes.as_slice() else { return None };
    let bien = numero.parse::<u32>().is_ok() && grupo.parse::<u32>().is_ok() && carpeta.starts_with('/');
    if !bien || nombre.contains(char::is_whitespace) {
        return None;
    }
    let parte = |texto: &str, dice: &str| Trozo::nuevo(Clase::Parte, if texto.is_empty() { t!("(vacío)") } else { texto }, dice);
    let entra = !consola.ends_with("nologin") && !consola.ends_with("false");
    Some(vec![
        parte(nombre, t!("El usuario")),
        parte(clave, if *clave == "x" { t!("Su contraseña está en otro archivo, /etc/shadow") } else { t!("Su contraseña, o nada") }),
        parte(numero, if *numero == "0" { t!("Su número. El 0 puede con todo") } else { t!("Su número de usuario") }),
        parte(grupo, t!("El número de su grupo principal")),
        parte(datos, t!("Su nombre completo y otros datos")),
        parte(carpeta, t!("Su carpeta personal")),
        parte(consola, if entra { t!("La consola que se le abre al entrar") } else { t!("Con esta no puede entrar: es un usuario de un servicio") }),
    ])
}
