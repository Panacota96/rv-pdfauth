> La versión de referencia es la inglesa ([quick-guide.md](quick-guide.md)); esta traducción la sigue.

# Guía rápida

RV PDFAuth busca señales de que un PDF se modificó después de guardarse por primera vez. Lee cada evidencia que se le
entrega (un archivo, una carpeta o una lista de archivos) sin cambiarla, calcula su hash, extrae cada revisión
guardada como un prefijo exacto en bytes del archivo, compara las revisiones consecutivas página por página (PDFium)
y revisa las fechas Info y XMP, las huellas de productor y de editor, las fuentes, las firmas y los permisos DocMDP,
los scripts, los adjuntos y el texto invisible. Cada PDF se analiza en un proceso de análisis separado. Escribe
informes para el perito y para el cliente, y registra cada acción en un log de auditoría encadenado por hashes. Sus
hallazgos son **señales, no veredictos**: cada uno dice lo que muestra y lo que no demuestra. Un PDF sin hallazgos no
queda probado como auténtico, y un hallazgo no prueba una falsificación ni muestra quién cambió el archivo ni por qué.
Esta página cubre las seis tareas habituales. La guía completa es [usage.es.md](usage.es.md), y todas las opciones
están en [usage-cli.md](usage-cli.md) (en inglés).

```mermaid
flowchart LR
    E[/"Evidencia PDF<br/>archivo, carpeta o lista"/] --> A["1 · analyze"]
    E --> AC["2 · analyze --case-dir"]
    A --> O[("rakvor-out/<br/>logs + informes")]
    AC --> C[("Carpeta del caso<br/>registro + log del caso + ejecuciones")]
    O --> VL["3 · verify-log"]
    C --> VC["4 · verify-case"]
    O -. "ejecución sin red" .-> TS["5 · timestamp"]
    TS --> VL
    K[/"PDF que usted creó<br/>con un editor"/] --> FP["6 · fingerprints learn"]
    FP -. "base local" .-> A
```

## Dos formas de usarlo

| Modo | Programa | Cuándo usarlo |
| --- | --- | --- |
| Aplicación de escritorio (GUI) | `rv-pdfauth-gui.exe` (menú Inicio: *RV PDFAuth*) | Windows 10/11. Elige la evidencia y las opciones en una sola ventana, pulsa **Iniciar revisión** y luego mira los cambios en el visor de revisiones. |
| Línea de comandos (CLI) | `rv-pdfauth.exe` | Scripts, lotes, los comandos de verificación (`verify-log`, `verify-case`, `timestamp`) y la base de huellas (`fingerprints`). |

Ambos usan el mismo motor. Con la misma evidencia y las mismas opciones dan los mismos hashes y hallazgos, y ambos
escriben los mismos archivos.

## Aplicación de escritorio: qué hace cada botón

No se escribe nada en el disco hasta que pulsa **Iniciar revisión**. Cada cambio que haga antes se guarda en memoria
y se escribe en el log de auditoría de la ejecución como una entrada `ui_*` cuando la ejecución empieza.

