# Qué cambia en cada versión

La última va arriba. El número es el de `Cargo.toml`, y tiene tres partes:

- **La primera** será 1 cuando Lup se dé por hecho. Hasta entonces, 0.
- **La del medio** sube cuando hay algo nuevo o algo pasa a funcionar de otra manera: de 0.1.0 a 0.2.0.
- **La última** sube cuando solo se arreglan fallos: de 0.2.0 a 0.2.1.

Al cambiarlo se toca en `Cargo.toml`, en `Cargo.lock` y en `recursos/lup.rc`.

## 0.3.0

**Volver atrás, también con los archivos, con cualquier IA.** Antes «Volver aquí» solo los devolvía con Claude.

### Nuevo
- «Volver aquí» devuelve los archivos con OpenCode, Codex, Copilot, Grok, Gemini y Antigravity, uses git o no. Lup apunta cómo estaba cada archivo antes de que la IA lo tocara.
- Si otro hilo, otro programa o tú habéis cambiado un archivo entre medias, se queda como está, y lo dice. Se puede pedir que vuelva también.
- «No se deshace» dice de qué archivos no se sabe cómo estaban. Pasa sobre todo si la IA cambia uno sin haberlo leído, y la carpeta no usa git o git no sigue ese archivo.
- Si le dices que no a un cambio, o falla, lo que haya en el archivo no se toma por suyo.

### Hay que saber
- Lo que cambie una orden de consola no se deshace.
- Menos Claude y Codex, estas IA no saben olvidar solo el final: empiezan otra conversación, y lo de antes se les pasa por escrito con tu siguiente mensaje.
- Vale para los mensajes que mandes desde esta versión.
- Las copias van en la carpeta de datos de Lup, en `puntos`. Lup quita las de los hilos que llevan un mes sin usarse.
- Un archivo que la IA ha cambiado de sitio vuelve a donde estaba, o se queda donde está. Si en uno de los dos sitios hay algo tuyo, se quedan los dos. Lo mismo si en vez de moverlo lo copia y borra el de antes, salvo que lo deje muy distinto.
- Si un programa da formato al archivo después de que lo escriba la IA, Lup no sabe que no has sido tú: se queda como está, y puedes pedir que vuelva.
- Lo que Lup no puede notar: cambias un archivo con la IA trabajando, ella lo mira con una orden de consola y lo escribe entero con lo tuyo dentro. Al volver se va también lo tuyo. Mientras no mandes nada, «Deshacer» lo recupera.

### Cambia
- De lo que escribe OpenCode se ven las líneas también cuando no cuenta cómo ha quedado el archivo.

## 0.2.0

**Primero el modelo.** Antes se elegía un programa y luego su modelo. Ahora se elige el modelo, y Lup sabe con qué programa va.

### Nuevo
- Una sola lista con los modelos de todas tus IA, juntos por quién los hace. Los que corren en tu ordenador van aparte.
- De cada modelo se dice por dónde va y cómo se paga: «Tu cuenta», «Gratis», «Por uso» o «Puede cobrar».
- Se busca por el modelo, por la marca o por el programa.
- «Comparar con otro» añade un modelo más, y cada uno trabaja en su hilo. Por ahora, uno por programa.
- «Ver los modelos de…» pregunta a una IA en la que no se sabe si has entrado. Sola no se abre.

### Cambia
- El botón del principio dice el modelo, y si se paga por uso, también. Eso se ve además al mandar los comentarios a un chat nuevo y al empezar uno desde el móvil.
- Si cambias de IA después de pedirle al lobo que ordene lo escrito, se queda el texto que propone y no el modelo, que era para la otra.

### Arreglado
- Claude con tu plan vuelve a salir como «Tu cuenta». Con Claude 2.1.358 había dejado de decirse.
- De un modelo que aún no se ha abierto ya no se dice cuánto piensa: antes se ponía lo de otro.
- Mientras van llegando modelos a la lista, `Intro` elige el que se ve marcado, y no el que haya ocupado su sitio.

## 0.1.0

La primera con el código publicado, el 27 de diciembre de 2026. Lo que hacía ya está en `LEEME.md`: hilos con siete IA, copias del proyecto, repaso de cambios, vuelta atrás, claves propias, el móvil, el editor y el terminal.
