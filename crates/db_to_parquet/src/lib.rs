use std::fs;
use std::path::{Component, Path, PathBuf};

use mini_nube_parquet::{
    write_hsu_telemetry, write_ncu_event_log, write_ncu_sensor_telemetry, write_ncu_telemetry,
    write_tcu_telemetry, HsuTelemetryRecord, NcuEventRecord, NcuSensorTelemetryRecord,
    NcuTelemetryRecord, ParquetError, TcuTelemetryRecord,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use thiserror::Error;

// MARK: Errores

#[derive(Debug, Error)]
pub enum DbToParquetError {
    #[error("Error de SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("Error de Parquet: {0}")]
    Parquet(#[from] ParquetError),
    #[error("Esquema incompatible: falta la vista {0}")]
    MissingView(String),
    #[error("Esquema incompatible: falta la columna {column} en la vista {view}")]
    MissingColumn { view: String, column: String },
    #[error("Ruta de salida inválida: {0}")]
    InvalidOutput(String),
    #[error("Ya existe el backup de salida: {0}")]
    BackupExists(PathBuf),
    #[error("No se pudo sustituir {target}; el original se restauró: {restore_succeeded}")]
    ReplacementFailed {
        target: PathBuf,
        restore_succeeded: bool,
        backup: PathBuf,
    },
    #[error("Timestamp sin fecha UTC representable: {0}")]
    InvalidTimestamp(i64),
    #[error("Valor booleano inválido en {column}: {value} (timestamp {timestamp})")]
    InvalidBoolean {
        column: String,
        value: i64,
        timestamp: i64,
    },
}

// MARK: Validación

fn validate_view(conn: &Connection, view: &str, required: &[&str]) -> Result<(), DbToParquetError> {
    let exists = conn
        .prepare("SELECT 1 FROM sqlite_master WHERE type = 'view' AND name = ?")?
        .exists([view])?;
    if !exists {
        return Err(DbToParquetError::MissingView(view.to_string()));
    }

    let sql = format!("SELECT name FROM pragma_table_info('{view}')");
    let mut stmt = conn.prepare(&sql)?;
    let names: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<_, _>>()?;

    for column in required {
        if !names.iter().any(|name| name == column) {
            return Err(DbToParquetError::MissingColumn {
                view: view.to_string(),
                column: (*column).to_string(),
            });
        }
    }
    Ok(())
}

fn validate_views(conn: &Connection) -> Result<(), DbToParquetError> {
    validate_view(
        conn,
        "v_datos_hsu",
        &[
            "plant_id",
            "ncu_id",
            "hsu_id",
            "timestamp",
            "main_battery",
            "internal_temp",
            "wind_speed",
            "wind_direction",
            "wind_level",
            "snow_level",
            "irradiance",
            "wind_alarm",
            "gusty_wind_alarm",
            "snow_alarm",
            "snow_sensor_com_error",
            "year",
            "month",
            "day",
        ],
    )?;
    validate_view(
        conn,
        "v_datos_tcu",
        &[
            "plant_id",
            "ncu_id",
            "tcu_id",
            "timestamp",
            "main_state",
            "backtracking",
            "wind_from_east",
            "active_security_position",
            "angle",
            "target_angle",
            "soc",
            "remaining_capacity",
            "ps_voltage",
            "ps_current",
            "voltage",
            "current",
            "motor_voltage",
            "motor_current",
            "motor_current_peak",
            "motor_state",
            "motor_pwm",
            "daily_motor_power_consumption",
            "pcb_temp",
            "battery_temp",
            "alarms_1",
            "alarms_2",
            "hw_alarms",
            "system_monitor_status",
            "system_monitor_flags",
            "power_section_alarms",
            "year",
            "month",
            "day",
        ],
    )?;
    validate_view(
        conn,
        "v_datos_ncu",
        &[
            "plant_id",
            "ncu_id",
            "timestamp",
            "mqtt_online",
            "gw1_online",
            "gw2_online",
            "ups_power_ok",
            "ups_battery_low",
            "stop_button",
            "bluetooth_enabled",
            "year",
            "month",
            "day",
        ],
    )?;
    validate_view(
        conn,
        "v_datos_ncu_sensor",
        &[
            "plant_id",
            "ncu_id",
            "timestamp",
            "main_battery",
            "internal_temp",
            "wind_speed",
            "wind_direction",
            "wind_level",
            "snow_level",
            "irradiance",
            "wind_alarm",
            "gusty_wind_alarm",
            "snow_alarm",
            "snow_sensor_com_error",
            "year",
            "month",
            "day",
        ],
    )?;
    validate_view(
        conn,
        "v_ncu_event_log",
        &[
            "plant_id",
            "ncu_id",
            "timestamp",
            "evento",
            "year",
            "month",
            "day",
        ],
    )?;
    Ok(())
}

// MARK: Rutas

fn validate_plant_id(plant_id: &str) -> Result<(), DbToParquetError> {
    if plant_id.is_empty()
        || plant_id == "."
        || plant_id == ".."
        || plant_id.contains('/')
        || plant_id.contains('\\')
    {
        return Err(DbToParquetError::InvalidOutput(format!(
            "plant_id no válido: {plant_id:?}"
        )));
    }
    if Path::new(plant_id).components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(DbToParquetError::InvalidOutput(format!(
            "plant_id no válido: {plant_id:?}"
        )));
    }
    Ok(())
}

fn ensure_safe_directory(path: &Path) -> Result<(), DbToParquetError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(DbToParquetError::InvalidOutput(format!(
                    "enlace simbólico no permitido: {}",
                    path.display()
                )));
            }
            if !metadata.is_dir() {
                return Err(DbToParquetError::InvalidOutput(format!(
                    "no es un directorio: {}",
                    path.display()
                )));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(path)?;
        }
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn ensure_output_root(output_path: &Path) -> Result<(), DbToParquetError> {
    let metadata = fs::symlink_metadata(output_path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            DbToParquetError::InvalidOutput(format!(
                "el directorio de salida no existe: {}",
                output_path.display()
            ))
        } else {
            DbToParquetError::Io(error)
        }
    })?;
    let is_dir = if metadata.file_type().is_symlink() {
        fs::metadata(output_path)?.is_dir()
    } else {
        metadata.is_dir()
    };
    if !is_dir {
        return Err(DbToParquetError::InvalidOutput(format!(
            "el directorio de salida no existe o no es un directorio: {}",
            output_path.display()
        )));
    }
    Ok(())
}

