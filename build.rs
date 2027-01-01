// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Mete en cada programa su icono y su ficha (lo que se ve en Propiedades), y junta las frases en inglés.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    for suyo in ["lup", "mrlup"] {
        println!("cargo::rerun-if-changed=recursos/{suyo}.rc");
        println!("cargo::rerun-if-changed=recursos/marca/{suyo}.ico");
        embed_resource::compile_for(con_su_version(suyo), [suyo], embed_resource::NONE)
            .manifest_optional()
            .expect("el icono");
    }
    en_ingles();
}

/// La ficha con la versión de `Cargo.toml`: escrita a mano se quedaría vieja.
fn con_su_version(suyo: &str) -> PathBuf {
    let [raiz, sale, version] = ["CARGO_MANIFEST_DIR", "OUT_DIR", "CARGO_PKG_VERSION"].map(|cual| std::env::var(cual).expect(cual));
    let recursos = Path::new(&raiz).join("recursos");
    let dice = std::fs::read_to_string(recursos.join(format!("{suyo}.rc"))).expect("la ficha");
    let dice = dice
        .replace("{MARCA}", &recursos.join("marca").to_string_lossy().replace('\\', "/"))
        .replace("{NUMEROS}", &format!("{},0", version.replace('.', ",")))
        .replace("{VERSION}", &version);
    let ruta = Path::new(&sale).join(format!("{suyo}.rc"));
    std::fs::write(&ruta, dice).expect("la ficha");
    ruta
}

/// Un archivo de traducciones por parte del programa: los que haya en `recursos/ingles`.
fn en_ingles() {
    println!("cargo::rerun-if-changed=recursos/ingles");
    let de = |cual: &str| std::env::var(cual).expect(cual);
    let sitio = Path::new(&de("CARGO_MANIFEST_DIR")).join("recursos").join("ingles");
    let todos = std::fs::read_dir(sitio).expect("recursos/ingles").flatten().map(|uno| uno.path());
    let mut todos: Vec<_> = todos.filter(|ruta| ruta.extension().is_some_and(|clase| clase == "tsv")).collect();
    todos.sort();
    let mut dice = format!("static ARCHIVOS: [&str; {}] = [\n", todos.len());
    for ruta in todos {
        let _ = writeln!(dice, "    include_str!({:?}),", ruta.to_string_lossy());
    }
    dice.push_str("];\n");
    std::fs::write(Path::new(&de("OUT_DIR")).join("ingles.rs"), dice).expect("ingles.rs");
}
