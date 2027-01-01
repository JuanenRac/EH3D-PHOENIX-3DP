<!-- =============================================================================
EH3D-PHOENIX-3DP
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_3DP_BANNER.svg" alt="EH3D-PHOENIX-3DP banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-3DP
<p align="center"><a href="README.md">🇺🇸 English</a> | 🇪🇸 <b>Español</b> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Prepara y envía impresiones 3D: modelos, perfiles de impresora, G-code seguro y el enlace con tus impresoras y con el servidor EH3D

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
  <img src="https://img.shields.io/badge/Tests-1861-4CAF50.svg" alt="Tests">
</p>

---

**Comprobación de honestidad - lo que funciona hoy de verdad:** un espacio de trabajo Rust con nueve bibliotecas y un programa de línea de comandos (`phoenix-3dp`) con 1861 pruebas que se ejecutan en un ordenador. Lee y comprueba modelos STL, OBJ y 3MF, tiene un catálogo de 120 perfiles de impresora hechos con datos públicos (ninguno probado en una máquina), escribe G-code para los dialectos Marlin, Klipper, RepRapFirmware y Bambu con límites de temperatura que rechazan un valor en vez de recortarlo, y maneja impresoras Moonraker y OctoPrint y el servidor EH3D, pero solo contra simuladores (en memoria y en un socket de este ordenador). Lamina un modelo cerrado en capas planas con perímetros, relleno rectilíneo y pieles sólidas (un laminador pequeño con relleno en rejilla y giroide, puentes, soportes sencillos, costuras, ancho variable, elevación al desplazarse, falda, borde o balsa, modo jarrón, capas cortas más lentas, retracción que sigue al desplazamiento y una estimación del tiempo con aceleración; varios materiales por altura con torre de purga, alisado de la cara superior, avance de presión, capas cuya altura sigue la forma, una primera capa recortada contra el pie de elefante y un límite del caudal, pero aún sin pintura de colores); la ventana, el marco acoplable de la suite con cinco espacios de trabajo (se compila con `--features gui`), no la ha visto una persona en una pantalla; nada se ha ejecutado en una impresora real.

---

> **Estado de seguridad:** este programa no controla una máquina por sí solo y no es un sistema de seguridad. Lo que produce debe revisarlo una persona antes de ejecutar nada en una impresora; nada de esto se ha ejecutado en hardware real.

> **Nombres de terceros:** los nombres de fabricantes, modelos y protocolos de impresoras (Bambu Lab, Prusa, Creality, Klipper, Moonraker, OctoPrint, Marlin y otros) pertenecen a sus dueños y se usan solo para decir de qué máquina o protocolo se habla; este programa no está hecho, aprobado ni patrocinado por ellos. Se escribe a partir de documentación pública y hechos, no del código, los textos, los iconos ni los archivos de perfil de ningún otro laminador; su nombre, su arte y sus textos son propios.


## 📋 De un vistazo

| | |
|---|---|
| Versión | `0.2.3` |
| Madurez | Funcional |
| Pruebas | 1861 |
| Pila tecnológica | Rust |
| En hardware real | Sin probar: nada de esto se ha ejecutado en una impresora, ni siquiera en una Bambu Lab A1 o una P1S. |