fn partition_directory(
    output_path: &Path,
    data_type: &str,
    plant_id: &str,
    year: i64,
    month: i64,
    day: i64,
) -> Result<PathBuf, DbToParquetError> {
    validate_plant_id(plant_id)?;

    let mut path = output_path.join(data_type);
    ensure_safe_directory(&path)?;
    path = path.join(plant_id);
    ensure_safe_directory(&path)?;
    path = path.join(format!("{year:04}"));
    ensure_safe_directory(&path)?;
    path = path.join(format!("{month:02}"));
    ensure_safe_directory(&path)?;
    path = path.join(format!("{day:02}"));
    ensure_safe_directory(&path)?;
    Ok(path)
}

// MARK: Sustitución protegida

fn reject_symlink_or_directory(path: &Path, label: &str) -> Result<(), DbToParquetError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(DbToParquetError::InvalidOutput(format!(
                    "enlace simbólico no permitido en {label}: {}",
                    path.display()
                )));
            }
            if !metadata.is_file() {
                return Err(DbToParquetError::InvalidOutput(format!(
                    "se esperaba un fichero {label}: {}",
                    path.display()
                )));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn temporary_path(target: &Path) -> PathBuf {
    target.with_extension("parquet.tmp")
}

fn backup_path(target: &Path) -> PathBuf {
    target.with_extension("parquet.backup")
}

fn replace_with_backup(target: &Path, temporary: &Path) -> Result<(), DbToParquetError> {
    let backup = backup_path(target);

    match fs::symlink_metadata(&backup) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(DbToParquetError::InvalidOutput(format!(
                    "enlace simbólico no permitido en backup: {}",
                    backup.display()
                )));
            }
            if metadata.is_file() {
                return Err(DbToParquetError::BackupExists(backup));
            }
            return Err(DbToParquetError::InvalidOutput(format!(
                "se esperaba un fichero backup: {}",
                backup.display()
            )));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    match fs::symlink_metadata(target) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(DbToParquetError::InvalidOutput(format!(
                    "enlace simbólico no permitido: {}",
                    target.display()
                )));
            }
            if !metadata.is_file() {
                return Err(DbToParquetError::InvalidOutput(format!(
                    "se esperaba un fichero de salida: {}",
                    target.display()
                )));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    let target_exists = target.exists();
    if target_exists {
        fs::rename(target, &backup)?;
        if fs::rename(temporary, target).is_err() {
            match fs::rename(&backup, target) {
                Ok(()) => {
                    let _ = fs::remove_file(temporary);
                    return Err(DbToParquetError::ReplacementFailed {
                        target: target.to_path_buf(),
                        restore_succeeded: true,
                        backup: backup.clone(),
                    });
                }
                Err(_) => {
                    let _ = fs::remove_file(temporary);
                    return Err(DbToParquetError::ReplacementFailed {
                        target: target.to_path_buf(),
                        restore_succeeded: false,
                        backup,
                    });
                }
            }
        }
        fs::remove_file(&backup)?;
    } else {
        if let Err(error) = fs::rename(temporary, target) {
            let _ = fs::remove_file(temporary);
            return Err(error.into());
        }
    }

    Ok(())
}

