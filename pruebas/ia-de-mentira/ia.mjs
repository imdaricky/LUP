// Una IA de mentira que habla la lengua común («Agent Client Protocol»), para ver Lup trabajando, esperando
// o fallando sin gastar. Hace lo que diga la primera palabra del mensaje, y el número son los segundos:
//   trabaja 8    piensa, usa herramientas y contesta a trozos
//   piensa 8     no dice nada en todo ese rato
//   permiso      pide permiso y espera
//   falla        se para con un error
//   vete         se cierra a mitad, sin decir nada
//   llena 45     dice que el chat va al 45 % y que sabe resumir; si luego se le pide, baja al 6 %
//   cambia       cambia archivos de la carpeta en la que está, cada IA los suyos. Si se le dice «nul», deja uno que se
//                llama así, como hace cualquier «orden > nul» en Git Bash
//   edita carta.md helado>pan; crea a.md hola; borra b.md; ordena b.md hola
//                cambia esos archivos uno a uno y lo cuenta como OpenCode 2.6.7: el archivo entero, antes y después.
//                Lo de «ordena» lo hace con una orden de consola, que no cuenta qué ha cambiado
//   di hola      contesta eso mismo
// Con la orden «cuentas» del guion (cuentas.mjs), además, no contesta hasta que se entra: «login» lo hace solo en un par
// de segundos, y una «vieja» no sabe hablar la lengua común.
// Lo que le llega, tal cual, queda en oido.txt, con la memoria de la prueba.
import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { createInterface } from 'node:readline'
import { apunta } from './que-ve.mjs'

const manda = cosa => process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', ...cosa })}\n`)
const pausa = ms => new Promise(sigue => setTimeout(sigue, ms))
const FRASE = 'He mirado la carta y las ventas de estas semanas. El pan de calabaza es lo que más se repite en los pedidos, '
  + 'así que lo subiría a la primera línea. El helado sigue en la segunda página desde julio y ya no se hace. '
  + 'Lo demás está bien como está, y no he tocado los precios. '
const PASOS = [['Leer carta.md', 'read', { file_path: 'carta.md' }], ['git log --oneline -5', 'execute', { command: 'git log --oneline -5' }],
  ['Buscar «horario»', 'search', { pattern: 'horario' }]]

// Con qué nombre la han llamado: el de su .cmd.
const quien = process.argv[2] ?? 'opencode'
const ordenes = process.argv.slice(3)
const cuentas = process.env.LUP_CUENTAS
const mio = clase => join(cuentas, clase, quien)
const dentro = () => !cuentas || quien === 'opencode' || existsSync(mio('dentro'))

if (/^(login|auth)$/.test(ordenes[0])) {
  if (ordenes.some(orden => orden.endsWith('status'))) process.exit(dentro() ? 0 : 1)
  const con_codigo = ordenes.some(orden => orden.startsWith('--device'))
  console.log('Opening your browser to sign in...')
  console.log(con_codigo ? 'Visit https://example.com/login/device and enter code WDJB-MJHT'
    : 'If it does not open, visit: https://example.com/oauth/authorize?client_id=lup')
  await pausa(Number(process.env.LUP_TARDA ?? 4000))
  if (process.env.LUP_NO_ENTRA) {
    console.error('The sign-in was cancelled in the browser.')
    process.exit(1)
  }
  writeFileSync(mio('dentro'), '')
  process.exit(0)
}
if (cuentas && existsSync(mio('viejas'))) {
  console.error(`Error: unknown command "${ordenes[0]}"`)
  process.exit(1)
}

apunta(quien)
// OpenCode da los modelos de los proveedores de los que encuentra la clave, y los suyos.
const DE_CADA_UNO = { OPENROUTER_API_KEY: ['openrouter', 'OpenRouter', ['anthropic/claude-sonnet-5.6', 'openai/gpt-6.3-astra', 'z-ai/glm-5.4', 'google/gemini-3.5-flash']],
  DEEPSEEK_API_KEY: ['deepseek', 'DeepSeek', ['deepseek-flash', 'deepseek-pro']], GROQ_API_KEY: ['groq', 'Groq', ['openai/gpt-oss-120b']] }
const suyos = [['opencode/big-pickle', 'OpenCode Zen / Big Pickle'], ...Object.entries(DE_CADA_UNO).filter(([variable]) => process.env[variable])
  .flatMap(([, [id, nombre, modelos]]) => modelos.map(uno => [`${id}/${uno}`, `${nombre} / ${uno.split('/').at(-1)}`])),
  // Y los que le cuentan, que no están en su catálogo.
  ...Object.entries(JSON.parse(process.env.OPENCODE_CONFIG_CONTENT || '{}').provider ?? {}).flatMap(([id, { name, models }]) => Object.entries(models).map(([uno, { name: suyo }]) => [`${id}/${uno}`, `${name} / ${suyo}`]))]
