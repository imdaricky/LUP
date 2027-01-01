// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Un Claude Code de mentira, para probar los permisos sin gastar. Hace lo que diga la primera palabra del mensaje:
//   permiso      pide permiso para una orden y espera
//   delicado     lo mismo, pero de los que solo se conceden manteniendo pulsado
//   pregunta     hace dos preguntas, una con varias respuestas, y espera
//   piensa 8     no dice nada durante esos segundos
//   agentes 3    apunta tres pasos, lanza tres agentes y una orden de fondo, y acaba su turno mientras siguen
//   retoca       toca de verdad los archivos del proyecto de usar y tirar (cambia.mjs)
//   agentes 9 permiso   lo mismo, y el cuarto pide permiso a mitad y espera
//   de todo      busca, lee, escribe, pasa las pruebas y dibuja: un paso de cada, y muchas lecturas seguidas
//   largo 400    un chat con esos pasos, de golpe
//   trabaja 4    da cuatro pasos de segundo y medio. Entre uno y otro lee lo que le hayan escrito, como el de verdad
//   cambia …     cambia de verdad carta.md y horario.md, en la carpeta en la que se prueba
//   arregla …    otra vez carta.md, notas.md y una orden de consola, que no cambia nada
//   /compact     resume lo anterior
// Con una casa de mentira (CLAUDE_CASA) lo apunta todo como el de verdad, y entonces sabe seguir una conversación por la
// mitad y devolver los archivos a como estaban (apuntes.mjs).
// Con la orden «cuentas» del guion dice además los modelos del de verdad (2.1.358) y lo gastado del plan, y sabe entrar.
// Si se enciende lo del móvil, a los tres segundos le escriben desde allí. Con CLAUDE_SIN_MOVIL, dice que no puede.
// Sabe además de conexiones: cómo están, volver a conectar, encender y apagar.
// Lo que le llega lo apunta en el archivo CLAUDE_OYE.
import { appendFileSync, existsSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { cambia } from './cambia.mjs'
import { DE_TODO, TAREAS, escribe, largo, prepara } from './tareas.mjs'
import * as apuntes from './apuntes.mjs'
import { apunta as apuntaLoQueVe } from '../que-ve.mjs'

const cuentas = process.env.LUP_CUENTAS
const dentro = cuentas && join(cuentas, 'dentro', 'claude')
if (process.argv[2] === 'auth') {
  if (process.argv[3] === 'status') process.exit(existsSync(dentro) ? 0 : 1)
  console.log('Opening browser to sign in…\nIf the browser didn\'t open, visit: https://example.com/oauth/authorize?client_id=lup')
  await new Promise(sigue => setTimeout(sigue, Number(process.env.LUP_TARDA ?? 4000)))
  writeFileSync(dentro, '')
  process.exit(0)
}

const manda = cosa => process.stdout.write(`${JSON.stringify(cosa)}\n`)
const pausa = ms => new Promise(sigue => setTimeout(sigue, ms))
const apunta = texto => process.env.CLAUDE_OYE && appendFileSync(process.env.CLAUDE_OYE, `${texto}\n`)
const usage = { input_tokens: 30_000, output_tokens: 10 }
const esperan = new Map()
let turnos = 0
/// Lo que le han escrito y aún no ha leído. Con uno que no puede esperar, `corta` deja lo que esté haciendo.
let cola = []
let enMarcha = false
let corta = () => {}

// Un recado suelto, como los del lobo: contesta y se va.
if (process.argv.includes('--system-prompt')) {
  let leido = ''
  for await (const trozo of process.stdin) leido += trozo
  const encargo = process.argv[process.argv.indexOf('--system-prompt') + 1]
  const borrador = leido.match(/<borrador>\n([^]*)\n<\/borrador>/)?.[1]
  const dice = borrador ?? leido.match(/Persona: (.*)/)?.[1] ?? ''
  const que = borrador ? 'que ordene' : encargo.includes('acaba de volver') ? 'que cuente' : 'un título'
  apunta(`le piden ${que} (${process.env.ANTHROPIC_API_KEY ? 'con clave' : 'sin clave'}): ${dice.split('\n')[0].slice(0, 60)}`)
  await pausa(que === 'un título' ? 700 : 1500)
  const mal = dice.startsWith('falla')
  const contesta = {
    'un título': () => `Título claro: ${dice.split(' ').slice(0, 4).join(' ')}`,
    'que cuente': () => 'Pediste: revisar la carta de otoño y arreglar lo que no cuadre con la tienda.\nHecho: ha cambiado carta.md y horario.md, y las pruebas pasan.\nFalta: subir el pan de calabaza a la primera línea; no se ha atrevido sin preguntarte.\nTe toca: decir si el sábado cerráis a las 14:00 o a las 14:30.',
    'que ordene': () => `Modelo: Sonnet 5.6\nPiensa: medium\nPorque: toca dos archivos y es de cada día\nPetición:\nArregla la carta de la web para que diga lo mismo que la de la tienda:\n\n- Quita el helado, que ya no se vende.\n- Sube el pan de calabaza a la primera línea.\n- Pon el precio de la hogaza de kilo.\n\nNo cambies los demás precios.${borrador?.includes('[clave-1]') ? ' Usa [clave-1].' : ''}`,
  }
  manda({ type: 'result', is_error: mal, result: mal ? 'Has llegado al límite de tu plan' : contesta[que](), usage: { input_tokens: 1_050, output_tokens: 25 } })
  process.exit(0)
}

if (apuntes.falla) {
  manda({ type: 'result', subtype: 'error_during_execution', is_error: true, errors: [apuntes.falla] })
  process.exit(1)
}
apuntaLoQueVe('claude')
// Con qué paga, como lo cuenta el de verdad al saludar. Con CLAUDE_CON_AJUSTES, lleva una clave en los suyos.
const { ANTHROPIC_API_KEY, ANTHROPIC_AUTH_TOKEN, CLAUDE_CON_AJUSTES } = process.env
const con_clave = ANTHROPIC_AUTH_TOKEN || ANTHROPIC_API_KEY
const account = { apiProvider: 'firstParty', tokenSource: ANTHROPIC_AUTH_TOKEN ? 'ANTHROPIC_AUTH_TOKEN' : !con_clave && cuentas && existsSync(dentro) ? 'claude.ai' : 'none',
  apiKeySource: CLAUDE_CON_AJUSTES ? 'apiKeyHelper' : ANTHROPIC_API_KEY ? 'ANTHROPIC_API_KEY' : 'none' }
const pedido = process.argv.includes('--model') && process.argv[process.argv.indexOf('--model') + 1]

const suceso = event => manda({ type: 'stream_event', parent_tool_use_id: null, event })

function pide(id, delicado, mas) {
  const input = { command: 'echo uno > uno.txt', description: 'Escribe uno' }
  const request = { subtype: 'can_use_tool', tool_name: 'Bash', input, ...(delicado && { default_to_no: true }), ...mas }
  manda({ type: 'control_request', request_id: id, request })
  return new Promise(sigue => esperan.set(id, sigue))
}

const PREGUNTAS = [
  { question: '¿A qué hora cierra el sábado?', header: 'Horario', multiSelect: false,
    options: [{ label: 'A las 14:00', description: 'Lo que dice la web' }, { label: 'A las 14:30', description: 'Lo que pone en la puerta' }] },
  { question: '¿Qué panes suben a la primera línea?', header: 'Carta', multiSelect: true,
    options: [{ label: 'Calabaza', description: '' }, { label: 'Centeno', description: '' }, { label: 'Nueces', description: '' }] },
]

function pregunta(id) {
  const request = { subtype: 'can_use_tool', tool_name: 'AskUserQuestion', input: { questions: PREGUNTAS } }
  manda({ type: 'control_request', request_id: id, request })
  return new Promise(sigue => esperan.set(id, sigue))
}

/// Repite lo que le escriben, como el de verdad si se le pide.
const repite = (uuid, content, mas) => process.argv.includes('--replay-user-messages') &&
  manda({ type: 'user', message: { role: 'user', content }, parent_tool_use_id: null, uuid, isReplay: true, ...mas })

function movil(request_id, { enabled }) {
  const contesta = (subtype, mas) => manda({ type: 'control_response', response: { subtype, request_id, ...mas } })
  if (!enabled) return contesta('success', {})
  if (process.env.CLAUDE_SIN_MOVIL) return contesta('error', { error: 'Remote Control is not available for this account' })
  setTimeout(() => {
    contesta('success', { response: { session_url: 'https://claude.ai/code/session_01DeMentiraDeMentiraDeMe', bridge_epoch: 1 } })
    manda({ type: 'system', subtype: 'bridge_state', state: 'connected', bridge_epoch: 1 })
  }, 1500)
  setTimeout(() => {
    const texto = 'Desde el sofá: ¿y el pan de nueces?'
    repite(`movil-${turnos}`, [{ type: 'text', text: texto }], { origin: { kind: 'human' } })
    turno(texto)
  }, 4500)
}

const cuenta = (uuid, state) => uuid && manda({ type: 'command_lifecycle', command_uuid: uuid, state })

/// Lo lee: lo repite y dice que ha empezado con ello.
function lee({ uuid, content, texto }, a_mitad) {
  if (a_mitad) apuntes.a_mitad(uuid, texto)
  else apuntes.persona(uuid, content)
  repite(uuid, content)
  cuenta(uuid, 'started')
}

function llega(mensaje) {
  cuenta(mensaje.uuid, 'queued')
  if (mensaje.priority === 'now') {
    cola.unshift(mensaje)
    corta()
  } else cola.push(mensaje)
  atiende()
}

async function atiende() {
  if (enMarcha) return
  enMarcha = true
  while (cola.length) {
    const mensaje = cola.shift()
    lee(mensaje)
    await turno(mensaje.texto)
  }
  enMarcha = false
}

/// Los pasos de «trabaja». Devuelve lo que ha leído por el camino, o nada si lo ha dejado.
async function pasos(cuantos, id) {
  const leido = []
  for (let n = 1; n <= cuantos; n++) {
    const paso = `${id}-${n}`
    dePrincipal([{ type: 'tool_use', id: paso, name: 'Bash', input: { command: `npm run paso-${n}`, description: `Paso ${n}` } }])
    const seguir = await Promise.race([pausa(1500).then(() => true), new Promise(sigue => { corta = () => sigue(false) })])
    corta = () => {}
    contesta(paso, `Paso ${n}, hecho`)
    if (!seguir) return
    for (const mensaje of cola.filter(uno => uno.priority === 'next')) {
      lee(mensaje, true)
      leido.push(mensaje.texto)
    }
    cola = cola.filter(uno => uno.priority !== 'next')
  }
  return leido
}

// Lo que cuenta de sus agentes la 2.1.356, recortado. Lo que hace cada uno, en tareas.mjs.
const parados = new Map()
function dePrincipal(content) {
  apuntes.ella(content)
  manda({ type: 'assistant', parent_tool_use_id: null, message: { id: `p${Math.random()}`, content } })
}
function contesta(tool_use_id, content, mas) {
  apuntes.contesta(tool_use_id, content, mas?.tool_use_result)
  manda({ type: 'user', parent_tool_use_id: null, message: { role: 'user', content: [{ type: 'tool_result', tool_use_id, content }] }, ...mas })
}
const sistema = (subtype, mas) => manda({ type: 'system', subtype, ...mas })
const fondo = new Map()
const cuentaElFondo = () => sistema('background_tasks_changed', { tasks: [...fondo].map(([task_id, description]) => ({ task_id, task_type: task_id.startsWith('t-') ? 'local_agent' : 'local_bash', description })) })

async function agente(n, id, pidePermiso) {
  const [tipo, tarea, hace] = TAREAS[n % TAREAS.length]
  const description = n < TAREAS.length ? tarea : `${tarea}, parte ${Math.floor(n / TAREAS.length) + 1}`
  const [task_id, tool_use_id] = [`t-${id}-${n}`, `${id}-agente-${n}`]
  const prompt = `${description}. Contesta en español y con enlaces.`
  dePrincipal([{ type: 'tool_use', id: tool_use_id, name: 'Agent', input: { description, subagent_type: tipo, prompt, run_in_background: true } }])
  fondo.set(task_id, description)
  cuentaElFondo()
  sistema('task_started', { task_id, tool_use_id, description, subagent_type: tipo, is_backgrounded: true, spawn_depth: 1, task_type: 'local_agent', prompt })
  contesta(tool_use_id, [{ type: 'text', text: 'Async agent launched successfully. (This tool result is internal metadata)' }])
  let parado = false
  parados.set(task_id, () => { parado = true })
  const suyo = content => manda({ type: 'assistant', parent_tool_use_id: tool_use_id, message: { id: `a${Math.random()}`, model: n === 2 ? 'claude-opus-5-6' : 'claude-haiku-5-5', content } })
  for (let paso = 0; paso < 6 && !parado; paso++) {
    const [name, input, sale, mal] = hace[paso % hace.length]
    const suPaso = `${tool_use_id}-${paso}`
    suyo([{ type: 'tool_use', id: suPaso, name, input }])
    sistema('task_progress', { task_id, tool_use_id, usage: { total_tokens: 9_300 * (paso + 1), tool_uses: paso + 1 } })
    if (pidePermiso && paso === 2) await pide(`${task_id}-permiso`, false, { agent_id: task_id, tool_name: name, input })
    if (name === 'Write') escribe(input)
    await pausa(900 + 350 * (n % 9))
    manda({ type: 'user', parent_tool_use_id: tool_use_id, message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: suPaso, content: sale, is_error: mal }] } })
  }
  if (!parado) suyo([{ type: 'text', text: `Hecho: **${description}**. He encontrado tres cosas.` }])
  acaba(task_id, tool_use_id, parado ? 'stopped' : n === 4 ? 'failed' : 'completed')
}

