// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Mete en cada programa su icono y su ficha (lo que se ve en Propiedades).

fn main() {
    for suyo in ["lup", "mrlup"] {
        println!("cargo::rerun-if-changed=recursos/{suyo}.rc");
        println!("cargo::rerun-if-changed=recursos/marca/{suyo}.ico");
        embed_resource::compile_for(format!("recursos/{suyo}.rc"), [suyo], embed_resource::NONE)
            .manifest_optional()
            .expect("el icono");
    }
}
