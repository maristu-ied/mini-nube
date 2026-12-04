use std::io::Write;

use mini_nube_csv::CsvError;
use mini_nube_db::{ingestar_event_log, ingestar_ncu, inicializar, DbError};
use rusqlite::Connection;
use tempfile::NamedTempFile;

#[test]
fn ingesta_propagates_csv_validation_errors() {
    let mut conn = Connection::open_in_memory().unwrap();
    inicializar(&conn).unwrap();

    let mut missing_column = NamedTempFile::new().unwrap();
    writeln!(missing_column, "datetime").unwrap();
    assert!(matches!(
        ingestar_ncu(&mut conn, missing_column.path(), "NCU_TEST"),
        Err(DbError::Csv(CsvError::MissingColumn(name))) if name == "mqtt_online"
    ));

    let mut invalid_boolean = NamedTempFile::new().unwrap();
    writeln!(invalid_boolean, "datetime;mqtt_online;gw1_online;gw2_online;ups_power_ok;ups_battery_low;stop_button;bluetooth_enabled").unwrap();
    writeln!(
        invalid_boolean,
        "2026-07-29 00:00:00;quizás;false;false;false;false;false;false"
    )
    .unwrap();
    assert!(matches!(
        ingestar_ncu(&mut conn, invalid_boolean.path(), "NCU_TEST"),
        Err(DbError::Csv(CsvError::InvalidBoolean(value))) if value == "quizás"
    ));

    let mut invalid_event = NamedTempFile::new().unwrap();
    writeln!(invalid_event, "evento sin separador").unwrap();
    assert!(matches!(
        ingestar_event_log(&mut conn, invalid_event.path(), "NCU_TEST"),
        Err(DbError::Csv(CsvError::InvalidEventLogLine(line))) if line == "evento sin separador"
    ));
}
