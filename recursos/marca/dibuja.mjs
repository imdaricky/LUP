// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Dibuja el lobo de Lup y hace el icono: node dibuja.mjs [hoja.html]
//
// De perfil, con el ojo a media asta, una ceja y media sonrisa. Se eligió entre los que salieron de
// un generador de imágenes, y aquí está vuelto a dibujar con las curvas justas: una silueta entera, y
// encima, del color del fondo, la oreja por dentro, la ceja, el ojo, la nariz y la boca. Sobre blanco es
// el mismo dibujo, en negro.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const CARPETA = path.dirname(fileURLToPath(import.meta.url));
const AZUL = '#2B66FF', BLANCO = '#fff', NEGRO = '#000';
const n = x => +x.toFixed(2);

const CABEZA = [
  'M20.32 1.99 C15.76 6.29 14.04 13.67 15.89 21.67 C11.58 23.64 8.38 27.08 6.66 31.63',
  'C9 29.91 11.34 29.05 14.04 28.8 C8.88 33.35 6.79 39.26 8.26 45.53 C9.61 42.45 11.83 40.12 14.9 38.77',
  'C11.83 44.91 13.67 51.8 19.09 55.74 C17.86 52.17 17.73 48.61 19.33 45.41',
  'C23.14 54.51 32.74 55.25 36.55 62.13 C39.13 58.2 37.9 54.14 34.58 50.7',
  'C36.67 50.94 38.4 50.7 40.12 49.84 C35.44 48.73 32.86 45.9 33.35 42.82',
  'C33.97 39.63 39.13 40.49 43.81 41.23 C47.5 41.84 50.57 41.72 51.43 38.52',
  'C53.03 38.03 54.51 36.8 54.63 35.44 L55.86 34.83 C56.97 33.84 57.83 32.74 57.71 31.51',
  'C57.09 30.16 53.89 30.16 52.05 29.54 C49.84 28.8 47.74 28.19 45.9 27.08',
  'C45.04 26.22 45.28 22.78 42.82 20.07 C39.87 16.99 35.2 15.64 31.51 14.66',
  'C26.83 13.43 25.85 6.54 20.32 1.99 Z',
].join(' ');
const OREJA = [
  'M20.19 5.8 C18.1 10.48 19.09 16.26 22.28 20.68 L23.27 18.84 C22.53 17.73 22.41 16.63 22.28 15.4',
  'C23.02 15.76 23.76 16.38 24.62 17.12 C24.62 13.18 22.9 8.75 20.19 5.8 Z',
].join(' ');
const NARIZ = [
  'M52.42 32.49 C53.03 30.77 55.49 30.77 56.48 32.12 C56.6 33.11 56.23 34.09 55.62 35.57 L54.51 36.06',
  'C54.63 34.21 52.79 34.09 52.42 32.49 Z',
].join(' ');
const BOCA = [
  'M36.55 35.2 C37.17 33.72 38.64 33.72 39.99 34.71 L39.38 35.2 C42.33 37.41 47.74 38.64 52.17 37.66',
  'L51.43 39.5 C46.02 39.99 41.1 38.52 38.03 35.94 C37.53 35.44 37.17 35.32 36.55 35.2 Z',
].join(' ');
const CEJA = 'M32.12 21.55 C35.69 19.33 38.89 21.91 42.45 23.02 L41.35 25.48 C38.64 22.78 35.81 21.42 32.12 21.55 Z';

// Hasta 32 px: tres mechones, sin ceja, y con el ojo y la boca más grandes.
const PEQUENA = [
  'M19.45 1.62 C14.29 6.29 12.57 13.67 14.53 21.3 C10.6 23.76 7.15 27.7 5.68 33.35',
  'C8.38 31.39 10.84 30.52 13.55 30.4 C9.12 35.32 7.4 42.21 9.37 49.59 C10.84 45.9 13.3 43.19 16.75 41.72',
  'C18.72 53.28 32.25 54.51 36.43 62.38 C39.63 58.2 38.64 53.52 35.2 49.59',
  'C32.74 47.13 32.98 43.93 35.94 42.95 C39.13 42.09 43.32 42.7 46.27 42.7',
  'C49.47 42.7 51.43 41.47 51.93 38.52 C54.88 37.53 58.32 34.83 58.08 31.14',
  'C57.09 29.17 53.89 29.91 51.43 28.93 C49.47 28.19 47.5 27.7 46.02 26.47',
  'C45.04 25.24 45.28 22.28 42.58 19.33 C39.63 16.38 35.44 15.4 32.25 14.41',
  'C27.33 12.69 26.1 6.29 19.45 1.62 Z',
].join(' ');
const DENTRO_PEQUENA = [
  'M19.82 7.28 C17.36 11.71 18.22 16.87 21.42 21.05 C24.37 17.61 23.39 11.46 19.82 7.28 Z',
  'M37.41 34.09 C41.59 36.8 47.5 37.78 53.65 36.8 L51.93 39.5 C45.78 39.99 40.36 38.52 36.18 35.81 Z',
  [
  'M52.66 31.88 C53.89 29.42 57.34 29.66 59.06 30.89 L58.57 34.83 L55.62 36.55',
  'C55.37 34.58 53.16 34.09 52.66 31.88 Z',
].join(' '),
];
const OJO_PEQUENO = {
  tranquilo: ['M29.54 22.28 L44.05 24.5 C43.81 31.14 34.21 32.37 29.54 22.28 Z', 'M33.72 24.99 L41.84 26.22 C41.35 30.4 35.2 30.4 33.72 24.99 Z'],
  atento: ['M30.52 24.99 C33.48 20.32 41.35 20.07 43.81 25.48 C43.32 31.14 34.95 32.37 30.52 24.99 Z', 'M34.21 25.48 C34.21 21.05 41.59 21.05 41.59 25.48 C41.59 29.91 34.21 29.91 34.21 25.48 Z'],
};

