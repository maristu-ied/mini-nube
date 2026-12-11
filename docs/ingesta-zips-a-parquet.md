# Ingesta de ZIPs diarios a Parquet

El crate `zip_to_parquet` convierte los CSV de ZIPs diarios directamente a Parquet, usando `csv_reader` y `parquet_writer`, sin crear ni modificar una base SQLite. El ejecutable disponible es `main_ingest_of_zips`.

## Estado actual

**Se convierten los cinco tipos: estado NCU, eventos NCU, sensores NCU, TCU y HSU.** Cada tipo puede importarse aunque los demás no estén presentes:

| Prefijo del CSV | Estado de la conversión | Tipo de salida |
| --- | --- | --- |
| `NCU_` (estado general) | Disponible | `ncu_telemetry` |
| `NCU_EVENT_LOG_` | Disponible | `ncu_event_log` |
| `NCU_SENSORS_` | Disponible | `ncu_sensor_telemetry` |
| `TCU_` | Disponible | `tcu_telemetry` |
| `HSU_` | Disponible | `hsu_telemetry` |

No quedan tipos reconocidos pendientes de conversión: todos sus CSV se leen y validan, incluidos los HSU. Un CSV reconocido malformado produce error, no un warning de funcionalidad no disponible. Los prefijos específicos de eventos y sensores NCU se distinguen del prefijo de estado general.

## Uso

Ejecutar desde la raíz del workspace:

```bash
cargo run --release --bin main_ingest_of_zips -- \
  --input-dir /ruta/zips \
  --output-dir /ruta/parquets \
  --plant-id PLANTA \
  --ncu-id NCU_1
```

Las cuatro opciones son obligatorias y no tienen valores predeterminados:

| Opción | Descripción |
| --- | --- |
| `--input-dir` | Directorio que contiene los ZIPs diarios. |
| `--output-dir` | Raíz de salida, que debe existir y ser un directorio. |
| `--plant-id` | Planta común a todos los ZIPs seleccionados. |
| `--ncu-id` | NCU común a todos los ZIPs seleccionados. |

El comando no crea la raíz de salida. Sí crea los subdirectorios de partición necesarios dentro de ella.

## Selección y contenido de los ZIPs

- Solo se seleccionan archivos con nombre exacto `YYYY-MM-DD.zip`, directamente en el directorio de entrada, sin recorrer subdirectorios.
- Se procesan por fecha ascendente, del más antiguo al más reciente.
- Nombres como `datos.zip`, `2026-7-29.zip`, `2026-07-29-copia.zip` o con extensión `.ZIP` se ignoran.
- Un nombre con el formato exacto pero fecha imposible, como `2026-02-30.zip`, produce error.
- Si no hay ZIP seleccionables ni fechas imposibles, el comando termina correctamente e informa de 0 ZIP, sin modificar datos.
- Cada ZIP corresponde a la planta y NCU indicadas mediante argumentos y contiene los datos disponibles de un día.
- Los CSV para convertir deben estar en la raíz del ZIP. No se buscan en carpetas internas.
- Los archivos auxiliares y los CSV de prefijos desconocidos se ignoran para la conversión. Un ZIP sin ningún CSV reconocido en su raíz produce error.
- Se rechazan varios CSV reconocidos del mismo tipo y equipo; no se elige uno ni se combinan silenciosamente.

El orden de procesamiento de tipos es estado NCU, eventos NCU, sensores NCU, TCU y HSU, independientemente del orden de entradas del ZIP. Se publican únicamente los Parquet de los tipos que tengan datos; el primer error real detiene el procesamiento.

## Validación y transformación de los CSV NCU

Estado y sensores se leen con las reglas de `csv_reader`: separador `;`, cabecera con todas las columnas esperadas y validación de sus booleanos y números opcionales. Una cabecera incompleta o un valor inválido produce error, incluso si el fichero no llega a aportar filas al Parquet.

El log de eventos no tiene cabecera: cada línea contiene `timestamp;evento`. Se ignoran las líneas vacías y los separadores posteriores al primero forman parte del texto del evento. Una línea no vacía sin separador produce error.

