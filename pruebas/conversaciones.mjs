// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Una casa de mentira con conversaciones inventadas, para probar a buscar dentro de ellas sin que salgan las de nadie:
// hilos de Claude y de otras IA, y conversaciones de Claude que no son de ningún hilo, en dos carpetas.
//
//   conversaciones {"larga": 12, "tema": "Blanco"}   en un guion, antes de abrir
//
// `larga` son los megas que pesa «El obrador nuevo»: lo que se busca en ella queda muy lejos del final. Con
// `deNuevo`, en ese hilo se había hablado antes de otra cosa y se empezó de nuevo.
import { appendFileSync, mkdirSync, utimesSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const HORA = 3600, DIA = 24 * HORA
const ahora = Math.floor(Date.now() / 1000)
const iso = segundos => new Date(segundos * 1000).toISOString()

const texto = dicho => [{ type: 'text', text: dicho }]
const base = (cuando, resto) =>
  ({ parentUuid: 'p', isSidechain: false, ...resto, uuid: `u${cuando}`, timestamp: iso(cuando) })
const tu = (cuando, dicho) => base(cuando, { type: 'user', message: { role: 'user', content: texto(dicho) } })
const ella = (cuando, dicho) =>
  base(cuando, { message: { role: 'assistant', content: texto(dicho) }, type: 'assistant' })
const nota = (cuando, dicho) =>
  base(cuando, { type: 'user', isMeta: true, message: { role: 'user', content: dicho } })
const enCola = (cuando, dicho) => base(cuando, {
  attachment: { type: 'queued_command', prompt: dicho, commandMode: 'prompt', origin: { kind: 'human' } },
  type: 'attachment',
})
const paso = (cuando, id, orden) => base(cuando, {
  message: { role: 'assistant', content: [{ type: 'tool_use', id, name: 'Bash', input: { command: orden } }] },
  type: 'assistant',
})
const salida = (cuando, id, dicho) => base(cuando, {
  type: 'user', message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: id, content: dicho }] },
})
const nombre = dicho => ({ type: 'ai-title', aiTitle: dicho })

const LARGA_RESPUESTA = `He mirado los dos presupuestos con calma.

**El horno de piedra** cuesta más, pero gasta menos: con 40 hogazas al día se paga en unos tres años.
El eléctrico llega antes y no necesita obra.

Lo que miraría antes de decidir:

1. Si el suelo del obrador aguanta el peso. Son casi dos toneladas.
2. La salida de humos: el patio es de la comunidad y hay que pedir permiso.
3. Quién lo enciende los lunes, que tarda cinco horas en coger temperatura.

Yo pediría la visita del albañil esta semana y dejaría lo demás para después.`

const enLineas = filas => filas.map(fila => JSON.stringify(fila) + '\n').join('')

function lineas(ruta, filas, cuando) {
  writeFileSync(ruta, enLineas(filas))
  utimesSync(ruta, cuando, cuando)
}

