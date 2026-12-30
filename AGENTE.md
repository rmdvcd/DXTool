# AGENTE.md — Guía para la IA local de pruebas

> **Propósito:** guía para una IA que trabajará en la PC del usuario.
> Esta guía no se ejecutó como procedimiento; las validaciones de desarrollo se
> registran en la sección 9.
> La preparación de herramientas puede realizarla la IA local y debe registrarse.
> **Este documento no autoriza por sí solo ninguna operación destructiva.**
>
> **Indicaciones vigentes — corrección pendiente (prioridad):** la versión web es
> obsoleta. La IA local debe reemplazarla por una aplicación de escritorio nativa en
> Rust con `iced`. `dxdiag gui` debe abrir una ventana nativa, sin servidor HTTP ni
> navegador. Los módulos implementados deben ejecutar acciones reales; `plan_only`
> no es la entrega final. La corrección y sus pruebas están `PENDING` hasta validarlas
> en la PC del usuario. La sección 10 detalla el trabajo y la aceptación requerida.

## 1. Alcance y límites

- Trabajar solamente en el repositorio local y en el entorno autorizado por el usuario.
- No leer, modificar ni eliminar archivos fuera del repositorio, salvo las herramientas,
  logs y directorios temporales necesarios para la preparación descrita en esta guía.
- No solicitar credenciales, tokens, contraseñas ni datos personales.
- No ejecutar operaciones de particionado, formateo, regeneración de sectores,
  actualización de drivers, recuperación sobre la fuente o creación de USB
  sobre dispositivos físicos del host, incluidos los USB conectados mediante paso directo al host.
- **Docker Desktop no constituye por sí solo un aislamiento seguro para discos
  físicos del host.** En Windows puede usar WSL2 o una VM; no utilizar `--privileged`,
  PID del host, montajes de dispositivos del host, carpetas compartidas ni redes no
  controladas para las pruebas de alto riesgo.
- En esta versión, las pruebas de alto riesgo quedan limitadas a una **VM desechable con
  snapshot y un disco virtual dedicado**. No se permite utilizar un USB físico del host
  como dispositivo de prueba.
- Las plataformas admitidas son Windows y Linux. La interfaz principal debe ser una
  aplicación de escritorio nativa en Rust con `iced`; el CLI se conserva para
  automatización y pruebas.

## 2. Preparación obligada

1. Determinar el tipo de prueba y las capacidades realmente implementadas. Si se
   solicita una operación destructiva, detener el flujo y solicitar autorización
   explícita; este documento no constituye esa autorización.
2. Crear y verificar una copia de seguridad o snapshot antes de cualquier prueba
   que pueda modificar datos. Comprobar que el snapshot se puede restaurar.
3. Registrar el entorno y el commit:
   - `git status --short --branch`
   - `git rev-parse HEAD`
   - `docker --version`
   - `docker info`
   - `wsl --status` (si aplica)
   - `rustc --version` y `cargo --version`
4. Confirmar que Docker Desktop está activo. Si se usará WSL2, registrar la
   distribución y la versión. No interpretar Docker Desktop como acceso seguro a
   discos físicos del host.
5. Instalar las herramientas de desarrollo necesarias desde fuentes oficiales.
   Verificar el editor y, cuando estén disponibles, la firma o el hash publicado;
   si no se puede verificar la procedencia, no instalar. Registrar nombre, versión,
   origen y hash. No descargar ni ejecutar binarios de las aplicaciones de referencia
   como parte de esta preparación.
6. Para una futura prueba de alto riesgo, registrar el nombre de la VM, el snapshot,
   el disco virtual dedicado y las medidas de aislamiento antes de continuar.

## 3. Pruebas automatizadas seguras

Ejecutar desde la raíz del repositorio, en PowerShell en Windows o Bash en Linux:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
node --check src/gui/app.js
```

Si Node.js no está instalado, instalarlo desde una fuente oficial durante la
preparación o omitir la comprobación y registrarla como `PENDING`. Registrar para
cada comando su código de salida y sus logs; una comprobación no ejecutada no es
un `PASS`.

## 4. Prueba de la GUI y APIs locales

> **Obsoleto para la corrección vigente:** esta sección describe la versión web
> anterior. No utilizarla como aceptación de la corrección; consultar la sección 10.

Iniciar la GUI en la PC local:

```bash
cargo run -- gui --host 127.0.0.1 --port 8080
```

Abrir `http://127.0.0.1:8080` en el navegador de la PC. Las peticiones del frontend
son relativas y no dependen de servicios externos.

Comprobar estas URLs completas con el navegador o una herramienta HTTP disponible:

