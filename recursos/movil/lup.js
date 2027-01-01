// La página: qué se está mirando, y lo que se hace con cada cosa que se toca. Lo que hay en cada chat lo sabe Lup; aquí
// solo se copia para enseñarlo.
import { Canal } from './canal.js';
import { crea } from './escrito.js';
import { pon_la_pagina, t } from './idioma.js';
import { bloques, boton, glifo, hace, icono, pinta_bloque, pinta_tarjeta } from './pinta.js';

const el = Object.fromEntries([...document.querySelectorAll('[id]')].map((uno) => [uno.id, uno]));
pon_la_pagina();

const ESTANTE = 'donde-estaba';

const SIN_ENTRAR = {
  sin_codigo: [t('Falta el código'), t('En Lup, en el ordenador: Ctrl K, «Lup en el móvil». Enfoca con la cámara el código que sale.')],
  codigo: [t('Ese código ya no vale'), t('Cada uno vale para un móvil y cinco minutos. Saca otro en Lup, en «Lup en el móvil».')],
  quitado: [t('Este móvil ya no puede entrar'), t('Se ha quitado en Lup, o lleva un mes sin usarse. Para volver, enfoca un código nuevo.')],
  version: [t('Lup ha cambiado'), t('Cierra esta página y vuelve a abrirla.')],
  apagado: [t('Se ha apagado en el ordenador'), t('Cuando lo enciendas allí otra vez, prueba de nuevo.')],
  repetido: [t('Lo tienes abierto en otra pestaña'), t('Sigue allí, o vuelve a entrar aquí.')],
};
const CON_REINTENTO = ['apagado', 'repetido', 'version'];

/** Lo que se sabe. `chat` es el que está delante, con sus piezas tal y como las tiene Lup. */
const hay = { lista: null, chat: null, hilo: null, abiertos: new Set(), detalles: new Map(), borradores: {} };
let pintados = new Map();
let tarjeta = null;

const canal = new Canal({ llega, cambia });

// ---------------------------------------------------------------------------------------------
// Lo que llega

function cambia(como, dicho) {
  if (como === 'fuera') {
    const [titulo, explica] = SIN_ENTRAR[dicho] ?? SIN_ENTRAR.codigo;
    el['entrada-titulo'].textContent = titulo;
    el['entrada-dicho'].textContent = explica;
    el['entrada-otra'].hidden = !CON_REINTENTO.includes(dicho);
    el['entrada-pega'].hidden = CON_REINTENTO.includes(dicho);
    el.corte.hidden = true;
    ensena('entrada');
    return;
  }
  if (como === 'dentro') {
    el.corte.hidden = true;
    el.ordenador.textContent = canal.ordenador;
    ensena(hay.hilo ? 'chat' : el.empieza.hidden ? 'lista' : 'empieza');
    // Todo otra vez y entero: lo que se perdió mientras no había conexión no se sabe.
    if (hay.hilo) canal.dice({ que: 'mira', hilo: hay.hilo, desde: hay.chat?.desde ?? null });
  }
  if (como === 'cortado') {
    el.corte.textContent = dicho === 'espera' ? t('Demasiados intentos. Lup pide esperar un poco.') : t('Se ha cortado. Volviendo');
    // Un parpadeo de la wifi no merece un letrero.
    setTimeout(() => (el.corte.hidden = canal.como !== 'cortado'), dicho ? 0 : 1_200);
    if (!el.entrada.hidden) {
      el['entrada-titulo'].textContent = t('Entrando');
      el['entrada-dicho'].textContent = t('Si no entra, mira que el móvil esté en la misma wifi y que Lup siga encendido en el ordenador.');
    }
  }
  pinta_abajo();
}

function llega(mensaje) {
  switch (mensaje.que) {
    case 'lista':
      hay.lista = mensaje;
      pinta_la_lista();
      break;
    case 'chat':
      if (mensaje.hilo === hay.hilo) cambia_el_chat(mensaje);
      break;
    case 'no_esta':
      if (hay.hilo) {
        dice(t('Ese chat ya no está en Lup.'));
        vuelve_a_la_lista();
      }
      break;
    case 'detalle':
      if (mensaje.hilo !== hay.hilo) break;
      hay.detalles.set(mensaje.pieza, mensaje.partes);
      pinta_el_chat();
      break;
    case 'acuse':
      acusa(mensaje);
      break;
    default:
  }
}