function acaba(task_id, tool_use_id, status) {
  if (!fondo.delete(task_id)) return
  sistema('task_notification', { task_id, tool_use_id, status, summary: 'Hecho', usage: { total_tokens: 61_200 } })
  cuentaElFondo()
}

async function ordenDeFondo(id) {
  const [task_id, tool_use_id, description] = [`b-${id}`, `${id}-orden`, 'Arranca la web de pruebas']
  const salida = join(mkdtempSync(join(tmpdir(), 'lup-orden-')), 'b.output')
  dePrincipal([{ type: 'tool_use', id: tool_use_id, name: 'Bash', input: { command: 'npm run dev -- --port 5173', description, run_in_background: true } }])
  fondo.set(task_id, description)
  cuentaElFondo()
  sistema('task_started', { task_id, tool_use_id, description, is_backgrounded: true, task_type: 'local_bash' })
  contesta(tool_use_id, `Command running in background with ID: ${task_id}. Output is being written to: ${salida}. You will be notified when it completes.`)
  let parado = false
  parados.set(task_id, () => { parado = true })
  for (let n = 1; !parado && n < 60; n++) {
    appendFileSync(salida, `[${n}] GET /panel 200 en ${3 + n} ms\n`)
    await pausa(700)
  }
  acaba(task_id, tool_use_id, 'stopped')
}

