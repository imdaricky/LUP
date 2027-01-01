// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Un sistema de trabajo inventado para «Tu sistema»: una casa y un proyecto con sus instrucciones, variables, permisos,
// conexiones y habilidades. Va dentro de los datos de la prueba y se hace de cero cada vez: de la casa de verdad no se
// lee ni se toca nada. Las claves son de mentira.
//
//   sistema {}               antes de abrir. Con {"nada":true}, una casa y un proyecto vacíos; con {"roto":true}, además un
//                            archivo de ajustes mal escrito
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const enseña = (nombre, frase) => `---\nname: ${nombre}\ndescription: ${frase}\n---\n\nPrimero mira, y luego haz.\n`
const json = cosa => `${JSON.stringify(cosa, null, 2)}\n`

const DE_LA_CASA = {
  '.claude/CLAUDE.md': '# Cómo trabajo\n\n- Háblame en español llano.\n- Antes de borrar algo, dímelo.\n- Los precios, siempre con IVA.\n',
  '.claude/settings.json': json({
    permissions: {
      allow: ['Bash(npm test:*)', 'Bash(git status)', 'WebSearch', 'WebFetch(domain:example.com)'],
      deny: ['Read(./.env)', 'Bash(rm:*)'],
    },
  }),
  '.claude.json': json({
    mcpServers: { calendario: { type: 'http', url: 'https://calendario.example.com/mcp' } },
  }),
  '.claude/skills/texto-claro/SKILL.md': enseña('texto-claro', 'Repasa un texto para que lo entienda cualquiera.'),
  '.codex/config.toml': '# Lo mío\nmodel = "gpt-5"\n\n[mcp_servers.buscador]\ncommand = "npx"\nargs = ["-y", "@pruebas/buscador"]\n',
  'scripts/buscar.ps1': '# Busca en internet una lista de palabras y guarda los enlaces.\nparam($palabras)\n',
}

const DEL_PROYECTO = {
  'CLAUDE.md': '# La panadería\n\nLa web de una panadería de barrio. La carta sale de `carta.md`.\n\n- Los precios los pone una persona, nunca tú.\n- Prueba en el móvil antes de decir que está.\n',
  'carta.md': '# Carta\n\nPan de pueblo\nHogaza de kilo\n',
  '.env': '# El banco\nBANCO_CLAVE=clave-de-mentira-1234567890\nBANCO_MODO=pruebas\n\n# Los correos\nCORREO_CLAVE="otra de mentira"\nCORREO_DESDE=hola@example.com\nAVISOS=\n',
  '.env.local': 'BANCO_MODO=local\n',
  '.gitignore': 'node_modules/\n.env.local\n',
  '.claude/settings.json': json({
    permissions: { allow: ['Bash(npm run build:*)', 'Edit(/web/**)'], ask: ['Bash(git push:*)'] },
    hooks: { PostToolUse: [{ matcher: 'Edit|Write', hooks: [{ type: 'command', command: 'npm run formato' }] }] },
  }),
  '.claude/settings.local.json': json({ permissions: { allow: ['Bash(npx serve:*)', 'mcp__panes__hornear'] } }),
  '.mcp.json': json({
    mcpServers: {
      panes: { command: 'npx', args: ['-y', '@pruebas/panes'] },
      mapas: { type: 'http', url: 'https://mapas.example.com/mcp' },
    },
  }),
  '.claude/skills/revisar-la-carta/SKILL.md': enseña('revisar-la-carta', 'Compara la carta de la web con la de la tienda y dice qué no cuadra.'),
  '.claude/skills/foto-del-pan/SKILL.md': enseña('foto-del-pan', 'Recorta una foto y la deja lista para la portada.'),
  '.claude/commands/resumen.md': '---\ndescription: Cuenta en cinco líneas lo que ha cambiado hoy.\n---\n\nMira lo de hoy y cuéntalo.\n',
  '.claude/agents/repasa-precios.md': enseña('repasa-precios', 'Mira que ningún precio se haya quedado sin IVA.'),
  'scripts/copia.ps1': '# Guarda una copia de la carta con la fecha de hoy.\nCopy-Item carta.md\n',
}

const pon = (sitio, archivos) => {
  for (const [ruta, texto] of Object.entries(archivos)) {
    mkdirSync(dirname(join(sitio, ruta)), { recursive: true })
    writeFileSync(join(sitio, ruta), texto)
  }
}

/** Deja hechos la casa y el proyecto. Dice en qué carpeta se trabaja y qué hay que cambiar en el entorno. */
export function sistema(datos, { nada = false, roto = false }) {
  // La misma casa que usa «cuentas».
  const casa = join(datos, 'cuentas', 'casa')
  const proyecto = join(casa, 'panaderia')
  mkdirSync(proyecto, { recursive: true })
  const git = (...que) => execFileSync('git', ['-c', 'user.name=Prueba', '-c', 'user.email=prueba@example.com', ...que], { cwd: proyecto, stdio: 'ignore' })
  git('init')
  if (!nada) {
    pon(casa, DE_LA_CASA)
    pon(proyecto, DEL_PROYECTO)
    git('add', '--all')
    git('commit', '-m', 'La web de la panadería')
  }
  if (roto) writeFileSync(join(proyecto, '.claude', 'settings.local.json'), '{\n  "permissions": {\n    "allow": ["Bash(ls)"\n  }\n}\n')
  // Si alguna IA tiene su sitio cambiado en este ordenador, aquí no vale.
  const suyos = ['CLAUDE_CONFIG_DIR', 'CODEX_HOME', 'XDG_CONFIG_HOME', 'COPILOT_HOME', 'GEMINI_CLI_HOME', 'GROK_HOME']
  return { proyecto, entorno: { USERPROFILE: casa, ...Object.fromEntries(suyos.map(nombre => [nombre, undefined])) } }
}
