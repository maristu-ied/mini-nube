use std::path::Path;

use mini_nube_csv::read_tcu_csv;
use mini_nube_db::{insert_tcu_records, DataTable};
use rusqlite::Connection;

use crate::error::IngestError;
use crate::hash::pending_file;

const TABLE: DataTable = DataTable::Tcu;

/// Ingesta un fichero TCU.
pub fn ingest_tcu(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    ncu_id: &str,
    tcu_id: &str,
) -> Result<usize, IngestError> {
    ingest_tcu_internal(conn, csv_path, ncu_id, tcu_id, false)
}

pub(crate) fn ingest_tcu_internal(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    ncu_id: &str,
    tcu_id: &str,
    force: bool,
) -> Result<usize, IngestError> {
    let path = csv_path.as_ref();
    let Some(file) = pending_file(conn, path, ncu_id, TABLE, force)? else {
        return Ok(0);
    };

    let records = read_tcu_csv(path)?;
    Ok(insert_tcu_records(
        conn,
        ncu_id,
        tcu_id,
        &file.file_name,
        &file.hash,
        &records,
    )?)
}
