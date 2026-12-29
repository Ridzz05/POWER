# Power

[English](../../README.md) | [Bahasa Indonesia](README.id.md) | [Deutsch](README.de.md) | **Español** | [Français](README.fr.md) | [Português (Brasil)](README.pt-BR.md) | [Русский](README.ru.md) | [العربية](README.ar.md) | [हिन्दी](README.hi.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md)

> Este documento es una traducción. En caso de discrepancia, prevalece el [README en inglés](../../README.md).

Power es un asistente de voz para Windows 11 escrito en Rust. Diga «hey Power» y abrirá aplicaciones, carpetas y archivos, buscará en la web, leerá la pantalla, hará clic, escribirá, ejecutará comandos y creará recordatorios. Responde en voz alta y muestra una esfera holográfica en el escritorio.

El reconocimiento y la síntesis de voz se ejecutan en su PC. El modelo de lenguaje también puede ejecutarse allí, o puede usar cualquier proveedor con una API compatible con OpenAI.

**Idiomas hablados:** inglés y, de forma opcional, indonesio o mandarín. No se admiten comandos de voz en otros idiomas.

## Contenido

- [Qué puede hacer](#qué-puede-hacer)
- [Requisitos](#requisitos)
- [Instalación](#instalación)
- [Configuración](#configuración)
- [Uso](#uso)
- [Aplicación para el teléfono](#aplicación-para-el-teléfono)
- [Cómo funciona](#cómo-funciona)
- [Seguridad y privacidad](#seguridad-y-privacidad)
- [Solución de problemas](#solución-de-problemas)
- [Desarrollo y contribuciones](#desarrollo-y-contribuciones)
- [Equipo](#equipo)
- [Licencia](#licencia)

## Qué puede hacer

| Área | Diga, por ejemplo |
|---|---|
| Aplicaciones, carpetas y archivos | "Open Microsoft Word", "open the projects folder", "open the file budget 2026" |
| Navegador y pantalla | "Search for train tickets", "click Sign in", "close the YouTube tab" |
| Ventanas, volumen y brillo | "Switch to Chrome", "set the volume to 50%", "dim the screen" |
| Música, tiempo y preguntas | "Play the song Bohemian Rhapsody", "will it rain tomorrow?" |
| Respuestas rápidas | "What is 15% of 240?", "how many rupiah is 100 dollars?", "what time is it in Tokyo?" |
| Recordatorios, listas y notas | "Remind me at 7 pm to call the bank", "add milk to the shopping list", "what's on my agenda today?" |
| El propio Power | "Change color to blue", "open your settings", "go to sleep" |

La [guía del usuario](../GUIDE.md) (en inglés) describe todo esto en detalle.

## Requisitos

- Windows 11.
- [Rust](https://www.rust-lang.org/tools/install) 1.95 o posterior, para compilar Power.
- Una GPU NVIDIA para la versión CUDA de whisper.cpp. Power se ha probado con una GPU de 6 GB que comparten el reconocimiento de voz y un modelo de lenguaje local.
- Un modelo de lenguaje que admita llamadas a herramientas e imágenes, en este PC o de un proveedor. La pantalla puede leerla un modelo distinto.

## Instalación

La vía rápida: siga el paso 1 de la sección 3 y ejecute `cargo run --release -- setup`. Pregunta primero y luego descarga y comprueba lo que describen las secciones 1 y 2.

### 1. Reconocimiento de voz

1. Descargue `whisper-bin-win-cuda-12.4.0-x64.zip` de la versión [`b5907`](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907) de whisper.cpp y descomprímalo en `%LOCALAPPDATA%\power-whisper\bin`.
2. Coloque uno de estos [modelos de Whisper](https://huggingface.co/ggerganov/whisper.cpp/tree/main) en `%LOCALAPPDATA%\power-whisper\models`. Si están los dos, Power usa el mayor.

   | Modelo | Memoria de GPU | Comandos correctos: indonesio | Comandos correctos: inglés |
   |---|---:|---:|---:|
   | `ggml-large-v3-turbo-q5_0.bin` | 0,9 GB | 89 / 108 | 56 / 60 |
   | `ggml-large-v3-q5_0.bin` | 1,7 GB | 96 / 108 | 59 / 60 |

   Los comandos eran breves y los pronunciaron voces sintéticas, con eco y ruido añadidos.
3. Opcional: coloque [`smart-turn-v3.2-cpu.onnx`](https://huggingface.co/pipecat-ai/smart-turn-v3) (8 MB, BSD 2-clause) en la misma carpeta `models`. Con él, Power reconoce si la frase ha terminado y espera cuando usted hace una pausa para pensar.

### 2. Voz

Power usa la primera voz que encuentra:

1. Supertonic 3, la única de las tres preparada para el indonesio. Descomprima `sherpa-onnx-supertonic-3-tts-int8-2026-05-11` (versión [`tts-models`](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) de sherpa-onnx) en `%LOCALAPPDATA%\power-voice`.
2. [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (`alba`). Descomprima la versión para Windows (v4.0.1) en una carpeta dentro de `%LOCALAPPDATA%\power-voice\pocket`. La primera ejecución descarga el modelo de Hugging Face.
3. La voz integrada de Windows, que no requiere configuración.

Si se define `POWER_VOICE`, el inglés usa esa voz de Pocket TTS y Supertonic habla solo indonesio. El mandarín tiene su propia voz; consulte la [guía del usuario](../GUIDE.md#mandarin).

### 3. Power

1. Clone este repositorio, copie `.env.example` como `.env` y complete la [configuración](#configuración).
2. Ejecute `cargo run --release -- run`.
3. Diga «hey Power» y su petición.

Para iniciar Power en cada inicio de sesión, ejecute `cargo run --release -- autostart on`. Esto instala una copia en `%LOCALAPPDATA%\power` que sigue leyendo `.env` de la carpeta del proyecto, así que no mueva esa carpeta.

## Configuración

Power lee estos parámetros de `.env`:

| Parámetro | Uso |
|---|---|
| `POWER_API_BASE` | Dirección de la API compatible con OpenAI |
| `POWER_API_KEY` | Clave de esa API; para un modelo en este PC, cualquier valor, como `local` |
| `POWER_MODEL` | Nombre del modelo |
| `POWER_VISION_MODEL` | Opcional: otro modelo para leer la pantalla |
| `POWER_LANGUAGE` | Opcional: `id` para indonesio o `zh` para mandarín, además del inglés |
| `POWER_SERVER` | Opcional: el comando que inicia un servidor de modelos en este PC |
| `POWER_FOLLOW_UP` | Opcional: segundos tras una respuesta en los que no hace falta la frase de activación; 30 por defecto, `0` para exigirla siempre |
| `POWER_VOICE` | Opcional: otra voz de Pocket TTS, como `george`, `paul` o `charles`; si no, `alba` |
| `POWER_MIC` | Opcional: parte del nombre de un micrófono, como `AudioRelay`; si no, el predeterminado de Windows |
| `POWER_CITY` | Opcional: su ciudad para el tiempo; si no, aquella en la que le haya dicho a Power que vive |
| `POWER_SEARCH_KEY` | Opcional: una clave de [Tavily](https://tavily.com), para obtener respuestas de la web sin abrir el navegador |
| `POWER_LOG_IGNORED` | Opcional: `1` también escribe en `power.log` lo que no iba dirigido a Power, para averiguar por qué se ignoró |
| `POWER_TALK_KEY` | Opcional: una tecla que se mantiene pulsada al hablar, como `ctrl+space` o `f9`; lo que se dice entonces no necesita la frase de activación |

### Ejecutar el modelo de lenguaje en local

Asigne a `POWER_SERVER` un comando `llama-server`, como se muestra en `.env.example`, y haga que `POWER_API_BASE` apunte a su puerto. Power inicia el servidor, lo detiene mientras duerme para liberar memoria y lo cierra al salir. Para leer la pantalla se necesita el archivo `--mmproj` del modelo. Esta configuración se ha probado con Qwen3.5 4B (Q4_K_M) en una GPU de 6 GB.

## Uso

Los comandos siguientes suponen que `target\release` está en el `PATH`. De lo contrario, sustituya `power` por `cargo run --release --`.

| Comando | Descripción |
|---|---|
| `power run` | Escuchar por el micrófono |
| `power run --asleep` | Iniciar oculto y esperar la frase de activación |
| `power stop` | Detener el asistente en ejecución |
| `power setup` | Descargar lo que falta para la voz |
| `power status` | Indicar qué está instalado, en ejecución o ausente |
| `power settings` | Abrir la página de configuración |
| `power phone pair` / `off` | Mostrar el código de emparejamiento del teléfono o revocarlo |
| `power autostart on` / `off` | Activar o desactivar el inicio con la sesión. Sin ninguna de las dos palabras, indica el estado actual |
| `power chat` | Escribir peticiones |
| `power ask <request>` | Enviar una sola petición |
| `power hear <file.wav>` | Tratar una grabación como si fuera el micrófono (PCM de 16 bits) |
| `power say <text>` | Decir una frase para comprobar la voz |

Diga «hey Power», «hello Power» o «Peter» y, a continuación, su petición. Durante los 30 segundos posteriores a una respuesta puede continuar sin la frase de activación. Para interrumpir una respuesta, diga «stop» o «hey Power». «Go to sleep» oculta Power hasta que vuelva a llamarlo.

En la página de configuración puede cambiar el tamaño, los colores, los subtítulos, el idioma de las etiquetas y si Power se inicia con la sesión.

## Aplicación para el teléfono

La aplicación de Android en `phone/` (Android 10 o posterior) convierte el teléfono en el micrófono de Power y, si lo desea, también en su altavoz. Todo sigue ejecutándose en el PC.

1. Instale el APK de la última [versión](https://github.com/Ridzz05/POWER/releases).
2. En el PC, permita Power en el firewall de Windows y diga «show the QR code».
3. Escanee el código en la aplicación y hable con Power como lo haría frente al PC.

Cualquiera que tenga el código puede hablar con su PC, así que no lo comparta.

## Cómo funciona

```mermaid
flowchart TD
    mic["Micrófono o aplicación del móvil"] -->|"voz"| whisper["whisper.cpp: de voz a texto"]
    whisper -->|"frase de activación, tecla mantenida o continuación"| rules["Reglas para comandos sencillos"]
    rules -->|"reconocido"| tools["Herramientas"]
    rules -->|"respuesta exacta, como un cálculo"| voice["Voz, subtítulos y holograma"]
    rules -->|"todo lo demás"| model["Modelo de lenguaje, en este PC o de un proveedor"]
    model -->|"llamada a herramienta"| tools
    tools -->|"resultado"| model
    tools -->|"de inmediato, o tras su sí si hay riesgo"| windows["Windows: aplicaciones, archivos, pantalla, ratón, teclado"]
    model -->|"respuesta"| voice
```

1. **Escucha.** Power divide el sonido en enunciados y da uno por terminado tras 0,6 segundos de silencio.
2. **Reconocimiento.** whisper.cpp convierte el enunciado en texto y reconoce su idioma. Sin la frase de activación, y fuera de los 30 segundos posteriores a una respuesta, Power ignora lo que ha oído.
3. **Decisión.** Las reglas del programa ejecutan de inmediato los comandos sencillos. Todo lo demás pasa al modelo de lenguaje, que puede llamar a varias herramientas seguidas antes de responder.
4. **Acción.** Las herramientas actúan a través del propio Windows. Antes de una acción arriesgada, Power pregunta y espera un «yes».
5. **Respuesta.** La respuesta se pronuncia mientras aún se está generando, y el holograma la muestra como subtítulos.

El README en inglés incluye [los componentes de Windows y los puertos locales](../../README.md#how-it-works).

## Seguridad y privacidad

Las aplicaciones instaladas, las carpetas y las páginas web se abren sin confirmación. Power pide un «yes» antes de:

- ejecutar un comando;
- abrir un acceso directo del escritorio, un terminal o un archivo ejecutable;
- escribir en un terminal;
- pulsar Intro o pegar en un terminal, o en una ventana de Claude o Tern;
- pulsar Intro en cualquier otro lugar, salvo la barra de direcciones o un cuadro de búsqueda, a menos que usted lo haya pedido, porque podría enviar un mensaje;
- hacer clic en algo que envíe, elimine o gaste dinero;
- vaciar una de sus listas.

El modo bypass, que se activa y desactiva con la voz, omite estas preguntas. Siempre está desactivado al iniciar.

Las capturas de pantalla y la memoria se envían al modelo de lenguaje que usted configure. Con un proveedor externo, salen de su PC. Los títulos de canciones se envían a YouTube, la ciudad a Open-Meteo y las preguntas para la web a Google, o a Tavily si hay una clave. Las monedas que se convierten se envían a Frankfurter, y los titulares se leen de Antara o BBC News. La voz se reconoce en este PC, salvo que usted configure `POWER_STT=groq`: en ese caso, lo que capta el micrófono se envía a Groq.

| Archivo | Contenido |
|---|---|
| `memory.md` | Datos duraderos sobre usted, uno por línea, con un máximo de 2500 caracteres. Puede editar o borrar líneas libremente. La versión anterior es `memory.md.bak`. |
| `conversations/<date>.md` | Lo que se dijo y se hizo cada día |
| `lists.md` | Sus listas y notas; puede editarlas libremente |
| `reminders.json` | Recordatorios y temporizadores pendientes |
| `power.log` | Lo que se dijo y se hizo, con tiempos y errores. Si supera 1 MB, solo se conserva la mitad más reciente |

Estos archivos son texto sin formato en la carpeta del proyecto y están excluidos de Git, al igual que `.env`. Lo que no iba dirigido a Power no se guarda en ellos. La excepción es `POWER_LOG_IGNORED`, si usted lo activa.

## Solución de problemas

| Problema | Qué probar |
|---|---|
| Power no se inicia o falta algo | Ejecute `power status`: una línea marcada con `!` indica qué hay que corregir |
| Power entiende mal los comandos breves | Use el modelo de Whisper más grande de [Instalación](#instalación) y compruebe `POWER_MIC` |
| La GPU se queda sin memoria o las respuestas se vuelven lentas | Elimine `ggml-large-v3-q5_0.bin` para que Power use el modelo más pequeño |
| Power no abre nada o abre lo que no debe | Consulte en `power.log` qué oyó y qué hizo |
| El teléfono no se conecta | Permita Power en el firewall de Windows, también en redes públicas si la suya lo es, y compruebe que ambos dispositivos estén en la misma red |
| Tras compilarlo de nuevo, Power se comporta como antes | Ejecute `power stop` y después `power autostart on` para actualizar la copia instalada |

Si nada de esto ayuda, abra una [incidencia](https://github.com/Ridzz05/POWER/issues) con los pasos y las líneas de `power.log`. Elimine antes los datos personales.

## Desarrollo y contribuciones

Consulte [Development](../../README.md#development) y [Contributing](../../README.md#contributing) en el README en inglés. Las correcciones a esta traducción son bienvenidas.

## Equipo

M. Rizki Algipari, Muhammad Ilham Fajri, Yonathan Rinfi

## Licencia

[Apache License 2.0 con Commons Clause](../../LICENSE): puede usarlo, estudiarlo, modificarlo y compartirlo, en casa o en el trabajo, pero no venderlo, ni vender un servicio cuyo valor provenga principalmente de él. Incluya [NOTICE](../../NOTICE) y la licencia en cada copia, sea cual sea su nombre. El código fuente está disponible («source-available»), pero no es código abierto según la definición de la OSI.

Este resumen es solo informativo; el texto vinculante es el inglés de `LICENSE`. whisper.cpp, llama.cpp, sherpa-onnx, los modelos, las voces y las bibliotecas de Rust tienen sus propias licencias.
