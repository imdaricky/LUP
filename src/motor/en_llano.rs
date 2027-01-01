// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
//! Lo que hacen las órdenes y los ayudantes de Claude, dicho en español y sin jerga: él lo cuenta en inglés
//! y para programadores. Y lo mismo de las habilidades en inglés que la gente se baja. De lo que no esté aquí se
//! enseña lo que diga él.
//!
//! Sacado de lo que dice la versión 2.1.358 al arrancar.

use crate::idioma::{di, t};

/// Nombre, lo que hace y lo que se le escribe detrás, si se le escribe algo.
const ORDENES: &[(&str, &str, &str)] = &[
    ("advisor", "Deja que pregunte a un modelo mejor en los momentos clave", "<fable, opus, sonnet u off>"),
    ("android-widget-builder", "Hace widgets de Claude para un móvil Android", ""),
    ("auto-mode-setup", "Le cuenta al modo automático cómo trabajas", ""),
    ("autocompact", "Cuánto deja que se llene antes de resumir lo hablado", "<auto o un número>"),
    ("batch", "Reparte un cambio grande entre varios ayudantes", "<el cambio>"),
    ("big-bets", "Busca los trabajos grandes que más dinero te darían o te ahorrarían", "<sobre qué>"),
    ("built-in-browser", "Usa el navegador de la aplicación de Claude", ""),
    ("chrome-browser", "Usa tu Chrome, con la extensión de Claude", ""),
    ("claude-api", "Ayuda a hacer programas que usan Claude", ""),
    ("claude-approvals", "Escribe o explica las normas de Claude Approvals", "<qué cambiar o explicar>"),
    ("clear", "Empieza de cero. Lo de antes queda guardado", "<nombre>"),
    ("code-review", "Busca fallos en lo que ha cambiado", "<cómo de a fondo: low, medium, high…>"),
    ("color", "El color de su línea en el terminal", "<red, blue, green…>"),
    ("compact", "Resume lo hablado para hacer sitio", "<instrucciones para resumir>"),
    ("computer-use", "Maneja los programas de tu ordenador", ""),
    ("config", "Cambia un ajuste", "<ajuste=valor>"),
    ("context", "Cuánto sitio ocupa lo hablado", ""),
    ("dataviz", "Cómo hacer gráficos y paneles que se entiendan", ""),
    ("debug", "Apunta todo lo que hace y busca qué falla", "<qué falla>"),
    ("deep-research", "Investiga en internet y entrega un informe con sus fuentes", ""),
    ("design-sync", "Lleva tu sistema de diseño a Claude Design", "<de qué proyecto>"),
    ("docs", "Documentos para escribir y compartir en claude.ai", ""),
    ("doctor", "Revisa que Claude Code esté bien puesto y lo arregla", ""),
    ("docx", "Lee, crea y cambia documentos de Word", ""),
    ("eval-builder", "Mide lo bien que revisa el código de este proyecto", "<tu pregunta>"),
    ("fast", "Pone o quita el modo rápido", "<on u off>"),
    ("fewer-permission-prompts", "Da permiso de antemano a las órdenes que solo leen", ""),
    ("focus", "Enseña solo tu mensaje, el resumen y la respuesta", "<on u off>"),
    ("goal", "Le pones una meta y no para hasta cumplirla", ""),
    ("google-workspace", "Crea y cambia documentos de tu Google Drive", ""),
    ("heapdump", "Guarda en el escritorio lo que tiene en la memoria", ""),
    ("import", "Trae los ajustes de otra IA de programar", ""),
    ("import-memory", "Trae lo que otra IA recuerda de ti", ""),
    ("init", "Escribe la guía de este proyecto, su CLAUDE.md", ""),
    ("insights", "Un informe de cómo usas Claude Code", ""),
    ("iphone-widget-builder", "Hace widgets de Claude para un iPhone", ""),
    ("list-agents", "Con qué ayudantes y otras sesiones de Claude puede hablar", ""),
    ("loop", "Repite un encargo cada cierto tiempo", "<cada cuánto y qué, como 5m mira las pruebas>"),
    ("mcp", "Las conexiones con otros programas", "<reconnect, enable o disable, y cuál>"),
    ("morning", "Tu resumen de la mañana", ""),
    ("output-style", "Su manera de contestar", "<cuál>"),
    ("pdf", "Lee, crea, une y rellena archivos PDF", ""),
    ("plugin-authoring", "Cambia Claude Code por dentro: sus paneles y lo que hace", ""),
    ("pptx", "Lee, crea y cambia presentaciones de PowerPoint", ""),
    ("recap", "Resume la conversación en una línea", ""),
    ("reload-plugins", "Pone en marcha los complementos que han cambiado", ""),
    ("reload-skills", "Vuelve a leer las habilidades que han cambiado", ""),
    ("rename", "Cambia el nombre de la conversación", "<nombre>"),
    ("run", "Abre el programa de este proyecto para ver el cambio", ""),
    ("run-skill-generator", "Le enseña a abrir el programa de este proyecto", ""),
    ("schedule", "Encargos que se hacen solos en la nube, a su hora", ""),
    ("security-review", "Revisa la seguridad de lo que ha cambiado", ""),
    ("simplify", "Limpia lo que ha cambiado, y sigue haciendo lo mismo", "<qué parte>"),
    ("skill-creator", "Crea habilidades nuevas y mejora las que hay", ""),
    ("skill-doctor", "Qué habilidades ocupan sitio sin usarse", ""),
    ("team-onboarding", "Una guía para que tu equipo empiece con Claude Code", ""),
    ("ultrareview", "Una revisión a fondo en la nube. Cuesta de 5 a 25 dólares", ""),
    ("update-config", "Cambia sus ajustes: permisos, órdenes automáticas y variables", ""),
    ("usage", "Lo que llevas gastado y lo que te queda", ""),
    ("usage-credits", "Créditos para seguir cuando llegas al límite", ""),
    ("verify", "Prueba el cambio y te dice si funciona", ""),
    ("workflow-authoring", "Cómo escribir un guion para varios ayudantes a la vez", ""),
    ("xlsx", "Lee, crea y cambia hojas de cálculo", ""),
];

