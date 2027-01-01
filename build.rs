// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Mete en el programa su icono y su ficha (lo que se ve en Propiedades).

fn main() {
    println!("cargo::rerun-if-changed=recursos/lup.rc");
    println!("cargo::rerun-if-changed=recursos/marca/lup.ico");
    embed_resource::compile("recursos/lup.rc", embed_resource::NONE).manifest_optional().expect("el icono");
}