async function reparte(cuantos, id, conPermiso) {
  prepara()
  const pasos = ['Repartir el trabajo', 'Juntar lo que traigan', 'Escribir la lista']
  for (const [n, subject] of pasos.entries()) {
    dePrincipal([{ type: 'tool_use', id: `${id}-crea-${n}`, name: 'TaskCreate', input: { subject, description: subject } }])
    contesta(`${id}-crea-${n}`, `Task #${n + 1} created successfully: ${subject}`)
  }
  const pon = (taskId, status) => dePrincipal([{ type: 'tool_use', id: `${id}-pon-${taskId}-${status}`, name: 'TaskUpdate', input: { taskId, status } }])
  pon('1', 'in_progress')
  await pausa(400)
  const suyos = []
  for (let n = 0; n < cuantos; n++) {
    suyos.push(agente(n, id, conPermiso && n === 3))
    await pausa(150)
  }
  // Cuando vuelven todos sigue ella sola, como la de verdad.
  Promise.all(suyos).then(async () => {
    await pausa(700)
    suceso({ type: 'message_start', message: { id: `${id}-vuelta`, usage } })
    pon('2', 'completed')
    pon('3', 'in_progress')
    await pausa(900)
    pon('3', 'completed')
    suceso({ type: 'content_block_delta', delta: { type: 'text_delta', text: 'Ya han vuelto todos. Lo he juntado en una lista.' } })
    suceso({ type: 'content_block_stop' })
    manda({ type: 'result', subtype: 'success', is_error: false })
  })
  if (cuantos > 1) ordenDeFondo(id)
  await pausa(600)
  pon('1', 'completed')
  pon('2', 'in_progress')
  await pausa(1500)
}

