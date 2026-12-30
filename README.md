# DXTool — dxdiag

`dxdiag` es un diagnóstico local de sistema escrito en Rust para **Linux y Windows**.
Recopila inventario y señales básicas de salud sin crates Rust externos, genera
informes legibles o JSON y ofrece una GUI web legacy además del CLI. La interfaz
de escritorio nativa con `iced` está pendiente de implementación.

> El proyecto parte de un repositorio inicialmente vacío. Esta versión define un MVP
> de diagnóstico local; no es un auditor de seguridad, una herramienta de remediación
> ni una prueba de conectividad a Internet.

## Inicio rápido

Requisitos de compilación: Rust/Cargo 1.70 o posterior.

```bash
cargo build --release
cargo test
cargo run -- --format text
cargo run -- --format json --output diagnostics.json
cargo run -- gui
```

La GUI queda disponible en `http://127.0.0.1:8080` de forma predeterminada.
También puedes indicar otras opciones: `cargo run -- gui --host 127.0.0.1 --port 9090`.

En Windows, el ejecutable generado será `target\release\dxdiag.exe`. En Linux será
`target/release/dxdiag`.

### Ejemplos

```bash
# Solo sistema, hardware y almacenamiento
dxdiag --checks system,hardware,storage

# JSON para automatización
dxdiag --format json --output report.json

# Fallar si algún check es warn o fail
dxdiag --strict

# Configuración por archivo y sustitución por CLI
dxdiag --config dxdiag.conf --format json

# Listar las secciones disponibles
dxdiag --list-sections
```

## GUI local y APIs

La GUI tiene cinco vistas: diagnóstico, análisis de disco, procesos, catálogo de
módulos y planes de riesgo. Los datos del sistema se insertan con `textContent`, no con HTML.
Las rutas disponibles son:

- `GET /api/health`: estado del servicio.
- `GET /api/report?checks=all`: diagnóstico JSON.
- `GET /api/modules`: catálogo de módulos y niveles de riesgo.
- `GET /api/storage/usage?path=.&max_entries=5000`: recorrido de solo lectura con límites.
- `GET /api/jobs/plan?module=partitions&operation=resize&target=/dev/test`: plan sin ejecución.

La GUI no contiene botones de ejecución destructiva. Los planes de acciones
controladas o destructivas requieren confirmación y deben revisarse antes de
implementar un adaptador seguro. Las rutas HTTP por defecto escuchan en `127.0.0.1`;
`0.0.0.0` está disponible solo si se necesita exposición deliberada en una red controlada.

## Ejecución de módulos

El CLI permite ejecutar los adaptadores implementados sin confundirlos con planes:

```bash
# Análisis read-only de una carpeta
dxdiag module run storage_analysis --operation analyze --target .

# Inventario de hardware y procesos
dxdiag module run hardware --operation inventory --target .
dxdiag module run processes --operation list --target .

# Benchmark limitado de lectura de un archivo regular; requiere confirmación
dxdiag module run benchmark --operation read --target ./archivo.bin --confirm

# Simulación sin ejecutar comandos del módulo
dxdiag module run storage_analysis --operation analyze --target . --dry-run

# Registrar la ejecución en un archivo JSON Lines
dxdiag module run storage_analysis --operation analyze --target . --audit ./audit.jsonl
```

`disk_health` muestra actualmente solo inventario lógico de discos; SMART está
pendiente. El benchmark de lectura acepta archivos regulares, rechaza enlaces,
directorios y dispositivos de bloque, y limita la lectura a 16 MiB. La escritura
de disco, particionado, creación de USB, drivers, recuperación y escaneo con
motores externos permanecen bloqueados hasta implementar adaptadores validados.

## Secciones y elementos recolectados

| Sección | Elementos | Fuente Linux | Fuente Windows |
|---|---|---|---|
| `system` | SO, nombre, versión, kernel, arquitectura, hostname, usuario, uptime, CPUs | `/etc/os-release`, `/proc`, `uname`, `id` | CIM `Win32_OperatingSystem` y variables de entorno |
| `hardware` | Modelo de CPU, memoria total/disponible/libre | `/proc/cpuinfo`, `/proc/meminfo` | CIM `Win32_Processor`, `Win32_OperatingSystem` |
| `storage` | Discos, sistema de archivos, tipo, tamaño, espacio libre y punto de montaje | `df -T -P -k`, alternativa `df -P -k` | CIM `Win32_LogicalDisk` (DriveType 3) |
| `network` | Interfaces, direcciones IPv4/IPv6 y MAC cuando está disponible | `ip -o addr/link`, alternativa `hostname -I` | CIM `Win32_NetworkAdapterConfiguration` |
| `processes` | Total de procesos y muestra limitada de PID/nombre | Directorios numéricos de `/proc` y `comm` | `Get-Process` |
| `environment` | Solo variables de una lista blanca | Variables del proceso | Variables del proceso |

Los informes limitan la salida a **32 discos**, **64 direcciones de red** y **50
procesos**. Los contadores conservan el total observado y marcan el truncamiento.

## Configuración

El orden de precedencia es:

1. Argumentos de línea de comandos.
2. Archivo indicado por `--config` (o `DXDIAG_CONFIG`).
3. Variables `DXDIAG_*`.
4. Valores predeterminados.

Archivo de ejemplo (`dxdiag.conf`):

```ini
[diagnostic]
format = json
checks = system,hardware,storage,network
output = diagnostics.json
strict = false
verbose = false
```

También se admiten claves sueltas, sin la sección `[diagnostic]`. Las claves
válidas son `format`, `checks`, `output`, `strict` y `verbose`.

| Opción CLI | Variable de entorno | Predeterminado |
|---|---|---|
| `--format text\|json` | `DXDIAG_FORMAT` | `text` |
| `--checks lista\|all` | `DXDIAG_CHECKS` | `all` |
| `--output ruta` | `DXDIAG_OUTPUT` | stdout |
| `--config ruta` | `DXDIAG_CONFIG` | ninguno |
| `--strict` / `--no-strict` | `DXDIAG_STRICT` | `false` |
| `--verbose` | `DXDIAG_VERBOSE` | `false` |

`--output -` fuerza la salida por stdout. Los errores de uso, configuración o
escritura devuelven código **2**. Con `--strict`, cualquier check `warn` o `fail`
devuelve **1**; sin `--strict`, la generación completa del informe devuelve **0**
aunque contenga problemas, para no romper procesos que solo quieren archivar datos.

## Checks incluidos

- `system.identified`: identifica si se obtuvo el nombre del SO.
- `hardware.memory`: `warn` si la memoria disponible es menor que el 10 % del total.
- `storage.space`: evalúa solo discos `fixed`; `fail` por debajo del 1 % libre,
  `warn` por debajo del 10 % o con menos de 1 GiB libre.
- `network.local_interfaces`: comprueba direcciones locales no loopback; no hace
  solicitudes salientes.
- `processes.enumerated`: comprueba que se pudo enumerar procesos.
- `environment.allowlist`: indica si se recibió alguna variable permitida.
- `collector.*`: un error de recolector se marca como `fail` sin descartar el resto
  de las secciones.

## Requisitos por plataforma

### Linux

- `/proc` montado y permisos de lectura suficientes.
- `uname`, `df` e `id` para los recolectores correspondientes.
- `iproute2` (`ip`) para la información completa de red; `hostname -I` es la alternativa.
- `/etc/os-release` se usa cuando está disponible; `uname` es la alternativa del SO.

### Windows

- Windows PowerShell 5.1+ o PowerShell 7+ con `Get-CimInstance` (CIM/PowerShell 3+).
- Permisos CIM/WMI suficientes; algunos equipos pueden requerir administrador para
  ciertos datos, aunque el recolector no solicita elevar privilegios.
- No se ejecutan scripts desde disco: el comando usa `-NoProfile -NonInteractive`.

## Privacidad y seguridad

El programa solo lee información local y no envía datos a servicios externos. Aun
así, hostname, usuario, IP, MAC, rutas y nombres de procesos pueden ser sensibles.
Las variables de entorno se limitan a una lista blanca para no volcar tokens,
contraseñas o secretos. Protege los informes generados y no los publiques sin
revisarlos.

## Documentación detallada

- [Análisis comparativo Windows vs. Linux](docs/ANALISIS_WINDOWS_LINUX.md): alcance,
  funciones, elementos, diferencias, límites y recomendaciones.
- [Esquema del informe](docs/ESQUEMA_INFORME.md): campos JSON, estados y semántica.
- [Configuración y ejemplos](docs/CONFIGURACION.md): precedencia, errores y ejemplos.
- [Roadmap de integración](docs/ROADMAP_INTEGRACION.md): módulos, fases, funciones replicadas y protecciones para las acciones de alto riesgo.
- [Guía de pruebas para la IA local](AGENTE.md): preparación, límites de Docker Desktop, pruebas y registro de capturas.
- [Capturas de prueba](capturas/README.md): ubicación de las evidencias locales.

## Validación

La suite unitaria (26 pruebas) cubre analizadores de Linux y Windows, configuración,
serialización JSON, umbrales de checks y límites de salida. La ejecución integral se
verificó en Linux y en Windows (Git Bash), según el registro de `AGENTE.md`; conviene
repetir la validación de PowerShell/CIM en otros equipos Windows antes de usarlo en
producción. Las pruebas de alto riesgo y las de Docker Desktop/WSL2 quedan pendientes
y deben seguir `AGENTE.md`.

### Validación de la iteración actual

En Linux, con la toolchain temporal disponible, se verificó:

- `cargo test`: **36 pruebas pasadas**.
- `cargo clippy --all-targets -- -D warnings`: correcto.
- `cargo build --release`: correcto.
- Ejecuciones reales de `hardware`, `processes`, `disk_health` y `storage_analysis`.
- Benchmark limitado con confirmación, `dry-run` y auditoría JSON Lines.
- Bloqueo de adaptadores destructivos sin ejecución.

La GUI nativa `iced`, los adaptadores de alto riesgo y la validación real de
PowerShell/CIM, Docker Desktop/WSL2 y capturas en la PC permanecen pendientes.
