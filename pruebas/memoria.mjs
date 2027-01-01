// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Una memoria de mentira para probar Lup: hilos con sus charlas ya escritas, sin gastar con ninguna IA.
//
//   node pruebas/memoria.mjs <carpeta de datos> <proyecto> '{"mesa":[[1],[2]],"piezas":24,"tema":"Blanco"}'
//
// `mesa` dice qué hilos hay abiertos: cada lista es una columna. `piezas`, lo larga que es cada charla (o la de
// cada hilo: {"1":300}); con "de todo" sale una con código, tablas, listas, un error y un mensaje plegado. `nuevos` son
// los hilos que aún no han hablado; `en_otra`, los que trabajan en otra carpeta, y `sin_carpeta`, los que trabajaban en
// una que ya no existe. `lleno` dice a qué tanto por ciento va cada uno ({"1":38}), y `avisa_al`, desde cuál se avisa.
// `guardados` son cuántos hay además en la lista, sin abrir y llamados como su primera frase.
// `hace_horas` los hace más viejos, y `ayuda` es lo que el lobo tiene encendido ({"al_dia":true}).
// `modos` dice cómo pregunta cada uno ({"2":"bypassPermissions"}).
// Los lleva OpenCode, que en las pruebas es el programa de `ia-de-mentira/`; `ias` dice cuál lleva cada uno
// ({"2":"Codex"}), menos Claude, que guarda sus charlas en otro sitio.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const TITULOS = ['La carta de otoño', 'El horario de verano', 'Fotos para la web', 'Pedidos por WhatsApp', 'El pan de centeno',
  'Etiquetas de alérgenos', 'La factura del harinero', 'Un cartel para el puente']
const PREGUNTAS = [
  'Mira la carta y dime qué falta para el otoño. No cambies nada todavía.',
  '¿Y si quitamos el pan de molde? Casi nadie lo pide desde septiembre.',
  'Vale. Escríbelo con las mismas palabras que usamos en la tienda, sin florituras.',
  'Compara el horario de la web con el de la puerta, que creo que no dicen lo mismo.',
]
const RESPUESTAS = [
  'He mirado la carta y las ventas de las últimas seis semanas. Hay tres cosas que haría antes de octubre:\n\n1. **Subir el pan de calabaza** a la primera línea. Es lo que más se repite en los pedidos.\n2. Quitar el helado de la segunda página, que sigue ahí desde julio.\n3. Poner el precio de la hogaza de kilo, que ahora solo se dice de palabra.\n\nLo demás está bien como está.',
  'El pan de molde se lleva dos barras al día, y casi siempre las mismas personas. Yo lo dejaría **solo por encargo**: no ocupa horno por la mañana y nadie se queda sin él.\n\nEn la carta bastaría con una línea: `Pan de molde: encárgalo la víspera`.',
  'Hecho. He cambiado cuatro frases y no he tocado los precios. La única duda es «masa madre de tres días»: en la tienda decís «de tres días» a secas, y así lo he dejado.',
  'No dicen lo mismo. En la web el sábado cierra a las **14:00** y en la puerta pone **14:30**. También falta el lunes de feria. ¿Cuál de los dos es el bueno?',
]
const PASOS = [
  ['Read', { file_path: 'carta.md' }, '# Carta\n\nPan de pueblo\nPan de centeno\nHogaza de kilo'],
  ['Bash', { command: 'git log --oneline -5' }, '3f1c2ab Precios de septiembre\n91b0d77 La hogaza de kilo'],
  ['Grep', { pattern: 'horario', path: '.' }, 'web/index.html:42\npuerta.txt:1'],
  ['Edit', { file_path: 'carta.md', old_string: 'Helado de higo', new_string: 'Pan de calabaza' }, 'Hecho'],
]

const CON_FORMATO = `Las he pasado a una tabla:

| Día | Barras | Nota |
|---|---|---|
| Lunes | 37 | Feria del pan |
| Martes | 74 | Sin nada |

Y para sumarlas:

\`\`\`js
const total = barras.reduce((a, b) => a + b, 0)

if (total > 100) {
  console.log(total)
}
\`\`\`

Quedan **dos cosas**:

- Mirar el [horario](https://example.com)
- Subir el pan de \`calabaza\``

const ORDEN_LARGA = 'npm run un-nombre-de-orden-larguisimo -- --con-muchas-opciones --y-otra-mas'
  + ' --hasta-que-no-cabe-en-una-linea-de-la-columna --ni-aun-siendo-ancha'

