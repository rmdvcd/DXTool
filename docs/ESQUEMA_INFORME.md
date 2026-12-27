# Esquema del informe

`dxdiag` usa el mismo modelo para las salidas `text` y `json`. En JSON, los valores de
los campos de sección son cadenas de texto; los números se representaron así para
mantener un esquema estable entre plataformas. `collected_at_unix` sí es un número.

## Campos principales

| Campo | Tipo | Descripción |
|---|---|---|
| `tool` | string | Nombre del programa: `dxdiag` |
| `version` | string | Versión del paquete Cargo |
| `collected_at` | string | Fecha y hora UTC en formato ISO 8601 |
| `collected_at_unix` | number | Segundos UTC desde la época Unix |
| `platform` | string | `linux`, `windows` o el nombre de una plataforma no soportada |
| `sections` | array | Secciones seleccionadas, en orden estable |
| `checks` | array | Resultados de los checks y errores de recolección |
| `errors` | array | Mensajes de error parciales |

Cada sección tiene esta forma:

```json
{
  "name": "system",
  "fields": [
    { "key": "os", "value": "Sistema de ejemplo" }
  ]
}
```

Cada check tiene esta forma:

```json
{
  "id": "hardware.memory",
  "section": "hardware",
  "status": "pass",
  "message": "memoria disponible: 1024 de 4096 bytes"
}
```

## Secciones y campos

### `system`

| Campo | Descripción |
|---|---|
| `platform` | `linux` o `windows` |
| `os` | Nombre legible del sistema operativo |
| `os_name` | Nombre base del sistema operativo |
| `version` | Versión reportada por la fuente |
| `kernel` | Kernel Linux o versión del SO Windows |
| `architecture` | Arquitectura reportada por el sistema |
| `hostname` | Nombre del equipo |
| `user` | Usuario actual cuando está disponible |
| `uptime_seconds` | Uptime redondeado a segundos |
| `cpu_count` | Número de CPUs observado |

### `hardware`

| Campo | Descripción |
|---|---|
| `cpu_model` | Modelo de la primera CPU reportada |
| `memory_total_bytes` | Memoria física total en bytes |
| `memory_available_bytes` | Memoria disponible en bytes |
| `memory_free_bytes` | Memoria libre reportada; en Windows coincide con disponible |

### `storage`

| Campo | Descripción |
|---|---|
| `disk_count` | Total de entradas encontradas antes del límite |
| `disk_truncated` | `true` si se omitieron entradas |
| `disk.N.name` | Fuente o unidad lógica |
| `disk.N.filesystem` | Sistema de archivos, si está disponible |
| `disk.N.kind` | `fixed`, `pseudo` o `network` |
| `disk.N.size_bytes` | Capacidad en bytes |
| `disk.N.available_bytes` | Espacio disponible en bytes |
| `disk.N.mount` | Punto de montaje o unidad lógica |

Se escriben como máximo 32 entradas `disk.N`.

### `network`

| Campo | Descripción |
|---|---|
| `interface_count` | Número de nombres de interfaz únicos observados |
| `address_count` | Total de direcciones encontradas antes del límite |
| `addresses_truncated` | `true` si se omitieron direcciones |
| `interface.N.name` | Nombre o descripción de la interfaz |
| `interface.N.address` | Dirección con prefijo cuando la fuente lo incluye |
| `interface.N.family` | `ipv4`, `ipv6` o valor de la fuente |
| `interface.N.mac` | MAC cuando está disponible; vacío si no |

Se escriben como máximo 64 entradas `interface.N`.

### `processes`

| Campo | Descripción |
|---|---|
| `process_count` | Total de procesos enumerados |
| `processes_shown` | Número de procesos escritos en el informe |
| `processes_truncated` | `true` si se omitió parte de la muestra |
| `process.N.pid` | PID del proceso |
| `process.N.name` | Nombre `comm` o `ProcessName` |

Se escriben como máximo 50 procesos.

### `environment`

Las claves son nombres de variables en minúsculas, por ejemplo `home`, `user`, `path`,
`username` o `computername`. Solo se incluyen variables de la lista blanca del código.

## Estados de checks

| Estado | Significado |
|---|---|
| `pass` | La condición evaluada se cumple |
| `warn` | Hay una condición que merece revisión |
| `fail` | Falló una comprobación o un recolector |
| `skip` | No hay datos suficientes para evaluarla |

Los errores de recolección también aparecen en `errors` con el prefijo de la sección. El
ID del check asociado comienza con `collector.`.

## Códigos de salida

| Código | Significado |
|---|---|
| `0` | Informe generado; también si hay problemas sin `--strict` |
| `1` | `--strict` está activo y existe al menos un `warn` o `fail` |
| `2` | Error de argumentos, configuración o escritura del archivo |

## Ejemplo mínimo

```json
{
  "tool": "dxdiag",
  "version": "0.1.0",
  "collected_at": "2026-01-01T00:00:00Z",
  "collected_at_unix": 1767225600,
  "platform": "linux",
  "sections": [],
  "checks": [],
  "errors": []
}
```

El ejemplo es ilustrativo: una ejecución normal incluye las secciones seleccionadas y
sus checks.
