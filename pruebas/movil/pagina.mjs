// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// La página de Lup en un navegador que hace de móvil, contra el Lup de verdad y las IA de mentira. La llama el guion
// `enlace.txt`. Deja sus fotos junto a las de Lup y se para en lo primero que no sea como tiene que ser.
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const MOVIL = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, locale: 'es-ES' }
const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 26_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1'
const ANDROID = 'Mozilla/5.0 (Linux; Android 16; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36'

export default async function haz({ manda, pausa, sitio, datos }) {
  const donde = process.env.LUP_PLAYWRIGHT
  if (!donde) throw new Error('Falta LUP_PLAYWRIGHT: la carpeta de Playwright.')
  const { default: { chromium, webkit } } = await import(pathToFileURL(join(donde, 'index.mjs')))
  // Con LUP_WEBKIT, el programa del navegador en el que está hecho el del iPhone. No es Safari, pero es lo más parecido que hay aquí.
  const suyo = process.env.LUP_WEBKIT
  const navegador = await (suyo ? webkit.launch({ executablePath: suyo }) : chromium.launch({ channel: 'msedge' }))
  const quejas = []
  try {
    await recorre({ navegador, manda, pausa, sitio, datos, quejas })
  } catch (error) {
    for (const [n, hoja] of navegador.contexts().flatMap((una) => una.pages()).entries()) {
      await hoja.screenshot({ path: join(sitio, `fallo-${n + 1}.png`) }).catch(() => {})
    }
    throw error
  } finally {
    console.log(quejas.length ? `Quejas del navegador:\n${quejas.join('\n')}` : 'El navegador no se queja de nada.')
    await navegador.close()
  }
}

