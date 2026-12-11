use std::collections::BTreeMap;
use std::path::Path;

use chrono::NaiveDate;
use mini_nube_csv::read_sensor_csv;
use mini_nube_parquet::{write_ncu_sensor_telemetry, NcuSensorTelemetryRecord};

use crate::conversion::{record_blocks, sqlite_real, time_ms, validate_day};
use crate::{output, IngestSummary, ZipToParquetError};

pub(crate) fn convert(
    csv: &Path,
    output: &Path,
    plant: &str,
    ncu: &str,
    date: NaiveDate,
) -> Result<IngestSummary, ZipToParquetError> {
    let records = read_sensor_csv(csv).map_err(|source| ZipToParquetError::Csv {
        path: csv.to_path_buf(),
        source,
    })?;
    let mut by_timestamp = BTreeMap::new();
    for record in records {
        validate_day(csv, record.timestamp, date)?;
        by_timestamp.insert(record.timestamp, record);
    }
    if by_timestamp.is_empty() {
        return Ok(IngestSummary::default());
    }
    let rows = by_timestamp.len();
    let blocks = record_blocks(by_timestamp.into_values().map(|record| {
        Ok(NcuSensorTelemetryRecord {
            time_ms: time_ms(record.timestamp)?,
            plant_id: Some(plant.to_owned()),
            ncu_id: Some(ncu.to_owned()),
            main_battery: record.main_battery,
            internal_temp: sqlite_real(record.internal_temp),
            wind_speed: sqlite_real(record.wind_speed),
            wind_direction: sqlite_real(record.wind_direction),
            wind_level: record.wind_level,
            snow_level: sqlite_real(record.snow_level),
            irradiance: record.irradiance,
            wind_alarm: Some(record.wind_alarm),
            gusty_wind_alarm: Some(record.gusty_wind_alarm),
            snow_alarm: Some(record.snow_alarm),
            snow_sensor_com_error: Some(record.snow_sensor_com_error),
        })
    }))?;
    output::write_partition(
        output,
        "ncu_sensor_telemetry",
        plant,
        ncu,
        date,
        |temporary| Ok(write_ncu_sensor_telemetry(temporary, &blocks)?),
    )?;
    Ok(IngestSummary {
        zip_files: 0,
        parquet_files: 1,
        rows,
    })
}
