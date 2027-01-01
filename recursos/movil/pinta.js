// Lo que se ve de un chat: cada pieza, la tarjeta de lo que te espera, y las hebras de cada estado.
import { crea, escrito } from './escrito.js';
import { t } from './idioma.js';

const SVG = 'http://www.w3.org/2000/svg';

function dibujo(caja, clase, ...trazos) {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', caja);
  svg.setAttribute('aria-hidden', 'true');
  if (clase) svg.setAttribute('class', clase);
  for (const [d, suya] of trazos.map((t) => [t].flat())) {
    const trazo = document.createElementNS(SVG, 'path');
    trazo.setAttribute('d', d);
    if (suya) trazo.setAttribute('class', suya);
    svg.append(trazo);
  }
  return svg;
}

const ICONOS = {
  mas: ['M12 5v14', 'M5 12h14'],
  atras: ['M15 5l-7 7 7 7'],
  abre: ['M9 6l6 6-6 6'],
  manda: ['M12 19V5', 'M6 11l6-6 6 6'],
  para: ['M7.5 7.5h9v9h-9z'],
  bien: ['M5 12.5l4.5 4.5L19 7.5'],
  mal: ['M7 7l10 10', 'M17 7L7 17'],
  no: ['M6 12h12'],
};

export const icono = (cual, clase) => dibujo('0 0 24 24', clase, ...ICONOS[cual]);

const ONDA = `M${Array.from({ length: 77 }, (_, i) => {
  const x = -8 + i * 0.5;
  return `${x} ${(7 + 3.6 * Math.sin(x * 0.85)).toFixed(2)}`;
}).join('L')}`;

/** Las mismas hebras que en el ordenador (`src/hilo.rs`). */
export function glifo(estado) {
  const quieta = ['M1 6Q11 10.5 21 6'];
  const trazos = {
    trabaja: [[ONDA, 'onda']],
    espera: ['M1 10C8 10 14.6 9.6 14.6 5.2C14.6 3.2 13 2 11 2C9 2 7.4 3.2 7.4 5.2C7.4 9.6 14 10 21 10'],
    lista: ['M1 7H14', 'M13.6 7Q17 6.2 19.6 3', 'M13.6 7H19.6', 'M13.6 7Q17 7.8 19.6 11'],
    fallo: ['M1 7Q6 7 8.6 3.6', 'M13.4 10.4Q16 7 21 7'],
  };
  return dibujo('0 0 22 14', 'glifo', ...(trazos[estado] ?? quieta));
}

export function boton(clase, texto, hace) {
  const uno = crea('button', clase, texto);
  uno.type = 'button';
  if (hace) uno.addEventListener('click', hace);
  return uno;
}

export function hace(cuando) {
  const minutos = Math.floor((Date.now() / 1000 - cuando) / 60);
  if (minutos < 1) return t('ahora');
  if (minutos < 60) return t`hace ${minutos} min`;
  if (minutos < 24 * 60) return t`hace ${Math.floor(minutos / 60)} h`;
  const dias = Math.floor(minutos / (24 * 60));
  return dias === 1 ? t('ayer') : t`hace ${dias} días`;
}

// ---------------------------------------------------------------------------------------------
// Las piezas de un chat

/** Tantos pasos seguidos se leen; con más, se juntan los de antes. */
const PASOS_A_LA_VISTA = 3;

/** Junta los pasos que van seguidos. Cada bloque sabe de qué piezas sale, para no volver a hacerlo si no han cambiado. */
export function bloques(piezas, desde) {
  const sale = [];
  piezas.forEach((una, i) => {
    const n = desde + i;
    if (una.es === 'pensado' && una.acabado && !una.texto.trim()) return;
    const antes = sale.at(-1);
    if (una.es === 'paso' && antes?.pasos) antes.pasos.push({ n, una });
    else if (una.es === 'paso') sale.push({ n, pasos: [{ n, una }] });
    else sale.push({ n, una });
  });
  return sale;
}