// MARK: Exportación

#[derive(Debug)]
struct Partition {
    plant_id: String,
    year: i64,
    month: i64,
    day: i64,
}

pub fn export_ncu_event_log(db_path: &Path, output_path: &Path) -> Result<usize, DbToParquetError> {
    if output_path.as_os_str().is_empty() {
        return Err(DbToParquetError::InvalidOutput("ruta vacía".to_string()));
    }
    ensure_output_root(output_path)?;

    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    validate_views(&conn)?;

    let invalid_timestamp: Option<i64> = conn
        .query_row(
            "SELECT timestamp FROM v_ncu_event_log \
             WHERE year IS NULL OR month IS NULL OR day IS NULL \
             LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(timestamp) = invalid_timestamp {
        return Err(DbToParquetError::InvalidTimestamp(timestamp));
    }

    let mut partitions_stmt = conn.prepare(
        "SELECT DISTINCT plant_id, year, month, day \
         FROM v_ncu_event_log \
         WHERE plant_id IS NOT NULL AND year IS NOT NULL AND month IS NOT NULL AND day IS NOT NULL \
         ORDER BY plant_id, year, month, day",
    )?;
    let partitions = partitions_stmt
        .query_map([], |row| {
            Ok(Partition {
                plant_id: row.get(0)?,
                year: row.get(1)?,
                month: row.get(2)?,
                day: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut files = 0usize;
    for partition in partitions {
        let plant_id = partition.plant_id;
        let year = partition.year;
        let month = partition.month;
        let day = partition.day;
        let directory =
            partition_directory(output_path, "ncu_event_log", &plant_id, year, month, day)?;
        let target = directory.join("data.parquet");

        reject_symlink_or_directory(&target, "de salida")?;

        let backup = backup_path(&target);
        match fs::symlink_metadata(&backup) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en backup: {}",
                        backup.display()
                    )));
                }
                if metadata.is_file() {
                    return Err(DbToParquetError::BackupExists(backup));
                }
                return Err(DbToParquetError::InvalidOutput(format!(
                    "se esperaba un fichero backup: {}",
                    backup.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let temporary = temporary_path(&target);
        match fs::symlink_metadata(&temporary) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en temporal: {}",
                        temporary.display()
                    )));
                }
                if metadata.is_file() {
                    fs::remove_file(&temporary)?;
                } else {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "se esperaba un fichero temporal: {}",
                        temporary.display()
                    )));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let mut statement = conn.prepare(
            "SELECT plant_id, ncu_id, timestamp, evento \
             FROM v_ncu_event_log \
             WHERE plant_id = ? AND year = ? AND month = ? AND day = ? \
             ORDER BY ncu_id, timestamp, id",
        )?;
        let mut rows = statement.query(rusqlite::params![plant_id, year, month, day])?;

        let mut blocks: Vec<Vec<NcuEventRecord>> = Vec::new();
        let mut block = Vec::with_capacity(20_000);
        while let Some(row) = rows.next()? {
            let timestamp: Option<i64> = row.get(2)?;
            let timestamp = match timestamp {
                Some(timestamp) => timestamp,
                None => {
                    return Err(DbToParquetError::InvalidTimestamp(i64::MIN));
                }
            };
            let time_ms = timestamp
                .checked_mul(1_000)
                .ok_or(DbToParquetError::InvalidTimestamp(timestamp))?;
            block.push(NcuEventRecord {
                time_ms,
                plant_id: row.get(0)?,
                ncu_id: row.get(1)?,
                evento: row.get(3)?,
            });
            if block.len() == 20_000 {
                blocks.push(std::mem::take(&mut block));
                block = Vec::with_capacity(20_000);
            }
        }
        if !block.is_empty() {
            blocks.push(block);
        }

        if !blocks.is_empty() {
            if let Err(error) = write_ncu_event_log(&temporary, &blocks) {
                let _ = fs::remove_file(&temporary);
                return Err(error.into());
            }
            replace_with_backup(&target, &temporary)?;
            files += 1;
        }
    }

    Ok(files)
}