Todos los timestamps deben pertenecer al día UTC del nombre del ZIP. Por ejemplo, `2026-07-29.zip` admite registros desde `2026-07-29 00:00:00` hasta antes de `2026-07-30 00:00:00`. Los registros fuera de ese intervalo producen error; no se omiten ni se exportan en otro día. La fecha del nombre del CSV no determina la partición ni se valida adicionalmente.

En estado y sensores, para un mismo timestamp se conserva la última aparición del CSV original y las filas supervivientes se ordenan por timestamp. Los campos opcionales vacíos de sensores se conservan como nulos. Para reproducir la persistencia REAL de SQLite, `NaN` se convierte en nulo y `-0.0` en `0.0`; los infinitos se conservan.

En eventos, la clave de duplicado incluye timestamp y texto. Los eventos distintos con igual timestamp se conservan; las repeticiones exactas se colapsan. Se ordenan por timestamp y, en los empates, por el orden de las últimas apariciones de los eventos supervivientes: `A, B, A` con igual timestamp produce `B, A`. Esto reproduce el orden por identificador de fila después de `INSERT OR REPLACE` en SQLite.

Para los tres tipos, el resultado tiene los mismos datos, esquema y orden que ingestar ese CSV en SQLite inicialmente vacío y exportarlo con `db_to_parquet` para la misma identidad, salvo la ruta adicional por NCU. No se exige igualdad binaria de archivos.

Los timestamps se interpretan como epoch en segundos UTC y se escriben en la columna `time` de Parquet en milisegundos UTC. Se mantienen los esquemas de `parquet_writer`, compresión ZSTD y grupos de hasta 20 000 filas. Cada CSV puede mantenerse completo en memoria durante su conversión; se libera su información antes de convertir el siguiente tipo y no se relee para validarlo.

## Conversión incremental de TCU y HSU

Todos los equipos de la misma planta, NCU, día y tipo se escriben en un único Parquet: `tcu_telemetry` para TCU y `hsu_telemetry` para HSU, sin particionar por equipo. Los identificadores se obtienen con las convenciones de `csv_reader`: por ejemplo, `TCU_001_2026-07-29.csv` identifica `TCU_001` y `HSU_230_2026-07-29.csv` identifica `HSU_230`. Más de un CSV para un mismo tipo e identificador produce error.

Dentro de cada tipo, los CSV se procesan por identificador en orden textual ascendente, como en SQLite (`TCU_10` precede a `TCU_2`, y `HSU_10` a `HSU_2`). Cada CSV se lee una sola vez, se validan todos sus registros contra el día UTC del ZIP y se conserva la última aparición por timestamp. Dentro del equipo, las filas se escriben por timestamp ascendente. Los timestamps coincidentes de equipos distintos no se deduplican entre sí.

Los HSU reutilizan el lector y los modelos de sensores, pero su salida incluye `hsu_id` y permanece separada de `ncu_sensor_telemetry`. Los datos de sensores NCU nunca se mezclan ni deduplican con los equipos HSU.

Se conservan las validaciones de cabeceras, booleanos, números y textos opcionales de los lectores existentes. Los campos REAL reproducen el comportamiento SQLite descrito para sensores, incluidos `NaN`, cero negativo e infinitos. Se mantienen los esquemas, milisegundos UTC, compresión ZSTD y grupos de hasta 20 000 filas de `parquet_writer`.

La escritura es incremental: se mantiene en memoria un solo CSV de equipo, un bloque de hasta 20 000 registros de salida y los buffers del escritor. Tras escribir sus bloques se libera la información del equipo antes de leer el siguiente; no se acumula todo el conjunto TCU o HSU ni se relee para validarlo.

Un equipo con un CSV válido sin registros no aporta filas ni impide exportar los demás. Si todos los equipos de un tipo están vacíos, se conserva su Parquet anterior y no se genera uno vacío. Si hay datos, el nuevo Parquet sustituye todo el conjunto de ese tipo, sin recuperar filas de equipos ausentes o vacíos desde el fichero anterior.