export function pinta_bloque(bloque, { abiertos, detalles, al_abrir }) {
  if (!bloque.pasos) return pinta_pieza(bloque.una);
  const caja = crea('div', 'pasos');
  const junto = `junto-${bloque.n}`;
  const guarda = bloque.pasos.length > PASOS_A_LA_VISTA + 1 ? bloque.pasos.slice(0, -PASOS_A_LA_VISTA) : [];
  if (guarda.length) {
    const mal = guarda.filter(({ una }) => una.como === 'mal').length;
    const abierto = abiertos.has(junto);
    const fallan = mal === 1 ? t`${guarda.length} pasos, uno ha fallado` : t`${guarda.length} pasos, ${mal} han fallado`;
    const dicho = mal ? fallan : t`${guarda.length} pasos`;
    const fila = boton('paso', '', () => al_abrir(junto));
    fila.setAttribute('aria-expanded', abierto);
    fila.append(icono('abre', 'abre'), crea('span', '', dicho));
    caja.append(fila);
    if (abierto) caja.append(...guarda.flatMap((paso) => pinta_paso(paso, abiertos, detalles, al_abrir)));
  }
  caja.append(...bloque.pasos.slice(guarda.length).flatMap((paso) => pinta_paso(paso, abiertos, detalles, al_abrir)));
  return caja;
}

function pinta_paso({ n, una }, abiertos, detalles, al_abrir) {
  const abierto = abiertos.has(n);
  const fila = crea(una.dentro ? 'button' : 'div', `paso ${una.como}`);
  const dibujos = { en_marcha: () => glifo('trabaja'), bien: () => icono('bien'), mal: () => icono('mal'), no: () => icono('no') };
  const dicho = { en_marcha: t('En marcha: '), mal: t('Ha fallado: '), no: t('No se le ha dejado: ') }[una.como];
  const frase = crea('span', '', una.como === 'no' ? `${una.frase} · No` : una.frase);
  if (dicho) fila.setAttribute('aria-label', dicho + una.frase);
  fila.append(dibujos[una.como](), frase);
  if (!una.dentro) return [fila];
  fila.type = 'button';
  fila.setAttribute('aria-expanded', abierto);
  fila.append(icono('abre', 'abre'));
  fila.addEventListener('click', () => al_abrir(n));
  return abierto ? [fila, pinta_detalle(detalles.get(n))] : [fila];
}

function pinta_detalle(partes) {
  if (!partes) return crea('div', 'detalle', t('Trayéndolo'));
  if (!partes.length) return crea('div', 'detalle', t('No hay nada más que ver.'));
  return crea('div', 'detalle', ...partes.flatMap(({ titulo, texto, lineas }) => [
    titulo && crea('h3', '', titulo),
    texto && crea(titulo ? 'pre' : 'p', titulo ? 'codigo dobla' : '', texto),
    lineas && pinta_lineas(lineas),
  ]));
}

export function pinta_lineas(lineas) {
  const clases = { '+': 'pone', '-': 'quita', '@': 'archivo' };
  const filas = lineas.map(({ signo, texto }) => {
    const fila = crea('p', clases[signo] ?? '', texto);
    fila.dataset.signo = signo === '-' ? '−' : signo;
    return fila;
  });
  const caja = crea('div', 'lineas', crea('div', '', ...filas));
  // Se puede mover con el teclado, porque se sale por los lados.
  caja.tabIndex = 0;
  caja.setAttribute('role', 'group');
  caja.setAttribute('aria-label', t('Lo que cambia'));
  return caja;
}

