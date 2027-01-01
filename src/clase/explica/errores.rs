// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los errores que salen en las primeras clases: quién se queja, de qué y qué mirar.

use crate::idioma::{di, t};
use super::{Clase, Trozo};

struct Error {
    /// En minúsculas, y en los idiomas en los que puede salir.
    dice: &'static [&'static str],
    significa: &'static str,
    mira: &'static str,
}

/// Lo más concreto, antes: «Permission denied (publickey)» también es «Permission denied».
const ERRORES: &[Error] = &[
    Error {
        dice: &["no se reconoce como", "is not recognized as"],
        significa: "Windows no conoce esa orden",
        mira: "¿Estás en la terminal de Windows y querías la de Linux? Entra antes en tu máquina con ssh",
    },
    Error {
        dice: &["command not found", "orden no encontrada", "no se encontró la orden"],
        significa: "No hay ningún programa que se llame así",
        mira: "Mira si está bien escrito. Si lo está, puede que no esté instalado: «which» te lo dice",
    },
    Error {
        dice: &["permission denied (publickey", "permiso denegado (publickey"],
        significa: "Esa máquina solo deja entrar con llave, y la tuya no le vale",
        mira: "Mira si le estás dando la llave buena con -i, y si el usuario es el que toca",
    },
    Error {
        dice: &["unprotected private key file", "permissions 0"],
        significa: "Tu llave la puede leer más gente, y ssh no se fía",
        mira: "Déjala solo para ti con «chmod 600» y el nombre de la llave",
    },
    Error {
        dice: &["permission denied, please try again", "permiso denegado, por favor"],
        significa: "El usuario o la contraseña no son",
        mira: "Mientras escribes la contraseña no se ve nada, pero sí cuenta. Revisa también el usuario",
    },
    Error {
        dice: &["permission denied", "permiso denegado", "acceso denegado", "access is denied"],
        significa: "Tu usuario no tiene permiso para eso",
        mira: "Mira de quién es y qué permisos tiene con «ls -l», y quién eres tú con «id»",
    },
    Error {
        dice: &["operation not permitted", "operación no permitida"],
        significa: "Eso solo lo puede hacer el dueño o root",
        mira: "Si eres root y tampoco te deja, mira si tiene el atributo i con «lsattr»",
    },
    Error {
        dice: &["no such file or directory", "no existe el archivo o el directorio", "no existe el fichero o el directorio"],
        significa: "Ese archivo o esa carpeta no está ahí",
        mira: "Mira en qué carpeta estás con «pwd» y qué hay con «ls». Una mayúscula de más también cuenta",
    },
    Error {
        dice: &["is not in the sudoers file", "no está en el archivo sudoers", "no está en el fichero sudoers", "may not run sudo"],
        significa: "Ese usuario no puede usar sudo",
        mira: "Entra con otro que sí pueda. En tu máquina, root puede darle permiso",
    },
    Error {
        dice: &["connection refused", "conexión rehusada", "conexión rechazada"],
        significa: "La máquina está, pero en ese puerto no escucha nadie",
        mira: "Mira si el puerto es ese y si el servicio está en marcha: «ss -nltp» en la otra máquina",
    },
    Error {
        dice: &["connection timed out", "expiró el tiempo de conexión", "timed out"],
        significa: "Nadie ha contestado",
        mira: "Mira la IP, si la máquina está encendida y si estáis en la misma red. También puede ser un cortafuegos",
    },
    Error {
        dice: &["no route to host", "no hay ninguna ruta hasta el", "network is unreachable", "la red es inaccesible"],
        significa: "No hay camino hasta esa máquina",
        mira: "Mira tu red con «ip a»: puede que no estéis en la misma, o que la máquina esté apagada",
    },
    Error {
        dice: &["could not resolve host", "name or service not known", "temporary failure in name resolution", "nombre o servicio desconocido"],
        significa: "No sabe qué IP tiene ese nombre",
        mira: "Mira si está bien escrito. Prueba con la IP, o con «ping 8.8.8.8» para ver si hay internet",
    },
    Error {
        dice: &["host key verification failed", "remote host identification has changed"],
        significa: "La máquina no es la misma que la última vez que entraste en esa IP",
        mira: "Si la has vuelto a montar, es normal: se olvida la de antes con «ssh-keygen -R» y la IP. Si no, para y mira",
    },
    Error {
        dice: &["not a directory", "no es un directorio"],
        significa: "Eso es un archivo, y esperaba una carpeta",
        mira: "Mira qué es con «ls -l»: si empieza por d, es una carpeta",
    },
    Error {
        dice: &["is a directory", "es un directorio"],
        significa: "Eso es una carpeta, y esperaba un archivo",
        mira: "Para ver lo que lleva, «ls». Para copiarla o borrarla entera hace falta -r",
    },
    Error {
        dice: &["directory not empty", "el directorio no está vacío"],
        significa: "Esa carpeta aún lleva algo dentro",
        mira: "Mira qué hay con «ls -la»: puede ser un archivo oculto",
    },
    Error {
        dice: &["file exists", "el archivo ya existe", "el fichero ya existe"],
        significa: "Ya hay algo que se llama así",
        mira: "Mira qué es con «ls -l» antes de quitarlo",
    },
    Error {
        dice: &["unable to locate package", "no se ha podido localizar el paquete"],
        significa: "No encuentra ningún programa con ese nombre para instalar",
        mira: "Pon al día la lista con «sudo apt update» y mira si el nombre es ese con «apt search»",
    },
    Error {
        dice: &["could not get lock", "no se pudo bloquear", "unable to acquire the dpkg"],
        significa: "Otro programa está instalando algo ahora mismo",
        mira: "Espera un poco: suele ser la puesta al día de la propia máquina",
    },
    Error {
        dice: &["address already in use", "la dirección ya se está usando"],
        significa: "Ese puerto ya lo tiene otro programa",
        mira: "Mira cuál con «ss -nltp», o usa otro puerto",
    },
    Error {
        dice: &["unexpected end of file", "unexpected eof while looking for matching", "no se ha encontrado la comilla"],
        significa: "Falta cerrar algo: unas comillas, un paréntesis o un «done»",
        mira: "Cuenta las comillas: tienen que ir de dos en dos",
    },
    Error {
        dice: &["syntax error near unexpected token", "error sintáctico", "syntax error"],
        significa: "La consola no entiende cómo está escrito",
        mira: "Mira justo antes de lo que nombra: suele sobrar o faltar un signo o un espacio",
    },
    Error {
        dice: &["unrecognized option", "invalid option", "opción inválida", "opción no reconocida", "unknown option"],
        significa: "Esa orden no tiene esa opción",
        mira: "Mira las que tiene con --help o en su manual, con «man»",
    },
    Error {
        dice: &["missing operand", "falta un operando", "falta un argumento", "missing argument"],
        significa: "A la orden le falta algo: un archivo, un nombre…",
        mira: "Mira cómo se escribe con --help",
    },
    Error {
        dice: &["exec format error", "cannot execute binary file", "no se puede ejecutar el fichero binario"],
        significa: "Ese programa es para otra clase de procesador, o no es un programa",
        mira: "Mira qué es con «file» y cómo es la máquina con «uname -m»",
    },
    Error {
        dice: &["no space left on device", "no queda espacio en el dispositivo"],
        significa: "El disco está lleno",
        mira: "Mira cuál con «df -h», y qué ocupa tanto con «du -sh *»",
    },
    Error {
        dice: &["read-only file system", "sistema de archivos de solo lectura"],
        significa: "En ese disco solo se puede leer",
        mira: "Mira cómo está puesto con «mount»",
    },
    Error {
        dice: &["segmentation fault", "violación de segmento"],
        significa: "El programa ha tocado una parte de la memoria que no era suya, y se ha cerrado",
        mira: "Es un fallo del programa, o de lo que le has dado",
    },
    Error {
        dice: &["port 22: ", "connection closed by", "connection reset by peer"],
        significa: "La otra máquina ha cortado",
        mira: "Mira si el servicio está en marcha y si deja entrar a ese usuario",
    },
];

