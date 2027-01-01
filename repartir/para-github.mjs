// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Pone al día la página de GitHub que va en este mismo repositorio: el README, los dibujos y el zip.
//
//   node repartir/hacer.mjs && node repartir/para-github.mjs "qué cambia"
//
// Firma con el correo que da GitHub para no enseñar el de verdad. Subirlo lo hace una persona.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, statSync } from 'node:fs'
import { userInfo } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const QUIEN = 'imdaricky'
const CORREO = '351650658+imdaricky@users.noreply.github.com'
const aqui = dirname(fileURLToPath(import.meta.url))
const sitio = dirname(aqui)
// En hora universal: la de aquí también dice algo de quien lo sube.
const git = (carpeta, ...orden) => execFileSync('git', ['-C', carpeta, ...orden], { encoding: 'utf8', env: { ...process.env, TZ: 'UTC' } }).trim()

const van = ['README.md', 'lobo.png', 'noche-viento.webp', 'brasa-inicio.png', 'noche-mosaico.png', 'noche-editor.png', 'noche-comparar.png', 'discord/trabaja.gif', 'discord/piensa.gif']
mkdirSync(join(sitio, 'discord'), { recursive: true })
for (const cual of van) copyFileSync(join(aqui, cual), join(sitio, cual))
copyFileSync(join(aqui, 'salida', 'Lup.zip'), join(sitio, 'Lup.zip'))

// Ni el nombre de usuario de este ordenador ni el correo de quien lo sube. En el programa ya lo mira hacer.mjs.
const suyo = (que) => { try { return git(aqui, 'config', '--global', que) } catch { return '' } }
const prohibido = [userInfo().username, suyo('user.email')].filter(Boolean)
for (const cual of van) {
  const dentro = readFileSync(join(sitio, cual)).toString('latin1').toLowerCase()
  const sale = prohibido.find((que) => dentro.includes(que.toLowerCase()))
  if (sale) throw new Error(`en ${cual} sale «${sale}»`)
}
const megas = statSync(join(sitio, 'Lup.zip')).size / 1e6
if (megas > 95) throw new Error(`Lup.zip ocupa ${megas.toFixed(0)} MB y GitHub no deja pasar de 100`)

git(sitio, 'config', 'user.name', QUIEN)
git(sitio, 'config', 'user.email', CORREO)
git(sitio, 'add', '--all')
if (git(sitio, 'status', '--porcelain')) git(sitio, 'commit', '--quiet', '-m', process.argv[2] ?? 'Lup')
console.log(git(sitio, 'log', '-1', '--stat', '--format=%h %an <%ae>%n%s'))
console.log(`${sitio}: ${megas.toFixed(1)} MB`)
