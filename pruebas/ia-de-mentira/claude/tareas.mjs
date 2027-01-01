// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Lo que hacen los agentes del Claude de mentira y lo que les contestan sus herramientas, con la misma forma que en el
// de verdad (mirada en la 2.1.358): los sitios de una búsqueda van en «Links: […]», y lo leído, con su número delante.
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { crc32, deflateSync } from 'node:zlib'

const numera = (texto, desde = 1) => texto.split('\n').map((linea, ix) => `${desde + ix}\t${linea}`).join('\n')
const sitios = links => `Links: ${JSON.stringify(links.map(([title, url]) => ({ title, url })))}`
const internet = (query, links, dice) => ['WebSearch', { query }, `Web search results for query: "${query}"\n\n${sitios(links)}\n\n${dice}`]
const lee = (file_path, texto) => ['Read', { file_path }, numera(texto)]
const orden = (command, description, sale, mal) => ['Bash', { command, description }, sale, mal]
const busca = (pattern, archivos) => ['Grep', { pattern }, archivos.length ? `Found ${archivos.length} file${archivos.length > 1 ? 's' : ''}\n${archivos.join('\n')}` : 'No files found']
const lista = (pattern, archivos) => ['Glob', { pattern }, archivos.join('\n') || 'No files found']

const HORARIO = `// El horario de la tienda, por días.
export const HORARIO = {
  lunes: { abre: '07:30', cierra: '14:00' },
  sabado: { abre: '08:00', cierra: '14:30' },
}

/** Si a esa hora hay pan. */
export function abierto(dia, hora) {
  const suyo = HORARIO[dia]
  if (!suyo) return false
  return hora >= suyo.abre && hora < suyo.cierra
}

export default HORARIO`

const PRECIOS = `import { redondea } from './cuentas.js'

const IVA = 0.04

export class Carrito {
  constructor(panes = []) {
    this.panes = panes
  }

  total() {
    const suma = this.panes.reduce((va, pan) => va + pan.precio * pan.cuantos, 0)
    return redondea(suma * (1 + IVA))
  }
}`

const TEMA = `use gpui_kit::*;

/// Los colores de la casa: negro o blanco, y un solo azul.
#[derive(Clone, Copy)]
pub struct Tintes {
    pub pano: u32,
    pub lana: u32,
    pub azul: u32,
}

pub const NEGRO: Tintes = Tintes { pano: 0x000000, lana: 0xF2F2F2, azul: 0x2B66FF };

impl Tintes {
    pub fn letra(&self, viva: bool) -> Hsla {
        // Lo que no manda va más apagado.
        if viva { rgb(self.lana).into() } else { rgb(self.lana).opacity(0.6) }
    }
}`

const GUIA = `# Empezar en el obrador

Abre la tienda en tu ordenador en tres pasos.

1. Baja el código con \`git clone\`.
2. Pon las piezas: \`npm install\`.
3. Arranca con \`npm run dev\` y abre http://localhost:5173.

## Dónde está cada cosa

- \`src/horario.js\`: cuándo se abre.
- \`src/precios.js\`: lo que cuesta cada pan.`

const DIBUJO = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 100">
  <rect width="160" height="100" rx="12" fill="#F4E3C3"/>
  <ellipse cx="80" cy="56" rx="54" ry="26" fill="#B8722C"/>
  <ellipse cx="80" cy="50" rx="52" ry="24" fill="#D98F3F"/>
  <path d="M52 40l10 16M74 36l10 18M96 38l10 16" stroke="#F4E3C3" stroke-width="5" stroke-linecap="round"/>