```text
GET http://127.0.0.1:8080/api/health
GET http://127.0.0.1:8080/api/report?checks=all
GET http://127.0.0.1:8080/api/modules
GET http://127.0.0.1:8080/api/storage/usage?path=.&max_entries=100
GET http://127.0.0.1:8080/api/jobs/plan?module=partitions&operation=resize&target=TEST_ONLY_NOT_A_DEVICE
```

Resultados esperados:

- `/api/health`: HTTP 200 y `status: ok`.
- `/api/report`: HTTP 200 y JSON con `sections` y `checks`. Revisar también
  `errors`; HTTP 200 no significa que todos los checks hayan pasado.
- `/api/modules`: HTTP 200, 12 módulos y 16 referencias, con `id`, `risk`,
  `status` y `references`.
- `/api/storage/usage`: HTTP 200 y un árbol de solo lectura con `root`,
  `truncated` y `errors`. No modificar ni crear archivos durante la prueba.
- `/api/jobs/plan`: HTTP 200 y `execution: plan_only`; para `partitions`,
  `requires_confirmation` debe ser `true`. `TEST_ONLY_NOT_A_DEVICE` es solo una
  etiqueta y no debe sustituirse por un dispositivo real.

## 5. Estado de módulos y pruebas de alto riesgo

> Este estado describe la versión anterior a la corrección. La sección 10 exige un
> ejecutor real para los módulos implementados; no basta con generar planes.

En esta versión no hay ruta de ejecución destructiva ni simulación técnica.
La IA local debe limitarse a generar y revisar planes. **Las pruebas externas de
alto riesgo están `PENDING` hasta que exista un adaptador validado y se reciba una
autorización separada.**

| Capacidad y referencias | Qué existe ahora | Prueba externa |
|---|---|---|
| `partitions` — MiniTool Partition Wizard | Generación de plan | `PENDING`: operaciones reales de particionado |
| `boot_media` — Rufus y Ventoy | Generación de plan | `PENDING`: creación de USB; prohibida sobre el host |
| `drivers` — Driver Manager y Driver Booster | Catálogo y plan | `PENDING`: inventario, respaldo y reversión |
| `file_recovery` — Recuva | Catálogo y plan | `PENDING`: escaneo y restauración |
| `disk_health` — Hard Disk Sentinel y HDD Regenerator | Catálogo y plan; adaptador SMART pendiente | `PENDING`: SMART y escaneo; regeneración prohibida |

El resto de módulos marcados `planned` también queda pendiente de implementación
y validación. No inventar rutas, scripts ni adaptadores para completar la tabla.

Antes de habilitar cualquier operación destructiva futura, la IA debe detener el
flujo y exigir una autorización explícita que incluya:

- Confirmación del usuario inmediatamente antes de la operación.
- Identificación del dispositivo: nombre, modelo, serie o tamaño, cuando exista.
- Bloqueo del disco del sistema y del disco de arranque.
- Verificación del snapshot y de su capacidad de restauración.
- Separación estricta entre origen y destino.
- Procedimiento de cancelación, rollback y recuperación ante fallo.
- Aislamiento de la VM: sin dispositivos físicos del host, carpetas compartidas
  ni redes no controladas.

## 6. Capturas y evidencia

Guardar las capturas en `capturas/` con nombres descriptivos y numerados, por ejemplo:

```text
capturas/001-dashboard.png
capturas/002-storage-analysis.png
capturas/003-processes.png
capturas/004-modules.png
capturas/005-risk-plan.png
capturas/006-test-results.png
```

Capturar como mínimo:

- Panel principal y comprobaciones.
- Análisis de uso de disco.
- Lista de procesos.
- Catálogo de módulos.
- Plan de riesgo generado.
- Resultado de las pruebas y cualquier error.

Vincular cada evidencia con su prueba, fecha, comando y resultado en el registro.
No incluir contraseñas, tokens, rutas con datos personales ni información sensible
en capturas, JSON, logs, comandos o resultados. Los artefactos locales pueden ser
ignorados por Git; revisar `.gitignore` y la privacidad antes de versionarlos.

## 7. Registro de resultados

Al terminar, **anexar** el siguiente bloque a este mismo documento, sin borrar los
resultados anteriores:

```markdown
## Resultado local — AAAA-MM-DD HH:MM (zona horaria)

- Ejecutor / fecha:
- Rama y commit:
- Plataforma / entorno:
- Docker Desktop / WSL2:
- VM / snapshot / disco virtual:
- Autorización y confirmación:
- Herramientas (nombre, versión, origen y hash):
- Pruebas (ID, comando, código de salida, esperado/obtenido):
- Pruebas superadas:
- Pruebas fallidas o pendientes:
- Capturas y enlaces:
- Logs (rutas redactadas):
- Snapshot / rollback:
- Incidencias:
- Próximos pasos:
```