let elegido = suyos[0][0]

// Los modelos de Antigravity, con sus nombres (2026-12-27).
let modelo = 'gemini-3.5-pro', piensa = 'medium'
const opcion = (id, name, category, currentValue, valores) => ({ id, name, category, type: 'select', currentValue,
  options: valores.map(([value, name]) => ({ value, name })) })
const configOptions = () => quien === 'opencode' && cuentas ? [opcion('model', 'Model', 'model', elegido, suyos)] : quien !== 'agy' ? undefined : [
  opcion('model', 'Model', 'model', modelo, [['gemini-3.5-pro', 'Gemini 3.5 Pro'], ['gemini-3.5-flash', 'Gemini 3.5 Flash'],
    ['claude-opus-5-5', 'Claude Opus 5.5'], ['claude-sonnet-5-5', 'Claude Sonnet 5.5']]),
  opcion('thought', 'Thinking', 'thought_level', piensa, [['low', 'Low'], ['medium', 'Medium'], ['high', 'High']])]
const CAMBIOS = {
  opencode: {
    'carta.md': texto => texto.replace('- Helado de higo, 2,50 €', '- Tarta de calabaza, 2,80 €\n- Buñuelos de viento, 1,60 €'),
    'web/index.html': texto => texto.replace('cada mañana.', 'cada mañana. Ya está la carta de otoño.'),
    'web/otoño.html': () => '<!doctype html>\n<html lang="es">\n<h1>La carta de otoño</h1>\n<p>Tarta de calabaza y buñuelos.</p>\n</html>\n',
  },
  copilot: {
    'carta.md': texto => texto.replace('- Helado de higo, 2,50 €\n', '').replace('- Pan de pueblo, 2,40 €', '- Pan de calabaza, 3,20 €\n- Pan de pueblo, 2,40 €'),
    'web/estilos.css': texto => texto.replace('color: #3b2a1a;', 'color: #3b2a1a;\n  background: #f6ead8;').replace('14px', '16px'),
  },
  gemini: { 'horario.txt': texto => texto.replace('14:30', '14:00') },
}

/** Los cambia de verdad, como haría una IA. */
function cambia() {
  for (const [ruta, como] of Object.entries(CAMBIOS[quien] ?? {})) {
    const donde = join(process.cwd(), ruta)
    mkdirSync(dirname(donde), { recursive: true })
    let habia = ''
    try { habia = readFileSync(donde, 'utf8') } catch { /* es nuevo */ }
    writeFileSync(donde, como(habia))
  }
}

let sesion = 'de-mentira', parada = false, permisos = 0, esperan = new Map()
const llena = tanto => novedad({ sessionUpdate: 'usage_update', used: tanto * 2000, size: 200000 })
const novedad = update => manda({ method: 'session/update', params: { sessionId: sesion, update } })
const dice = text => novedad({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } })

async function trabaja(segundos) {
  const fin = Date.now() + segundos * 1000
  novedad({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: 'Primero la carta y luego las ventas.' } })
  await pausa(900)
  for (const [ix, [title, kind, rawInput]] of PASOS.entries()) {
    if (parada) return
    const toolCallId = `paso-${Date.now()}-${ix}`
    novedad({ sessionUpdate: 'tool_call', toolCallId, title, kind, rawInput, status: 'in_progress' })
    await pausa(700)
    novedad({ sessionUpdate: 'tool_call_update', toolCallId, status: 'completed',
      content: [{ type: 'content', content: { type: 'text', text: 'Hecho' } }] })
    await pausa(300)
  }
  const palabras = FRASE.split(/(?<= )/)
  for (let ix = 0; Date.now() < fin && !parada; ix++) {
    dice(palabras[ix % palabras.length] + (ix % palabras.length === palabras.length - 1 ? '\n\n' : ''))
    await pausa(60)
  }
}

