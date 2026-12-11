use std::collections::BTreeMap;
use std::path::Path;

use chrono::NaiveDate;
use mini_nube_csv::{read_sensor_csv, SensorRecord};
use mini_nube_parquet::{HsuTelemetryRecord, HsuTelemetryWriter};

use crate::conversion::{sqlite_real, time_ms, validate_day};
use crate::{output, IngestSummary, ZipToParquetError};

// MARK: Conversión del conjunto HSU

/// Los archivos llegan en orden textual de identificador desde el inventario.
/// Solo se conserva el CSV del equipo actual y el bloque pendiente de escritura.
pub(crate) fn convert<'a>(
    files: impl IntoIterator<Item = (&'a Path, &'a str)>,
    output: &Path,
    plant: &str,
    ncu: &str,
    date: NaiveDate,
) -> Result<IngestSummary, ZipToParquetError> {
    let mut files = files.into_iter();
    while let Some((csv, hsu_id)) = files.next() {
        let records = read_device(csv, date)?;
        if records.is_empty() {
            continue;
        }
        // No crear ni publicar un Parquet si todos los equipos están vacíos.
        // El primer equipo con datos se consume antes de leer el siguiente.
        let mut rows = 0;
        output::write_partition(output, "hsu_telemetry", plant, ncu, date, |temporary| {
            let mut writer = HsuTelemetryWriter::new(temporary)?;
            rows += write_device(&mut writer, records, plant, ncu, hsu_id)?;
            for (csv, hsu_id) in files.by_ref() {
                let records = read_device(csv, date)?;
                rows += write_device(&mut writer, records, plant, ncu, hsu_id)?;
            }
            writer.close()?;
            Ok(())
        })?;
        return Ok(IngestSummary {
            zip_files: 0,
            parquet_files: 1,
            rows,
        });
    }
    Ok(IngestSummary::default())
}

// MARK: Lectura, validación y escritura por equipo

fn read_device(
    csv: &Path,
    date: NaiveDate,
) -> Result<BTreeMap<i64, SensorRecord>, ZipToParquetError> {
    let records = read_sensor_csv(csv).map_err(|source| ZipToParquetError::Csv {
        path: csv.to_path_buf(),
        source,
    })?;
    let mut by_timestamp = BTreeMap::new();
    for record in records {
        // Validar todas las apariciones antes de resolver duplicados.
        validate_day(csv, record.timestamp, date)?;
        by_timestamp.insert(record.timestamp, record);
    }
    Ok(by_timestamp)
}

fn write_device(
    writer: &mut HsuTelemetryWriter,
    records: BTreeMap<i64, SensorRecord>,
    plant: &str,
    ncu: &str,
    hsu_id: &str,
) -> Result<usize, ZipToParquetError> {
    let rows = records.len();
    if rows == 0 {
        return Ok(0);
    }
    let mut block = Vec::with_capacity(20_000);
    for record in records.into_values() {
        block.push(to_parquet(record, plant, ncu, hsu_id)?);
        if block.len() == 20_000 {
            writer.write_batch(&block)?;
            block.clear();
        }
    }
    writer.write_batch(&block)?;
    Ok(rows)
}

fn to_parquet(
    record: SensorRecord,
    plant: &str,
    ncu: &str,
    hsu_id: &str,
) -> Result<HsuTelemetryRecord, ZipToParquetError> {
    Ok(HsuTelemetryRecord {
        time_ms: time_ms(record.timestamp)?,
        plant_id: Some(plant.to_owned()),
        ncu_id: Some(ncu.to_owned()),
        hsu_id: Some(hsu_id.to_owned()),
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
}
