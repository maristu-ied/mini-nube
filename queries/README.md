# Ejemplos de consultas SQLite

Los archivos SQL de esta carpeta son ejemplos que puedes ejecutar con cualquier herramienta que permita consultar SQLite. Contienen valores literales editables: no requieren parámetros enlazados ni una herramienta específica.

## Listados disponibles

| Archivo | Vista | Resultado | Valores que debes editar |
|---------|-------|-----------|--------------------------|
| `select_plantas.sql` | `v_plantas` | Plantas registradas | Ninguno |
| `select_ncus.sql` | `v_ncus` | NCUs de una planta | `PLANT_A` |
| `select_tcus.sql` | `v_tcus` | TCUs de una planta y NCU | `PLANT_A`, `NCU_001` |
| `select_hsus.sql` | `v_hsus` | HSUs de una planta y NCU | `PLANT_A`, `NCU_001` |

## Cómo utilizarlos

1. Abre la base de datos que quieras consultar, creada e inicializada por el proyecto.
2. Copia el contenido del ejemplo o abre el archivo SQL en tu herramienta.
3. Sustituye los valores entre comillas por los identificadores registrados en tu base. Si un identificador contiene una comilla simple, escríbela dos veces dentro del literal SQL.
4. Ejecuta la consulta. Puedes empezar por las plantas, después las NCUs y finalmente las TCUs o HSUs.

Los filtros de NCU siempre incluyen la planta porque una misma NCU puede tener el mismo identificador en plantas distintas. Los listados incluyen únicamente lo registrado en `dispositivos`, sin duplicados por tener múltiples muestras de datos. Una NCU aparece aunque solo se conozca por sus HSU o TCU y todavía no tenga datos propios. Una base vacía o unos filtros sin coincidencias devuelven un resultado vacío.

Las vistas se crean desde `crates/db/src/schema/views.rs` durante `initialize`, junto con el esquema. No debes crearlas ejecutando estos ejemplos. Abrir una conexión con `connect` no inicializa el esquema; los comandos de ingesta del proyecto sí llaman a `initialize`. Las vistas reflejan los dispositivos registrados posteriormente, sin tener que recrearlas ni almacenar otra copia de los datos. Sus columnas se describen en [el esquema de la base de datos](../docs/esquema-bbdd.md#vistas-de-listados).

## Datos con contexto

| Archivo | Vista | Contexto añadido | Filtro opcional de dispositivo |
|---------|-------|------------------|--------------------------------|
| `select_datos_hsu.sql` | `v_datos_hsu` | `plant_id`, `ncu_id`, `hsu_id` | `HSU_230` |
| `select_datos_tcu.sql` | `v_datos_tcu` | `plant_id`, `ncu_id`, `tcu_id` | `TCU_001` |
| `select_datos_ncu.sql` | `v_datos_ncu` | `plant_id`, `ncu_id` | No aplica |
| `select_datos_ncu_sensor.sql` | `v_datos_ncu_sensor` | `plant_id`, `ncu_id` | No aplica |
| `select_ncu_event_log.sql` | `v_ncu_event_log` | `plant_id`, `ncu_id` | No aplica |

Estos ejemplos devuelven todas las columnas originales junto con el contexto de planta y dispositivos, manteniendo los valores `NULL`, y añaden al final `year`, `month` y `day` como enteros obtenidos del timestamp en UTC. Puedes utilizar estos campos para filtrar o agrupar por año, mes o día sin modificar las tablas originales. Filtran por `PLANT_A` y `NCU_001`: sustituye ambos valores por los que quieras consultar. Los resultados se ordenan por timestamp y no tienen límite de filas.

Para filtrar por un dispositivo o por fechas, elimina el `--` inicial de las líneas `AND` opcionales y edita sus valores. Puedes activar cada filtro por separado. Los timestamps se expresan como Unix epoch en segundos UTC; el ejemplo temporal va desde `1767225600` (2026-01-01 00:00:00 UTC, incluido) hasta `1767312000` (2026-01-02 00:00:00 UTC, excluido). Así, los rangos consecutivos no se solapan.

Las vistas de datos también se crean durante `initialize` y reflejan los datos insertados posteriormente sin recrearse. No convierten timestamps a fechas de texto ni duplican los datos originales. Consulta sus columnas en [las vistas de datos](../docs/esquema-bbdd.md#vistas-de-datos).

## Rangos temporales de tablas completas

Estos ejemplos consultan directamente cada tabla con columna `timestamp`, sin filtros por planta, NCU o dispositivo:

| Archivo | Tabla |
|---------|-------|
| `select_rango_timestamp_datos_ncu.sql` | `datos_ncu` |
| `select_rango_timestamp_datos_ncu_sensor.sql` | `datos_ncu_sensor` |
| `select_rango_timestamp_datos_hsu.sql` | `datos_hsu` |
| `select_rango_timestamp_datos_tcu.sql` | `datos_tcu` |
| `select_rango_timestamp_ncu_event_log.sql` | `ncu_event_log` |

Cada consulta devuelve una fila con `timestamp_minimo` y `timestamp_maximo` en Unix epoch, `timestamp_minimo_str` y `timestamp_maximo_str` como texto UTC en formato `YYYY-MM-DD HH:MM:SS`, y `diferencia_dias` con decimales. La diferencia se calcula dividiendo los segundos transcurridos entre `86400.0`; mide la separación entre los extremos, no el número de días con datos. Si la tabla está vacía, los cinco campos son `NULL`; si hay un solo timestamp, la diferencia es `0.0`.

No se incluyen `dispositivos` ni `ingesta_log`, que no tienen una columna llamada `timestamp`.

## Auditoría de ingesta

`select_ingesta_log.sql` es el ejemplo existente para consultar la auditoría. Consulta directamente `ingesta_log` y contiene valores de planta, NCU y fichero que puedes editar; no forma parte de los nuevos listados basados en vistas.
