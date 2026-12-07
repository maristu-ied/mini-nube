use mini_nube_csv_to_db::ingest_event_log;
use mini_nube_db::{connect, initialize};
use rusqlite::Connection;
use std::path::PathBuf;
use tempfile::{NamedTempFile, TempDir};

fn get_data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn setup_db() -> Connection {
    let tmp = NamedTempFile::new().unwrap();
    let conn = connect(tmp.path()).unwrap();
    initialize(&conn).unwrap();
    conn
}

/// Copia una fixture a un directorio temporal añadiendo una línea en blanco al final:
/// cambia el hash del fichero sin cambiar sus registros.
fn changed_copy(fixture: &str) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(fixture);
    let mut content = std::fs::read_to_string(get_data_dir().join(fixture)).unwrap();
    content.push('\n');
    std::fs::write(&path, content).unwrap();
    (dir, path)
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

const NCU_ID: &str = "NCU_TEST_001";

#[test]
fn test_ingesta_event_log() {
    let mut conn = setup_db();
    let data_dir = get_data_dir();
    let csv_file = data_dir.join("NCU_EVENT_LOG_20260729.csv");

    let filas = ingest_event_log(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap();
    assert!(filas > 0);

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM ncu_event_log", [], |r| r.get(0))
        .unwrap();
    assert!(count > 0);
    assert!(count as usize <= filas);

    let (ts, evento): (i64, String) = conn
        .query_row(
            "SELECT timestamp, evento FROM ncu_event_log ORDER BY timestamp LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();

    assert_eq!(ts, 1785307707); // 2026-07-29 06:48:27 UTC
    assert!(evento.contains("OTA performed"));
}

#[test]
fn test_reingesta_event_log() {
    let mut conn = setup_db();
    let csv_file = get_data_dir().join("NCU_EVENT_LOG_20260729.csv");

    let filas = ingest_event_log(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap();
    assert!(filas > 0);
    assert_eq!(
        ingest_event_log(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap(),
        0
    );

    let (_dir, changed) = changed_copy("NCU_EVENT_LOG_20260729.csv");
    let count1 = count(&conn, "ncu_event_log");
    assert_eq!(
        ingest_event_log(&mut conn, &changed, "PLANT_A", NCU_ID).unwrap(),
        filas
    );
    assert_eq!(count(&conn, "ncu_event_log"), count1);
}
