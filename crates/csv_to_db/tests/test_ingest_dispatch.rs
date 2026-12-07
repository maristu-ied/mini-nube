use mini_nube_csv_to_db::{ingest_directory, ingest_file, IngestError};
use mini_nube_db::{connect, initialize};
use rusqlite::Connection;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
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

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

const NCU_ID: &str = "NCU_TEST_001";
const DATA_TABLES: [&str; 5] = [
    "datos_ncu",
    "datos_ncu_sensor",
    "datos_hsu",
    "datos_tcu",
    "ncu_event_log",
];
const FIXTURES: [&str; 5] = [
    "NCU_20260729.csv",
    "NCU_SENSORS_20260901.csv",
    "HSU_230_20260729.csv",
    "TCU_001_20260729.csv",
    "NCU_EVENT_LOG_20260729.csv",
];

fn copy_fixtures(dest: &Path, fixtures: &[&str]) {
    std::fs::create_dir_all(dest).unwrap();
    for fixture in fixtures {
        std::fs::copy(get_data_dir().join(fixture), dest.join(fixture)).unwrap();
    }
}

#[test]
fn test_ingest_file_dispatches_by_prefix() {
    let mut conn = setup_db();
    let data_dir = get_data_dir();

    for fixture in FIXTURES {
        let rows = ingest_file(&mut conn, data_dir.join(fixture), "PLANT_A", NCU_ID).unwrap();
        assert!(rows > 0, "{fixture}");
    }
    for table in DATA_TABLES {
        assert!(count(&conn, table) > 0, "{table}");
    }

    let mut stmt = conn
        .prepare("SELECT tipo, device_id FROM dispositivos")
        .unwrap();
    let devices: HashSet<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();

    assert!(devices.contains(&("NCU".to_string(), NCU_ID.to_string())));
    assert!(devices.contains(&("HSU".to_string(), "HSU_230".to_string())));
    assert!(devices.contains(&("TCU".to_string(), "TCU_001".to_string())));
}

#[test]
fn test_same_ncu_and_files_are_isolated_by_plant() {
    let mut conn = setup_db();
    let data_dir = get_data_dir();

    for fixture in FIXTURES {
        let path = data_dir.join(fixture);
        let first = ingest_file(&mut conn, &path, "PLANT_A", NCU_ID).unwrap();
        assert!(first > 0, "{fixture}");
        assert_eq!(
            ingest_file(&mut conn, &path, "PLANT_B", NCU_ID).unwrap(),
            first
        );
        assert_eq!(ingest_file(&mut conn, &path, "PLANT_A", NCU_ID).unwrap(), 0);
        assert_eq!(ingest_file(&mut conn, &path, "PLANT_B", NCU_ID).unwrap(), 0);
    }

    for table in DATA_TABLES {
        let sql = format!("SELECT d.plant_id, COUNT(*) FROM {table} t JOIN dispositivos d ON d.id = t.dispositivo_id GROUP BY d.plant_id ORDER BY d.plant_id");
        let mut stmt = conn.prepare(&sql).unwrap();
        let counts: Vec<(String, i64)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(counts.len(), 2, "{table}");
        assert_eq!(counts[0].0, "PLANT_A");
        assert_eq!(counts[1].0, "PLANT_B");
        assert!(counts[0].1 > 0);
        assert_eq!(counts[0].1, counts[1].1);
    }
    let counts: Vec<(String, i64)> = conn
        .prepare("SELECT plant_id, COUNT(*) FROM ingesta_log GROUP BY plant_id ORDER BY plant_id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(counts, vec![("PLANT_A".into(), 5), ("PLANT_B".into(), 5)]);
}

#[test]
fn test_ingest_file_ignores_unrecognized_prefix() {
    let mut conn = setup_db();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("OTHER_20260729.csv");
    std::fs::write(&path, "cualquier;cosa\n").unwrap();

    assert_eq!(ingest_file(&mut conn, &path, "PLANT_A", NCU_ID).unwrap(), 0);

    for table in DATA_TABLES
        .into_iter()
        .chain(["dispositivos", "ingesta_log"])
    {
        assert_eq!(count(&conn, table), 0, "{table}");
    }
}

#[test]
fn test_ingest_file_rejects_path_without_file_name() {
    let mut conn = setup_db();
    assert!(matches!(
        ingest_file(&mut conn, "/", "PLANT_A", NCU_ID),
        Err(IngestError::Path(_))
    ));
}

#[test]
fn test_ingest_directory_scans_recursively_and_honors_skip_flag() {
    let mut conn = setup_db();
    let dir = tempfile::tempdir().unwrap();
    copy_fixtures(&dir.path().join("2026-07-29"), &FIXTURES[..3]);
    copy_fixtures(&dir.path().join("otra/anidada"), &FIXTURES[3..]);
    std::fs::write(dir.path().join("notas.txt"), "no es un CSV").unwrap();
    std::fs::write(dir.path().join("OTHER_1.csv"), "no se reconoce").unwrap();

    let first = ingest_directory(&mut conn, dir.path(), "PLANT_A", NCU_ID, true).unwrap();
    assert!(first > 0);
    for table in DATA_TABLES {
        assert!(count(&conn, table) > 0, "{table}");
    }
    let rows_after_first: Vec<i64> = DATA_TABLES.iter().map(|t| count(&conn, t)).collect();

    assert_eq!(
        ingest_directory(&mut conn, dir.path(), "PLANT_A", NCU_ID, true).unwrap(),
        0
    );
    assert_eq!(
        ingest_directory(&mut conn, dir.path(), "PLANT_A", NCU_ID, false).unwrap(),
        first
    );

    let rows_after_force: Vec<i64> = DATA_TABLES.iter().map(|t| count(&conn, t)).collect();
    assert_eq!(rows_after_first, rows_after_force);
}
