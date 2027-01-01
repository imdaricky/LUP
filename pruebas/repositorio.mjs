// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Un proyecto de usar y tirar, con git y con un «fuera» que es otra carpeta de aquí: nada sale del ordenador.
//
// `sin_guardar`: con algo cambiado por la persona. `cambiado`: con lo que habría hecho una IA (cambia.mjs). `por_subir` y `por_bajar`: cuántos guardados de cada, y con `choca`,
// los de fuera cambian lo mismo que la persona. `rama`: en cuál
// se está. `github`: hace como si estuviera en GitHub, para ver sus botones; de ahí no se puede subir ni traer nada.
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { pasos } from './ia-de-mentira/claude/cambia.mjs'

const PRECIOS = `// Los precios de la tienda, en céntimos.
const IVA = 0.04

export const panes = [
  { nombre: 'Barra', precio: 110, kilo: 0.25 },
  { nombre: 'Hogaza', precio: 420, kilo: 1 },
  { nombre: 'Centeno', precio: 380, kilo: 0.75 },
  { nombre: 'Molde', precio: 290, kilo: 0.5 },
]

export function conIva(precio) {
  return Math.round(precio * (1 + IVA))
}

export function porKilo(pan) {
  return Math.round(pan.precio / pan.kilo)
}

function enEuros(centimos) {
  return (centimos / 100).toFixed(2) + ' €'
}

export function etiqueta(pan) {
  const precio = enEuros(conIva(pan.precio))
  return pan.nombre + ': ' + precio
}

// Lo que se cobra por un pedido entero.
export function total(pedido) {
  let suma = 0
  for (const linea of pedido) {
    suma = suma + linea.pan.precio * linea.cuantos
  }
  return conIva(suma)
}

export function resumen(pedido) {
  const lineas = pedido.map(linea => linea.cuantos + ' × ' + linea.pan.nombre)
  return lineas.join(', ')
}
`
const MENU = ['# Menú del día', '', '- Pan de pueblo con tomate', '- Bocadillo de tortilla', '- Helado de higo', '', 'Se sirve de 13:00 a 15:30.', '']
const ESTILOS = `.carta {
  max-width: 60ch;
  color: #222;
}

.carta .precio {
  text-align: right;
}
`

export function repositorio(sitio, { sin_guardar = true, cambiado = false, por_subir = 0, por_bajar = 0, choca = false, rama, github = false } = {}) {
  const [base, fuera, otra] = ['panaderia', 'fuera.git', 'otra persona'].map(nombre => join(sitio, nombre))
  const git = (carpeta, ...orden) => execFileSync('git', ['-C', carpeta, ...orden], { stdio: ['ignore', 'pipe', 'pipe'] }).toString().trim()
  const pon = (carpeta, ruta, texto) => {
    mkdirSync(dirname(join(carpeta, ruta)), { recursive: true })
    writeFileSync(join(carpeta, ruta), texto)
  }
  const presenta = carpeta => {
    const ajustes = { 'user.name': 'Prueba', 'user.email': 'prueba@example.com', 'commit.gpgsign': 'false', 'core.autocrlf': 'false', 'credential.helper': '' }
    for (const [cual, valor] of Object.entries(ajustes)) git(carpeta, 'config', cual, valor)
  }
  const guarda = (carpeta, mensaje) => {
    git(carpeta, 'add', '-A')
    git(carpeta, 'commit', '-qm', mensaje)
  }
  mkdirSync(base, { recursive: true })
  git(sitio, 'init', '-q', '--bare', '-b', 'main', fuera)
  git(base, 'init', '-q', '-b', 'main')
  presenta(base)
  pon(base, 'src/precios.js', PRECIOS)
  pon(base, 'menú del día.md', MENU.join('\r\n'))
  pon(base, 'estilos.css', ESTILOS)
  pon(base, 'viejo.txt', 'Esto ya no se usa.\nEs de la web de antes.\n')
  pon(base, 'notas.txt', 'Llamar al harinero.\nPedir cajas.\n')
  guarda(base, 'La web de la panadería')
  git(base, 'remote', 'add', 'origin', fuera)
  git(base, 'push', '-qu', 'origin', 'main')
  if (rama) {
    git(base, 'switch', '-qc', rama)
    git(base, 'push', '-qu', 'origin', rama)
  }
  if (por_bajar) {
    git(sitio, 'clone', '-q', '-c', 'core.autocrlf=false', fuera, otra)
    presenta(otra)
    if (rama) git(otra, 'switch', '-q', rama)
    for (let n = 1; n <= por_bajar; n++) {
      pon(otra, choca ? 'notas.txt' : `horario ${n}.txt`, `Los sábados, hasta las 14:${n}0.\n`)
      guarda(otra, `El horario del sábado, ${n}`)
    }
    git(otra, 'push', '-q')
    git(base, 'fetch', '-q')
  }
  const DICE = ['El precio de la hogaza', 'La carta de otoño', 'El teléfono, arriba', 'Fotos más ligeras']
  for (let n = 0; n < por_subir; n++) {
    pon(base, 'novedades.txt', `${DICE.slice(0, n + 1).join('\n')}\n`)
    guarda(base, DICE[n % DICE.length])
  }
  if (sin_guardar) pon(base, 'notas.txt', 'Llamar al harinero.\nPedir cajas.\nCambiar la bombilla del horno.\n')
  if (cambiado) [...pasos(base)]
  if (github) {
    git(base, 'remote', 'set-url', 'origin', 'https://github.com/panaderia-de-mentira/web.git')
    // Por si algo lo intentara: aquí no contesta nadie.
    git(base, 'config', 'http.proxy', 'http://127.0.0.1:9')
  }
  return base
}
