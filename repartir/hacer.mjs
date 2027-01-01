// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Prepara lo que se descarga otra persona: Lup.zip y Mr-Lup.zip, cada uno con su programa, cómo se abre y las licencias,
// y al lado la huella de cada uno, que es lo que mira instalar.ps1.
//
//   ./poner-al-dia.sh && node repartir/hacer.mjs
//
// Si dentro del programa sale el nombre de usuario de este ordenador, no hace nada: iría en todas las copias.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { homedir, userInfo } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const aqui = dirname(fileURLToPath(import.meta.url))
const lup = dirname(aqui)
const cargo = join(homedir(), '.cargo', 'bin', 'cargo.exe')
const deCargo = (...orden) => execFileSync(cargo, orden, { cwd: lup, encoding: 'utf8', maxBuffer: 1 << 28 })

const EDICIONES = [['Lup', 'Lup'], ['Mr. Lup', 'Mr-Lup']]
const usuario = userInfo().username
for (const [nombre] of EDICIONES) {
  const programa = readFileSync(join(lup, `${nombre}.exe`))
  for (const [como, letras] of [['utf8', 'latin1'], ['utf16', 'utf16le']]) {
    if (programa.includes(Buffer.from(`\\${usuario}\\`, letras)) || programa.includes(Buffer.from(`/${usuario}/`, letras))) {
      console.error(`Dentro de ${nombre}.exe sale «${usuario}» (${como}). Hazlo con ./poner-al-dia.sh, que quita las rutas.`)
      process.exit(1)
    }
  }
}

// Las piezas que van dentro de verdad: ni las de otros sistemas ni las que solo hacen falta para compilar.
const dentro = new Set(
  deCargo('tree', '--offline', '--locked', '-e', 'normal', '--target', 'x86_64-pc-windows-msvc', '--prefix', 'none', '--format', '{p}')
    .split(/\r?\n/)
    .map((renglon) => renglon.match(/^(\S+) v(\S+)/)?.slice(1).join(' '))
    .filter(Boolean),
)
const { packages: todas } = JSON.parse(deCargo('metadata', '--offline', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc', '--format-version', '1'))
const piezas = todas.filter((pieza) => pieza.source && dentro.has(`${pieza.name} ${pieza.version}`))

const ES_LICENCIA = /^(licen[cs]e|copying|unlicense|copyright|notice)/i
/** El aviso que abre un archivo de código, si es una licencia. */
const delCodigo = (ruta) => {
  if (!existsSync(ruta)) return
  const aviso = readFileSync(ruta, 'utf8').replace(/\r\n/g, '\n').match(/^\s*\/\*([\s\S]*?)\*\//)?.[1]
  if (/copyright/i.test(aviso) && /permission/i.test(aviso)) return aviso.replace(/^\s*\* ?/gm, '').trim()
}
const textos = new Map()
const sin = []
for (const pieza of piezas) {
  const carpeta = dirname(pieza.manifest_path)
  const archivos = readdirSync(carpeta).filter((nombre) => ES_LICENCIA.test(nombre) && statSync(join(carpeta, nombre)).isFile())
  const quien = `${pieza.name} ${pieza.version} (${pieza.license ?? 'ver el texto'})`
  if (!archivos.length) {
    // Algunas la llevan escrita al principio del código. De las demás se dice de quién son.
    const suya = delCodigo(join(carpeta, 'src', 'lib.rs'))
    const autores = pieza.authors.map((autor) => autor.replace(/\s*<.*>/, '')).join(', ')
    if (suya) textos.set(suya, [...(textos.get(suya) ?? []), quien])
    else sin.push([quien, autores, pieza.repository].filter(Boolean).join(', '))
  }
  for (const nombre of archivos) {
    const texto = readFileSync(join(carpeta, nombre), 'utf8').replace(/\r\n/g, '\n').trim()
    textos.set(texto, [...(textos.get(texto) ?? []), quien])
  }
}
const letras = readdirSync(join(lup, 'recursos', 'letras')).filter((nombre) => /OFL|LICEN/i.test(nombre))
// Las que lleva la página del móvil: cada una en su carpeta, con su licencia al lado.
const pagina = join(lup, 'recursos', 'movil')
const suyas = readdirSync(pagina).filter((nombre) => existsSync(join(pagina, nombre, 'LICENSE')))
const raya = '\n\n' + '='.repeat(100) + '\n\n'
const licencias = [
  'Licencias de lo que lleva dentro Lup',
  readFileSync(join(lup, 'LICENCIAS.md'), 'utf8').split('## Los efectos')[1].split('## Para compilarlo')[0].trim(),
  ...letras.map((nombre) => `Letra: ${nombre}\n\n${readFileSync(join(lup, 'recursos', 'letras', nombre), 'utf8').trim()}`),
  ...suyas.map((nombre) => `En la página del móvil: ${nombre}\n\n${readFileSync(join(pagina, nombre, 'LICENSE'), 'utf8').trim()}`),
  ...[...textos].map(([texto, quienes]) => `${[...new Set(quienes)].join('\n')}\n\n${texto}`),
  `Piezas que no traen el texto en su descarga; vale el de su licencia, que está arriba:\n\n${sin.join('\n')}`,
].join(raya)

const version = todas.find((pieza) => pieza.name === 'lup').version
for (const [nombre, corto] of EDICIONES) {
  const dentro = `${corto}-${version}`
  const carpeta = join(aqui, 'salida', dentro)
  mkdirSync(carpeta, { recursive: true })
  copyFileSync(join(lup, `${nombre}.exe`), join(carpeta, `${nombre}.exe`))
  // Cada uno con su nombre: el texto habla de Lup y de %APPDATA%\Lup.
  const con = (texto) => (nombre === 'Lup' ? texto : texto.replace(/%APPDATA%\\Lup/g, '%APPDATA%\\MrLup').replace(/\bLup\.exe/g, `${nombre}.exe`).replace(/^(\ufeff?)LUP$/m, '$1MR. LUP'))
  for (const cual of ['README.txt', 'LEEME.txt']) writeFileSync(join(carpeta, cual), con(readFileSync(join(aqui, cual), 'utf8')).replace(/\r?\n/g, '\r\n'))
  // Lo que se puede hacer con Lup y lo que no va siempre con él.
  for (const suya of ['LICENSE', 'PERMISSIONS.md']) copyFileSync(join(lup, suya), join(carpeta, suya))
  writeFileSync(join(carpeta, 'LICENCIAS.txt'), '\ufeff' + licencias.replace(/\n/g, '\r\n'))
  const zip = join(aqui, 'salida', `${corto}.zip`)
  execFileSync(join(process.env.SystemRoot, 'System32', 'tar.exe'), ['-a', '-c', '-f', zip, dentro], { cwd: join(aqui, 'salida') })
  if (!existsSync(zip)) throw new Error('no se ha hecho el zip')
  writeFileSync(`${zip}.sha256`, `${createHash('sha256').update(readFileSync(zip)).digest('hex')}  ${corto}.zip\n`)
  console.log(`${zip}: ${(statSync(zip).size / 1e6).toFixed(1)} MB, ${piezas.length} piezas, ${textos.size} textos de licencia, ${sin.length} sin texto`)
}
for (const quien of sin) console.log(`  sin texto: ${quien}`)
