// Mueve Lup desde un guion y le hace fotos, fuera de la pantalla y sin tocar la memoria de verdad.
//
//   ./compilar.sh build --features manejo
//   node pruebas/maneja.mjs pruebas/guiones/estreno.txt [carpeta en la que trabajar]
//
// Las fotos y su memoria de prueba van a pruebas/fotos/<guion>/, que no entra en git.
// Un guion es una orden por línea. Las de gpui-kit: key secondary-k (Ctrl), type, click 100 200,
// click label:"Empezar", scroll, drag, screenshot 01.png… Y estas de aquí:
//   memoria {"mesa":[[1]]}   antes de abrir, prepara hilos de mentira (memoria.mjs) y la IA que los lleva
//   conversaciones {}        antes de abrir, una casa con conversaciones inventadas (conversaciones.mjs)
//   cuentas {"puestas":["agy"]}   antes de abrir, un ordenador en el que solo hay esas IA (cuentas.mjs)
//   sistema {}               antes de abrir, una casa y un proyecto con todo lo de «Tu sistema» (sistema.mjs). Se trabaja
//                            en ese proyecto, y no en la carpeta que se diga
//   proveedores {"puestos":["openrouter"]}   antes de abrir, unos proveedores de mentira (proveedores.mjs). Va la última
//   entorno {"ANTHROPIC_API_KEY":"…"}   antes de abrir, lo que la persona tendría en las variables de Windows
//   pausa 800                espera
//   hasta label:"Permitir"   espera a que salga eso, con lo mismo que entiende «find» (20 segundos como mucho)
//   tira 8 150 calma         ocho fotos, una cada 150 ms: calma-1.png…
//   mide 60 700 400 -400     da 60 veces a la rueda ahí y dice cuánto tarda cada una y cuánto procesador se lleva
//   cierra                   pide cerrar la ventana, como el aspa
//   reabre                   lo cierra, si sigue abierto, y lo abre otra vez con lo que haya guardado
//   escribe notas.txt uno\ndos   cambia un archivo de la carpeta en la que se trabaja, como haría la persona
//   quita notas.txt          lo quita de ahí, si está
//   enseña notas.txt         escribe aquí lo que dice
//   dice notas.txt uno\ndos  falla si no dice eso mismo, y «no está notas.txt», si está
//   aprieta 13 1400 28       mantiene una tecla de verdad (Intro es la 13, con código 28; Esc, la 27, con el 1)
//   aprieta 27 1400 1 33     y además la repite cada 33 ms, como hace Windows con una que se queda apretada
//   toca 51 20 9             el ratón, a 51 del borde derecho y 20 de arriba: qué le dice la ventana a Windows durante
//                            un rato (toca.ps1). Falla si alguna vez no es eso: 9 agrandar, 8 minimizar, 20 cerrar, 2 barra
//   copiado                  escribe aquí lo último que se ha copiado: no va al portapapeles, sino a un archivo
//   repositorio {"por_subir":2}   antes de abrir, un proyecto de usar y tirar con git, y se trabaja en él (repositorio.mjs)
//   claude de mentira        antes de abrir, pone uno que no gasta en lugar del de verdad (ia-de-mentira/claude). Con
//                            «cuentas» o «conversaciones», apunta lo hablado en esa casa de mentira
//   delante                  antes de abrir: que se crea la ventana que la persona tiene delante
//   sigue movil/pagina.mjs   deja la mano a un guion de JavaScript de pruebas/, con Lup abierto (lo que recibe, abajo)
//   ha oído                  escribe aquí lo que le ha llegado a ese Claude desde la última vez
//   ha pedido                lo que se les ha pedido a esos proveedores, y qué claves ve cada IA al abrirse
// Lo que contesta «find» se escribe aquí: find label:"Empezar" dice si está, dónde y si tiene el foco.
// Con TAM=1500x950 cambia el tamaño; con ESPERA=5000, lo que se espera al abrir; con LUP_EXE, el programa.
// Con DATOS=pruebas/memorias/panaderia no se abre de cero, sino con una copia de esa memoria (hilos, mesa y
// gustos). Donde sus archivos digan CARPETA, va la carpeta en la que trabajar.
import { execFile, spawn } from 'node:child_process'
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { basename, delimiter, join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { inventa } from './conversaciones.mjs'
import { cuentas } from './cuentas.mjs'
import { prepara } from './memoria.mjs'
import { repositorio } from './repositorio.mjs'
import { sistema } from './sistema.mjs'
import { proveedores } from './proveedores.mjs'

const aqui = fileURLToPath(new URL('.', import.meta.url))
const [guion, ...carpetas] = process.argv.slice(2)
if (!guion) throw new Error('Falta el guion: node pruebas/maneja.mjs pruebas/guiones/estreno.txt')

const sitio = join(aqui, 'fotos', basename(guion, '.txt'))
const datos = join(sitio, 'datos')
rmSync(datos, { recursive: true, force: true })
mkdirSync(datos, { recursive: true })
if (process.env.DATOS) {
  cpSync(process.env.DATOS, datos, { recursive: true })
  const carpeta = JSON.stringify(resolve(carpetas[0] ?? '.')).slice(1, -1)
  for (const nombre of readdirSync(datos, { recursive: true }).filter(nombre => nombre.endsWith('.json'))) {
    const ruta = join(datos, nombre)
    writeFileSync(ruta, readFileSync(ruta, 'utf8').replaceAll('CARPETA', () => carpeta))
  }
}
// Una copia: así se puede volver a compilar con la prueba en marcha.
const programa = join(sitio, 'lup-prueba.exe')
copyFileSync(process.env.LUP_EXE ?? join(aqui, '..', 'target', 'debug', 'lup.exe'), programa)

const ordenes = readFileSync(guion, 'utf8').split(/\r?\n/).filter(orden => orden.trim() && !orden.startsWith('#'))
const con_git = ordenes.findIndex(orden => orden.startsWith('repositorio '))
if (con_git >= 0) carpetas[0] = repositorio(datos, JSON.parse(ordenes.splice(con_git, 1)[0].slice('repositorio '.length)))
const entorno = { ...process.env }
const configurado = ordenes.findIndex(orden => orden.startsWith('sistema '))
if (configurado >= 0) {
  const hecho = sistema(datos, JSON.parse(ordenes.splice(configurado, 1)[0].slice('sistema '.length)))
  carpetas[0] = hecho.proyecto
  Object.assign(entorno, hecho.entorno)
}
const memoria = ordenes.findIndex(orden => orden.startsWith('memoria '))
if (memoria >= 0) {
  prepara(datos, carpetas[0], JSON.parse(ordenes.splice(memoria, 1)[0].slice('memoria '.length)))
  const ruta = Object.keys(entorno).find(nombre => nombre.toUpperCase() === 'PATH') ?? 'PATH'
  entorno[ruta] = [join(aqui, 'ia-de-mentira'), entorno[ruta]].join(delimiter)
  entorno.LUP_NODE = process.execPath
}
const delante = ordenes.indexOf('delante')
if (delante >= 0) {
  ordenes.splice(delante, 1)
  entorno.LUP_DELANTE = '1'
}
const habladas = ordenes.findIndex(orden => orden.startsWith('conversaciones '))
if (habladas >= 0) {
  const como = JSON.parse(ordenes.splice(habladas, 1)[0].slice('conversaciones '.length))
  entorno.USERPROFILE = inventa(datos, carpetas[0], como)
}
const conectadas = ordenes.findIndex(orden => orden.startsWith('cuentas '))
if (conectadas >= 0) {
  const como = JSON.parse(ordenes.splice(conectadas, 1)[0].slice('cuentas '.length))
  Object.assign(entorno, cuentas(datos, join(aqui, 'ia-de-mentira'), como))
}
const oye = join(datos, 'claude-oye.txt')
const finge = ordenes.indexOf('claude de mentira')
if (finge >= 0) {
  ordenes.splice(finge, 1)
  const ruta = Object.keys(entorno).find(nombre => nombre.toUpperCase() === 'PATH') ?? 'PATH'
  entorno[ruta] = [join(aqui, 'ia-de-mentira', 'claude'), entorno[ruta]].join(delimiter)
  Object.assign(entorno, { LUP_NODE: process.execPath, CLAUDE_OYE: oye })
  // Nunca en la de verdad.
  if (habladas >= 0 || conectadas >= 0) entorno.CLAUDE_CASA = entorno.USERPROFILE
}

const deWindows = ordenes.findIndex(orden => orden.startsWith('entorno '))
if (deWindows >= 0) Object.assign(entorno, JSON.parse(ordenes.splice(deWindows, 1)[0].slice('entorno '.length)))
const conClave = ordenes.findIndex(orden => orden.startsWith('proveedores '))
if (conClave >= 0) Object.assign(entorno, await proveedores(datos, JSON.parse(ordenes.splice(conClave, 1)[0].slice('proveedores '.length))))

const pausa = ms => new Promise(sigue => setTimeout(sigue, ms))
const esperan = []
let lup, vivo

async function abre() {
  lup = spawn(programa, carpetas.map(carpeta => resolve(carpeta)), {
    cwd: sitio,
    env: {
      ANTHROPIC_MODEL: 'haiku',
      ...entorno,
      GPUI_KIT_DRIVER: 'stdin',
      LUP_DATOS: datos,
      LUP_VENTANA: `-4000,100,${(process.env.TAM ?? '1600x1000').replace('x', ',')}`,
    },
  })
  vivo = true
  let cola = ''
  lup.stdout.on('data', trozo => {
    cola += trozo
    const lineas = cola.split('\n')
    cola = lineas.pop()
    for (const linea of lineas.map(linea => linea.trim()).filter(Boolean)) esperan.shift()?.(linea)
  })
  lup.stderr.on('data', trozo => process.stderr.write(trozo))
  lup.on('exit', codigo => {
    vivo = false
    console.log('Cerrado, código', codigo)
    esperan.splice(0).forEach(sigue => sigue('cerrado'))
    process.exitCode ||= codigo
  })
  await pausa(Number(process.env.ESPERA ?? 2500))
}

const manda = orden => new Promise(sigue => {
  esperan.push(sigue)
  lup.stdin.write(`${orden}\n`)
  setTimeout(() => sigue('sin respuesta'), 20_000).unref()
})
const windows = (...args) => new Promise(sigue =>
  execFile('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', ...args], (_, bien, mal) => sigue(`${bien}${mal}`.trim())))