/// Nombre, algo por lo que se sabe que es el de Claude y no uno que se llame igual, y lo que hace.
const AYUDANTES: &[(&str, &str, &str)] = &[
    ("claude", "catch-all", "Para lo que no encaja en ningún otro"),
    ("claude-code-guide", "claude code", "Contesta dudas sobre Claude Code"),
    ("explore", "read-only", "Busca por muchos archivos, sin tocar nada"),
    ("general-purpose", "general-purpose", "Investiga y hace encargos de varios pasos"),
    ("plan", "software architect", "Piensa cómo hacer algo antes de empezar"),
    ("statusline-setup", "status line", "Prepara la línea de abajo de Claude en el terminal"),
    ("web-fetch", "web pages", "Lee páginas de internet"),
];

/// Como los ayudantes: nombre, algo por lo que se sabe que es esa y no una que se llame igual, y lo que hace.
const HABILIDADES: &[(&str, &str, &str)] = &[
    ("apple-design", "human interface guidelines", "Revisa pantallas con las normas de diseño de Apple"),
    ("brainstorming", "before any creative work", "Piensa la idea contigo antes de hacer nada"),
    ("design-taste-frontend", "websites, landing pages, product pages", "Diseña webs con criterio y las prueba en el navegador"),
    ("design-taste-frontend-v1", "original taste-skill v1", "La versión antigua de design-taste-frontend"),
    ("diagnosing-superpowers", "superpowers session went wrong", "Busca por qué salió mal un trabajo hecho con estas habilidades"),
    ("dispatching-parallel-agents", "2+ independent tasks", "Reparte encargos sueltos entre varios ayudantes a la vez"),
    ("executing-plans", "executing an implementation plan", "Sigue un plan ya escrito, paso a paso"),
    ("finishing-a-development-branch", "implementation is complete", "Cierra un trabajo terminado y decide cómo se junta"),
    ("frontend-design", "distinctive, intentional visual design", "Diseña webs con personalidad, que no parezcan de plantilla"),
    ("high-end-visual-design", "soft contrast, generous whitespace", "Un estilo tranquilo y cuidado, con mucho aire"),
    ("impeccable", "polish or animate a frontend", "Diseña, critica y pule pantallas hasta el último detalle"),
    ("interface-design", "craft-first interface design", "Diseña paneles y herramientas que se usan a diario"),
    ("logo-design", "brand-mark design", "Crea logos, del encargo a los archivos finales"),
    ("minimalist-ui", "warm monochrome palette", "Un estilo sobrio, de revista, en un solo tono cálido"),
    ("playwright-cli", "automate browser interactions", "Maneja un navegador y prueba webs"),
    ("receiving-code-review", "receiving code review", "Comprueba una crítica antes de hacerle caso"),
    ("requesting-code-review", "verify work meets requirements", "Pide a otro ayudante que revise lo hecho"),
    ("subagent-driven-development", "plans with independent tasks", "Sigue un plan dando cada paso a un ayudante"),
    ("systematic-debugging", "any bug, test failure", "Busca la causa de un fallo antes de arreglarlo"),
    ("test-driven-development", "before writing implementation code", "Escribe la prueba primero y luego lo que la pasa"),
    ("ui-ux-pro-max", "ui/ux design intelligence", "Estilos, colores y letras para elegir al diseñar una pantalla"),
    ("using-git-worktrees", "isolation from current workspace", "Trabaja en una copia aparte, sin tocar lo que hay"),
    ("using-superpowers", "starting any conversation", "Cómo se usan estas habilidades"),
    ("verification-before-completion", "about to claim work is complete", "Comprueba que funciona antes de darlo por hecho"),
    ("writing-plans", "requirements for a multi-step task", "Escribe el plan antes de empezar"),
    ("writing-skills", "creating new skills", "Crea habilidades nuevas y las prueba"),
];