/// Los pasos que se le digan, uno detrás de otro; las frases sueltas las dice.
async function haz(pasos, id, cada) {
  prepara()
  for (const [n, paso] of pasos.entries()) {
    if (typeof paso === 'string') {
      suceso({ type: 'content_block_delta', delta: { type: 'text_delta', text: paso } })
      suceso({ type: 'content_block_stop' })
      continue
    }
    const [name, input, sale, mal] = paso
    dePrincipal([{ type: 'tool_use', id: `${id}-${n}`, name, input }])
    if (name === 'Write') escribe(input)
    if (cada) await pausa(cada)
    contesta(`${id}-${n}`, sale, mal && { message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: `${id}-${n}`, content: sale, is_error: true }] } })
  }
}

const HORARIO = '# Horario\n\nLunes a viernes, de 7:00 a 20:00\nSábados, de 8:00 a 14:30\n'
const cambiado = (de, a) => [de, a, habia => habia?.includes(de) ? habia.replace(de, a) : `${habia ?? ''}${a}\n`]
/// Lo que cambia con cada palabra: el archivo y, si no es nuevo, qué por qué.
const TANDAS = {
  cambia: [['carta.md', ...cambiado('Helado de higo, 2,50 €', 'Pan de calabaza, 3,10 €')], ['horario.md', null, HORARIO, () => HORARIO]],
  arregla: [['carta.md', ...cambiado('Pan de pueblo, 2,40 €', 'Pan de pueblo, 2,60 €')], ['notas.md', ...cambiado('- Llamar al molino', '- Llamar al molino (hecho)')]],
}

