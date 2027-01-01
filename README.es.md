<p align="center"><img src="lobo.png" width="96" alt=""></p>
<h1 align="center">Lup</h1>
<p align="center">Un sitio para trabajar con muchas IA a la vez.</p>
<p align="center"><a href="https://github.com/imdaricky/lup/raw/main/Lup.zip"><b>Descargar Lup para Windows</b></a> · <a href="https://github.com/imdaricky/lup/raw/main/Mr-Lup.zip"><b>Descargar Mr. Lup</b></a> · <a href="README.md">In English</a></p>

> **Se mira, no se toca.** El código está a la vista para que compruebes que es seguro. No se puede modificar, copiar ni publicar, con este nombre ni con otro. [Qué puedes hacer y qué no](PERMISSIONS.md)

![Lup en marcha: una duna de noche con viento, la arena que corre y las letras que se deshacen al mandar un encargo](noche-viento.webp)

![Lup con varios chats a la vez, cada uno en su panel](noche-mosaico.png)

**Muchas IA, una ventana**
- **Claude, Codex, Copilot, Gemini, OpenCode, Grok y Antigravity,** con tu propia cuenta en cada una, con tu clave de OpenRouter, Anthropic, OpenAI y muchos más, o con un modelo en tu ordenador. Todos los modelos están en una sola lista, y cada uno dice cómo se paga.
- **Muchos chats a la vez, como en Arch.** Los paneles se colocan solos y se llevan con el teclado, en tres escritorios. De fondo, siempre, una duna de noche con viento: sopla más cuanto más trabajan tus IA, y el ratón mueve la arena al pasar.
- **Un chat que se lee como una conversación:** lo que hace la IA entre medias va en una línea, y la abres si quieres verlo. Las imágenes se ven en el chat y, al pulsarlas, a toda la ventana.
- **Tus agentes, en vivo, al lado del chat:** qué hace cada uno ahora mismo, con qué modelo y cuál te necesita. Y un esquema de quién ha mandado a quién.
- **Cada IA en su copia del proyecto.** Trabajan a la vez, cada una en sus archivos y con su puerto; comparas lo que han hecho y te quedas con la que más te guste.

**Cuando no estás**
- **Cierra la ventana y siguen.** El lobo de junto al reloj dice cuántas trabajan y quién te necesita.
- **`/away`:** le dejas un objetivo y te vas. Trabaja sola hasta cumplirlo, con límites que pone Lup, y al volver puedes dejar todo como estaba.
- **Sigue donde estaba** cuando se reinicia tu plan o tras un apagón, si tú quieres.
- **Sigue en el móvil,** con cualquier IA y sin cuentas: enfocas un código y lees, contestas y das permiso desde el sofá, en la red de tu casa.

**Sin perder nada**
- **Vuelve atrás** a cualquier mensaje tuyo, con sus archivos y con cualquier IA, o sigue desde ahí en otro hilo.
- **Los chats largos siguen con el contexto limpio:** la IA se deja una nota y empieza de nuevo con ella, y puedes volver.
- **Cada proyecto tiene su memoria:** notas cortas con las que empieza cada chat, sea la IA que sea. Las escribes tú, o dices que sí a las que propone.
- **Encuentra lo que se dijo** en cualquier conversación, y te lleva a ese mensaje.
- **Dice si te llega lo que queda de tu plan** al ritmo que llevas, y cuándo se reinicia.

**Mandas tú**
- **Revisa lo que ha cambiado una IA:** comentas las líneas, se las mandas juntas, quitas lo que no quieras y lo subes.
- **¿Te fías de esta carpeta?** Lo pregunta antes de abrir una que trae cosas que se ponen en marcha solas. Y un chat se puede encerrar en una carpeta.
- **Tu sistema en un sitio:** las instrucciones de cada IA, el `.env`, los permisos, las conexiones MCP y las habilidades, para todo o por proyecto.

