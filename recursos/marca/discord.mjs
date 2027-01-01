// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Lo que se ve en Discord: el lobo asomado por detrás de la cresta de una duna, de noche y en movimiento.
// node discord.mjs <carpeta> <ffmpeg.exe>
//
// Dos dibujos: «trabaja», con la duna avanzando y dos luces corriendo por ella, y «piensa», casi en calma.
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
const LUNA = '#B4C0FF';
const VUELTA = 2 * Math.PI;
const n = x => +x.toFixed(2);
// El último trazo es el ojo: se pinta aparte, que parpadea.
const trazos = fs.readFileSync(path.join(AQUI, 'de-frente.svg'), 'utf8').match(/<path [^>]*\/>/g);
const [cuerpo, ojo] = [trazos.slice(0, -1).join(''), trazos.at(-1).replace('#2B66FF', LUNA)];

const COMO = {
  trabaja: { parpadea: [.62], alto: 34, baja: 352, sube: 2, luces: 2 },
  piensa: { parpadea: [.3, .36], alto: 12, baja: 368, sube: 1, luces: 1 },
};

function foto(como, ix, nombre) {
  const t = ix / FOTOS, id = `${nombre}${ix}`;
  // Todo da vueltas enteras, para que no se note dónde empieza.
  const altura = x => {
    const u = x / LADO;
    return como.baja - como.alto * (Math.max(0, Math.sin(VUELTA * (1.2 * u - como.sube * t))) ** 1.6 + .5 * Math.sin(VUELTA * (.7 * u + t)) ** 2);
  };
  const cresta = Array.from({ length: 65 }, (_, k) => k * LADO / 64).map((x, k) => `${k ? 'L' : 'M'}${x} ${n(altura(x))}`).join(' ');
  let luces = '';
  for (let luz = 0; luz < como.luces; luz++) {
    const donde = -160 + (LADO + 320) * ((t + luz / como.luces) % 1);
    luces += `<linearGradient id="${id}l${luz}" gradientUnits="userSpaceOnUse" x1="${n(donde - 150)}" x2="${n(donde + 30)}" y1="0" y2="0"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset=".86" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient><path d="${cresta}" fill="none" stroke="url(#${id}l${luz})" stroke-width="12" stroke-linecap="round"/>`;
  }
  // Cierra en dos fotos y abre en cuatro. El párpado de abajo sube hasta la ceja, que va torcida.
  const cierra = Math.max(...como.parpadea.map(cuando => { const va = ix - Math.round(cuando * FOTOS); return va < -2 || va > 4 ? 0 : va <= 0 ? 1 + va / 3 : 1 - va / 5; }));
  const parpado = `translate(99 133.75) rotate(21.1) scale(1 ${n(1 - cierra)}) rotate(-21.1) translate(-99 -133.75)`;
  return `<svg viewBox="0 0 ${LADO} ${LADO}" width="${LADO}" height="${LADO}"><defs>
<linearGradient id="${id}c" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#060A18"/><stop offset=".8" stop-color="#1C2C5A"/></linearGradient>
<linearGradient id="${id}a" x1="0" y1="0" x2=".7" y2="1"><stop offset="0" stop-color="#8992C0"/><stop offset=".8" stop-color="#131A34"/></linearGradient></defs>
<rect width="100%" height="100%" fill="url(#${id}c)"/>
<g transform="translate(6 24) scale(1.96)">${cuerpo}<g transform="${parpado}">${ojo}</g></g>
<path d="${cresta} V${LADO} H0 Z" fill="url(#${id}a)"/><path d="${cresta}" fill="none" stroke="${LUNA}" stroke-width="7" stroke-linejoin="round"/>${luces}</svg>`;
}

const rincon = fs.mkdtempSync(path.join(os.tmpdir(), 'lup-discord-'));
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
for (const [nombre, como] of Object.entries(COMO)) {
  const [hoja, png, gif] = [path.join(rincon, `${nombre}.html`), path.join(rincon, `${nombre}.png`), path.join(sale, `${nombre}.gif`)];
  fs.writeFileSync(hoja, `<style>*{margin:0}body{display:grid;grid-template-columns:repeat(${FILA},${LADO}px)}svg{display:block}</style>${Array.from({ length: FOTOS }, (_, ix) => foto(como, ix, nombre)).join('')}`);
  execFileSync(EDGE, ['--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', '--force-device-scale-factor=1', `--user-data-dir=${path.join(rincon, 'perfil')}`,
    `--window-size=${LADO * FILA},${LADO * FOTOS / FILA}`, `--screenshot=${png}`, `file:///${hoja.replaceAll('\\', '/')}`], { stdio: 'ignore' });
  execFileSync(ffmpeg, ['-y', '-v', 'error', '-i', png, '-filter_complex',
    `untile=${FILA}x${FOTOS / FILA},scale=320:-1:flags=lanczos,setpts=N/${POR_SEGUNDO}/TB,split[a][b];[a]palettegen=max_colors=96:stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle`,
    '-r', String(POR_SEGUNDO), '-loop', '0', gif]);
  console.log(`${gif}: ${(fs.statSync(gif).size / 1024).toFixed(0)} KB`);
}