/// Lo que hace una de sus órdenes y lo que se le escribe detrás.
pub fn orden(nombre: &str) -> Option<(&'static str, &'static str)> {
    let nombre = nombre.rsplit(':').next().unwrap_or(nombre);
    ORDENES.iter().find(|una| una.0 == nombre).map(|una| (di(una.1), di(una.2)))
}

pub fn habilidad(nombre: &str, detalle: &str) -> Option<&'static str> {
    la_conocida(HABILIDADES, nombre, detalle)
}

pub fn ayudante(nombre: &str, detalle: &str) -> Option<&'static str> {
    la_conocida(AYUDANTES, nombre, detalle)
}

/// De qué clase es un ayudante, en una palabra. El que vale para todo no lleva ninguna.
pub fn clase_de_ayudante(tipo: &str) -> &str {
    match tipo {
        "Explore" => t!("Explora"),
        "Plan" => t!("Planea"),
        "general-purpose" | "claude" => "",
        otro => otro,
    }
}

fn la_conocida(tabla: &[(&str, &str, &'static str)], nombre: &str, detalle: &str) -> Option<&'static str> {
    let (nombre, detalle) = (nombre.to_lowercase(), detalle.to_lowercase());
    // Las de un complemento llevan su apellido delante.
    let nombre = nombre.rsplit(':').next().unwrap_or(&nombre);
    tabla.iter().find(|una| una.0 == nombre && detalle.contains(una.1)).map(|una| di(una.2))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_orden_se_reconoce_tambien_con_su_apellido() {
        assert_eq!(orden("compact"), Some(("Resume lo hablado para hacer sitio", "<instrucciones para resumir>")));
        assert_eq!(orden("anthropic-skills:docx"), orden("docx"));
        assert_eq!(orden("hornea"), None);
    }

    #[test]
    fn un_ayudante_que_se_llama_como_uno_de_claude_pero_es_otro_se_queda_con_lo_suyo() {
        let plan = ayudante("Plan", "Software architect agent for designing");
        assert_eq!(plan, Some("Piensa cómo hacer algo antes de empezar"));
        assert_eq!(ayudante("Plan", "Planea las comidas de la semana"), None);
    }

    #[test]
    fn una_habilidad_que_se_llama_como_otra_conocida_se_queda_con_lo_suyo() {
        let planes = habilidad("writing-plans", "Use when you have a spec or requirements for a multi-step task");
        assert_eq!(planes, Some("Escribe el plan antes de empezar"));
        assert_eq!(habilidad("superpowers:writing-plans", "Requirements for a multi-step task"), planes);
        assert_eq!(habilidad("writing-plans", "Escribe los planes del verano"), None);
        assert_eq!(habilidad("nombres", "Busca nombres"), None);
    }

    #[test]
    fn cada_una_esta_una_vez_y_cabe_en_un_renglon() {
        let ordenes: Vec<_> = ORDENES.iter().map(|una| (una.0, una.1)).collect();
        let sin_senas = |tabla: &[(&'static str, &str, &'static str)]| tabla.iter().map(|una| (una.0, una.2)).collect();
        for tabla in [ordenes, sin_senas(AYUDANTES), sin_senas(HABILIDADES)] {
            let mut nombres: Vec<&str> = tabla.iter().map(|una| una.0).collect();
            nombres.sort();
            nombres.dedup();
            assert_eq!(nombres.len(), tabla.len());
            for (nombre, detalle) in tabla {
                assert!(detalle.chars().count() <= 70 && !detalle.ends_with('.'), "{nombre}: {detalle}");
            }
        }
    }
}
