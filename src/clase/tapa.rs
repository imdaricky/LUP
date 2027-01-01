// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Tapar las claves de lo que se guarda y de lo que se le enseña al profe. Se hace siempre antes, y no las pilla todas:
//! por eso se avisa donde se usa.
//!
//! En los chats de siempre se tapa solo lo que es una clave sin duda (`enlace::secretos`), por no estropear el código que se
//! lee. Esto es una terminal: se tapa también lo que lo parece.

/// Lo que se ve en su lugar.
pub const TAPADO: &str = "[tapado]";

/// Se dice donde se guarda y donde se manda.
pub const AVISO: &str = "Las claves se tapan solas, pero no las pilla todas: mira lo que guardas.";

/// Nombres tras los que va una clave, en minúsculas.
const NOMBRES: [&str; 16] = [
    "password", "passwd", "passphrase", "contraseña", "contrasena", "clave", "secret", "secreto", "token", "api_key",
    "apikey", "api-key", "access_key", "access-key", "pwd", "pass",
];

/// Cómo empiezan las de los servicios de siempre.
const MARCAS: [&str; 14] = [
    "sk-", "ghp_", "gho_", "ghs_", "github_pat_", "glpat-", "xoxb-", "xoxp-", "AKIA", "ASIA", "AIza", "hf_", "eyJ", "ya29.",
];

/// Opciones a las que se les da una contraseña, y en qué órdenes.
const OPCIONES: [(&str, &[&str]); 6] = [
    ("-p", &["sshpass", "mysql", "mysqldump", "hydra", "crackmapexec", "netexec", "nxc", "evil-winrm", "mongo", "redis-cli"]),
    ("-a", &["redis-cli"]),
    ("-P", &["hydra"]),
    ("-w", &["ldapsearch", "rpcclient"]),
    ("-passin", &["openssl"]),
    ("-k", &["openssl"]),
];

/// Usuario y contraseña juntos, separados por dos puntos o por un tanto por ciento.
const JUNTOS: [(&str, &[&str]); 3] = [("-u", &["curl", "wget"]), ("-U", &["smbclient", "rpcclient", "smbmap"]), ("--user", &["curl"])];

/// El texto sin sus claves, y cuántas se han tapado.
pub fn tapa(texto: &str) -> (String, usize) {
    let mut cuantas = 0;
    let mut tapado = String::with_capacity(texto.len());
    let mut en_una_llave = false;
    for linea in texto.split_inclusive('\n') {
        let (dicho, salto) = linea.strip_suffix('\n').map_or((linea, ""), |dicho| (dicho, "\n"));
        // Una llave entera, de la primera raya a la última.
        if en_una_llave {
            en_una_llave = !dicho.contains("-----END");
            continue;
        }
        if dicho.contains("-----BEGIN") && dicho.contains("PRIVATE KEY") {
            en_una_llave = !dicho.contains("-----END");
            cuantas += 1;
            tapado.push_str(TAPADO);
            tapado.push_str(salto);
            continue;
        }
        tapado.push_str(&de_una_linea(dicho, &mut cuantas));
        tapado.push_str(salto);
    }
    (tapado, cuantas)
}

