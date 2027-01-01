// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Los proveedores de mentira: un servidor en este mismo ordenador que contesta como ellos, para que en las pruebas no se
// llame a nadie ni haga falta ninguna clave de verdad. Lup, compilado para las fotos, le manda a él todo lo que pide.
//
//   proveedores {"puestos":["openrouter","ollama"],"gustos":[{"ia":"Claude","clave_de":"openrouter"}]}
//
// `puestos` son los que ya tienen su clave al abrir Lup; `ayuda`, lo del lobo; `gustos`, lo elegido en cada IA. Vale cualquier
// clave que lleve «buena»; con «seca» no queda saldo, y con las demás no se pasa. Lo que se le pide queda en pedido.txt.
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { join } from 'node:path'

const modelo = (id, name, entra, sale, mas) => ({ id, name, pricing: { prompt: String(entra / 1e6), completion: String(sale / 1e6) }, ...mas })
const OPENROUTER = [
  modelo('anthropic/claude-opus-5.6', 'Anthropic: Claude Opus 5.6', 5, 25), modelo('anthropic/claude-sonnet-5.6', 'Anthropic: Claude Sonnet 5.6', 3, 15),
  modelo('anthropic/claude-haiku-5.5', 'Anthropic: Claude Haiku 5.5', 1, 5), modelo('openai/gpt-6.3-astra', 'OpenAI: GPT-6.3 Astra', 2.5, 12),
  modelo('openai/gpt-6-luna', 'OpenAI: GPT-6 Luna', 0.1, 0.5), modelo('google/gemini-3.5-flash', 'Google: Gemini 3.5 Flash', 0.15, 0.6),
  modelo('z-ai/glm-5.4', 'Z.ai: GLM 5.4', 0.6, 2.2), modelo('z-ai/glm-5.3-flash', 'Z.ai: GLM 5.3 Flash', 0.06, 0.4),
  modelo('deepseek/deepseek-flash', 'DeepSeek: Flash', 0.07, 0.28), modelo('qwen/qwen3.7-max', 'Qwen: Qwen3.7 Max', 1.2, 6),
  modelo('mistralai/mistral-small-4', 'Mistral: Small 4', 0.1, 0.3), modelo('meta/llama-5-70b:free', 'Meta: Llama 5 70B (free)', 0, 0),
  ...Array.from({ length: 40 }, (_, n) => modelo(`otros/modelo-${n + 1}`, `Otros: Modelo ${n + 1}`, 0.2 + n / 20, 0.8 + n / 5)),
]
const NEAR = [modelo('z-ai/glm-5.3-flash', 'GLM 5.3 Flash', 0.08, 0.45, { owned_by: 'nearai' }), modelo('qwen/qwen3.6-flash', 'Qwen3.6 Flash', 0.05, 0.3, { owned_by: 'nearai' }),
  modelo('anthropic/claude-sonnet-5-6', 'Claude Sonnet 5.6', 3, 15, { owned_by: 'anthropic' })]
const sueltos = (...ids) => ids.map(id => ({ id }))
const LISTAS = {
  'openrouter.ai': OPENROUTER, 'cloud-api.near.ai': NEAR, '127.0.0.1': sueltos('qwen3-coder:30b', 'gemma4:12b'),
  'api.anthropic.com': [{ id: 'claude-opus-5-6', display_name: 'Claude Opus 5.6' }, { id: 'claude-haiku-5-5', display_name: 'Claude Haiku 5.5' }],
  'api.openai.com': sueltos('gpt-6.3-astra', 'gpt-6-luna', 'text-embedding-4', 'gpt-image-2'),
  'api.deepseek.com': sueltos('deepseek-flash', 'deepseek-pro'), 'api.groq.com': sueltos('openai/gpt-oss-120b', 'llama-5-8b', 'whisper-large-v4'),
}
/** Un trozo de lo que da models.dev, con su forma. */
const CATALOGO = Object.fromEntries([
  ['openrouter', 'OpenRouter', 'https://openrouter.ai/api/v1', ['OPENROUTER_API_KEY'], 300], ['cerebras', 'Cerebras', undefined, ['CEREBRAS_API_KEY'], 6],
  ['nebius', 'Nebius Token Factory', 'https://api.tokenfactory.nebius.com/v1', ['NEBIUS_API_KEY'], 41], ['nvidia', 'Nvidia', 'https://integrate.api.nvidia.com/v1', ['NVIDIA_API_KEY'], 74],
  ['novita-ai', 'NovitaAI', 'https://api.novita.ai/openai', ['NOVITA_API_KEY'], 90], ['azure', 'Azure', undefined, ['AZURE_RESOURCE_NAME', 'AZURE_API_KEY'], 95],
  ['perplexity', 'Perplexity', undefined, ['PERPLEXITY_API_KEY'], 4], ['huggingface', 'Hugging Face', 'https://router.huggingface.co/v1', ['HF_TOKEN'], 33],
].map(([id, name, api, env, cuantos]) => [id, { id, name, api, env, doc: `https://example.com/${id}`,
  models: Object.fromEntries(Array.from({ length: cuantos }, (_, n) => [`${id}-${n}`, { id: `${id}-${n}`, cost: { input: 0.1 + n / 10, output: 0.5 + n / 5 } }])) }]))

const PUBLICAS = ['openrouter.ai', 'cloud-api.near.ai', '127.0.0.1']