**Y lo demás, en la misma ventana**
- **Editor de código** con los atajos de VS Code, pestañas y lo que ha cambiado al margen. Marca un trozo y pregunta por él.
- **Busca y cambia en todos los archivos,** y si te arrepientes, lo deshaces de una vez.
- **Terminal y cambios de git.**
- **En español y en inglés.** Y rápido: está hecho en Rust y no lleva un navegador dentro.

![El editor, con lo encontrado en los archivos a un lado y una pregunta sobre unas líneas](noche-editor.png)

![Lo que ha cambiado cada IA en su copia, una al lado de otra](noche-comparar.png)

## Cómo se abre
Descarga el zip, saca la carpeta donde quieras y abre `Lup.exe`. O desde PowerShell, que también lo pone al día:

```powershell
irm https://raw.githubusercontent.com/imdaricky/lup/main/instalar.ps1 | iex
```

Después, `lup .` lo abre en la carpeta en la que estés. [Lo que hace ese guion](instalar.ps1), línea a línea.

La primera vez, Windows puede decir que no conoce el programa, porque no lleva una firma de pago: «Más información» y «Ejecutar de todas formas». Luego elige una carpeta y una IA; las que no tengas se instalan desde el propio Lup.

¿Lo usabas cuando se llamaba Llop? Ciérralo y abre este: tus hilos y tus gustos pasan solos.

Hace falta Windows 11. Todo lo que hace, paso a paso, está en [LEEME.md](LEEME.md).

## Mr. Lup
La segunda edición: el mismo programa, con otra cara, para aprender ciberseguridad con una IA que explica y te deja hacer a ti.

![Mr. Lup al empezar: una duna color brasa y un eclipse](brasa-inicio.png)

- **Un chat que solo explica:** no tiene herramientas, así que no puede tocar nada de tu ordenador.
- **Sabe dónde estás:** en tu máquina, en TryHackMe, en Hack The Box, en un CTF o en un examen. Cada sitio tiene sus normas, y Mr. Lup apaga lo que allí no se puede. En un examen no contesta ninguna IA.
- **Un profe que pregunta primero,** te da tres pistas, y la solución solo si se la pides.
- **Explica una orden o un error por partes,** sin IA y sin ejecutarlo. Y una chuleta de Linux.
- **Tus apuntes, solos:** lo que haces en el terminal, con las claves tapadas, listo para la nota de la clase y para repasarlo a los 1, 3, 7, 14 y 30 días.
- **Tu laboratorio, a un clic:** entra en tu máquina virtual por SSH. No ataca ni escanea nada por su cuenta.

Es para máquinas tuyas o en las que tengas permiso. Para instalarlo desde PowerShell:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/imdaricky/lup/main/instalar.ps1))) -MrLup
```

## Qué guarda
Tus hilos y tus gustos, en tu ordenador. Si pones una clave, la guarda Windows, cifrada, y no Lup. Que en tu perfil de Discord salga que estás con Lup está apagado: si lo enciendes en Ajustes, dice con qué IA y cuántos hilos; nunca en qué carpeta ni de qué va.

## El código, a la vista
Se puede leer entero, para que cualquiera compruebe qué hace con sus cuentas y sus archivos. Está hecho en Rust, y cómo está hecho se cuenta en [LEEME.md](LEEME.md). Para compilarlo sin cambios y comprobarlo hace falta Windows 11, [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio:

```sh
./compilar.sh run     # abrirlo
./compilar.sh test    # las pruebas
```

Las ideas y los fallos, en Issues. No se acepta código de fuera.

## Licencia
[PolyForm Strict 1.0.0](LICENSE), con los permisos de [PERMISSIONS.md](PERMISSIONS.md): el programa lo puede usar cualquiera, también en el trabajo. Los [efectos adaptados de React Bits](src/efectos/LICENCIA-REACT-BITS.md), las letras y demás piezas de otros siguen con la suya: ver [NOTICE](NOTICE).
