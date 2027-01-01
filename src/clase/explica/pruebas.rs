// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
use super::*;

/// «ls|-l|/home», para verlo de un vistazo.
fn textos(pegado: &str) -> String {
    explica(pegado).iter().map(|trozo| trozo.texto.as_str()).collect::<Vec<_>>().join(" · ")
}

fn dice(pegado: &str, texto: &str) -> String {
    let trozos = explica(pegado);
    trozos.iter().find(|trozo| trozo.texto == texto).map_or_else(|| panic!("{texto}: {trozos:?}"), |trozo| trozo.dice.clone())
}

#[test]
fn una_orden_larga_sale_trozo_a_trozo() {
    assert_eq!(
        textos(r#"cat /etc/passwd | grep -n "bash$" > salida.txt 2>/dev/null"#),
        r#"cat · /etc/passwd · | · grep · -n · "bash$" · > salida.txt · 2>/dev/null"#
    );
    assert!(dice("cat /etc/passwd", "/etc/passwd").contains("lista de usuarios"));
    assert!(dice("ls 2>/dev/null", "2>/dev/null").starts_with("Los errores no se ven"));
    assert!(dice("id >> notas.txt", ">> notas.txt").starts_with("Añade"));
}

#[test]
fn las_opciones_juntas_se_separan_y_saben_lo_que_llevan_detras() {
    assert_eq!(textos("ls -la /home"), "ls · -l · -a · /home");
    assert_eq!(textos("tar -xzvf copia.tar.gz"), "tar · -x · -z · -v · -f copia.tar.gz");
    assert_eq!(textos("nc -nlvp 4444"), "nc · -n · -l · -v · -p 4444");
    assert_eq!(textos("nmap -p- 10.0.0.1"), "nmap · -p- · 10.0.0.1");
    assert_eq!(textos("head -20 nota"), "head · -20 · nota");
    assert_eq!(textos("grep --color=auto hola nota"), "grep · --color=auto · hola · nota");
}

#[test]
fn lo_que_no_se_sabe_se_dice_y_no_se_inventa() {
    let trozos = explica("ls --zumba");
    assert_eq!((trozos[1].clase, trozos[1].texto.as_str()), (Clase::NoSe, "--zumba"));
    assert_eq!(explica("zumbador -x 1")[0].clase, Clase::NoSe);
    assert_eq!(textos("zumbador -x 1"), "zumbador · -x 1");
}

#[test]
fn cada_dato_es_lo_que_es_en_su_orden() {
    assert!(dice("cp nota.txt /tmp", "nota.txt").starts_with("Lo que copia"));
    assert!(dice("cp nota.txt /tmp", "/tmp").starts_with("A dónde"));
    assert!(dice("grep hola nota.txt", "hola").starts_with("Lo que busca"));
    assert!(dice("sudo -u ana cat nota", "cat").starts_with("Enseña"));
    assert!(dice("echo $HOME", "$HOME").contains("lo que vale esa variable"));
    assert!(!dice("awk '{print $1}' nota", "'{print $1}'").contains("esa variable"));
    assert!(dice("rm *.txt", "*.txt").contains("cualquier cosa"));
}

#[test]
fn los_permisos_se_dicen_con_palabras() {
    assert_eq!(
        dice("chmod 750 copia.sh", "750"),
        "El dueño puede leer, escribir y ejecutar; el grupo, leer y ejecutar; los demás, nada"
    );
    assert!(dice("chmod 4755 x", "4755").contains("SUID"));
    assert_eq!(dice("chmod u+x,go-w x", "u+x,go-w"), "Añade el permiso de ejecutar para el dueño. Quita el permiso de escribir para el grupo y los demás");
    assert!(dice("find / -perm -4000 -type f", "-perm -4000").contains("SUID"));
    assert!(!dice("find / -perm -4000 -type f", "-perm -4000").contains("nada"));
    let linea = "-rwsr-xr-- 1 root alumnos 220 ene 1 10:00 copia.sh";
    assert_eq!(textos(linea), "- · rws · r-x · r-- · 1 · root · alumnos · 220 · ene 1 10:00 · copia.sh");
    assert!(dice(linea, "rws").contains("La s"));
    assert_eq!(dice(linea, "r--"), "Los demás. Pueden leer");
    assert_eq!(textos("drwxr-x---"), "d · rwx · r-x · ---");
}

#[test]
fn una_tarea_de_cron_se_lee_sitio_a_sitio() {
    let linea = "*/5 9-14 * 1,12 1-5 root /opt/copia.sh";
    assert_eq!(textos(linea), "*/5 · 9-14 · * · 1,12 · 1-5 · root · /opt/copia.sh");
    assert_eq!(dice(linea, "*/5"), "Cada 5 minutos");
    assert_eq!(dice(linea, "1,12"), "En enero, diciembre");
    assert_eq!(dice(linea, "1-5"), "De lunes a viernes");
    assert_eq!(dice(linea, "9-14"), "Horas de 9 a 14");
    assert_eq!(dice("@reboot /opt/copia.sh", "@reboot"), "Cada vez que se enciende la máquina");
    assert!(dice("* * * * * tar -czf a.tgz b", "tar").starts_with("Junta"));
}

#[test]
fn un_error_dice_que_significa_y_que_mirar() {
    let linea = "ls: cannot access 'nota': No such file or directory";
    assert_eq!(textos(linea), "ls · cannot access 'nota': No such file or directory · Qué mirar");
    assert!(explica("bash: zumba: command not found")[1].dice.contains("ningún programa"));
    assert!(explica("ana@10.0.0.2: Permission denied (publickey).")[1].dice.contains("llave"));
    // El de Windows, que es donde primero se cae: la orden de Linux escrita en PowerShell.
    let windows = "ifconfig : El término 'ifconfig' no se reconoce como nombre de un cmdlet, función, archivo de script";
    assert!(explica(windows).iter().any(|trozo| trozo.dice.contains("ssh")));
    assert!(parece_error(linea) && parece_error("Traceback (most recent call last):") && !parece_error("hola\nqué tal"));
}

#[test]
fn lo_pegado_con_su_consola_delante_se_entiende() {
    for (linea, orden) in [
        ("ana@kali:~/clase$ ls -l", "ls -l"),
        ("[ana@fedora ~]$ id", "id"),
        ("root@1f2e:/# whoami", "whoami"),
        ("└─$ sudo -l", "sudo -l"),
        (r"PS C:\casa> ssh ana@10.0.0.2", "ssh ana@10.0.0.2"),
        ("❯ pwd", "pwd"),
    ] {
        assert_eq!(sin_lo_de_delante(linea), Some(orden), "{linea}");
    }
    for no in ["ls -l", "echo 'cuesta 5$ y ya'", "# un comentario", "ana@kali:~$ "] {
        assert_eq!(sin_lo_de_delante(no), None, "{no}");
    }
    let varias = "ana@kali:~$ cat nota\ncat: nota: Permission denied\nana@kali:~$ id";
    assert_eq!(textos(varias), "cat · nota · cat · nota: Permission denied · Qué mirar · id");
}

#[test]
fn una_salida_larga_no_se_explica_linea_a_linea() {
    let larga = format!("ana@kali:~$ cat nota\n{}", "una línea cualquiera\n".repeat(40));
    assert_eq!(textos(&larga), "cat · nota · 40 líneas más");
}

#[test]
fn lo_pegado_no_se_ejecuta_ni_rompe_nada() {
    // Con colores, con cosas a medias y con letras raras: se explica o se calla.
    assert_eq!(textos("\u{1b}[31mls\u{1b}[0m -l"), "ls · -l");
    for raro in ["", "   ", "'", "\"ls", "$(", "`", "\\", "|", "&&&", "> ", "2>", "ñ|ñ", "-", "ls -ñ", "chmod ñ x", "* * * * *"] {
        explica(raro);
    }
    assert_eq!(textos("ls $(rm -rf /)"), "ls · $(rm -rf /)");
}

#[test]
fn un_bucle_sencillo() {
    let linea = "for i in $(seq 1 254); do ping -c 1 10.0.0.$i; done";
    assert_eq!(textos(linea), "for · i · in $(seq 1 254) · ; · do · ping · -c 1 · 10.0.0.$i · ; · done");
    assert_eq!(textos("find . -name nota -exec cat {} \\;"), "find · . · -name nota · -exec · cat · {} · \\;");
}