function acusa({ sena, bien, dicho, hilo }) {
  if (tarjeta?.sena === sena && !bien) tarjeta.suelta();
  if (!bien) {
    dice(dicho || 'No se ha podido.');
    const devuelto = mandados.get(sena);
    // Lo escrito vuelve al cuadro: no se pierde porque no haya podido ser.
    if (devuelto?.hace === 'escribe' && devuelto.hilo === hay.hilo && !el.texto.value) pon_en_el_cuadro(devuelto.texto);
    if (devuelto?.hace === 'empieza' && !el.empieza.hidden) el['empieza-ya'].disabled = false;
  } else if (hilo) {
    el['empieza-texto'].value = '';
    // En lugar de la hoja, no encima: al volver se va a la lista.
    if (!el.empieza.hidden) {
      history.replaceState({ hilo, detras: true }, '', '/');
      abre_un_chat(hilo, true);
    }
  }
  mandados.delete(sena);
  pinta_abajo();
}

/** Lo que se ha pedido y aún no se sabe cómo ha acabado. */
const mandados = new Map();

function ordena(orden) {
  const sena = canal.ordena(orden);
  mandados.set(sena, orden);
  return sena;
}

function cambia_el_chat({ entero, desde, cuantas, cabecera, piezas }) {
  const caja = el.hablado;
  const abajo = esta_abajo();
  const antes = caja.scrollHeight - caja.scrollTop;
  const sube = entero && hay.chat && desde < hay.chat.desde;
  if (entero || !hay.chat) {
    if (hay.chat && desde > hay.chat.desde) hay.detalles.clear();
    hay.chat = { desde, piezas: [], cabecera: hay.chat?.cabecera };
  }
  for (const { n, sigue, pieza } of piezas) {
    const i = n - desde;
    if (pieza) hay.chat.piezas[i] = pieza;
    else hay.chat.piezas[i] = { ...hay.chat.piezas[i], texto: hay.chat.piezas[i].texto + sigue };
    if (pieza?.como && hay.detalles.has(n)) pide_detalle(n);
  }
  hay.chat.piezas.length = cuantas;
  if (cabecera) hay.chat.cabecera = cabecera;
  pinta_el_chat();
  if (sube) caja.scrollTop = caja.scrollHeight - antes;
  else if (abajo) al_final();
  pinta_al_final();
}

// ---------------------------------------------------------------------------------------------
// La lista

function pinta_la_lista() {
  const { hilos, carpetas, ias } = hay.lista;
  el.nuevo.hidden = !carpetas.length || !ias.length;
  const en = (...estados) => hilos.filter((hilo) => estados.includes(hilo.estado));
  const grupos = [
    [t('Te esperan'), en('espera')],
    [t('Trabajando'), en('trabaja')],
    [t('Han acabado'), en('lista', 'fallo')],
    [hilos.every(({ estado }) => ['quieta', 'duerme'].includes(estado)) ? t('Tus hilos') : t('Los demás'), en('quieta', 'duerme')],
  ].filter(([, suyos]) => suyos.length);
  const foco = document.activeElement?.dataset?.hilo;
  el.hilos.replaceChildren(
    ...grupos.flatMap(([nombre, suyos]) => [crea('h2', '', nombre), ...suyos.map(pinta_un_hilo)]),
    ...(hilos.length ? [] : [crea('p', 'vacio', t('Aún no hay ningún chat. Empieza uno con el botón de arriba.'))]),
  );
  if (foco) el.hilos.querySelector(`[data-hilo="${CSS.escape(foco)}"]`)?.focus({ preventScroll: true });
}

function pinta_un_hilo({ id, titulo, ia, carpeta, estado, dicho, cuando }) {
  const fila = boton(`hilo ${estado}`, '', () => abre_un_chat(id));
  fila.dataset.hilo = id;
  const como = ['quieta', 'duerme'].includes(estado) ? hace(cuando) : dicho;
  fila.append(glifo(estado), crea('span', 'que', crea('b', '', titulo), crea('span', '', `${ia} · ${carpeta}`)), crea('span', 'como', como));
  return fila;
}

// ---------------------------------------------------------------------------------------------
// Un chat

function abre_un_chat(hilo, sin_apuntar) {
  guarda_el_borrador();
  Object.assign(hay, { hilo, chat: null, abiertos: new Set(), detalles: new Map() });
  tarjeta = null;
  pintados = new Map();
  el.piezas.replaceChildren();
  el.tarjeta.hidden = true;
  el.tarjeta.replaceChildren();
  if (!sin_apuntar) history.pushState({ hilo, detras: true }, '', '/');
  const suyo = hay.lista?.hilos.find((uno) => uno.id === hilo);
  el['chat-titulo'].textContent = suyo?.titulo ?? '';
  el['chat-dicho'].textContent = suyo ? `${suyo.ia} · ${suyo.carpeta}` : '';
  ensena('chat');
  pon_en_el_cuadro(hay.borradores[hilo] ?? '');
  canal.dice({ que: 'mira', hilo, desde: null });
  pinta_el_chat();
  pinta_abajo();
}

