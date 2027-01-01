// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Lo que se ve en Discord: el lobo del logo, entero, con su duna de noche detrás y en movimiento.
// node discord.mjs <carpeta> <ffmpeg.exe>
//
// Dos dibujos por edición: «trabaja», con viento, y «piensa», casi en calma. Discord solo mueve las imágenes que están
// en internet: van en el repositorio público, y `src/discord.rs` da su dirección. Discord se guarda cada una por su
// dirección: si cambia el dibujo, tiene que cambiar el nombre, o se sigue viendo el de antes.
// Allí se ven a unos 80 píxeles, así que todo es grueso y hay poco.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const AQUI = path.dirname(fileURLToPath(import.meta.url));
const [sale, ffmpeg] = process.argv.slice(2);
const LADO = 512, FILA = 10, FOTOS = 100, POR_SEGUNDO = 25;
const VUELTA = 2 * Math.PI;
const n = x => +x.toFixed(2);
// El último trazo es el ojo: se pinta aparte, que parpadea.
const trazos = fs.readFileSync(path.join(AQUI, 'de-frente.svg'), 'utf8').match(/<path [^>]*\/>/g);
const cuerpo = trazos.slice(0, -1).join('');

const EDICIONES = {
  lup: { cielo: ['#060A18', '#1C2C5A'], luz: '#8992C0', sombra: '#131A34', filo: '#B4C0FF' },
  mrlup: { cielo: ['#090504', '#41210F'], luz: '#C88658', sombra: '#1B0F0A', filo: '#FF9A55' },
};
const COMO = {
  trabaja: { parpadea: [.62], vaiven: 15, granos: 26 },
  piensa: { parpadea: [.3, .36], vaiven: 5, granos: 7 },
};
// Siempre las mismas estrellas y los mismos granos: un azar con memoria.
const azar = semilla => () => (semilla = (semilla * 16807) % 2147483647) / 2147483647;

function foto(como, color, ix, nombre) {
  const t = ix / FOTOS, id = `${nombre}${ix}`, suerte = azar(77);
  // Todo da vueltas enteras, para que no se note dónde empieza.
  const mece = como.vaiven * Math.sin(VUELTA * t);
  const cima = [290 + mece, 286 - mece * .3];
  const lomo = `C${n(110 + mece * .4)} 352 ${n(190 + mece)} 296 ${n(cima[0] - 18)} ${n(cima[1])}`;
  const cresta = `M0 376${lomo}C${n(cima[0] + 90)} ${n(cima[1] - 12)} 440 328 512 368`;
  let estrellas = '', granos = '';
  for (let k = 0; k < 11; k++) {
    const [x, y, late] = [suerte() * LADO, suerte() * 190, suerte()];
    estrellas += `<circle cx="${n(x)}" cy="${n(y)}" r="${n(2 + late * 2)}" fill="#fff" opacity="${n(.35 + .35 * Math.sin(VUELTA * (t + late)))}"/>`;
  }
  for (let k = 0; k < como.granos; k++) {
    const [nace, alto, corre, largo] = [suerte(), suerte(), 1 + Math.floor(suerte() * 2), 26 + suerte() * 54];
    const x = -90 + (LADO + 180) * ((nace + corre * t) % 1), y = 300 + alto * 190 + 10 * Math.sin(VUELTA * (t + nace));
    granos += `<path d="M${n(x)} ${n(y)}l${n(largo)} ${n(-largo * .12)}" stroke="${color.filo}" stroke-width="${n(2.5 + suerte() * 2)}" stroke-linecap="round" opacity="${n(.25 + suerte() * .45)}"/>`;
  }
  // Cierra en dos fotos y abre en cuatro. El párpado de abajo sube hasta la ceja, que va torcida.
  const cierra = Math.max(...como.parpadea.map(cuando => { const va = ix - Math.round(cuando * FOTOS); return va < -2 || va > 4 ? 0 : va <= 0 ? 1 + va / 3 : 1 - va / 5; }));
  const parpado = `translate(99 133.75) rotate(21.1) scale(1 ${n(1 - cierra)}) rotate(-21.1) translate(-99 -133.75)`;
  const ojo = trazos.at(-1).replace('#2B66FF', color.filo);
  return `<svg viewBox="0 0 ${LADO} ${LADO}" width="${LADO}" height="${LADO}"><defs>
<linearGradient id="${id}c" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${color.cielo[0]}"/><stop offset=".8" stop-color="${color.cielo[1]}"/></linearGradient>
<linearGradient id="${id}a" x1="0" y1="0" x2=".55" y2="1"><stop offset="0" stop-color="${color.luz}"/><stop offset=".75" stop-color="${color.sombra}"/></linearGradient></defs>
<rect width="100%" height="100%" fill="url(#${id}c)"/>${estrellas}
<path d="${cresta}V${LADO}H0Z" fill="${color.sombra}"/>
<path d="M0 376${lomo}C${n(216 + mece)} 336 ${n(192 + mece * .5)} 400 80 512H0Z" fill="url(#${id}a)"/>${granos}
<g transform="translate(-8 -5) scale(2.07)">${cuerpo}<g transform="${parpado}">${ojo}</g></g></svg>`;
}

const rincon = fs.mkdtempSync(path.join(os.tmpdir(), 'lup-discord-'));
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
for (const [edicion, color] of Object.entries(EDICIONES)) for (const [que, como] of Object.entries(COMO)) {
  const nombre = `${edicion}-${que}`;
  const [hoja, png, gif] = [path.join(rincon, `${nombre}.html`), path.join(rincon, `${nombre}.png`), path.join(sale, `${nombre}.gif`)];
  fs.writeFileSync(hoja, `<style>*{margin:0}body{display:grid;grid-template-columns:repeat(${FILA},${LADO}px)}svg{display:block}</style>${Array.from({ length: FOTOS }, (_, ix) => foto(como, color, ix, nombre)).join('')}`);
  execFileSync(EDGE, ['--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', '--force-device-scale-factor=1', `--user-data-dir=${path.join(rincon, 'perfil')}`,
    `--window-size=${LADO * FILA},${LADO * FOTOS / FILA}`, `--screenshot=${png}`, `file:///${hoja.replaceAll('\\', '/')}`], { stdio: 'ignore' });
  execFileSync(ffmpeg, ['-y', '-v', 'error', '-i', png, '-filter_complex',
    `untile=${FILA}x${FOTOS / FILA},scale=320:-1:flags=lanczos,setpts=N/${POR_SEGUNDO}/TB,split[a][b];[a]palettegen=max_colors=96:stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle`,
    '-r', String(POR_SEGUNDO), '-loop', '0', gif]);
  console.log(`${nombre}.gif: ${(fs.statSync(gif).size / 1024).toFixed(0)} KB`);
}
