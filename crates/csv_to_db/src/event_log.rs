use std::path::Path;

use mini_nube_csv::read_event_log_csv;
use mini_nube_db::{insert_event_log_records, DataTable};
use rusqlite::Connection;

use crate::error::IngestError;
use crate::hash::pending_file;

const TABLE: DataTable = DataTable::NcuEventLog;

/// Ingesta un fichero NCU_EVENT_LOG (sin cabecera).
pub fn ingest_event_log(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
) -> Result<usize, IngestError> {
    ingest_event_log_internal(conn, csv_path, plant_id, ncu_id, false)
}

pub(crate) fn ingest_event_log_internal(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
    force: bool,
) -> Result<usize, IngestError> {
    let path = csv_path.as_ref();
    let Some(file) = pending_file(conn, path, plant_id, ncu_id, TABLE, force)? else {
        return Ok(0);
    };

    let records = read_event_log_csv(path)?;
    Ok(insert_event_log_records(
        conn,
        plant_id,
        ncu_id,
        &file.file_name,
        &file.hash,
        &records,
    )?)
}