fn de_una_linea(linea: &str, cuantas: &mut usize) -> String {
    let palabras = con_sus_huecos(linea);
    let ordenes: Vec<&str> =
        palabras.iter().map(|(palabra, _)| palabra.rsplit('/').next().unwrap_or(palabra)).collect();
    let mut dicho = String::with_capacity(linea.len());
    // La siguiente palabra es una clave, diga lo que diga.
    let mut sigue = false;
    for (ix, (palabra, hueco)) in palabras.iter().enumerate() {
        let va = |opciones: &[(&str, &[&str])], con: &str| {
            opciones.iter().any(|(opcion, de)| *opcion == con && ordenes[..ix].iter().any(|orden| de.contains(orden)))
        };
        let separa = |palabra: &str| ["=", ":", "es:", "is:", "->", "=>"].contains(&palabra);
        let nueva = if sigue && !palabra.is_empty() {
            sigue = separa(palabra);
            if sigue { None } else { Some(con_sus_comillas(palabra)) }
        } else if es_nombre_de_clave(palabra) && palabras.get(ix + 1).is_some_and(|(que, _)| separa(que)) {
            // «La contraseña es: …», «$clave = …».
            sigue = true;
            None
        } else if ix > 0 && va(&JUNTOS, palabras[ix - 1].0) {
            tras_el_separador(palabra)
        } else if va(&OPCIONES, palabra) {
            sigue = true;
            None
        } else if let Some(opcion) = OPCIONES.iter().map(|(opcion, _)| *opcion).find(|opcion| {
            // Pegada: `mysql -pClave`.
            opcion.len() == 2 && palabra.len() > 2 && palabra.starts_with(opcion) && va(&OPCIONES, opcion)
        }) {
            Some(format!("{opcion}{TAPADO}"))
        } else {
            let (suya, queda) = una(palabra);
            sigue = queda;
            suya
        };
        match nueva {
            Some(nueva) => {
                *cuantas += 1;
                dicho.push_str(&nueva);
            }
            None => dicho.push_str(palabra),
        }
        dicho.push_str(hueco);
    }
    dicho
}

/// Cada palabra y los espacios que lleva detrás.
fn con_sus_huecos(linea: &str) -> Vec<(&str, &str)> {
    let mut palabras = vec![];
    let mut resto = linea;
    while !resto.is_empty() {
        let fin = resto.find(char::is_whitespace).unwrap_or(resto.len());
        let (palabra, sigue) = resto.split_at(fin);
        let hueco = sigue.find(|letra: char| !letra.is_whitespace()).unwrap_or(sigue.len());
        palabras.push((palabra, &sigue[..hueco]));
        resto = &sigue[hueco..];
    }
    palabras
}

/// Lo tapado, con las comillas y lo que cerrara.
fn con_sus_comillas(palabra: &str) -> String {
    let abre = palabra.chars().next().filter(|letra| ['"', '\''].contains(letra)).map(String::from).unwrap_or_default();
    let dentro = &palabra[abre.len()..];
    let cierra = &dentro[dentro.trim_end_matches(['"', '\'', ',', ';', '}', '&']).len()..];
    format!("{abre}{TAPADO}{cierra}")
}

fn tras_el_separador(palabra: &str) -> Option<String> {
    let sitio = palabra.find([':', '%'])?;
    (sitio + 1 < palabra.len()).then(|| format!("{}{TAPADO}", &palabra[..=sitio]))
}

