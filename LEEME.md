# Lup y Mr. Lup

Un sitio propio para trabajar con muchas IA a la vez, en lugar de VS Code. Es un programa de Windows hecho en Rust.

Son dos ediciones del mismo programa: **Lup**, para trabajar, y **Mr. Lup**, para aprender ciberseguridad. Por dentro son iguales, con las mismas IA y los mismos chats; cambian la cara y dónde guarda cada una lo suyo, para que lo de una no toque lo de la otra. Mr. Lup lleva de más la clase y el laboratorio: están [más abajo](#mr-lup-para-aprender).

*[In English](GUIDE.md)*

**Para abrirlo:** el icono del lobo del escritorio, o `Lup.exe` en esta carpeta. Si lo pusiste desde PowerShell, `lup .` lo abre en la carpeta en la que estés.

## Qué hace
- **Hilos.** Cada conversación con una IA es un hilo. Puedes tener varios abiertos, uno al lado del otro, y mandar lo mismo a varias IA a la vez.
- **Los paneles se colocan solos,** como en un escritorio de Arch: el primero ocupa todo, el segundo se pone al lado y los siguientes parten el hueco. Con `Alt` y las flechas pasas de uno a otro, con `Mayús` además los mueves, y `Alt F` agranda el que tienes delante. Hay **tres escritorios**, arriba, «1 2 3»: `Alt 1`, `Alt 2` y `Alt 3`; en el que no ves, una raya azul dice si alguien trabaja o te espera. Lo que hay en cada uno sigue ahí al volver a abrir Lup.
- **De fondo, siempre la noche.** Una duna quieta a la luz de la luna, con las nubes, las estrellas y la arena que se lleva el viento. Lup no la tapa con cajas: lo que se lee va encima. Se para si la ventana está detrás de otra, o si en Windows están quitadas las animaciones. Con el tema «Blanco», el fondo es liso.
- **Cada IA en su copia del proyecto.** Si empiezas con varias en una carpeta que usa git, cada una trabaja en una copia suya, que sale de como está tu carpeta en ese momento: cambia sus archivos, y no los tuyos ni los de otra. «Comparar», arriba en su chat, las enseña juntas, y «Quedarme con esta» lleva sus cambios a tu carpeta sin guardarlos en git. Se puede deshacer y cambiar por otra, y lo que se haya hecho después en tu carpeta se queda. Si algo choca con lo que has hecho mientras, no toca nada y te dice qué archivos son. Si un archivo no se deja leer, porque lo tiene otro programa, te dice cuál y sigue con los demás. Las copias se quedan hasta que tú las quites, y antes te dice qué se pierde. Con una sola IA también se puede pedir, y con varias se puede quitar: es el interruptor de debajo del cuadro.
  - **Con lo que haga falta para arrancar.** Git no sigue las claves del proyecto (`.env`), así que la copia sale sin ellas. Debajo de ese interruptor hay otro, «Con tus claves», que se recuerda en cada proyecto y viene quitado. Y si el proyecto tiene una lista `.worktreeinclude`, escrita como un `.gitignore`, va también lo que diga. Lo que la IA cambie en esos archivos se queda en su copia.
  - **Y con su puerto.** Cada copia tiene el suyo, siempre el mismo, en `LUP_PORT` y `PORT`: así dos IA prueban su web a la vez sin pisarse.
- **El lobo te lleva al principio.** Púlsalo, arriba a la izquierda, y sale la pantalla de empezar un hilo por encima de lo que tengas. Debajo todo sigue igual, también lo que esté en marcha: con `Esc` vuelves.
- **Te avisa.** Si una IA necesita permiso o termina, lo dice al lado de su hilo, arriba sale «te espera» y, si estás en otro programa, Windows te avisa. `Ctrl J` te lleva a la que espera.
- **Enseña los agentes que lanza Claude.** En un chat ancho salen a la derecha: de la IA baja un hilo a cada uno, y se vuelve la cresta de una duna que avanza mientras trabaja y se aplana al acabar. Debajo, su tarea, qué está haciendo ahora mismo, con qué modelo y cuánto lleva. En un chat estrecho es una fila por cada uno, encima del cuadro. Al pulsarlo se abre todo lo que ha hecho, y se puede parar ese y no los demás. Las órdenes que se quedan de fondo salen igual. Con muchos, los que ya han acabado se juntan en una línea. Si uno pide permiso, se pone azul y la petición dice de cuál es. El chat no dice que ha terminado mientras quede alguno trabajando.
- **Un esquema de quién manda a quién, en vivo.** Está en el mismo chat: arriba, «Chat» y «Esquema». Arriba del todo, la IA que reparte, con su logo, su modelo y cuánto piensa; de ella sale una flecha a cada agente, juntos por lo que hacen: investigar, planear, programar, probar, revisar. Una luz corre por la flecha del que trabaja y se pone azul la del que te pide permiso. Al pulsar uno se ve lo que ha hecho, y mientras tanto puedes seguir escribiendo debajo. Con pocos sale en una columna, sin categorías.
- **El chat se lee como una conversación.** Lo que hace la IA entre una respuesta y otra va en una sola línea, «Ha leído 3 archivos y ejecutado un comando», y se abre al pulsarla: lo que cambia sale en colores, con lo quitado y lo puesto; las órdenes, con lo que han contestado y si han fallado; las búsquedas en internet, con sus páginas; y las imágenes, vistas. Las imágenes que mandas se ven en tu mensaje.
- **El lobo te ayuda, si tú quieres.** En Ajustes o con `Ctrl K`. Lo que gasta sin pulsar nada viene apagado, menos el mensaje siguiente; va con el modelo que elijas de tu cuenta de Claude y te dice lo que gasta. Lo que se le dice al modelo en cada cosa se puede leer y cambiar, y lo que parezca una clave se tapa antes de mandarlo.
  - **Títulos claros:** le pone a cada chat un nombre que se entienda, hecho de lo hablado: a los de Claude o a todos, y también a los que ya tenías. El que pongas tú no se toca.
  - **Ponerte al día:** si vuelves a un chat que ha hecho mucho, o que dejaste hace horas, sale un botón. Al pulsarlo te cuenta qué pediste, qué está hecho, qué falta y qué te toca.
  - **Ordenar lo que escribes:** con veinte palabras sale «Ordenar» debajo del cuadro, y también vale `Ctrl E`. Lo deja más claro ahí mismo, sin mandarlo y sin añadir nada, y con «Volver a lo mío» vuelve lo tuyo. Si se pierde un archivo, un número o un enlace, no lo cambia y te dice cuál. Si cree que va mejor con otro modelo, lo ofrece al lado: vale para ese hilo, y el siguiente sale con el tuyo.
  - **El mensaje siguiente:** al acabar, Claude deja en gris lo que cree que le vas a pedir. `Tab` lo pone, `Esc` lo quita y nunca se manda solo. Gasta un poco de tu plan en cada mensaje, y ahí se apaga. Con una clave de pago por uso no sale.
  - **Lista de pasos:** Claude lleva la suya, y sale como «3 de 7».

  Cada cosa se ofrece una vez, cuando vendría bien; si dices que no, no vuelve.
- **Dice cuánto lleva lleno cada chat.** La línea en la que escribes se va llenando, y debajo está el tanto por ciento: lo que la IA vuelve a leer con cada mensaje. Desde el 40 % se pone azul y dice que conviene empezar de nuevo. Al pulsarlo se ve la cuenta, se empieza de nuevo ahí mismo o se le pide que resuma y siga, y se elige desde cuándo avisa. Donde ha empezado de nuevo queda una raya. Solo sale con las IA que lo dicen.
- **Volver atrás.** Al pasar por un mensaje tuyo, «Volver aquí» enseña qué archivos volverían a estar como estaban y qué no se puede deshacer, y no toca nada hasta que eliges. Vale con todas las IA, y cubre también lo que cambiaron las órdenes de consola. Se puede volver con una nota: qué se intentó, qué falló y qué evitar. Lo que hayas cambiado tú no se pisa sin decírtelo, y se puede deshacer hasta que mandes algo. «Seguir desde aquí en otro hilo» prueba otro camino al lado, sin tocar el primero. Lo hablado antes de un resumen o de empezar de nuevo se puede leer siempre, más tenue, porque la IA ya no lo recuerda.
- **Cierra la ventana y siguen.** Si alguna está trabajando, Lup pregunta: que sigan sin la ventana o cerrar del todo. Junto al reloj de Windows queda el lobo, con cuántas trabajan y quién te necesita; al pulsarlo vuelve la ventana como estaba, y «Salir» dice qué se pararía. Se elige en Ajustes, «Cuando no estás».
  - **`/away` y un objetivo:** te vas y la IA sigue sola hasta cumplirlo. Antes se guarda cómo está la carpeta. Cuando dice que ha acabado, se le hace comprobarlo otra vez. Como mucho, quince vueltas o cuatro horas. Cambia archivos de su carpeta y lanza órdenes sencillas; a subir cosas, borrar ramas, tirar trabajo, salirse de la carpeta o abrir claves se le dice que no, y queda apuntado. Al volver lees qué ha hecho, y se puede dejar todo como estaba. Hasta dónde llega con cada IA lo dice antes de irte.
  - **Cuando se acaba tu plan** se puede esperar a que se reinicie, si faltan menos de seis horas, y sigue sola. **Si Lup o Windows se cierran de golpe,** el chat ofrece «Continuar». Que lo haga sin preguntar se elige ahí mismo, y viene apagado.
  - **Los chats parados se duermen:** dejan libre la memoria y se despiertan al escribirles.
- **Los chats largos siguen con el contexto limpio.** Desde la mitad de lo que le cabe, la IA escribe una nota con lo que importa y sigue en otra conversación que empieza con ella. En Ajustes se elige si pasa solo, preguntando o nunca. «Ver la nota» la enseña y «Volver» trae la conversación de antes, que se queda entera. No limpia si queda algo en marcha de fondo. Junto al tanto por ciento, «Caché 93 %» dice cuánto de lo leído tenía ya guardado, con las IA que lo dicen: con eso, cada mensaje gasta mucho menos.
- **La memoria de cada proyecto.** Notas cortas que valen para todos sus chats y sus copias, sea la IA que sea: «las pruebas se lanzan con…», «esto no se toca». Las escribes tú, o la IA propone una y dices que sí. Cada chat empieza con seis como mucho, y todas se ven, se cambian y se borran con `/memoria`. Lo que parezca una clave no se guarda.
- **«¿Te fías de esta carpeta?»** Sale antes de abrir una que trae cosas que se ponen en marcha solas, como ganchos, conexiones o órdenes de git, y dice cuáles. Hasta que contestas no se abre ninguna IA en ella.
- **Encerrar un chat en una carpeta.** Con `/encierra src`, lo que quiera cambiar fuera se le niega solo, y se le dice por qué. Por las órdenes de consola pregunta siempre, porque no se sabe dónde escriben: es un aviso, no una barrera. `/suelta` lo quita.
- **Las imágenes se ven.** Las que mandas, las que hace o lee la IA y las del proyecto que nombra salen pequeñas en el chat. Al pulsarlas, a toda la ventana: la rueda acerca, arrastrando se mueven, las flechas pasan a otra, y se copian o se guardan. Una respuesta nunca baja imágenes de internet por su cuenta.
- **Solo el chat.** `/foco` o `Alt C` quitan todo lo de alrededor y lo dejan en medio de la noche. Otra vez, o `Esc`, y vuelve.
- **Se ve qué está pasando.** Un paso de más de cinco segundos dice cuánto lleva, y lo que escribes mientras, cuándo lo va a leer. Al acabar queda un recibo de una línea, con lo que ha cambiado, leído y ejecutado, que se abre con los nombres. La hora de cada mensaje sale al pasar por encima.
- **Dónde lo dejaste.** Al elegir un proyecto ya empezado salen cuatro líneas: seguir el último chat, lo que está sin guardar en git, lo que quedó a medias o empezar de nuevo.
- **Lup en el móvil.** En Ajustes o con `Ctrl K`. Lo enciendes, sale un código, lo enfocas con la cámara y sigues tus chats en el navegador del móvil, con cualquier IA y sin cuentas. Puedes leer, escribir, parar, empezar un hilo y dar permiso manteniendo pulsado; lo delicado y lo que toque un `.env` se sigue decidiendo en el ordenador. Viene apagado cada vez que se abre Lup, solo contesta en la red de casa, cada móvil tiene su propia clave y se apaga de un toque arriba. La primera vez Windows pregunta si puede usar la red: solo redes privadas. Lo que cubre y lo que no, en `estudio/movil.md`.
  - **Desde fuera de casa, con Claude.** En sus chats, el botón del teléfono, junto a mandar, enciende lo que Claude llama «Remote Control»: sale un código, lo enfocas con la cámara y sigues el mismo chat desde la app de Claude, con tu cuenta. Lo que escribas allí sale aquí. El trabajo se hace en este ordenador, que no se duerme mientras lo sigas; al cerrar Lup se apaga.
- **Tu sistema.** En Ajustes o con `Ctrl K`: lo que leen tus IA antes de empezar, en una ventana, para todo o solo para un proyecto.
  - **Instrucciones:** el `CLAUDE.md`, el `AGENTS.md` o el que use cada una, para abrirlo, crearlo o que todas lean lo mismo. Antes de escribir en varios archivos te enseña cómo quedan.
  - **Variables:** las del `.env`, tapadas. Avisa si git lo está guardando, y lo arregla.
  - **Permisos** que ya le has dado a Claude, en frases, para quitar los que no quieras.
  - **Conexiones (MCP)** de cada IA: añadir, apagar, quitar y ver cuál falla.
  - **Lo que saben hacer:** habilidades, órdenes, agentes, ganchos y scripts. Si te falta uno, lo cuentas en una frase y te deja la petición lista para la IA que elijas; no se manda sola.
- **Escríbele mientras trabaja.** Con `Intro` el mensaje sale en el acto: Claude y Codex lo leen sin parar, al acabar el paso en el que están, y entra en la conversación justo ahí. Con `Ctrl Intro` dejan lo que hacen y contestan ya; sin nada escrito, le da prisa al que esté esperando. A Claude, mientras no lo haya leído, se le puede quitar con la cruz. Las demás solo leen al acabar, y Lup lo dice; con ellas `Ctrl Intro` las para y contestan. Una orden, como `/compact`, espera siempre al final.
- **Permisos con lo que va a cambiar delante.** `Ctrl Intro` permite, `Esc` dice que no. Los que Claude marca como delicados, como tocar los ajustes de tus programas, piden mantener pulsado el botón, para que no se escapen con una tecla.
- **Revisa lo que ha cambiado.** Al acabar, el chat dice cuántos archivos ha tocado y te lleva a verlos: solo lo de su último turno, o todo. En una línea, o en varias, se deja un comentario, y se le mandan todos juntos. Un trozo se quita o se prepara suelto, y quitarlo tiene vuelta atrás. Desde ahí también se guarda en git y se sube la rama a GitHub: antes dice adónde va, y nunca pisa lo que haya allí. Los comentarios que no hayas mandado siguen al volver a abrir Lup.
- **«No pregunta nada» es eso.** Lo elijas al empezar o a mitad de un chat, no vuelve a salir ningún permiso, y el que estuviera en pantalla se contesta solo. Solo se para si una orden va a borrar un disco o tu carpeta de usuario entera, o si la IA te da a elegir entre varias cosas.
- **Con `/` y con `@` sale una lista donde estás escribiendo.** `/`, al principio, lo trae todo: la IA, el modelo y cuánta mano le das, otro hilo, un terminal o los cambios, y detrás las órdenes del proyecto, las de esa IA y las tuyas. También vale el nombre: `/opus` cambia de modelo, `/planea` de modo y `/codex` sigue con Codex en otro hilo. `@`, en cualquier sitio, nombra un agente, una carpeta o un archivo; al empezar un hilo, también con qué IA. Te mueves con las flechas o el ratón, eliges con `Intro` o `Tab` y la quitas con `Esc`. El archivo que nombras queda como una sola pieza, con su icono: al pulsarla se abre y con `Retroceso` se va entera.
- **Lo que ya escribiste no se escribe dos veces.** Si empiezas igual que en otro mensaje de ese proyecto, sale en gris cómo seguía: `Tab` lo pone todo y `Ctrl →`, una palabra. Con el cuadro vacío, las flechas traen tus mensajes de antes. No lo lee ninguna IA y no sale nada que parezca una clave.
- **Encuentra lo que se dijo.** `Ctrl K` busca también dentro de las conversaciones, las de aquí y las que tenías con Claude en tus carpetas. Escribe dos letras o más: debajo de los hilos y de los archivos sale cada mensaje que lo dice, de quién es y de cuándo. Las tildes dan igual, y con varias palabras tienen que estar todas en el mismo mensaje. Al elegir uno se abre la conversación justo ahí, con el mensaje encendido un momento.
- **Todo se puede copiar.** Arrastra el ratón por encima de cualquier texto, también de un mensaje a otro, y `Ctrl C`; con el botón derecho se copia un mensaje o la conversación entera. En un terminal, si el programa se queda con el ratón, arrastra con `Mayús` pulsada.
- **Busca y cambia en todos los archivos.** Con `Ctrl Mayús F`, en la barra de la izquierda, y al volver sigue ahí lo encontrado. No mira lo que git no sigue. Antes de cambiar nada dice cuántos son y en qué archivos, cada uno con lo que se quita y lo que se pone, y puedes quitar los que no quieras. No toca lo que tengas abierto sin guardar ni lo que haya cambiado desde que buscaste, y te dice cuáles son. «Deshacer» deja cada archivo como estaba, si nadie lo ha tocado después.
- **El editor lleva las teclas de VS Code,** y al lado del número de cada línea se ve qué ha cambiado desde lo último guardado en git: una barra azul en lo nuevo, puntos en lo cambiado y un pico donde falta algo.
- **Pregunta por un trozo.** Márcalo y pulsa `Ctrl Mayús L`, o el botón derecho: queda nombrado en el cuadro del último chat de esa carpeta, con sus líneas, y tú escribes lo demás. Y al revés: si una IA nombra `tema.rs:42`, al pulsarlo se abre por esa línea.
- **Archivos, buscador, editor, terminal y cambios de git,** en la misma ventana.
- **Los archivos se crean, se cambian de nombre y se borran desde su lista,** con el botón derecho o con los dos botones de arriba. El nombre se escribe en su sitio, y vale `web/estilos/base.css`: crea las carpetas que falten. Si no puede ser, lo dice mientras escribes. Borrar es siempre a la papelera de Windows, y antes pregunta; donde no hay papelera, no borra. Lo que git no sigue, como `.env` o `node_modules`, sale atenuado y al final.
- **Varios archivos en el mismo panel, con pestañas.** Un clic abre el archivo de paso, con el nombre en cursiva, y el siguiente ocupa su sitio. Con dos clics, o en cuanto escribes en él, se queda. Con `Ctrl` y clic se abre al lado.
- **Recuerda todo:** al abrirlo están los mismos hilos en el mismo sitio, las conversaciones siguen donde estaban y lo que tenías escrito sin mandar sigue en su cuadro. También salen las que ya tenías con Claude en VS Code: para seguir una aquí, ciérrala antes allí, que dos programas a la vez se pisarían.
- **Sale en Discord,** si lo tienes abierto: con qué IA estás, cuántos hilos hay en marcha, desde cuándo y un botón para instalar Lup, que solo ven los demás. Nunca en qué carpeta ni de qué va. Se quita en Ajustes, «Que se vea en Discord».

## Con qué IA
Claude, Codex, Copilot, OpenCode, Grok, Gemini y Antigravity. Todas hablan en los chats de Lup: ninguna se abre en un terminal.

**Conectarlas.** En «Tus IA», desde Ajustes o `Ctrl K`, está cada una con un solo botón: se instala, se abre tu navegador para que entres con tu cuenta y queda lista, y un camino dibujado dice por dónde va. Si en un chat falta entrar, lo mismo sale ahí, y lo que habías escrito se manda solo al acabar. Tus contraseñas no pasan por Lup.

**Con tu propia clave.** En «Claves y proveedores», desde Ajustes o `Ctrl K`, se pone la de OpenRouter, la de Anthropic, la de OpenAI o la de cualquier otro, también uno que tengas en tu ordenador, y sus modelos salen al elegir. La guarda Windows, cifrada, en su Administrador de credenciales: en los archivos de Lup no hay ninguna, y solo se ven sus cuatro últimas letras. Lo normal es siempre tu suscripción. Una clave se paga por uso, así que solo se usa si la eliges, y mientras se usa el chat pone «Por uso»; el hilo siguiente vuelve a tu cuenta.

**Con qué modelo y cuánto piensa.** Al empezar, cada IA elegida lleva al lado su modelo: púlsalo y sale la lista. En un hilo es el botón de abajo, «Claude, Opus 5.6», y desde ahí también se sigue con otra IA en otro hilo al lado. Lo que eliges al empezar se recuerda para la próxima vez; lo que cambias en un hilo es solo de ese hilo. Debajo de los modelos está la regla, de Low a Max: se arrastra, se pulsa o se mueve con las flechas, y cuanto más piensa, más hebras lleva.

Qué modelos salen lo dice cada IA. Si acaba de salir uno y no está, casi siempre falta poner al día su programa: Lup mira si hay una versión nueva y lo ofrece en esa misma lista. En Antigravity lo decide Google.

**Lo gastado.** Abajo a la izquierda, por cada IA, el límite más justo de tu plan, cuánto falta para que se reinicie y si a este ritmo te llega: «Te llega», «Te llega justo» o «No te llega». Al pulsarla salen todos los límites, con el día y la hora en que vuelven a cero y en cuánto acabarías; si no te llega, a qué hora se acaba. Es una cuenta con lo que llevas gastado desde el último reinicio, así que al principio de cada periodo espera un poco antes de decirlo. Solo con las que lo dicen.

## Mr. Lup, para aprender
Todo lo de arriba, y además la clase, con `Ctrl Mayús A`, `/clase` o `Ctrl K`:

- **El sitio en el que estás.** Lo pregunta la primera vez y se cambia arriba: tu máquina, TryHackMe, Hack The Box, un CTF o un examen. Cada uno deja unas cosas y otras no, y Mr. Lup apaga lo que no toca. En un examen no contesta ninguna IA, ni una de tu ordenador, ni se apunta nada. Las normas las pone cada sitio: míralas siempre.
- **«Solo explica».** Un chat con Claude que se abre sin herramientas, sin órdenes automáticas y sin conexiones: no puede tocar tu ordenador aunque quiera. Solo se puede con Claude, porque a las demás no sabemos quitárselas.
- **El profe.** Pregunta primero qué has probado, da tres pistas, de menos a más, y la solución solo si la pides. Queda apuntado cuántas has pedido.
- **Explicar una orden o un error.** La pegas y sale por partes: qué es cada cosa y qué hace. Sin IA y sin ejecutarla.
- **Tus apuntes.** Cada orden que lanzas en el terminal se apunta sola, con su hora y su resultado, y con las claves tapadas. Marcas las que importan y sale la nota de la clase, en un archivo que se abre con cualquier cosa. Se puede parar cuando quieras.
- **El repaso.** Las órdenes marcadas vuelven a los 1, 3, 7, 14 y 30 días, para ver si las recuerdas.
- **La chuleta de Linux,** con lo de las primeras clases, y **veinte minutos sin red:** ninguna IA contesta hasta que pasan.
- **El laboratorio.** Apuntas tu máquina virtual: su IP, el usuario, qué puedes tocar y quién te da permiso. Con un clic, el terminal entra en ella por SSH. La contraseña la pide `ssh` y la escribes tú: Mr. Lup no la guarda. No ataca ni escanea nada por su cuenta.

Es para máquinas tuyas o en las que tengas permiso por escrito.

## Teclas
| Tecla | Qué hace |
|---|---|
| `Ctrl K` | Buscar un hilo, un archivo o algo que se dijo, o hacer algo |
| `Ctrl P` | Buscar un archivo; con `tema.rs:42` se abre por esa línea |
| `Ctrl Mayús F` | Buscar en todos los archivos |
| `Intro`, `Ctrl Intro` | En un chat, mandar; y, si está trabajando, que lo deje y conteste ya |
| `Esc` | Cerrar lo que haya abierto. Si no hay nada, dos veces seguidas paran a la IA o dicen que no a lo que pide |
| `Ctrl E` | Ordenar lo que llevas escrito |
| `Ctrl N` | Hilo nuevo |
| `Alt Inicio` | Volver al principio, como al pulsar el lobo |
| `Ctrl 1` a `Ctrl 9` | Al empezar, poner o quitar cada IA |
| `Alt 1`, `Alt 2`, `Alt 3` | Ir a ese escritorio; con `Mayús`, mandar allí el panel |
| `Alt` y flecha | Ir al panel de ese lado; con `Mayús`, moverlo |
| `Alt F`, `F11` | Agrandar el panel, o volver a verlos todos |
| `Alt Intro`, `Alt Q` | Hilo nuevo al lado, y cerrar el panel |
| `Ctrl J` | Ir al que te espera |
| `Ctrl Mayús T` | Terminal nuevo |
| `Ctrl Mayús G` | Ver los cambios; con el mensaje escrito, `Ctrl Intro` los guarda |
| `Ctrl 1` a `Ctrl 9`, `Ctrl Tab` | Ir a otro panel |
| `Ctrl Alt` y flecha | Mover el panel |
| `Ctrl AvPág`, `Ctrl RePág` | Ir a otra pestaña del panel |
| `Ctrl W` | Cerrar la pestaña o, si no hay más, el panel (el hilo sigue en la lista) |
| `F2`, `Supr` | En la lista de archivos, cambiar el nombre y borrar. Las flechas se mueven por ella e `Intro` abre |
| `Ctrl B` | Enseñar o esconder la lista |
| `Ctrl +`, `Ctrl -` | Tamaño de la letra |

Dentro de un terminal, las de `Ctrl` solo son del terminal: añade Mayús.

Y en un archivo:

| Tecla | Qué hace |
|---|---|
| `Ctrl S` | Guardar |
| `Ctrl F`, `Ctrl H` | Buscar en el archivo, y cambiar |
| `Ctrl G` | Ir a una línea |
| `Ctrl Ç` o `Ctrl Mayús 7` | Comentar, o quitar el comentario |
| `Alt` y flecha | Subir o bajar la línea; con Mayús, repetirla |
| `Ctrl L`, `Ctrl Mayús K` | Marcar la línea, y borrarla |
| `Ctrl D` | Marcar también la siguiente igual |
| `Ctrl Alt` y flecha arriba o abajo | Otro cursor |
| `Ctrl Mayús L` | Preguntar por lo marcado |

## Dónde guarda las cosas
En `%APPDATA%\Lup`: la lista de hilos, dónde estaba cada uno, lo que tengas escrito sin mandar, tus gustos y las órdenes que tiene cada IA en cada carpeta. Las conversaciones de Claude las sigue guardando Claude donde siempre: para buscar deprisa en ellas, Lup solo apunta en `lo-dicho.json` en qué punto del archivo está cada mensaje, no lo que dice. Quien lo usaba cuando se llamaba Llop lo encuentra todo igual: la primera vez que se abre, copia lo que había en `%APPDATA%\Llop` y no borra nada.

Las copias del proyecto van en `%LOCALAPPDATA%\Lup\copias`, cada una en su rama de git, `lup/…` (las de antes, `llop/…`, se quedan donde estaban), y la lista de las que hay, en `copias.json`, junto a lo demás. No llevan lo que git no sigue, como `node_modules`; las claves, solo si lo pides. Lo que había en tu carpeta antes de quedarte con una se guarda en `.git/lup` del proyecto hasta que la quites. Si Lup se cerró a mitad de llevar algo, lo que se apartó entonces no se quita nunca solo.

## La marca
- **El nombre.** «Lup» es lobo en rumano. Hasta el 27 de diciembre de 2026 se llamaba Llop, y de entonces siguen valiendo los hilos, los gustos y las copias.
- **El lobo.** Va de frente, hecho de dos trazos, con un ojo encendido. Se asoma por detrás de la línea de escribir: tranquilo, solo las orejas y la frente; cuando le escribes o te espera, sube y se le enciende el ojo. Parpadea, y si no pasa nada en un rato se duerme y solo se le ven las puntas.
- **La duna.** Es la noche de Lup, y la de Mr. Lup lleva un eclipse. El dibujo de base se hizo para Lup; la luz que va y viene, las nubes, las estrellas y la arena las pone el programa (`src/duna/`).
- **La línea.** No hay cuadro para escribir: el texto se apoya en una línea. Cada letra le da un pellizco, lo que mandas sale corriendo por ella, lo que va contestando la IA llega como luces y, si te espera, respira. Si algo falla, se pone roja. Si en Windows están quitadas las animaciones, todo sale ya puesto.
- **La cresta.** Con varios paneles, el borde de arriba de cada uno es la cresta de una duna: avanza mientras su IA trabaja y se aplana al acabar.
- **La regla.** A la izquierda, una marca por renglón pegada al borde de la ventana, que se alarga al acercarle el ratón. Late la de quien trabaja.
- **Noche y un azul de luna,** `#B4C0FF`; en el tema «Blanco», `#2B66FF`. El azul solo señala: lo que te espera, el cursor y lo que se ha añadido. Un botón azul macizo quiere decir «te toca a ti». El rojo, solo si algo ha fallado. Mr. Lup trae otros tres: brasa, fósforo y arch.
- **Letras:** Mona Sans para leer, Mona Sans ancha para los títulos (Hubot Sans en Mr. Lup) y Cascadia Mono para el código. Todas libres.
- **Sin cajas.** Ni tarjetas ni botones redondos: se separa con sitio, con la letra y, si acaso, con un fondo muy tenue para el código. Solo llevan borde los paneles que flotan por encima.
- **La hebra grande de cada chat** 
- Los iconos y el lobo del móvil salen de `recursos/marca/dibuja.mjs`, a partir de `de-frente.svg`. Los colores están solo en `src/tema.rs`.
- **Los efectos** (`src/efectos/`) salen de estudiar React Bits, una colección para páginas web: la línea de escribir, el titular hecho de arena, la regla, las crestas, el texto por el que pasa la luz y el botón que se llena al mantenerlo pulsado. Están rehechos en Rust. Su licencia deja usarlos dentro de un programa, también para ganar dinero, pero no venderlos ni repartirlos sueltos.

## Para cambiarlo
- `./compilar.sh test` pasa las pruebas y `./poner-al-dia.sh` hace el programa final y lo deja en `Lup.exe`. Se puede hacer con Lup abierto: el cambio se ve al volver a abrirlo. `accesos.ps1` pone el lobo en el escritorio y en el menú Inicio.
- **Para verlo funcionar sin tocar lo tuyo:** `./compilar.sh build --features manejo` y `node pruebas/maneja.mjs pruebas/guiones/estreno.txt .` lo mueven fuera de la pantalla, con otra memoria, y dejan las fotos en `pruebas/fotos/`. Cómo se escribe un guion, al principio de `pruebas/maneja.mjs`.
- **Para dárselo a otra persona:** `./poner-al-dia.sh` y `node repartir/hacer.mjs` dejan en `repartir/salida/Lup.zip` el programa, cómo se abre y las licencias. Si dentro del programa saliera el nombre de usuario de este ordenador, no lo hace. La página para GitHub es `repartir/README.md`. `node repartir/para-github.mjs "qué cambia"` la junta con el zip en `../GitHub/llop`, firmada sin enseñar el correo, y desde GitHub Desktop se sube con un botón. El código y su historial no se suben, porque llevan un correo.
- **Discord** (`src/discord.rs`) lleva el número de la aplicación de discord.com/developers, que no es secreto, y el enlace del botón de instalar. El lobo que se mueve son dos dibujos por edición, de `repartir/discord/` (los hace `recursos/marca/discord.mjs`): uno con algo en marcha y otro con todo parado. Discord los lee del repositorio público, carpeta `discord/`, y se guarda cada uno por su dirección: un dibujo nuevo lleva un nombre nuevo, y los de antes se dejan para las versiones de antes. Lo que dice va siempre en inglés. El icono pequeño es el de la ficha de la aplicación y se cambia a mano en esa página, con `repartir/para-discord/lup.png`. Para probarlo con el Discord abierto: `./compilar.sh test de_verdad -- --ignored --nocapture`.
- Cada archivo de `src/` empieza diciendo de qué se ocupa. Cómo se habla con cada IA está en `src/motor/`.
- **Los agentes** (`src/agentes.rs`) guardan quién es cada uno, qué hace y cómo ha acabado; cómo se ven está en `src/conversacion/en_marcha.rs`. Para verlos con una IA de mentira, los guiones `agentes`, `agentes-muchos` y `agentes-uno`.
- **El lobo que ayuda** (`src/ayuda/`) hace cada recado con `claude -p` y la entrada de tu cuenta, sin herramientas, sin leer tus ajustes y sin guardar la conversación (`recado.rs`). Lo que venga nuevo va en el mismo panel: apagado, con lo que gasta y con su encargo a la vista. Lo que se le pide y lo que se entiende de cada cosa, en `titulos.rs`, `al_dia.rs` y `peticion.rs`. Los guiones `ayuda`, `titulos`, `al-dia`, `ordenar` y `ofertas` van con una IA de mentira; `titulos-de-verdad` y las pruebas `de_verdad_ordena` y `de_verdad_cuenta` gastan de la cuenta.
- **Las copias del proyecto** (`src/copias.rs`) son «git worktree». Llevar los cambios a la carpeta de verdad es todo o nada (`src/copias/llevar.rs`), y quitar una dice antes todo lo que se pierde (`src/copias/quitar.rs`): si se toca algo ahí, sus pruebas son lo primero, porque un fallo le quita trabajo a alguien.
- **Borrar** (`src/papelera.rs`) le pregunta a Windows, antes de que toque nada, si eso va a ir a la papelera, y si no, lo para. Con `manejo` no va a la de verdad, sino a una carpeta junto a la memoria de prueba. Crear y cambiar de nombre (`src/disco.rs`) nunca escriben encima de nada.
- **Buscar y cambiar en los archivos** (`src/rastreo/`). Lo de cambiar (`cambia.rs`) trabaja con el archivo como está escrito en el disco: lo que no se cambia queda igual hasta el último byte. Como en las copias, sus pruebas son lo primero.
- **Las teclas del editor** (`src/archivo/teclado.rs`) son funciones que reciben el texto y lo marcado y dicen qué cambiar (`lineas.rs`, `comentario.rs`): se prueban sin abrir ninguna ventana.
- **La ventana va en dos capas** (`src/capas.rs`). Lo quieto se guarda pintado y solo se rehace si cambia; lo que se mueve se pinta encima, al paso de un solo reloj (`src/efectos/reloj.rs`). Lo que tenga que salir por delante de la hebra va dentro de `deferred`.
- **Buscar en lo que se dijo** (`src/dicho/`) lee los archivos de atrás hacia delante y a trozos, de lo más nuevo a lo más viejo, porque hay conversaciones que pesan más de un giga. Para probarlo con conversaciones inventadas está `pruebas/guiones/buscar.txt`.
- **Para ver lo que gasta:** `pruebas/gasto.ps1` lo abre fuera de la pantalla y mide el procesador, en tanto por ciento de un núcleo.
- Las licencias de lo que lleva dentro, en `LICENCIAS.md`.
