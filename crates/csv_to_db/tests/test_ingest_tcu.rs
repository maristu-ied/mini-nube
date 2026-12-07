use mini_nube_csv_to_db::ingest_tcu;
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
fn test_ingesta_tcu() {
    let mut conn = setup_db();
    let data_dir = get_data_dir();
    let csv_file = data_dir.join("TCU_001_20260729.csv");

    let filas = ingest_tcu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "TCU_001").unwrap();
    assert!(filas > 0);

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_tcu", [], |r| r.get(0))
        .unwrap();
    assert!(count > 0);
    assert!(count as usize <= filas);

    let (ts, main_state, backtracking, angle, soc, motor_state): (
        i64,
        String,
        i32,
        f64,
        i64,
        String,
    ) = conn
        .query_row(
            "SELECT timestamp, main_state, backtracking, angle, soc, motor_state FROM datos_tcu ORDER BY timestamp LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .unwrap();

    assert_eq!(ts, 1785283208); // 2026-07-29 00:00:08 UTC
    assert_eq!(main_state, "AUTO");
    assert_eq!(backtracking, 0);
    assert!((angle - 5.20).abs() < 1e-4);
    assert_eq!(soc, 84);
    assert_eq!(motor_state, "OFF");
}

#[test]
fn test_doble_ingesta_tcu_no_duplica() {
    let mut conn = setup_db();
    let data_dir = get_data_dir();
    let csv_file = data_dir.join("TCU_001_20260729.csv");

    ingest_tcu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "TCU_001").unwrap();
    let count1: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_tcu", [], |r| r.get(0))
        .unwrap();

    ingest_tcu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "TCU_001").unwrap();
    let count2: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_tcu", [], |r| r.get(0))
        .unwrap();

    assert_eq!(count1, count2);
}

#[test]
fn test_reingesta_tcu() {
    let mut conn = setup_db();
    let csv_file = get_data_dir().join("TCU_001_20260729.csv");

    let filas = ingest_tcu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "TCU_001").unwrap();
    assert!(filas > 0);
    assert_eq!(
        ingest_tcu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "TCU_001").unwrap(),
        0
    );

    let (_dir, changed) = changed_copy("TCU_001_20260729.csv");
    let count1 = count(&conn, "datos_tcu");
    assert_eq!(
        ingest_tcu(&mut conn, &changed, "PLANT_A", NCU_ID, "TCU_001").unwrap(),
        filas
    );
    assert_eq!(count(&conn, "datos_tcu"), count1);
}