async function cambia_archivos(que, id) {
  for (const [n, [nombre, de, a, como]] of TANDAS[que].entries()) {
    const file_path = join(process.cwd(), nombre)
    const paso = `${id}-${n}`
    dePrincipal([{ type: 'tool_use', id: paso, name: de ? 'Edit' : 'Write', input: de ? { file_path, old_string: de, new_string: a } : { file_path, content: a } }])
    await pausa(250)
    contesta(paso, 'The file has been updated successfully.', { tool_use_result: apuntes.escribe(nombre, como) })
  }
  if (que !== 'arregla') return
  dePrincipal([{ type: 'tool_use', id: `${id}-orden`, name: 'Bash', input: { command: 'npm run publica -- --carta', description: 'Publica la carta en la web' } }])
  await pausa(400)
  contesta(`${id}-orden`, 'Publicada')
}

const RESUMEN = 'La persona lleva la carta de una panadería. Se ha cambiado el helado por pan de calabaza, a 3,10 €, y se ha escrito el horario en horario.md. Falta revisar los precios.'
function compacta() {
  apuntes.resume(RESUMEN)
  manda({ type: 'system', subtype: 'compact_boundary', session_id: apuntes.sesion, compact_metadata: { trigger: 'manual', pre_tokens: 120_000 } })
  manda({ type: 'user', isSynthetic: true, message: { role: 'user', content: RESUMEN }, parent_tool_use_id: null })
  manda({ type: 'result', subtype: 'success', is_error: false, result: '' })
}