async function recorre({ navegador, manda, pausa, sitio, datos, quejas }) {
  const foto = (hoja, nombre) => hoja.screenshot({ path: join(sitio, `${nombre}.png`) })
  const enLup = async (orden) => {
    const dice = await manda(orden)
    if (dice.includes('"ok":false') || dice === 'sin respuesta') throw new Error(`Lup: ${orden} → ${dice.slice(0, 600)}`)
    return dice
  }
  const lee = (nombre) => existsSync(join(datos, nombre)) ? readFileSync(join(datos, nombre), 'utf8') : ''
  const hasta = async (que, vale, cuanto = 10_000) => {
    for (const limite = Date.now() + cuanto; Date.now() < limite; await pausa(60)) if (await vale()) return
    throw new Error(`No pasa: ${que}`)
  }
  const es = (que, vale) => {
    if (!vale) throw new Error(`No es así: ${que}`)
    console.log('Bien:', que)
  }
  const enlace = () => lee('codigo-de-prueba.txt')

  /** Otro móvil: con sus colores, su nombre y su conexión, que se puede cortar. */
  async function otro(colorScheme, userAgent) {
    const casa = await navegador.newContext({ ...MOVIL, colorScheme, userAgent })
    const hoja = await casa.newPage()
    // En WebKit, Playwright mete un estilo suyo en cada foto y la página, como debe, no se lo deja.
    const no_es_nuestra = (dicho) => process.env.LUP_WEBKIT && /^Refused to apply a stylesheet|interactive-widget/.test(dicho)
    hoja.on('console', (dicho) => ['error', 'warning'].includes(dicho.type()) && !no_es_nuestra(dicho.text()) && quejas.push(dicho.text()))
    hoja.on('pageerror', (error) => quejas.push(String(error)))
    const corta = { abiertas: [], sordo: false, sin_red: false, llegan: 0 }
    await hoja.routeWebSocket(/\/canal$/, (suya) => {
      if (corta.sin_red) return suya.close()
      const lup = suya.connectToServer()
      corta.abiertas.push(suya)
      // Sordo: lo que manda el móvil llega, y lo que contesta Lup se pierde.
      lup.onMessage((dicho) => {
        corta.llegan += 1
        if (!corta.sordo) suya.send(dicho)
      })
    })
    // Para probar un cambio en la página sin volver a compilar: LUP_PAGINA=recursos/movil. El HTML no: el navegador se fía
    // de por dónde le llega para dejarle hablar con una dirección de casa.
    if (process.env.LUP_PAGINA) await hoja.route(/\.(css|js)$/, async (pide) => {
      const cual = new URL(pide.request().url()).pathname
      await pide.fulfill({ response: await pide.fetch(), body: readFileSync(join(process.env.LUP_PAGINA, cual)) })
    })
    return { hoja, corta, corte: () => Promise.all(corta.abiertas.splice(0).map((una) => una.close())) }
  }
  const { hoja, corta, corte } = await otro('light', IPHONE)
  const manten = async (cual, ms) => {
    const { x, y, width, height } = await cual.boundingBox()
    await hoja.mouse.move(x + width / 2, y + height / 2)
    await hoja.mouse.down()
    await pausa(ms)
    await hoja.mouse.up()
  }
  /** Nada se sale por los lados, lo que se toca mide 44 y en lo que se escribe la letra es de 16. */
  const se_puede_usar = async (que) => {
    const mal = await hoja.evaluate(() => {
      const mal = []
      if (document.documentElement.scrollWidth > innerWidth) mal.push(`se sale: ${document.documentElement.scrollWidth}`)
      for (const uno of document.querySelectorAll('button, input, textarea, .opcion')) {
        const { width, height } = uno.getBoundingClientRect()
        if (!width || uno.closest('.opcion') !== null && !uno.matches('.opcion')) continue
        if (height < 43.5 || width < 43.5) mal.push(`${uno.id || uno.className}: ${Math.round(width)}x${Math.round(height)}`)
        if (uno.matches('input, textarea') && parseFloat(getComputedStyle(uno).fontSize) < 16) mal.push(`letra pequeña: ${uno.id}`)
      }
      return mal
    })
    es(`${que}, se puede usar con una mano${mal.length ? `: ${mal.join(', ')}` : ''}`, !mal.length)
  }

  // -------------------------------------------------------------------------------------------
  // Entrar

  await hoja.goto(enlace())
  await hoja.locator('#lista').waitFor()
  await hoja.locator('.hilo').first().waitFor()
  es('el secreto no se queda en la dirección', !hoja.url().includes('#') && !(await hoja.evaluate(() => location.href)).includes('#'))
  await pausa(400)
  await foto(hoja, 'm01-lista-claro')
  await se_puede_usar('la lista')
  await enLup('screenshot 04-ya-hay-uno.png')

  // -------------------------------------------------------------------------------------------
  // Un chat

  await hoja.locator('.hilo', { hasText: 'La carta de otoño' }).click()
  await hoja.locator('.persona').first().waitFor()
  await pausa(300)
  await foto(hoja, 'm02-chat-claro')
  await se_puede_usar('un chat')
  await hoja.locator('button.paso').first().click()
  await hoja.locator('.detalle').first().waitFor()
  await pausa(300)
  await foto(hoja, 'm03-un-paso')

  await hoja.fill('#texto', 'di Hola desde el sofá')
  await hoja.click('#manda')
  await hasta('contesta', () => hoja.locator('.respuesta, .escrito').filter({ hasText: 'Hola desde el sofá' }).count())
  es('lo escrito llega y se ve la respuesta', lee('oido.txt').includes('di Hola desde el sofá'))
  await foto(hoja, 'm04-contesta')
  await pausa(1_000)
  corta.llegan = 0
  await pausa(3_000)
  es('con todo quieto, no viaja nada', corta.llegan <= 1)

  // A mitad: se escribe mientras trabaja, y se le para.
  await hoja.fill('#texto', 'trabaja 30')
  await hoja.click('#manda')
  await hoja.locator('#para').waitFor()
  await hoja.locator('.paso.en_marcha').first().waitFor()
  await pausa(200)
  await foto(hoja, 'm05-trabajando')
  await hoja.fill('#texto', 'di Y también el horario')
  await hoja.locator('#ya').waitFor()
  await foto(hoja, 'm06-a-mitad')
  await se_puede_usar('escribir a mitad')
  await hoja.click('#manda')
  await hoja.locator('#cola p', { hasText: 'Aún no lo ha leído' }).waitFor()
  await foto(hoja, 'm07-en-la-cola')
  await hoja.click('#para')
  await hasta('para y lee lo que esperaba', () => hoja.locator('.escrito', { hasText: 'Y también el horario' }).count())
  es('se le escribe a mitad y se le para', !(await hoja.locator('#para').isVisible()))

  // -------------------------------------------------------------------------------------------
  // Permisos

  const pide = async (texto) => {
    await hoja.fill('#texto', texto)
    await hoja.click('#manda')
    await hoja.locator('#tarjeta h2').waitFor()
    await pausa(400)
  }
  await pide('permiso')
  await foto(hoja, 'm08-permiso')
  await se_puede_usar('un permiso')
  await enLup('screenshot 05-el-permiso-aqui.png')
  const si = hoja.locator('.mantener')
  await si.tap()
  await manten(si, 250)
  await pausa(900)
  es('un toque no da permiso', await si.isVisible() && await si.isEnabled())
  await manten(si, 900)
  await hoja.locator('#tarjeta').waitFor({ state: 'hidden' })
  es('mantenerlo, sí', true)
  await hasta('sigue', () => hoja.locator('#para').isHidden())
  await pide('permiso')
  await hoja.locator('.botones .no').tap()
  await hoja.locator('#tarjeta').waitFor({ state: 'hidden' })
  es('decir que no es un toque', true)
  await hasta('sigue', () => hoja.locator('#para').isHidden())
  await foto(hoja, 'm09-despues')

  // -------------------------------------------------------------------------------------------
  // Un hilo nuevo, con otra IA

  await hoja.click('#atras')
  await hoja.click('#nuevo')
  await hoja.locator('#empieza').waitFor()
  await hoja.fill('#empieza-texto', 'pregunta por el horario')
  await hoja.locator('#ias .opcion', { hasText: 'Claude' }).tap()
  await pausa(200)
  await foto(hoja, 'm10-nuevo')
  await se_puede_usar('un hilo nuevo')
  es('solo salen las IA conectadas', (await hoja.locator('#ias .opcion').allInnerTexts()).join() === 'Claude,OpenCode')
  await hoja.click('#empieza-ya')
  await hoja.locator('#tarjeta .pregunta').first().waitFor()
  await pausa(400)
  await foto(hoja, 'm11-preguntas')
  await se_puede_usar('unas preguntas')
  es('sin contestar a todas no se manda', await hoja.locator('#tarjeta .lleno').isDisabled())
  await hoja.locator('.opcion', { hasText: 'A las 14:30' }).tap()
  await hoja.locator('.opcion', { hasText: 'Calabaza' }).tap()
  await hoja.locator('.opcion', { hasText: 'Nueces' }).tap()
  await foto(hoja, 'm12-contestadas')
  await hoja.locator('#tarjeta .lleno').tap()
  await hoja.locator('#tarjeta').waitFor({ state: 'hidden' })
  await hasta('Claude oye lo elegido', () => /A las 14:30.*Calabaza, Nueces/.test(lee('claude-oye.txt')))
  es('lo elegido llega como es', true)

  await hasta('acaba', () => hoja.locator('#para').isHidden())
  await pide('delicado')
  await foto(hoja, 'm13-delicado')
  es('lo delicado no se acepta desde aquí', !(await si.count()) && await hoja.locator('.solo-alli').isVisible())
  await hoja.locator('.decir').tap()
  await hoja.locator('.porque input').fill('Mejor en la carpeta de pruebas')
  await foto(hoja, 'm14-por-que-no')
  await hoja.locator('.botones .no').tap()
  await hasta('Claude oye por qué no', () => lee('claude-oye.txt').includes('Mejor en la carpeta de pruebas'))
  es('se le puede decir que no y por qué', true)
  await hasta('acaba', () => hoja.locator('#para').isHidden())

  // -------------------------------------------------------------------------------------------
  // Se corta la wifi

  const veces = (texto) => lee('claude-oye.txt').split('\n').filter((linea) => linea.includes('le dicen') && linea.includes(texto)).length
  corta.sordo = true
  await hoja.fill('#texto', 'una sola vez')
  await hoja.click('#manda')
  await hasta('ha llegado', () => veces('una sola vez') === 1)
  await corte()
  corta.sin_red = true
  await hoja.locator('#corte').waitFor()
  await pausa(200)
  await foto(hoja, 'm15-cortado')
  await hoja.fill('#texto', 'escrito sin wifi')
  await hoja.click('#manda')
  await hoja.locator('#cola p', { hasText: 'Sale al volver' }).first().waitFor()
  await foto(hoja, 'm16-sale-al-volver')
  corta.sordo = corta.sin_red = false
  await hoja.locator('#corte').waitFor({ state: 'hidden', timeout: 20_000 })
  await hasta('sale lo escrito sin wifi', () => veces('escrito sin wifi') === 1)
  await hasta('no queda nada pendiente', async () => !(await hoja.locator('#cola p').count()))
  await pausa(1_500)
  es('nada se pierde ni se repite', veces('una sola vez') === 1 && veces('escrito sin wifi') === 1)
  es('sigue en el mismo chat, con lo suyo', await hoja.locator('.persona', { hasText: 'escrito sin wifi' }).count() === 1
    && await hoja.locator('.persona', { hasText: 'una sola vez' }).count() === 1)
  await foto(hoja, 'm17-de-vuelta')
  // En el más pequeño que hay, y con el teclado abierto, sigue cabiendo.
  await hoja.setViewportSize({ width: 320, height: 568 })
  await pide('permiso')
  await foto(hoja, 'm17-pequeno')
  await se_puede_usar('en un móvil pequeño')
  await hoja.setViewportSize({ width: 320, height: 320 })
  await pausa(300)
  await foto(hoja, 'm17-pequeno-con-teclado')
  es('con el teclado abierto se lee qué va a hacer y se llega a los botones', await hoja.evaluate(() => {
    const cabe = (uno, en) => {
      const [suyo, donde] = [uno.getBoundingClientRect(), en.getBoundingClientRect()]
      return suyo.top >= donde.top && suyo.bottom <= donde.bottom + 1
    }
    const dentro = document.querySelector('#tarjeta .dentro')
    return cabe(document.querySelector('.mantener'), document.documentElement) && cabe(dentro.querySelector('h2'), dentro)
      && dentro.clientHeight > 70
  }))
  await hoja.setViewportSize(MOVIL.viewport)
  await manten(si, 900)
  await hoja.locator('#tarjeta').waitFor({ state: 'hidden' })
  await hoja.reload()
  await hoja.locator('.persona', { hasText: 'escrito sin wifi' }).waitFor()
  es('al recargar vuelve donde estaba, sin código', true)

  // -------------------------------------------------------------------------------------------
  // Otro móvil, en oscuro

  await enLup('click label:"Añadir otro móvil"')
  await pausa(600)
  await enLup('screenshot 06-otro-codigo.png')
  const segundo = await otro('dark', ANDROID)
  const dos = segundo.hoja
  await dos.goto(enlace())
  await dos.locator('.hilo').first().waitFor()
  await hoja.fill('#texto', 'permiso')
  await hoja.click('#manda')
  await dos.locator('.hilo.espera').waitFor()
  await pausa(300)
  await foto(dos, 'm18-lista-oscuro')
  await dos.locator('.hilo.espera').tap()
  await dos.locator('#tarjeta h2').waitFor()
  await pausa(400)
  await foto(dos, 'm19-permiso-oscuro')
  await dos.locator('.botones .no').tap()
  await hoja.locator('#tarjeta').waitFor({ state: 'hidden' })
  es('lo que contesta uno lo ve el otro', true)
  await dos.click('#atras')
  await dos.locator('.hilo', { hasText: 'Vale. Escríbelo' }).tap()
  await dos.locator('.persona').first().waitFor()
  es('si un chat no pregunta nada, se dice', await dos.locator('#no-pregunta').isVisible())
  await dos.locator('#mas').tap()
  await hasta('trae lo de antes', async () => await dos.locator('.persona').count() > 12)
  await foto(dos, 'm20-no-pregunta')
  await dos.click('#atras')
  await dos.locator('.hilo', { hasText: 'Compara el horario' }).tap()
  await dos.locator('.persona').first().waitFor()
  await pausa(300)
  await foto(dos, 'm20-de-todo-oscuro')
  await dos.locator('#hablado').evaluate((caja) => (caja.scrollTop = 0))
  await pausa(300)
  await foto(dos, 'm21-de-todo-arriba')
  await enLup('screenshot 07-dos-moviles.png')
  const otra_vez = await otro('dark', ANDROID)
  await otra_vez.hoja.goto(enlace())
  await otra_vez.hoja.locator('#entrada-pega').waitFor()
  await foto(otra_vez.hoja, 'm22-codigo-usado')
  es('un código usado no vuelve a valer', await otra_vez.hoja.locator('#entrada-titulo').innerText() === 'Ese código ya no vale')

  // -------------------------------------------------------------------------------------------
  // Quitar uno y apagar

  await enLup('click label:"Quitar Android"')
  await dos.locator('#entrada').waitFor()
  await pausa(200)
  await foto(dos, 'm23-quitado')
  es('al quitarlo, sale', await dos.locator('#entrada-titulo').innerText() === 'Este móvil ya no puede entrar')
  await enLup('click label:"Apagar"')
  await hoja.locator('#entrada').waitFor()
  await pausa(300)
  await foto(hoja, 'm24-apagado')
  await enLup('screenshot 08-apagado.png')
  await enLup('click label:"Encender"')
  await pausa(1_500)
  await enLup('screenshot 09-encendido-otra-vez.png')
  await hoja.click('#entrada-otra')
  await hoja.locator('.persona').first().waitFor()
  es('al encenderlo otra vez, entra sin código y sigue donde estaba', true)
}
