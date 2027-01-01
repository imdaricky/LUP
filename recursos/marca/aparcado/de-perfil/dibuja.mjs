// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Dibuja el lobo de Lup y hace el icono: node dibuja.mjs [hoja.html]
//
// De perfil y saliendo de lo negro: solo se dibujan las orejas, el ojo, la nariz, el morro y la
// melena. La frente es el propio fondo, y la cabeza la completa quien mira. Sobre blanco es el
// mismo dibujo, en negro.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const CARPETA = path.dirname(fileURLToPath(import.meta.url));
const AZUL = '#2B66FF', BLANCO = '#fff', NEGRO = '#000';
const n = x => +x.toFixed(2);

// El párpado cae hacia la nariz: un disco cortado por arriba.
const ojo = (cx, cy, r, h, gira) => {
  const w = Math.sqrt(r * r - h * h);
  return `<path transform="translate(${cx} ${cy}) rotate(${gira})" d="M${n(-w)} ${-h} L${n(w)} ${-h} A${r} ${r} 0 1 1 ${n(-w)} ${-h} Z" fill="${AZUL}"/>`;
};
// Abierto del todo: un disco con la pupila hacia la nariz.
const abierto = (cx, cy, r, px, p) =>
  `<path fill-rule="evenodd" d="M${n(cx - r)} ${cy}a${r} ${r} 0 1 1 ${n(2 * r)} 0a${r} ${r} 0 1 1${n(-2 * r)} 0Z M${n(px - p)} ${cy}a${p} ${p} 0 1 0 ${n(2 * p)} 0a${p} ${p} 0 1 0${n(-2 * p)} 0Z" fill="${AZUL}"/>`;
const TRANQUILO = ojo(38.2, 28.3, 5.2, .6, 17);
const ATENTO = abierto(38.3, 27.4, 5.1, 40, 2.4);
const CARA = [
  // Orejas: la de delante y la de detrás.
  'M13 21.4 C13.8 14.2 16.3 8.2 20.6 2.6 C25.4 6.4 28.4 11 29.2 17 C23.4 16.8 18 18 13 21.4 Z',
  'M31.6 15.2 C31.6 11 32.5 7.2 34.5 3.8 C38 8 39.9 13 39.9 18.8 C37.4 16.9 34.8 15.6 31.6 15.2 Z',
  // Nariz.
  'M53.9 27.8 C58.7 27.1 62.4 29 62.2 32.2 C62 34.6 60.2 35.9 57.6 35.9 C57.3 32.8 56.3 30 53.9 27.8 Z',
  // Labio, mejilla y melena al viento. La mandíbula se queda algo más corta.
  'M58.4 38.3 C56 36.3 52 35 47.6 34.7 C44.6 34.5 42 34.9 39.5 35.2 C34.2 35.7 30.2 32.9 28.2 28.2 C20.2 25.9 10.4 25.7 1.4 28.8 C6.8 30.1 11.6 31.8 15.4 34 C11.8 37.4 6.8 40.4 1.2 42.6 C7 42.5 12.8 43 18 44.2 C15.6 48 11.8 51.7 7.2 54.9 C13.2 53.4 19.4 52.7 24.8 52.9 C24 56.3 22.2 59.6 19.4 62.6 C25 60.9 30.8 60.7 36.4 61.7 C36.6 56.9 38.2 52.9 41.2 50.2 C44.5 47.6 48 46.8 50.8 45.8 C52.8 45 53.9 43.6 54.1 41.8 L57.6 41.4 C58.8 40.5 59.1 39.2 58.4 38.3 Z',
];
const BOCA = 'M61 40.6 C55 42.2 47.2 42.2 42.1 42.9 C38.8 43.4 36.9 42.2 36.1 39.8';
// Hasta 32 px: los huecos más anchos, dos mechones y sin boca.
const PEQUENA = [
  'M10 21.6 C11 13.6 14 7 19.4 .8 C25 5.6 28 11 28.6 18 C21.8 17.4 15.6 18.6 10 21.6 Z',
  'M32.4 15.8 C32.4 10.6 33.6 6 36.2 2 C40.2 7.2 42.4 13 42.4 20 C39.6 17.6 36.4 16.2 32.4 15.8 Z',
  'M53.6 25.4 C59.6 24.6 63.6 27.2 63.4 31.2 C63.2 34.4 60.8 36.2 57 36.2 C56.8 32 56 28.4 53.6 25.4 Z',
  'M59.4 40.4 C55 38.4 50.6 37.8 45 37.8 C36 38.4 29.8 35.6 27 28.4 C18.6 26.4 9.6 26.6 .8 29.8 C6.6 31.6 11.4 34 15 37 C11.4 41.6 6.8 45.8 1.6 49.4 C7.8 48.6 14 48.6 20 49.8 C19.4 54.6 17.6 59 14.6 63 C22.4 61 30.4 60.8 38.4 62.4 C38.6 57.6 40.2 54.4 43.6 52.4 C48.6 50.8 52.6 50.2 55.6 48.6 C58.4 47 59.8 44 59.4 40.4 Z',
];
const TRANQUILO_PEQUENO = ojo(39.6, 28, 6.4, 1.2, 17);
const ATENTO_PEQUENO = abierto(39.4, 27, 6.1, 41.1, 2.6);