async function turno(todo) {
  // Lo que Lup le cuenta va delante, y no es de la persona.
  const texto = todo.replace(/^<system-reminder>[^]*?<\/system-reminder>\s*/, '')
  const id = `m${++turnos}`
  const [que, cuanto, mas] = texto.trim().split(/\s+/)
  manda({ type: 'system', subtype: 'init', session_id: apuntes.sesion, model: con_clave && pedido ? pedido : cuentas ? 'claude-opus-5-6' : 'claude-haiku-5-5', permissionMode: 'default' })
  suceso({ type: 'message_start', message: { id, usage } })
  const mal = con_clave?.includes('caducada') ? 'API Error: 401 {"type":"error","error":{"type":"authentication_error"}}' : con_clave?.includes('seca') && 'API Error: 402 Insufficient credits'
  const falla = mal || (cuentas && !con_clave && !CLAUDE_CON_AJUSTES && !existsSync(dentro) && 'Not logged in · Please run /login')
  if (falla) {
    manda({ type: 'assistant', parent_tool_use_id: null, is_api_error_message: true, message: { id: `${id}-mal`, content: [{ type: 'text', text: falla }] } })
    return manda({ type: 'result', subtype: 'success', is_error: true, result: falla })
  }
  if (que === 'permiso' || que === 'delicado') await pide(`p${turnos}`, que === 'delicado')
  if (que === 'pregunta') await pregunta(`p${turnos}`)
  if (que === 'piensa') await pausa(1000 * Number(cuanto || 5))
  if (que === 'retoca') {
    let paso = 0
    await cambia(async (name, input) => {
      const suyo = `${id}-${++paso}`
      dePrincipal([{ type: 'tool_use', id: suyo, name, input }])
      await pausa(80)
      contesta(suyo, 'Hecho')
    }, pausa)
  }
  if (que === '/compact') return compacta()
  if (TANDAS[que]) await cambia_archivos(que, id)
  if (que === 'agentes') await reparte(Number(cuanto || 3), id, mas === 'permiso')
  if (que === 'de') await haz(DE_TODO, id, Number(mas || 250))
  if (que === 'largo') await haz(largo(Number(cuanto || 400)), id, 0)
  const leido = que === 'trabaja' ? await pasos(Number(cuanto || 4), id) : []
  if (!leido) return manda({ type: 'result', subtype: 'success', is_error: false, terminal_reason: 'aborted_tools' })
  const dicho = `Hecho **${texto.slice(0, 30)}**.${leido.map(uno => ` Y también lo que me has dicho: ${uno}.`).join('')}`
  suceso({ type: 'content_block_delta', delta: { type: 'text_delta', text: dicho } })
  suceso({ type: 'content_block_stop' })
  apuntes.ella([{ type: 'text', text: dicho }])
  if (cuentas && !con_clave) {
    const en = horas => Math.floor(Date.now() / 1000) + horas * 3600
    manda({ type: 'rate_limit_event', rate_limit_info: { unifiedWindows: {
      five_hour: { utilization: 0.24, resetsAt: en(2.4) }, seven_day: { utilization: Number(process.env.LUP_GASTADO ?? 0.61), resetsAt: en(98) } } } })
  }
  manda({ type: 'result', subtype: 'success', is_error: false })
}

const NIVELES = ['low', 'medium', 'high', 'xhigh', 'max']
const uno = (value, displayName, description, supportedEffortLevels) => ({ value, displayName, description, supportsEffort: !!supportedEffortLevels, supportedEffortLevels })
const DE_VERDAD = [uno('opus', 'Opus 5.6', 'For complex work and everyday tasks', NIVELES), uno('claude-fable-5-2', 'Fable 5.2', 'For your toughest challenges', NIVELES),
  uno('sonnet', 'Sonnet 5.6', 'Most efficient for simpler tasks', NIVELES), uno('haiku', 'Haiku 5.5', 'Fastest for quick answers')]

const CONTESTA = {
  initialize: cuentas ? { models: DE_VERDAD, commands: [], agents: [], account } : { models: [{ value: 'haiku', displayName: 'Haiku', description: 'De mentira' }], commands: [], agents: [] },
  get_settings: { applied: cuentas ? { model: (con_clave && pedido) || 'claude-opus-5-6', effort: 'high' } : { model: 'haiku' } },
  get_context_usage: { maxTokens: 200_000, totalTokens: 30_000, isAutoCompactEnabled: true },
}

