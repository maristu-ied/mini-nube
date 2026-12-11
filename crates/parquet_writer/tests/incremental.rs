use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;

use arrow::array::{
    Array, BooleanArray, Float64Array, Int64Array, StringArray, TimestampMillisecondArray,
};
use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use arrow::record_batch::RecordBatch;
use mini_nube_parquet::{
    write_hsu_telemetry, write_tcu_telemetry, HsuTelemetryRecord, HsuTelemetryWriter, ParquetError,
    TcuTelemetryRecord, TcuTelemetryWriter,
};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::Compression;
use tempfile::TempDir;

// MARK: Datos sintéticos y contrato de columnas

fn timestamp(index: usize) -> i64 {
    // Descendiente para comprobar que el escritor no ordena las filas.
    1_767_225_600_000 + (40_010 - index as i64) * 1_000
}

fn integer(index: usize, column: usize) -> Option<i64> {
    (!index.is_multiple_of(3)).then_some(index as i64 + column as i64 * 100)
}

fn float(index: usize, column: usize) -> Option<f64> {
    integer(index, column).map(|value| value as f64 + 0.25)
}

fn boolean(index: usize, column: usize) -> Option<bool> {
    (!index.is_multiple_of(3)).then_some((index + column).is_multiple_of(2))
}

fn text(index: usize, name: &str) -> Option<String> {
    (!index.is_multiple_of(3)).then(|| format!("{name}-{}", index % 5))
}

fn hsu(index: usize) -> HsuTelemetryRecord {
    HsuTelemetryRecord {
        time_ms: timestamp(index),
        plant_id: text(index, "plant_id"),
        ncu_id: text(index, "ncu_id"),
        hsu_id: text(index, "hsu_id"),
        main_battery: integer(index, 4),
        internal_temp: float(index, 5),
        wind_speed: float(index, 6),
        wind_direction: float(index, 7),
        wind_level: integer(index, 8),
        snow_level: float(index, 9),
        irradiance: integer(index, 10),
        wind_alarm: boolean(index, 11),
        gusty_wind_alarm: boolean(index, 12),
        snow_alarm: boolean(index, 13),
        snow_sensor_com_error: boolean(index, 14),
    }
}

fn tcu(index: usize) -> TcuTelemetryRecord {
    TcuTelemetryRecord {
        time_ms: timestamp(index),
        plant_id: text(index, "plant_id"),
        ncu_id: text(index, "ncu_id"),
        tcu_id: text(index, "tcu_id"),
        main_state: text(index, "main_state"),
        backtracking: boolean(index, 5),
        wind_from_east: boolean(index, 6),
        active_security_position: integer(index, 7),
        angle: float(index, 8),
        target_angle: float(index, 9),
        soc: integer(index, 10),
        remaining_capacity: integer(index, 11),
        ps_voltage: integer(index, 12),
        ps_current: integer(index, 13),
        voltage: integer(index, 14),
        current: integer(index, 15),
        motor_voltage: integer(index, 16),
        motor_current: integer(index, 17),
        motor_current_peak: integer(index, 18),
        motor_state: text(index, "motor_state"),
        motor_pwm: float(index, 20),
        daily_motor_power_consumption: integer(index, 21),
        pcb_temp: float(index, 22),
        battery_temp: float(index, 23),
        alarms_1: integer(index, 24),
        alarms_2: integer(index, 25),
        hw_alarms: integer(index, 26),
        system_monitor_status: integer(index, 27),
        system_monitor_flags: integer(index, 28),
        power_section_alarms: integer(index, 29),
    }
}

fn hsu_columns() -> Vec<(&'static str, DataType)> {
    use DataType::*;
    vec![
        (
            "time",
            Timestamp(TimeUnit::Millisecond, Some(Arc::from("UTC"))),
        ),
        ("plant_id", Utf8),
        ("ncu_id", Utf8),
        ("hsu_id", Utf8),
        ("main_battery", Int64),
        ("internal_temp", Float64),
        ("wind_speed", Float64),
        ("wind_direction", Float64),
        ("wind_level", Int64),
        ("snow_level", Float64),
        ("irradiance", Int64),
        ("wind_alarm", Boolean),
        ("gusty_wind_alarm", Boolean),
        ("snow_alarm", Boolean),
        ("snow_sensor_com_error", Boolean),
    ]
}