Cada Parquet se construye en un temporal y solo se publica después de procesar todos los equipos de ese tipo y cerrar correctamente el escritor. Si un equipo posterior falla, incluso después de escribir grupos de otros equipos, se elimina el temporal propio y se conserva el Parquet anterior del tipo; si no había ninguno, no se publica un fichero incompleto. Un fallo en TCU detiene la ejecución antes de HSU y de los ZIP siguientes. Un fallo en HSU, el último tipo, impide procesar los ZIP siguientes y conserva los tipos NCU y TCU ya publicados.

## Estructura de salida

La conversión directa añade una partición por NCU:

```text
<salida>/<tipo>/<plant_id>/<ncu_id>/<AAAA>/<MM>/<DD>/data.parquet
```

Ejemplo de las salidas disponibles:

```text
/ruta/parquets/ncu_telemetry/PLANTA/NCU_1/2026/07/29/data.parquet
/ruta/parquets/ncu_event_log/PLANTA/NCU_1/2026/07/29/data.parquet
/ruta/parquets/ncu_sensor_telemetry/PLANTA/NCU_1/2026/07/29/data.parquet
/ruta/parquets/tcu_telemetry/PLANTA/NCU_1/2026/07/29/data.parquet
/ruta/parquets/hsu_telemetry/PLANTA/NCU_1/2026/07/29/data.parquet
```

El año se representa con cuatro dígitos y el mes y el día con dos. La exportación existente `db_to_parquet` no cambia: sigue agrupando por tipo, planta y día, sin la carpeta de NCU.

## Reimportación y tratamiento de errores

Una reimportación sustituye el Parquet completo del tipo con los datos del nuevo ZIP, sin añadir filas al fichero anterior ni conservar timestamps que ya no aparezcan. Esto permite importar un ZIP descargado con el día aún en curso y sustituirlo después con su versión completa.

Los tipos ausentes o cuyos CSV válidos no contienen registros conservan sus salidas anteriores. Si no había Parquet, no se genera uno vacío. Un ZIP que solo contiene CSV de tipos disponibles válidos sin registros termina correctamente sin modificar Parquet.

Cada Parquet se construye en un temporal exclusivo junto al destino y solo se publica al cerrarse correctamente. Ante un error de lectura, validación o escritura, se conserva el fichero anterior de ese tipo; si no existía, no se publica uno incompleto.

El primer error detiene el comando: no se continúa con los tipos ni los ZIPs siguientes. Si fallan los eventos, se conserva su Parquet anterior y no se procesan sensores; el estado ya publicado permanece. Si fallan los sensores, permanecen el estado y los eventos ya publicados, y se conserva el Parquet anterior de sensores. Los Parquet ya publicados no se revierten. No hay transacción global ni una segunda lectura de los CSV para validarlos antes de empezar a publicar resultados.

## Seguridad y temporales

- Cada ZIP se extrae en una carpeta temporal exclusiva.
- Se rechazan rutas absolutas, rutas que puedan escapar de esa carpeta y enlaces simbólicos dentro del ZIP, incluidos los archivos auxiliares que no se convierten.
- `plant_id` y `ncu_id` no pueden estar vacíos, ser `.` o `..`, ni contener `/` o `\`.
- La raíz de salida puede ser un enlace simbólico a un directorio existente. No se permiten enlaces simbólicos en los subdirectorios de partición, el Parquet de destino ni su temporal.
- Tras éxito o error gestionado se limpian la extracción y los Parquet temporales propios no publicados, sin eliminar temporales ajenos ni restos desconocidos.
- Una terminación abrupta puede dejar restos. No se recuperan ni eliminan automáticamente en otra ejecución.

## Diferencias respecto a la ingesta SQLite

Esta ruta no usa hashes para omitir archivos sin cambios ni registra auditoría en SQLite. Cada invocación vuelve a procesar los ZIPs seleccionados. No cambia el esquema de base de datos, la ingesta CSV a SQLite ni el comportamiento de `db_to_parquet`.

Para volver a las instrucciones generales, consulta el [README](../README.md).
