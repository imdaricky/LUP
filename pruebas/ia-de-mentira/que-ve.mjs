// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Qué claves ve una IA de mentira al abrirse. De cada una, solo cómo acaba: es para comprobar que cada programa recibe las
// suyas y ninguna más.
import { appendFileSync } from 'node:fs'
import { join } from 'node:path'

// Solo las que pone Lup y las que se ponen en los guiones: en el entorno de quien prueba puede haber claves de verdad.
const MIAS = /^(ANTHROPIC_\w+|CLAUDE_CODE_PROVIDER\w+|LUP_CLAVE\w*|OPENCODE_CONFIG_CONTENT|(OPENROUTER|DEEPSEEK|GROQ|OPENAI|NEARAI)_API_KEY)$/

export function apunta(quien) {
  const suyas = Object.entries(process.env).filter(([nombre]) => MIAS.test(nombre))
  const dicho = suyas.map(([nombre, valor]) => `${nombre}=${/KEY|TOKEN|CLAVE/.test(nombre) && valor ? (valor.includes('mentira') ? `…${valor.slice(-4)}` : 'otra') : valor}`)
  const ordenes = process.argv.slice(2).filter(orden => orden.includes('model') || orden.startsWith('shell_'))
  appendFileSync(join(process.env.LUP_DATOS, 'claves-que-ve.txt'), `${quien}: ${[...dicho.sort(), ...ordenes].join(' ') || 'ninguna'}\n`)
}
