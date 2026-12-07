use mini_nube_data_models::SensorRecord;
use rusqlite::{params, Connection};

use crate::error::DbError;
use crate::repository::{count_existing, get_or_create_device, log_ingestion, IngestionLogEntry};
use crate::tables::DataTable;

// MARK: Destino de los sensores

/// Dispositivo y tabla de destino de un conjunto de registros de sensores.
struct SensorTarget<'a> {
    device_type: &'a str,
    device_id: &'a str,
    table: &'a str,
}

// MARK: Inserción de registros de sensores

/// Inserta los registros de un fichero HSU en `datos_hsu` y registra la ingesta.
pub fn insert_hsu_records(
    conn: &mut Connection,
    plant_id: &str,
    ncu_id: &str,
    hsu_id: &str,
    file_name: &str,
    hash: &str,
    records: &[SensorRecord],
) -> Result<usize, DbError> {
    let target = SensorTarget {
        device_type: "HSU",
        device_id: hsu_id,
        table: DataTable::Hsu.table_name(),
    };
    insert_sensor_records(conn, plant_id, ncu_id, &target, file_name, hash, records)
}

/// Inserta los registros de un fichero NCU_SENSORS en `datos_ncu_sensor` y registra la ingesta.
pub fn insert_ncu_sensor_records(
    conn: &mut Connection,
    plant_id: &str,
    ncu_id: &str,
    file_name: &str,
    hash: &str,
    records: &[SensorRecord],
) -> Result<usize, DbError> {
    let target = SensorTarget {
        device_type: "NCU",
        device_id: ncu_id,
        table: DataTable::NcuSensor.table_name(),
    };
    insert_sensor_records(conn, plant_id, ncu_id, &target, file_name, hash, records)
}

fn insert_sensor_records(
    conn: &mut Connection,
    plant_id: &str,
    ncu_id: &str,
    target: &SensorTarget,
    file_name: &str,
    hash: &str,
    records: &[SensorRecord],
) -> Result<usize, DbError> {
    let device_row_id =
        get_or_create_device(conn, plant_id, ncu_id, target.device_type, target.device_id)?;
    if records.is_empty() {
        return Ok(0);
    }

    let timestamps: Vec<i64> = records.iter().map(|r| r.timestamp).collect();
    let existing = count_existing(conn, target.table, device_row_id, &timestamps)?;
    let new_rows = records.len().saturating_sub(existing);

    let start_timestamp = records.first().map(|r| r.timestamp);
    let end_timestamp = records.last().map(|r| r.timestamp);

    let sql = format!(
        r#"
        INSERT OR REPLACE INTO {}
            (dispositivo_id, timestamp, main_battery, internal_temp,
             wind_speed, wind_direction, wind_level, snow_level, irradiance,
             wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        target.table
    );

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare_cached(&sql)?;
        for r in records {
            stmt.execute(params![
                device_row_id,
                r.timestamp,
                r.main_battery,
                r.internal_temp,
                r.wind_speed,
                r.wind_direction,
                r.wind_level,
                r.snow_level,
                r.irradiance,
                if r.wind_alarm { 1 } else { 0 },
                if r.gusty_wind_alarm { 1 } else { 0 },
                if r.snow_alarm { 1 } else { 0 },
                if r.snow_sensor_com_error { 1 } else { 0 },
            ])?;
        }
    }
    tx.commit()?;

    log_ingestion(
        conn,
        &IngestionLogEntry {
            plant_id,
            ncu_id,
            file_name,
            data_type: target.table,
            new_rows,
            updated_rows: existing,
            start_timestamp,
            end_timestamp,
            hash,
        },
    )?;

    Ok(records.len())
}