/// Las conexiones de mentira: una que va, una que tarda, una que falla y una de la cuenta, que no sale en ningún archivo.
const conexiones = {
  panes: { status: 'connected', scope: 'project', tools: [{ name: 'hornear' }, { name: 'pesar' }, { name: 'repartir' }] },
  mapas: { status: 'failed', scope: 'project', error: 'Connection closed' },
  calendario: { status: 'pending', scope: 'user' },
  correo: { status: 'needs-auth', scope: 'claudeai' },
}
setTimeout(() => { if (conexiones.calendario.status === 'pending') conexiones.calendario = { status: 'connected', scope: 'user', tools: [{ name: 'mirar' }] } }, 9000)

function conexion(request_id, { subtype, serverName, enabled }) {
  const contesta = (como, mas) => manda({ type: 'control_response', response: { subtype: como, request_id, ...mas } })
  if (subtype === 'mcp_status') {
    const mcpServers = Object.entries(conexiones).map(([name, una]) => ({ name, ...una, config: { env: { CLAVE: 'no-se-tiene-que-ver' } } }))
    return contesta('success', { response: { mcpServers } })
  }
  apunta(`le piden: ${subtype === 'mcp_toggle' ? (enabled ? 'encender' : 'apagar') : 'volver a conectar'} «${serverName}»`)
  const una = conexiones[serverName]
  if (subtype === 'mcp_toggle') conexiones[serverName] = { ...una, status: enabled ? 'connected' : 'disabled', error: undefined }
  else if (una.status === 'needs-auth') return contesta('error', { error: 'Server requires 401 authentication' })
  else conexiones[serverName] = { status: 'connected', scope: una.scope, tools: [{ name: 'rutas' }, { name: 'calles' }] }
  contesta('success', { response: {} })
}

for await (const linea of createInterface({ input: process.stdin })) {
  if (!linea.trim()) continue
  const { type, request_id, request, message, response, uuid, priority } = JSON.parse(linea)
  if (type === 'control_request' && request.subtype === 'remote_control') {
    apunta(`le piden: ${request.enabled ? `seguir en el móvil «${request.name}»` : 'dejar el móvil'}`)
    movil(request_id, request)
  } else if (type === 'control_request' && request.subtype === 'cancel_async_message') {
    const cancelled = cola.some(uno => uno.uuid === request.message_uuid)
    cola = cola.filter(uno => uno.uuid !== request.message_uuid)
    apunta(`le retiran un mensaje: ${cancelled ? 'a tiempo' : 'tarde'}`)
    if (cancelled) cuenta(request.message_uuid, 'cancelled')
    manda({ type: 'control_response', response: { subtype: 'success', request_id, response: { cancelled, message_uuid: request.message_uuid } } })
  } else if (type === 'control_request' && request.subtype.startsWith('mcp_')) {
    conexion(request_id, request)
  } else if (type === 'control_request' && request.subtype === 'stop_task') {
    apunta(`le paran: ${request.task_id}`)
    parados.get(request.task_id)?.()
    manda({ type: 'control_response', response: { subtype: 'success', request_id, response: {} } })
  } else if (type === 'control_request' && request.subtype === 'rewind_files') {
    apunta(`${request.dry_run ? 'le preguntan qué volvería' : 'le piden que vuelvan los archivos'}`)
    manda({ type: 'control_response', response: { subtype: 'success', request_id, response: apuntes.devuelve(request) } })
  } else if (type === 'control_request') {
    manda({ type: 'control_response', response: { subtype: 'success', request_id, response: CONTESTA[request.subtype] ?? {} } })
  } else if (type === 'user') {
    const texto = message.content.map(parte => parte.text ?? '').join(' ')
    apunta(`le dicen${priority ? ` (${priority})` : ''}: ${texto}`)
    llega({ uuid, content: message.content, texto, priority })
  } else if (type === 'control_response') {
    const { behavior, message: porque, updatedInput } = response.response ?? {}
    const elegido = updatedInput?.answers ? JSON.stringify(updatedInput.answers) : ''
    apunta(`le contestan: ${behavior ?? response.subtype}${porque ? `, ${porque}` : ""}${elegido && `, ${elegido}`}`)
    esperan.get(response.request_id)?.()
  }
}