const formas = (trazos, tinta) => trazos.map(d => `<path d="${d}" fill="${tinta}"/>`);
// La boca es una raya del color del fondo: si el fondo cambia, cambia ella.
const grande = (mirada, tinta, fondo) =>
  [...formas(CARA, tinta), `<path d="${BOCA}" fill="none" stroke="${fondo}" stroke-width="1.8" stroke-linecap="round"/>`, mirada];
const chico = (mirada, tinta) => [...formas(PEQUENA, tinta), mirada];

const svg = dentro => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" role="img" aria-label="Lup">\n${dentro.map(d => `  ${d}\n`).join('')}</svg>\n`;
const ficha = (dentro, escala, cx, cy) => svg([
  '<rect width="64" height="64" rx="14.8"/>',
  `<g transform="translate(${n(32 - escala * cx)} ${n(32 - escala * cy)}) scale(${escala})">`,
  ...dentro.map(d => `  ${d}`),
  '</g>',
]);
const salen = {
  'lup': ficha(grande(TRANQUILO, BLANCO, NEGRO), .8, 32, 32.6),
  'lup-pequeno': ficha(chico(TRANQUILO_PEQUENO, BLANCO), .84, 32, 32),
  'noche': svg(grande(TRANQUILO, BLANCO, NEGRO)),
  'noche-atento': svg(grande(ATENTO, BLANCO, NEGRO)),
  'noche-pequeno': svg(chico(TRANQUILO_PEQUENO, BLANCO)),
  'noche-pequeno-atento': svg(chico(ATENTO_PEQUENO, BLANCO)),
  'dia': svg(grande(TRANQUILO, NEGRO, BLANCO)),
  'dia-atento': svg(grande(ATENTO, NEGRO, BLANCO)),
  'dia-pequeno': svg(chico(TRANQUILO_PEQUENO, NEGRO)),
  'dia-pequeno-atento': svg(chico(ATENTO_PEQUENO, NEGRO)),
};
for (const [nombre, dibujo] of Object.entries(salen)) fs.writeFileSync(path.join(CARPETA, `${nombre}.svg`), dibujo);