</svg>`

const PRUEBAS_BIEN = '> obrador@1.0.0 test\n> node --test\n\n✔ abre a las 07:30 (0.8ms)\n✔ el sábado cierra a las 14:30 (0.3ms)\n✔ el domingo no hay pan (0.2ms)\nℹ tests 3\nℹ pass 3\nℹ fail 0'
const PRUEBAS_MAL = 'Exit code 1\n> obrador@1.0.0 test\n> node --test\n\n✔ abre a las 07:30 (0.8ms)\n✖ el carrito suma el IVA (1.4ms)\n  AssertionError: 12.47 !== 12.48\n      at src/precios.test.js:18:10\nℹ tests 14\nℹ pass 13\nℹ fail 1'

/// De qué clase es, qué se le pide y sus pasos: herramienta, con qué, qué contesta y si ha salido mal.
export const TAREAS = [
  ['Explore', 'Quejas de quien usa terminales', [
    internet('reddit terminal coding agent complaints', [
      ['What annoys you most about terminal agents?', 'https://www.reddit.com/r/commandline/comments/1abcd/annoys_you/'],
      ['Ask HN: Which coding agent do you use daily?', 'https://news.ycombinator.com/item?id=40000001'],
      ['Flicker and scrollback in long sessions', 'https://github.com/example/terminal/issues/3648'],
      ['Reading agent output without burning out', 'https://blog.example.com/reading-agents'],
    ], 'La queja que más se repite es que el texto parpadea y no se puede leer lo de antes.'),
    ['WebFetch', { url: 'https://news.ycombinator.com/item?id=40000001', prompt: 'Qué molesta' }, '# Lo que molesta\n\nDe 214 respuestas, tres quejas se llevan más de la mitad: el **parpadeo**, no saber **qué está haciendo** y perder lo de arriba.'],
    busca('parpadeo', ['src/efectos/reloj.rs', 'src/conversacion/mod.rs', 'src/terminal.rs']),
  ]],
  ['general-purpose', 'Comparar con OpenCode función a función', [
    lee('LEEME.md', '# Lup\n\nUn sitio para trabajar con muchas IA a la vez.\n\n## Qué hace\n\n- Varios chats en la misma mesa.\n- Cada cambio, a la vista antes de quedártelo.'),
    orden('git log --oneline -20', 'Mira lo último hecho', 'a526022 Llop pasa a llamarse Lup\n91b0d77 Las copias de cada IA\n3f1c2ab El buscador de lo hablado'),
    ['Write', { file_path: 'estudio/opencode.md', content: '# OpenCode\n\n- Volver a un punto anterior\n- Conexiones MCP\n- Temas y atajos propios\n\nLo que no tiene: **ver a cada agente por dentro**.' }, 'File created successfully at: estudio/opencode.md'],
  ]],
  ['Plan', 'Pensar el esquema en vivo', [
    lee('src/tema.rs', TEMA),
    lista('src/efectos/*.rs', ['src/efectos/fibra.rs', 'src/efectos/hebras.rs', 'src/efectos/mod.rs', 'src/efectos/reloj.rs']),
    lee('src/efectos/hebras.rs', TEMA),
  ]],
  ['general-purpose', 'Arreglar el horario del sábado', [
    lee('src/horario.js', HORARIO),
    ['Edit', { file_path: 'src/horario.js', old_string: "  sabado: { abre: '08:00', cierra: '14:30' },\n}", new_string: "  sabado: { abre: '08:00', cierra: '14:00' },\n  domingo: null,\n}" }, 'The file src/horario.js has been updated successfully.'],
    orden('npm test', 'Pasa las pruebas', PRUEBAS_BIEN),
  ]],
  ['general-purpose', 'Pasar las pruebas de la tienda', [
    orden('npm test', 'Pasa las pruebas', PRUEBAS_MAL, true),
    lee('src/precios.js', PRECIOS),
    orden('npm run comprueba', 'Repasa los tipos', 'Todo en orden: 42 archivos'),
  ]],
  ['code-reviewer', 'Revisar los cambios del carrito', [
    orden('git diff main -- src/precios.js', 'Mira lo que ha cambiado', '@@ -9,3 +9,4 @@\n   total() {\n-    return this.panes.length\n+    const suma = this.panes.reduce((va, pan) => va + pan.precio, 0)\n+    return redondea(suma)'),
    lee('src/precios.js', PRECIOS),
    busca('redondea', ['src/cuentas.js', 'src/precios.js']),
  ]],
  ['general-purpose', 'Escribir la guía de inicio', [
    lista('**/*.md', ['LEEME.md', 'carta.md']),
    ['Write', { file_path: 'GUIA.md', content: GUIA }, 'File created successfully at: GUIA.md'],
    lee('GUIA.md', GUIA),
  ]],
  ['general-purpose', 'Dibujar el icono del pan', [
    ['Write', { file_path: 'dibujos/pan.svg', content: DIBUJO }, 'File created successfully at: dibujos/pan.svg'],
    ['Read', { file_path: 'dibujos/hogaza.png' }, [{ type: 'image', source: { type: 'base64', media_type: 'image/png', data: '' } }]],
    ['Read', { file_path: 'dibujos/pan.svg' }, numera(DIBUJO)],
  ]],
  ['Explore', 'Find where prices are calculated', [
    busca('precio', ['src/precios.js', 'src/carta.js', 'src/pedido.js', 'web/index.html']),
    lee('src/precios.js', PRECIOS),
    lee('src/horario.js', HORARIO),
  ]],
  ['general-purpose', 'Implement the login form', [
    lee('src/carta.js', PRECIOS),
    ['Write', { file_path: 'src/entrar.js', content: "export function entrar(correo, clave) {\n  if (!correo.includes('@')) return 'Ese correo no vale'\n  return fetch('/entrar', { method: 'POST', body: JSON.stringify({ correo, clave }) })\n}" }, 'File created successfully at: src/entrar.js'],
    orden('npm test', 'Run the tests', PRUEBAS_BIEN),
  ]],
]

const [EXPLORA, , , ARREGLA, PRUEBA, , , DIBUJA] = TAREAS.map(([, , hace]) => hace)
const muchas = Array.from({ length: 12 }, (_, ix) => lee(`src/panes/${['hogaza', 'barra', 'chapata', 'molde', 'centeno', 'espelta', 'nueces', 'pasas', 'maiz', 'trenza', 'rosca', 'mollete'][ix]}.js`, PRECIOS))

/// Uno de cada: lo que se ve en un chat cuando trabaja de todo.
export const DE_TODO = [
  ...EXPLORA, 'He mirado lo que cuenta la gente. Ahora, el código.',
  ...ARREGLA, 'El horario ya está. Miro cómo se hace cada pan.',
  ...muchas, ...PRUEBA, ...DIBUJA, 'Hecho. Queda **un céntimo** de diferencia en el carrito.',
]

/// Un chat muy largo: esos mismos pasos una y otra vez, hasta llegar a cuantos.
export const largo = cuantos => Array.from({ length: cuantos }, (_, ix) => DE_TODO[ix % DE_TODO.length])

/// Lo que se escribe existe de verdad, en la carpeta de las pruebas: si no, no habría imagen que enseñar.
export function prepara() {
  mkdirSync('dibujos', { recursive: true })
  writeFileSync('dibujos/hogaza.png', png(240, 150))
}

export function escribe({ file_path, content }) {
  mkdirSync(dirname(file_path), { recursive: true })
  writeFileSync(file_path, content)
}

/// Una foto pequeña hecha a mano: una hogaza sobre la mesa.
function png(ancho, alto) {
  const filas = Buffer.alloc((ancho * 3 + 1) * alto)
  for (let y = 0; y < alto; y++) for (let x = 0; x < ancho; x++) {
    const lejos = Math.hypot((x - ancho / 2) / 88, (y - alto / 2 - 6) / 48)
    const greña = Math.abs(((x - y * 0.6) % 44) - 22) < 3 && lejos < 0.8
    const color = lejos > 1 ? [38 + y / 6, 34 + y / 7, 32] : greña ? [246, 224, 184] : [214 - lejos * 70, 142 - lejos * 62, 66 - lejos * 30]
    filas.set(color.map(Math.round), y * (ancho * 3 + 1) + 1 + x * 3)
  }
  const trozo = (tipo, datos) => {
    const [largo, suma, cuerpo] = [Buffer.alloc(4), Buffer.alloc(4), Buffer.concat([Buffer.from(tipo), datos])]
    largo.writeUInt32BE(datos.length)
    suma.writeUInt32BE(crc32(cuerpo))
    return Buffer.concat([largo, cuerpo, suma])
  }
  const cabeza = Buffer.alloc(13)
  cabeza.writeUInt32BE(ancho)
  cabeza.writeUInt32BE(alto, 4)
  cabeza.set([8, 2], 8)
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), trozo('IHDR', cabeza), trozo('IDAT', deflateSync(filas)), trozo('IEND', Buffer.alloc(0))])
}
