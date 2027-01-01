// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Hace los iconos de Lup y de Mr. Lup y el lobo de la página del móvil: node dibuja.mjs [hoja.html]
//
// El lobo es el de `de-frente.svg`, con una duna de noche por detrás. Es el mismo en los dos: cambia la luz, azul de
// luna en Lup y de brasa en Mr. Lup. El del móvil va sin fondo, en blanco o en negro.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const CARPETA = path.dirname(fileURLToPath(import.meta.url));
const dentro = fs.readFileSync(path.join(CARPETA, 'de-frente.svg'), 'utf8').replace(/<\/?svg[^>]*>/g, '').trim();
const lobo = (tinta, ojo) => dentro.replaceAll('#2B66FF', ojo).replaceAll('#fff', tinta);

const LUP = { nombre: 'Lup', cielo: ['#060A18', '#1C2C5A'], arena: ['#7C86B4', '#131A34'], ojo: '#A9B8FF' };
const MRLUP = { nombre: 'Mr. Lup', cielo: ['#090504', '#41210F'], arena: ['#C88658', '#1B0F0A'], ojo: '#FF9A55' };

// El dibujo mide 198 de lado y empieza en 28,5 y 28,8. `escala` es cuánto de la ficha ocupa.
const puesto = (escala, baja, que) => {
  const mide = 64 * escala / 198, esquina = (64 - 64 * escala) / 2;
  return `<g transform="translate(${(esquina - 28.5 * mide).toFixed(3)} ${(esquina + baja - 28.8 * mide).toFixed(3)}) scale(${mide.toFixed(4)})">${que}</g>`;
};
const ficha = (de, escala, con_duna) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" role="img" aria-label="${de.nombre}">
  <defs>
    <linearGradient id="cielo" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${de.cielo[0]}"/><stop offset=".8" stop-color="${de.cielo[1]}"/></linearGradient>
    <linearGradient id="arena" x1="0" y1="0" x2=".55" y2="1"><stop offset="0" stop-color="${de.arena[0]}"/><stop offset=".75" stop-color="${de.arena[1]}"/></linearGradient>
    <clipPath id="ficha"><rect width="64" height="64" rx="14.8"/></clipPath>
  </defs>
  <g clip-path="url(#ficha)">
    <rect width="64" height="64" fill="url(#cielo)"/>
${con_duna ? `    <path d="M0 47C12 44 22 37 34 35.5 46 34 55 41 64 46V64H0Z" fill="${de.arena[1]}"/>
    <path d="M0 47C12 44 22 37 34 35.5 27 42 24 50 10 64H0Z" fill="url(#arena)"/>\n` : ''}    ${puesto(escala, 0.6, lobo('#fff', de.ojo))}
  </g>
</svg>
`;
const suelto = (tinta, ojo) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="28.5 28.8 198 198" role="img" aria-label="Lup">${lobo(tinta, ojo)}</svg>\n`;

const salen = {
  'lup': ficha(LUP, .74, true), 'lup-pequeno': ficha(LUP, .88, false),
  'mrlup': ficha(MRLUP, .74, true), 'mrlup-pequeno': ficha(MRLUP, .88, false),
  'noche-pequeno': suelto('#fff', '#B4C0FF'), 'dia-pequeno': suelto('#000', '#2B66FF'),
};
for (const [nombre, dibujo] of Object.entries(salen)) fs.writeFileSync(path.join(CARPETA, `${nombre}.svg`), dibujo);

// El icono de Windows: Edge pinta cada tamaño y aquí se juntan. Hasta 32 píxeles, sin duna y con el lobo más grande.
const TAMANOS = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
function icono(cual) {
  const de = lado => salen[lado <= 32 ? `${cual}-pequeno` : cual].replace('<svg ', `<svg width="${lado}" height="${lado}" `);
  const rincon = fs.mkdtempSync(path.join(os.tmpdir(), 'lup-icono-'));
  const pagina = path.join(rincon, 'icono.html');
  fs.writeFileSync(pagina, `<pre id="sale"></pre><script>
const svgs=${JSON.stringify(TAMANOS.map(de))}, sale=document.getElementById('sale'); let faltan=svgs.length; const png=[];
svgs.forEach((s,ix)=>{const i=new Image(); i.onload=()=>{const l=document.createElement('canvas'); l.width=i.width; l.height=i.height;
l.getContext('2d').drawImage(i,0,0); png[ix]=l.toDataURL('image/png').split(',')[1]; if(!--faltan) sale.textContent='['+png.map(p=>'"'+p+'"')+']';};
i.src='data:image/svg+xml;utf8,'+encodeURIComponent(s);});</script>`);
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
  fs.writeFileSync(path.join(CARPETA, `${cual}.ico`), Buffer.concat([indice, ...pngs]));
}
icono('lup');
icono('mrlup');

// Una hoja para mirarlos: cada tamaño sobre claro y sobre oscuro.
if (process.argv[2]) {
  const a = (nombre, lado) => salen[nombre].replace('<svg ', `<svg width="${lado}" height="${lado}" `).replaceAll(/(id="|url\(#)(cielo|arena|ficha)/g, `$1${nombre}$2`);
  let h = '<style>body{margin:0}div{display:flex;gap:16px;align-items:center;padding:12px 20px}</style>';
  for (const fondo of ['#1c1c1c', '#eef1f5'])
    for (const cual of ['lup', 'mrlup'])
      h += `<div style="background:${fondo}">${[16, 20, 24, 32].map(l => a(`${cual}-pequeno`, l)).join('')}${[48, 64, 128, 256].map(l => a(cual, l)).join('')}</div>`;
  h += `<div style="background:#080C1A">${a('noche-pequeno', 24)}${a('noche-pequeno', 64)}</div><div style="background:#fff">${a('dia-pequeno', 24)}${a('dia-pequeno', 64)}</div>`;
  fs.writeFileSync(process.argv[2], h);
}
