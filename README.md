# Mini Nube

Sistema de almacenamiento e ingesta local de datos de plantas solares en SQLite. Procesa CSV de NCU, sensores, HSU, TCU y registros de eventos.

## Estructura

El proyecto es un workspace de Cargo con ocho crates:

- `crates/data_models/`: modelos de registro compartidos (`NcuRecord`, `SensorRecord`, `TcuRecord`, `EventLogRecord`), sin I/O.
- `crates/csv_reader/`: lectura, detección de tipo y parseo de CSV; produce modelos de `data_models`.
- `crates/db/`: esquema SQLite, conexión, repositorio e inserción de modelos; no conoce CSV.
- `crates/csv_to_db/`: ingesta de CSV en SQLite (hash, recorrido de carpetas y orquestación); depende de `csv_reader`, `data_models` y `db`.
- `crates/parquet_writer/`: escritura de los esquemas Parquet de Mini Nube; no lee SQLite ni CSV.
- `crates/db_to_parquet/`: lectura de las vistas SQLite, preparación de datos y gestión de la exportación.
- `crates/zip_to_parquet/`: selección de ZIPs diarios, extracción segura y conversión directa de CSV a Parquet sin SQLite; convierte estado, eventos y sensores NCU y telemetría TCU y HSU.
- `crates/cli/`: interfaz de línea de comandos y ejecutables individuales.
- `crates/csv_to_db/tests/fixtures/`: datos sintéticos para las pruebas de integración de la ingesta.

Dependencias: `csv_reader` y `db` dependen de `data_models` y no entre sí; `csv_to_db` las une y `cli` usa `csv_to_db`.
- `docs/esquema-bbdd.md`: [esquema de la base de datos](docs/esquema-bbdd.md).

## Requisitos

Se necesita Rust con Cargo. El fichero `rust-toolchain.toml` indica la versión del toolchain del proyecto.

## Ejecución

Ejecuta los comandos desde la raíz del repositorio. Las rutas predeterminadas apuntan a `data/` y se resuelven desde el directorio de trabajo. Los ejemplos siguientes requieren que existan los datos de la planta indicados; sustituye las rutas y los identificadores de planta y NCU según corresponda. `--plant-id` es obligatorio para la ingesta.

### Ingestar un fichero

```bash
cargo run --bin main_ingest_file -- --db-path data/Poggiorsini/Poggiorsini_Rust.db --plant-id Poggiorsini --ncu-id PR6-1075-DIMAURO --file-path data/Poggiorsini/PR6-1075-DIMAURO/2026-09-01/TCU_008_2026-09-01.csv
```

### Ingestar una carpeta

```bash
cargo run --release --bin main_ingest_folder -- --db-path data/Poggiorsini/Poggiorsini_Rust.db --plant-id Poggiorsini --ncu-id PR6-1075-DIMAURO --plant-folder data/Poggiorsini/PR6-1075-DIMAURO
```

### Ver el resumen de la base de datos

```bash
cargo run --bin main_resume_db -- --db-path data/Poggiorsini/Poggiorsini_Rust.db
```

### Exportar eventos NCU a Parquet

El directorio de salida debe existir antes de ejecutar el comando:

```bash
mkdir -p parquets
cargo run --bin main_to_parquet -- --db-path data/Poggiorsini/Poggiorsini_Rust.db --output-path parquets
```

El CLI crea dentro de `parquets/` una estructura diaria de este tipo:

```text
ncu_event_log/<plant_id>/<year>/<month>/<day>/data.parquet
ncu_telemetry/<plant_id>/<year>/<month>/<day>/data.parquet
ncu_sensor_telemetry/<plant_id>/<year>/<month>/<day>/data.parquet
hsu_telemetry/<plant_id>/<year>/<month>/<day>/data.parquet
tcu_telemetry/<plant_id>/<year>/<month>/<day>/data.parquet
```

Por ejemplo:

```text
parquets/ncu_event_log/Poggiorsini/2026/09/01/data.parquet
parquets/ncu_telemetry/Poggiorsini/2026/09/01/data.parquet
parquets/ncu_sensor_telemetry/Poggiorsini/2026/09/01/data.parquet
parquets/hsu_telemetry/Poggiorsini/2026/09/01/data.parquet
parquets/tcu_telemetry/Poggiorsini/2026/09/01/data.parquet
```

