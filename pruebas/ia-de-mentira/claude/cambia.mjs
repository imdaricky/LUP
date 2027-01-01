// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Lo que hace la IA de mentira cuando se le dice «cambia»: tocar de verdad los archivos de `repositorio.mjs`, en la
// carpeta en la que está. Unos con sus pasos de editar y otros con una orden, que es lo que luego no consta.
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const OFERTAS = `import { conIva } from './precios.js'

// Los martes, el centeno a mitad de precio.
export function oferta(pan, dia) {
  if (dia === 'martes' && pan.nombre === 'Centeno') {
    return conIva(pan.precio / 2)
  }
  return conIva(pan.precio)
}
`

const EDITA = [
  ['src/precios.js', "  { nombre: 'Molde', precio: 290, kilo: 0.5 },", "  { nombre: 'Calabaza', precio: 450, kilo: 0.75 },\n  { nombre: 'Molde', precio: 310, kilo: 0.5 },"],
  ['src/precios.js', "  return (centimos / 100).toFixed(2) + ' €'", "  return (centimos / 100).toFixed(2).replace('.', ',') + ' €'"],
  ['src/precios.js', '  let suma = 0\n  for (const linea of pedido) {\n    suma = suma + linea.pan.precio * linea.cuantos\n  }\n  return conIva(suma)', '  const suma = pedido.reduce((suma, linea) => suma + linea.pan.precio * linea.cuantos, 0)\n  return conIva(suma)'],
  ['menú del día.md', '- Helado de higo', '- Crema de calabaza'],
]

/// Cada paso toca lo suyo al pedirlo, y dice cómo lo contaría la IA.
export function* pasos(carpeta) {
  const lee = ruta => readFileSync(join(carpeta, ruta), 'utf8')
  for (const [ruta, old_string, new_string] of EDITA) {
    const file_path = join(carpeta, ruta)
    writeFileSync(file_path, lee(ruta).replace(old_string, () => new_string))
    yield ['Edit', { file_path, old_string, new_string }]
  }
  const file_path = join(carpeta, 'src/ofertas.js')
  writeFileSync(file_path, OFERTAS)
  yield ['Write', { file_path, content: OFERTAS }]
  writeFileSync(join(carpeta, 'estilos.css'), lee('estilos.css').replace('#222', '#1c1c1c'))
  if (existsSync(join(carpeta, 'viejo.txt'))) rmSync(join(carpeta, 'viejo.txt'))
  yield ['Bash', { command: "sed -i 's/#222/#1c1c1c/' estilos.css && rm viejo.txt", description: 'Oscurece la carta y quita lo viejo' }]
}

export async function cambia(da, pausa) {
  // La de verdad también se lo piensa antes de tocar nada.
  await pausa(4500)
  for (const [nombre, entrada] of pasos(process.cwd())) {
    await da(nombre, entrada)
    await pausa(120)
  }
}