const orden_de = (orden, dice) =>
  `${orden.length} veces a la rueda: la de en medio, ${dice(orden[orden.length >> 1])}; las peores, ${dice(orden[Math.floor(orden.length * 0.95)])}`

async function cierra() {
  await windows('-Command', `(Get-Process -Id ${lup.pid}).CloseMainWindow()`)
  await pausa(1500)
}

await abre()
for (const orden of ordenes) {
  const [que, ...resto] = orden.split(' ')
  if (que === 'reabre') {
    if (vivo) await cierra()
    // Con el ordenador ocupado tarda más en irse.
    for (let n = 0; n < 25 && vivo; n++) await pausa(200)
    if (!vivo) await abre()
    continue
  }
  if (!vivo) break
  if (que === 'escribe') {
    writeFileSync(join(resolve(carpetas[0] ?? '.'), resto[0]), `${resto.slice(1).join(' ').replaceAll('\\n', '\n')}\n`)
  } else if (que === 'quita') {
    rmSync(join(resolve(carpetas[0] ?? '.'), resto[0]), { force: true })
  } else if (que === 'enseña') {
    const ruta = join(resolve(carpetas[0] ?? '.'), resto[0])
    console.log(`${resto[0]}:\n${existsSync(ruta) ? readFileSync(ruta, 'utf8') : '(no está)\n'}---`)
  } else if (que === 'dice' || orden.startsWith('no está ')) {
    const nombre = que === 'dice' ? resto[0] : orden.slice('no está '.length)
    const ruta = join(resolve(carpetas[0] ?? '.'), nombre)
    const hay = existsSync(ruta) ? readFileSync(ruta, 'utf8') : null
    const espera = que === 'dice' ? `${resto.slice(1).join(' ').replaceAll('\\n', '\n')}\n` : null
    console.log(hay === espera ? 'Bien:' : 'MAL:', orden, hay === espera ? '' : `→ ${JSON.stringify(hay)}`)
    if (hay !== espera) process.exitCode = 1
  } else if (que === 'pausa') {
    await pausa(Number(resto[0]))
  } else if (que === 'hasta') {
    const limite = Date.now() + 20_000
    let esta
    while (vivo && !(esta = /"count":[1-9]/.test(await manda(`find ${resto.join(' ')}`))) && Date.now() < limite) await pausa(100)
    if (!esta) {
      console.log('No ha salido:', resto.join(' '))
      process.exitCode = 1
      break
    }
    await pausa(300)
  } else if (que === 'tira') {
    const [cuantas, cada, nombre] = [Number(resto[0]), Number(resto[1]), resto[2]]
    const empieza = Date.now()
    for (let ix = 0; ix < cuantas && vivo; ix++) {
      await pausa(empieza + ix * cada - Date.now())
      await manda(`screenshot ${nombre}-${ix + 1}.png`)
    }
  } else if (que === 'mide') {
    const [veces, x, y, cuanto] = resto
    const gastado = async () => Number(await windows('-Command', `[int](Get-Process -Id ${lup.pid}).TotalProcessorTime.TotalMilliseconds`))
    const [antes, empieza] = [await gastado(), Date.now()]
    const tardan = []
    for (let ix = 0; ix < Number(veces) && vivo; ix++) {
      const desde = performance.now()
      await manda(`scroll ${x} ${y} 0 ${cuanto}`)
      tardan.push(performance.now() - desde)
    }
    const total = Date.now() - empieza
    const orden = tardan.toSorted((a, b) => a - b)
    const dice = n => `${n.toFixed(1)} ms`
    console.log(orden_de(orden, dice), `· en total ${total} ms y ${Math.round(await gastado() - antes)} ms de procesador`)
  } else if (que === 'cierra') {
    await cierra()
  } else if (que === 'copiado') {
    const archivo = join(datos, 'copiado.txt')
    console.log(`Copiado:\n${existsSync(archivo) ? readFileSync(archivo, 'utf8') : '(nada)'}\n---`)
    rmSync(archivo, { force: true })
  } else if (orden === 'ha oído') {
    console.log(`Claude ha oído:\n${existsSync(oye) ? readFileSync(oye, 'utf8') : '(nada)\n'}---`)
    rmSync(oye, { force: true })
  } else if (que === 'sigue') {
    const { default: haz } = await import(pathToFileURL(join(aqui, resto[0])))
    try {
      await haz({ manda, pausa, sitio, datos, entorno, abierto: () => vivo, lup: () => lup.pid })
    } catch (error) {
      console.log('MAL:', error.stack ?? error)
      process.exitCode = 1
      break
    }
  } else if (orden === 'ha pedido') {
    for (const nombre of ['pedido.txt', 'claves-que-ve.txt']) {
      const archivo = join(datos, nombre)
      console.log(`${nombre}:\n${existsSync(archivo) ? readFileSync(archivo, 'utf8') : '(nada)\n'}---`)
      rmSync(archivo, { force: true })
    }
  } else if (que === 'toca') {
    const [derecha, y, espera] = resto
    const x = Number((process.env.TAM ?? '1600x1000').split('x')[0]) - 16 - Number(derecha)
    await manda(`move ${x} ${y}`)
    const sale = await windows('-File', join(aqui, 'toca.ps1'), '-id', String(lup.pid), '-x', String(x), '-y', y)
    const bien = new RegExp(`^${espera}:\\d+$`).test(sale)
    console.log(bien ? 'Bien:' : 'MAL:', orden, '→', sale)
    if (!bien) process.exitCode = 1
  } else if (que === 'aprieta') {
    const [tecla, ms, codigo, cada = '0'] = resto
    await windows('-File', join(aqui, 'tecla.ps1'), '-id', String(lup.pid), '-vk', tecla, '-ms', ms, '-scan', codigo, '-cada', cada)
  } else {
    const contesta = await manda(orden)
    if (que === 'find') {
      console.log(orden, '→', contesta)
      continue
    }
    if (contesta.includes('"ok":false') || contesta === 'sin respuesta') {
      console.log('Ha fallado:', orden, '→', contesta.slice(0, 1500))
      process.exitCode = 1
      break
    }
  }
}
if (vivo) {
  lup.stdin.write('quit\n')
  await pausa(3000)
  if (vivo) lup.kill()
}
// Pesa mucho y se vuelve a copiar cada vez. Windows tarda un momento en soltarlo.
await pausa(300)
try { rmSync(programa, { maxRetries: 5, retryDelay: 200 }) } catch {}
console.log('Fotos en', sitio)
