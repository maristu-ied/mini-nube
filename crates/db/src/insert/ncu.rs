use mini_nube_data_models::NcuRecord;
use rusqlite::{params, Connection};

use crate::error::DbError;
use crate::repository::{count_existing, get_or_create_device, log_ingestion, IngestionLogEntry};
use crate::tables::DataTable;

// MARK: Inserción de registros NCU

/// Inserta los registros NCU de un fichero en `datos_ncu` y registra la ingesta.
///
/// Devuelve el número de registros recibidos; si no hay ninguno no inserta ni registra nada.
pub fn insert_ncu_records(
    conn: &mut Connection,
    plant_id: &str,
    ncu_id: &str,
    file_name: &str,
    hash: &str,
    records: &[NcuRecord],
) -> Result<usize, DbError> {
    let device_row_id = get_or_create_device(conn, plant_id, ncu_id, "NCU", ncu_id)?;
    if records.is_empty() {
        return Ok(0);
    }

    let timestamps: Vec<i64> = records.iter().map(|r| r.timestamp).collect();
    let existing = count_existing(
        conn,
        DataTable::Ncu.table_name(),
        device_row_id,
        &timestamps,
    )?;
    let new_rows = records.len().saturating_sub(existing);

    let start_timestamp = records.first().map(|r| r.timestamp);
    let end_timestamp = records.last().map(|r| r.timestamp);

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare_cached(
            r#"
            INSERT OR REPLACE INTO datos_ncu
               (dispositivo_id, timestamp, mqtt_online, gw1_online, gw2_online,
                ups_power_ok, ups_battery_low, stop_button, bluetooth_enabled)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )?;

        for r in records {
            stmt.execute(params![
                device_row_id,
                r.timestamp,
                if r.mqtt_online { 1 } else { 0 },
                if r.gw1_online { 1 } else { 0 },
                if r.gw2_online { 1 } else { 0 },
                if r.ups_power_ok { 1 } else { 0 },
                if r.ups_battery_low { 1 } else { 0 },
                if r.stop_button { 1 } else { 0 },
                if r.bluetooth_enabled { 1 } else { 0 },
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
            data_type: DataTable::Ncu.table_name(),
            new_rows,
            updated_rows: existing,
            start_timestamp,
            end_timestamp,
            hash,
        },
    )?;

    Ok(records.len())
}
