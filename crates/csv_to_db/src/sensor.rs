use std::path::Path;

use mini_nube_csv::read_sensor_csv;
use mini_nube_db::{insert_hsu_records, insert_ncu_sensor_records, DataTable};
use rusqlite::Connection;

use crate::error::IngestError;
use crate::hash::pending_file;

const HSU_TABLE: DataTable = DataTable::Hsu;
const NCU_SENSOR_TABLE: DataTable = DataTable::NcuSensor;

// MARK: HSU

/// Ingesta un fichero HSU.
pub fn ingest_hsu(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
    hsu_id: &str,
) -> Result<usize, IngestError> {
    ingest_hsu_internal(conn, csv_path, plant_id, ncu_id, hsu_id, false)
}

pub(crate) fn ingest_hsu_internal(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
    hsu_id: &str,
    force: bool,
) -> Result<usize, IngestError> {
    let path = csv_path.as_ref();
    let Some(file) = pending_file(conn, path, plant_id, ncu_id, HSU_TABLE, force)? else {
        return Ok(0);
    };

    let records = read_sensor_csv(path)?;
    Ok(insert_hsu_records(
        conn,
        plant_id,
        ncu_id,
        hsu_id,
        &file.file_name,
        &file.hash,
        &records,
    )?)
}

// MARK: NCU_SENSORS

/// Ingesta un fichero NCU_SENSORS.
pub fn ingest_ncu_sensor(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
) -> Result<usize, IngestError> {
    ingest_ncu_sensor_internal(conn, csv_path, plant_id, ncu_id, false)
}

pub(crate) fn ingest_ncu_sensor_internal(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
    force: bool,
) -> Result<usize, IngestError> {
    let path = csv_path.as_ref();
    let Some(file) = pending_file(conn, path, plant_id, ncu_id, NCU_SENSOR_TABLE, force)? else {
        return Ok(0);
    };

    let records = read_sensor_csv(path)?;
    Ok(insert_ncu_sensor_records(
        conn,
        plant_id,
        ncu_id,
        &file.file_name,
        &file.hash,
        &records,
    )?)
}