fn cual(linea: &str) -> Option<&'static Error> {
    let linea = linea.to_lowercase();
    ERRORES.iter().find(|error| error.dice.iter().any(|dice| linea.contains(dice)))
}

/// Si en lo pegado hay alguno, aunque no sea de los de la lista.
pub fn parece_error(texto: &str) -> bool {
    const SUENA: [&str; 7] = ["error", "failed", "falló", "cannot ", "denied", "traceback", "no se puede"];
    texto.lines().any(|linea| cual(linea).is_some() || SUENA.iter().any(|suena| linea.to_lowercase().contains(suena)))
}

/// Quién se queja, de qué, qué significa y qué mirar.
pub fn por_partes(linea: &str) -> Option<Vec<Trozo>> {
    let error = cual(linea)?;
    let mut trozos = vec![];
    // «ls: cannot access 'nota': No such file or directory».
    if let Some((quien, resto)) = linea.split_once(": ").filter(|(quien, _)| !quien.contains(' ') && !quien.is_empty()) {
        let quien = quien.trim_start_matches('-');
        trozos.push(Trozo::nuevo(Clase::Parte, quien, t!("Quién se queja")));
        trozos.push(Trozo::nuevo(Clase::Parte, resto, di(error.significa)));
    } else {
        trozos.push(Trozo::nuevo(Clase::Parte, linea, di(error.significa)));
    }
    trozos.push(Trozo::nuevo(Clase::Mira, t!("Qué mirar"), di(error.mira)));
    Some(trozos)
}