fn boolean_value(value: i64, column: &str, timestamp: i64) -> Result<bool, DbToParquetError> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        value => Err(DbToParquetError::InvalidBoolean {
            column: column.to_string(),
            value,
            timestamp,
        }),
    }
}

pub fn export_ncu_telemetry(db_path: &Path, output_path: &Path) -> Result<usize, DbToParquetError> {
    ensure_output_root(output_path)?;

    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    validate_views(&conn)?;

    let invalid_timestamp: Option<i64> = conn
        .query_row(
            "SELECT timestamp FROM v_datos_ncu \
             WHERE year IS NULL OR month IS NULL OR day IS NULL \
             LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(timestamp) = invalid_timestamp {
        return Err(DbToParquetError::InvalidTimestamp(timestamp));
    }

    let mut partitions_stmt = conn.prepare(
        "SELECT DISTINCT plant_id, year, month, day \
         FROM v_datos_ncu \
         WHERE plant_id IS NOT NULL AND year IS NOT NULL AND month IS NOT NULL AND day IS NOT NULL \
         ORDER BY plant_id, year, month, day",
    )?;
    let partitions = partitions_stmt
        .query_map([], |row| {
            Ok(Partition {
                plant_id: row.get(0)?,
                year: row.get(1)?,
                month: row.get(2)?,
                day: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut files = 0usize;
    for partition in partitions {
        let directory = partition_directory(
            output_path,
            "ncu_telemetry",
            &partition.plant_id,
            partition.year,
            partition.month,
            partition.day,
        )?;
        let target = directory.join("data.parquet");

        reject_symlink_or_directory(&target, "de salida")?;

        let backup = backup_path(&target);
        match fs::symlink_metadata(&backup) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en backup: {}",
                        backup.display()
                    )));
                }
                if metadata.is_file() {
                    return Err(DbToParquetError::BackupExists(backup));
                }
                return Err(DbToParquetError::InvalidOutput(format!(
                    "se esperaba un fichero backup: {}",
                    backup.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let temporary = temporary_path(&target);
        match fs::symlink_metadata(&temporary) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en temporal: {}",
                        temporary.display()
                    )));
                }
                if metadata.is_file() {
                    fs::remove_file(&temporary)?;
                } else {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "se esperaba un fichero temporal: {}",
                        temporary.display()
                    )));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let mut statement = conn.prepare(
            "SELECT plant_id, ncu_id, timestamp, mqtt_online, gw1_online, gw2_online, \
                    ups_power_ok, ups_battery_low, stop_button, bluetooth_enabled \
             FROM v_datos_ncu \
             WHERE plant_id = ? AND year = ? AND month = ? AND day = ? \
             ORDER BY ncu_id, timestamp, id",
        )?;
        let mut rows = statement.query(rusqlite::params![
            partition.plant_id,
            partition.year,
            partition.month,
            partition.day
        ])?;

        let mut blocks: Vec<Vec<NcuTelemetryRecord>> = Vec::new();
        let mut block = Vec::with_capacity(20_000);
        while let Some(row) = rows.next()? {
            let timestamp: i64 = row.get(2)?;
            let time_ms = timestamp
                .checked_mul(1_000)
                .ok_or(DbToParquetError::InvalidTimestamp(timestamp))?;
            let columns = [
                ("mqtt_online", row.get::<_, i64>(3)?),
                ("gw1_online", row.get::<_, i64>(4)?),
                ("gw2_online", row.get::<_, i64>(5)?),
                ("ups_power_ok", row.get::<_, i64>(6)?),
                ("ups_battery_low", row.get::<_, i64>(7)?),
                ("stop_button", row.get::<_, i64>(8)?),
                ("bluetooth_enabled", row.get::<_, i64>(9)?),
            ];
            let mut values = Vec::with_capacity(columns.len());
            for (column, value) in columns {
                values.push(boolean_value(value, column, timestamp)?);
            }
            block.push(NcuTelemetryRecord {
                time_ms,
                plant_id: row.get(0)?,
                ncu_id: row.get(1)?,
                mqtt_online: Some(values[0]),
                gw1_online: Some(values[1]),
                gw2_online: Some(values[2]),
                ups_power_ok: Some(values[3]),
                ups_battery_low: Some(values[4]),
                stop_button: Some(values[5]),
                bluetooth_enabled: Some(values[6]),
            });
            if block.len() == 20_000 {
                blocks.push(std::mem::take(&mut block));
                block = Vec::with_capacity(20_000);
            }
        }
        if !block.is_empty() {
            blocks.push(block);
        }

        if !blocks.is_empty() {
            if let Err(error) = write_ncu_telemetry(&temporary, &blocks) {
                let _ = fs::remove_file(&temporary);
                return Err(error.into());
            }
            replace_with_backup(&target, &temporary)?;
            files += 1;
        }
    }

    Ok(files)
}

