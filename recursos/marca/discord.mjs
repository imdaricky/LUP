// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Lo que se ve en Discord: el lobo con la hebra por detrás, en movimiento. node discord.mjs <carpeta> <ffmpeg.exe>
//
// Dos dibujos: «trabaja», con el ojo abierto y dos luces corriendo, y «piensa», a media asta y casi en calma.
// Discord solo mueve las imágenes que están en internet: van en el repositorio público, y `src/discord.rs` da su
// dirección. Allí se ven a unos 80 píxeles, así que todo es grueso y hay poco.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const AQUI = path.dirname(fileURLToPath(import.meta.url));
const [sale, ffmpeg] = process.argv.slice(2);
const LADO = 512, FILA = 10, FOTOS = 100, POR_SEGUNDO = 25;
const AZUL = '#2B66FF', CLARO = '#BBD0FF';
const VUELTA = 2 * Math.PI;
const n = x => +x.toFixed(2);
const cuerpo = fs.readFileSync(path.join(AQUI, 'noche-asomado.svg'), 'utf8').replace(/<\/?svg[^>]*>/g, '');

// Los mismos párpados que `dibuja.mjs`; `abre` va de 0, cerrado, a 1, atento, con la media asta en 0,5.
function ojo(abre, id) {
  const mas = Math.max(0, abre * 2 - 1), cierra = Math.min(1, abre * 2);
  const abajo = [[31.88, 24.87], [34.21, 26.22 + .25 * mas], [36.43, 30.89 + .62 * mas], [41.84, 29.05]];
  const abierto = [[31.88, 24.87], [35.44, 24.99 - 1.85 * mas], [39.63, 25.6 - 2.71 * mas], [42.58, 26.59 - .25 * mas]];
  const arriba = abierto.map(([x, y], ix) => [x, abajo[ix][1] - .5 + (y - abajo[ix][1] + .5) * cierra]);
  const p = puntos => puntos.map(q => q.map(n).join(' '));
  const [a, b] = [p(arriba), p([...abajo].reverse())];
  const hueco = `M${a[0]} C${a.slice(1).join(' ')} L${b[0]} C${b.slice(1).join(' ')} Z`;
  const y = n(26.22 + .25 * mas);
  return `<path d="M32.12 21.55 C35.69 19.33 38.89 21.91 42.45 23.02 L41.35 25.48 C38.64 22.78 35.81 21.42 32.12 21.55 Z" transform="translate(0 ${n(-1.9 * mas)})"/>
<path d="${hueco}" stroke="#000" stroke-width=".5"/><clipPath id="${id}"><path d="${hueco}"/></clipPath>
<g clip-path="url(#${id})"><circle cx="37.9" cy="${y}" r="2.9" fill="${AZUL}"/><circle cx="38.27" cy="${y}" r="1.1"/></g>`;
}

const COMO = {
  trabaja: { ojo: 1, parpadea: [.62], alto: 54, sube: 2, luces: 2, hebras: 5 },
  piensa: { ojo: .5, parpadea: [.3, .36], alto: 20, sube: 1, luces: 1, hebras: 3 },
};

function foto(como, ix, nombre) {
  const t = ix / FOTOS, id = `${nombre}${ix}`;
  // Todo da vueltas enteras, para que no se note dónde empieza.
  const altura = (h, x) => {
    const u = x / LADO, abre = .35 + .65 * Math.sin(Math.PI * u) ** 2;
    const lejos = (h - (como.hebras - 1) / 2) / como.hebras;
    return 352 + como.alto * abre * (Math.sin(VUELTA * (1.15 * u - como.sube * t) + lejos * 2.6) + .35 * Math.sin(VUELTA * (2.1 * u + t) + h * 1.7) + lejos * .9);
  };
  const traza = h => Array.from({ length: 33 }, (_, k) => k * LADO / 32).map((x, k) => `${k ? 'L' : 'M'}${x} ${n(altura(h, x))}`).join(' ');
  const azul = (como.hebras - 1) / 2;
  let hebras = '';
  for (let h = 0; h < como.hebras; h++)
    if (h !== azul) hebras += `<path d="${traza(h)}" stroke="#fff" stroke-opacity="${n(.34 - .07 * Math.abs(h - azul))}" stroke-width="5"/>`;
  const camino = traza(azul);
  hebras += `<path d="${camino}" stroke="${AZUL}" stroke-opacity="${nombre === 'trabaja' ? .95 : .7}" stroke-width="11"/>`;
  for (let luz = 0; luz < como.luces; luz++) {
    const donde = -160 + (LADO + 320) * ((t + luz / como.luces) % 1);
    hebras += `<linearGradient id="${id}l${luz}" gradientUnits="userSpaceOnUse" x1="${n(donde - 130)}" x2="${n(donde + 26)}" y1="0" y2="0"><stop offset="0" stop-color="${CLARO}" stop-opacity="0"/><stop offset=".86" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient><path d="${camino}" stroke="url(#${id}l${luz})" stroke-width="13"/>`;
  }
  // Cierra en dos fotos y abre en cuatro.
  const cierra = Math.max(...como.parpadea.map(cuando => { const va = ix - Math.round(cuando * FOTOS); return va < -2 || va > 4 ? 0 : va <= 0 ? 1 + va / 3 : 1 - va / 5; }));
  return `<svg viewBox="0 0 ${LADO} ${LADO}" width="${LADO}" height="${LADO}"><rect width="100%" height="100%"/><g fill="none" stroke-linecap="round" stroke-linejoin="round">${hebras}</g>
<g transform="translate(52 34) scale(6.45)">${cuerpo}${ojo(como.ojo * (1 - cierra), id)}</g></svg>`;
}

const rincon = fs.mkdtempSync(path.join(os.tmpdir(), 'lup-discord-'));
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
for (const [nombre, como] of Object.entries(COMO)) {
  const [hoja, png, gif] = [path.join(rincon, `${nombre}.html`), path.join(rincon, `${nombre}.png`), path.join(sale, `${nombre}.gif`)];
  fs.writeFileSync(hoja, `<style>*{margin:0}body{display:grid;grid-template-columns:repeat(${FILA},${LADO}px)}svg{display:block}</style>${Array.from({ length: FOTOS }, (_, ix) => foto(como, ix, nombre)).join('')}`);
  execFileSync(EDGE, ['--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', '--force-device-scale-factor=1', `--user-data-dir=${path.join(rincon, 'perfil')}`,
    `--window-size=${LADO * FILA},${LADO * FOTOS / FILA}`, `--screenshot=${png}`, `file:///${hoja.replaceAll('\\', '/')}`], { stdio: 'ignore' });
  execFileSync(ffmpeg, ['-y', '-v', 'error', '-i', png, '-filter_complex',
    `untile=${FILA}x${FOTOS / FILA},setpts=N/${POR_SEGUNDO}/TB,split[a][b];[a]palettegen=max_colors=96:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle`,
    '-r', String(POR_SEGUNDO), '-loop', '0', gif]);
  console.log(`${gif}: ${(fs.statSync(gif).size / 1024).toFixed(0)} KB`);
}