function pinta_el_chat() {
  const { chat } = hay;
  el.mas.hidden = !chat?.desde;
  if (!chat) {
    el.piezas.replaceChildren(crea('p', 'aviso', t('Trayéndolo')));
    return;
  }
  const { titulo, ia, carpeta, dicho, estado, cargando, por_uso } = chat.cabecera;
  el['chat-titulo'].textContent = titulo;
  el['chat-dicho'].replaceChildren(`${ia} · ${carpeta}${por_uso ? t(' · Por uso') : ''}`, ...(dicho ? [' · ', estado === 'espera' ? crea('b', '', dicho) : dicho] : []));
  document.title = estado === 'espera' ? t`Te espera · ${titulo}` : titulo;

  // Cada bloque se queda como está mientras no cambien sus piezas: si no, se perdería lo que se esté seleccionando.
  const nuevos = new Map();
  const cajas = bloques(chat.piezas, chat.desde).map((bloque) => {
    const suyas = bloque.pasos ? bloque.pasos.map(({ una }) => una) : [bloque.una];
    const suyos = [`junto-${bloque.n}`, ...(bloque.pasos ?? []).map(({ n }) => n)];
    const como = suyos.map((n) => (hay.abiertos.has(n) ? (hay.detalles.get(n) ?? 'sin') : null));
    const antes = pintados.get(bloque.n);
    const igual = antes && antes.suyas.length === suyas.length && suyas.every((una, i) => una === antes.suyas[i]) && como.every((una, i) => una === antes.como[i]);
    const caja = igual ? antes.caja : pinta_bloque(bloque, { abiertos: hay.abiertos, detalles: hay.detalles, al_abrir });
    nuevos.set(bloque.n, { suyas, como, caja });
    return caja;
  });
  pintados = nuevos;
  if (!cajas.length) cajas.push(crea('p', 'aviso', cargando ? t('Trayendo lo que ya se habló') : t`Escribe a ${ia} para empezar.`));
  coloca(el.piezas, cajas);
  pinta_abajo();
}

/** Deja esas cajas y en ese orden, sin tocar las que ya están en su sitio. */
function coloca(donde, cajas) {
  const quedan = new Set(cajas);
  for (const una of [...donde.children]) if (!quedan.has(una)) una.remove();
  cajas.forEach((una, i) => {
    if (donde.children[i] !== una) donde.insertBefore(una, donde.children[i] ?? null);
  });
}

function al_abrir(n) {
  if (hay.abiertos.delete(n)) return pinta_el_chat();
  hay.abiertos.add(n);
  if (typeof n === 'number') pide_detalle(n);
  pinta_el_chat();
}

const pide_detalle = (pieza) => canal.dice({ que: 'detalle', hilo: hay.hilo, pieza });

const esta_abajo = () => el.hablado.scrollHeight - el.hablado.scrollTop - el.hablado.clientHeight < 60;
const al_final = () => (el.hablado.scrollTop = el.hablado.scrollHeight);
const pinta_al_final = () => (el['al-final'].hidden = esta_abajo() || !hay.chat);

// ---------------------------------------------------------------------------------------------
// Lo de abajo: lo que te espera, lo que va de camino y el cuadro

function pinta_abajo() {
  const cabecera = hay.chat?.cabecera;
  const dentro = canal.como === 'dentro';
  const escrito = el.texto.value.trim() !== '';
  pinta_la_tarjeta(cabecera?.permiso, dentro);
  pinta_la_cola(cabecera, dentro);
  el['no-pregunta'].hidden = !cabecera?.no_pregunta || Boolean(cabecera.no_se_puede);
  el['no-se-puede'].hidden = !cabecera?.no_se_puede;
  el['no-se-puede'].textContent = cabecera?.no_se_puede ?? '';
  el.escribe.hidden = Boolean(cabecera?.no_se_puede);
  el.texto.placeholder = cabecera ? t`Escribe a ${cabecera.ia}` : '';
  el.manda.disabled = !escrito || !cabecera;
  el.para.hidden = !cabecera?.trabaja;
  el.para.disabled = !dentro;
  el.ya.hidden = !cabecera?.trabaja || !escrito || !dentro || Boolean(cabecera.permiso);
}

