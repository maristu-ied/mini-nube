use std::collections::BTreeMap;
use std::path::Path;

use chrono::NaiveDate;
use mini_nube_csv::{read_tcu_csv, TcuRecord};
use mini_nube_parquet::{TcuTelemetryRecord, TcuTelemetryWriter};

use crate::conversion::{sqlite_real, time_ms, validate_day};
use crate::{output, IngestSummary, ZipToParquetError};

// MARK: Conversión del conjunto TCU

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
    while let Some((csv, tcu_id)) = files.next() {
        let records = read_device(csv, date)?;
        if records.is_empty() {
            continue;
        }
        // No crear ni publicar un Parquet si todos los equipos están vacíos.
        // El primer equipo con datos se consume antes de leer el siguiente.
        let mut rows = 0;
        output::write_partition(output, "tcu_telemetry", plant, ncu, date, |temporary| {
            let mut writer = TcuTelemetryWriter::new(temporary)?;
            rows += write_device(&mut writer, records, plant, ncu, tcu_id)?;
            for (csv, tcu_id) in files.by_ref() {
                let records = read_device(csv, date)?;
                rows += write_device(&mut writer, records, plant, ncu, tcu_id)?;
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

fn read_device(csv: &Path, date: NaiveDate) -> Result<BTreeMap<i64, TcuRecord>, ZipToParquetError> {
    let records = read_tcu_csv(csv).map_err(|source| ZipToParquetError::Csv {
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
    writer: &mut TcuTelemetryWriter,
    records: BTreeMap<i64, TcuRecord>,
    plant: &str,
    ncu: &str,
    tcu_id: &str,
) -> Result<usize, ZipToParquetError> {
    let rows = records.len();
    if rows == 0 {
        return Ok(0);
    }
    let mut block = Vec::with_capacity(20_000);
    for record in records.into_values() {
        block.push(to_parquet(record, plant, ncu, tcu_id)?);
        if block.len() == 20_000 {
            writer.write_batch(&block)?;
            block.clear();
        }
    }
    writer.write_batch(&block)?;
    Ok(rows)
}

fn to_parquet(
    record: TcuRecord,
    plant: &str,
    ncu: &str,
    tcu_id: &str,
) -> Result<TcuTelemetryRecord, ZipToParquetError> {
    Ok(TcuTelemetryRecord {
        time_ms: time_ms(record.timestamp)?,
        plant_id: Some(plant.to_owned()),
        ncu_id: Some(ncu.to_owned()),
        tcu_id: Some(tcu_id.to_owned()),
        main_state: record.main_state,
        backtracking: Some(record.backtracking),
        wind_from_east: Some(record.wind_from_east),
        active_security_position: record.active_security_position,
        angle: sqlite_real(record.angle),
        target_angle: sqlite_real(record.target_angle),
        soc: record.soc,
        remaining_capacity: record.remaining_capacity,
        ps_voltage: record.ps_voltage,
        ps_current: record.ps_current,
        voltage: record.voltage,
        current: record.current,
        motor_voltage: record.motor_voltage,
        motor_current: record.motor_current,
        motor_current_peak: record.motor_current_peak,
        motor_state: record.motor_state,
        motor_pwm: sqlite_real(record.motor_pwm),
        daily_motor_power_consumption: record.daily_motor_power_consumption,
        pcb_temp: sqlite_real(record.pcb_temp),
        battery_temp: sqlite_real(record.battery_temp),
        alarms_1: record.alarms_1,
        alarms_2: record.alarms_2,
        hw_alarms: record.hw_alarms,
        system_monitor_status: record.system_monitor_status,
        system_monitor_flags: record.system_monitor_flags,
        power_section_alarms: record.power_section_alarms,
    })
}
