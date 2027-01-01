// La página del móvil, en inglés. Lup la manda cuando él también está en inglés.

const TABLA = {
  'Falta el código': 'The code is missing',
  'En Lup, en el ordenador: Ctrl K, «Lup en el móvil». Enfoca con la cámara el código que sale.': 'In Lup, on the computer: Ctrl K, “Lup on your phone”. Point your camera at the code that appears.',
  'Ese código ya no vale': 'That code no longer works',
  'Cada uno vale para un móvil y cinco minutos. Saca otro en Lup, en «Lup en el móvil».': 'Each one works for one phone and five minutes. Get another in Lup, in “Lup on your phone”.',
  'Este móvil ya no puede entrar': 'This phone can no longer connect',
  'Se ha quitado en Lup, o lleva un mes sin usarse. Para volver, enfoca un código nuevo.': 'It was removed in Lup, or hasn’t been used for a month. To get back in, point at a new code.',
  'Lup ha cambiado': 'Lup has changed',
  'Cierra esta página y vuelve a abrirla.': 'Close this page and open it again.',
  'Se ha apagado en el ordenador': 'It was turned off on the computer',
  'Cuando lo enciendas allí otra vez, prueba de nuevo.': 'Once you turn it on there again, try again.',
  'Lo tienes abierto en otra pestaña': 'You have it open in another tab',
  'Sigue allí, o vuelve a entrar aquí.': 'Carry on there, or connect here again.',
  'Demasiados intentos. Lup pide esperar un poco.': 'Too many tries. Lup asks you to wait a little.',
  'Se ha cortado. Volviendo': 'The connection dropped. Coming back',
  Entrando: 'Connecting',
  'Si no entra, mira que el móvil esté en la misma wifi y que Lup siga encendido en el ordenador.': 'If it doesn’t connect, check that your phone is on the same Wi-Fi and that Lup is still on at the computer.',
  'Ese chat ya no está en Lup.': 'That chat is no longer in Lup.',
  'Te esperan': 'Waiting for you',
  Trabajando: 'Working',
  'Han acabado': 'Finished',
  'Tus hilos': 'Your chats',
  'Los demás': 'The others',
  'Aún no hay ningún chat. Empieza uno con el botón de arriba.': 'There are no chats yet. Start one with the button above.',
  Trayéndolo: 'Loading',
  ' · Por uso': ' · Pay-per-use',
  'Te espera · {}': 'Waiting for you · {}',
  'Trayendo lo que ya se habló': 'Loading what was already said',
  'Escribe a {} para empezar.': 'Write to {} to start.',
  'Escribe a {}': 'Write to {}',
  'Ahora no hay conexión con Lup.': 'There’s no connection to Lup right now.',
  'Aún no lo ha leído: {}': 'Hasn’t read it yet: {}',
  Mandando: 'Sending',
  'Sale al volver': 'Goes out when back',
  'No sé si esto llegó: «{}»': 'I don’t know whether this arrived: “{}”',
  Dejarlo: 'Leave it',
  'Mandarlo otra vez': 'Send it again',
  ahora: 'now',
  'hace {} min': '{} min ago',
  'hace {} h': '{} h ago',
  ayer: 'yesterday',
  'hace {} días': '{} days ago',
  'En marcha: ': 'Running: ',
  'Ha fallado: ': 'Failed: ',
  'No se le ha dejado: ': 'Not allowed: ',
  'No hay nada más que ver.': 'There’s nothing else to see.',
  'Lo que cambia': 'What changes',
  '1 imagen': '1 image',
  '{} imágenes': '{} images',
  'Lo ha pensado': 'Thought it through',
  Pensando: 'Thinking',
  'Aquí hizo un resumen': 'It made a summary here',
  'Empieza de nuevo': 'Starts over',
  'Mantén pulsado': 'Press and hold',
  'Púlsalo otra vez para confirmar': 'Press again to confirm',
  Contestar: 'Answer',
  Saltar: 'Skip',
  'Mirando qué cambia': 'Checking what changes',
  'Después, otra más': 'One more after this',
  'Después, {} más': '{} more after this',
  'Por qué no, o qué hacer en su lugar': 'Why not, or what to do instead',
  'Decirle que no y por qué': 'Say no and why',
  'Otra cosa': 'Something else',
  'Tu respuesta': 'Your answer',
  '{} pasos, uno ha fallado': '{} steps, one failed',
  '{} pasos, {} han fallado': '{} steps, {} failed',
  '{} pasos': '{} steps',
  Navegador: 'Browser',
  'Probar otra vez': 'Try again',
  'Si lo abres desde la pantalla de inicio, pega aquí el enlace del código': 'If you open it from the home screen, paste the code’s link here',
  Entrar: 'Connect',
  'Hilo nuevo': 'New chat',
  'Volver a la lista': 'Back to the list',
  'Ver lo de antes': 'See earlier messages',
  'Lo hablado': 'The conversation',
  'Ir al final': 'Go to the end',
  'Te espera': 'Waiting for you',
  'Está en «No pregunta nada»: lo que le pidas, lo hace sin consultarte.': 'It’s set to “Never asks”: whatever you ask for, it does without checking with you.',
  Mensaje: 'Message',
  Parar: 'Stop',
  Mandar: 'Send',
  'Ahora mismo: que deje lo que hace': 'Right now: drop what it’s doing',
  Dónde: 'Where',
  'Con quién': 'Who with',
  'Qué quieres que haga': 'What you want it to do',
  'Las carpetas nuevas y las cuentas se añaden en el ordenador.': 'New folders and accounts are added on the computer.',
  Empezar: 'Start',
};

/** Una frase, tal cual o con huecos: t`hace ${minutos} min`. */
export function t(frase, ...van) {
  if (typeof frase === 'string') return TABLA[frase] ?? frase;
  const entera = frase.join('{}');
  let n = 0;
  return (TABLA[entera] ?? entera).replaceAll('{}', () => van[n++]);
}

/** Lo que ya venía escrito en la página. */
export function pon_la_pagina() {
  document.documentElement.lang = 'en';
  const textos = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (textos.nextNode()) {
    const dicho = textos.currentNode.data.trim();
    if (dicho) textos.currentNode.data = textos.currentNode.data.replace(dicho, () => t(dicho));
  }
  for (const uno of document.querySelectorAll('[aria-label]')) uno.setAttribute('aria-label', t(uno.getAttribute('aria-label')));
}
