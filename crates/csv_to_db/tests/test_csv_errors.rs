use std::io::Write;

use mini_nube_csv::CsvError;
use mini_nube_csv_to_db::{
    ingest_event_log, ingest_hsu, ingest_ncu, ingest_ncu_sensor, ingest_tcu, IngestError,
};
use mini_nube_db::initialize;
use rusqlite::Connection;
use tempfile::NamedTempFile;

#[test]
fn ingest_ncu_wraps_csv_validation_errors() {
    let mut conn = Connection::open_in_memory().unwrap();
    initialize(&conn).unwrap();

    let mut missing_column = NamedTempFile::new().unwrap();
    writeln!(missing_column, "datetime").unwrap();
    assert!(matches!(
        ingest_ncu(&mut conn, missing_column.path(), "PLANT_A", "NCU_TEST"),
        Err(IngestError::Csv(CsvError::MissingColumn(name))) if name == "mqtt_online"
    ));

    let mut invalid_boolean = NamedTempFile::new().unwrap();
    writeln!(invalid_boolean, "datetime;mqtt_online;gw1_online;gw2_online;ups_power_ok;ups_battery_low;stop_button;bluetooth_enabled").unwrap();
    writeln!(
        invalid_boolean,
        "2026-07-29 00:00:00;quizás;false;false;false;false;false;false"
    )
    .unwrap();
    assert!(matches!(
        ingest_ncu(&mut conn, invalid_boolean.path(), "PLANT_A", "NCU_TEST"),
        Err(IngestError::Csv(CsvError::InvalidBoolean(value))) if value == "quizás"
    ));
}

#[test]
fn ingest_other_types_wrap_csv_validation_errors() {
    let mut conn = Connection::open_in_memory().unwrap();
    initialize(&conn).unwrap();

    let mut missing_column = NamedTempFile::new().unwrap();
    writeln!(missing_column, "datetime").unwrap();
    assert!(matches!(
        ingest_hsu(
            &mut conn,
            missing_column.path(),
            "PLANT_A",
            "NCU_TEST",
            "HSU_1"
        ),
        Err(IngestError::Csv(CsvError::MissingColumn(_)))
    ));
    assert!(matches!(
        ingest_ncu_sensor(&mut conn, missing_column.path(), "PLANT_A", "NCU_TEST"),
        Err(IngestError::Csv(CsvError::MissingColumn(_)))
    ));
    assert!(matches!(
        ingest_tcu(
            &mut conn,
            missing_column.path(),
            "PLANT_A",
            "NCU_TEST",
            "TCU_1"
        ),
        Err(IngestError::Csv(CsvError::MissingColumn(_)))
    ));

    let mut invalid_event = NamedTempFile::new().unwrap();
    writeln!(invalid_event, "evento sin separador").unwrap();
    assert!(matches!(
        ingest_event_log(&mut conn, invalid_event.path(), "PLANT_A", "NCU_TEST"),
        Err(IngestError::Csv(CsvError::InvalidEventLogLine(line))) if line == "evento sin separador"
    ));
}