**Ir a:** [Resumen](#-resumen) · [Arquitectura](#-arquitectura) · [Inicio rápido](#-inicio-rápido) · [Pruebas](#-pruebas) · [Estructura](#-estructura-del-repositorio) · [Relacionados](#-proyectos-relacionados)

## 🚦 Estado del proyecto

Cada línea es una parte de este repositorio y la luz dice hasta dónde llega hoy. Se escribe con lo que el repositorio puede demostrar (pruebas, compilaciones, ejecuciones), no con lo previsto.

🟢 Hecho y verificado · 🟡 Funciona, con límites conocidos · 🟠 Hecho a medias o sin verificar · 🔴 Sin hacer o sin funcionar

| Área | Estado | Qué significa aquí |
|---|---|---|
| Núcleo | 🟡 | unidades en nanómetros, la malla y sus comprobaciones, los límites de los lectores, un lector JSON pequeño y un secreto que nunca se imprime; probado en un ordenador con entradas normales y dañadas. |
| Modelos y archivos | 🟡 | STL (texto y binario), OBJ y 3MF básico se leen con límites de tamaño y rechazos que dicen lo que han encontrado; se escriben el paquete 3MF propio, STL binario, OBJ y el archivo de G-code; de los proyectos 3MF de otros programas se leen los objetos, las placas y algunos ajustes (solo lectura); comprobado con pruebas de fuzzing, no con una colección de archivos reales de otros programas. |
| Perfiles de impresora | 🟠 | 120 modelos con datos públicos (volumen, boquillas, dialecto, formas de conexión, límites del fabricante en los primeros 46, entre ellos la Bambu Lab A1 y la P1S, y los límites prudentes del programa en el resto, que lo dicen; los filamentos de la base de datos de materiales de impresión de la suite (477, los perfiles genéricos y los que publican los fabricantes) comprobados contra la impresora y la boquilla, siete resinas de la misma base y ediciones de un perfil que dicen qué cambió); todos dicen `verified = false`, porque ninguno se ha probado en una máquina. |
| G-code | 🟡 | escritores para los cuatro dialectos con un inicio y un final seguros; una temperatura por encima del límite se rechaza y no se escribe nada; un comprobador encuentra las líneas de un programa que superan un límite; nunca ejecutado en una impresora. |
| Controladores de impresora | 🟠 | Moonraker y OctoPrint sobre un transporte, probados solo contra simuladores de sus protocolos; un enlace directo con una impresora Bambu Lab en modo LAN (MQTT sobre TLS contra un certificado fijado, apagado de serie) lee el estado y envía órdenes, probado solo contra una impresora simulada en el mismo equipo. Los mismos cinco paneles muestran una impresora inventada o un archivo de captura (`bambu-state`). Este programa no ha leído ni ordenado nada a ninguna impresora real. |
| Enlace con el servidor | 🟠 | los ajustes del enlace y un cliente del complemento de impresoras del servidor sobre el cliente común de la suite (inicio de sesión, renovación, reintentos, errores en ocho idiomas), probado contra un servidor en memoria; nunca contra el servidor real. |
| Laminador | 🟡 | capas planas de una malla cerrada, perímetros, relleno rectilíneo, en rejilla o giroide, pieles sólidas, puentes, soportes sencillos, costuras, ancho variable, G-code por dialecto, una vista previa por capas como datos y una estimación del tiempo con aceleración; comprobado con propiedades sobre formas de semilla fija (el plástico depositado es el volumen de la pieza, nada sale de la cama, ninguna temperatura supera un límite); ninguna impresión ha salido de él en una impresora. |
| Línea de comandos | 🟡 | `phoenix-3dp` (`printers`, `info`, `check-profile`, `convert`, `filaments`, `resins`, `slice`, `project`, `version`) ejecuta las funciones de las bibliotecas e imprime el resultado; cada error vuelve como mensaje y un código de salida distinto de cero. |
| Pruebas | 🟡 | 1861 pruebas pasan (`cargo test --workspace` + `cargo test --features gui`), con casos normales, casos límite, entradas dañadas y una semilla fija donde hay azar. |
| Seguridad | 🟡 | Rust seguro y simple (`forbid(unsafe_code)`): un límite es un rechazo y nunca un recorte; el token nunca se imprime; nada entra en pánico con los archivos que recibe; sin revisión independiente. |
| Ventana | 🟠 | Escrita con `--features gui` como el marco acoplable de la suite, con cinco espacios de trabajo (Preparar, Revisar, Ejecutar, Configurar y Compacto) cuyos paneles se pueden quitar, poner, mover, agrupar en pestañas, flotar y plegar, y una barra de menús: listas de impresoras y filamentos con filtros, el plan por capas con un deslizador, la cola del servidor con un inicio que pide confirmación, una parada de emergencia, atajos configurables, un modo de imagen (`--shot`), una vista 3D de la cama con las piezas como sólidos sombreados, un panel de piezas con orientar solo y organizar, laminado en segundo plano con estimaciones, límites de temperatura editables y un aspecto oscuro y uno claro; la disposición se guarda en el archivo de ajustes; la lógica se prueba sin pantalla y el README muestra fotografías de la ventana, hechas por el propio programa en una pantalla virtual, y dibujos de los espacios de trabajo hechos desde el modelo; ninguna persona ha usado la ventana en una pantalla real. Bajo la barra de menús hay una cinta con cuatro vistas, con el paro siempre el primero. |
| Hardware real | 🔴 | Sin probar: nada de esto se ha ejecutado en una impresora, ni siquiera en una Bambu Lab A1 o una P1S. |
| Documentación | 🟡 | README en ocho idiomas, el registro de cambios, la carpeta `docs/` (arquitectura, hoja de ruta, lo que aún no está hecho, el servidor) y las dos imágenes dibujadas desde `docs/`. |

## 🎯 Resumen

* **La idea:** PHOENIX-3DP es el programa de impresión 3D de la familia PHOENIX. El servidor EH3D y sus clientes son el centro de la suite: este programa es un cliente más del servidor, y el modo autónomo que habla directamente con una impresora es una opción apagada por defecto.
* **Los modelos** (`p3dp-formats`): STL (texto y binario), OBJ y 3MF básico se leen con límites de tamaño, de número de triángulos y de contenido de un paquete ZIP; lo que no se puede leer se rechaza con el nombre de lo encontrado. Escribe STL binario, OBJ, su propio paquete 3MF y archivos de G-code. Los proyectos guardados como 3MF por otros programas se leen por sus objetos, placas y algunos ajustes (solo lectura, con límites contra paquetes hechos para dañar).
* **Los perfiles** (`p3dp-profiles`): un catálogo de 120 modelos de impresora, FDM y resina, escrito con hechos públicos: volumen, boquillas, dialecto, formas de conexión, sistema multimaterial y las temperaturas máximas (la cifra del fabricante en los primeros 46 modelos y los límites prudentes del programa en los demás, y cada perfil dice cuál). Los filamentos (477: los perfiles genéricos, que conservan sus identificadores antiguos como `generic-pla`, y los que publican los fabricantes) vienen de la base de datos de materiales de impresión de la suite (`eh3d-printmaterials`), se buscan por fabricante, material o nombre y se comprueban contra la impresora y la boquilla: una pareja que no encaja se rechaza con las razones. Siete resinas genéricas de la misma base (estándar, lavable con agua, tenaz, flexible, calcinable, transparente y de alto detalle) traen las exposiciones y la elevación de su tipo como puntos de partida. Un perfil se puede editar desde la línea de comandos: el resultado se comprueba entero, un perfil editado deja de estar `verified` y un límite de temperatura subido por encima de la cifra del fabricante (la cama de una Bambu Lab A1 mini, 80 C, subida a mano a 100 C) se permite y se avisa. Cada perfil dice si se ha probado en una máquina; ninguno lo ha sido.
* **Impresoras de la suite y tus propios archivos:** `machines` y `machine` muestran el catálogo de impresoras de EH3D-COMMON (Bambu Lab A1, P1P y P1S, tres modelos de Creality y dos de Artillery), cada cifra con la página de su fabricante, con los filamentos y procesos de partida; sus cifras mandan sobre la tabla en esos modelos y se añaden los dos de Artillery, así que el programa ofrece 122 impresoras. `import` trae los ajustes de un proyecto 3MF o de un perfil JSON o INI tuyo y dice cada clave que aplicó, no aplicó, no usa o no leyó; el valor de una clave que no usa nunca se imprime. No se envía nada a ninguna impresora.
* **Se respeta la máquina:** `slice` admite `--process draft|standard|fine|strong` para la boquilla, respeta la velocidad, la aceleración y el caudal máximos que declara el fabricante (una velocidad por encima se rechaza y se nombra, nunca se recorta; el caudal frena una línea sin adelgazarla) y añade tu propio G-code de inicio y de fin con `--start-gcode` y `--end-gcode`, comprobado línea a línea contra las temperaturas y el volumen. `fit` dice, sin laminar, si la pieza con su ala o su balsa cabe (también girada), qué supera los límites y qué falta comprobar en la página del fabricante. Nada de esto se ha probado en una impresora.
* **El G-code** (`p3dp-gcode`): escritores para Marlin, Klipper, RepRapFirmware y Bambu, cada uno con una cabecera, un inicio y un final seguros; una temperatura o un movimiento no permitidos se rechazan, nunca se recortan. Un comprobador lee cualquier programa y encuentra las líneas que superan los límites de un modelo.
* **El enlace** (`p3dp-link`): un trait de controlador, un estado normalizado (quince estados, temperaturas, trabajo, alertas) y una lista de órdenes; Moonraker y OctoPrint están implementados sobre un transporte (uno HTTP simple, escrito con la biblioteca estándar y con límites de tiempo y tamaño, probado contra un socket de este ordenador) y probados contra un simulador en memoria de cada protocolo. Bambu LAN tiene además un enlace directo propio (`p3dp-tls`), apagado de serie. También puede subir un `.3mf` o un `.gcode` a la impresora por FTP sobre TLS (apagado de serie, confirmado cada vez, rechazado con un trabajo en marcha, con límites de tamaño y de tiempo), iniciar un proyecto que ya está en la impresora y leer su cámara; probado solo contra un simulador.
* **El servidor** (`p3dp-server-bridge`): los ajustes `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries` y `server_mdns`, y un cliente del complemento `printer3d` del servidor sobre el cliente común de la suite (`eh3d-serverclient`): los trabajos entran en la cola y esperan a que una persona los inicie, los límites de temperatura se comprueban antes de enviar nada, y existe la parada; probado contra un servidor en memoria.
* **El laminador** (`p3dp-slicer`): capas planas de una malla cerrada, perímetros, relleno rectilíneo, en rejilla o giroide con pieles sólidas, puentes, soportes sencillos, costuras, ancho variable, elevación al desplazarse, alisado de la cara superior, avance de presión, capas cuya altura sigue la forma, una primera capa recortada contra el pie de elefante, un límite del caudal, varios materiales por altura con torre de purga, G-code para los dialectos del programa a través de su escritor y la vista previa por capas como datos, con una estimación del tiempo que usa la aceleración; rechaza, nunca recorta, lo que no cabe en la cama, supera un límite de temperatura o no es una malla cerrada.
* **El visor** (`p3dp-viewer`): el modelo del visor 3D sin código gráfico: una cámara orbital con perspectiva, selección con un clic y con un recuadro sobre la cama, el rango de capas y las líneas de un plan para una tarjeta gráfica. El dibujo con wgpu se compila con la ventana (`--features gui`) y se usa con `canvas = wgpu`, desactivado por defecto; no se ha probado en una pantalla.
* **Otros archivos:** el G-code binario (`bgcode`) y los paquetes abiertos de capas de resina (`.sl1`) se leen solo por sus cabeceras, con una estimación del tiempo de exposición; los archivos binarios de impresoras de resina (`.goo`, y `.cbddlp` y `.ctb` de versión 2) se leen según las descripciones públicas de sus formatos y con límites duros: la cabecera, el tamaño del píxel, las capas y las exposiciones, después de contar las series de cada capa y de aplicar la suma de comprobación o el cifrado de la descripción; un `.ctb` de versión 3, con o sin clave, se lee igual, pero NO ESTÁ COMPROBADO con archivos reales, y lo dice; `.ctb` de las versiones 4 y 5, `.photon`, `.pwmx`, `.phz`, `.fdg` y `.lys` se rechazan con `unsupported format (version)` o `unsupported format (type)`. Las miniaturas de un G-code binario se listan y la mayor se puede sacar (`project ARCHIVO --thumbnail SALIDA`), y las cifras y miniaturas de los comentarios de un G-code normal (el filamento usado, el tiempo, la altura de capa) se leen igual, solo desde su principio y su final. El G-code de dentro de un G-code binario se puede desempaquetar a texto (`project ARCHIVO --extract-gcode SALIDA`), y `check-profile --gcode` lo juzga como uno normal.
* **Aún no hecho:** probar en una pantalla el dibujo 3D de las capas, la pintura de colores, la imagen en directo de la cámara del enlace directo Bambu (la ventana toma una imagen cada vez) y los demás transportes. La hoja de ruta está en `docs/ROADMAP.md` y lo que falta en `docs/NOT_YET.md`.

## 🧩 Papel en EH3D

EH3D-PHOENIX-3DP es el programa de impresión 3D de la familia PHOENIX de la EH3D Fabrication Suite. Hoy es un conjunto de bibliotecas y una línea de comandos; la ventana se compila con `--features gui`. El servidor `eh3d-server` y sus clientes son el centro de la suite: las impresoras, la cola y los permisos están pensados para vivir en el servidor (allí lo sirve el complemento `printer3d`), y este programa habla con él con los ajustes comunes de la suite. Véase [docs/SERVER.md](docs/SERVER.md).

## 🏛️ Arquitectura

<p align="center">
  <img src="images/architecture.svg" alt="Arquitectura de EH3D-PHOENIX-3DP: quién lo usa, qué contiene y de qué depende" width="100%">
</p>


Cómo encajan las partes de este repositorio: quién lo usa, qué contiene y de qué depende. La imagen se dibuja desde `docs/architecture.json` y se comprueba con el código.

## 🖼️ Capturas de pantalla

Fotografías de la ventana, hechas por el propio programa con su modo de imagen (`--shot --demo`: un modelo y un servidor hechos en memoria, así que nada llega a una impresora):

<p align="center">
  <img src="images/screenshots/prepare.png" alt="Preparar: los ajustes de impresión con el proceso de partida, tu G-code de inicio y de final y lo que se ha limitado, el modelo sobre la cama y los objetos" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/preview.png" alt="Vista previa: el modelo laminado, la leyenda del G-code, los ajustes de impresión y el tiempo, el filamento, el coste y las capas" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/device.png" alt="Dispositivo: las máquinas del servidor, el estado de la máquina simulada y la cola" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/project.png" alt="Proyecto: guardar, abrir y exportar, los ajustes de la ventana y los atajos de teclado" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/attachments.png" alt="Adjuntos: un proyecto de la suite abierto, con la lista de sus adjuntos, un documento con macros marcado como peligroso y el proyecto a la vista bajo la barra superior" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/program.png" alt="Proyecto de la suite: su G-code, con las líneas contadas, las temperaturas y los movimientos comprobados con la impresora, una orden que actúa sobre la máquina señalada y una capa dibujada desde arriba" width="100%">
</p>

<p align="center">
  <img src="images/layouts/prepare.svg" alt="Espacio Preparar: la barra de menús arriba; los ajustes de impresión y los materiales como pestañas a la izquierda, la vista 3D en el centro sobre la consola y el G-code, y los objetos y la impresora como pestañas a la derecha." width="100%">
</p>

<p align="center">
  <img src="images/layouts/review.svg" alt="Espacio Revisar: la vista 3D y la vista previa de capas como pestañas, con la leyenda del G-code sobre los ajustes de impresión a la derecha." width="100%">
</p>

<p align="center">
  <img src="images/layouts/run.svg" alt="Espacio Ejecutar: el dispositivo (el servidor y sus máquinas), el estado de la máquina y la cola, uno junto a otro." width="100%">
</p>

<p align="center">
  <img src="images/layouts/setup.svg" alt="Espacio Ajustes: el proyecto y los ajustes de la ventana con los adjuntos en una segunda pestaña, y la consola debajo." width="100%">
</p>

<p align="center">
  <img src="images/layouts/compact.svg" alt="Espacio Compacto: un solo grupo de pestañas, la vista 3D y los ajustes de impresión." width="100%">
</p>

Dibujos de la disposición de fábrica de cada espacio de trabajo, hechos desde el modelo de la ventana (`cargo run --example workspace_pictures`): la barra de menús y los grupos de paneles con sus pestañas. Las fotografías y los dibujos los renueva el flujo `Window pictures`.

## ✨ Funciones

* **Un límite es un rechazo:** una temperatura o un movimiento no permitidos son un error que nombra el valor y el límite, nunca un valor recortado para que quepa; los escritores, los controladores y el comprobador lo cumplen.
* **Nada arranca solo:** las peticiones a la cola del servidor dicen `auto_start: false` y piden confirmación; el G-code directo está apagado por defecto y, encendido, va línea a línea con los mismos límites.
* **Un estado para todos los protocolos:** quince estados normalizados, temperaturas, trabajo y alertas, con el texto original de la impresora aparte, de modo que el resto del programa habla un solo idioma.
* **Simuladores para las pruebas:** cada protocolo tiene un simulador en memoria con fallos a demanda (sin conexión, tiempo agotado, 503), así que reintentos, rechazos y paradas se prueban sin red.
* **Una ventana al estilo de un laminador:** cinco espacios de trabajo (Preparar, Revisar, Ejecutar, Configurar y Compacto) en el marco acoplable de la suite; paneles de impresora, filamento y proceso; una vista 3D de la cama con las piezas como sólidos sombreados; los números de cada pieza (colocar, girar, tamaño), orientar solo y organizar; laminado en segundo plano con las estimaciones abajo; un aspecto oscuro y uno claro. Los paneles se pueden quitar, poner, mover, agrupar en pestañas, flotar y plegar, la disposición se guarda en el archivo de ajustes y una barra de menús trae Archivo, Editar, Ver, Herramientas, Ventana y Ayuda. La lógica se prueba sin pantalla; la ventana en sí no la ha visto una persona en una pantalla.
* **Sala limpia y arte propio:** escrito con protocolos públicos, manuales y hechos; sin código, textos, iconos ni archivos de perfil de otro laminador; cada perfil dice `verified = false` hasta que se prueba.
* **Ocho idiomas:** los textos del programa y la documentación existen en inglés, español, alemán, francés, italiano, japonés, chino y portugués de Portugal.
* **Sin código `unsafe`:** `#![forbid(unsafe_code)]` en cada crate.
* **Del modelo al archivo de la impresora:** la pieza se puede girar, escalar y copiar en la cama, cambiar ajustes sueltos, elegir un proceso de partida y añadir su propio G-code de inicio y de fin; lo que se limita por la impresora se dice con su motivo. Para una impresora Bambu un nombre terminado en `.gcode.3mf` escribe el paquete (G-code, suma de comprobación, imagen, cifras), que `project` comprueba y abre. Ninguna impresora ha recibido uno: el fabricante no publica todo su formato.
* **Proyecto de la suite (`.eh3d`) con adjuntos:** un solo archivo con una rama por cada programa de la suite, del que este programa escribe solo `3dp/`: las piezas con su colocación, los ajustes del laminado, la impresora, el filamento y el G-code del laminado. Está en Archivo > Proyecto de la suite y en la orden `project`: abrir, guardar, guardar como, importar un modelo o un programa conservando el original con un informe, tomar un modelo de otra rama con una referencia que avisa cuando cambia su origen y extraer una rama; antes de una escritura que quitaría una firma o cambiaría algo no leído aquí se pregunta, y no se escribe encima de un proyecto que otro programa haya guardado entretanto. El panel «Adjuntos» guarda dentro del archivo hojas de datos, manuales, documentos y otros proyectos y los muestra (páginas PDF con la biblioteca PDFium del paquete, imágenes, texto y el texto de documentos de ofimática); los programas, guiones, archivos con macros, archivos comprimidos y tipos desconocidos preguntan antes de salir del proyecto, nada se ejecuta y nada se descarga. El proyecto guarda además su G-code de inicio y de fin y su perfil de proceso: la ventana muestra qué cambian frente a lo que usted tiene y solo los usa si usted acepta; `slice` los usa e imprime las diferencias (`--no-project-extras` los deja fuera). El G-code de un proyecto se muestra, con sus temperaturas comparadas con los límites de la impresora (la orden `project open` hace lo mismo), y no se carga en el plan; nada se envía a una impresora. No probado en pantalla por una persona. Sus capas se pueden dibujar una a una, cada movimiento se comprueba contra el volumen de impresión y se enumeran las órdenes que actúan sobre la propia máquina (también `project layers` y `check-profile --gcode`). Un proyecto puede guardar su perfil de impresora, que solo puede bajar los límites y el volumen.
* **Ajustes de calidad más finos:** paredes más lentas y ventiladas donde quedan en voladizo, capas de interfaz de soporte, temperaturas de la primera capa, solape del relleno, la pared exterior primero, costura en la esquina más viva, retracción solo al cruzar paredes, limpieza al retraer, pausas antes de las capas que elija, marcas de progreso y una longitud mínima de la falda; están en el archivo de ajustes y en la sección «Calidad» de la ventana. Todos están apagados si no los pide, salvo las marcas de progreso, y no se ha impreso nada con ninguno.
* **Una impresora Bambu Lab sin servidor:** con `bambu_direct = on`, la dirección y el número de serie, el programa habla con la impresora en modo LAN. El certificado queda fijado por su huella (o recordado en la primera conexión, si lo activa) y el código de acceso vive en el llavero del sistema. Parar, pausar y la luz están siempre; calentar, mover, extruir e iniciar un trabajo están apagados hasta que active cada uno, y cada una de esas órdenes se confirma y se rechaza mientras hay un trabajo en marcha (apagar un calentador no se rechaza). Probado solo contra un simulador, nunca contra una impresora real. La ventana y la línea de comandos también suben un archivo y toman una imagen de la cámara; la subida está apagada hasta que la active y pregunta cada vez, y tras enviar un `.3mf` la ventana ofrece las placas que llevan G-code.
* **Una cinta por tareas:** cuatro vistas (Preparar, Vista previa, Impresora y Proyecto) con texto en cada botón y dibujos propios; un botón solo aparece cuando se puede usar, lo que aún no existe se lista aparte y desactivado, y el paro es siempre lo primero.
* **Varios materiales, colisiones por forma y otros programas:** `slice --tools` lamina con un filamento del catálogo por herramienta, una torre de purga y, para un cambiador de herramientas, los desplazamientos de los cabezales (las mismas cuatro líneas están en el panel Materiales de la ventana), y el paquete lista un filamento por herramienta; `check-sequence` pone el cabezal y el pórtico frente a las alturas de las piezas ya terminadas; `export-project` escribe el modelo con los ajustes del trabajo como proyecto de la familia Prusa o de la familia Orca. Nada de esto se ha probado en una impresora ni se ha abierto en esos programas.
* **Sus impresoras en una sola vista:** nombre en el archivo de ajustes sus impresoras Moonraker, OctoPrint, PrusaLink (Digest o clave de API) y Duet, y `my-printers status`, o la pestaña Dispositivo de la ventana, las muestra junto a las máquinas del servidor. Desde la línea de órdenes, `status` termina con 1 cuando no contesta ninguna impresora de la lista. Está apagado hasta poner `myprinters_network = on`; las órdenes de la línea de órdenes (pausar, reanudar, cancelar, parar, iniciar, enviar un G-code comprobado) están apagadas hasta `myprinters_orders = on` y cada una necesita `--yes`. Las claves quedan en el llavero del sistema o en `EH3D_PRINTER_KEY_N`, nunca en un archivo. Probado solo contra servidores de pruebas, nunca en una impresora real. Una dirección `https://` solo se lee con `myprinters_tls = on` (apagado de serie) y solo hacia el certificado escrito en `myprinter_N_fingerprint`; `my-printers fingerprint N` lo muestra para que lo compare. La pestaña Dispositivo puede además seguir en continuo una impresora por el WebSocket seguro, el enlace directo con una Bambu lista sus archivos y lee las placas de un paquete (`bambu_allow_files_read`, apagado de serie, solo lectura), la sección de varios materiales admite un archivo de pintura del modelo y un proyecto guarda sus propios perfiles de filamento y de proceso. Cuando un proyecto trae un filamento con el nombre de uno de la base de datos y otros valores, se enseñan las diferencias y usted elige cuál usar (en la ventana, o `project open --filament-choice database|project`); sin preguntas se usa el de la base de datos y se avisa. `slice` también acepta un proyecto (`slice FILE.eh3d`) y usa su filamento con la misma regla. Su elección queda guardada en el proyecto y solo se le vuelve a preguntar si los valores cambian.

## 🔒 Seguridad y protección

| Amenaza | Defensa |
|---|---|
| Un archivo de modelo dañado, cortado u hostil | los tamaños se comprueban antes de reservar nada; los triángulos, los vértices, la extensión, las entradas de un paquete ZIP y lo que se descomprimen están limitados, y una bomba se rechaza; las pruebas de fuzzing cortan archivos válidos en cada posición y meten basura, y ninguna debe entrar en pánico |
| Un paquete con una sorpresa dentro (una pieza negativa, un objeto que se contiene a sí mismo, demasiados componentes, entidades declaradas) | se nombra y se rechaza, nunca se salta; una entidad XML declarada es un error |
| Una temperatura por encima de lo que permite el modelo | se rechaza con el valor y el límite; nunca se recorta al límite; la misma regla en los escritores, los controladores y el comprobador |
| Una línea de G-code directo que se salte los límites | apagado por defecto; línea a línea; comprobada con los mismos límites que todo lo demás |
| Un nombre de archivo o un id que entra en una ruta o una orden | sin carpetas, sin `..`, sin caracteres de control, solo extensiones conocidas, codificación porcentual de lo que va a una ruta |
| El token del servidor o la clave de una impresora en un registro o en una pantalla | guardado en un tipo que imprime `***`; los ajustes se muestran con el token oculto |
| Una cola que arranque un trabajo por sí sola | las peticiones dicen `auto_start: false` y piden confirmación; que el servidor pueda arrancar trabajos por su cuenta es política del servidor |
| Una red inestable | solo se reintenta donde nada podría ocurrir dos veces: una conexión rechazada se reintenta para cualquier petición, un tiempo agotado solo para las que pueden enviarse otra vez, nunca para un POST |
| Uso inseguro de memoria | Rust seguro y simple con `forbid(unsafe_code)` |
| Una orden a una impresora suya que nadie quería dar, o su clave en un archivo o enviada a otra dirección | la lectura y las órdenes están apagadas de serie; cada orden necesita `--yes` y un estado que la admita; el archivo enviado se comprueba contra los límites del perfil; ninguna orden fija una temperatura ni mueve un eje por sí sola; la clave nunca está en un archivo y se guarda en el llavero para una familia y una dirección. El enlace es HTTP sin cifrar: cualquiera en la misma red puede leerlo y cambiarlo |
| Una orden a la impresora que nadie quiso dar, u otro que responde en su dirección | el enlace directo está apagado; el certificado está fijado y otro no recibe ni un byte; calentar, mover, extruir e iniciar están apagados, se confirman uno a uno y se contrastan con el estado de la impresora; el código de acceso se queda en el llavero |

**Lo que no se defiende:** un programa escrito con limpieza no es un programa seguro de ejecutar. Los límites son los que declaran los fabricantes y no se han comprobado en una máquina; los controladores solo han conocido simuladores; no ha habido revisión independiente. Informa de una vulnerabilidad en privado (véase [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

Las bibliotecas son `p3dp_core`, `p3dp_formats`, `p3dp_profiles`, `p3dp_gcode`, `p3dp_link`, `p3dp_server_bridge`, `p3dp_slicer` y `p3dp_viewer`; el programa es la biblioteca `eh3d_phoenix_3dp` y la línea de comandos `phoenix-3dp`. Cada orden imprime su resultado por la salida estándar y notifica un error por la salida de errores con un código de salida distinto de cero (1 si falla lo pedido, 2 si la orden está mal escrita). El único acceso a la red es el transporte de los controladores y del enlace con el servidor, y solo a una dirección que se da.

```text
phoenix-3dp printers [--vendor NAME] [--tech fdm|msla] [--search TEXT]
phoenix-3dp machines [--search TEXT]
phoenix-3dp machine ID [--nozzle MM] [--process draft|standard|fine|strong [--out FILE] [--force]]
phoenix-3dp import FILE.3mf|FILE.json|FILE.ini [--out SETTINGS] [--force]
phoenix-3dp info MODEL [--printer ID]
phoenix-3dp check-profile ID [--gcode FILE]
phoenix-3dp check-profile --file PROFILE [--gcode FILE]
phoenix-3dp check-profile ID|--file PROFILE --set "key=value;key=value" [--save FILE] [--force]
phoenix-3dp mesh FILE [--max-range MM] [--max-step MM] [--printer ID] [--strict] [--config FILE]
phoenix-3dp calibrate temperature-tower|pressure-advance|retraction|max-flow|flow|first-layer|acceleration|fan --printer ID [--start N] [--end N] [--steps N] [--layers N] [--out FILE.gcode] [--force] [--pick STEP [--save SETTINGS]] [--config FILE]
phoenix-3dp export-profile ID|FILE --target prusa-ini|orca-json [--kind printer|filament|process] [--out FILE] [--force]
phoenix-3dp export-project MODEL --target prusa-ini|orca-json --printer ID --out FILE.3mf [--filament ID] [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--name NAME] [--force]
phoenix-3dp link-state --family moonraker|octoprint|prusalink|duet --simulate [--live] [--steps N] [--lang CODE] [--config FILE]
phoenix-3dp server-events --simulate [--events N] [--lang CODE] [--config FILE]
phoenix-3dp my-printers list|status --config FILE [--lang CODE]
phoenix-3dp my-printers set-key|forget-key|fingerprint PRINTER --config FILE [--lang CODE]
phoenix-3dp my-printers pause|resume|cancel|stop PRINTER --config FILE [--yes]
phoenix-3dp my-printers start PRINTER FILE --config FILE [--yes]
phoenix-3dp my-printers upload PRINTER FILE.gcode [--start] --config FILE [--yes]
phoenix-3dp check-sequence MODEL --printer ID --copies N [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--turn DEG] [--scale PERCENT] [--collision-settings FILE] [--collision-set "key=value;key=value"] [--gap MM] [--find-gap]
phoenix-3dp bambu-state FILE|--simulate [--seed N] [--steps N] [--upto N] [--lang CODE] [--config FILE]
phoenix-3dp bambu-direct status|fingerprint|set-code|forget-code|forget-certificate --config FILE [--lang CODE]
phoenix-3dp bambu-direct stop|pause|resume|home|light on|off|move X|Y|Z MM|extrude MM|nozzle C|bed C|fan PERCENT|start PATH|start-project NAME [PLATE] --config FILE [--yes]
phoenix-3dp bambu-direct upload FILE.3mf|FILE.gcode --config FILE [--yes]
phoenix-3dp bambu-direct files|fetch NAME.3mf|NAME.gcode FILE --config FILE [--yes]
phoenix-3dp bambu-direct camera PICTURE.jpg [COUNT] --config FILE
phoenix-3dp wss fingerprint|forget --config FILE [--lang CODE]
phoenix-3dp wss remember FINGERPRINT --config FILE [--lang CODE]
phoenix-3dp wss follow [--updates N] --config FILE [--lang CODE]
phoenix-3dp convert IN OUT [--printer ID] [--plate N] [--force]
phoenix-3dp filaments [--printer ID] [--nozzle MM] [--hardened]
phoenix-3dp resins [--kind KIND] [--printer ID] [--part-ml ML]
phoenix-3dp fit MODEL --printer ID [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE]
phoenix-3dp slice MODEL|FILE.eh3d --printer ID [--filament-choice database|project] [--no-ask] [--no-project-extras] [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE] [--tools ID[:RRGGBB],... [--changes LAYER:TOOL,HEIGHTmm:TOOL] [--multi-settings FILE] [--multi-set "key=value;key=value"] [--head-offsets "tool_1 = X, Y, Z"] [--paint FILE]] [--report] [--out FILE.gcode|FILE.gcode.3mf] [--save-settings FILE] [--force]
phoenix-3dp project FILE.3mf|FILE.bgcode|FILE.gcode|FILE.sl1|FILE.goo|FILE.cbddlp|FILE.ctb [--thumbnail FILE] [--extract-gcode FILE] [--paint FILE [--plate N]] [--force] [--bottom-layers N] [--lift MM] [--light-power MW]
phoenix-3dp project list FILE.eh3d [--json]
phoenix-3dp project save FILE.eh3d [--model MODEL] [--settings FILE] [--printer ID] [--filament ID] [--gcode FILE.gcode] [--start-gcode FILE] [--end-gcode FILE] [--printer-file PROFILE] [--filament-file PROFILE] [--process-file SETTINGS] [--name NAME] [--id ID]
phoenix-3dp project layers FILE.eh3d [--layer N] [--printer ID]
phoenix-3dp project import FILE.eh3d MODEL|FILE.gcode [--printer ID] [--name NAME] [--id ID] [--strict]
phoenix-3dp project open FILE.eh3d [--into DIR] [--printer ID] [--filament-choice database|project] [--no-ask] [--strict] | take FILE.eh3d BRANCH NAME [--printer ID] [--strict] | extract FILE.eh3d BRANCH DIR
phoenix-3dp settings [--search TEXT] [--settings FILE]
phoenix-3dp help [COMMAND]
phoenix-3dp version
phoenix-3dp gui [SETTINGS] [--open MODEL] [--printer ID] [--shot FILE.png [--window TAB] [--size WxH] [--slice] [--demo] [--peek]]  the window (a build with --features gui)
```

## ⚙️ Configuración

Los ajustes son un archivo de líneas `clave = valor` (`--config ARCHIVO`): los límites de los lectores (`limit_*`), el enlace con el servidor (`server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries`, `server_mdns`, `server_max_answer_mib`), `direct_mode` (autónomo, apagado por defecto), `lang` y `default_printer`, los precios (`price_filament_per_kg`, `price_resin_per_litre`, `resin_waste_percent`), el informe (`report_slowest_layers`, `report_short_layer_s`), la cola (`queue_refuse_duplicates`, `queue_max_waiting`) y hasta dónde se busca en un G-code normal (`limit_gcode_head_kib`, `limit_gcode_tail_kib`, `limit_gcode_thumbnails`), los límites del mapa de la cama que juzga `mesh` (`mesh_max_range_mm`, `mesh_max_step_mm`, `mesh_limits_<id de impresora> = RANGO,SALTO` para una impresora, y `mesh_strict`: desactivado, superar un límite es un aviso; activado, un fallo). Un perfil de impresora es otro archivo del mismo tipo (`examples/my-printer.cfg`). Una clave desconocida o un valor fuera de rango es un error que nombra su línea; todos los valores por defecto son conservadores. Véase `examples/phoenix-3dp.cfg`. La ventana guarda sus propias elecciones en el mismo archivo: `theme` (`dark` o `light`), `grid_mm`, `arrange_gap_mm`, `arrange_on_add`, `ui_hints`, `canvas` (`lines` o `wgpu`: con qué se dibujan las capas de la vista previa, desde el próximo arranque), `peek_wall_alpha` (cuán opacas son las paredes de la vista previa al mirar dentro), la disposición de los paneles en líneas que empiezan por `dock.` y, por cada impresora cuyos límites de temperatura se cambiaron, `printer_limits_<id>`. Los límites de los adjuntos de un proyecto son `attachments.max_mb` (el mayor archivo que se adjunta o se saca, 1024) y `viewer.max_attachment_mb`, `viewer.max_pdf_mb`, `viewer.max_image_mb`, `viewer.max_text_mb`, `viewer.max_office_mb` y `viewer.max_preview_mb` (lo que se muestra dentro), cada uno un número entero de 1 a 4096. La clave de este puesto (`server_station_key`, solo escritura, en la sección Servidor) va con el inicio de sesión para que el servidor lo cuente como hecho en el taller; a una dirección `https://` solo se conecta con el certificado del servidor anclado por su huella (`server_tls_pin`; `server_tls_pinning = off` acepta cualquier certificado, solo para banco). El token del servidor se guarda en el llavero del sistema (Administrador de credenciales de Windows, llavero de macOS o Secret Service), no en el archivo de ajustes; un token que esté en el archivo se traslada allí la primera vez. Sin llavero se queda en el archivo, legible solo por su dueño, con un aviso (`server_token_keychain = off` lo deja en el archivo). El enlace directo con una impresora Bambu Lab tiene sus propias claves, todas apagadas o conservadoras de serie: `bambu_direct`, `bambu_host`, `bambu_serial`, `bambu_port`, `bambu_fingerprint`, `bambu_remember_certificate`, `bambu_timeout_s`, `bambu_refresh_s`, `bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start`, `bambu_max_move_mm`, `bambu_max_extrude_mm`, `bambu_max_nozzle_c`, `bambu_max_bed_c`, `bambu_min_extrude_c`, `bambu_allow_upload`, `bambu_ftps_port`, `bambu_upload_timeout_s`, `bambu_max_upload_mb`, `bambu_camera_port`. El código de acceso nunca es una de ellas.  El WebSocket seguro (`wss://`) hacia una impresora Moonraker u OctoPrint tiene `wss_link`, `wss_family`, `wss_host`, `wss_port`, `wss_path`, `wss_fingerprint` y `wss_timeout_s`: está desactivado de serie, solo se conecta al certificado cuya huella está escrita y nunca sin ella. La orden `wss` y la sección «Enlace seguro» de la pestaña Dispositivo lo usan: el certificado de un primer uso se muestra y solo se recuerda cuando usted devuelve su huella (o marca que la ha comparado), nunca se pone otro encima, y la clave de API llega por la variable `EH3D_WSS_API_KEY` o se escribe para esa ejecución y no se guarda. Las calibraciones guiadas tienen sus propias claves, con cifras prudentes para una boquilla de 0,4 mm y PLA: `calibration_nozzle_mm`, `calibration_layer_mm`, `calibration_filament_mm`, `calibration_nozzle_c`, `calibration_bed_c`, `calibration_speed_mm_s`, `calibration_fan_pct`, `calibration_max_flow_mm3_s`, `calibration_max_retract_mm`, `calibration_max_accel_mm_s2`, `calibration_tower_mm`; `toolset_max_offset_mm` es el mayor desplazamiento de un cabezal de un cambiador que se acepta (40). `collision_settings` nombra el archivo de ajustes de la comprobación del orden de impresión de las piezas (las cifras del cabezal y del pórtico; vacío: valores prudentes que no son de un fabricante). Las impresoras que lee usted mismo tienen sus claves: `myprinters_network` y `myprinters_orders`, `myprinters_tls` (ambas apagadas) y, para cada impresora N de 1 a 32, `myprinter_N_name`, `myprinter_N_family` (`moonraker`, `octoprint`, `prusalink` o `duet`), `myprinter_N_address`, `myprinter_N_fingerprint`, `myprinter_N_profile` (necesaria para enviar archivos) y, en PrusaLink, `myprinter_N_auth` (`digest` o `key`) y `myprinter_N_user`.

Cerrar la ventana (la X o Salir) con la boquilla o la cama de la impresora del enlace directo encendida pregunta antes: parar y salir (se apagan los dos calentadores y la ventana se cierra cuando la impresora lo confirma, esperando `leave_stop_wait` segundos, 10 si no se escribe, de 1 a 600) o seguir trabajando; sin esa confirmación ofrece reintentar, seguir o salir sin ella. Con una impresión en marcha en la impresora (preparando, imprimiendo o en pausa), la ventana avisa de que la impresión sigue en la impresora al cerrarla: cerrar o seguir trabajando; no se para nada ni se ofrece pararla. Un trabajo del servidor EH3D sigue y no se pregunta. Probado solo contra la impresora simulada.

## 🚀 Inicio rápido

Necesitas una cadena de herramientas de Rust estable (1.88 o posterior). Clona antes EH3D-COMMON junto a este repositorio: de allí se toma el cliente común del servidor.

```bash
cargo build --release
cargo test --workspace
cargo test --features gui
cargo run --release -- printers --search bambu
cargo run --release -- info examples/cube-20mm.stl --printer bambu-lab-a1
cargo run --release -- check-profile --file examples/my-printer.cfg --gcode examples/job-too-hot.gcode
cargo run --release -- convert examples/cube-20mm.stl cube.3mf --printer prusa-mk4s
cargo run --release --features gui -- gui   # the window
```

En la ventana, las entradas de los menús sin línea `key_` toman sus teclas de las líneas `key.<entrada> = <atajo>` o `none` del archivo de ajustes, por ejemplo `key.edit.orient = Ctrl+F5`; una línea que tome una tecla ya en uso, que se pueda escribir en un cuadro de texto o que use Escape, Intro o Ctrl+A se rechaza y la barra de estado dice por qué. Un proyecto 3MF o un archivo G-code escrito por la ventana y cambiado después por otro programa no se sobrescribe sin una segunda orden. **Herramientas > Avisarme de versiones nuevas** (apagado hasta que lo active) pregunta a GitHub como mucho una vez al día por la última release y comprueba su registro firmado; no descarga ni instala nada y no envía nada sobre usted ni sobre sus archivos.

## 🧪 Pruebas

La suite tiene 1861 pruebas (`cargo test --workspace` + `cargo test --features gui`, ejecutadas en Windows y Linux en la CI), con semilla fija donde hay azar. Comprueban los casos normales, los casos límite y las entradas dañadas: archivos cortados, basura y cabeceras hostiles nunca entran en pánico, y ninguna temperatura de ninguna impresora del catálogo supera su límite. La CI también ejecuta `cargo fmt --all --check`, `cargo clippy` con advertencias como errores y `python -I tools/ci_validate.py`.

## 🏗️ Compilación y publicación

La versión vive en `Cargo.toml` y en `eh3d.project.json`; cada versión tiene su entrada en [CHANGELOG.md](CHANGELOG.md). `build.bat` / `build.sh` compilan el programa, `test.bat` / `test.sh` ejecutan las pruebas y `run.bat` / `run.sh` lo ejecutan con una muestra. Las versiones se publican en GitHub con programas ya hechos para Windows (64 y 32 bits), Linux (64 bits) y macOS (Apple silicon e Intel): cada paquete, `phoenix-3dp-<versión>-<sistema>.zip` o `.tar.gz`, viene con sus archivos `.sha256` y `.sig`. Los paquetes llevan junto al programa la biblioteca PDF del visor de adjuntos (PDFium) con sus licencias, y sus avisos.

## 📂 Estructura del repositorio

<p align="center">
  <img src="images/repository-structure.svg" alt="Estructura del repositorio EH3D-PHOENIX-3DP" width="100%">
</p>

<details>
<summary>Versión en texto del árbol</summary>

```text
EH3D-PHOENIX-3DP/
├── crates/
│   ├── p3dp-core/                               unidades, malla y sus comprobaciones, límites, JSON, ajustes
│   ├── p3dp-formats/                            lectores de STL, OBJ, 3MF, proyectos, bgcode, comentarios de G-code y resina; escritores, ZIP, PNG
│   ├── p3dp-profiles/                           impresoras con hechos públicos, filamentos, resinas, el archivo de perfil y sus ediciones
│   ├── p3dp-gcode/                              escritores de G-code de cuatro dialectos, el comprobador
│   ├── p3dp-link/                               controladores, estado normalizado, TCP, simuladores, Bambu LAN y sus órdenes
│   ├── p3dp-tls/                                el TLS del enlace directo con la impresora
│   ├── p3dp-server-bridge/                      ajustes del enlace con el servidor, cliente del complemento, reglas y tablero de la cola
│   ├── p3dp-slicer/                             el laminador: capas, perímetros, relleno, puentes, soportes, falda, borde, balsa, G-code
│   └── p3dp-viewer/                             el modelo del visor 3D: cámara, selección, capas, desplazamientos
├── src/
│   ├── lib.rs                                   la biblioteca del programa: lo que usan la línea de comandos y la ventana
│   ├── main.rs                                  la línea de comandos y el arranque de la ventana
│   ├── cli.rs                                   las órdenes: printers, info, check-profile, convert, filaments, resins, slice, project, version
│   ├── eh3dfile.rs                              la rama 3dp/ de un proyecto de la suite
│   ├── eh3dcli.rs                               las órdenes de un proyecto de la suite
│   ├── gui/suite.rs                             la ventana del proyecto de la suite
│   ├── app_state.rs                             el estado de la ventana sin ventana: pestañas, impresora, modelo, informes, dispositivo simulado
│   ├── bambu_view.rs                            paneles de solo lectura de Bambu Lab: estado, temperaturas, AMS, errores
│   ├── hms_plain.rs                             los códigos de salud de una Bambu Lab en palabras claras
│   ├── bambu_files.rs                           la subida y la cámara del enlace directo para la ventana, cada una en su hilo
│   ├── wss_link.rs                              ajustes del WebSocket seguro y primer uso de un certificado
│   ├── wss_cli.rs                               la orden wss
│   ├── wss_view.rs                              lo que la ventana hace con el enlace seguro
│   ├── wss_words.rs                             textos del enlace seguro en ocho idiomas
│   ├── my_printers.rs                           sus impresoras: ajustes, claves, vista única y órdenes confirmadas
│   ├── mine_cli.rs                              la orden my-printers
│   ├── mine_words.rs                            los textos de sus impresoras en ocho idiomas
│   ├── gui/fleet.rs                             la vista única de todas las impresoras en la ventana
│   ├── ribbon.rs                                lo que contiene la cinta de la ventana
│   ├── glyphs.rs                                los dibujos de los botones
│   ├── config.rs                                el archivo de ajustes: límites, enlace con el servidor, idioma, impresora por defecto, precios, informe y cola
│   ├── demo.rs                                  el modelo de demostración para las capturas: una copa torneada a partir de unos radios
│   ├── device.rs                                las impresoras del servidor, la cola y sus reglas, un inicio confirmado, la parada de emergencia
│   ├── i18n.rs                                  los textos del programa en los ocho idiomas
│   ├── keys.rs                                  los atajos de teclado: el esquema de la familia, uno propio y los cambios
│   ├── lists.rs                                 las listas de impresoras y de filamentos con sus filtros
│   ├── limits_ui.rs                             editar y guardar los límites de temperatura de una impresora, con los avisos de una edición
│   ├── look.rs                                  los colores, la marca y los dibujos de la ventana y su disposición según el tamaño
│   ├── objects.rs                               las piezas en la cama: colocar, girar, escalar, orientar solo, organizar, solapes
│   ├── outside.rs                               los archivos escritos por la ventana y cambiados por otro programa
│   ├── panels.rs                                los paneles, espacios de trabajo y menús de la ventana como datos
│   ├── preflight.rs                             qué mirar antes de imprimir, según la base de materiales
│   ├── preview.rs                               laminar desde la ventana, el deslizador de capas, el plan en pantalla, el informe
│   ├── project.rs                               el proyecto: un modelo y su impresora en el paquete 3MF propio
│   ├── report.rs                                las palabras de los informes: laminado, resina, miniaturas y ediciones de perfil, en los ocho idiomas
│   ├── server_ui.rs                             los ajustes del servidor, el estado del enlace y el inicio de sesión, sobre el panel de la suite
│   ├── shade.rs                                 el aspecto sólido de la vista 3D: polígonos sombreados, la cama, las vistas estándar y la selección
│   ├── shot.rs                                  el modo de imagen de la ventana (--shot) y el archivo PNG que escribe
│   ├── slice_job.rs                             laminar en segundo plano y la estimación de la barra de progreso
│   ├── studio.rs                                la mesa de trabajo de Preparar: piezas, cámara, laminado en segundo plano, estimaciones
│   ├── userkeys.rs                              las teclas que la persona da a las demás entradas de los menús
│   ├── view.rs                                  la cámara orbital que convierte una malla en líneas para la vista previa
│   └── gui.rs                                   la ventana (egui, característica gui): barras, paneles y vista 3D; transmite lo que hace la persona
├── tests/
│   ├── end_to_end.rs                            pruebas de un modelo a un programa a una impresora simulada
│   ├── bambu_direct.rs                          el enlace directo contra una impresora simulada por TLS
│   ├── bambu_upload.rs                          la subida, el inicio de un proyecto y la cámara contra una impresora simulada por TLS
│   ├── wss_link.rs                              el enlace seguro contra un servidor con TLS en este equipo
│   ├── my_printers.rs                           sus impresoras contra servidores de prueba en este equipo
│   ├── eh3dfile.rs                              pruebas del proyecto de la suite
│   ├── examples.rs                              pruebas de que los archivos de examples/ funcionan con las órdenes
│   ├── fuzz.rs                                  pruebas de fuzzing con semilla fija: archivos cortados, dañados y hostiles
│   ├── readme.rs                                pruebas de que los README dicen la verdad: el número de pruebas y las órdenes
│   ├── safety.rs                                pruebas de que ninguna temperatura de ninguna impresora del catálogo supera su límite
│   └── reqs.rs                                  pruebas del registro de requisitos
├── examples/
│   ├── cube-20mm.stl                            un cubo de 20 mm como STL de texto
│   ├── cube-20mm.obj                            el mismo cubo como OBJ
│   ├── phoenix-3dp.cfg                          el archivo de ajustes con todas las claves y su valor por defecto
│   ├── my-printer.cfg                           un perfil de impresora escrito a mano (una máquina Klipper)
│   ├── job-safe.gcode                           un programa que respeta los límites de ese perfil
│   ├── job-too-hot.gcode                        un programa que los supera en dos líneas
│   ├── start-prime-line.gcode                   un ejemplo de tus propias líneas de inicio
│   ├── end-park.gcode                           un ejemplo de tus propias líneas de fin
│   └── bambu-capture.json                       una captura de mensajes de una Bambu Lab, escrita a mano
├── docs/
│   ├── REQUIREMENTS.md                          el registro de requisitos: estado, evidencia y la prueba de cada uno
│   ├── SCOPE.md                                 para qué sirve, qué no hará y qué no decide nunca
│   ├── STATUS.md                                qué existe, qué falta y qué sigue abierto
│   ├── THREAT_MODEL.md                          el modelo de amenazas: qué se protege y de qué no se fía
│   ├── ARCHITECTURE.md                          el programa crate a crate
│   ├── ROADMAP.md                               los nueve pasos de la base a un programa completo
│   ├── NOT_YET.md                               lo que aún no está hecho y lo que necesita cada parte
│   ├── SERVER.md                                cómo encaja el programa con el servidor EH3D
│   ├── architecture.json                        datos de la imagen de Arquitectura
│   └── structure.json                           datos de la imagen de Estructura
├── tools/                                       comprobación del CI y del README y herramientas de imágenes
├── images/                                      icono y logotipos, banner, los dos diagramas y las imágenes de los espacios de trabajo
├── .github/                                     flujos de CI y de publicación, plantillas de incidencias y de pull requests
├── eh3d.project.json                            manifiesto: versión, función, madurez y orden de compilación
├── Cargo.toml                                   el espacio de trabajo y sus crates
├── rust-toolchain.toml                          la cadena de herramientas de Rust fijada
├── CHANGELOG.md                                 qué cambió en cada versión
├── AGENTS.md                                    las reglas para quien cambie el repositorio
├── SECURITY.md SUPPORT.md                       cómo informar de una vulnerabilidad y dónde preguntar
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   cómo contribuir, el código de conducta y la licencia
```

</details>

## 🗺️ Hoja de ruta y límites conocidos

**Límites conocidos hoy**

* El laminador es pequeño: los soportes son sencillos (rectos, o ramas en árbol con `support_style = tree`, nunca impresos; las capas de interfaz son solo líneas más juntas), los puentes no están afinados, varios materiales solo por altura (sin pintura de colores sobre una superficie), y ninguna impresión ha salido de él en una impresora.
* No se ha conectado ninguna impresora, ni siquiera la Bambu Lab A1 o la P1S; todos los perfiles dicen `verified = false`.
* El lector de 3MF toma la malla, los componentes y la extensión de producción, la pintura de triángulos enteros y las ranuras de filamento; las regiones como los modificadores y los bloqueadores de soportes se dejan fuera, y no se lee la pintura de una parte de un triángulo. Los proyectos de otros programas nunca se modifican.
* Los controladores de Moonraker y OctoPrint tienen un transporte HTTP simple, probado solo contra un puerto de este equipo y los simuladores; TLS solo para una dirección `https://` con el certificado fijado (`myprinters_tls`, apagado por defecto); el envío por WebSocket de Moonraker, el de SockJS de OctoPrint y el flujo de eventos del servidor solo han conocido servidores en memoria. El enlace Bambu, directo o por el servidor, solo ha visto simuladores: no se ha leído ni ordenado nada a una impresora real, su subida de archivos y su cámara también han visto solo ese simulador, y la nube de Bambu no forma parte de él.
* La ventana (cinco espacios de trabajo en el marco acoplable de la suite) no la ha visto una persona en una pantalla; las imágenes del README son dibujos hechos desde su modelo.

**Siguiente**

* H1: probar en una pantalla el dibujo con wgpu del visor 3D (se compila, desactivado por defecto) y la reparación de mallas.
* H2: un cubo de calibración impreso en una máquina real (el relleno en rejilla y giroide, las costuras, el ancho variable, los puentes y los soportes sencillos están escritos y probados con formas de semilla fija).
* H3: el editor de perfiles con herencia y la sincronización de perfiles con el servidor.
* H4 a H6: la altura de capa adaptativa, el resto de los ajustes de calidad, el relleno avanzado, la pintura de soportes, la prueba impresa de los soportes en árbol (se laminan con `support_style = tree`, desactivado por defecto), y la pintura de colores.
* H7: el empuje por WebSocket en una impresora real (escrito, probado solo contra servidores en memoria), la primera impresora real en el enlace directo Bambu, con su subida de archivos y su cámara (ambas escritas y probadas solo contra el simulador). Los controladores de PrusaLink y Duet están escritos y solo han conocido una impresora en memoria escrita en este repositorio.
* H8: perfiles con evidencia de máquinas reales (una Bambu Lab A1 y una P1S son las primeras previstas), las calibraciones guiadas impresas en una máquina real (el comando `calibrate` las escribe y ninguna se ha impreso) y una simulación de colisiones que mire las formas y no solo las cajas de las piezas (las placas y el orden de impresión de una pieza tras otra existen para las cajas). Todo el plan está en `docs/ROADMAP.md`.

## 🌍 Idiomas

El README y los textos existen en inglés, español, francés, italiano, alemán, chino, japonés y portugués de Portugal.

## 🔗 Proyectos relacionados

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): los crates compartidos, entre ellos el cliente común del servidor
* [EH3D-SERVER](https://github.com/JuanenRac/EH3D-SERVER): el servidor de la suite, donde se prevé que vivan las impresoras, la cola y los permisos
* [EH3D-STUDIO](https://github.com/JuanenRac/EH3D-STUDIO): el panel de configuración de la suite
* [EH3D-PHOENIX-LASER](https://github.com/JuanenRac/EH3D-PHOENIX-LASER): grabado y corte láser, el programa hermano de la misma familia
* [EH3D-PHOENIX-PNP](https://github.com/JuanenRac/EH3D-PHOENIX-PNP): pick and place, el programa hermano de la misma familia
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): el centro que encuentra y arranca los programas de la suite

## 📚 Documentación

* [Registro de cambios](CHANGELOG.md)
* [Alcance](docs/SCOPE.md): para qué sirve el programa, qué no hará y qué no decide nunca.
* [Requisitos](docs/REQUIREMENTS.md): el registro de capacidades, el estado de cada una y la prueba que la muestra.
* [Estado](docs/STATUS.md): qué existe, qué falta y qué sigue abierto.
* [Modelo de amenazas](docs/THREAT_MODEL.md): qué protege el programa, de qué no se fía y qué queda abierto.
* [Todavía no](docs/NOT_YET.md): buenas ideas que quedan fuera de esta versión.
* [Reglas para cambiar el repositorio](AGENTS.md): las reglas para quien cambie el repositorio.
* [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): Arquitectura del programa, crate a crate
* [docs/ROADMAP.md](docs/ROADMAP.md): Hoja de ruta: los nueve pasos de la base a un programa completo
* [docs/SERVER.md](docs/SERVER.md): Cómo encaja el programa con el servidor EH3D
* [docs/architecture.json](docs/architecture.json): Datos de las dos imágenes

## 🤝 Contribuir y comunidad

* Antes de una pull request ejecute `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y `python -I tools/ci_validate.py`: todo debe pasar. Véanse [CONTRIBUTING.md](CONTRIBUTING.md) y el [código de conducta](CODE_OF_CONDUCT.md).
* El README existe en ocho idiomas: un cambio de texto se hace en los ocho archivos, y las dos imágenes se dibujan desde `docs/architecture.json` y `docs/structure.json` con `tools/make_architecture.py` y `tools/make_structure.py`.
* Informe de una vulnerabilidad en privado: [SECURITY.md](SECURITY.md). Preguntas, ideas e informes: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENCIA

Software: GPL-3.0-or-later. Véase [LICENSE](LICENSE). Los diseños de hardware de la suite usan CERN OHL-S.
