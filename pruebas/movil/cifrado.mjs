// Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
// El cifrado de la página, con los ejemplos oficiales (los mismos que pasa Lup en `src/enlace/cifrado.rs`), y que los dos
// lados sacan lo mismo. Uso: node pruebas/movil/cifrado.mjs
import assert from 'node:assert/strict';
import { gcm } from '../../recursos/movil/noble-ciphers/aes.js';
import { hkdf } from '../../recursos/movil/noble-hashes/hkdf.js';
import { hmac } from '../../recursos/movil/noble-hashes/hmac.js';
import { sha256 } from '../../recursos/movil/noble-hashes/sha2.js';
import { Cerradura, azar, clave_de, en_letras, una_clave } from '../../recursos/movil/cifrado.js';

const hex = (texto) => Uint8Array.from(texto.match(/../g) ?? [], (b) => parseInt(b, 16));
const lleno = (n, con) => new Uint8Array(n).fill(con);
const son = (hay, tiene_que) => assert.equal(Buffer.from(hay).toString('hex'), tiene_que);

// NIST, AES-256-GCM: los casos 13, 14 y 16.
son(gcm(lleno(32, 0), lleno(12, 0)).encrypt(new Uint8Array()), '530f8afbc74536b9a963b4f1c4cb738b');
son(gcm(lleno(32, 0), lleno(12, 0)).encrypt(lleno(16, 0)), 'cea7403d4d606b6e074ec5d3baf39d18d0d1c8a799996bf0265b98b5d48ab919');
const clave = hex('feffe9928665731c6d6a8f9467308308feffe9928665731c6d6a8f9467308308');
const vista = hex('feedfacedeadbeeffeedfacedeadbeefabaddad2');
const claro = hex('d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39');
const cerrado = '522dc1f099567d07f47f37a32a84427d643a8cdcbfe5c0c97598a2bd2555d1aa8cb08e48590dbb3da7b08b1056828838c5f61e6393ba7a0abcc9f66276fc6ece0f4e1768cddf8853bb2d551b';
son(gcm(clave, hex('cafebabefacedbaddecaf888'), vista).encrypt(claro), cerrado);

// RFC 4231 y RFC 5869.
son(hmac(sha256, lleno(20, 0x0b), new TextEncoder().encode('Hi There')), 'b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7');
const sal = Uint8Array.from({ length: 13 }, (_, i) => i);
const para = Uint8Array.from({ length: 10 }, (_, i) => 0xf0 + i);
son(hkdf(sha256, lleno(22, 0x0b), sal, para, 42), '3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865');

// Los mismos números que en `src/enlace/apreton.rs`.
const junta = una_clave(lleno(32, 1), lleno(32, 2), lleno(32, 3), 'abc', 'hacia Lup');
assert.equal(en_letras(junta), process.env.IMPRIME ? en_letras(junta) : '_y_BMDRjUjDYenL8j6yocVerOtzItSdq59Th29PiAQ0');
const mensaje = en_letras(new Cerradura(junta).cierra('¿Qué tal?'));
assert.equal(mensaje, process.env.IMPRIME ? mensaje : 'GJqNGYTDal2i1CoqyQoY86xryyu-OHYsO8BB');
if (process.env.IMPRIME) console.log(en_letras(junta), mensaje);

// Lo repetido, lo tocado y lo de otro no se abre.
const secreto = azar();
const [uno, dos] = [new Cerradura(secreto)].flatMap((c) => [c.cierra('uno'), c.cierra('dos')]);
const recibe = new Cerradura(secreto);
assert.equal(recibe.abre(uno), 'uno');
assert.throws(() => recibe.abre(uno));
assert.throws(() => new Cerradura(secreto).abre(dos));
assert.throws(() => new Cerradura(azar()).abre(uno));
assert.throws(() => new Cerradura(secreto).abre(uno.map((b, i) => (i ? b : b ^ 1))));
assert.throws(() => new Cerradura(secreto).abre(new Uint8Array(3)));

assert.deepEqual(clave_de(en_letras(secreto)), secreto);
for (const raro of [null, undefined, '', 'corto', 'a'.repeat(44), `${'a'.repeat(42)}!`]) assert.equal(clave_de(raro), null);
console.log('cifrado de la página: bien');