function pinta_pieza(una) {
  switch (una.es) {
    case 'persona': {
      const fotos = una.imagenes === 1 ? t('1 imagen') : t`${una.imagenes} imágenes`;
      return crea('div', 'persona', una.texto, una.imagenes > 0 && crea('small', '', fotos));
    }
    case 'respuesta':
      return escrito(una.texto);
    case 'pensado':
      return crea('p', 'pensado', una.acabado ? t('Lo ha pensado') : t('Pensando'));
    case 'lista':
      return crea('ul', 'cosas', ...una.cosas.map(({ texto, hecho }) => crea('li', hecho, texto)));
    case 'aviso':
      return crea('p', 'aviso', una.texto);
    case 'error':
      return crea('p', 'error', una.texto);
    case 'resumido':
      return crea('p', 'de-nuevo', t('Aquí hizo un resumen'));
    default:
      return crea('p', 'de-nuevo', t('Empieza de nuevo'));
  }
}

// ---------------------------------------------------------------------------------------------
// La tarjeta

/** Lo que tarda en valer: un toque perdido, o el móvil en el bolsillo, no dan permiso. */
const MANTENER = 650;

/** Un botón que hay que mantener. Con el teclado o un lector de pantalla son dos toques: el segundo confirma. */
function mantener(nombre, acaba) {
  const pista = crea('small', '', t('Mantén pulsado'));
  const uno = crea('button', 'mantener', nombre, pista);
  uno.type = 'button';
  let reloj = null;
  let armado = false;
  let ultimo = 0;
  const deja = () => {
    clearTimeout(reloj);
    reloj = null;
    uno.classList.remove('va');
  };
  uno.addEventListener('pointerdown', (toque) => {
    if (uno.disabled || !toque.isPrimary || toque.button) return;
    uno.setPointerCapture?.(toque.pointerId);
    uno.classList.add('va');
    ultimo = Date.now();
    reloj = setTimeout(() => {
      deja();
      navigator.vibrate?.(12);
      acaba();
    }, MANTENER);
  });
  for (const fin of ['pointerup', 'pointercancel', 'lostpointercapture']) uno.addEventListener(fin, deja);
  uno.addEventListener('pointermove', (toque) => {
    const { left, right, top, bottom } = uno.getBoundingClientRect();
    if (toque.clientX < left || toque.clientX > right || toque.clientY < top || toque.clientY > bottom) deja();
  });
  uno.addEventListener('contextmenu', (menu) => menu.preventDefault());
  uno.addEventListener('click', () => {
    // El clic de después de un dedo no cuenta. El de un lector de pantalla llega sin dedo.
    if (uno.disabled || Date.now() - ultimo < 1_500) return;
    if (armado) return void acaba();
    armado = true;
    pista.textContent = t('Púlsalo otra vez para confirmar');
    setTimeout(() => {
      armado = false;
      pista.textContent = t('Mantén pulsado');
    }, 5_000);
  });
  return uno;
}