function contesta(quien, ruta, clave, cuerpo) {
  if (quien === 'models.dev') return [200, CATALOGO]
  if (ruta.includes('/endpoints/zdr')) return [200, { data: [{ model_id: 'z-ai/glm-5.3-flash' }, { model_id: 'mistralai/mistral-small-4' }] }]
  const vale = clave.includes('buena') || quien === '127.0.0.1'
  if (clave.includes('seca')) return [402, { error: { message: 'Insufficient credits' } }]
  if (ruta.includes('/models')) {
    if (!vale && !PUBLICAS.includes(quien)) return [401, { error: { message: `Incorrect API key provided: ${clave}` } }]
    return LISTAS[quien] ? [200, { data: LISTAS[quien] }] : [200, { data: sueltos(`${quien.split('.').at(-2)}-grande`, `${quien.split('.').at(-2)}-mini`) }]
  }
  if (!vale) return [401, { error: { message: 'No auth credentials found' } }]
  if (cuerpo?.messages) {
    const [encargo, dice] = [cuerpo.system ?? cuerpo.messages[0].content, cuerpo.messages.at(-1).content]
    const texto = encargo.includes('acaba de volver') ? 'Hecho: ha cambiado la carta.\nTe toca: decir a qué hora cerráis el sábado.'
      : encargo.includes('etición') ? 'Petición:\nArregla la carta de la web para que diga lo mismo que la de la tienda.'
        : `Con otra IA: ${dice.match(/Persona: (.*)/)?.[1]?.split(' ').slice(0, 4).join(' ') ?? 'la carta'}`
    return [200, cuerpo.system ? { content: [{ type: 'text', text: texto }], usage: { input_tokens: 1800, output_tokens: 20 } }
      : { choices: [{ message: { content: texto } }], usage: { prompt_tokens: 1800, completion_tokens: 20, ...(quien === 'openrouter.ai' && { cost: 0.00019 }) } }]
  }
  return ruta.includes('/completions') ? [400, { error: { message: 'model is required' } }] : [200, { data: {} }]
}

/** Lo enciende, deja puestos los que se digan y devuelve lo que hay que añadir al entorno de Lup. */
export async function proveedores(datos, { puestos = [], clave = 'sk-buena-de-mentira-7K2f', gustos, ayuda, preferidas } = {}) {
  const servidor = createServer((pide, da) => {
    let escrito = ''
    pide.on('data', trozo => { escrito += trozo })
    pide.on('end', () => {
      const [, quien, ...ruta] = pide.url.split('/')
      const suya = pide.headers.authorization?.replace('Bearer ', '') ?? pide.headers['x-api-key'] ?? pide.headers['x-goog-api-key'] ?? ''
      const cuerpo = escrito ? JSON.parse(escrito) : undefined
      const [estado, dice] = contesta(quien, `/${ruta.join('/')}`, suya, cuerpo)
      const con = suya ? `con la clave que acaba en ${suya.slice(-4)}` : 'sin clave'
      appendFileSync(join(datos, 'pedido.txt'), `${pide.method} ${quien}/${ruta.join('/')} ${con}${cuerpo?.model ? `, modelo ${cuerpo.model}` : ''}${cuerpo?.provider ? `, ${JSON.stringify(cuerpo.provider)}` : ''} → ${estado}\n`)
      setTimeout(() => da.writeHead(estado, { 'content-type': 'application/json' }).end(JSON.stringify(dice)), 350)
    })
  })
  await new Promise(sigue => servidor.listen(0, '127.0.0.1', sigue))
  servidor.unref()

  const ruta = join(datos, 'memoria.json')
  const memoria = existsSync(ruta) ? JSON.parse(readFileSync(ruta, 'utf8')) : {}
  const NOMBRES = { openrouter: 'OpenRouter', nearai: 'NEAR AI', ollama: 'Ollama, en tu ordenador', deepseek: 'DeepSeek', openai: 'OpenAI', anthropic: 'Anthropic', groq: 'Groq' }
  memoria.proveedores = puestos.map(id => ({ id, nombre: NOMBRES[id] ?? id }))
  Object.assign(memoria, gustos && { gustos }, ayuda && { ayuda }, preferidas && { preferidas })
  writeFileSync(ruta, JSON.stringify(memoria))
  const con_clave = puestos.filter(id => id !== 'ollama').map(id => [`Lup/clave/${id}`, clave])
  writeFileSync(join(datos, 'almacen-de-mentira.json'), JSON.stringify(Object.fromEntries(con_clave)))
  const DE_QUIEN = { openrouter: 'openrouter.ai', nearai: 'cloud-api.near.ai', ollama: '127.0.0.1', deepseek: 'api.deepseek.com', openai: 'api.openai.com', anthropic: 'api.anthropic.com', groq: 'api.groq.com' }
  const suyo = uno => ({ id: uno.id, nombre: uno.name ?? uno.display_name ?? uno.id, precio: uno.pricing ? [uno.pricing.prompt * 1e6, uno.pricing.completion * 1e6] : null, no_guarda: uno.owned_by === 'nearai' })
  mkdirSync(join(datos, 'claves'), { recursive: true })
  writeFileSync(join(datos, 'claves', 'modelos.json'), JSON.stringify(Object.fromEntries(puestos.map(id => [id, LISTAS[DE_QUIEN[id]].map(suyo)]))))
  return { LUP_INTERNET: `http://127.0.0.1:${servidor.address().port}` }
}
