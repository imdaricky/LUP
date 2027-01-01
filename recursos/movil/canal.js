// La conexión con Lup. Si se corta vuelve sola, y lo que se mandó sin que llegara el acuse sale otra vez con la misma seña:
// Lup solo lo hace una vez.
import { VERSION, azar, clave_de, claves, en_letras } from './cifrado.js';
import { t } from './idioma.js';

const LATIDO = 15_000;
const SIN_RESPUESTA = 8_000;
/** Lo que se espera entre intento e intento. */
const ESPERAS = [300, 1_000, 2_000, 4_000, 8_000, 15_000];
/** Pasado esto, lo escrito sin conexión no sale solo: a lo mejor ya no hace falta. */
const SE_ENFRIA = 5 * 60_000;
const POR_MANDAR = 'por-mandar';

const lee = (donde, que) => {
  try {
    return JSON.parse(donde.getItem(que));
  } catch {
    return null;
  }
};

export class Canal {
  /** `llega(mensaje)`, y `cambia(como, dicho)`: entrando, dentro, cortado o fuera. */
  constructor({ llega, cambia }) {
    this.llega = llega;
    this.cambia = cambia;
    this.como = 'entrando';
    this.quien = lee(localStorage, 'quien');
    this.codigo = null;
    this.vez = 0;
    this.arranque = null;
    /** Las que esperan su acuse: seña → { orden, arranque, cuando }. */
    this.van = new Map(lee(sessionStorage, POR_MANDAR) ?? []);
    const vuelve = () => document.visibilityState === 'visible' && this.repasa();
    document.addEventListener('visibilitychange', vuelve);
    addEventListener('pageshow', vuelve);
    addEventListener('online', vuelve);
  }

  /** Con un código, si se acaba de enfocar uno. Si este móvil ya está apuntado, no hace falta gastarlo. */
  empieza(codigo) {
    this.codigo = clave_de(codigo);
    this.conecta();
  }

  /** Al volver a la página, el sistema puede haber dejado la conexión muerta sin decirlo. */
  repasa() {
    if (this.como === 'fuera') return;
    if (this.como === 'dentro') this.late(3_000);
    else if (!this.toma) this.conecta();
  }

  conecta() {
    clearTimeout(this.luego);
    this.suelta();
    const secreto = clave_de(this.quien?.clave);
    const movil = secreto ? this.quien.movil : null;
    const con = secreto ?? this.codigo;
    if (!con) {
      this.va('fuera', 'sin_codigo');
      return;
    }
    let toma;
    try {
      toma = new WebSocket(`ws://${location.host}/canal`);
    } catch {
      this.se_corta();
      return;
    }
    toma.binaryType = 'arraybuffer';
    this.toma = toma;
    const suyo = azar();
    let llaves = null;
    const vivo = () => this.toma === toma;
    this.reloj = setTimeout(() => vivo() && this.se_corta(), SIN_RESPUESTA);
    toma.onopen = () => toma.send(JSON.stringify({ version: VERSION, movil, azar: en_letras(suyo) }));
    toma.onclose = () => vivo() && this.se_corta();
    toma.onmessage = ({ data }) => {
      if (!vivo()) return;
      if (typeof data === 'string') {
        // A la vista solo va el saludo, y por qué no se entra.
        let dicho;
        try {
          dicho = JSON.parse(data);
        } catch {
          return;
        }
        if (dicho.no) return void this.no_entra(dicho.no, dicho.segundos);
        const de_lup = clave_de(dicho.azar);
        if (llaves || !de_lup) return;
        llaves = claves(con, suyo, de_lup, movil);
        toma.send(llaves.manda.cierra(JSON.stringify({ que: 'hola', nombre: como_se_llama() })));
        return;
      }
      let mensaje;
      try {
        mensaje = JSON.parse(llaves.recibe.abre(new Uint8Array(data)));
      } catch {
        // No lo ha cerrado Lup, o falta alguno: no se cree nada más de esta conexión.
        this.se_corta();
        return;
      }
      clearTimeout(this.reloj);
      this.oye(mensaje, (que) => toma.send(llaves.manda.cierra(JSON.stringify(que))));
    };
  }