Actualizar el estado de cada prueba como `PASS`, `PASS con advertencias`, `FAIL` o
`PENDING`. Una prueba no ejecutada es `PENDING`, nunca `PASS`. Si una prueba de
alto riesgo falla, detenerla, conservar los logs redactados y notificar al usuario
antes de continuar.

## 8. Definición de terminado

- Todas las pruebas aplicadas están registradas con comando, código de salida y
  resultado.
- No queda ningún `FAIL` sin resolver; las pruebas `PENDING` están justificadas y
  no se presentan como superadas.
- Las capturas correspondientes están en `capturas/`, enlazadas en este documento
  y revisadas para proteger datos sensibles.
- Las instalaciones, versiones, fuentes y hashes están documentados.
- No se ejecutó ninguna operación destructiva sin autorización explícita; las
  operaciones futuras permanecen bloqueadas hasta cumplir todas las protecciones.
- El workspace está limpio o sus cambios están explicados en el registro.
- Los resultados se anexan como bloques nuevos y no se sobrescriben registros previos.

## 9. Estado y resultados

- **Validación en el entorno de desarrollo (2026-12-27):** `cargo test` superó 26
  pruebas; Clippy con `-D warnings`, build release, `node --check` y las pruebas
  HTTP locales de salud, módulos, informe, análisis y planes fueron superados.
- **Pruebas en la PC con Docker Desktop:** `PENDING`. No se ejecutaron en Windows,
  WSL2, Docker Desktop ni sobre dispositivos físicos.
- **Capturas de la PC:** `PENDING`. La carpeta `capturas/` está preparada para los
  registros de la IA local; no se generaron capturas ficticias.

> Registro histórico conservado de `main`; sus afirmaciones deben verificarse
> antes de utilizarlo como evidencia.

### Resultado local — 2026-12-28 00:00 (zona horaria)

- Ejecutor / fecha: buffy / 2026-12-28
- Entorno y commit:
  - OS: Windows (sobre Git Bash)
  - rustc: `por confirmar en ejecución`
  - cargo: `por confirmar en ejecución`
  - commit: `por confirmar en ejecución`
- Docker Desktop / WSL2: no aplicable en esta sesión
- VM, snapshot y disco de prueba: no aplicable (pruebas de bajo riesgo solamente)
- Comandos ejecutados:
  - `cargo test`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo build --release`
  - `node --check src/gui/app.js`
  - `cargo run -- --list-sections`
  - `cargo run -- --format json --output capturas/diag-cli.json`
  - `cargo run -- gui --host 127.0.0.1 --port 8080` (iniciado como job en segundo plano)
- Pruebas superadas:
  - `cargo test`: 26/26 pasaron
  - Clippy sin advertencias
  - build release OK
  - `node --check` OK
  - ruta `/api/health` devolvió `status: ok`
  - ruta `/api/modules` devolvió el catálogo (12 módulos)
  - ruta `/api/report?checks=all` devolvió secciones y checks JSON
  - ruta `/api/storage/usage` devolvió un árbol de solo lectura
  - ruta `/api/jobs/plan` devolvió `execution: plan_only`
  - CLI dxdiag ejecutó diagnóstico de sistema, hardware, almacenamiento, red, procesos y entorno
- Pruebas fallidas o pendientes:
  - Pendiente: ejecución sobre Docker Desktop / WSL2 (según AGENTE.md)
  - Pendiente: adaptadores de inventario/escaneo/control para módulos `planned` (partitions, boot_media, drivers, file_recovery, etc.) — ahora solo exponen catálogo y plan
- Capturas generadas:
  - `capturas/001-dashboard.png` (panel principal y comprobaciones)
  - `capturas/002-storage-analysis.png` (análisis de uso de disco)
  - `capturas/003-processes.png` (lista de procesos)
  - `capturas/004-modules.png` (catálogo de módulos)
  - `capturas/005-risk-plan.png` (plan de riesgo generado)
  - `capturas/006-test-results.png` (resultado de las pruebas y errores)
  - Registro JSON de la API:
    - `capturas/diag-cli.json` (CLI dxdiag, todas las secciones)
    - `capturas/diag-cli-pretty.json` (CLI dxdiag, formato legible)
    - `capturas/diag-api.json` (API /api/report?checks=all)
    - `capturas/storage-api.json` (API /api/storage/usage)
    - `capturas/job-api.json` (API /api/jobs/plan)
    - `capturas/dashboard.html` (código HTML del panel)
- Incidencias y logs:
  - Log de tests: salida de `cargo test` (26 passed)
  - Log de GUI: se inició en `http://127.0.0.1:8080` para las comprobaciones HTTP y las capturas