/** `manda` recibe lo que se contesta. Cada tarjeta contesta una vez. */
export function pinta_tarjeta(permiso, manda) {
  let contestado = false;
  const contesta = (orden) => {
    if (contestado) return;
    if (manda(orden) === false) return;
    contestado = true;
    for (const cosa of cosas.flatMap((una) => [una, ...una.querySelectorAll('button, input')])) cosa.disabled = true;
  };
  const cosas = [];
  const dentro = crea('div', 'dentro', crea('h2', '', permiso.titulo));
  const botones = crea('div', 'botones');
  // Lo que se haya escrito cuenta también si se pulsa «No».
  let porque = () => '';
  const no = (nombre) => {
    return boton('hueco no', nombre, () => contesta({ hace: 'niega', permiso: permiso.id, porque: porque() }));
  };
  if (permiso.preguntas?.length) {
    const cuales = permiso.preguntas.map((pregunta, n) => pinta_pregunta(pregunta, `${permiso.id}-${n}`));
    const va = boton('lleno', t('Contestar'), () => contesta({ hace: 'responde', permiso: permiso.id, respuestas: cuales.map((una) => una.lee()) }));
    const mira = () => {
      va.disabled = contestado || !cuales.every((una) => una.lista());
    };
    dentro.append(...cuales.map((una) => una.caja));
    dentro.addEventListener('input', mira);
    mira();
    botones.append(no(t('Saltar')), va);
  } else {
    dentro.append(
      ...permiso.explica.map((dicho) => crea('p', 'explica', dicho)),
      ...permiso.avisos.map((dicho) => crea('p', 'ojo', dicho)),
      ...(permiso.archivo ? [crea('p', 'ruta', permiso.archivo)] : []),
      ...(permiso.texto ? [crea('pre', 'codigo dobla', permiso.texto)] : []),
      ...(permiso.lineas.length ? [pinta_lineas(permiso.lineas)] : []),
      ...(permiso.plan ? [escrito(permiso.plan)] : []),
      ...(permiso.mirando ? [crea('p', 'explica', t('Mirando qué cambia'))] : []),
    );
    botones.append(no(permiso.no));
    if (!permiso.solo_en_el_ordenador) {
      const si = mantener(permiso.si, () => contesta({ hace: 'permite', permiso: permiso.id }));
      si.disabled = permiso.mirando;
      botones.append(si);
    }
  }
  cosas.push(dentro);
  if (permiso.solo_en_el_ordenador) cosas.push(crea('p', 'solo-alli', permiso.solo_en_el_ordenador));
  if (permiso.oye_el_porque && !permiso.preguntas?.length) {
    const cuadro = crea('input');
    porque = () => cuadro.value.trim();
    cosas.push(...con_porque(cuadro, () => contesta({ hace: 'niega', permiso: permiso.id, porque: porque() })));
  }
  cosas.push(botones);
  if (permiso.quedan) cosas.push(crea('p', 'quedan', permiso.quedan === 1 ? t('Después, otra más') : t`Después, ${permiso.quedan} más`));
  return { cosas };
}

function con_porque(cuadro, manda) {
  cuadro.type = 'text';
  cuadro.maxLength = 2_000;
  cuadro.placeholder = t('Por qué no, o qué hacer en su lugar');
  cuadro.setAttribute('aria-label', cuadro.placeholder);
  cuadro.enterKeyHint = 'send';
  const caja = crea('div', 'porque', cuadro);
  caja.hidden = true;
  const abre = boton('decir', t('Decirle que no y por qué'), () => {
    caja.hidden = false;
    abre.hidden = true;
    cuadro.focus();
  });
  cuadro.addEventListener('keydown', (tecla) => {
    if (tecla.key !== 'Enter' || tecla.isComposing) return;
    tecla.preventDefault();
    manda();
  });
  return [abre, caja];
}

function pinta_pregunta({ texto, varias, opciones }, nombre) {
  const caja = crea('fieldset', 'pregunta', crea('legend', '', texto));
  const cajas = opciones.map((opcion, n) => {
    const una = crea('input');
    una.type = varias ? 'checkbox' : 'radio';
    una.name = nombre;
    una.value = n;
    caja.append(crea('label', 'opcion', una, crea('span', '', opcion.nombre, opcion.detalle && crea('small', '', opcion.detalle))));
    return una;
  });
  const a_mano = crea('input');
  a_mano.type = 'text';
  a_mano.maxLength = 2_000;
  a_mano.placeholder = opciones.length ? t('Otra cosa') : t('Tu respuesta');
  a_mano.setAttribute('aria-label', a_mano.placeholder);
  caja.append(a_mano);
  // O una de las que da, o lo que se escriba: las dos a la vez no se sabría cuál vale.
  a_mano.addEventListener('input', () => a_mano.value.trim() && cajas.forEach((una) => (una.checked = false)));
  cajas.forEach((una) => una.addEventListener('input', () => (a_mano.value = '')));
  const elegidas = () => cajas.flatMap((una, n) => (una.checked ? [n] : []));
  return {
    caja,
    lista: () => elegidas().length > 0 || a_mano.value.trim() !== '',
    lee: () => ({ opciones: elegidas(), escrito: a_mano.value.trim() }),
  };
}
