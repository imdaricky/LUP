// La página está escrita en español: aquí no hay nada que cambiar. En inglés se manda `idioma-en.js` en su lugar.

/** Una frase, tal cual o con huecos: t`hace ${minutos} min`. */
export const t = (frase, ...van) => (typeof frase === 'string' ? frase : frase.slice(1).reduce((dicho, trozo, n) => dicho + van[n] + trozo, frase[0]));

export const pon_la_pagina = () => {};