pub fn export_ncu_sensor_telemetry(
    db_path: &Path,
    output_path: &Path,
) -> Result<usize, DbToParquetError> {
    ensure_output_root(output_path)?;

    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    validate_views(&conn)?;

    let invalid_timestamp: Option<i64> = conn
        .query_row(
            "SELECT timestamp FROM v_datos_ncu_sensor \
             WHERE year IS NULL OR month IS NULL OR day IS NULL \
             LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(timestamp) = invalid_timestamp {
        return Err(DbToParquetError::InvalidTimestamp(timestamp));
    }

    let mut partitions_stmt = conn.prepare(
        "SELECT DISTINCT plant_id, year, month, day \
         FROM v_datos_ncu_sensor \
         WHERE plant_id IS NOT NULL AND year IS NOT NULL AND month IS NOT NULL AND day IS NOT NULL \
         ORDER BY plant_id, year, month, day",
    )?;
    let partitions = partitions_stmt
        .query_map([], |row| {
            Ok(Partition {
                plant_id: row.get(0)?,
                year: row.get(1)?,
                month: row.get(2)?,
                day: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut files = 0usize;
    for partition in partitions {
        let directory = partition_directory(
            output_path,
            "ncu_sensor_telemetry",
            &partition.plant_id,
            partition.year,
            partition.month,
            partition.day,
        )?;
        let target = directory.join("data.parquet");

        reject_symlink_or_directory(&target, "de salida")?;

        let backup = backup_path(&target);
        match fs::symlink_metadata(&backup) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en backup: {}",
                        backup.display()
                    )));
                }
                if metadata.is_file() {
                    return Err(DbToParquetError::BackupExists(backup));
                }
                return Err(DbToParquetError::InvalidOutput(format!(
                    "se esperaba un fichero backup: {}",
                    backup.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let temporary = temporary_path(&target);
        match fs::symlink_metadata(&temporary) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en temporal: {}",
                        temporary.display()
                    )));
                }
                if metadata.is_file() {
                    fs::remove_file(&temporary)?;
                } else {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "se esperaba un fichero temporal: {}",
                        temporary.display()
                    )));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let mut statement = conn.prepare(
            "SELECT plant_id, ncu_id, timestamp, main_battery, internal_temp, wind_speed, \
                    wind_direction, wind_level, snow_level, irradiance, wind_alarm, \
                    gusty_wind_alarm, snow_alarm, snow_sensor_com_error \
             FROM v_datos_ncu_sensor \
             WHERE plant_id = ? AND year = ? AND month = ? AND day = ? \
             ORDER BY ncu_id, timestamp, id",
        )?;
        let mut rows = statement.query(rusqlite::params![
            partition.plant_id,
            partition.year,
            partition.month,
            partition.day
        ])?;

        let mut blocks: Vec<Vec<NcuSensorTelemetryRecord>> = Vec::new();
        let mut block = Vec::with_capacity(20_000);
        while let Some(row) = rows.next()? {
            let timestamp: i64 = row.get(2)?;
            let time_ms = timestamp
                .checked_mul(1_000)
                .ok_or(DbToParquetError::InvalidTimestamp(timestamp))?;

            let wind_alarm = boolean_value(row.get::<_, i64>(10)?, "wind_alarm", timestamp)?;
            let gusty_wind_alarm =
                boolean_value(row.get::<_, i64>(11)?, "gusty_wind_alarm", timestamp)?;
            let snow_alarm = boolean_value(row.get::<_, i64>(12)?, "snow_alarm", timestamp)?;
            let snow_sensor_com_error =
                boolean_value(row.get::<_, i64>(13)?, "snow_sensor_com_error", timestamp)?;

            block.push(NcuSensorTelemetryRecord {
                time_ms,
                plant_id: row.get(0)?,
                ncu_id: row.get(1)?,
                main_battery: row.get(3)?,
                internal_temp: row.get(4)?,
                wind_speed: row.get(5)?,
                wind_direction: row.get(6)?,
                wind_level: row.get(7)?,
                snow_level: row.get(8)?,
                irradiance: row.get(9)?,
                wind_alarm: Some(wind_alarm),
                gusty_wind_alarm: Some(gusty_wind_alarm),
                snow_alarm: Some(snow_alarm),
                snow_sensor_com_error: Some(snow_sensor_com_error),
            });
            if block.len() == 20_000 {
                blocks.push(std::mem::take(&mut block));
                block = Vec::with_capacity(20_000);
            }
        }
        if !block.is_empty() {
            blocks.push(block);
        }

        if !blocks.is_empty() {
            if let Err(error) = write_ncu_sensor_telemetry(&temporary, &blocks) {
                let _ = fs::remove_file(&temporary);
                return Err(error.into());
            }
            replace_with_backup(&target, &temporary)?;
            files += 1;
        }
    }

    Ok(files)
}

