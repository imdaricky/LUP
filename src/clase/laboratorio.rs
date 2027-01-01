// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Los laboratorios: una máquina en la que se entra por SSH desde el terminal de Lup con un clic. Se guarda cómo se
//! llega, qué se puede tocar y quién lo ha dicho. Nunca una contraseña: la pide `ssh` y la escribe la persona.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use crate::idioma::t;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Laboratorio {
    pub nombre: String,
    pub donde: String,
    pub usuario: String,
    /// Si no es el de siempre, el 22.
    pub puerto: Option<u16>,
    /// Qué máquinas se pueden tocar desde ahí.
    pub objetivos: String,
    /// Quién lo permite: uno mismo, si es suya.
    pub permiso: String,
}

impl Laboratorio {
    /// Qué le falta o está mal, dicho para quien lo está escribiendo.
    pub fn falla(&self) -> Option<&'static str> {
        if self.nombre.trim().is_empty() {
            return Some(t!("Ponle un nombre."));
        }
        // Con un guion delante, `ssh` lo leería como una opción suya.
        let vale = |texto: &str, mas: &str| {
            !texto.is_empty()
                && !texto.starts_with('-')
                && texto.chars().all(|letra| letra.is_ascii_alphanumeric() || mas.contains(letra))
        };
        if !vale(&self.donde, ".-:") {
            return Some(t!("La IP es como 192.168.1.20. Te la dice la máquina con «ip a»."));
        }
        if !vale(&self.usuario, "._-") {
            return Some(t!("Pon el usuario con el que entras en esa máquina."));
        }
        if self.objetivos.trim().is_empty() {
            return Some(t!("Di qué máquinas puedes tocar. Si es solo esta, pon su IP."));
        }
        if self.permiso.trim().is_empty() {
            return Some(t!("Di quién te da permiso. Si es tuya, pon «yo»."));
        }
        None
    }

    /// Lo que se le pasa a `ssh`.
    pub fn argumentos(&self) -> Vec<String> {
        let mut args = vec![];
        if let Some(puerto) = self.puerto.filter(|puerto| *puerto != 22) {
            args.extend(["-p".into(), puerto.to_string()]);
        }
        args.push(format!("{}@{}", self.usuario, self.donde));
        args
    }

    /// Con qué se abre la consola para que entre, y para que al salir se quede abierta. Lo escrito ya ha pasado por
    /// `falla`, que no deja ni comillas ni nada que la consola lea de otra manera.
    pub fn para_entrar(&self, programa: &Path) -> Vec<String> {
        let orden = format!("& '{}' {}", programa.display(), self.argumentos().join(" "));
        vec!["-NoExit".into(), "-Command".into(), orden]
    }

    /// Tal como la escribiría uno.
    pub fn orden(&self) -> String {
        format!("ssh {}", self.argumentos().join(" "))
    }

    /// De lo escrito en los campos. En el sitio se puede poner el puerto detrás: `192.168.1.20:2222`.
    pub fn de(nombre: &str, donde: &str, usuario: &str, objetivos: &str, permiso: &str) -> Self {
        let donde = donde.trim();
        let (donde, puerto) = match donde.rsplit_once(':') {
            // Con más de uno es una dirección larga, de las de dos puntos.
            Some((casa, puerto)) if !casa.contains(':') && puerto.parse::<u16>().is_ok() => (casa, puerto.parse().ok()),
            _ => (donde, None),
        };
        Self {
            nombre: nombre.trim().into(),
            donde: donde.into(),
            usuario: usuario.trim().into(),
            puerto,
            objetivos: objetivos.trim().into(),
            permiso: permiso.trim().into(),
        }
    }

    pub fn sitio(&self) -> String {
        self.puerto.map_or_else(|| self.donde.clone(), |puerto| format!("{}:{puerto}", self.donde))
    }
}

/// El `ssh` que trae Windows, si está puesto.
pub fn programa() -> Option<PathBuf> {
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    Some(windows.join(r"System32\OpenSSH\ssh.exe")).filter(|programa| programa.is_file())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn bueno() -> Laboratorio {
        Laboratorio::de("Mi Debian", " 192.168.1.20 ", "ana", "192.168.1.20", "yo")
    }

    #[test]
    fn se_entra_como_se_escribiria_a_mano() {
        assert_eq!(bueno().falla(), None);
        assert_eq!(bueno().orden(), "ssh ana@192.168.1.20");
        let otro = Laboratorio::de("Docker", "127.0.0.1:2222", "ana", "esa", "yo");
        assert_eq!((otro.orden().as_str(), otro.sitio().as_str()), ("ssh -p 2222 ana@127.0.0.1", "127.0.0.1:2222"));
        let entra = otro.para_entrar(Path::new(r"C:\ssh.exe"));
        assert_eq!(entra, ["-NoExit", "-Command", r"& 'C:\ssh.exe' -p 2222 ana@127.0.0.1"]);
        assert_eq!(Laboratorio::de("v6", "fe80::1", "ana", "esa", "yo").donde, "fe80::1");
    }

    /// Con `-oProxyCommand=…` en vez de una IP, `ssh` ejecutaría lo que fuera en este ordenador.
    #[test]
    fn no_se_cuela_una_opcion_ni_otra_orden() {
        for donde in ["-oProxyCommand=calc", "10.0.0.2 calc", "10.0.0.2;calc", "10.0.0.2&calc", "\"10.0.0.2", ""] {
            assert!(Laboratorio { donde: donde.into(), ..bueno() }.falla().is_some(), "{donde}");
        }
        for usuario in ["-oProxyCommand=calc", "ana ana", "ana@casa", "$(calc)", ""] {
            assert!(Laboratorio { usuario: usuario.into(), ..bueno() }.falla().is_some(), "{usuario}");
        }
    }

    #[test]
    fn sin_permiso_no_hay_laboratorio() {
        assert!(Laboratorio { permiso: " ".into(), ..bueno() }.falla().is_some_and(|que| que.contains("permiso")));
        assert!(Laboratorio { objetivos: String::new(), ..bueno() }.falla().is_some());
    }

    /// Ni hay dónde ponerla.
    #[test]
    fn nunca_se_guarda_una_contrasena() {
        let guardado = serde_json::to_value(bueno()).unwrap();
        let mut campos: Vec<&String> = guardado.as_object().unwrap().keys().collect();
        campos.sort();
        assert_eq!(campos, ["donde", "nombre", "objetivos", "permiso", "puerto", "usuario"]);
    }
}