fn tcu_columns() -> Vec<(&'static str, DataType)> {
    use DataType::*;
    vec![
        (
            "time",
            Timestamp(TimeUnit::Millisecond, Some(Arc::from("UTC"))),
        ),
        ("plant_id", Utf8),
        ("ncu_id", Utf8),
        ("tcu_id", Utf8),
        ("main_state", Utf8),
        ("backtracking", Boolean),
        ("wind_from_east", Boolean),
        ("active_security_position", Int64),
        ("angle", Float64),
        ("target_angle", Float64),
        ("soc", Int64),
        ("remaining_capacity", Int64),
        ("ps_voltage", Int64),
        ("ps_current", Int64),
        ("voltage", Int64),
        ("current", Int64),
        ("motor_voltage", Int64),
        ("motor_current", Int64),
        ("motor_current_peak", Int64),
        ("motor_state", Utf8),
        ("motor_pwm", Float64),
        ("daily_motor_power_consumption", Int64),
        ("pcb_temp", Float64),
        ("battery_temp", Float64),
        ("alarms_1", Int64),
        ("alarms_2", Int64),
        ("hw_alarms", Int64),
        ("system_monitor_status", Int64),
        ("system_monitor_flags", Int64),
        ("power_section_alarms", Int64),
    ]
}

// MARK: Comprobación independiente de esquema, datos y grupos

fn verify(path: &Path, columns: &[(&str, DataType)], expected_rows: usize) -> Vec<RecordBatch> {
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap()).unwrap();
    let schema = Schema::new(
        columns
            .iter()
            .map(|(name, data_type)| Field::new(*name, data_type.clone(), true))
            .collect::<Vec<_>>(),
    );
    assert_eq!(builder.schema().as_ref(), &schema);
    let metadata = builder.metadata();
    assert_eq!(metadata.file_metadata().num_rows(), expected_rows as i64);
    assert_eq!(metadata.num_row_groups(), expected_rows.div_ceil(20_000));
    for group in metadata.row_groups() {
        assert!((1..=20_000).contains(&group.num_rows()));
        for column in group.columns() {
            assert!(matches!(column.compression(), Compression::ZSTD(_)));
        }
    }

    let batches = builder
        .with_batch_size(1_024)
        .build()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let mut offset = 0;
    for batch in &batches {
        for (column, (name, data_type)) in columns.iter().enumerate() {
            let array = batch.column(column);
            for row in 0..batch.num_rows() {
                let index = offset + row;
                match data_type {
                    DataType::Timestamp(_, _) => {
                        let values = array
                            .as_any()
                            .downcast_ref::<TimestampMillisecondArray>()
                            .unwrap();
                        assert!(!values.is_null(row));
                        assert_eq!(values.value(row), timestamp(index));
                    }
                    DataType::Int64 => {
                        let values = array.as_any().downcast_ref::<Int64Array>().unwrap();
                        let actual = (!values.is_null(row)).then(|| values.value(row));
                        assert_eq!(actual, integer(index, column), "{name}, fila {index}");
                    }
                    DataType::Float64 => {
                        let values = array.as_any().downcast_ref::<Float64Array>().unwrap();
                        let actual = (!values.is_null(row)).then(|| values.value(row));
                        assert_eq!(actual, float(index, column), "{name}, fila {index}");
                    }
                    DataType::Boolean => {
                        let values = array.as_any().downcast_ref::<BooleanArray>().unwrap();
                        let actual = (!values.is_null(row)).then(|| values.value(row));
                        assert_eq!(actual, boolean(index, column), "{name}, fila {index}");
                    }
                    DataType::Utf8 => {
                        let values = array.as_any().downcast_ref::<StringArray>().unwrap();
                        let actual = (!values.is_null(row)).then(|| values.value(row));
                        assert_eq!(actual, text(index, name).as_deref(), "{name}, fila {index}");
                    }
                    _ => panic!("tipo no esperado en {name}"),
                }
            }
        }
        offset += batch.num_rows();
    }
    assert_eq!(offset, expected_rows);
    batches
}

// MARK: Escritura incremental y API compatible

