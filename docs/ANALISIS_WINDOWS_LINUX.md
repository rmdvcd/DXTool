# Análisis comparativo: Windows vs. Linux

## 1. Objetivo y conclusión

`dxdiag` genera un inventario local comparable y señales básicas de salud en Windows y
Linux. Comparte el modelo de informe, los checks, la configuración y los límites de
salida; las diferencias se concentran en las fuentes de datos y los permisos.

**Alcance recomendado para esta versión:** sistema, hardware, almacenamiento, red
local, procesos y variables de entorno permitidas. No se incluyen pruebas de Internet,
auditoría de seguridad, logs de eventos ni remediación automática.

## 2. Alcance funcional

### Incluidos

- Sistema operativo, versión, kernel, arquitectura, hostname, usuario, uptime y CPUs.
- Modelo de CPU y memoria física total, disponible y libre.
- Discos lógicos o montados, sistema de archivos, tipo, capacidad y espacio libre.
- Interfaces, direcciones IPv4/IPv6 y MAC cuando la fuente la proporciona.
- Conteo de procesos y una muestra limitada de PID y nombre.
- Variables de entorno seleccionadas mediante lista blanca.
- Salidas `text` y `json`, selección de secciones, configuración y modo `strict`.
- Errores parciales: una fuente fallida no elimina los datos de las demás secciones.

### Excluidos

- Ping, DNS, HTTP, latencia o conectividad a Internet.
- Escaneo de puertos, vulnerabilidades, permisos efectivos o hardening.
- Event Viewer, journalctl, logs de aplicaciones o trazas de rendimiento.
- Cambio de configuración, instalación de paquetes, reinicio o corrección automática.
- macOS, BSD u otros sistemas no soportados por este MVP.
- Inventario específico de contenedores, Kubernetes, WSL o hipervisores.

## 3. Matriz de elementos y fuentes

| Elemento | Linux | Windows | Observación común |
|---|---|---|---|
| Sistema operativo | `/etc/os-release` y alternativa `uname -s` | CIM `Win32_OperatingSystem` | El texto puede estar localizado |
| Nombre y versión | `NAME`, `PRETTY_NAME`, `VERSION_ID` | `Caption` y `Version` | Los formatos no son idénticos |
| Kernel | `uname -r` | `Win32_OperatingSystem.Version` | En Windows el campo `kernel` repite la versión del SO |
| Arquitectura | `uname -m` | `PROCESSOR_ARCHITECTURE` | Los nombres pueden diferir (`x86_64`, `AMD64`, etc.) |
| Hostname y usuario | `/proc/sys/kernel/hostname`, `USER`/`LOGNAME`, `id` | `COMPUTERNAME`, `USERNAME` | Son datos potencialmente sensibles |
| Uptime | Primer valor de `/proc/uptime` | `LastBootUpTime` convertido a fecha | Es una aproximación; suspensión o hibernación pueden afectarlo |
| Número de CPU | `available_parallelism` | `NUMBER_OF_PROCESSORS` | Pueden reflejar cuotas, contenedores o CPU groups |
| Modelo de CPU | Primera entrada útil de `/proc/cpuinfo` | Primera entrada de `Win32_Processor` | Se informa un solo modelo |
| Memoria total | `MemTotal` de `/proc/meminfo` | `TotalVisibleMemorySize` | Se normaliza a bytes |
| Memoria disponible | `MemAvailable`, con `MemFree` como alternativa | `FreePhysicalMemory` | `MemAvailable` no es sinónimo de `MemFree` |
| Memoria libre | `MemFree` | Se reutiliza el valor disponible | El significado puede diferir entre sistemas |
| Almacenamiento | `df -T -P -k`; alternativa `df -P -k` | CIM `Win32_LogicalDisk`, DriveType 3 | Linux clasifica `fixed`, `pseudo` y `network`; Windows solo fixed |
| Red | `ip -o addr show` y `ip -o link show`; alternativa `hostname -I` | CIM `Win32_NetworkAdapterConfiguration` con IPEnabled | Solo red local; la alternativa no obtiene nombre de interfaz ni MAC |
| Procesos | Directorios numéricos de `/proc` y archivo `comm` | `Get-Process`, ordenados por PID | Se guardan PID y nombre, no argumentos |
| Entorno | Lista blanca de variables del proceso | La misma lista blanca | No se vuelca todo el entorno |
| Dependencias | Utilidades del sistema y `/proc` | PowerShell/CIM o PowerShell 7 | Deben validarse en cada entorno |
| Permisos | Lectura de `/proc` y ejecución de utilidades | CIM/WMI; algunos datos pueden requerir administrador | No se eleva automáticamente |
| Compilación | Rust/Cargo 1.70+ | Rust/Cargo 1.70+ | Sin crates Rust externos |
| Salida y configuración | Idénticas | Idénticas | Misma interfaz y esquema |

## 4. Diferencias semánticas relevantes

### Sistema y hardware

- Linux y Windows expresan la memoria en bytes en el informe, pero las fuentes y la
  semántica de “disponible” no son equivalentes.
- `available_parallelism` puede reflejar límites de contenedores; `NUMBER_OF_PROCESSORS`
  puede variar con CPU groups. No deben compararse como si midieran lo mismo.
- El uptime de Windows se calcula desde el arranque y puede verse afectado por
  suspensión o hibernación, igual que el valor de Linux puede reflejar el comportamiento
  del kernel.

