# Configuración y ejemplos

## Precedencia

Los valores se resuelven en este orden, de mayor a menor prioridad:

1. Argumentos CLI.
2. Archivo pasado con `--config`, o indicado por `DXDIAG_CONFIG`.
3. Variables de entorno `DXDIAG_*`.
4. Valores predeterminados.

Por ejemplo, si el archivo dice `format = text`, pero se ejecuta con
`--format json`, se usa JSON.

## Archivo de configuración

El formato es intencionalmente pequeño y no requiere una dependencia de análisis:

```ini
# Comentario de línea
[diagnostic]
format = json
checks = system,hardware,storage,network
output = diagnostics.json
strict = false
verbose = false
```

La sección `[diagnostic]` es opcional. También se pueden escribir las claves al
inicio del archivo. Las líneas vacías y las líneas que comienzan por `#` o `;` se
ignoran. Los valores entre comillas simples o dobles se aceptan.

Claves válidas:

| Clave | Valores | Predeterminado |
|---|---|---|
| `format` | `text`, `json` | `text` |
| `checks` | `all` o nombres separados por comas | `all` |
| `output` | Ruta de archivo o `-` | stdout |
| `strict` | Booleano | `false` |
| `verbose` | Booleano | `false` |

Los valores booleanos admiten `true`, `false`, `1`, `0`, `yes`, `no`, `on` y `off`, sin
distinguir mayúsculas. Una clave o sección desconocida produce un error con número de
línea.

## Opciones CLI

| Opción | Descripción |
|---|---|
| `-f, --format <text\|json>` | Selecciona el formato |
| `-c, --checks <lista>` | Selecciona secciones; `all` las incluye todas |
| `-o, --output <ruta>` | Escribe el informe en un archivo; `-` usa stdout |
| `--config <ruta>` | Carga el archivo de configuración |
| `--strict` | Devuelve 1 si hay `warn` o `fail` |
| `--no-strict` | Desactiva el modo estricto |
| `-v, --verbose` | Escribe progreso en stderr |
| `--list-sections` | Enumera las secciones disponibles |
| `-h, --help` | Muestra ayuda |
| `--version` | Muestra la versión |

Las formas `--format=json`, `--checks=system,hardware` y `--output=reporte.json` también
son válidas.

## Variables de entorno

| Variable | Equivalente |
|---|---|
| `DXDIAG_FORMAT` | `--format` |
| `DXDIAG_CHECKS` | `--checks` |
| `DXDIAG_OUTPUT` | `--output` |
| `DXDIAG_CONFIG` | `--config` |
| `DXDIAG_STRICT` | `--strict` / `--no-strict` |
| `DXDIAG_VERBOSE` | `--verbose` |

## Secciones disponibles

- `system`
- `hardware`
- `storage` (alias: `disk`)
- `network`
- `processes` (alias: `process`)
- `environment` (alias: `env`)
- `all`

Ejemplo:

```bash
dxdiag --checks system,hardware,storage --format json
```

## Ejemplos por plataforma

### Linux (bash)

```bash
cargo run -- --config dxdiag.conf
cargo run -- --checks system,network --strict
DXDIAG_FORMAT=json cargo run -- --output report.json
```

### Windows (PowerShell)

```powershell
cargo run -- --config dxdiag.conf
cargo run -- --checks system,hardware --format json --output report.json
$env:DXDIAG_STRICT = "true"
cargo run -- --checks storage
```

## Códigos de salida y errores

- `0`: el informe se generó. Sin `--strict`, los problemas no cambian este código.
- `1`: con `--strict`, existe al menos un check `warn` o `fail`.
- `2`: argumentos inválidos, archivo de configuración ilegible, valor inválido o error
  al escribir el informe.

Los errores de recolector no impiden escribir las demás secciones. Se muestran en el
informe y se representan como checks `collector.*` con estado `fail`.

## Recomendaciones de operación

- Usa JSON para integraciones automatizadas y texto para revisión humana.
- No compartas informes sin revisarlos: pueden contener hostname, usuario, IP, MAC,
  rutas y nombres de procesos.
- No uses variables de entorno con secretos como parte de la configuración; la lista
  blanca del recolector está diseñada para evitar volcarlos.
- Para un primer despliegue, prueba `--checks system,hardware` y después amplía la
  selección según los permisos del equipo.
