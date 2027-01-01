// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Lo que el Claude de mentira deja apuntado, como el de verdad (comprobado con la 2.1.356): cada conversación en su
// archivo, cómo estaba cada archivo antes de tocarlo, seguir una por la mitad y devolver los archivos.
//
// Solo escribe en la casa de mentira que le diga CLAUDE_CASA. Sin ella no apunta nada.
import { randomUUID } from 'node:crypto'
import { appendFileSync, copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { basename, dirname, join, resolve } from 'node:path'

const casa = process.env.CLAUDE_CASA
const obra = process.cwd()
const carpeta = casa && join(casa, '.claude', 'projects', obra.replace(/[^a-zA-Z0-9]/g, '-'))
const con = nombre => process.argv[process.argv.indexOf(nombre) + 1 || Infinity]
const [viene, corta] = [con('--resume'), con('--resume-session-at')]

const suyo = sesion => join(carpeta, `${sesion}.jsonl`)
const copias = sesion => join(casa, '.claude', 'file-history', sesion)
const filas = sesion => existsSync(suyo(sesion))
  ? readFileSync(suyo(sesion), 'utf8').split('\n').filter(Boolean).map(linea => JSON.parse(linea)) : []
const lee = ruta => existsSync(ruta) ? readFileSync(ruta) : null
const llano = bytes => bytes && bytes.toString('utf8').replaceAll('\r\n', '\n')

/** En qué conversación está. Si se ha cortado otra, es nueva, y la de antes no se toca. */
export const sesion = casa ? (viene && !corta ? viene : randomUUID()) : `mentira-${process.pid}`
/** Lo que diría el de verdad si no encuentra por dónde cortar. */
export let falla
let ultimo = null
let mensaje = null

if (casa) {
  mkdirSync(carpeta, { recursive: true })
  if (corta) sale_de_otra()
  else ultimo = filas(sesion).findLast(fila => fila.uuid)?.uuid ?? null
}

function sale_de_otra() {
  const todas = filas(viene)
  const donde = todas.findIndex(fila => fila.uuid === corta)
  if (donde < 0) {
    falla = `No message found with message.uuid of: ${corta}`
    return
  }
  // Si había resumido, la nueva empieza en el resumen.
  const desde = Math.max(0, todas.slice(0, donde + 1).findLastIndex(fila => fila.subtype === 'compact_boundary'))
  const quedan = todas.slice(desde, donde + 1).map(fila => ({ ...fila, ...(fila.sessionId && { sessionId: sesion }) }))
  writeFileSync(suyo(sesion), quedan.map(fila => `${JSON.stringify(fila)}\n`).join(''))
  if (existsSync(copias(viene))) cpSync(copias(viene), copias(sesion), { recursive: true })
  ultimo = corta
}

function apunta(fila) {
  if (casa) appendFileSync(suyo(sesion), `${JSON.stringify(fila)}\n`)
}

function dice(fila) {
  const uuid = fila.uuid ?? randomUUID()
  apunta({ parentUuid: ultimo, isSidechain: false, sessionId: sesion, cwd: obra, ...fila, uuid, timestamp: new Date().toISOString() })
  ultimo = uuid
  return uuid
}

/** Un mensaje de la persona. Aquí se apunta cómo está lo que ya se había tocado. */
export function persona(uuid, content) {
  if (!casa) return
  mensaje = dice({ type: 'user', uuid, message: { role: 'user', content } })
  const tocados = [...new Set(filas(sesion).filter(fila => fila.type === 'file-history-delta').map(fila => fila.trackingPath))]
  const trackedFileBackups = Object.fromEntries(tocados.map(ruta => [ruta, copia(ruta)]))
  apunta({ type: 'file-history-snapshot', messageId: mensaje, snapshot: { messageId: mensaje, trackedFileBackups }, isSnapshotUpdate: false })
}

/** Uno que lee sin haber acabado el turno: no empieza otro, así que ahí no hay punto al que volver. */
export const a_mitad = (source_uuid, prompt) => casa &&
  dice({ type: 'attachment', attachment: { type: 'queued_command', prompt, source_uuid, commandMode: 'prompt', origin: { kind: 'human' } } })

export const ella = content => casa && dice({ type: 'assistant', message: { role: 'assistant', content } })
export const contesta = (tool_use_id, content, toolUseResult) => casa &&
  dice({ type: 'user', message: { role: 'user', content: [{ type: 'tool_result', tool_use_id, content }] }, toolUseResult })

function copia(ruta) {
  const habia = lee(ruta)
  const backupFileName = habia && `${basename(ruta)}-${randomUUID().slice(0, 8)}@v1`
  if (habia) {
    mkdirSync(copias(sesion), { recursive: true })
    copyFileSync(ruta, join(copias(sesion), backupFileName))
  }
  return { backupFileName, version: 1, backupTime: new Date().toISOString(), realParentDir: dirname(ruta) }
}

/** Cambia un archivo de la carpeta, de verdad, y devuelve lo que diría la herramienta. */
export function escribe(nombre, cambia) {
  const ruta = resolve(obra, nombre)
  const habia = llano(lee(ruta))
  if (casa) apunta({ type: 'file-history-delta', snapshotMessageId: mensaje, trackingPath: ruta, backup: copia(ruta) })
  const queda = cambia(habia)
  mkdirSync(dirname(ruta), { recursive: true })
  writeFileSync(ruta, queda)
  return { type: habia === null ? 'create' : 'update', filePath: ruta, content: queda, originalFile: habia }
}

/** Resume: lo de antes se queda en el archivo, pero ya no lo recuerda. */
export function resume(resumen) {
  if (!casa) return
  ultimo = null
  dice({ type: 'system', subtype: 'compact_boundary', content: 'Conversation compacted', compactMetadata: { trigger: 'manual', preTokens: 120_000 } })
  dice({ type: 'user', isCompactSummary: true, isVisibleInTranscriptOnly: true, message: { role: 'user', content: resumen } })
}

/** Lo que contesta a «rewind_files». Solo sabe volver a lo de después del último resumen. */
export function devuelve({ user_message_id, dry_run }) {
  const todas = filas(sesion)
  const [resumio, desde] = [todas.findLastIndex(fila => fila.subtype === 'compact_boundary'), todas.findIndex(fila => fila.uuid === user_message_id)]
  if (desde < 0 || desde < resumio) return { canRewind: false, error: 'No file checkpoint found for this message.' }
  const eran = new Map()
  for (const fila of todas.slice(desde)) {
    const suyas = fila.type === 'file-history-delta' ? [[fila.trackingPath, fila.backup]]
      : fila.type === 'file-history-snapshot' ? Object.entries(fila.snapshot.trackedFileBackups) : []
    for (const [ruta, una] of suyas) if (!eran.has(ruta)) eran.set(ruta, una.backupFileName && readFileSync(join(copias(sesion), una.backupFileName)))
  }
  const sigue = (ruta, era) => {
    const hay = lee(ruta)
    return hay === null || era === null ? hay === era : hay.equals(era)
  }
  const cambian = [...eran].filter(([ruta, era]) => !sigue(ruta, era))
  if (dry_run) return { canRewind: true, filesChanged: cambian.map(([ruta]) => ruta), insertions: 0, deletions: 0 }
  for (const [ruta, era] of cambian) era === null ? rmSync(ruta) : writeFileSync(ruta, era)
  return { canRewind: true, skippedLinks: 0 }
}