| Botón o casilla | Qué hace | Qué escribe |
| --- | --- | --- |
| **Agregar archivos…** | Abre el selector de archivos de Windows y agrega los archivos elegidos a la lista de evidencia. | `ui_input_added` (una por archivo) |
| **Agregar carpeta…** | Agrega una carpeta completa. | `ui_input_added` |
| **Agregar ruta** | Agrega la ruta escrita en el cuadro de al lado (pulsar Enter hace lo mismo). | `ui_input_added` |
| Arrastrar y soltar | Los archivos o carpetas soltados en la ventana se agregan a la lista de evidencia, como con **Agregar archivos…**. | `ui_input_added` |
| **x** (junto a una entrada) | Quita esa entrada de la lista de evidencia. | `ui_input_removed` |
| **Incluir subcarpetas** | Activada por defecto: las carpetas se leen con sus subcarpetas. | `ui_recursive_changed` |
| **Examinar…** junto a **Carpeta del caso** | Elige la carpeta compartida del caso. La carpeta de salida pasa a ser `<case>/runs/rv-pdfauth/<RUN-ID>` y ya no se puede editar. | `ui_case_dir_changed` |
| **Registrar primero la evidencia con RV HashInv** | Aparece cuando hay una carpeta del caso. Ejecuta rv-hashinv sobre la misma evidencia antes del análisis, para que el caso tenga su registro de evidencias (Tarea 2). La línea de al lado muestra la versión de rv-hashinv encontrada o, en rojo, por qué no se puede usar ninguna. | `ui_intake_changed` |
| **Extraer cada revisión (revisions/rev-NN.pdf)** | Activada por defecto. Escribe cada revisión guardada como un prefijo exacto en bytes de la evidencia. | `ui_extract_revisions_changed` |
| **Volcado de objetos (objects.json)** | Activada por defecto. Escribe el árbol de objetos de cada revisión. | `ui_objects_dump_changed` |
| **Comparación visual entre revisiones** | Activada por defecto. Renderiza las revisiones consecutivas con PDFium y escribe una imagen marcada por cada página cambiada. Sus selectores **PPP** y **Máx. páginas** fijan la resolución (110) y las páginas comparadas por par (50). | `ui_visual_diff_changed`, `ui_dpi_changed`, `ui_max_pages_changed` |
| **Extraer archivos e imágenes incrustados** | Activada por defecto. Copia los adjuntos y las imágenes de cada PDF en `embedded/`. | `ui_extract_embedded_changed` |
| **Límites del proceso de análisis** (selectores de tiempo y memoria) | Tiempo (120 s) y memoria (2048 MB) permitidos al proceso de análisis para un PDF. Si se superan, el PDF recibe `PARSER_FAILED` y la revisión continúa. | `ui_worker_timeout_changed`, `ui_worker_memory_changed` |
| **Todos los archivos** / **Solo archivos señalados** (Informes por archivo) | Informes por archivo para todos los archivos, o solo para los que tienen un hallazgo por encima de informativo. | `ui_item_reports_changed` |
| **Examinar…** junto a **Base de huellas adicional** | Elige una base de huellas adicional (`.json`, como la escribe `fingerprints export`), que se usa además de la incluida y de la local. | `ui_fingerprints_db_changed` |
| **Examinar…** junto a **Carpeta de salida** | Elige dónde se escriben `logs/` y `reports/` (por defecto `rakvor-out`). | Nada hasta la ejecución: la carpeta usada se registra en `environment.json` |
| **Perito** e **ID del caso** (campos de texto) | El nombre del perito (por defecto, su usuario de Windows) y una referencia de caso opcional. | Nada hasta la ejecución: el perito se escribe en cada entrada de auditoría y en cada informe, el ID del caso en los informes |
| **Sello de tiempo confiable** (casilla y dirección) | Activado por defecto. Pide a la autoridad RFC 3161 de esa dirección un sello de tiempo para el log de auditoría. | `ui_timestamp_changed` |
| **Examinar…** junto a **Certificado de firma (.p12/.pfx)** | Elige su certificado. Cada informe PDF se firma entonces con él. Escriba la **Contraseña del certificado** en el campo de debajo. La contraseña solo se guarda en memoria y nunca se registra. | `ui_signing_certificate_changed` (solo la ruta) |
| **Iniciar revisión** | Inicia la ejecución con los ajustes mostrados. | `ui_start_clicked` y luego toda la ejecución (ver [Dónde van las salidas](#dónde-van-las-salidas)) |
| **Cancelar** | Solicita detener el proceso. La admisión puede interrumpirse. PDFAuth comprueba la solicitud entre archivos y al calcular hashes. Solo durante la ejecución. El proceso puede acabar antes. Los informes pueden ser parciales. | Si se detecta `item_cancelled`, `run_cancelled` |
| **Abrir informe** | Abre el informe de estadísticas (`statistics.<LANG>.html`) de la ejecución terminada. | Nada |
| **Abrir carpeta de logs** | Abre la carpeta de logs de la ejecución. | Nada |
| **Abrir informe de hashes** | Tras una ejecución con **Registrar primero la evidencia con RV HashInv**: abre el informe de estadísticas de rv-hashinv. | Nada |
| **Revisar revisiones** (uno por fila de la tabla Resultados) | Abre el visor de revisiones sobre ese archivo (archivos con dos o más revisiones). | Nada: la visualización no se registra |
| **Volver a resultados** | Sale del visor de revisiones. | Nada |
| **-**, **+** y **Ajustar** (visor de revisiones) | Reducen, amplían y restablecen el zoom de las dos mitades de la imagen. La rueda del ratón también amplía y arrastrar desplaza. | Nada |
| **ID de evidencia** (panel de resultado) | Tras una ejecución en una carpeta del caso, lista el ID de evidencia de cada elemento (E0001…) y su control contra el registro. Solo lectura. | Nada |
| **Advertencias** (panel de resultado) | Lista los errores encontrados durante la ejecución. Solo lectura. | Nada aquí: la ejecución registra cada error como `item_error` |
| **Cómo usar** (barra superior, a la derecha) | Abre la ayuda de esta ventana: para qué sirve, los pasos, cada campo (obligatorio u opcional, valor por defecto, qué escribir, qué lo hace no válido) y lo que escribe. **Cerrar** o Escape la cierra; **Abrir la guía** abre esta página desde la carpeta de instalación. Los campos obligatorios llevan ` *` en la ventana, y cada campo muestra su significado al pasar el ratón. | `ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed` |

El sello de tiempo solo es cualificado en el sentido de eIDAS si la dirección de la TSA es la de un prestador
cualificado de servicios de confianza (QTSP) inscrito en una lista de confianza de la UE; la dirección por defecto
(DigiCert) no lo es.

Los selectores (algoritmos de hash, idioma de los informes, idioma de la interfaz, formato de custodia) también se
registran: `ui_hash_selection_changed`, `ui_language_changed`, `ui_interface_language_changed` y
`ui_jurisdiction_changed`. En el visor de revisiones, los selectores **Archivo**, **Revisiones** y **Página** y las
tarjetas de la línea de tiempo eligen lo que se muestra. El visor compara la imagen cargada solo si tiene un hash registrado utilizable. La coincidencia solo se refiere a esa imagen.

## Ayuda en la aplicación: los campos de la ventana

El mismo texto que el panel **Cómo usar**, generado desde `i18n/es.json` (sección `help`): una prueba falla si ambos difieren.

<!-- help:begin (generated from i18n help data: do not edit by hand) -->

### RV PDFAuth - Revisión

Busque indicios de cambios en PDF. Un hallazgo no demuestra falsificación ni su ausencia demuestra autenticidad.

1. Añada archivos o carpetas, arrástrelos aquí o use rutas del registro de un caso.
2. Elija uno o dos hashes. Revise los límites de comparación y la carpeta de salida.
3. Elija los idiomas de informe y la firma. Desmarcar el sellado solo evita la solicitud del sello. Para evitar también la búsqueda de actualizaciones, defina RV_NO_UPDATE_CHECK=1 antes de iniciar la aplicación.
4. Pulse Iniciar revisión. Revise los avisos y abra el informe o examine las revisiones.

| Campo (como se ve) | Qué significa | ¿Obligatorio? | Qué escribir | No es válido si |
| --- | --- | --- | --- | --- |
| **Idioma de la interfaz** | Cambia el idioma de la ventana y de la ayuda. | Opcional (por defecto: English) | English, Español, Français | - |
| **Agregar archivos…** | Añade archivos de evidencia a la lista. | Botón | Elija uno o varios archivos. | Se omiten las rutas repetidas. |
| **Agregar carpeta…** | Añade una carpeta de evidencias. | Botón | Elija una carpeta. | Se omiten las rutas repetidas. |
| **…o escriba / pegue una ruta y presione Enter** | Prepara una ruta. Pulse Intro para añadirla. | Opcional (por defecto: Vacío) | Archivo o carpeta | Se omiten las rutas vacías. |
| **Agregar ruta** | Añade la ruta sin espacios exteriores ni comillas dobles externas. | Botón | Pulsar | Se omiten las rutas repetidas. |
| **x** | Quita la fila de la lista. El archivo sigue en disco. | Botón | Pulsar | - |
| **Incluir subcarpetas** | Incluye subcarpetas al analizar carpetas. | Opcional (por defecto: Activado) | Marcar o desmarcar | - |
| **Carpeta del caso** | Vincula un caso compartido y fija el destino. Borre la ruta para desvincularlo. | Opcional (por defecto: Vacío salvo si se indica al inicio) | Ruta de carpeta | Un caso nuevo requiere un ID. Uno existente debe superar los controles. |
| **Examinar…** | Elige la carpeta compartida del caso. | Botón | Pulsar | - |
| **Registrar primero la evidencia con RV HashInv** | Ejecuta primero RV HashInv para registrar evidencias en el caso. | Opcional (por defecto: Desactivado) | Marcar o desmarcar | Requiere carpeta de caso, entradas explícitas y rv-hashinv disponible. |
| **2. Algoritmos de hash (elija 1 o 2)** | Calcula hashes de cada entrada legible. El caso puede ajustar la selección para compartir un algoritmo con el registro. | Obligatorio | 1 o 2 (inicialmente sha256) | No se puede quitar el último ni añadir un tercero. |
| **md5** | Incluye el hash md5. | Opcional (por defecto: Desactivado) | Marcar o desmarcar | Mantenga 1 o 2 seleccionados. |
| **sha1** | Incluye el hash sha1. | Opcional (por defecto: Desactivado) | Marcar o desmarcar | Mantenga 1 o 2 seleccionados. |
| **sha256** | Incluye el hash sha256. | Opcional (por defecto: Activado) | Marcar o desmarcar | Mantenga 1 o 2 seleccionados. |
| **sha512** | Incluye el hash sha512. | Opcional (por defecto: Desactivado) | Marcar o desmarcar | Mantenga 1 o 2 seleccionados. |
| **sha3-256** | Incluye el hash sha3-256. | Opcional (por defecto: Desactivado) | Marcar o desmarcar | Mantenga 1 o 2 seleccionados. |
| **blake3** | Incluye el hash blake3. | Opcional (por defecto: Desactivado) | Marcar o desmarcar | Mantenga 1 o 2 seleccionados. |
| **Extraer cada revisión (revisions/rev-NN.pdf)** | Guarda prefijos exactos de bytes en revisions/rev-NN.pdf. | Opcional (por defecto: Activado) | Marcar o desmarcar | Solo con varias revisiones y prefijos recuperables. |
| **Volcado de objetos (objects.json)** | Guarda el árbol de objetos PDF en objects.json. | Opcional (por defecto: Activado) | Marcar o desmarcar | - |
| **Comparación visual entre revisiones** | Compara revisiones consecutivas y guarda imágenes de páginas con cambios. | Opcional (por defecto: Activado) | Marcar o desmarcar | Requiere varias revisiones y renderizado correcto con PDFium. |
| **PPP** | Fija la resolución de renderizado. | Opcional (por defecto: 110) | 72, 96, 110, 150, 200, 300 | Requiere comparación visual activa. |
| **Máx. páginas** | Limita las páginas comunes comparadas por par. | Opcional (por defecto: 50) | 10, 25, 50, 100, 250, 500 | Requiere comparación visual activa. |
| **Extraer archivos e imágenes incrustados** | Guarda flujos disponibles de adjuntos e imágenes en embedded/. | Opcional (por defecto: Activado) | Marcar o desmarcar | - |
| **Tiempo máx. (s)** | Limita el tiempo del proceso por PDF en segundos. | Opcional (por defecto: 120) | 60, 120, 300, 600, 1800 | - |
| **Memoria (MB)** | Fija el límite de memoria por PDF en MB. | Opcional (por defecto: 2048) | 1024, 2048, 4096, 8192, 16384 | - |
| **Todos los archivos** | Solicita informes individuales de cada resultado. | Opcional (por defecto: Activado) | Seleccionar | - |
| **Solo archivos señalados** | Omite informes individuales salvo si un hallazgo supera el nivel informativo. Las estadísticas incluyen todos los resultados. | Opcional (por defecto: Desactivado) | Seleccionar | - |
| **Base de huellas adicional** | Añade huellas de editores a la comparación. | Opcional (por defecto: Vacío) | JSON (fingerprints export) | Si falta el archivo se detiene la ejecución. Solo una base cargada aporta huellas. |
| **Examinar…** | Elige una base adicional de huellas. | Botón | JSON | El archivo debe existir. |
| **Idioma de los informes** | Elige los idiomas de los informes independientemente de la ventana. | Opcional (por defecto: English) | English, Español, Français, Los tres (EN + ES + FR) | - |
| **Carpeta de salida** | Fija el destino fuera de un caso. Un caso lo asigna automáticamente. | Obligatorio | Ruta de carpeta (rakvor-out) | No puede estar vacío fuera de un caso. El destino debe permitir escritura. |
| **Examinar…** | Elige la carpeta de salida fuera de un caso. | Botón | Pulsar | - |
| **Perito** | Identifica al perito en informes y registro. | Opcional (por defecto: Usuario de Windows, también si se deja vacío) | Nombre | - |
| **ID del caso** | Identifica el caso en los informes. | Opcional (por defecto: Vacío (solo necesario para crear un caso)) | CASE-2026-014 | Si se indica, debe coincidir con el caso existente. |
| **Formato de custodia** | Elige el formulario de custodia. Un caso existente fija su jurisdicción. | Opcional (por defecto: Colombia (Fiscalía)) | Colombia (Fiscalía), Francia (scellé) | - |
| **Sello de tiempo confiable** | Solicita un sello RFC 3161 de la cabecera actual del registro antes de las estadísticas. Envía un hash por la red. | Opcional (por defecto: Activado) | Marcar o desmarcar | Un fallo genera un aviso. |
| **Sello de tiempo confiable** | Fija la dirección del servidor de sellado. | Opcional (por defecto: http://timestamp.digicert.com) | URL RFC 3161 | Solo activo con el sellado activado. |
| **Certificado de firma (.p12/.pfx)** | Indica el certificado y la clave privada para firmar informes PDF. El archivo debe contener una clave privada RSA. | Opcional (por defecto: Vacío) | PKCS#12 (.p12, .pfx) | Un certificado ausente o ilegible detiene la ejecución. |
| **Examinar…** | Elige el archivo de firma. | Botón | .p12, .pfx | El archivo debe existir. |
| **Contraseña del certificado** | Desbloquea el archivo de firma. La contraseña se oculta y se excluye del registro. | Opcional (por defecto: Vacío) | Contraseña PKCS#12 | Una contraseña incorrecta impide cargar el certificado. |
| **Iniciar revisión** | Inicia la revisión con los ajustes visibles. | Botón | Pulsar | Añada evidencias o elija un caso. Sin entradas, el registro aporta las rutas salvo si se activa la admisión. |
| **Cancelar** | Solicita detener el proceso. La admisión puede interrumpirse. PDFAuth comprueba la solicitud entre archivos y al calcular hashes. | Botón | Pulsar | Solo durante la ejecución. El proceso puede acabar antes. Los informes pueden ser parciales. |
| **ID de evidencia** | Muestra u oculta los ID del registro y los resultados de comparación. | Botón | Pulsar | Solo con resultados de caso. |
| **Abrir informe** | Abre statistics.LANG.html en el primer idioma de informe. | Botón | Pulsar | Requiere resultados. |
| **Abrir carpeta de logs** | Abre la carpeta de registros de esta ejecución. | Botón | Pulsar | Requiere resultados. |
| **Abrir informe de hashes** | Abre statistics.LANG.html de HashInv en el idioma seleccionado (EN para la opción de todos) o la carpeta si falta. | Botón | Pulsar | Requiere la carpeta de informes de admisión. |
| **Revisar revisiones** | Abre el visor de revisiones de esta fila. | Botón | Pulsar | Requiere varias revisiones o un par de revisiones. |
| **Advertencias** | Muestra u oculta avisos de ejecución. | Botón | Pulsar | Solo si hay avisos. |

Qué escribe y muestra:

- En la carpeta de salida: logs/RUN-ID/ y reports/RUN-ID/. En un caso: logs/ y reports/ en runs/rv-pdfauth/RUN-ID/.
- El análisis PDF se aplica a archivos con extensión .pdf o que empiezan por %PDF-. En un caso se comparan los elementos cuyo hash se obtuvo con el registro si se localiza una entrada.
- La carpeta de registros contiene audit.jsonl y su copia legible sin verificar audit.log. Un sello obtenido añade timestamp-NNNNN.tsr y .json.
- audit.jsonl registra hashes de environment.json y hashes.csv en la carpeta de registros, de informes generados y de archivos de análisis cuyo hash se pudo calcular.
- Los informes incluyen statistics.json y statistics.LANG.html/.pdf. Los informes individuales en items/NNNNN-nombre/ incluyen technical.json, summary.json, custody.json y sus versiones .LANG.html/.pdf. Custodia usa ES y EN para Colombia, FR y EN para Francia.
- Una verificación correcta de la cadena no detectó entradas editadas, eliminadas o reordenadas. Detectar truncamiento o reescritura total requiere una referencia externa.

### Visor de revisiones

Compare revisiones guardadas y lea los límites de cada hallazgo.

1. Elija un archivo y un par o pulse una tarjeta posterior a la primera.
2. Elija una página. En la imagen, use la rueda para ampliar y arrastre para mover ambas mitades.
3. Revise el estado del hash de la imagen y los hallazgos antes de volver a los resultados.

| Campo (como se ve) | Qué significa | ¿Obligatorio? | Qué escribir | No es válido si |
| --- | --- | --- | --- | --- |
| **Idioma de la interfaz** | Cambia el idioma de la ventana y de la ayuda. | Opcional (por defecto: English) | English, Español, Français | - |
| **Volver a resultados** | Vuelve a la lista de resultados. | Botón | Pulsar | - |
| **Archivo** | Elige un archivo con revisiones que comparar. | Opcional (por defecto: Fila seleccionada) | Seleccionar | - |
| **Revisiones** | Elige revisiones consecutivas. | Opcional (por defecto: Primero con cambios o primero disponible) | Seleccionar | - |
| **Página** | Elige una página comparada. Se restablecen el zoom y el desplazamiento. | Opcional (por defecto: Primera página con cambios o primera disponible) | Seleccionar | Vacío si no se compararon páginas. |
| **-** | Divide el zoom común por 1,25. | Botón | Pulsar | Mínimo 50% |
| **+** | Multiplica el zoom común por 1,25. | Botón | Pulsar | Máximo 1600% |
| **Ajustar** | Centra ambas mitades al 100% del tamaño ajustado. | Botón | Pulsar | - |
| **Línea de tiempo** | Elige el par que termina en esta revisión. | Botón | Pulse una tarjeta. | La primera tarjeta no tiene revisión anterior. |
| **Anterior** | Examine la revisión anterior. Ambas vistas se mueven juntas. | Opcional (por defecto: Centrada y ajustada) | Rueda para ampliar, arrastre para mover y doble clic para ajustar. | Requiere una imagen cargada con dos paneles. |
| **Actual** | Examine la revisión posterior. Ambas vistas se mueven juntas. | Opcional (por defecto: Centrada y ajustada) | Rueda para ampliar, arrastre para mover y doble clic para ajustar. | Requiere una imagen cargada con dos paneles. |

Qué escribe y muestra:

- La consulta no escribe informes. Una página con cambios puede tener un visual/rev-NN-vs-NN-page-NNN.png en la carpeta del elemento.
- El visor compara la imagen cargada solo si tiene un hash registrado utilizable. La coincidencia solo se refiere a esa imagen.

La evidencia nunca se modifica: las herramientas Rakvor solo la leen. Cada resultado es una señal, no un veredicto: dice lo que se observó, no lo que prueba.
<!-- help:end -->

## Tarea 1: Analizar un PDF o una carpeta

1. Compruebe la compilación una vez en este PC: `rv-pdfauth self-test` debe imprimir `PASS` para cada algoritmo
   (código de salida 0).
2. Ejecute el análisis sobre una copia verificada de la evidencia, nunca sobre el soporte original. Omita
   `--no-timestamp` cuando el PC pueda llegar a la TSA: la ejecución obtiene entonces también el sello de tiempo
   (`timestamp: ok …`).

   ```powershell
   rv-pdfauth analyze -i evidence -r --hash sha256,md5 --lang es --case CASE-2026-014 --actor "Ana Ruiz" --no-timestamp
   ```

3. Lea el resumen. Sobre una copia de la evidencia de muestra (`examples\sample\evidence`, siete PDF) en `evidence`,
   sin red (`--no-timestamp`), el comando anterior imprime:

   ```text
   DONE (high-severity findings)  run 20261126T124732Z-16203a
     items: 7  bytes: 105085  errors: 0  elapsed: 8.8 s
     findings: high 3, medium 18, low 3, info 5
     timestamp: off
     report: rakvor-out\reports\20261126T124732Z-16203a\statistics.es.html
     logs:   rakvor-out\logs\20261126T124732Z-16203a
   ```

4. Abra el archivo `report:`. Luego, para cada elemento, abra `technical.<LANG>.html` (para el perito) o
   `summary.<LANG>.html` (para el cliente), y mire las páginas cambiadas en `visual/` (o con **Revisar revisiones** en
   la aplicación de escritorio).

**Qué escribe:** `rakvor-out/logs/<RUN-ID>/` (log de auditoría, `hashes.csv`, `environment.json`) y
`rakvor-out/reports/<RUN-ID>/` (informe de estadísticas y, por elemento, una revisión técnica, un resumen, un formato
de custodia, `revisions/`, `visual/`, `objects.json` y `embedded/`).

**Cómo leer el resultado:** `DONE` con código de salida 0 significa que no hay hallazgos de severidad alta.
`DONE (high-severity findings)` con código de salida 3 es un resultado normal para una evidencia, no un error: la
muestra está hecha para darlo. Abra los elementos cuyo estado es `problem`. Cada hallazgo indica lo que muestra y lo
que no demuestra; [usage.es.md](usage.es.md#5-interpretar-cada-hallazgo) dice qué comprobar después para cada código.
`timestamp: pending` significa que no se pudo contactar con la autoridad (ver la Tarea 5).

Opciones del análisis:

| Opción | Qué fija |
| --- | --- |
| `--input` (`-i`) | Un archivo o una carpeta que revisar. Repítala para varios. |
| `--input-list` (`-L`) | Un archivo de texto con una ruta por línea. |
| `--recursive` (`-r`) | Leer también las subcarpetas. |
| `--hash` (`-H`) | Uno o dos de md5, sha1, sha256, sha512, sha3-256, blake3 (por defecto sha256). |
| `--out` (`-o`) | Carpeta de salida (por defecto `rakvor-out`). |
| `--lang` (`-l`) | Idioma de los informes: en, es, fr o all. |
| `--actor` (`-a`) | Nombre del perito en el log de auditoría y en los informes. |
| `--case` (`-c`) | Identificador del caso impreso en los informes. |
| `--progress` (`-p`) | bar, jsonl (un evento JSON por línea) o none. |
| `--jurisdiction` (`-j`) | Formato de custodia: co (Colombia) o fr (Francia). |
| `--tsa-url` | Autoridad RFC 3161 (por defecto `http://timestamp.digicert.com`). |
| `--no-timestamp` | Sin solicitud de sello de tiempo (laboratorios sin red). |
| `--sign-cert` | Su certificado `.p12`/`.pfx`: cada informe PDF se firma con él. |
| `--sign-pass-env` | La variable de entorno que contiene su contraseña (por defecto `RV_SIGN_PASSWORD`). |
| `--revisions` | extract (por defecto) o none: escribir cada revisión como `revisions/rev-NN.pdf`. |
| `--visual-diff` | on (por defecto) u off: la comparación página por página de revisiones consecutivas. |
| `--dpi` | Resolución de renderizado de la comparación, de 36 a 600 (por defecto 110). |
| `--max-pages` | Páginas comparadas por par de revisiones (por defecto 50). |
| `--objects-dump` | on (por defecto) u off: `objects.json`. |
| `--extract-embedded` | on (por defecto) u off: `embedded/`. |
| `--worker-timeout` | Segundos permitidos para un PDF (por defecto 120). |
| `--worker-memory` | Límite de memoria del proceso de análisis en MiB (por defecto 2048). |
| `--fingerprints-db` | Una base de huellas adicional (Tarea 6). |
| `--item-reports` | all (por defecto) o flagged: informes por archivo solo para los archivos con un hallazgo por encima de informativo. |
| `--case-dir` | La carpeta compartida del caso (Tarea 2). |
| `--evidence` (`-E`) | ID de evidencias registradas que analizar (Tarea 2). |
| `--intake` | hashinv: registrar primero la evidencia con rv-hashinv (Tarea 2). |
| `--hashinv-exe` | El programa rv-hashinv que se usa con `--intake hashinv` (Tarea 2). |

## Tarea 2: Analizar evidencia en una carpeta del caso

1. Elija una carpeta para el caso, en el volumen del caso, por ejemplo `cases\CASE-2026-014`. rv-pdfauth es una
   herramienta de análisis: verifica cada archivo contra el registro de evidencias que escribe la herramienta de
   recepción, rv-hashinv. Nunca escribe el registro.
2. Registre y analice en un solo paso: `--intake hashinv` ejecuta primero rv-hashinv sobre la misma evidencia (crea el
   caso, así que indique `--case` y `--jurisdiction`). rv-hashinv se busca en `--hashinv-exe`, `RV_HASHINV`, junto a
   rv-pdfauth, en la carpeta de instalación de RV HashInv y luego en `PATH`. Si el caso ya se registró antes, omita
   `--intake hashinv`.

   ```powershell
   rv-pdfauth analyze --case-dir cases\CASE-2026-014 --case CASE-2026-014 --jurisdiction co -i evidence -r --intake hashinv --no-timestamp
   ```

3. Lea la última línea del resumen:

   ```text
     case:   CASE-2026-014 (analysis) verified 7, mismatched 0, not in registry 0
   ```

4. Más adelante, para analizar de nuevo algunos elementos registrados, indique sus ID:

   ```powershell
   rv-pdfauth analyze --case-dir cases\CASE-2026-014 --evidence E0001,E0002 --no-timestamp
   ```

**Qué escribe:** la ejecución en `runs/rv-pdfauth/<RUN-ID>/logs` y `/reports`, y sus entradas `run_started` y
`run_finished` en `case-log.jsonl` (con `--intake hashinv`, rv-hashinv escribe además `case.json`, el registro
`evidence/registry.json` y `.csv` y su propia ejecución en `runs/rv-hashinv/`).

**Cómo leer el resultado:** `verified` cuenta los archivos cuyos hashes coinciden con el registro. Un archivo que
difiere del registro recibe el hallazgo alto `EVIDENCE_HASH_MISMATCH_WITH_CASE` (se analiza igualmente); un archivo
que no está en el registro recibe `EVIDENCE_NOT_IN_CASE_REGISTRY` (medio). El código de salida 3 antes de leer nada
significa que la carpeta del caso no pasó la verificación: no se escribió nada en ella (ejecute la Tarea 4). El código
de salida 2 indica un error de uso, por ejemplo una carpeta que pertenece a otro caso o un ID de evidencia
desconocido.

## Tarea 3: Verificar el log de auditoría de una ejecución

1. Indique a `verify-log` la carpeta de logs de la ejecución (o el `audit.jsonl` que contiene):

   ```powershell
   rv-pdfauth verify-log rakvor-out\logs\20261126T124732Z-16203a
   ```

2. Lea la salida:

   ```text
   OK  69 entries, chain intact: rakvor-out\logs\20261126T124732Z-16203a\audit.jsonl
       truncation not detectable without a timestamp or case record
       outputs: 110 verified of 110 recorded (md5, sha256)
   ```

3. Si la ejecución tiene sello de tiempo, agregue `--tsa-ca <raíces de la TSA.pem>` para comprobar también la cadena
   de certificados de la TSA contra los certificados raíz de la propia TSA.

**Qué escribe:** nada. Solo lee.

**Cómo leer el resultado:** `OK` (código de salida 0) indica que las comprobaciones pasaron. Una verificación correcta de la cadena no detectó entradas editadas, eliminadas o reordenadas. Detectar truncamiento o reescritura total requiere una referencia externa.
Los sellos de tiempo y hashes de salida comprobados coinciden con sus registros. No se verifica la copia legible audit.log.
`BROKEN` (código de salida 3) lista un problema por línea. El código de salida 1
significa que no se puede leer el log o el archivo `--tsa-ca`. La revocación del certificado de la TSA nunca se
comprueba.

## Tarea 4: Verificar un caso completo

1. Ejecute `verify-case` sobre la carpeta que contiene `case.json`; añada `--rehash` cuando la evidencia registrada sea
   accesible (vuelve a leer cada elemento y lo compara con el registro):

   ```powershell
   rv-pdfauth verify-case cases\CASE-2026-014
   ```

2. Lea la salida (después de la Tarea 2: la ejecución de recepción de rv-hashinv y las dos ejecuciones de rv-pdfauth):

   ```text
   OK  case CASE-2026-014: 8 case-log entries, 7 registered items, 3 runs verified: cases\CASE-2026-014
       outputs: 223 verified of 223 recorded by the runs' audit logs
       final case-log entry: #8 9f2c…
       note: a case whose logs were all rewritten, or cut at the end with their run folders, cannot be told from an original: compare the final hash with a copy kept elsewhere
   ```

**Qué escribe:** nada. Solo lee.

**Cómo leer el resultado:** `OK` (código de salida 0) indica que no falló ninguna comprobación del log del caso, el registro, los logs de ejecución ni las salidas registradas.
Las advertencias (por ejemplo, una ejecución todavía en curso) se imprimen pero no hacen fallar la comprobación. También es un problema una carpeta de ejecución que el log del caso no anuncia, o una ejecución terminada
cuyo final falta allí. Los elementos registrados en una ruta de red se nombran, no se abren, salvo que añada
`--allow-network-paths`: esa ruta la escribió quien creó el caso. Añada
`--tsa-ca <archivo de CA>` para comprobar también quién emitió los sellos de tiempo; sin él, es una advertencia. `BROKEN`
(código de salida 3) lista cada comprobación fallida. El código de salida 1 significa que la carpeta no es una carpeta
de caso (no tiene `case.json`).

## Tarea 5: Agregar el sello de tiempo después de trabajar sin red

1. Sin red, ejecute el análisis como siempre, o con `--no-timestamp` (o `RV_NO_TIMESTAMP=1`) para que no se envíe
   ninguna solicitud. Sin `--no-timestamp`, el resumen muestra `timestamp: pending`.

   ```powershell
   rv-pdfauth analyze -i evidence\edited-incremental.pdf -o offline --no-timestamp
   ```

2. Cuando vuelva la red, agregue el sello de tiempo a la carpeta de logs de la ejecución:

   ```powershell
   rv-pdfauth timestamp offline\logs\20261126T124751Z-774d23
   ```

3. Lea el resultado: `OK  timestamp 2026-11-26T12:47:54Z by http://timestamp.digicert.com covers entry #18`. Use
   `--tsa-url` para elegir otra autoridad y `--actor` para nombrar al perito en la nueva entrada de auditoría.
4. Ejecute la Tarea 3 sobre la misma carpeta. Ahora muestra la línea del sello de tiempo y `TSA signature valid`:

   ```text
   OK  19 entries, chain intact: offline\logs\20261126T124751Z-774d23\audit.jsonl
       timestamp 2026-11-26T12:47:54Z by http://timestamp.digicert.com covers entry #18: TSA signature valid (signer: CN=DigiCert SHA256 RSA4096 Timestamp Responder 2026 1,O=DigiCert\, Inc.,C=US); chain not checked (pass --tsa-ca <CA bundle> to validate it)
       truncation not excluded: the timestamp's authority was not checked against a trusted list (use --tsa-ca)
       outputs: 23 verified of 24 recorded (sha256), 1 skipped
       not re-hashed: logs/timestamp-00018.tsr (RFC 3161 token: checked by the timestamp verification)
   ```

**Qué escribe:** `timestamp-<SEQ>.tsr` (el token RFC 3161) y `timestamp-<SEQ>.json` en la carpeta de logs, y la
entrada `timestamp_obtained` en `audit.jsonl`.

**Cómo leer el resultado:** el código de salida 0 significa que el sello de tiempo se obtuvo y se registró. El código
de salida 1 significa que no se pudo contactar con la autoridad; no cambió nada, así que vuelva a intentarlo más
tarde. El código de salida 3 significa que el log falta o está roto; a un log con la cadena rota no se le agrega ningún sello de
tiempo. El sello de tiempo prueba cuándo existía el log, no que la evidencia sea auténtica.

## Tarea 6: Enseñar a la herramienta un editor de PDF

1. Cree usted mismo originales conocidos: haga un documento de prueba con el editor o el servicio en línea, y
   guárdelo o descárguelo. Aprenda solo de archivos cuyo origen pueda probar.
2. Aprenda el editor. Aquí el archivo de muestra `online-editor.pdf` hace las veces de ese archivo:

   ```powershell
   rv-pdfauth fingerprints learn evidence\online-editor.pdf --label "iLovePDF" --category online_editor --case LAB-2026-03 --actor "Ana Ruiz"
   ```

3. Lea el resultado (primeras líneas; las siguientes dan las rutas de la base y de su log de auditoría y su SHA-256
   antes y después):

   ```text
   LEARNED local-ilovepdf (iLovePDF, online_editor) from 1 file(s)
     producer contains: iLovePDF | ReportLab PDF Library - www.reportlab.com
     creator contains:  Rakvor make_samples.py
     traits:            binary_comment_hex=bff7a2fe, object_streams=yes, xref_kind=stream
   ```

4. Vea lo que ha aprendido este puesto con `rv-pdfauth fingerprints list --db local` (`--db starter` para las
   entradas incluidas, sin `--db` para ambas).
5. Exporte la base local para otro PC o para la revelación a la otra parte (un archivo existente nunca se
   sobrescribe); `--db starter` exporta la incluida:

   ```powershell
   rv-pdfauth fingerprints export --out lab-fingerprints-2026-11.json
   ```

   En el otro PC, entréguela al análisis con `--fingerprints-db lab-fingerprints-2026-11.json`.

**Qué escribe:** `%LOCALAPPDATA%\Rakvor\rv-pdfauth\fingerprints.local.json` (la base local, que usa cada análisis
posterior) y su log de cambios encadenado por hashes `fingerprints.audit.jsonl` en la misma carpeta; `export` escribe
el archivo indicado por `--out`. No se envía nada a ningún sitio.

**Cómo leer el resultado:** una coincidencia en un análisis posterior es una señal sobre el software que guardó una
revisión, no sobre una persona; las cadenas de productor se pueden escribir a mano. Solo las categorías pdf_editor,
online_editor y unlocker generan hallazgos. El código de salida 1 indica un archivo que no es un PDF o no tiene cadena
de productor, una base ilegible o un archivo de exportación que ya existe; el código de salida 2, un error de uso
(categoría desconocida, falta `--label`).

## Otros comandos

| Comando | Qué hace |
| --- | --- |
| `rv-pdfauth self-test` | Comprueba cada algoritmo de hash contra valores de prueba publicados. |
| `rv-pdfauth fingerprints` | Agrupa `learn`, `list` y `export` (Tarea 6). |
| `rv-pdfauth update-check` | Le dice si hay publicada una versión más reciente. Solo avisa: no se descarga nada. `RV_NO_UPDATE_CHECK=1` lo desactiva. |
| `rv-pdfauth describe --json` | Imprime la descripción de la herramienta para RV Hub. No lee ni escribe nada. |

## Códigos de salida

| Código | Significado | Lo devuelve |
| --- | --- | --- |
| 0 | Terminado; ningún hallazgo de severidad alta (comandos de verificación: ninguna comprobación falló). | todos los comandos |
| 1 | Error de ejecución: entrada no encontrada, salida no escribible, log del caso bloqueado, contraseña de certificado incorrecta, falta el archivo de `--fingerprints-db`, TSA inalcanzable (solo `timestamp`; `analyze` muestra `timestamp: pending` y continúa), carpeta que no es de caso, un self-test fallido, un archivo de huella que no es un PDF o un archivo de exportación que ya existe, o una comprobación de actualizaciones que no se pudo hacer. | `analyze`, `verify-log`, `verify-case`, `timestamp`, `self-test`, `fingerprints`, `update-check` |
| 2 | Error de uso: opción desconocida, valor incorrecto, más de dos algoritmos, carpeta de caso de otro caso, ID de evidencia desconocido, categoría de huella desconocida. | todos los comandos (opción desconocida); `analyze`, `fingerprints learn` |
| 3 | Al menos un hallazgo de severidad alta, un log roto, una comprobación del caso fallida o (para `update-check`) una versión más reciente. | `analyze`, `verify-log`, `verify-case`, `timestamp`, `update-check` |
| 130 | Cancelado con Ctrl+C: se escriben informes parciales y la cancelación queda en el log de auditoría. | `analyze` |

## Dónde van las salidas

```mermaid
flowchart TB
    OUT["--out (por defecto rakvor-out)"] --> L["logs/&lt;RUN-ID&gt;/<br/>audit.jsonl · audit.log · hashes.csv<br/>environment.json · timestamp-SEQ.tsr/.json"]
    OUT --> R["reports/&lt;RUN-ID&gt;/<br/>statistics.json/.LANG.html/.LANG.pdf"]
    R --> I["items/NNNNN-nombre/<br/>technical · summary · custody<br/>revisions/ · visual/ · objects.json · embedded/"]
    CASE["--case-dir CASO"] --> CJ["case-log.jsonl<br/>(case.json, registro: rv-hashinv)"]
    CASE --> RUN["runs/rv-pdfauth/&lt;RUN-ID&gt;/<br/>logs/ + reports/"]
    FP["fingerprints learn"] --> DB["%LOCALAPPDATA%\Rakvor\rv-pdfauth\<br/>fingerprints.local.json · fingerprints.audit.jsonl"]
```

Sin `--case-dir`, cada ejecución crea `logs/<RUN-ID>/` y `reports/<RUN-ID>/` dentro de `--out` (por defecto
`.\rakvor-out`, relativo a la carpeta actual). Con `--case-dir`, van a `<CASE>/runs/rv-pdfauth/<RUN-ID>/`. Guarde la
carpeta de logs junto con los informes: es la prueba de lo que se hizo.
