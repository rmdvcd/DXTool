# AGENTE.md — Guía para la IA local de pruebas

> **Propósito:** guía para una IA que trabajará en la PC del usuario.
> No se ejecutó en el entorno de desarrollo. La preparación de herramientas puede
> realizarla la IA local y debe registrarse; las operaciones de alto riesgo
> requieren confirmación explícita.


## 1. Alcance y límites

- Trabajar solamente en el repositorio local y en el entorno autorizado por el usuario.
- No leer, modificar ni eliminar archivos fuera del repositorio, salvo las herramientas,
  logs y directorios temporales necesarios para la preparación descrita en esta guía.
- No solicitar credenciales, tokens, contraseñas ni datos personales.
- No ejecutar operaciones de particionado, formateo, regeneración de sectores,
  actualización de drivers, recuperación sobre la fuente o creación de USB
  sobre dispositivos físicos del host.
- **Docker Desktop no es una prueba segura de discos físicos del host.** En Windows
  suele usar WSL2/VM; un contenedor no debe tener acceso directo a dispositivos
  físicos, `--privileged`, PID del host o escrituras arbitrarias en el host.
- Para pruebas de alto riesgo usar solamente una **VM desechable con snapshot** o un
  disco/USB de laboratorio autorizado y desconectado de datos importantes.

## 2. Preparación obligada

1. Crear y verificar una copia de seguridad o snapshot antes de cualquier prueba
   que pueda modificar datos.
2. Registrar el entorno y el commit:
   - `git status --short --branch`
   - `git rev-parse HEAD`
   - `docker --version`
   - `docker info`
   - `wsl --status` (si aplica)
   - `rustc --version` y `cargo --version`
3. Confirmar que Docker Desktop está activo. Si se usará WSL2, registrar la
   distribución y la versión.
4. Instalar las herramientas de desarrollo necesarias desde fuentes oficiales.
   Registrar nombre, versión, origen y hash cuando esté disponible. No descargar
   ni ejecutar binarios de las aplicaciones de referencia como parte de esta preparación.
5. Para alto riesgo, registrar el nombre de la VM, el snapshot y el disco virtual
   de prueba antes de continuar.

## 3. Pruebas automatizadas seguras

Ejecutar desde la raíz del repositorio:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
node --check src/gui/app.js
```

Si Node.js no está instalado, instalarlo desde una fuente oficial durante la
preparación o omitir la comprobación y registrarla como no aplicada.

## 4. Prueba de la GUI y APIs locales

Iniciar la GUI en la PC local:

```bash
cargo run -- gui --host 127.0.0.1 --port 8080
```

Abrir `http://127.0.0.1:8080` en el navegador de la PC. Las peticiones del frontend
son relativas y no dependen de servicios externos.

Comprobar estas rutas con el navegador o una herramienta HTTP disponible:

```text
GET /api/health
GET /api/report?checks=all
GET /api/modules
GET /api/storage/usage?path=.&max_entries=100
GET /api/jobs/plan?module=partitions&operation=resize&target=/dev/test
```

Resultados esperados:

- `/api/health` devuelve `status: ok`.
- `/api/report` devuelve secciones y checks JSON.
- `/api/modules` devuelve el catálogo de módulos.
- `/api/storage/usage` devuelve un árbol de solo lectura.
- `/api/jobs/plan` devuelve `execution: plan_only`; nunca ejecuta la operación.

## 5. Pruebas de alto riesgo

Primero ejecutar solamente los planes y la simulación previa. No hay endpoint de
ejecución destructiva en esta versión. Los módulos marcados `planned` solo exponen
el catálogo y el plan; sus adaptadores de inventario, escaneo o control todavía
requieren implementación y validación.

| Módulo | Prueba segura permitida | Evidencia |
|---|---|---|
| Particiones | Generar un plan de redimensionado sobre un destino de prueba. | Captura del plan y registro de que no hubo escrituras. |
| Rufus / Ventoy | Generar planes para un USB de laboratorio, sin conectarlo al host. | Captura del plan y registro del dispositivo de laboratorio. |
| Drivers | Inventario y plan de reversión; no instalar ni actualizar. | Captura del inventario y del plan. |
| Recuva | Escaneo de una imagen de prueba; no recuperar sobre la fuente. | Captura del escaneo y registro del destino alternativo. |
| HDD Regenerator | SMART y escaneo de solo lectura; no regenerar sectores. | Captura del reporte SMART y registro de solo lectura. |

Cualquier prueba destructiva real requiere una autorización separada del usuario,
una VM desechable con snapshot y un disco virtual exclusivamente para pruebas.
No usar el disco del sistema, una USB personal ni datos de producción.

## 6. Capturas de pantalla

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

No incluir contraseñas, tokens, rutas con datos personales ni información sensible
en las capturas o en los resultados.

## 7. Registro de resultados

Al terminar, **anexar** el siguiente bloque a este mismo documento, sin borrar los
resultados anteriores:

```markdown
## Resultado local — AAAA-MM-DD HH:MM (zona horaria)

- Ejecutor / fecha:
- Entorno y commit:
- Docker Desktop / WSL2:
- VM, snapshot y disco de prueba:
- Comandos ejecutados:
- Pruebas superadas:
- Pruebas fallidas o pendientes:
- Capturas generadas:
- Incidencias y logs:
- Próximos pasos:
```

Actualizar el estado de cada prueba como `PASS`, `PASS con advertencias`, `FAIL` o
`PENDING`. Si una prueba de alto riesgo falla, detenerla, conservar los logs y
notificar al usuario antes de continuar.

## 8. Definición de terminado

- Todas las pruebas aplicadas están registradas con su resultado.
- Las capturas correspondientes están en `capturas/` y enlazadas en este documento.
- Las instalaciones y versiones utilizadas están documentadas.
- No queda ninguna operación destructiva pendiente sin autorización.
- El workspace está limpio o sus cambios están explicados en el registro.

## 9. Estado y resultados

- **Validación en el entorno de desarrollo (2026-12-27):** `cargo test` superó 27
  pruebas; Clippy con `-D warnings`, build release, `node --check` y las pruebas
  HTTP locales de salud, módulos, informe, análisis y planes fueron superados.
- **Pruebas en la PC con Docker Desktop:** PENDIENTE. No se ejecutaron en Windows,
  WSL2, Docker Desktop ni sobre dispositivos físicos.
- **Capturas de la PC:** PENDIENTE. La carpeta `capturas/` está preparada para los
  registros de la IA local; no se generaron capturas ficticias.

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

Completar el estado anterior y anexar los resultados después de cada sesión de pruebas.