/// Una palabra suelta. Con ella, si lo que viene detrás es la clave.
fn una(palabra: &str) -> (Option<String>, bool) {
    // `clave=…`, `"token":"…"`, `--password=…`, `password:`.
    if let Some(sitio) = palabra.find(['=', ':']) {
        let (nombre, valor) = (&palabra[..sitio], &palabra[sitio + 1..]);
        if es_nombre_de_clave(nombre) {
            let valor = valor.trim_start_matches(['=', ':']);
            return match valor {
                "" | "\"" | "'" => (None, true),
                _ => (Some(format!("{}{}", &palabra[..palabra.len() - valor.len()], con_sus_comillas(valor))), false),
            };
        }
    }
    let trozos = por_trozos(palabra);
    if trozos.0.is_some() || trozos.1 {
        return trozos;
    }
    if palabra.starts_with("--") && es_nombre_de_clave(palabra) {
        return (None, true);
    }
    if ["bearer", "basic", "ntlm"].contains(&palabra.to_lowercase().as_str()) {
        return (None, true);
    }
    // `https://ana:clave@casa.es`.
    if let Some((antes, resto)) = palabra.split_once("://")
        && let Some((quien, casa)) = resto.split_once('@')
        && let Some((usuario, clave)) = quien.split_once(':')
        && !clave.is_empty()
    {
        return (Some(format!("{antes}://{usuario}:{TAPADO}@{casa}")), false);
    }
    // `ana:$6$…:` y `root:x:…:aad3b…:`, las de /etc/shadow y las de Windows.
    if palabra.contains("$") && ["$1$", "$2", "$5$", "$6$", "$y$", "$krb5"].iter().any(|marca| palabra.contains(marca)) && palabra.len() > 20 {
        let desde = palabra.find('$').unwrap_or(0);
        let hasta = palabra[desde..].find(':').map_or(palabra.len(), |fin| desde + fin);
        return (Some(format!("{}{TAPADO}{}", &palabra[..desde], &palabra[hasta..])), false);
    }
    // Las banderas de los retos: publicarlas está prohibido casi en todas partes.
    if let Some(abre) = palabra.find('{')
        && palabra.ends_with('}')
        && ["HTB", "THM", "FLAG", "CTF", "flag", "picoCTF", "hack4u"].contains(&palabra[..abre].trim_start_matches(['"', '\'']))
    {
        return (Some(format!("{}{{{TAPADO}}}", &palabra[..abre])), false);
    }
    let pelada = palabra.trim_matches(|letra: char| "\"',;()[]<>".contains(letra));
    let de_servicio = pelada.len() >= 16 && MARCAS.iter().any(|marca| pelada.starts_with(marca));
    if de_servicio || parece_clave(pelada) {
        return (Some(palabra.replacen(pelada, TAPADO, 1)), false);
    }
    (None, false)
}

/// `{"user":"ana","token":"…"}`, `?user=ana&token=…`: varios nombres en la misma palabra.
fn por_trozos(palabra: &str) -> (Option<String>, bool) {
    let (mut dicho, mut hay, mut sigue) = (String::with_capacity(palabra.len()), false, false);
    for trozo in palabra.split_inclusive(['{', ',', ';', '?', '&']) {
        let (nombre, valor) = trozo.split_at(trozo.find(['=', ':']).map_or(trozo.len(), |sitio| sitio + 1));
        sigue = nombre.strip_suffix(['=', ':']).is_some_and(es_nombre_de_clave);
        if sigue && !valor.trim_matches(['"', '\'']).is_empty() {
            (hay, sigue) = (true, false);
            dicho.push_str(nombre);
            dicho.push_str(&con_sus_comillas(valor));
        } else {
            dicho.push_str(trozo);
        }
    }
    (hay.then_some(dicho), sigue)
}

fn es_nombre_de_clave(nombre: &str) -> bool {
    let nombre = nombre.trim_matches(|letra: char| "\"'-{[(,$".contains(letra)).to_lowercase();
    NOMBRES.iter().any(|suyo| {
        nombre == *suyo || nombre.ends_with(&format!("_{suyo}")) || nombre.ends_with(&format!("-{suyo}"))
    })
}

