use mini_nube_data_models::EventLogRecord;
use rusqlite::{params, Connection};

use crate::error::DbError;
use crate::repository::{
    count_existing_events, get_or_create_device, log_ingestion, IngestionLogEntry,
};
use crate::tables::DataTable;

// MARK: Inserción de registros de eventos

/// Inserta los eventos de un fichero en `ncu_event_log` y registra la ingesta.
pub fn insert_event_log_records(
    conn: &mut Connection,
    plant_id: &str,
    ncu_id: &str,
    file_name: &str,
    hash: &str,
    records: &[EventLogRecord],
) -> Result<usize, DbError> {
    let device_row_id = get_or_create_device(conn, plant_id, ncu_id, "NCU", ncu_id)?;
    if records.is_empty() {
        return Ok(0);
    }

    let events: Vec<(i64, &str)> = records
        .iter()
        .map(|r| (r.timestamp, r.event.as_str()))
        .collect();
    let existing = count_existing_events(conn, device_row_id, &events)?;
    let new_rows = records.len().saturating_sub(existing);

    let start_timestamp = records.first().map(|r| r.timestamp);
    let end_timestamp = records.last().map(|r| r.timestamp);

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare_cached(
            r#"
            INSERT OR REPLACE INTO ncu_event_log (dispositivo_id, timestamp, evento)
            VALUES (?, ?, ?)
            "#,
        )?;

        for r in records {
            stmt.execute(params![device_row_id, r.timestamp, r.event])?;
        }
    }
    tx.commit()?;

    log_ingestion(
        conn,
        &IngestionLogEntry {
            plant_id,
            ncu_id,
            file_name,
            data_type: DataTable::NcuEventLog.table_name(),
            new_rows,
            updated_rows: existing,
            start_timestamp,
            end_timestamp,
            hash,
        },
    )?;

    Ok(records.len())
}