function pinta_la_tarjeta(permiso, dentro) {
  const cual = permiso ? JSON.stringify(permiso) : null;
  if (tarjeta?.cual !== cual) {
    const seguia = tarjeta?.id === permiso?.id;
    tarjeta = null;
    el.tarjeta.hidden = !permiso;
    if (permiso) {
      const hilo = hay.hilo;
      const { cosas } = pinta_tarjeta(permiso, (orden) => {
        if (canal.como !== 'dentro') {
          dice(t('Ahora no hay conexión con Lup.'));
          return false;
        }
        tarjeta.sena = ordena({ ...orden, hilo });
        return true;
      });
      const id = permiso.id;
      tarjeta = { cual, id, suelta: () => { tarjeta = null; pinta_abajo(); } };
      el.tarjeta.replaceChildren(...cosas);
      if (!seguia) {
        // Cada una entra como nueva: que se note que ya no es la de antes.
        el.tarjeta.style.animation = 'none';
        el.tarjeta.getBoundingClientRect();
        el.tarjeta.style.animation = '';
      }
    } else el.tarjeta.replaceChildren();
    if (esta_abajo()) requestAnimationFrame(al_final);
  }
  el.tarjeta.inert = !dentro;
}

function pinta_la_cola(cabecera, dentro) {
  const filas = (cabecera?.cola ?? []).map((texto) => crea('p', '', t`Aún no lo ha leído: ${texto}`));
  for (const [sena, { orden, duda }] of canal.van) {
    if (orden.hace !== 'escribe' || orden.hilo !== hay.hilo) continue;
    if (!duda) {
      filas.push(crea('p', '', `${dentro ? t('Mandando') : t('Sale al volver')}: ${orden.texto}`));
      continue;
    }
    filas.push(crea('div', 'duda', t`No sé si esto llegó: «${orden.texto.slice(0, 120)}»`, crea('div', '',
      boton('hueco', t('Dejarlo'), () => { canal.olvida(sena); pinta_abajo(); }),
      boton('lleno', t('Mandarlo otra vez'), () => { canal.otra_vez(sena); pinta_abajo(); }))));
  }
  el.cola.replaceChildren(...filas);
}

function manda(ya) {
  const texto = el.texto.value.trim();
  if (!texto || !hay.chat) return;
  ordena({ hace: 'escribe', hilo: hay.hilo, texto, ya });
  pon_en_el_cuadro('');
  delete hay.borradores[hay.hilo];
  pinta_abajo();
  requestAnimationFrame(al_final);
}

function pon_en_el_cuadro(texto) {
  el.texto.value = texto;
  mide_el_cuadro();
}

function mide_el_cuadro() {
  el.texto.style.height = 'auto';
  el.texto.style.height = `${el.texto.scrollHeight + 2}px`;
}

const guarda_el_borrador = () => hay.hilo && (hay.borradores[hay.hilo] = el.texto.value);

// ---------------------------------------------------------------------------------------------
// Un hilo nuevo

function abre_el_nuevo() {
  history.pushState({ detras: true }, '', '/');
  const elige = (caja, nombre, cosas) => {
    const filas = cosas.map(({ id, nombre: suyo }, n) => {
      const una = crea('input');
      Object.assign(una, { type: 'radio', name: nombre, value: id, checked: n === 0 });
      return crea('label', 'opcion', una, crea('span', '', suyo));
    });
    caja.replaceChildren(caja.querySelector('legend'), ...filas);
  };
  elige(el.carpetas, 'carpeta', hay.lista.carpetas);
  elige(el.ias, 'ia', hay.lista.ias);
  ensena('empieza');
  mira_el_nuevo();
}

const mira_el_nuevo = () => (el['empieza-ya'].disabled = !el['empieza-texto'].value.trim());

// ---------------------------------------------------------------------------------------------
// Ir de un sitio a otro

function ensena(cual) {
  for (const sala of ['entrada', 'lista', 'chat', 'empieza']) el[sala].hidden = sala !== cual;
  if (cual !== 'chat') document.title = 'Lup';
}

function a_la_lista() {
  guarda_el_borrador();
  hay.hilo = null;
  hay.chat = null;
  canal.dice({ que: 'mira', hilo: null });
  if (canal.como !== 'fuera') ensena('lista');
}

function vuelve_a_la_lista() {
  // Si se ha recargado la página dentro de un chat, detrás no hay nada.
  if (history.state?.detras) history.back();
  else {
    history.replaceState(null, '', '/');
    a_la_lista();
  }
}