/** Una charla con todas las formas que puede tener un texto. */
function deTodo() {
  const paso = (id, nombre, entrada, texto, error = false) =>
    ({ Paso: { id, nombre, entrada, resultado: { texto, error }, ayudante: [] } })
  const persona = texto => ({ Persona: { texto, imagenes: 0 } })
  const respuesta = texto => ({ Respuesta: { texto, acabada: true } })
  const lineas = (cuantas, dice) => Array.from({ length: cuantas }, (_, ix) => dice(ix + 1)).join('\n')
  return [
    persona(`Estas son las cuentas de la semana:\n${lineas(20, ix => `Día ${ix}: ${ix * 37} barras`)}`),
    respuesta(CON_FORMATO),
    persona('Pasa las pruebas y arregla lo que falle.'),
    { Pensado: { texto: 'Primero las pruebas.\nLuego, lo que falle.', acabado: true } },
    paso('uno', 'Bash', { command: 'npm test\necho listo' }, lineas(40, ix => `ok ${ix} - la hogaza ${ix} pesa bien`)),
    paso('dos', 'Edit', {
      file_path: 'src/horno.js',
      old_string: '\tif (calor) {\n\t\tsube(1)\n\t}',
      new_string: '\tif (calor > 200) {\n\t\tsube(2)\n\t}',
    }, 'Hecho'),
    paso('tres', 'Bash', { command: ORDEN_LARGA }, 'No existe esa orden', true),
    { Lista: [['Pasar las pruebas', 'Hecho'], ['Arreglar el horno', 'EnMarcha'], ['Avisar a la tienda', 'Pendiente']] },
    { Aviso: 'La conversación se ha resumido para que quepa.' },
    { Error: 'No ha podido seguir: el programa se ha cerrado sin decir por qué.' },
  ]
}

/** Una charla de `cuantas` piezas: pregunta, piensa, da unos pasos y contesta. */
function charla(id, cuantas) {
  const piezas = []
  for (let vuelta = id; piezas.length < cuantas; vuelta++) {
    piezas.push({ Persona: { texto: PREGUNTAS[vuelta % PREGUNTAS.length], imagenes: 0 } })
    piezas.push({ Pensado: { texto: 'Primero la carta y luego las ventas.', acabado: true } })
    for (let ix = 0; ix < 1 + vuelta % 3; ix++) {
      const [nombre, entrada, texto] = PASOS[(vuelta + ix) % PASOS.length]
      piezas.push({ Paso: { id: `paso-${piezas.length}`, nombre, entrada, resultado: { texto, error: false }, ayudante: [] } })
    }
    piezas.push({ Respuesta: { texto: RESPUESTAS[vuelta % RESPUESTAS.length], acabada: true } })
  }
  return piezas
}

export function prepara(datos, carpeta, como = {}) {
  const { mesa = [[1]], guardados = 0, nuevos = [], en_otra = [], sin_carpeta = [] } = como
  const { piezas = 12, tema = 'Negro', lateral = true, letra = 15, lleno = {}, avisa_al, ias = {}, hace_horas = 0, ayuda, modos = {} } = como
  const [proyecto, otra] = [resolve(carpeta), join(resolve(datos), 'otra-carpeta')]
  const donde = id => sin_carpeta.includes(id) ? `${proyecto}-que-ya-no-esta` : en_otra.includes(id) ? otra : proyecto
  for (const nueva of [join(datos, 'hilos'), otra]) mkdirSync(nueva, { recursive: true })
  const abiertos = mesa.flat()
  const ids = [...abiertos, ...Array.from({ length: guardados }, (_, ix) => Math.max(...abiertos) + 1 + ix)]
  const hilos = ids.map((id, ix) => {
    const sinHablar = nuevos.includes(id)
    if (!sinHablar) {
      const cuantas = typeof piezas === 'number' ? piezas : piezas[id] ?? 12
      const dichas = cuantas === 'de todo' ? deTodo() : charla(id, cuantas)
      writeFileSync(join(datos, 'hilos', `${id}.json`), JSON.stringify(dichas))
    }
    return {
      id, ia: ias[id] ?? 'OpenCode', proyecto: donde(id), sesion: sinHablar ? null : `de-mentira-${id}`, modelo: null, modo: modos[id] ?? 'default',
      titulo: sinHablar ? '' : abiertos.includes(id) ? TITULOS[(id - 1) % TITULOS.length] : PREGUNTAS[id % PREGUNTAS.length].slice(0, 60),
      titulo_a_mano: !sinHablar && abiertos.includes(id),
      cuando: Math.floor(Date.now() / 1000) - 600 * (ix + 1) - 3600 * hace_horas,
      lleno: lleno[id] === undefined ? null : { lleva: lleno[id] * 2000, cabe: 200000, se_resume: true },
    }
  })
  writeFileSync(join(datos, 'memoria.json'), JSON.stringify({
    tema, letra, lateral, avisa_al, proyectos: [...new Set([proyecto, ...ids.map(donde)])], proyecto, hilos,
    preferidas: ['OpenCode'], modo: 'default', ayuda,
    mesa: mesa.map(columna => columna.map(id => ({ Hilo: id }))),
  }))
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [datos, carpeta, como] = process.argv.slice(2)
  prepara(datos, carpeta, como ? JSON.parse(como) : undefined)
}