pub fn export_hsu_telemetry(db_path: &Path, output_path: &Path) -> Result<usize, DbToParquetError> {
    ensure_output_root(output_path)?;

    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    validate_views(&conn)?;

    let invalid_timestamp: Option<i64> = conn
        .query_row(
            "SELECT timestamp FROM v_datos_hsu \
             WHERE year IS NULL OR month IS NULL OR day IS NULL \
             LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(timestamp) = invalid_timestamp {
        return Err(DbToParquetError::InvalidTimestamp(timestamp));
    }

    let mut partitions_stmt = conn.prepare(
        "SELECT DISTINCT plant_id, year, month, day \
         FROM v_datos_hsu \
         WHERE plant_id IS NOT NULL AND year IS NOT NULL AND month IS NOT NULL AND day IS NOT NULL \
         ORDER BY plant_id, year, month, day",
    )?;
    let partitions = partitions_stmt
        .query_map([], |row| {
            Ok(Partition {
                plant_id: row.get(0)?,
                year: row.get(1)?,
                month: row.get(2)?,
                day: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut files = 0usize;
    for partition in partitions {
        let directory = partition_directory(
            output_path,
            "hsu_telemetry",
            &partition.plant_id,
            partition.year,
            partition.month,
            partition.day,
        )?;
        let target = directory.join("data.parquet");

        reject_symlink_or_directory(&target, "de salida")?;

        let backup = backup_path(&target);
        match fs::symlink_metadata(&backup) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en backup: {}",
                        backup.display()
                    )));
                }
                if metadata.is_file() {
                    return Err(DbToParquetError::BackupExists(backup));
                }
                return Err(DbToParquetError::InvalidOutput(format!(
                    "se esperaba un fichero backup: {}",
                    backup.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let temporary = temporary_path(&target);
        match fs::symlink_metadata(&temporary) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en temporal: {}",
                        temporary.display()
                    )));
                }
                if metadata.is_file() {
                    fs::remove_file(&temporary)?;
                } else {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "se esperaba un fichero temporal: {}",
                        temporary.display()
                    )));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let mut statement = conn.prepare(
            "SELECT plant_id, ncu_id, hsu_id, timestamp, main_battery, internal_temp, \
                    wind_speed, wind_direction, wind_level, snow_level, irradiance, \
                    wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error \
             FROM v_datos_hsu \
             WHERE plant_id = ? AND year = ? AND month = ? AND day = ? \
             ORDER BY ncu_id, hsu_id, timestamp, id",
        )?;
        let mut rows = statement.query(rusqlite::params![
            partition.plant_id,
            partition.year,
            partition.month,
            partition.day
        ])?;

        let mut blocks: Vec<Vec<HsuTelemetryRecord>> = Vec::new();
        let mut block = Vec::with_capacity(20_000);
        while let Some(row) = rows.next()? {
            let timestamp: i64 = row.get(3)?;
            let time_ms = timestamp
                .checked_mul(1_000)
                .ok_or(DbToParquetError::InvalidTimestamp(timestamp))?;

            let wind_alarm = boolean_value(row.get::<_, i64>(11)?, "wind_alarm", timestamp)?;
            let gusty_wind_alarm =
                boolean_value(row.get::<_, i64>(12)?, "gusty_wind_alarm", timestamp)?;
            let snow_alarm = boolean_value(row.get::<_, i64>(13)?, "snow_alarm", timestamp)?;
            let snow_sensor_com_error =
                boolean_value(row.get::<_, i64>(14)?, "snow_sensor_com_error", timestamp)?;

            block.push(HsuTelemetryRecord {
                time_ms,
                plant_id: row.get(0)?,
                ncu_id: row.get(1)?,
                hsu_id: row.get(2)?,
                main_battery: row.get(4)?,
                internal_temp: row.get(5)?,
                wind_speed: row.get(6)?,
                wind_direction: row.get(7)?,
                wind_level: row.get(8)?,
                snow_level: row.get(9)?,
                irradiance: row.get(10)?,
                wind_alarm: Some(wind_alarm),
                gusty_wind_alarm: Some(gusty_wind_alarm),
                snow_alarm: Some(snow_alarm),
                snow_sensor_com_error: Some(snow_sensor_com_error),
            });
            if block.len() == 20_000 {
                blocks.push(std::mem::take(&mut block));
                block = Vec::with_capacity(20_000);
            }
        }
        if !block.is_empty() {
            blocks.push(block);
        }

        if !blocks.is_empty() {
            if let Err(error) = write_hsu_telemetry(&temporary, &blocks) {
                let _ = fs::remove_file(&temporary);
                return Err(error.into());
            }
            replace_with_backup(&target, &temporary)?;
            files += 1;
        }
    }

    Ok(files)
}

