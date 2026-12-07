use mini_nube_csv_to_db::ingest_ncu;
use mini_nube_db::{connect, initialize};
use rusqlite::Connection;
use std::path::PathBuf;
use tempfile::NamedTempFile;

fn get_data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn setup_db() -> Connection {
    let tmp = NamedTempFile::new().unwrap();
    let conn = connect(tmp.path()).unwrap();
    initialize(&conn).unwrap();
    conn
}

const NCU_ID: &str = "NCU_TEST_001";

#[test]
fn test_ingesta_ncu() {
    let mut conn = setup_db();
    let csv_file = get_data_dir().join("NCU_20260729.csv");

    let filas = ingest_ncu(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap();
    assert!(filas > 0);

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_ncu", [], |r| r.get(0))
        .unwrap();
    assert!(count > 0);
    assert!(count as usize <= filas);

    let (ts, mqtt, gw1): (i64, i32, i32) = conn
        .query_row(
            "SELECT timestamp, mqtt_online, gw1_online FROM datos_ncu ORDER BY timestamp LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();

    assert_eq!(ts, 1785283200); // 2026-07-29 00:00:00 UTC
    assert_eq!(mqtt, 0);
    assert_eq!(gw1, 1);
}

#[test]
fn test_registro_ingesta() {
    let mut conn = setup_db();
    let csv_file = get_data_dir().join("NCU_20260729.csv");

    ingest_ncu(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap();

    let (ncu_id, tipo_datos, filas_ins, ts_inicio, ts_fin): (
        String,
        String,
        i64,
        Option<i64>,
        Option<i64>,
    ) = conn
        .query_row(
            "SELECT ncu_id, tipo_datos, filas_insertadas, timestamp_inicio, timestamp_fin FROM ingesta_log LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();

    assert_eq!(ncu_id, NCU_ID);
    assert_eq!(tipo_datos, "datos_ncu");
    assert!(filas_ins > 0);
    assert!(ts_inicio.is_some());
    assert!(ts_fin.is_some());
}

#[test]
fn test_multiples_ncus() {
    let mut conn = setup_db();
    let csv_file = get_data_dir().join("NCU_20260729.csv");

    ingest_ncu(&mut conn, &csv_file, "PLANT_A", "NCU_A").unwrap();
    ingest_ncu(&mut conn, &csv_file, "PLANT_A", "NCU_B").unwrap();

    let count: i64 = conn
        .query_row("SELECT COUNT(DISTINCT ncu_id) FROM dispositivos", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(count, 2);

    for ncu in &["NCU_A", "NCU_B"] {
        let disp_id: i64 = conn
            .query_row("SELECT id FROM dispositivos WHERE ncu_id = ?", [ncu], |r| {
                r.get(0)
            })
            .unwrap();
        let filas: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM datos_ncu WHERE dispositivo_id = ?",
                [disp_id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(filas > 0);
    }
}

#[test]
fn test_doble_ingesta_ncu_no_duplica() {
    let mut conn = setup_db();
    let csv_file = get_data_dir().join("NCU_20260729.csv");

    ingest_ncu(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap();
    let count1: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_ncu", [], |r| r.get(0))
        .unwrap();

    ingest_ncu(&mut conn, &csv_file, "PLANT_A", NCU_ID).unwrap();
    let count2: i64 = conn
        .query_row("SELECT COUNT(*) FROM datos_ncu", [], |r| r.get(0))
        .unwrap();

    assert_eq!(count1, count2);
}
