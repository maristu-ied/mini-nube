use std::collections::BTreeMap;
use std::path::Path;

use chrono::NaiveDate;
use mini_nube_csv::read_ncu_csv;
use mini_nube_parquet::{write_ncu_telemetry, NcuTelemetryRecord};

use crate::conversion::{record_blocks, time_ms, validate_day};
use crate::{output, IngestSummary, ZipToParquetError};

pub(crate) fn convert(
    csv: &Path,
    output: &Path,
    plant: &str,
    ncu: &str,
    date: NaiveDate,
) -> Result<IngestSummary, ZipToParquetError> {
    let records = read_ncu_csv(csv).map_err(|source| ZipToParquetError::Csv {
        path: csv.to_path_buf(),
        source,
    })?;
    let mut by_timestamp = BTreeMap::new();
    for record in records {
        // Validar todas las apariciones, incluso las que luego se deduplican.
        validate_day(csv, record.timestamp, date)?;
        // INSERT OR REPLACE: prevalece la última aparición original.
        by_timestamp.insert(record.timestamp, record);
    }
    if by_timestamp.is_empty() {
        return Ok(IngestSummary::default());
    }
    let rows = by_timestamp.len();
    let blocks = record_blocks(by_timestamp.into_values().map(|record| {
        Ok(NcuTelemetryRecord {
            time_ms: time_ms(record.timestamp)?,
            plant_id: Some(plant.to_owned()),
            ncu_id: Some(ncu.to_owned()),
            mqtt_online: Some(record.mqtt_online),
            gw1_online: Some(record.gw1_online),
            gw2_online: Some(record.gw2_online),
            ups_power_ok: Some(record.ups_power_ok),
            ups_battery_low: Some(record.ups_battery_low),
            stop_button: Some(record.stop_button),
            bluetooth_enabled: Some(record.bluetooth_enabled),
        })
    }))?;
    output::write_partition(output, "ncu_telemetry", plant, ncu, date, |temporary| {
        Ok(write_ncu_telemetry(temporary, &blocks)?)
    })?;
    Ok(IngestSummary {
        zip_files: 0,
        parquet_files: 1,
        rows,
    })
}