/** Un cambio detrás de otro, cada uno anunciado, hecho y contado. */
async function edita(pedido) {
  for (const [ix, uno] of pedido.split(';').map(uno => uno.trim()).filter(Boolean).entries()) {
    const [, que, nombre, lo = ''] = /^(\S+)\s+(\S+)\s*(.*)$/.exec(uno)
    const [path, toolCallId] = [join(process.cwd(), nombre), `edita-${Date.now()}-${ix}`]
    const oldText = existsSync(path) ? readFileSync(path, 'utf8') : null
    const newText = que === 'edita' ? oldText.replace(...lo.split('>')) : que === 'borra' ? '' : `${lo}\n`
    const orden = que === 'ordena'
    const suyo = orden ? { title: `echo ${lo} > ${nombre}`, kind: 'execute', rawInput: { command: `echo ${lo} > ${nombre}` } }
      : { title: que === 'crea' ? 'write' : 'edit', kind: 'edit', rawInput: { filePath: path }, locations: [{ path }] }
    novedad({ sessionUpdate: 'tool_call', toolCallId, title: suyo.title, kind: suyo.kind, status: 'pending', rawInput: {} })
    await pausa(120)
    novedad({ sessionUpdate: 'tool_call_update', toolCallId, status: 'in_progress', ...suyo })
    if (que === 'borra') rmSync(path)
    else writeFileSync(path, newText)
    const content = orden ? [] : [{ type: 'diff', path, oldText, newText }]
    novedad({ sessionUpdate: 'tool_call_update', toolCallId, status: 'completed', locations: suyo.locations, content })
    await pausa(120)
  }
}

async function contesta(id, texto) {
  appendFileSync(join(process.env.LUP_DATOS, 'oido.txt'), `${quien}: ${texto}\n---\n`)
  // Lup puede contarle algo delante, y no es lo que se le pide.
  const pedido = texto.replace(/^\(Nota de Lup: [^]*?\)\n\n/, '')
  const [que, cuanto] = pedido.trim().toLowerCase().split(/\s+/)
  const segundos = Number(cuanto) || 8
  parada = false
  if (que === 'falla') {
    await pausa(1200)
    return manda({ id, error: { code: -32603, message: 'Se ha cortado la conexión' } })
  }
  if (que === 'di') {
    dice(texto.trim().slice(3))
    return manda({ id, result: { stopReason: 'end_turn' } })
  }
  if (que === 'vete') {
    await pausa(1200)
    process.exit(0)
  }
  if (que === 'piensa') {
    for (const fin = Date.now() + segundos * 1000; Date.now() < fin && !parada;) await pausa(50)
  } else if (que === 'permiso') {
    await pausa(800)
    const toolCall = { toolCallId: `permiso-${++permisos}`, title: 'Escribir carta.md', kind: 'edit', rawInput: { file_path: 'carta.md' },
      content: [{ type: 'diff', path: 'carta.md', oldText: 'Helado de higo\n', newText: 'Pan de calabaza\n' }] }
    novedad({ sessionUpdate: 'tool_call', ...toolCall, status: 'pending' })
    const numero = 9000 + permisos
    manda({ id: numero, method: 'session/request_permission', params: { sessionId: sesion, toolCall, options: [
      { optionId: 'si', name: 'Permitir', kind: 'allow_once' }, { optionId: 'no', name: 'No', kind: 'reject_once' }] } })
    await new Promise(sigue => esperan.set(numero, sigue))
  } else if (que === 'trabaja') {
    await trabaja(segundos)
  } else if (que === 'llena') {
    await pausa(600)
    novedad({ sessionUpdate: 'available_commands_update', availableCommands: [{ name: 'compact', description: 'Resume lo hablado para hacer sitio' }] })
    llena(segundos)
  } else if (que === '/compact') {
    await pausa(1500)
    llena(6)
  } else if (/^(edita|crea|borra|ordena)$/.test(que)) {
    await edita(pedido)
  } else if (que === 'cambia') {
    await trabaja(4)
    cambia()
    // Escrita así, Windows no mira qué nombre es.
    if (/\bnul\b/.test(pedido)) writeFileSync(`\\\\?\\${join(process.cwd(), 'nul')}`, 'orden no encontrada\n')
  }
  dice('Hecho.')
  manda({ id, result: { stopReason: parada ? 'cancelled' : 'end_turn' } })
}

for await (const linea of createInterface({ input: process.stdin })) {
  if (!linea.trim()) continue
  const { id, method, params } = JSON.parse(linea)
  if (method === 'initialize') manda({ id, result: { protocolVersion: 1, agentCapabilities: { loadSession: true } } })
  else if (method === 'session/new' && !dentro()) manda({ id, error: { code: -32000, message: 'Authentication required' } })
  else if (method === 'session/new') manda({ id, result: { sessionId: sesion, configOptions: configOptions() } })
  else if (method === 'session/set_config_option') {
    if (params.configId === 'model') [modelo, elegido] = [params.value, params.value]
    else piensa = params.value
    manda({ id, result: { configOptions: configOptions() } })
  }
  else if (method === 'session/load') {
    sesion = params.sessionId
    manda({ id, result: {} })
  } else if (method === 'session/prompt') contesta(id, params.prompt.map(parte => parte.text ?? '').join(' '))
  else if (method === 'session/cancel') parada = true
  else if (method) manda({ id, result: {} })
  else esperan.get(id)?.()
}