let letrero;
function dice(texto) {
  el.dice.textContent = texto;
  el.dice.hidden = false;
  clearTimeout(letrero);
  letrero = setTimeout(() => (el.dice.hidden = true), 5_000);
}

// ---------------------------------------------------------------------------------------------
// Lo que se toca

el.nuevo.append(icono('mas'));
el.atras.append(icono('atras'));
el['empieza-atras'].append(icono('atras'));
el.manda.append(icono('manda'));
el.para.append(icono('para'));

el.nuevo.addEventListener('click', abre_el_nuevo);
el.atras.addEventListener('click', vuelve_a_la_lista);
el['empieza-atras'].addEventListener('click', vuelve_a_la_lista);
el['al-final'].addEventListener('click', al_final);
el.hablado.addEventListener('scroll', pinta_al_final, { passive: true });
el.mas.addEventListener('click', () => canal.dice({ que: 'mira', hilo: hay.hilo, desde: Math.max(0, hay.chat.desde - 60) }));
el.texto.addEventListener('input', () => {
  mide_el_cuadro();
  pinta_abajo();
});
el.escribe.addEventListener('submit', (envio) => {
  envio.preventDefault();
  manda(false);
});
el.texto.addEventListener('keydown', (tecla) => {
  // Con un teclado de verdad, como en el ordenador. En el del móvil, Intro es otra línea.
  if (tecla.key !== 'Enter' || tecla.isComposing || tecla.shiftKey || !matchMedia('(pointer: fine)').matches) return;
  tecla.preventDefault();
  manda(tecla.ctrlKey && Boolean(hay.chat?.cabecera.trabaja));
});
// Sin esto, al tocar el botón se iría el teclado del móvil y todo daría un salto.
for (const uno of [el.manda, el.ya]) uno.addEventListener('pointerdown', (toque) => toque.preventDefault());
el.ya.addEventListener('click', () => manda(true));
el.para.addEventListener('click', () => {
  ordena({ hace: 'para', hilo: hay.hilo });
  el.para.disabled = true;
});
el['empieza-texto'].addEventListener('input', mira_el_nuevo);
el['empieza-con'].addEventListener('submit', (envio) => {
  envio.preventDefault();
  const con = new FormData(el['empieza-con']);
  const texto = el['empieza-texto'].value.trim();
  if (canal.como !== 'dentro') return dice(t('Ahora no hay conexión con Lup.'));
  if (!texto) return;
  el['empieza-ya'].disabled = true;
  ordena({ hace: 'empieza', carpeta: con.get('carpeta'), ia: con.get('ia'), texto });
});
el['entrada-otra'].addEventListener('click', () => {
  el['entrada-titulo'].textContent = t('Entrando');
  el['entrada-dicho'].textContent = '';
  canal.conecta();
});
el['entrada-pega'].addEventListener('submit', (envio) => {
  envio.preventDefault();
  const pegado = el['entrada-enlace'].value.trim();
  const codigo = pegado.includes('#') ? pegado.split('#').pop() : pegado;
  el['entrada-enlace'].value = '';
  canal.empieza(codigo);
});

addEventListener('popstate', ({ state }) => {
  if (state?.hilo) abre_un_chat(state.hilo, true);
  else a_la_lista();
});
addEventListener('pagehide', () => {
  guarda_el_borrador();
  sessionStorage.setItem(ESTANTE, JSON.stringify({ hilo: hay.hilo, borradores: hay.borradores }));
});
// En una lista quieta, «hace 5 min» también envejece.
setInterval(() => !el.lista.hidden && hay.lista && pinta_la_lista(), 60_000);

// El teclado de iOS tapa la página en vez de encogerla: se le dice lo que queda a la vista.
const ojo = window.visualViewport;
const mide = () => {
  const abajo = esta_abajo();
  document.documentElement.style.setProperty('--alto', `${ojo.height}px`);
  scrollTo(0, 0);
  if (abajo) al_final();
};
ojo?.addEventListener('resize', mide);
ojo?.addEventListener('scroll', () => scrollTo(0, 0));

// ---------------------------------------------------------------------------------------------
// Empieza

// El secreto se quita de la dirección en cuanto se lee: que no se quede en el historial.
const codigo = location.hash.slice(1);
const estaba = (() => {
  try {
    return JSON.parse(sessionStorage.getItem(ESTANTE)) ?? {};
  } catch {
    return {};
  }
})();
hay.borradores = estaba.borradores ?? {};
history.replaceState(null, '', '/');
if (estaba.hilo && !codigo) abre_un_chat(estaba.hilo, true);
if (!estaba.hilo || codigo) ensena('entrada');
canal.empieza(codigo);
