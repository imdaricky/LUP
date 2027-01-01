// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Un winget y un npm de mentira: tardan un poco, dibujan su barra y dejan puesta la IA de mentira que toque (cuentas.mjs).
import { existsSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { pon } from '../cuentas.mjs'

const sitio = process.env.LUP_CUENTAS
const [, , que, orden, ...resto] = process.argv
const pausa = ms => new Promise(sigue => setTimeout(sigue, ms))
const PROGRAMAS = { 'Anthropic.ClaudeCode': 'claude', 'OpenAI.Codex': 'codex', 'Google.AntigravityCLI': 'agy', 'GitHub.Copilot': 'copilot',
  'xAI.GrokBuild': 'grok', '@opencode/cli': 'opencode', '@google/gemini-cli': 'gemini' }
const id = que === 'winget' ? resto[resto.indexOf('--id') + 1] : resto.at(-1).replace(/(?<=.)@latest$/, '')

if (orden === 'list') {
  const hay = existsSync(join(sitio, 'nuevas', id))
  console.log(hay ? `Nombre  Id  Versión  Disponible  Origen\n---\nLa de mentira  ${id}  1.0  2.0  winget` : 'No se encontró ningún paquete.')
  process.exit(0)
}
for (let va = 0; va <= 10; va++) {
  process.stdout.write(`\r  ${'█'.repeat(va)}${'▒'.repeat(10 - va)}  ${va * 9} MB / 90 MB`)
  await pausa(Number(process.env.LUP_TARDA ?? 4000) / 11)
}
if (process.env.LUP_NO_PONE) {
  console.log('\nNo hay conexión con el servidor.')
  process.exit(5)
}
pon(sitio, PROGRAMAS[id])
for (const [clase, cual] of [['nuevas', id], ['viejas', PROGRAMAS[id]]]) rmSync(join(sitio, clase, cual), { force: true })
console.log('\nHecho')