### Almacenamiento

- Linux usa `df`, por lo que el inventario incluye montajes. Cada entrada recibe un
  tipo: `fixed`, `pseudo` o `network`.
- Windows enumera discos lógicos fijos (`DriveType = 3`). No equivale exactamente a
  todos los montajes de Linux.
- Los checks de espacio solo evalúan discos `fixed`; los montajes `pseudo` y `network`
  no generan falsos positivos.
- Se muestran como máximo 32 discos y se marca `disk_truncated` cuando corresponde.

### Red y procesos

- La red no realiza conexiones externas. Una dirección link-local cuenta como no
  loopback para esta comprobación, pero no demuestra conectividad.
- `hostname -I` solo proporciona direcciones; nombre de interfaz y MAC quedan vacíos o
  `unknown`.
- En Linux se lee `comm`, no la línea de comandos completa, para reducir la exposición
  de argumentos sensibles.
- En Windows se obtiene `ProcessName`, no la ruta ejecutable ni los argumentos.
- Se muestran como máximo 50 procesos. `processes_shown` indica cuántos se escriben y
  `processes_truncated` indica si se omitió parte de la muestra.

## 5. Configuración comparada

| Aspecto | Linux | Windows | Decisión común |
|---|---|---|---|
| CLI | Mismas opciones | Mismas opciones | Interfaz estable |
| Archivo | `key = value`, sección `[diagnostic]` opcional | Idéntico | Sin dependencia TOML o JSON |
| Entorno | Variables `DXDIAG_*` | Idénticas | Precedencia CLI > archivo > entorno |
| Salida | stdout, archivo o `-` | Idéntico | Misma serialización |
| Formatos | `text`, `json` | Idénticos | Valores exactos |
| Secciones | `all` o lista separada por comas | Idénticas | Alias `disk`, `process`, `env` |
| Valores booleanos | `true/false`, `1/0`, `yes/no`, `on/off` | Idénticos | Aplicables a `strict` y `verbose` |
| Ejecución | Utilidades del sistema | PowerShell/CIM | Requiere pruebas específicas |
| Permisos | Lectura local | CIM/WMI, posiblemente administrador | No se solicitan credenciales |

## 6. Checks y umbrales comunes

| Check | Condición | Estado |
|---|---|---|
| `system.identified` | `os` presente y distinto de `unknown` | `pass`; si no, `warn` |
| `hardware.memory` | Total mayor que cero y disponible inferior al 10 % | `warn` |
| `hardware.memory` | Total cero | `skip` |
| `hardware.memory` | Resto de casos con datos | `pass` |
| `storage.space` | Disco fixed con menos del 1 % libre | `fail` |
| `storage.space` | Disco fixed con menos del 10 % o menos de 1 GiB libre | `warn` |
| `storage.space` | Resto de discos fixed con datos | `pass` |
| `storage.space` | Sin discos fixed con datos | `skip` |
| `network.local_interfaces` | Alguna dirección no loopback | `pass` |
| `network.local_interfaces` | Solo loopback, unspecified o sin direcciones | `warn` |
| `processes.enumerated` | Conteo mayor que cero | `pass`; cero: `warn` |
| `environment.allowlist` | Variables permitidas presentes | `pass`; ninguna: `skip` |
| `collector.*` | Error al obtener una sección | `fail` |
| Todos | `strict` activo | Cualquier `warn` o `fail` produce código 1 |

## 7. Riesgos y mitigaciones

| Riesgo | Mitigación implementada | Limitación restante |
|---|---|---|
| Utilidad ausente | Alternativa cuando existe y error parcial visible | Algunos datos quedan `unknown` |
| Informe excesivamente grande | Límites de discos, direcciones y procesos | Los contadores representan el total |
| Secretos en el entorno | Lista blanca de variables | Rutas, IP y nombres todavía son sensibles |
| Datos no comparables | Campos normalizados y esquema común | La semántica del SO difiere |
| Errores de permisos | Errores `collector.*` y secciones parciales | No se intentan elevar privilegios |
| Validación en un solo equipo Windows | Analizadores probados con muestras y ejecución CLI registrada en `AGENTE.md` | Falta probar otras versiones de Windows y PowerShell |

## 8. Recomendación por fases

1. **MVP actual:** inventario local, checks básicos, texto/JSON y configuración.
2. **Iteración opcional:** logs de arranque, SMART y métricas de CPU/memoria en tiempo real.
3. **Módulo posterior:** conectividad externa solo si se solicita expresamente y de forma
   opcional; nunca como requisito para generar el informe base.
4. **Fuera de esta etapa:** remediación, cambios de sistema o recopilación de credenciales.

## 9. Validación y valoración final

- La compilación, las pruebas (26) y la ejecución integral se verificaron en Linux y en
  Windows (Git Bash), según el registro de `AGENTE.md`.
- Los analizadores de Windows también se probaron con registros de ejemplo. La
  compatibilidad de PowerShell/CIM conviene repetirla en otros equipos y versiones de
  Windows antes de producción.
- Antes de producción se recomienda probar Windows 10/11 y distribuciones Linux con
  `iproute2`, sin `ip` y con permisos restringidos.
- Las fuentes locales, los datos parciales y la lista blanca de entorno mantienen el
  diagnóstico portable y evitan volcar secretos.