// El icono de Windows: Edge pinta cada tamaño y aquí se juntan.
const TAMANOS = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const de = lado => salen[lado <= 32 ? 'lup-pequeno' : 'lup'].replace('<svg ', `<svg width="${lado}" height="${lado}" `);
const rincon = fs.mkdtempSync(path.join(os.tmpdir(), 'lup-icono-'));
const pagina = path.join(rincon, 'icono.html');
fs.writeFileSync(pagina, `<pre id="sale"></pre><script>
const svgs=${JSON.stringify(TAMANOS.map(de))}, sale=document.getElementById('sale'); let faltan=svgs.length; const png=[];
svgs.forEach((s,ix)=>{const i=new Image(); i.onload=()=>{const l=document.createElement('canvas'); l.width=i.width; l.height=i.height;
l.getContext('2d').drawImage(i,0,0); png[ix]=l.toDataURL('image/png').split(',')[1]; if(!--faltan) sale.textContent='['+png.map(p=>'"'+p+'"')+']';};
i.src='data:image/svg+xml;utf8,'+encodeURIComponent(s);});</script>`);
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const dicho = execFileSync(EDGE, ['--headless=new', '--disable-gpu', '--no-first-run', `--user-data-dir=${path.join(rincon, 'perfil')}`,
  '--virtual-time-budget=5000', '--dump-dom', `file:///${pagina.replaceAll('\\', '/')}`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], maxBuffer: 1 << 26 });
const pngs = JSON.parse(dicho.match(/<pre id="sale">(\[.*?\])<\/pre>/s)[1].replaceAll('&quot;', '"')).map(p => Buffer.from(p, 'base64'));
const indice = Buffer.alloc(6 + 16 * pngs.length);
indice.writeUInt16LE(1, 2);
indice.writeUInt16LE(pngs.length, 4);
let sitio = indice.length;
pngs.forEach((png, ix) => {
  const en = 6 + 16 * ix, lado = TAMANOS[ix] % 256;
  indice.set([lado, lado, 0, 0], en);
  indice.writeUInt16LE(1, en + 4);
  indice.writeUInt16LE(32, en + 6);
  indice.writeUInt32LE(png.length, en + 8);
  indice.writeUInt32LE(sitio, en + 12);
  sitio += png.length;
});
fs.writeFileSync(path.join(CARPETA, 'lup.ico'), Buffer.concat([indice, ...pngs]));

// Una hoja para mirarlo: tamaños, fondos, sin color, del revés, borroso y asomado al cuadro de escribir.
if (process.argv[2]) {
  const a = (nombre, lado, mas = '') => salen[nombre].replace('<svg ', `<svg width="${lado}" height="${lado}" ${mas} `);
  let h = '<style>body{margin:0}div{display:flex;gap:16px;align-items:center;padding:12px 20px}.m{position:relative;height:150px;padding:0;display:block;overflow:hidden}.m .c{position:absolute;left:30px;right:30px;top:80px;height:54px;border-radius:11px}.m svg{position:absolute}</style>';
  for (const fondo of ['#1c1c1c', '#eef1f5'])
    h += `<div style="background:${fondo}">${[16, 20, 24, 32].map(l => a('lup-pequeno', l)).join('')}${[48, 64, 230].map(l => a('lup', l)).join('')}<span style="filter:grayscale(1)">${a('lup', 72)}</span><span style="transform:rotate(180deg)">${a('lup', 72)}</span><span style="filter:blur(4px)">${a('lup', 72)}</span></div>`;
  for (const [fondo, hora] of [[NEGRO, 'noche'], [BLANCO, 'dia']])
    h += `<div style="background:${fondo}">${a(`${hora}-pequeno`, 18)}${a(`${hora}-pequeno`, 24)}${a(`${hora}-pequeno-atento`, 24)}${a(hora, 40)}${a(hora, 72)}${a(`${hora}-atento`, 72)}${a(hora, 200)}${a(`${hora}-atento`, 200)}</div>`;
  for (const [fondo, caja, linea, hora] of [[NEGRO, '#0B0B0B', '#3d3d3d', 'noche'], [BLANCO, BLANCO, '#b4b4b4', 'dia']])
    h += `<div class="m" style="background:${fondo}">${a(hora, 92, `style="left:380px;top:${80 - 92 * .56}px;transform:scaleX(-1)"`)}${a(`${hora}-atento`, 92, `style="left:560px;top:${80 - 92 * .73}px;transform:scaleX(-1)"`)}<span class="c" style="background:${caja};border:1px solid ${linea}"></span></div>`;
  fs.writeFileSync(process.argv[2], h);
}
