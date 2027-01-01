// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Pone al día la página de GitHub que va en este mismo repositorio: el README, los dibujos y los zip.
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

const van = ['README.md', 'README.es.md', 'lobo.png', 'noche-viento.webp', 'brasa-inicio.png', 'noche-mosaico.png', 'noche-editor.png', 'noche-comparar.png', 'discord/trabaja.gif', 'discord/piensa.gif',
  'discord/lup-trabaja.gif', 'discord/lup-piensa.gif', 'discord/mrlup-trabaja.gif', 'discord/mrlup-piensa.gif']
mkdirSync(join(sitio, 'discord'), { recursive: true })
for (const cual of van) copyFileSync(join(aqui, cual), join(sitio, cual))
const zips = ['Lup.zip', 'Mr-Lup.zip']
for (const zip of zips) for (const cual of [zip, `${zip}.sha256`]) copyFileSync(join(aqui, 'salida', cual), join(sitio, cual))

// Ni el nombre de usuario de este ordenador ni el correo de quien lo sube. En el programa ya lo mira hacer.mjs.
const suyo = (que) => { try { return git(aqui, 'config', '--global', que) } catch { return '' } }
const prohibido = [userInfo().username, suyo('user.email')].filter(Boolean)
for (const cual of van) {
  const dentro = readFileSync(join(sitio, cual)).toString('latin1').toLowerCase()
  const sale = prohibido.find((que) => dentro.includes(que.toLowerCase()))
  if (sale) throw new Error(`en ${cual} sale «${sale}»`)
}
for (const zip of zips) {
  const megas = statSync(join(sitio, zip)).size / 1e6
  if (megas > 95) throw new Error(`${zip} ocupa ${megas.toFixed(0)} MB y GitHub no deja pasar de 100`)
}

git(sitio, 'config', 'user.name', QUIEN)
git(sitio, 'config', 'user.email', CORREO)
git(sitio, 'add', '--all')
if (git(sitio, 'status', '--porcelain')) git(sitio, 'commit', '--quiet', '-m', process.argv[2] ?? 'Lup')
console.log(git(sitio, 'log', '-1', '--stat', '--format=%h %an <%ae>%n%s'))
console.log(sitio)