pub fn export_tcu_telemetry(db_path: &Path, output_path: &Path) -> Result<usize, DbToParquetError> {
    ensure_output_root(output_path)?;

    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    validate_views(&conn)?;

    let invalid_timestamp: Option<i64> = conn
        .query_row(
            "SELECT timestamp FROM v_datos_tcu \
             WHERE year IS NULL OR month IS NULL OR day IS NULL \
             LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(timestamp) = invalid_timestamp {
        return Err(DbToParquetError::InvalidTimestamp(timestamp));
    }

    let mut partitions_stmt = conn.prepare(
        "SELECT DISTINCT plant_id, year, month, day \
         FROM v_datos_tcu \
         WHERE plant_id IS NOT NULL AND year IS NOT NULL AND month IS NOT NULL AND day IS NOT NULL \
         ORDER BY plant_id, year, month, day",
    )?;
    let partitions = partitions_stmt
        .query_map([], |row| {
            Ok(Partition {
                plant_id: row.get(0)?,
                year: row.get(1)?,
                month: row.get(2)?,
                day: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut files = 0usize;
    for partition in partitions {
        let directory = partition_directory(
            output_path,
            "tcu_telemetry",
            &partition.plant_id,
            partition.year,
            partition.month,
            partition.day,
        )?;
        let target = directory.join("data.parquet");

        reject_symlink_or_directory(&target, "de salida")?;

        let backup = backup_path(&target);
        match fs::symlink_metadata(&backup) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en backup: {}",
                        backup.display()
                    )));
                }
                if metadata.is_file() {
                    return Err(DbToParquetError::BackupExists(backup));
                }
                return Err(DbToParquetError::InvalidOutput(format!(
                    "se esperaba un fichero backup: {}",
                    backup.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let temporary = temporary_path(&target);
        match fs::symlink_metadata(&temporary) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "enlace simbólico no permitido en temporal: {}",
                        temporary.display()
                    )));
                }
                if metadata.is_file() {
                    fs::remove_file(&temporary)?;
                } else {
                    return Err(DbToParquetError::InvalidOutput(format!(
                        "se esperaba un fichero temporal: {}",
                        temporary.display()
                    )));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let mut statement = conn.prepare(
            "SELECT plant_id, ncu_id, tcu_id, timestamp, main_state, backtracking, \
                    wind_from_east, active_security_position, angle, target_angle, soc, \
                    remaining_capacity, ps_voltage, ps_current, voltage, current, \
                    motor_voltage, motor_current, motor_current_peak, motor_state, motor_pwm, \
                    daily_motor_power_consumption, pcb_temp, battery_temp, alarms_1, alarms_2, \
                    hw_alarms, system_monitor_status, system_monitor_flags, power_section_alarms \
             FROM v_datos_tcu \
             WHERE plant_id = ? AND year = ? AND month = ? AND day = ? \
             ORDER BY ncu_id, tcu_id, timestamp, id",
        )?;
        let mut rows = statement.query(rusqlite::params![
            partition.plant_id,
            partition.year,
            partition.month,
            partition.day
        ])?;

        let mut blocks: Vec<Vec<TcuTelemetryRecord>> = Vec::new();
        let mut block = Vec::with_capacity(20_000);
        while let Some(row) = rows.next()? {
            let timestamp: i64 = row.get(3)?;
            let time_ms = timestamp
                .checked_mul(1_000)
                .ok_or(DbToParquetError::InvalidTimestamp(timestamp))?;
            let backtracking = boolean_value(row.get::<_, i64>(5)?, "backtracking", timestamp)?;
            let wind_from_east = boolean_value(row.get::<_, i64>(6)?, "wind_from_east", timestamp)?;

            block.push(TcuTelemetryRecord {
                time_ms,
                plant_id: row.get(0)?,
                ncu_id: row.get(1)?,
                tcu_id: row.get(2)?,
                main_state: row.get(4)?,
                backtracking: Some(backtracking),
                wind_from_east: Some(wind_from_east),
                active_security_position: row.get(7)?,
                angle: row.get(8)?,
                target_angle: row.get(9)?,
                soc: row.get(10)?,
                remaining_capacity: row.get(11)?,
                ps_voltage: row.get(12)?,
                ps_current: row.get(13)?,
                voltage: row.get(14)?,
                current: row.get(15)?,
                motor_voltage: row.get(16)?,
                motor_current: row.get(17)?,
                motor_current_peak: row.get(18)?,
                motor_state: row.get(19)?,
                motor_pwm: row.get(20)?,
                daily_motor_power_consumption: row.get(21)?,
                pcb_temp: row.get(22)?,
                battery_temp: row.get(23)?,
                alarms_1: row.get(24)?,
                alarms_2: row.get(25)?,
                hw_alarms: row.get(26)?,
                system_monitor_status: row.get(27)?,
                system_monitor_flags: row.get(28)?,
                power_section_alarms: row.get(29)?,
            });
            if block.len() == 20_000 {
                blocks.push(std::mem::take(&mut block));
                block = Vec::with_capacity(20_000);
            }
        }
        if !block.is_empty() {
            blocks.push(block);
        }

        if !blocks.is_empty() {
            if let Err(error) = write_tcu_telemetry(&temporary, &blocks) {
                let _ = fs::remove_file(&temporary);
                return Err(error.into());
            }
            replace_with_backup(&target, &temporary)?;
            files += 1;
        }
    }

    Ok(files)
}

