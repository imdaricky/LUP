<p align="center"><img src="lobo.png" width="96" alt=""></p>
<h1 align="center">Lup</h1>
<p align="center">Un sitio para trabajar con muchas IA a la vez.</p>
<p align="center"><a href="https://github.com/imdaricky/lup/raw/main/Lup.zip"><b>Descargar para Windows</b></a></p>

> **Se mira, no se toca.** El código está a la vista para que compruebes que es seguro. No se puede modificar, copiar ni publicar, con este nombre ni con otro. [Qué puedes hacer y qué no](PERMISSIONS.md)
>
> **Look, don't take.** The code is public so that you can check it is safe. You may not modify it, copy it or publish it, under this name or any other. [What you can and cannot do](PERMISSIONS.md)

![Lup en marcha: una duna de noche con viento, la arena que corre y las letras que se deshacen al mandar un encargo](noche-viento.webp)

![Lup con varios chats a la vez, cada uno en su panel](noche-mosaico.png)

- **Cada conversación es un hilo.** Abre varios y manda lo mismo a varias IA para comparar.
- **Muchos chats a la vez, como en Arch.** Los paneles se colocan solos y se llevan con el teclado, en tres escritorios. De fondo, siempre, una duna de noche con viento: la arena corre, sale polvo de la cresta y el ratón la mueve al pasar. Sopla más cuanto más trabajan tus IA.
- **Un chat que se lee como una conversación:** lo que hace la IA entre medias va en una línea, y la abres si quieres verlo.
- **Claude, Codex, Copilot, Gemini, OpenCode, Grok y Antigravity,** con tu propia cuenta en cada una, o con tu clave de OpenRouter, Anthropic, OpenAI y muchos más.
- **Cada IA en su copia del proyecto.** Trabajan a la vez, cada una en sus archivos; comparas lo que han hecho y te quedas con la que más te guste.
- **Encuentra lo que se dijo** en cualquier conversación, y te lleva a ese mensaje.
- **Dice cuánto lleva lleno cada chat** y cuándo conviene empezar de nuevo.
- **Sigue en el móvil,** con cualquier IA y sin cuentas: enfocas un código y lees, contestas y das permiso desde el sofá, en la red de tu casa.
- **Tus agentes, en vivo, al lado del chat:** qué hace cada uno ahora mismo, con qué modelo y cuál te necesita. Y un esquema de quién ha mandado a quién.
- **Revisa lo que ha cambiado una IA:** comentas las líneas, se las mandas juntas, quitas lo que no quieras y lo subes.
- **Vuelve atrás** a cualquier mensaje tuyo, con sus archivos, o sigue desde ahí en otro hilo.
- **Dice si te llega lo que queda de tu plan** al ritmo que llevas, y cuándo se reinicia.
- **Tu sistema en un sitio:** las instrucciones de cada IA, el `.env`, los permisos, las conexiones MCP y las habilidades, para todo o por proyecto.
- **Te avisa** cuando una termina o necesita tu permiso, aunque estés en otro programa.
- **Editor de código:** varios archivos en pestañas, con los atajos de VS Code. Al margen se ve lo que ha cambiado desde la última vez que lo guardaste en git.
- **Busca y cambia en todos los archivos,** y si te arrepientes, lo deshaces de una vez.
- **Pregunta por un trozo:** lo marcas, y la IA sabe de qué líneas hablas. Si ella nombra una, al pulsarla se abre ahí.
- **Terminal y cambios de git,** en la misma ventana.
- **Es rápido:** está hecho en Rust y no lleva un navegador dentro.

![El editor, con lo encontrado en los archivos a un lado y una pregunta sobre unas líneas](noche-editor.png)

![Lo que ha cambiado cada IA en su copia, una al lado de otra](noche-comparar.png)

## Cómo se abre
1. Descarga el zip y saca la carpeta donde quieras. No hay que instalar nada.
2. Abre `Lup.exe`. La primera vez, Windows puede decir que no conoce el programa, porque no lleva una firma de pago: «Más información» y «Ejecutar de todas formas».
3. Elige una carpeta y una IA. Las que no tengas se instalan desde el propio Lup.

¿Lo usabas cuando se llamaba Llop? Ciérralo y abre este: tus hilos y tus gustos pasan solos.

Hace falta Windows 11.

## Lo que está volviendo
Lup está rehecho desde su base, con otra cara. Aún no están todas las cosas de la 0.5, y van volviendo una a una: la lista única de modelos, volver atrás con los archivos en cualquier IA, seguir con la ventana cerrada, `/away`, continuar cuando se reinicia tu plan, la memoria de cada proyecto y el programa en inglés, entre otras. Si las usas a diario, quédate de momento con la que tienes.

*Lup has been rebuilt with a new look. Some of what 0.5 did is still on its way back, English included. If you rely on it, keep the version you have for now.*

## Mr. Lup
Es la segunda edición: el mismo programa, con otra cara, para aprender ciberseguridad con una IA que te acompaña. Su código ya está aquí. Aún se está haciendo lo que tendrá de más, un laboratorio con su máquina virtual, y por eso todavía no hay descarga.

![Mr. Lup al empezar: una duna color brasa y un eclipse](brasa-inicio.png)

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
