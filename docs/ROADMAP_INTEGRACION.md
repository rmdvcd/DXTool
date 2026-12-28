# Roadmap de integración de utilidades

## 1. Decisiones confirmadas

- **Plataformas:** Windows y Linux, con adaptadores nativos para cada sistema.
- **Interfaz:** GUI como experiencia principal; el CLI se conserva para automatización y pruebas.
- **Referencias confirmadas:** Primochenko se interpreta como HDD Regenerator y TreeWizard como un analizador de espacio en disco tipo TreeSize/WizTree.
- **Alcance:** incluir diagnóstico, copias de seguridad, recuperación y acciones controladas de alto riesgo, pero nunca como operaciones automáticas o sin confirmación.

## 2. Criterio rector

La app debe replicar **capacidades útiles**, no copiar el código, la interfaz o los binarios de las aplicaciones originales. La integración se organiza por capacidad compartida, no por una copia independiente de cada programa.

Por ejemplo, CPU-Z y HWiNFO no necesitan dos motores de inventario. Compartirán un módulo de hardware con adaptadores Windows/Linux y presentadores especializados para sensores, reportes e historial.

## 3. Matriz de funciones a replicar

| Referencia | Capacidades recomendadas | Fase y riesgo | Observaciones multiplataforma |
|---|---|---|---|
| CPU-Z | Inventario de CPU, placa base, memoria, timings y SPD; exportación de reporte. | P1 · baja | Windows: CIM/WMI y DMI. Linux: `/proc`, `/sys` y DMI. |
| Hard Disk Sentinel | Atributos SMART, salud del disco, temperatura, sectores defectuosos, alertas e historial. | P1 · baja en lectura | Windows y Linux mediante SMART cuando el dispositivo lo exponga. Las pruebas destructivas quedan aparte. |
| Task Manager | Lista de procesos, uso de CPU/memoria/disco/red, inicio y detención de procesos, aplicaciones de inicio y servicios. | P1 lectura; P3 control · media/alta | Windows: WMI y contadores del sistema. Linux: `/proc` y systemd. Detener procesos requiere confirmación. |
| Disk Benchmark | Lectura secuencial/aleatoria, IOPS, latencia y profundidad de cola; pruebas de escritura solo en un disco que no sea el del sistema. | P2 · media/alta si escribe | La prueba de escritura debe exigir selección explícita del dispositivo y confirmación. |
| MiniTool Partition Wizard | Inventario de particiones; redimensionar, mover, crear, eliminar, formatear, clonar y recuperar particiones. | P3 · crítica | Requiere simulación previa, copia de seguridad, identificación inequívoca del disco y bloqueo del disco del sistema. |
| Acronis True Image | Copia de seguridad de archivos/carpetas, imagen de disco/partición, clonación, restauración, programación y verificación. | P2 archivos; P3 imágenes · alta | Comenzar con archivos, manifiesto y suma de verificación. Las imágenes completas requieren VSS o snapshots nativos. |
| Driver Manager | Inventario de drivers, respaldo y restauración, con funciones específicas de cada plataforma. | P2 · media/alta | Windows: adaptador específico. Linux: paquetes, DKMS y módulos, sin prometer equivalencia total. |
| Driver Booster | Detección de drivers faltantes o desactualizados, descarga desde fuentes oficiales, instalación selectiva y reversión. | P3 · crítica | Sin actualizaciones automáticas. Fuentes firmadas, una instalación a la vez y punto de restauración cuando exista. |
| HWiNFO | Hardware detallado, temperaturas, voltajes, ventiladores, sensores, alertas, registro e informes. | P1 · baja en lectura | Compartir el núcleo con CPU-Z; añadir gráficos e historial en la GUI. |
| Primochenko / HDD Regenerator | SMART, escaneo de superficie y detección de sectores defectuosos; regeneración solo como módulo especializado posterior. | P1 lectura; P3 escritura · crítica | No replicar la regeneración como acción predeterminada. Requiere validación especializada y aceptación explícita del riesgo. |
| PowerShell | Ejecución controlada de scripts, automatización de tareas y administración local; no replicar el motor de PowerShell. | P2 · media/alta | Integrar `pwsh` o Windows PowerShell con lista de scripts permitidos, límite de tiempo, registros y sin ejecución remota predeterminada. |
| Recuva | Escaneo de archivos eliminados, escaneo profundo y recuperación; borrado seguro como función separada. | P2 escaneo; P3 restauración · alta | Escaneo de solo lectura primero. Restaurar siempre a otro disco y nunca sobrescribir la fuente. |
| TreeWizard / analizador de disco | Análisis de unidad/carpeta, archivos y carpetas grandes, mapa de árbol, exportación CSV/JSON y limpieza posterior. | P1 análisis; P3 limpieza · media/alta | Recorrido del sistema de archivos en ambos sistemas. Borrar o mover solo con confirmación y vista previa. |
| Antivirus portable | Escaneo de archivos/carpetas, cuarentena, actualización de definiciones e informe; integración de un motor externo. | P2 · media/alta | No replicar la base de firmas ni el motor antivirus. Integrar ClamAV u otro motor con licencia compatible. |
| Rufus | Inventario y suma de verificación de ISO/USB; creación de USB de arranque, esquema de partición y sistema de archivos. | P3 · crítica | Selección explícita del USB, bloqueo del disco del sistema, simulación previa y verificación de la imagen. |
| Ventoy | Instalación y gestión de USB multiarranque, despliegue de ISO y almacenamiento persistente. | P3 · crítica | Compartir la capa USB con Rufus, pero mantener perfiles y validaciones independientes. |

