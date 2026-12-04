# Mini Nube

Sistema de almacenamiento e ingesta local de datos de plantas solares en SQLite. Procesa CSV de NCU, sensores, HSU, TCU y registros de eventos.

## Estructura

El proyecto es un workspace de Cargo con tres crates:

- `crates/csv_reader/`: lectura y parseo de CSV.
- `crates/db/`: esquema SQLite, conexión e ingesta.
- `crates/cli/`: interfaz de línea de comandos y ejecutables individuales.
- `crates/db/tests/fixtures/`: datos sintéticos para las pruebas de integración.
- `docs/esquema-bbdd.md`: [esquema de la base de datos](docs/esquema-bbdd.md).

## Requisitos

Se necesita Rust con Cargo. El fichero `rust-toolchain.toml` indica la versión del toolchain del proyecto.

## Ejecución

Ejecuta los comandos desde la raíz del repositorio. Las rutas predeterminadas apuntan a `data/` y se resuelven desde el directorio de trabajo. Los ejemplos siguientes requieren que existan los datos de la planta indicados; sustituye las rutas y el identificador de NCU según corresponda.

### Ingestar un fichero

```bash
cargo run --bin main_ingest_file -- --db-path data/Poggiorsini/Poggiorsini_Rust.db --ncu-id PR6-1075-DIMAURO --file-path data/Poggiorsini/PR6-1075-DIMAURO/2026-09-01/TCU_008_2026-09-01.csv
```

### Ingestar una carpeta

```bash
cargo run --release --bin main_ingest_folder -- --db-path data/Poggiorsini/Poggiorsini_Rust.db --ncu-id PR6-1075-DIMAURO --plant-folder data/Poggiorsini/PR6-1075-DIMAURO
```

### Ver el resumen de la base de datos

```bash
cargo run --bin main_resume_db -- --db-path data/Poggiorsini/Poggiorsini_Rust.db
```

### CLI unificado

```bash
cargo run --bin mini-nube -- ingest-file --db-path ... --ncu-id ... --file-path ...
cargo run --bin mini-nube -- ingest-folder --db-path ... --ncu-id ... --plant-folder ...
cargo run --bin mini-nube -- resume-db --db-path ...
```

Para consultar las opciones y sus valores predeterminados, utiliza `--help` en el ejecutable o subcomando correspondiente.

## Pruebas

Desde la raíz, ejecuta la suite completa con:

```bash
cargo test
```

Las pruebas de integración utilizan datos sintéticos incluidos en el repositorio y no necesitan datos locales de la planta.
