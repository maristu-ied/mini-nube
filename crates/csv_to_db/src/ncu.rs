use std::path::Path;

use mini_nube_csv::read_ncu_csv;
use mini_nube_db::{insert_ncu_records, DataTable};
use rusqlite::Connection;

use crate::error::IngestError;
use crate::hash::pending_file;

const TABLE: DataTable = DataTable::Ncu;

/// Ingesta un fichero NCU (estado general).
pub fn ingest_ncu(
    conn: &mut Connection,
    csv_path: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
) -> Result<usize, IngestError> {
    ingest_ncu_internal(conn, csv_path, plant_id, ncu_id, false)
}

pub(crate) fn ingest_ncu_internal(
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

    let records = read_ncu_csv(path)?;
    Ok(insert_ncu_records(
        conn,
        plant_id,
        ncu_id,
        &file.file_name,
        &file.hash,
        &records,
    )?)
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use super::*;
    use mini_nube_db::initialize;

    const HEADER: &str = "datetime;mqtt_online;gw1_online;gw2_online;ups_power_ok;ups_battery_low;stop_button;bluetooth_enabled";

    fn write_csv(dir: &tempfile::TempDir, rows: &[&str]) -> std::path::PathBuf {
        let path = dir.path().join("NCU_20260729.csv");
        let mut content = format!("{HEADER}\n");
        for row in rows {
            content.push_str(row);
            content.push('\n');
        }
        std::fs::write(&path, content).unwrap();
        path
    }

    fn count_rows(conn: &Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM datos_ncu", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn unchanged_file_is_skipped_unless_forced() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_csv(
            &dir,
            &["2026-07-29 00:00:00;false;true;false;true;false;false;true"],
        );
        let mut conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();

        assert_eq!(ingest_ncu(&mut conn, &path, "PLANT_A", "NCU_1").unwrap(), 1);
        assert_eq!(ingest_ncu(&mut conn, &path, "PLANT_A", "NCU_1").unwrap(), 0);
        assert_eq!(
            ingest_ncu_internal(&mut conn, &path, "PLANT_A", "NCU_1", true).unwrap(),
            1
        );
        assert_eq!(count_rows(&conn), 1);
    }

    #[test]
    fn changed_file_replaces_rows_by_timestamp() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();

        let path = write_csv(
            &dir,
            &["2026-07-29 00:00:00;false;true;false;true;false;false;true"],
        );
        ingest_ncu(&mut conn, &path, "PLANT_A", "NCU_1").unwrap();

        let path = write_csv(
            &dir,
            &[
                "2026-07-29 00:00:00;true;true;false;true;false;false;true",
                "2026-07-29 00:01:00;true;true;false;true;false;false;true",
            ],
        );
        assert_eq!(ingest_ncu(&mut conn, &path, "PLANT_A", "NCU_1").unwrap(), 2);

        assert_eq!(count_rows(&conn), 2);
        let mqtt: i32 = conn
            .query_row(
                "SELECT mqtt_online FROM datos_ncu ORDER BY timestamp LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(mqtt, 1);
    }
}
