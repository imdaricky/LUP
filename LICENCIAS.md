# Licencias de lo que lleva dentro Lup

Sacado de `cargo metadata` el 2026-12-26, menos los efectos, que se han leído a mano. Ninguna obliga a publicar el código de Lup. Si algún día se reparte a otras personas, hay que incluir los textos de estas licencias.

## Lo principal
| Qué | Versión | Licencia |
|---|---|---|
| gpui-kit y sus piezas (ventana, botones, editor) | 1.1.0 | Apache-2.0 |
| gpui (el motor que dibuja, de Zed) | 0.3.0 | Apache-2.0 |
| alacritty_terminal (el terminal) | 0.26.0 | Apache-2.0 |
| syntect (los colores del código en lo que cambia) | 5.3.0 | MIT |
| two-face (los lenguajes que conoce) | 0.4.5 | MIT o Apache-2.0 |
| qrcodegen (el código para el móvil) | 1.8.0 | MIT |
| noble-ciphers (el cifrado, en la página del móvil) | 1.0.0 | MIT, en `recursos/movil/noble-ciphers/` |
| noble-hashes (sus claves, en la página del móvil) | 2.5.1 | MIT, en `recursos/movil/noble-hashes/` |
| Iconos Lucide, dentro de gpui-kit | la de gpui-kit 1.1.0 | ISC |
| Letras Mona Sans y Hubot Sans, de GitHub | en `recursos/letras/` | SIL OFL 1.1 |
| ttf-parser (lee los contornos de una letra, para el titular de arena) | 0.25.1 | MIT o Apache-2.0 |
| Letra Cascadia Mono | en `recursos/letras/` | SIL OFL 1.1 |
| Logos de las empresas de cada modelo, de [Lobe Icons](https://github.com/lobehub/lobe-icons) (© 2023 LobeHub; copia del 2026-12-27) | en `recursos/logos/`, con su licencia | MIT |

**Los logos son marcas de sus dueños** (Anthropic, OpenAI, Google, GitHub, xAI, OpenCode y Alibaba). Lup los usa solo para nombrar de quién es cada modelo, en una tinta y sin cambiarlos; no quiere decir que esas empresas lo hagan ni lo apoyen. La licencia MIT es del dibujo, no de la marca. `otra.svg`, el de lo desconocido, es propio.

El icono y la marca son de Lup. **El lobo**, el que mira de frente, está dibujado otra vez en vectores (`recursos/marca/de-frente.svg`) siguiendo el icono que Lup llevaba a finales de diciembre de 2026, que salió de una imagen hecha con IA en fal.ai y pagada por el autor. Las condiciones de fal no aseguran que lo que sale sea original (leídas el 2026-12-27). Para usarlo aquí no hace falta más; si un día Lup se vende o se registra la marca, antes hay que buscar lobos parecidos en los registros. La duna del icono y la del fondo están hechas con código propio (`src/duna/`), sin imágenes de nadie.

## Los efectos
Los de `src/efectos/` están hechos a partir de [React Bits](https://github.com/DavidHDev/react-bits), de David Haz (copia del 2026-12-26, `43b795261859066fc528b547e0104a1e00524eb3`). Son piezas para páginas web, así que aquí están escritas de nuevo en Rust: no se ha copiado ningún archivo.

| Aquí | De dónde sale la idea |
|---|---|
| `linea.rs`: la línea en la que se escribe | PromptBar |
| `titular.rs`: el titular hecho de arena | GradientASCII y SplitText |
| `regla.rs`: las marcas de la lista, que se alargan junto al ratón | LineSidebar |
| `cresta.rs` y `ramas.rs`: las dunas que avanzan cuando alguien trabaja | ActivityRibbon y AgentRelay |
| `reluce.rs`: el texto por el que pasa la luz | ShinyText |
| `letras.rs`:
| `mantener.rs`: el botón que hay que mantener apretado | HoldButton |
| `../esfuerzo.rs`: la regla de cuánto piensa, que cede en los extremos | ElasticSlider (copia del 2026-12-27, `7b3b7c299dcb84a213443be19245cbdf9df617a4`) |

**Se pueden usar dentro de Lup, también si un día se vende. No se pueden vender ni repartir los efectos sueltos, tampoco esta versión en Rust.** Este es su aviso, que tiene que ir con el programa:

> MIT + Commons Clause License Condition v1.0
>
> Copyright (c) 2026 David Haz
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, and distribute the Software **as part of an application, website, or product**, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
>
> **Commons Clause Restriction.** You may use this Software, including for any commercial purpose, **so long as you do not sell, sublicense, or redistribute the components themselves-whether alone, in a bundle, or as a ported version.**
>
> **No Warranty.** THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Para compilarlo
Rust 1.101.0 (MIT o Apache-2.0) y Visual Studio Build Tools 2026 18.13.2 (de Microsoft, con su propia licencia). No van dentro del programa.

## Las 475 piezas

**MIT OR Apache-2.0** (241): accesskit 0.24.1, accesskit 0.25.2, accesskit_consumer 0.38.0, accesskit_consumer 0.39.3, accesskit_windows 0.34.0, accesskit_windows 0.35.3, aligned 0.4.3, allocator-api2 0.2.22, annotate-snippets 0.12.18, anstyle 1.0.15, anyhow 1.0.105, arc-swap 1.9.5, arraydeque 0.5.1, arrayvec 0.7.9, as-slice 0.2.1, backtrace 0.3.77, base64 0.22.1, base64 0.23.1, bit_field 0.10.4, bitflags 1.3.2, bitflags 2.13.2, bitstream-io 4.10.0, block-buffer 0.12.3, bstr 1.14.0, bumpalo 3.20.4, cc 1.16.0, cfg-if 1.0.5, core_detect 1.0.0, cpufeatures 0.3.2, crc32fast 1.5.6, crossbeam-deque 0.8.8, crossbeam-epoch 0.9.21, crossbeam-utils 0.8.23, crypto-common 0.2.2, data-url 0.3.2, digest 0.11.3, dirs 6.0.0, dirs-sys 0.5.0, displaydoc 0.2.7, dyn-clone 1.0.20, either 1.19.0, encoding_rs_io 0.1.8, enumn 0.1.14, errno 0.3.15, etagere 0.2.15, etagere 0.3.1, euclid 0.22.14, fdeflate 0.3.7, find-msvc-tools 0.1.18, flate2 1.1.11, font-types 0.12.7, form_urlencoded 1.2.3, futf 0.1.5, futures 0.3.34, futures-channel 0.3.34, futures-core 0.3.34, futures-executor 0.3.34, futures-io 0.3.34, futures-macro 0.3.34, futures-sink 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getrandom 0.2.17, getrandom 0.3.4, getrandom 0.4.4, gif 0.14.2, glob 0.3.4, granit-parser 1.3.0, half 2.7.1, hash32 0.3.1, hashbrown 0.16.1, hashbrown 0.17.2, heapless 0.9.4, heck 0.5.0, home 0.5.12, html5ever 0.27.0, http 1.6.0, hybrid-array 0.4.16, idna 1.1.0, image 0.25.10, image-webp 0.2.5, inventory 0.3.29, itertools 0.11.0, itertools 0.14.0, itoa 1.0.19, jobserver 0.1.36, libc 0.2.192, lock_api 0.4.14, log 0.4.35, lyon_geom 1.0.20, lyon_path 1.0.19, mac 0.1.1, markup5ever 0.12.1, markup5ever_rcdom 0.3.0, memmap2 0.9.12, mime 0.3.18, miow 0.6.1, multiversion 0.8.1, multiversion-macros 0.8.1, normpath 1.5.2, notify-types 2.3.1, num-bigint 0.4.8, num-derive 0.4.2, num-integer 0.1.47, num-rational 0.4.2, num-traits 0.2.19, num_cpus 1.17.0, once_cell 1.21.4, parking_lot 0.12.5, parking_lot_core 0.9.12, paste 1.0.15, pastey 0.1.1, percent-encoding 2.3.2, piper 0.2.5, png 0.18.1, pollster 1.0.3, polycool 0.4.0, ppv-lite86 0.2.21, proc-macro-crate 3.5.0, proc-macro2 1.0.109, profiling 1.0.18, profiling-procmacros 1.0.18, qoi 0.4.1, qrcodegen 1.8.0, quick-error 2.0.1, quote 1.0.47, rand 0.8.8, rand 0.9.5, rand_chacha 0.3.1, rand_chacha 0.9.0, rand_core 0.10.1, rand_core 0.6.4, rand_core 0.9.5, rayon 1.12.0, rayon-core 1.13.0, read-fonts 0.41.0, ref-cast 1.0.27, ref-cast-impl 1.0.27, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12, ropey 2.0.0-beta.1, roxmltree 0.21.3, rustc-demangle 0.1.28, rustc_version 0.4.1, rustversion 1.0.23, scopeguard 1.2.0, semver 1.0.28, serde 1.0.230, serde-saphyr 1.3.0, serde_core 1.0.230, serde_derive 1.0.230, serde_derive_internals 0.30.0, serde_json 1.0.157, serde_repr 0.1.21, serde_spanned 0.6.9, serde_spanned 1.1.3, serde_urlencoded 0.7.1, sha2 0.11.3, shellexpand 3.1.2, shlex 2.0.1, simdutf8 0.1.5, siphasher 1.0.6, skrifa 0.44.0, smallvec 1.16.7, smol_str 0.3.7, stable_deref_trait 1.2.1, static_assertions 1.1.0, str_indices 0.4.4, string_cache 0.8.9, string_cache_codegen 0.5.4, svg_fmt 0.4.5, syn 2.0.119, syn 3.0.10, sys-locale 0.3.2, target-features 0.1.6, tendril 0.4.3, thiserror 2.0.24, thiserror-impl 2.0.24, toml 0.8.23, toml 1.2.3+spec-1.1.0, toml_datetime 0.6.11, toml_datetime 1.1.3+spec-1.1.0, toml_edit 0.22.27, toml_edit 0.25.22+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_write 0.1.2, toml_writer 1.2.0+spec-1.1.0, triomphe 0.1.17, ttf-parser 0.25.1, two-face 0.4.5, typenum 1.20.1, unicase 2.10.0, unicode-bidi 0.3.18, unicode-id 0.3.7, unicode-script 0.5.9, unicode-segmentation 1.14.0, unicode-vo 0.1.0, unicode-width 0.2.3, url 2.5.9, utf-8 0.7.6, version_check 0.9.5, wasm-bindgen 0.2.131, wasm-bindgen-macro 0.2.131, wasm-bindgen-macro-support 0.2.131, wasm-bindgen-shared 0.2.131, web-time 1.1.0, weezl 0.1.12, winapi 0.3.9, windows 0.57.0, windows 0.61.3, windows 0.62.2, windows-collections 0.2.0, windows-collections 0.3.2, windows-core 0.57.0, windows-core 0.61.2, windows-core 0.62.2, windows-future 0.2.1, windows-future 0.3.2, windows-implement 0.57.0, windows-implement 0.60.2, windows-interface 0.57.0, windows-interface 0.59.3, windows-link 0.1.3, windows-link 0.101.0, windows-link 0.2.1, windows-numerics 0.2.0, windows-numerics 0.3.1, windows-registry 0.6.1, windows-result 0.1.2, windows-result 0.3.4, windows-result 0.4.1, windows-strings 0.4.2, windows-strings 0.5.1, windows-sys 0.101.0, windows-sys 0.59.0, windows-sys 0.61.2, windows-targets 0.52.6, windows-threading 0.1.0, windows-threading 0.2.1, windows_x86_64_msvc 0.52.6, xml5ever 0.18.1.

**MIT** (77): aligned-vec 0.6.4, arg_enum_proc_macro 0.3.4, av-scenechange 0.14.1, base62 2.3.0, bincode 1.3.3, built 0.8.1, bytes 1.12.2, color_quant 1.1.0, convert_case 0.10.0, core_maths 0.1.1, derive_more 2.1.1, derive_more-impl 2.1.1, embed-resource 3.0.12, equator 0.4.2, equator-macro 0.4.2, fancy-regex 0.16.2, fax 0.2.7, float-cmp 0.9.0, fluent-uri 0.1.4, fontdb 0.24.0, globwalk 0.8.1, harfrust 0.12.0, http-body 1.1.0, imagesize 0.15.0, libm 0.2.16, loop9 0.1.5, lsp-types 0.97.0, markdown 1.0.0, maybe-rayon 0.1.1, mime_guess 2.0.5, new_debug_unreachable 1.0.6, nom 8.0.0, noop_proc_macro 0.3.0, phf 0.11.3, phf_codegen 0.11.3, phf_generator 0.11.3, phf_shared 0.11.3, pico-args 0.5.0, precomputed-hash 0.1.1, rgb 0.8.53, rust-embed 8.14.0, rust-embed-impl 8.14.0, rust-embed-utils 8.14.0, rust-i18n 4.2.4, rust-i18n-macro 4.2.4, rust-i18n-support 4.2.4, schemars 1.2.3, schemars_derive 1.2.3, seahash 4.1.0, simd-adler32 0.3.10, simd_helpers 0.1.1, slab 0.4.12, spin 0.10.1, spin 0.9.9, strict-num 0.1.1, strum 0.28.0, strum_macros 0.28.0, synstructure 0.14.0, syntect 5.3.0, sysinfo 0.31.4, taffy 0.16.1, tiff 0.11.3, tracing 0.1.45, tracing-attributes 0.1.32, tracing-core 0.1.37, vswhom 0.1.0, vswhom-sys 0.1.3, which 8.0.7, windows-capture 1.5.0, winnow 0.7.15, winnow 1.0.5, winreg 0.56.0, xmlwriter 0.1.0, y4m 0.8.0, zed-scap 0.3.0, zmij 1.0.23.

**Apache-2.0 OR MIT** (50): async-channel 2.5.0, async-executor 1.14.1, async-fs 2.3.0, async-io 2.7.0, async-lock 3.5.0, async-net 2.0.0, async-process 2.6.0, async-task 4.8.0, atomic-waker 1.1.2, autocfg 1.5.2, bit-set 0.8.0, bit-vec 0.8.0, blocking 1.7.0, cmov 0.5.4, concurrent-queue 2.5.0, const-oid 0.10.3, ctutils 0.4.9, equivalent 1.0.3, event-listener 5.4.2, event-listener-strategy 0.5.4, fastrand 2.5.0, flume 0.12.0, fnv 1.0.7, futures-lite 2.7.0, idna_adapter 1.2.2, indexmap 2.15.0, kurbo 0.13.2, multiversion_no_op 1.0.0, no_std_io2 0.9.4, nohash-hasher 0.2.0, ntapi 0.4.3, parking 2.2.1, pin-project 1.2.0, pin-project-internal 1.2.0, pin-project-lite 0.2.19, polling 3.12.0, pollster 0.4.0, resvg 0.49.0, rustc-hash 2.1.5, simplecss 0.2.2, smol 2.0.2, svgtypes 0.16.2, usvg 0.49.0, utf8_iter 1.1.0, utf_types 1.0.0, uuid 1.30.0, vte 0.15.0, waker-fn 1.2.0, zeroize 1.9.2, zeroize_derive 1.5.0.

**Apache-2.0** (27): alacritty_terminal 0.26.0, gpui 0.3.0, gpui-base 1.1.0, gpui-component 1.1.0, gpui-component-macros 1.1.0, gpui-fast 0.1.24, gpui-fast-d3d11 0.1.24, gpui-fast-macros 0.1.24, gpui-fast-platform 0.1.24, gpui-fast-scheduler 0.1.24, gpui-fast-windows 0.1.24, gpui-kit 1.1.0, gpui-kit-assets 1.1.0, gpui-macros 0.3.0, gpui-pre-macros 0.3.16, gpui_derive_refineable 0.3.0, gpui_http_client 0.3.0, gpui_platform 0.3.0, gpui_platform_windows 0.3.0, gpui_refineable 0.3.0, gpui_renderer_d3d11 0.3.0, gpui_scheduler 0.3.0, gpui_shared_string 0.3.0, gpui_sum_tree 0.3.0, gpui_util 0.3.0, similar 2.7.0, unicode-linebreak 0.1.5.

**Unicode-3.0** (22): icu_collections 2.4.0, icu_locale_core 2.4.0, icu_locale_fallback 2.4.0, icu_locale_fallback_data 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, icu_segmenter 2.4.0, icu_segmenter_data 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7.

**Unlicense OR MIT** (19): aho-corasick 1.1.5, byteorder 1.5.1, byteorder-lite 0.1.0, globset 0.4.22, ignore 0.4.35, jiff 0.2.46, jiff 1.1.1, jiff-core 0.1.8, jiff-core 1.1.1, jiff-static 0.2.46, jiff-static 1.1.1, jiff-tzdb 0.1.10, jiff-tzdb 1.0.0, jiff-tzdb-platform 0.1.3, jiff-tzdb-platform 1.0.0, memchr 2.8.4, same-file 1.0.6, walkdir 2.5.1, winapi-util 0.1.11.

**BSD-3-Clause** (7): avif-serialize 0.8.9, exr 1.74.3, lebe 0.5.3, ravif 0.13.0, sha1_smol 1.0.1, tiny-skia 0.12.0, tiny-skia-path 0.12.0.

**MIT OR Apache-2.0 OR Zlib** (5): cursor-icon 1.2.0, raw-window-handle 0.6.2, zune-core 0.5.6, zune-inflate 0.2.56, zune-jpeg 0.5.19.

**BSD-2-Clause** (4): arrayref 0.3.9, av1-grain 0.2.5, rav1e 0.8.1, v_frame 0.3.9.

**Zlib OR Apache-2.0 OR MIT** (3): bytemuck 1.25.2, bytemuck_derive 1.12.1, tinyvec 1.13.3.

**Zlib** (3): foldhash 0.2.0, slotmap 1.1.1, zlib-rs 0.6.10.

**0BSD** (2): enum-iterator 2.3.0, enum-iterator-derive 1.5.0.

**MIT OR Zlib OR Apache-2.0** (2): miniz_oxide 0.8.9, miniz_oxide 0.9.1.

**BSD-3-Clause OR Apache-2.0** (2): moxcms 0.8.2, pxfm 0.2.4.

**BSD-2-Clause OR Apache-2.0 OR MIT** (2): zerocopy 0.8.66, zerocopy-derive 0.8.66.

**0BSD OR MIT OR Apache-2.0** (1): adler2 2.0.1.

**CC0-1.0 OR MIT-0 OR Apache-2.0** (1): dunce 1.0.5.

**(Apache-2.0 OR MIT) AND BSD-3-Clause** (1): encoding_rs 0.8.44.

**CC0-1.0 OR Apache-2.0** (1): imgref 1.12.3.

**CC0-1.0** (1): notify 9.0.1.

**MPL-2.0** (1): option-ext 0.2.0.

**Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT** (1): rustix 1.1.7.

**Apache-2.0 OR BSL-1.0** (1): ryu 1.0.23.

**(MIT OR Apache-2.0) AND Unicode-3.0** (1): unicode-ident 1.0.27.

**BSL-1.0** (1): xxhash-rust 0.8.21.