Esta versión exporta los cinco tipos disponibles: eventos NCU, telemetría NCU, sensores NCU, telemetría HSU y telemetría TCU. Los datos de vistas de otros tipos todavía no implementadas se ignoran. Una reexportación reemplaza los `data.parquet` existentes mediante ficheros temporales y backups que se eliminan al terminar correctamente. Para consultar las opciones ejecuta:

```bash
cargo run --bin main_to_parquet -- --help
```

### Convertir ZIPs diarios a Parquet sin SQLite

El ejecutable `main_ingest_of_zips` requiere las cuatro opciones siguientes, sin valores predeterminados. La raíz de salida debe existir; los subdirectorios se crean según se necesiten:

```bash
cargo run --release --bin main_ingest_of_zips -- \
  --input-dir /ruta/zips \
  --output-dir /ruta/parquets \
  --plant-id PLANTA \
  --ncu-id NCU_1
```

Solo se procesan archivos `YYYY-MM-DD.zip` directamente en el directorio indicado, del más antiguo al más reciente. Los CSV deben estar en la raíz del ZIP. Todos sus registros deben pertenecer al día UTC del nombre del ZIP; una fecha imposible, un CSV inválido o un registro de otro día detienen la ejecución. Si no hay ZIP seleccionables, se informa de 0 ZIP y termina correctamente sin cambios.

**Convierte los cinco tipos: estado NCU, eventos NCU, sensores NCU, TCU y HSU**, en ese orden. Los TCU y HSU se procesan por identificador textual ascendente, un CSV de equipo cada vez, añadiendo bloques a un único Parquet diario por tipo. Los datos HSU no se mezclan con los sensores NCU. Los archivos auxiliares se ignoran para la conversión y un ZIP sin CSV reconocidos produce error.

La salida añade una partición por NCU, a diferencia de `db_to_parquet`:

```text
<salida>/ncu_telemetry/<plant_id>/<ncu_id>/<AAAA>/<MM>/<DD>/data.parquet
```

En estado, sensores y cada equipo TCU o HSU, para un mismo timestamp se conserva la última fila del CSV y las filas se ordenan por timestamp. En eventos se deduplica por timestamp y texto; los eventos distintos con igual timestamp se conservan y ordenan según su última aparición original. Una reimportación sustituye el Parquet completo de ese tipo, sin combinarlo con el anterior. Los tipos ausentes o sin registros conservan sus salidas existentes y no generan Parquet vacíos.

Cada Parquet se escribe en un temporal exclusivo junto al destino y solo se publica al terminar correctamente. Ante error se conserva el fichero anterior de ese tipo y se detiene el comando, sin revertir los Parquet ya publicados. Se limpian únicamente los temporales propios tras éxito o error gestionado; no se recuperan restos de terminaciones abruptas. Se rechazan rutas peligrosas y enlaces simbólicos en el ZIP, identidades que no sean componentes de carpeta válidos y enlaces en las particiones de salida. La raíz de salida sí puede ser un enlace a un directorio existente.

Este flujo no usa hashes ni auditoría de ingesta en SQLite y no modifica las rutas ni el comportamiento de `db_to_parquet`. La documentación completa está en [Ingesta de ZIPs diarios a Parquet](docs/ingesta-zips-a-parquet.md).

### CLI unificado

```bash
cargo run --bin mini-nube -- ingest-file --db-path ... --plant-id ... --ncu-id ... --file-path ...
cargo run --bin mini-nube -- ingest-folder --db-path ... --plant-id ... --ncu-id ... --plant-folder ...
cargo run --bin mini-nube -- resume-db --db-path ...
```

Para consultar las opciones y sus valores predeterminados, utiliza `--help` en el ejecutable o subcomando correspondiente.

## Pruebas

Desde la raíz, ejecuta la suite completa con:

```bash
cargo test
```

Las pruebas de integración utilizan datos sintéticos incluidos en el repositorio y no necesitan datos locales de la planta.