// El ojo del grande: el hueco que queda entre los dos párpados y, dentro, el iris cortado por ellos. `mas` va
// de 0, a media asta, a 1, atento. En el programa se mueve: lo dibuja `src/efectos/lobo.rs` con estos números.
const en = (c, t) => [0, 1].map(i => (1 - t) ** 3 * c[0][i] + 3 * (1 - t) ** 2 * t * c[1][i] + 3 * (1 - t) * t * t * c[2][i] + t ** 3 * c[3][i]);
const altura = (c, x) => {
  let [antes, luego] = [0, 1];
  for (let vez = 0; vez < 30; vez++) {
    const medio = (antes + luego) / 2;
    if (en(c, medio)[0] < x) antes = medio;
    else luego = medio;
  }
  return en(c, antes)[1];
};
function ojo(mas, hueco) {
  const arriba = [[31.88, 24.87], [35.44, 24.99 - 1.85 * mas], [39.63, 25.6 - 2.71 * mas], [42.58, 26.59 - .25 * mas]];
  const abajo = [[31.88, 24.87], [34.21, 26.22 + .25 * mas], [36.43, 30.89 + .62 * mas], [41.84, 29.05]];
  const junta = puntos => puntos.map(p => p.map(n).join(' '));
  const [a, b] = [junta(arriba), junta([...abajo].reverse())];
  const redondo = (cx, r) => {
    const cy = 26.22 + .25 * mas, sube = [], baja = [];
    for (let ix = 0; ix <= 32; ix++) {
      const giro = Math.PI * ix / 32, x = cx - r * Math.cos(giro), alto = r * Math.sin(giro);
      const [y, hasta] = [Math.max(cy - alto, altura(arriba, x) + .43), Math.min(cy + alto, altura(abajo, x) - .37)];
      if (hasta > y) { sube.push([x, y]); baja.unshift([x, hasta]); }
    }
    return `M${junta([...sube, ...baja]).join(' L')} Z`;
  };
  return [
    `<path d="M${a[0]} C${a.slice(1).join(' ')} L${b[0]} C${b.slice(1).join(' ')} Z" fill="${hueco}"/>`,
    `<path d="${redondo(37.9, 2.52)}" fill="${AZUL}"/>`,
    `<path d="${redondo(38.27, 1.05)}" fill="${NEGRO}"/>`,
  ];
}

const forma = (trazo, tinta) => `<path d="${trazo}" fill="${tinta}"/>`;
const liso = (tinta, fondo) => [forma(CABEZA, tinta), ...[OREJA, NARIZ, BOCA].map(trazo => forma(trazo, fondo))];
const grande = (mas, tinta, fondo) =>
  [...liso(tinta, fondo), `<path d="${CEJA}" transform="translate(0 ${n(-1.9 * mas)})" fill="${fondo}"/>`, ...ojo(mas, fondo)];
const chico = (cara, tinta, fondo) =>
  [forma(PEQUENA, tinta), ...[...DENTRO_PEQUENA, OJO_PEQUENO[cara][0]].map(trazo => forma(trazo, fondo)), forma(OJO_PEQUENO[cara][1], AZUL)];
// El que se asoma por detrás del cuadro: sin ceja ni ojo, que se mueven, y con un borde del color del fondo para
// que lo que pasa por detrás de él no se le pegue.
const asomado = (tinta, fondo) =>
  [`<path d="${CABEZA}" fill="${fondo}" stroke="${fondo}" stroke-width="5" stroke-linejoin="round"/>`, ...liso(tinta, fondo)];

const svg = dentro => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" role="img" aria-label="Lup">\n${dentro.map(d => `  ${d}\n`).join('')}</svg>\n`;
const ficha = (dentro, escala) => svg([
  '<rect width="64" height="64" rx="14.8"/>',
  `<g transform="translate(${n(32 - 32 * escala)} ${n(32 - 32 * escala)}) scale(${escala})">`,
  ...dentro.map(d => `  ${d}`),
  '</g>',
]);
const salen = { 'lup': ficha(grande(0, BLANCO, NEGRO), .84), 'lup-pequeno': ficha(chico('tranquilo', BLANCO, NEGRO), .94) };
for (const [hora, tinta, fondo] of [['noche', BLANCO, NEGRO], ['dia', NEGRO, BLANCO]]) {
  salen[hora] = svg(grande(0, tinta, fondo));
  salen[`${hora}-atento`] = svg(grande(1, tinta, fondo));
  salen[`${hora}-asomado`] = svg(asomado(tinta, fondo));
  salen[`${hora}-pequeno`] = svg(chico('tranquilo', tinta, fondo));
  salen[`${hora}-pequeno-atento`] = svg(chico('atento', tinta, fondo));
}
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
    h += `<div class="m" style="background:${fondo}">${a(hora, 92, `style="left:380px;top:${80 - 92 * .625}px;transform:scaleX(-1)"`)}${a(`${hora}-atento`, 92, `style="left:560px;top:${80 - 92 * .71}px;transform:scaleX(-1)"`)}<span class="c" style="background:${caja};border:1px solid ${linea}"></span></div>`;
  fs.writeFileSync(process.argv[2], h);
}