pub fn export_all_types(db_path: &Path, output_path: &Path) -> Result<usize, DbToParquetError> {
    let event_files = export_ncu_event_log(db_path, output_path)?;
    let ncu_files = export_ncu_telemetry(db_path, output_path)?;
    let sensor_files = export_ncu_sensor_telemetry(db_path, output_path)?;
    let hsu_files = export_hsu_telemetry(db_path, output_path)?;
    let tcu_files = export_tcu_telemetry(db_path, output_path)?;
    Ok(event_files + ncu_files + sensor_files + hsu_files + tcu_files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn sustitucion_protegida_elimina_backup() {
        let temp = TempDir::new().unwrap();
        let target = temp.path().join("data.parquet");
        let temporary = temporary_path(&target);
        fs::write(&target, b"antiguo").unwrap();
        fs::write(&temporary, b"nuevo").unwrap();

        replace_with_backup(&target, &temporary).unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"nuevo");
        assert!(!backup_path(&target).exists());
    }

    #[test]
    fn fallo_de_sustitucion_restaura_el_original() {
        let temp = TempDir::new().unwrap();
        let target = temp.path().join("data.parquet");
        let temporary = temporary_path(&target);
        fs::write(&target, b"antiguo").unwrap();

        let result = replace_with_backup(&target, &temporary);

        assert!(matches!(
            result,
            Err(DbToParquetError::ReplacementFailed {
                restore_succeeded: true,
                ..
            })
        ));
        assert_eq!(fs::read(&target).unwrap(), b"antiguo");
        assert!(!backup_path(&target).exists());
    }

    #[test]
    fn backup_existente_no_se_sustituye() {
        let temp = TempDir::new().unwrap();
        let target = temp.path().join("data.parquet");
        let temporary = temporary_path(&target);
        fs::write(&target, b"antiguo").unwrap();
        fs::write(&temporary, b"nuevo").unwrap();
        let backup = backup_path(&target);
        fs::write(&backup, b"backup").unwrap();

        assert!(matches!(
            replace_with_backup(&target, &temporary),
            Err(DbToParquetError::BackupExists(path)) if path == backup
        ));
        assert_eq!(fs::read(&target).unwrap(), b"antiguo");
        assert_eq!(fs::read(&backup).unwrap(), b"backup");
    }
}