export function inventa(datos, carpeta, { larga = 12, tema = 'Negro', deNuevo = false } = {}) {
  const [proyecto, otra, casa] = [resolve(carpeta), resolve(datos, 'la-otra-tienda'), resolve(datos, 'casa')]
  const donde = sitio => join(casa, '.claude', 'projects', sitio.replace(/[^a-zA-Z0-9]/g, '-'))
  for (const nueva of [join(datos, 'hilos'), otra, donde(proyecto), donde(otra)]) mkdirSync(nueva, { recursive: true })

  lineas(join(donde(proyecto), 'carta.jsonl'), [
    nombre('La carta de otoño'),
    tu(ahora - 30 * HORA, 'Mira la carta y dime qué falta para el otoño.'),
    paso(ahora - 30 * HORA + 20, 'c1', 'type carta.md'),
    salida(ahora - 30 * HORA + 21, 'c1', 'Pan de centeno, hogaza y molde. Esto lo dice un archivo, no una persona.'),
    ella(ahora - 30 * HORA + 60, 'Falta el pan de **centeno con nueces**, que es lo que más se pide en octubre. ' +
      'Lo pondría el primero.'),
    tu(ahora - 29 * HORA, 'vale'),
    ella(ahora - 29 * HORA + 40, 'Hecho. El centeno va arriba y el molde, por encargo.'),
    nota(ahora - 6 * HORA, 'Un aviso interno que habla del centeno y no lo ha dicho nadie.'),
    tu(ahora - 5 * HORA, 'vale'),
    ella(ahora - 5 * HORA + 30, 'Pues con eso la carta queda lista para imprimir.'),
  ], ahora - 5 * HORA)

  const obrador = join(donde(proyecto), 'obrador.jsonl')
  lineas(obrador, [
    nombre('El obrador nuevo'),
    tu(ahora - 9 * DIA, 'Tengo dos presupuestos de horno para el obrador. ¿Cuál cogerías?'),
    ella(ahora - 9 * DIA + 90, LARGA_RESPUESTA),
    enCola(ahora - 9 * DIA + 95, 'Y mira también si cabe la amasadora, que la puerta es estrecha.'),
    ella(ahora - 9 * DIA + 200, 'La amasadora mide 82 centímetros y la puerta, 80: habría que quitar el marco.'),
  ], ahora - 2 * DIA)
  const trozo = 'x'.repeat(1024 * 1024 - 400)
  for (let mega = 0; mega < larga; mega++) {
    const cuando = ahora - 8 * DIA + Math.floor(mega * 6 * DIA / larga)
    const id = `o${mega}`
    appendFileSync(obrador, enLineas([paso(cuando, id, 'type medidas.csv'), salida(cuando + 1, id, trozo)]))
  }
  const acaba = 'Las medidas ya están pasadas a la hoja. Falta la visita del albañil.'
  appendFileSync(obrador, enLineas([ella(ahora - 2 * DIA, acaba)]))
  utimesSync(obrador, ahora - 2 * DIA, ahora - 2 * DIA)

  lineas(join(donde(proyecto), 'escaparate.jsonl'), [
    nombre('Las luces del escaparate'),
    tu(ahora - 20 * DIA, 'Las luces del escaparate dan un tono muy frío. ¿Qué bombillas pongo?'),
    ella(ahora - 20 * DIA + 30, 'Bombillas de 2700 K: el pan se ve dorado. Las de ahora son de 6000 K, de quirófano.'),
  ], ahora - 20 * DIA)
  lineas(join(donde(otra), 'alquiler.jsonl'), [
    nombre('El alquiler del segundo local'),
    tu(ahora - 45 * DIA, 'El casero pide 900 al mes por el segundo local, y no tiene ni horno ni salida de humos.'),
    ella(ahora - 45 * DIA + 30, 'Sin salida de humos solo sirve de despacho: el pan habría que llevarlo hecho.'),
  ], ahora - 45 * DIA)
  // Muchas veces lo mismo, para cuando no caben todas.
  lineas(join(donde(otra), 'pedidos.jsonl'), [
    nombre('Los pedidos de la semana'),
    ...Array.from({ length: 60 }, (_, ix) =>
      tu(ahora - 60 * DIA + ix * HORA, `Apunta otro pedido, el ${ix + 1}: dos barras y una hogaza.`)),
  ], ahora - 58 * DIA)

  const persona = (cuando, dicho) => ({ Persona: { texto: dicho, imagenes: 0, cuando } })
  const turnos = Array.from({ length: 30 }, (_, ix) => `${6 + (ix >> 1)}:${ix % 2 ? '30' : '00'}, turno ${ix + 1}`)
  const respuesta = dicho => ({ Respuesta: { texto: dicho, acabada: true } })
  writeFileSync(join(datos, 'hilos', '2.json'), JSON.stringify([
    persona(ahora - 3 * DIA, 'El horario de la puerta y el de la web no dicen lo mismo. ¿Cuál está bien?'),
    respuesta('El de la puerta: los sábados se cierra a las 14:30, y en la web pone las 14:00.'),
    persona(ahora - 40 * 60, `Pásalo a limpio:\n${turnos.join('\n')}\nY el horno se apaga a las tres, no a las dos.`),
    respuesta('Listo. He puesto cada turno en su línea y he corregido la hora de apagarlo.'),
  ]))

  const hilo = (id, ia, sesion, titulo, cuando) =>
    ({ id, ia, proyecto, sesion, titulo, titulo_a_mano: false, modelo: null, modo: 'default', cuando })
  writeFileSync(join(datos, 'memoria.json'), JSON.stringify({
    tema, letra: 15, lateral: true, proyectos: [proyecto, otra], proyecto, preferidas: ['Claude'], modo: 'default',
    hilos: [
      hilo(1, 'Claude', 'carta', 'La carta de otoño', ahora - 5 * HORA),
      hilo(2, 'Codex', 'de-mentira-2', 'El horario de la puerta', ahora - 40 * 60),
      { ...hilo(3, 'Claude', 'obrador', 'El obrador nuevo', ahora - 2 * DIA), ...(deNuevo && { anterior: 'escaparate' }) },
    ],
    mesa: [[{ Hilo: 2 }]],
  }))
  return casa
}
