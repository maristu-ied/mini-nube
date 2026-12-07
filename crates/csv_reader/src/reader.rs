use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use csv::{Reader, ReaderBuilder};

use crate::error::CsvError;
use crate::parser::{parse_event_log_line, NcuParser, SensorParser, TcuParser};
use mini_nube_data_models::{EventLogRecord, NcuRecord, SensorRecord, TcuRecord};

pub use crate::parser::{
    parse_bool_lenient, parse_float, parse_int, parse_opt_string, parse_timestamp,
};

// MARK: Apertura de CSV

fn open_csv(path: impl AsRef<Path>) -> Result<Reader<BufReader<File>>, CsvError> {
    let file = File::open(path)?;
    Ok(ReaderBuilder::new()
        .delimiter(b';')
        .has_headers(true)
        .from_reader(BufReader::new(file)))
}

// MARK: Lectura de CSV con cabecera

/// Lee un archivo CSV de tipo NCU (estado general).
pub fn read_ncu_csv(path: impl AsRef<Path>) -> Result<Vec<NcuRecord>, CsvError> {
    let mut reader = open_csv(path)?;
    let parser = NcuParser::new(reader.headers()?)?;
    reader
        .records()
        .map(|record| parser.parse(&record?))
        .collect()
}

/// Lee un archivo CSV de tipo Sensor (HSU o NCU_SENSORS).
pub fn read_sensor_csv(path: impl AsRef<Path>) -> Result<Vec<SensorRecord>, CsvError> {
    let mut reader = open_csv(path)?;
    let parser = SensorParser::new(reader.headers()?)?;
    reader
        .records()
        .map(|record| parser.parse(&record?))
        .collect()
}

/// Lee un archivo CSV de tipo TCU.
pub fn read_tcu_csv(path: impl AsRef<Path>) -> Result<Vec<TcuRecord>, CsvError> {
    let mut reader = open_csv(path)?;
    let parser = TcuParser::new(reader.headers()?)?;
    reader
        .records()
        .map(|record| parser.parse(&record?))
        .collect()
}

// MARK: Lectura de eventos

/// Lee un archivo CSV de tipo NCU_EVENT_LOG (sin cabecera).
/// Formato de cada línea: `timestamp;evento` (el evento puede contener `;`).
pub fn read_event_log_csv(path: impl AsRef<Path>) -> Result<Vec<EventLogRecord>, CsvError> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let mut records = Vec::new();
    for line in reader.lines() {
        if let Some(record) = parse_event_log_line(&line?)? {
            records.push(record);
        }
    }
    Ok(records)
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use std::io::Write;

    use tempfile::NamedTempFile;

    use super::*;

    #[test]
    fn read_ncu_with_reordered_headers() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, " bluetooth_enabled ;gw2_online;datetime;gw1_online;mqtt_online;stop_button;ups_battery_low;ups_power_ok").unwrap();
        writeln!(
            file,
            "true;false;2026-07-29 00:00:00;true;false;true;false;true"
        )
        .unwrap();

        let records = read_ncu_csv(file.path()).unwrap();
        assert_eq!(
            records,
            vec![NcuRecord {
                timestamp: 1785283200,
                mqtt_online: false,
                gw1_online: true,
                gw2_online: false,
                ups_power_ok: true,
                ups_battery_low: false,
                stop_button: true,
                bluetooth_enabled: true,
            }]
        );
    }

    #[test]
    fn read_event_log_skips_empty_lines_and_preserves_event_separator() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "  \n2026-07-29 00:00:00;evento;detalle  ").unwrap();

        assert_eq!(
            read_event_log_csv(file.path()).unwrap(),
            vec![EventLogRecord {
                timestamp: 1785283200,
                event: "evento;detalle".to_string(),
            }]
        );
    }

    #[test]
    fn read_event_log_rejects_nonempty_line_without_separator() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            "2026-07-29 00:00:00;evento válido\n  línea sin separador  "
        )
        .unwrap();

        assert!(matches!(
            read_event_log_csv(file.path()),
            Err(CsvError::InvalidEventLogLine(line)) if line == "  línea sin separador  "
        ));
    }
}