  oye(mensaje, manda) {
    switch (mensaje.que) {
      case 'hola': {
        if (mensaje.quien) {
          this.quien = mensaje.quien;
          localStorage.setItem('quien', JSON.stringify(mensaje.quien));
        }
        this.codigo = null;
        this.vez = 0;
        this.manda = manda;
        this.arranque = mensaje.arranque;
        this.ordenador = mensaje.ordenador;
        this.pulso = setInterval(() => this.late(SIN_RESPUESTA), LATIDO);
        this.va('dentro');
        this.repite();
        break;
      }
      case 'latido':
        break;
      case 'acuse':
        if (this.van.delete(mensaje.sena)) this.guarda();
        this.llega(mensaje);
        break;
      case 'adios':
        this.no_entra(mensaje.porque);
        break;
      default:
        this.llega(mensaje);
    }
  }

  late(espera) {
    if (!this.dice({ que: 'latido' })) return;
    clearTimeout(this.reloj);
    this.reloj = setTimeout(() => this.se_corta(), espera);
  }

  /** Si ha salido. Que llegue ya es otra cosa. */
  dice(que) {
    if (this.como !== 'dentro' || this.toma?.readyState !== WebSocket.OPEN) return false;
    this.manda(que);
    return true;
  }

  /** Lo que se pide a Lup. Devuelve su seña. */
  ordena(orden) {
    const sena = en_letras(azar(16));
    const salio = this.dice({ que: 'orden', sena, orden });
    this.van.set(sena, { orden, arranque: salio ? this.arranque : null, cuando: Date.now() });
    this.guarda();
    return sena;
  }

  /** Las que se quedaron sin acuse, al volver a entrar. */
  repite() {
    for (const [sena, una] of this.van) {
      const escrito = una.orden.hace === 'escribe' || una.orden.hace === 'empieza';
      const reciente = Date.now() - una.cuando < SE_ENFRIA;
      // Con el mismo Lup, la seña evita que se haga dos veces. Con otro no lo sabe nadie: se pregunta.
      if (una.arranque === this.arranque ? escrito || reciente : una.arranque === null && reciente) {
        una.arranque = this.arranque;
        una.duda = false;
        this.dice({ que: 'orden', sena, orden: una.orden });
      } else if (escrito) una.duda = true;
      else this.van.delete(sena);
    }
    this.guarda();
  }

  /** La persona ha dicho que sí, que se mande. */
  otra_vez(sena) {
    const una = this.van.get(sena);
    this.van.delete(sena);
    if (una) this.ordena(una.orden);
    this.guarda();
  }

  olvida(sena) {
    this.van.delete(sena);
    this.guarda();
  }

  guarda() {
    try {
      sessionStorage.setItem(POR_MANDAR, JSON.stringify([...this.van]));
    } catch {
      // Sin sitio para guardarlo, solo se pierde si se cierra la página.
    }
  }

  no_entra(porque, segundos) {
    this.suelta();
    if (porque === 'espera') {
      this.va('cortado', 'espera');
      this.luego = setTimeout(() => this.conecta(), Math.min(segundos, 3_600) * 1_000);
      return;
    }
    if (porque === 'quitado' && this.codigo) {
      // Ya no estaba apuntado, pero trae un código nuevo.
      this.quien = null;
      this.conecta();
      return;
    }
    this.va('fuera', porque);
  }

  se_corta() {
    this.suelta();
    this.va('cortado');
    const espera = ESPERAS[Math.min(this.vez, ESPERAS.length - 1)];
    this.vez += 1;
    this.luego = setTimeout(() => this.conecta(), espera);
  }

  suelta() {
    clearTimeout(this.reloj);
    clearInterval(this.pulso);
    const toma = this.toma;
    this.toma = null;
    toma?.close();
  }

  va(como, dicho) {
    this.como = como;
    this.cambia(como, dicho);
  }
}

function como_se_llama() {
  const dice = navigator.userAgent;
  if (/iPhone/.test(dice)) return 'iPhone';
  if (/iPad/.test(dice) || (/Macintosh/.test(dice) && navigator.maxTouchPoints > 1)) return 'iPad';
  if (/Android/.test(dice)) return 'Android';
  return t('Navegador');
}