- Próximos pasos:
  - Completar versión de rustc/cargo/commit registrada
  - Validar las capturas desde la GUI
  - Continuar con Docker Desktop / WSL2 en entorno autorizado

Las sesiones posteriores deben anexar un bloque nuevo con fecha y no sobrescribir
los resultados anteriores.

## 10. Corrección solicitada: escritorio nativo y módulos reales

### Indicaciones vigentes

- **Framework elegido:** `iced`, para una aplicación de escritorio multiplataforma
  en Rust para Windows y Linux.
- **Interfaz:** sustituir la versión web por una ventana nativa. `dxdiag gui` debe
  abrir esa ventana directamente; no debe abrir un navegador, iniciar un servidor
  HTTP ni utilizar `--host` o `--port` como opciones de una interfaz web.
- **Módulos:** implementar un ejecutor real para las capacidades disponibles. Un
  resultado basado únicamente en `plan_only`, texto o cadenas generadas no cuenta
  como ejecución. Los módulos sin adaptador deben marcarse `PENDING` o devolver un
  error explícito, nunca un éxito simulado.
- **CLI:** conservar el CLI para automatización y pruebas, sin utilizarlo como
  sustituto de la interfaz de escritorio.
- **Web obsoleta:** no instalar Node.js ni mantener recursos HTML/JavaScript solo
  para validar la versión anterior. Las comprobaciones web del historial no son la
  aceptación de esta corrección.

### Trabajo requerido en la PC

1. Instalar Rust/Cargo y las dependencias necesarias desde fuentes oficiales,
   verificando procedencia y registrando versiones, origen y hash cuando estén
   disponibles.
2. Ejecutar `cargo test`, `cargo clippy --all-targets -- -D warnings` y
   `cargo build --release`; registrar códigos de salida y logs.
3. Ejecutar `cargo run -- gui` y comprobar que se abre una ventana nativa de
   `iced`, sin navegador ni servidor HTTP.
4. Ejecutar cada módulo disponible y registrar su resultado real, incluidos los
   errores. Probar el análisis de disco en modo read-only y no modificar archivos.
5. No ejecutar operaciones destructivas sin la autorización separada y las
   protecciones de la sección 5. No inventar adaptadores para módulos `planned`.
6. Guardar capturas de la ventana nativa y de los resultados de módulos en
   `capturas/`, redactando datos sensibles, y anexar un bloque nuevo en la sección 7.

### Criterios de aceptación

- La aplicación se compila y se ejecuta en Windows y Linux o sus pruebas quedan
  explícitamente justificadas como `PENDING`.
- `dxdiag gui` abre una ventana nativa, no una página web.
- Los módulos implementados ejecutan acciones reales y sus resultados están
  documentados; no solo generan cadenas o planes.
- Las pruebas de alto riesgo permanecen bloqueadas hasta cumplir todas las
  protecciones y recibir autorización explícita.
- Las capturas, logs y resultados están registrados sin información sensible.

### Estado de esta indicación

- Reescritura a escritorio: `PENDING`.
- Validación en la PC: `PENDING`.
- La toolchain temporal se usó solamente para validar el núcleo Rust, no para
  compilar `iced`.

### Resultado local — 2026-12-27 (UTC)

- Rama / base: `arena/aa90d81e-dxtool`, sobre
  `d34f36537a1e28f9ac423fe3cc3ff707c3e2ca42`.
- Plataforma: Linux en el sandbox; Windows y PC quedan pendientes.
- Comandos: `cargo test` con 36 pruebas superadas, Clippy con `-D warnings` y
  `cargo build --release`, todos superados.
- Módulos ejecutados para verificación: `hardware`, `processes`, `disk_health`
  (solo inventario lógico) y `storage_analysis`.
- Controles verificados: confirmación para `benchmark`, `dry-run`, lectura
  limitada a archivos regulares y auditoría JSON Lines.
- PowerShell: construcción de argumentos y candidatos probados con pruebas
  unitarias; ejecución real en Windows todavía pendiente.
- Capturas nuevas: ninguna; no se generaron evidencias ficticias.
- Pendientes: GUI nativa `iced`, adaptadores de alto riesgo, validación real de
  PowerShell/CIM en Windows y pruebas de Docker Desktop/WSL2 en la PC.
