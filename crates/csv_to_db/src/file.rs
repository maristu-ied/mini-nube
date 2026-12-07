use std::path::Path;

use mini_nube_csv::CsvFileType;
use rusqlite::Connection;

use crate::error::IngestError;
use crate::event_log::ingest_event_log_internal;
use crate::ncu::ingest_ncu_internal;
use crate::sensor::{ingest_hsu_internal, ingest_ncu_sensor_internal};
use crate::tcu::ingest_tcu_internal;

/// Ingesta un único fichero CSV según su prefijo.
pub fn ingest_file(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
) -> Result<usize, IngestError> {
    ingest_file_internal(conn, csv_path, plant_id, ncu_id, false)
}

pub(crate) fn ingest_file_internal(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
    force: bool,
) -> Result<usize, IngestError> {
    let path = csv_path.as_ref();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| IngestError::Path(format!("Ruta inválida: {:?}", path)))?;

    let file_type = match CsvFileType::detect_from_filename(file_name) {
        Some(file_type) => file_type,
        None => return Ok(0), // Si no coincide con ningún patrón conocido, no hace nada
    };

    match file_type {
        CsvFileType::NcuEventLog => ingest_event_log_internal(conn, path, plant_id, ncu_id, force),
        CsvFileType::NcuSensors => ingest_ncu_sensor_internal(conn, path, plant_id, ncu_id, force),
        CsvFileType::Ncu => ingest_ncu_internal(conn, path, plant_id, ncu_id, force),
        CsvFileType::Hsu { hsu_id } => {
            ingest_hsu_internal(conn, path, plant_id, ncu_id, &hsu_id, force)
        }
        CsvFileType::Tcu { tcu_id } => {
            ingest_tcu_internal(conn, path, plant_id, ncu_id, &tcu_id, force)
        }
    }
}