## 4. Módulos comunes propuestos

| Módulo de capacidad | Aplicaciones de referencia |
|---|---|
| `hardware` | CPU-Z, HWiNFO |
| `disk_health` | Hard Disk Sentinel, HDD Regenerator |
| `processes` | Task Manager |
| `benchmark` | Disk Benchmark |
| `partitions` | MiniTool Partition Wizard |
| `backup_restore` | Acronis True Image |
| `drivers` | Driver Manager, Driver Booster |
| `automation` | PowerShell |
| `file_recovery` | Recuva |
| `storage_analysis` | TreeWizard / TreeSize / WizTree |
| `security_scan` | Antivirus portable |
| `boot_media` | Rufus, Ventoy |

Esta división evita duplicar colectores y permite agregar futuras aplicaciones sin rehacer el núcleo.

## 5. Fases recomendadas

### Fase 0 — Fundación y seguridad

- GUI básica con navegación por módulos.
- Núcleo Rust compartido, adaptadores Windows/Linux y salida JSON/texto.
- Registro de módulos y ejecutor de tareas.
- Niveles de riesgo: `read_only`, `controlled` y `destructive`.
- Simulación previa, confirmación, cancelación, límite de tiempo y registro de auditoría.

### Fase 1 — Diagnóstico de solo lectura

- Inventario de hardware de CPU-Z/HWiNFO.
- SMART y salud de discos de Hard Disk Sentinel/HDD Regenerator.
- Lista y uso de recursos de Task Manager.
- Análisis de espacio de TreeWizard.
- Reportes exportables y panel de sensores.

### Fase 2 — Operaciones seguras y escaneo

- Benchmark de lectura y benchmark de escritura protegido.
- Copia de seguridad de archivos con manifiesto y suma de verificación.
- Inventario y respaldo de drivers.
- Escaneo antivirus mediante motor externo.
- Escaneo de solo lectura de archivos eliminados con Recuva.
- Ejecutor de scripts de PowerShell con lista de scripts permitidos.

### Fase 3 — Acciones controladas de alto riesgo

- Control de procesos, inicio de aplicaciones y servicios.
- Particionado, clonación y recuperación de particiones.
- Restauración de archivos a un destino separado.
- Actualización y restauración selectiva de drivers.
- Creación de USB de arranque con Rufus y configuración multiarranque con Ventoy.
- Imágenes completas de disco y regeneración de sectores solo con validaciones específicas.

Las acciones de la Fase 3 forman parte del alcance solicitado, pero se habilitan progresivamente después de superar las protecciones de la Fase 0.

## 6. Protecciones obligatorias

1. **Simulación previa:** mostrar exactamente qué se leerá, escribirá, borrará o formateará antes de ejecutar.
2. **Confirmación explícita:** incluir nombre, modelo, serie o tamaño del dispositivo cuando esté disponible.
3. **Bloqueo de seguridad:** impedir operaciones de escritura sobre el disco del sistema o de arranque sin un flujo separado y validado.
4. **Separación de origen y destino:** la recuperación nunca debe escribir sobre la unidad analizada.
5. **Copia de seguridad y verificación:** realizar una copia previa, comprobar espacio suficiente y suma de verificación, y permitir reversión cuando sea técnicamente posible.
6. **Fuentes confiables:** obtener drivers e ISO desde fuentes oficiales o firmadas y verificar sus hashes.
7. **Permisos mínimos:** elevar privilegios solo cuando la operación lo requiera y explicar por qué.
8. **Trazabilidad:** registrar argumentos, dispositivo, usuario, inicio, fin, resultado y errores sin guardar secretos.
9. **Sin automatización destructiva:** no instalar drivers, formatear, regenerar sectores o crear USB sin acción humana.

## 7. Qué no replicar

- Código propietario, binarios o interfaces de las aplicaciones originales.
- El motor completo de PowerShell o de un antivirus.
- Actualizaciones automáticas de drivers o cambios de disco sin supervisión.
- Funciones de regeneración de sectores presentadas como garantía de recuperación de datos.
- Funciones sin un equivalente seguro en una de las dos plataformas; se marcarán como exclusivas de Windows o Linux.

## 8. Validación propuesta

- Pruebas unitarias de analizadores y adaptadores con datos de prueba de Windows y Linux.
- Pruebas de GUI para navegación, selección de dispositivos y confirmación de acciones.
- Pruebas de seguridad que demuestren que `read_only` y la simulación previa no realizan escrituras.
- Pruebas de integración en Windows y Linux antes de habilitar cada módulo de la Fase 3.
- Revisión de licencias y fuentes de los motores externos.

## 9. Siguiente iteración recomendada

Implementar primero la Fase 0 y la Fase 1: GUI, inventario de hardware, salud SMART, lista de procesos y análisis de espacio. Después se habilitarán copias de seguridad y escaneo; las operaciones destructivas quedarán detrás de los controles de la Fase 3.