/// Larga, sin nada que la parta y con letras grandes, pequeñas y números: no es una palabra ni una ruta. Las huellas,
/// que son largas pero solo hexadecimales, también.
fn parece_clave(palabra: &str) -> bool {
    let hay = |que: fn(&char) -> bool| palabra.chars().any(|letra| que(&letra));
    let todas = |que: fn(char) -> bool| palabra.chars().all(que);
    let hexadecimal = todas(|letra| letra.is_ascii_hexdigit()) && hay(char::is_ascii_digit) && hay(char::is_ascii_alphabetic);
    if hexadecimal {
        return matches!(palabra.len(), 32 | 40 | 64 | 128);
    }
    palabra.len() >= 24
        && todas(|letra| letra.is_ascii_alphanumeric() || "+/=_-".contains(letra))
        && !palabra.starts_with('/')
        && hay(char::is_ascii_digit)
        && hay(char::is_ascii_uppercase)
        && hay(char::is_ascii_lowercase)
        // Una ruta, o palabras unidas con guiones, tiene muchos trozos cortos.
        && palabra.split(['/', '-', '_']).any(|trozo| trozo.len() >= 20)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn sin(texto: &str) -> String {
        tapa(texto).0
    }

    #[test]
    fn una_clave_de_mentira_no_sale_del_ordenador() {
        const CLAVE: &str = "Pan-de-Higo-77";
        for linea in [
            "mysql -u ana -pPan-de-Higo-77 tienda",
            "mysql -u ana -p Pan-de-Higo-77",
            "sshpass -p 'Pan-de-Higo-77' ssh ana@10.0.0.2",
            "export DB_PASSWORD=Pan-de-Higo-77",
            "API_KEY=\"Pan-de-Higo-77\" ./sube.sh",
            "curl -u ana:Pan-de-Higo-77 http://10.0.0.2/",
            "smbclient //10.0.0.2/c -U ana%Pan-de-Higo-77",
            "wget https://ana:Pan-de-Higo-77@casa.es/nota",
            "curl -H 'Authorization: Bearer Pan-de-Higo-77' casa.es",
            "{\"user\":\"ana\",\"password\":\"Pan-de-Higo-77\"}",
            "{\"user\":\"ana\",\"password\": \"Pan-de-Higo-77\"}",
            "curl 'http://10.0.0.2/entra?user=ana&password=Pan-de-Higo-77&sigue=1'",
            "password: Pan-de-Higo-77",
            "La contraseña es: Pan-de-Higo-77",
            "$contraseña = Pan-de-Higo-77",
            "psql --password Pan-de-Higo-77",
            "hydra -l ana -p Pan-de-Higo-77 ssh://10.0.0.2",
        ] {
            let (dicho, cuantas) = tapa(linea);
            assert!(!dicho.contains(CLAVE) && !dicho.contains("Higo"), "{linea} → {dicho}");
            assert!(cuantas >= 1 && dicho.contains(TAPADO), "{linea}");
        }
    }

    #[test]
    fn las_que_se_conocen_por_su_cara_tambien() {
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        for clave in [token.as_str(), "AKIAIOSFODNN7EXAMPLE", "0123456789abcdef0123456789abcdef", "dGVzdA9xQ2kLmN4pR7sT1uV3wX5yZ8"] {
            assert!(!sin(&format!("lo que sale: {clave}")).contains(clave), "{clave}");
        }
        assert_eq!(sin("ana:$6$sal$Kq1ZpL0xW3vB8nM2cJ5hG7fD9sA4tY6u:19000:0:::"), format!("ana:{TAPADO}:19000:0:::"));
        assert_eq!(sin(r#"{"clave":"abc","de":"ana"}"#), format!(r#"{{"clave":"{TAPADO}"}}"#));
        assert_eq!(sin("HTB{pan_con_tomate}"), format!("HTB{{{TAPADO}}}"));
        let llave = "antes\n-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1r\nZXktdjEA\n-----END OPENSSH PRIVATE KEY-----\ndespués";
        assert_eq!(sin(llave), format!("antes\n{TAPADO}\ndespués"));
    }

    /// Si tapara lo que no es, los apuntes no servirían.
    #[test]
    fn lo_que_no_es_una_clave_se_queda() {
        for linea in [
            "nmap -p 22,80 -sCV 192.168.1.20",
            "ssh -p 2222 ana@10.0.0.2",
            "cat /etc/passwd | cut -d ':' -f 1",
            "mkdir -p clase/linux && cd clase/linux",
            "ls -la /home/ana/Documentos/2026-Curso-De-Linux/Apuntes",
            "ana:x:1000:1000:Ana:/home/ana:/bin/bash",
            "-rw-r--r-- 1 ana ana 220 ene  1 10:00 passwd",
            "nc -nlvp 4444",
            "passwd ana",
            "http://192.168.1.20:8000/nota.txt",
            "find / -name passwd -type f 2>/dev/null",
            "¿Por qué la contraseña es larga y la clave de root no?",
        ] {
            assert_eq!(tapa(linea), (linea.to_string(), 0));
        }
        let varias = "uno\n\n  dos\ttres  \n";
        assert_eq!(sin(varias), varias);
    }
}