#[test]
fn hsu_incremental_conserva_el_contrato_y_libera_cada_bloque() {
    let temp = TempDir::new().unwrap();
    let incremental = temp.path().join("incremental.parquet");
    let legacy = temp.path().join("legacy.parquet");
    let mut writer = HsuTelemetryWriter::new(&incremental).unwrap();
    let mut offset = 0;
    for size in [0, 1, 19_998, 0, 6, 20_001, 0] {
        let block = (offset..offset + size).map(hsu).collect::<Vec<_>>();
        writer.write_batch(&block).unwrap();
        // El bloque sale de ámbito antes de construir el siguiente.
        offset += size;
    }
    writer.close().unwrap();
    let blocks = vec![(0..offset).map(hsu).collect()];
    write_hsu_telemetry(&legacy, &blocks).unwrap();
    assert_eq!(
        verify(&incremental, &hsu_columns(), offset),
        verify(&legacy, &hsu_columns(), offset),
    );
}

#[test]
fn tcu_incremental_conserva_el_contrato_y_libera_cada_bloque() {
    let temp = TempDir::new().unwrap();
    let incremental = temp.path().join("incremental.parquet");
    let legacy = temp.path().join("legacy.parquet");
    let mut writer = TcuTelemetryWriter::new(&incremental).unwrap();
    let mut offset = 0;
    for size in [0, 1, 19_998, 0, 6, 20_001, 0] {
        let block = (offset..offset + size).map(tcu).collect::<Vec<_>>();
        writer.write_batch(&block).unwrap();
        offset += size;
    }
    writer.close().unwrap();
    let blocks = vec![(0..offset).map(tcu).collect()];
    write_tcu_telemetry(&legacy, &blocks).unwrap();
    assert_eq!(
        verify(&incremental, &tcu_columns(), offset),
        verify(&legacy, &tcu_columns(), offset),
    );
}

#[test]
fn cerrar_sin_filas_genera_parquet_legible_sin_grupos() {
    let temp = TempDir::new().unwrap();
    let hsu_path = temp.path().join("hsu.parquet");
    let tcu_path = temp.path().join("tcu.parquet");
    let mut hsu = HsuTelemetryWriter::new(&hsu_path).unwrap();
    hsu.write_batch(&[]).unwrap();
    hsu.close().unwrap();
    TcuTelemetryWriter::new(&tcu_path).unwrap().close().unwrap();
    verify(&hsu_path, &hsu_columns(), 0);
    verify(&tcu_path, &tcu_columns(), 0);
}

// MARK: Errores de E/S, incluidos fallos diferidos hasta el cierre

#[derive(Clone, Copy)]
enum Failure {
    Write,
    Flush,
}

struct FailingOutput(Failure);

impl Write for FailingOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.0 {
            Failure::Write => Err(io::Error::other("fallo de escritura inyectado")),
            Failure::Flush => Ok(bytes.len()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("fallo de flush inyectado"))
    }
}

macro_rules! check_errors {
    ($name:ident, $writer:ident, $record:ident) => {
        #[test]
        fn $name() {
            let temp = TempDir::new().unwrap();
            assert!(matches!(
                $writer::new(temp.path()),
                Err(ParquetError::Io(_))
            ));

            let mut writer = $writer::from_writer(FailingOutput(Failure::Write)).unwrap();
            let block = (0..20_000).map($record).collect::<Vec<_>>();
            assert!(writer.write_batch(&block).is_err());

            // Pocas filas permanecen en buffers: el fallo de escritura se
            // observa al cerrar, no necesariamente en write_batch.
            let mut writer = $writer::from_writer(FailingOutput(Failure::Write)).unwrap();
            writer.write_batch(&[$record(1)]).unwrap();
            assert!(writer.close().is_err());

            // Aun cuando write acepta los bytes, un flush fallido no es éxito.
            let mut writer = $writer::from_writer(FailingOutput(Failure::Flush)).unwrap();
            writer.write_batch(&[$record(1)]).unwrap();
            assert!(writer.close().is_err());
        }
    };
}

check_errors!(
    hsu_propaga_errores_de_apertura_escritura_y_cierre,
    HsuTelemetryWriter,
    hsu
);
check_errors!(
    tcu_propaga_errores_de_apertura_escritura_y_cierre,
    TcuTelemetryWriter,
    tcu
);
