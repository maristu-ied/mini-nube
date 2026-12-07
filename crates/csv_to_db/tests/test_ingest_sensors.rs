use mini_nube_csv_to_db::{ingest_hsu, ingest_ncu_sensor};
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
fn test_ingesta_hsu() {
    let mut conn = setup_db();
    let data_dir = get_data_dir();
    let csv_file = data_dir.join("HSU_230_20260729.csv");

    let filas = ingest_hsu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "HSU_230").unwrap();
    assert!(filas > 0);

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_hsu", [], |r| r.get(0))
        .unwrap();
    assert!(count > 0);
    assert!(count as usize <= filas);

    let (ts, battery, temp, wind_alarm): (i64, i64, f64, i32) = conn
        .query_row(
            "SELECT timestamp, main_battery, internal_temp, wind_alarm FROM datos_hsu ORDER BY timestamp LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();

    assert_eq!(ts, 1785283200);
    assert_eq!(battery, 14847);
    assert!((temp - 19.85).abs() < 1e-4);
    assert_eq!(wind_alarm, 0);
}

#[test]
fn test_ingesta_ncu_sensor() {
    let mut conn = setup_db();
    let data_dir = get_data_dir();
    let csv_file = data_dir.join("NCU_SENSORS_20260901.csv");

    let filas = ingest_ncu_sensor(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap();
    assert!(filas > 0);

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_ncu_sensor", [], |r| r.get(0))
        .unwrap();
    assert!(count > 0);
    assert!(count as usize <= filas);

    let (battery, temp): (i64, f64) = conn
        .query_row(
            "SELECT main_battery, internal_temp FROM datos_ncu_sensor ORDER BY timestamp LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();

    assert_eq!(battery, 18299);
    assert!((temp - 33.85).abs() < 1e-4);
}

#[test]
fn test_doble_ingesta_hsu_no_duplica() {
    let mut conn = setup_db();
    let data_dir = get_data_dir();
    let csv_file = data_dir.join("HSU_230_20260729.csv");

    ingest_hsu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "HSU_230").unwrap();
    let count1: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_hsu", [], |r| r.get(0))
        .unwrap();

    ingest_hsu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "HSU_230").unwrap();
    let count2: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_hsu", [], |r| r.get(0))
        .unwrap();

    assert_eq!(count1, count2);
}

#[test]
fn test_reingesta_hsu() {
    let mut conn = setup_db();
    let csv_file = get_data_dir().join("HSU_230_20260729.csv");

    let filas = ingest_hsu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "HSU_230").unwrap();
    assert!(filas > 0);
    assert_eq!(
        ingest_hsu(&mut conn, &csv_file, "PLANT_A", NCU_ID, "HSU_230").unwrap(),
        0
    );

    let (_dir, changed) = changed_copy("HSU_230_20260729.csv");
    let count1 = count(&conn, "datos_hsu");
    assert_eq!(
        ingest_hsu(&mut conn, &changed, "PLANT_A", NCU_ID, "HSU_230").unwrap(),
        filas
    );
    assert_eq!(count(&conn, "datos_hsu"), count1);
}

#[test]
fn test_reingesta_ncu_sensor() {
    let mut conn = setup_db();
    let csv_file = get_data_dir().join("NCU_SENSORS_20260901.csv");

    let filas = ingest_ncu_sensor(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap();
    assert!(filas > 0);
    assert_eq!(
        ingest_ncu_sensor(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap(),
        0
    );

    let (_dir, changed) = changed_copy("NCU_SENSORS_20260901.csv");
    let count1 = count(&conn, "datos_ncu_sensor");
    assert_eq!(
        ingest_ncu_sensor(&mut conn, &changed, "PLANT_A", NCU_ID).unwrap(),
        filas
    );
    assert_eq!(count(&conn, "datos_ncu_sensor"), count1);
}
