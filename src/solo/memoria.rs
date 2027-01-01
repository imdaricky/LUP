// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que ocupa cada IA abierta, con todo lo que haya abierto ella. Se mira una foto de los procesos para todas a la vez.

use std::collections::HashSet;

use crate::sistema;

/// Lo que ocupan ahora mismo los que cuelgan de cada uno de esos, ellos incluidos. En bytes.
pub fn de_cada_uno(raices: &[u32]) -> Vec<u64> {
    if raices.is_empty() {
        return vec![];
    }
    let procesos = sistema::de_quien_es_cada_uno();
    raices.iter().map(|raiz| familia(*raiz, &procesos).into_iter().filter_map(ocupa).sum()).collect()
}

/// Él y los que han salido de él. `procesos`: cada uno con el que lo abrió.
fn familia(raiz: u32, procesos: &[(u32, u32)]) -> Vec<u32> {
    let (mut suyos, mut vistos) = (vec![raiz], HashSet::from([raiz]));
    let mut ix = 0;
    while let Some(padre) = suyos.get(ix).copied() {
        suyos.extend(procesos.iter().filter(|(de, _)| *de == padre).map(|(_, pid)| *pid).filter(|pid| vistos.insert(*pid)));
        ix += 1;
    }
    suyos
}

/// Lo que dejaría libre si se cerrase: lo que comparte con otros no cuenta. Es lo que enseña el Administrador de tareas.
#[cfg(windows)]
fn ocupa(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    /// La de Windows 10 22H2 en adelante: las demás acaban en `privado_total`.
    #[repr(C)]
    #[derive(Default)]
    struct Cuenta {
        mide: u32,
        fallos: u32,
        pico: usize,
        en_uso: usize,
        cupos: [usize; 4],
        paginado: usize,
        pico_paginado: usize,
        privado_total: usize,
        privado_en_uso: usize,
        compartido: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn K32GetProcessMemoryInfo(proceso: HANDLE, cuenta: *mut Cuenta, mide: u32) -> i32;
    }
    let mide = size_of::<Cuenta>() as u32;
    let sin_lo_nuevo = mide - (size_of::<usize>() + size_of::<u64>()) as u32;
    // SAFETY: el identificador se cierra aquí mismo, y a Windows se le dice cuánto cabe en la cuenta, que es nuestra.
    unsafe {
        let proceso = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proceso.is_null() {
            return None;
        }
        let mut cuenta = Cuenta { mide, ..Cuenta::default() };
        let toda = K32GetProcessMemoryInfo(proceso, &raw mut cuenta, mide) != 0;
        let bien = toda || {
            cuenta = Cuenta { mide: sin_lo_nuevo, ..Cuenta::default() };
            K32GetProcessMemoryInfo(proceso, &raw mut cuenta, sin_lo_nuevo) != 0
        };
        CloseHandle(proceso);
        bien.then_some(if toda { cuenta.privado_en_uso } else { cuenta.en_uso } as u64)
    }
}

#[cfg(not(windows))]
fn ocupa(_: u32) -> Option<u64> {
    None
}

#[cfg(test)]
mod pruebas {
    use super::{de_cada_uno, familia};

    #[test]
    fn cuentan_ella_y_todo_lo_que_haya_abierto() {
        let procesos = [(1, 10), (10, 11), (11, 12), (10, 13), (2, 20), (20, 21)];
        assert_eq!(familia(10, &procesos), [10, 11, 13, 12]);
        assert_eq!(familia(99, &procesos), [99]);
        // Con los números reutilizados, dos pueden parecer padre el uno del otro.
        assert_eq!(familia(5, &[(5, 6), (6, 5)]), [5, 6]);
    }

    #[test]
    fn este_programa_ocupa_algo_y_uno_que_no_esta_nada() {
        let [suyo, nada] = de_cada_uno(&[std::process::id(), 0xFFFF_FFF0])[..] else { panic!() };
        assert!((1 << 20..1 << 36).contains(&suyo), "{suyo}");
        assert_eq!(nada, 0);
    }
}
