// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// Dibuja el lobo de Lup: node dibuja.mjs <hoja.html> <carpeta de los svg>
import fs from 'node:fs';
const M=process.argv[3], A='#2B66FF', W='#fff', K='#000', f=n=>+n.toFixed(2);
// Media figura, de arriba abajo por la derecha; se cierra con su espejo (eje x = 32), sin costura.
const entera=(x0,y0,seg)=>{let d=`M${f(x0)} ${f(y0)}`,a=[x0,y0];const m=x=>64-x,atras=[];
  for(const s of seg){ if(s.length===2){d+=` L${s.map(f).join(' ')}`;atras.unshift(`L${f(m(a[0]))} ${f(a[1])}`);a=s;}
    else{const [p,q,r,t,x,y]=s;d+=` C${s.map(f).join(' ')}`;atras.unshift(`C${[m(r),t,m(p),q,m(a[0]),a[1]].map(f).join(' ')}`);a=[x,y];}}
  return d+' '+atras.join(' ')+' Z';};
const p=(d,c=W)=>`<path d="${d}" fill="${c}"/>`;
const espejo=d=>`<g transform="translate(64 0) scale(-1 1)">${d}</g>`;
const dos=d=>d+espejo(d);
// Ojo a media asta: disco cortado por el parpado, que cae hacia la nariz; la pupila cuelga de el y mira a un lado.
const ojo=(cx,cy,r,h,g,pr,dx)=>{const w=Math.sqrt(r*r-h*h);return `<path transform="translate(${f(cx)} ${cy}) rotate(${g})" d="M${f(-w)} ${-h} L${f(dx-pr)} ${-h} A${pr} ${pr} 0 0 0 ${f(dx+pr)} ${-h} L${f(w)} ${-h} A${r} ${r} 0 1 1 ${f(-w)} ${-h} Z" fill="${A}"/>`;};
const X=11.8, Y=30.9;
const quietos=ojo(32+X,Y,5,1.5,-10,2.6,.6)+ojo(32-X,Y,5,1.5,10,2.6,.6);
const redondo=cx=>`<path fill-rule="evenodd" d="M${f(cx-5)} 30.2a5 5 0 1 1 10 0a5 5 0 1 1-10 0Z M${f(cx-2.5)} 30.2a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0Z" fill="${A}"/>`;
const abiertos=redondo(32+X)+redondo(32-X);
const careta=entera(32,54.2,[[35.8,54.2,37.8,52.3,37.8,49.8],[37.8,48.5,37,47.8,35.9,47.8],[34.8,37.8],[42,39.4,50,36.4,55.8,29.4],[61.4,39.4],[56,39.5],[58,46.9],[51.6,46.2],[49.2,52.6,43.4,57.6,37.4,60],[35.6,60.7,33.8,61,32,61]]);
const oreja='M38.8 20.8 L50.8 5.4 C54.8 11.8 56.5 18.6 56.1 26 C51.4 21.9 45.4 20 38.8 20.8 Z';
const cara=dos(p(oreja))+p(careta);
const mueca=`<path d="M32 54 V56.2 C34.4 57.5 38 56.9 40.4 54.2" fill="none" stroke="${K}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`;
const lobo=cara+quietos+mueca, atento=cara+abiertos+mueca;
// Hasta 24 px: sin pupilas ni mueca, un solo mechon y la nariz mas gorda.
const caretaP=entera(32,56,[[37,56,39.2,53.6,39.2,50.6],[39.2,48.6,38,47.4,36.6,47.2],[36,39.4],[43,41,51,37.6,56.4,30],[63,45],[53.4,45.4],[50,54,41.6,62,32,62]]);
const orejaP='M37.8 20.4 L51 2.6 C55.8 10 57.6 18 57 27 C51.8 22 45.4 19.8 37.8 20.4 Z';
const ojoP='M37.8 33.6 L50.6 27.6 C51.6 32.6 48.6 36 44.4 36 C41.4 36 39 35.2 37.8 33.6 Z';
const chico=dos(p(orejaP))+p(caretaP)+dos(p(ojoP,A));
// Entero, para fondos blancos: el negro del cuerpo asoma alrededor.
const frente=entera(32,19,[[38.8,20.8],[56,26],[55.8,32],[40,50],[32,50]]);
const bulto=(o,c)=>`<g fill="${K}" stroke="${K}" stroke-width="4.8" stroke-linejoin="round">${dos(`<path d="${o}"/>`)}<path d="${c}"/><path d="${frente}"/></g>`;
const cab=(vb,t)=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" role="img" aria-label="${t}">\n`;
const lineas=d=>'  '+d.replaceAll(/(\/>|<\/g>)</g,'$1\n  <')+'\n';
const icono=(d,e,cy)=>cab('0 0 64 64','Lup')+`  <rect width="64" height="64" rx="14.8"/>\n  <g transform="translate(${f(32-e*32)} ${f(32-e*cy)}) scale(${e})">\n${lineas(d)}  </g>\n</svg>\n`;
const suelto=(vb,d)=>cab(vb,'Lup')+lineas(d)+'</svg>\n', VB='0 1.2 64 64';
const salen={ 'lup':icono(lobo,.85,34.4), 'lup-pequeno':icono(chico,.9,33), 'solo':suelto(VB,lobo), 'solo-atento':suelto(VB,atento), 'solo-pequeno':suelto('0 .3 64 64',chico),
  'entero':suelto(VB,bulto(oreja,careta)+lobo), 'entero-atento':suelto(VB,bulto(oreja,careta)+atento) };
for(const [n,d] of Object.entries(salen)) fs.writeFileSync(`${M}/${n}.svg`,d);
const tam=(n,s)=>salen[n].replace('<svg ',`<svg width="${s}" height="${s}" `);
let h='<style>body{margin:0;font:14px Segoe UI;color:#888}div{display:flex;gap:16px;align-items:center;padding:12px 20px}.m{position:relative;height:150px;padding:0;display:block}.m .c{position:absolute;left:30px;right:30px;top:80px;height:54px;border-radius:11px}.m svg{position:absolute}</style>';
for(const c of ['#1c1c1c','#eef1f5']) h+=`<div style="background:${c}">${[16,20,24].map(s=>tam('lup-pequeno',s)).join('')}${[24,32,48,64,230].map(s=>tam('lup',s)).join('')}</div>`;
h+=`<div style="background:#000">${tam('solo-pequeno',18)}${tam('solo-pequeno',22)}${tam('solo',40)}${tam('solo',72)}${tam('solo-atento',72)}${tam('solo-atento',150)}</div>`;
h+=`<div style="background:#fff">${tam('entero',24)}${tam('entero',40)}${tam('entero-atento',72)}${tam('entero',150)}<span style="filter:grayscale(1)">${tam('lup',72)}</span><span style="transform:rotate(180deg)">${tam('lup',72)}</span><span style="filter:blur(4px)">${tam('lup',72)}</span></div>`;
for(const [fo,ca,li,q,a] of [['#000','#0B0B0B','#3d3d3d','solo','solo-atento'],['#fff','#fff','#b4b4b4','entero','entero-atento']])
  h+=`<div class="m" style="background:${fo}"><span>${tam(q,92).replace('<svg ','<svg style="left:380px;top:19px" ')}${tam(a,92).replace('<svg ','<svg style="left:560px;top:3px" ')}</span><span class="c" style="background:${ca};border:1px solid ${li}"></span></div>`;
fs.writeFileSync(process.argv[2],h);
