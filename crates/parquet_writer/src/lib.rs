use std::fs::File;
use std::sync::Arc;

use arrow::array::{
    ArrayRef, BooleanArray, Float64Array, Int64Array, StringArray, TimestampMillisecondArray,
};
use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;
use thiserror::Error;

mod hsu;
mod tcu;

pub use hsu::{write_hsu_telemetry, HsuTelemetryWriter};
pub use tcu::{write_tcu_telemetry, TcuTelemetryWriter};

// MARK: Modelo

#[derive(Debug, Clone)]
pub struct NcuEventRecord {
    pub time_ms: i64,
    pub plant_id: Option<String>,
    pub ncu_id: Option<String>,
    pub evento: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NcuTelemetryRecord {
    pub time_ms: i64,
    pub plant_id: Option<String>,
    pub ncu_id: Option<String>,
    pub mqtt_online: Option<bool>,
    pub gw1_online: Option<bool>,
    pub gw2_online: Option<bool>,
    pub ups_power_ok: Option<bool>,
    pub ups_battery_low: Option<bool>,
    pub stop_button: Option<bool>,
    pub bluetooth_enabled: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct NcuSensorTelemetryRecord {
    pub time_ms: i64,
    pub plant_id: Option<String>,
    pub ncu_id: Option<String>,
    pub main_battery: Option<i64>,
    pub internal_temp: Option<f64>,
    pub wind_speed: Option<f64>,
    pub wind_direction: Option<f64>,
    pub wind_level: Option<i64>,
    pub snow_level: Option<f64>,
    pub irradiance: Option<i64>,
    pub wind_alarm: Option<bool>,
    pub gusty_wind_alarm: Option<bool>,
    pub snow_alarm: Option<bool>,
    pub snow_sensor_com_error: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct HsuTelemetryRecord {
    pub time_ms: i64,
    pub plant_id: Option<String>,
    pub ncu_id: Option<String>,
    pub hsu_id: Option<String>,
    pub main_battery: Option<i64>,
    pub internal_temp: Option<f64>,
    pub wind_speed: Option<f64>,
    pub wind_direction: Option<f64>,
    pub wind_level: Option<i64>,
    pub snow_level: Option<f64>,
    pub irradiance: Option<i64>,
    pub wind_alarm: Option<bool>,
    pub gusty_wind_alarm: Option<bool>,
    pub snow_alarm: Option<bool>,
    pub snow_sensor_com_error: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct TcuTelemetryRecord {
    pub time_ms: i64,
    pub plant_id: Option<String>,
    pub ncu_id: Option<String>,
    pub tcu_id: Option<String>,
    pub main_state: Option<String>,
    pub backtracking: Option<bool>,
    pub wind_from_east: Option<bool>,
    pub active_security_position: Option<i64>,
    pub angle: Option<f64>,
    pub target_angle: Option<f64>,
    pub soc: Option<i64>,
    pub remaining_capacity: Option<i64>,
    pub ps_voltage: Option<i64>,
    pub ps_current: Option<i64>,
    pub voltage: Option<i64>,
    pub current: Option<i64>,
    pub motor_voltage: Option<i64>,
    pub motor_current: Option<i64>,
    pub motor_current_peak: Option<i64>,
    pub motor_state: Option<String>,
    pub motor_pwm: Option<f64>,
    pub daily_motor_power_consumption: Option<i64>,
    pub pcb_temp: Option<f64>,
    pub battery_temp: Option<f64>,
    pub alarms_1: Option<i64>,
    pub alarms_2: Option<i64>,
    pub hw_alarms: Option<i64>,
    pub system_monitor_status: Option<i64>,
    pub system_monitor_flags: Option<i64>,
    pub power_section_alarms: Option<i64>,
}

// MARK: Errores

#[derive(Debug, Error)]
pub enum ParquetError {
    #[error("Error de Arrow: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    #[error("Error de Parquet: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
}

// MARK: Escritura

pub fn write_ncu_event_log(
    path: &std::path::Path,
    batches: &[Vec<NcuEventRecord>],
) -> Result<(), ParquetError> {
    let utc = Some(Arc::<str>::from("UTC"));
    let schema = Arc::new(Schema::new(vec![
        Field::new(
            "time",
            DataType::Timestamp(TimeUnit::Millisecond, utc),
            true,
        ),
        Field::new("plant_id", DataType::Utf8, true),
        Field::new("ncu_id", DataType::Utf8, true),
        Field::new("evento", DataType::Utf8, true),
    ]));

    let file = File::create(path)?;
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(Default::default()))
        .set_max_row_group_row_count(Some(20_000))
        .build();
    let mut writer = ArrowWriter::try_new(file, schema.clone(), Some(properties))?;

    for block in batches {
        if block.is_empty() {
            continue;
        }
        let time: ArrayRef = Arc::new(
            TimestampMillisecondArray::from_iter_values(block.iter().map(|record| record.time_ms))
                .with_timezone("UTC"),
        );
        let plant_id: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|record| record.plant_id.as_deref())
                .collect::<Vec<_>>(),
        ));
        let ncu_id: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|record| record.ncu_id.as_deref())
                .collect::<Vec<_>>(),
        ));
        let evento: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|record| record.evento.as_deref())
                .collect::<Vec<_>>(),
        ));

        let batch = RecordBatch::try_new(schema.clone(), vec![time, plant_id, ncu_id, evento])?;
        writer.write(&batch)?;
    }

    writer.close()?;
    Ok(())
}

pub fn write_ncu_telemetry(
    path: &std::path::Path,
    batches: &[Vec<NcuTelemetryRecord>],
) -> Result<(), ParquetError> {
    let utc = Some(Arc::<str>::from("UTC"));
    let schema = Arc::new(Schema::new(vec![
        Field::new(
            "time",
            DataType::Timestamp(TimeUnit::Millisecond, utc),
            true,
        ),
        Field::new("plant_id", DataType::Utf8, true),
        Field::new("ncu_id", DataType::Utf8, true),
        Field::new("mqtt_online", DataType::Boolean, true),
        Field::new("gw1_online", DataType::Boolean, true),
        Field::new("gw2_online", DataType::Boolean, true),
        Field::new("ups_power_ok", DataType::Boolean, true),
        Field::new("ups_battery_low", DataType::Boolean, true),
        Field::new("stop_button", DataType::Boolean, true),
        Field::new("bluetooth_enabled", DataType::Boolean, true),
    ]));

    let file = File::create(path)?;
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(Default::default()))
        .set_max_row_group_row_count(Some(20_000))
        .build();
    let mut writer = ArrowWriter::try_new(file, schema.clone(), Some(properties))?;

    for block in batches {
        if block.is_empty() {
            continue;
        }
        let time: ArrayRef = Arc::new(
            TimestampMillisecondArray::from_iter_values(block.iter().map(|record| record.time_ms))
                .with_timezone("UTC"),
        );
        let plant_id: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|record| record.plant_id.as_deref())
                .collect::<Vec<_>>(),
        ));
        let ncu_id: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|record| record.ncu_id.as_deref())
                .collect::<Vec<_>>(),
        ));
        let mqtt_online: ArrayRef = Arc::new(BooleanArray::from(
            block
                .iter()
                .map(|record| record.mqtt_online)
                .collect::<Vec<_>>(),
        ));
        let gw1_online: ArrayRef = Arc::new(BooleanArray::from(
            block
                .iter()
                .map(|record| record.gw1_online)
                .collect::<Vec<_>>(),
        ));
        let gw2_online: ArrayRef = Arc::new(BooleanArray::from(
            block
                .iter()
                .map(|record| record.gw2_online)
                .collect::<Vec<_>>(),
        ));
        let ups_power_ok: ArrayRef = Arc::new(BooleanArray::from(
            block
                .iter()
                .map(|record| record.ups_power_ok)
                .collect::<Vec<_>>(),
        ));
        let ups_battery_low: ArrayRef = Arc::new(BooleanArray::from(
            block
                .iter()
                .map(|record| record.ups_battery_low)
                .collect::<Vec<_>>(),
        ));
        let stop_button: ArrayRef = Arc::new(BooleanArray::from(
            block
                .iter()
                .map(|record| record.stop_button)
                .collect::<Vec<_>>(),
        ));
        let bluetooth_enabled: ArrayRef = Arc::new(BooleanArray::from(
            block
                .iter()
                .map(|record| record.bluetooth_enabled)
                .collect::<Vec<_>>(),
        ));

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                time,
                plant_id,
                ncu_id,
                mqtt_online,
                gw1_online,
                gw2_online,
                ups_power_ok,
                ups_battery_low,
                stop_button,
                bluetooth_enabled,
            ],
        )?;
        writer.write(&batch)?;
    }

    writer.close()?;
    Ok(())
}

pub fn write_ncu_sensor_telemetry(
    path: &std::path::Path,
    batches: &[Vec<NcuSensorTelemetryRecord>],
) -> Result<(), ParquetError> {
    let utc = Some(Arc::<str>::from("UTC"));
    let schema = Arc::new(Schema::new(vec![
        Field::new(
            "time",
            DataType::Timestamp(TimeUnit::Millisecond, utc),
            true,
        ),
        Field::new("plant_id", DataType::Utf8, true),
        Field::new("ncu_id", DataType::Utf8, true),
        Field::new("main_battery", DataType::Int64, true),
        Field::new("internal_temp", DataType::Float64, true),
        Field::new("wind_speed", DataType::Float64, true),
        Field::new("wind_direction", DataType::Float64, true),
        Field::new("wind_level", DataType::Int64, true),
        Field::new("snow_level", DataType::Float64, true),
        Field::new("irradiance", DataType::Int64, true),
        Field::new("wind_alarm", DataType::Boolean, true),
        Field::new("gusty_wind_alarm", DataType::Boolean, true),
        Field::new("snow_alarm", DataType::Boolean, true),
        Field::new("snow_sensor_com_error", DataType::Boolean, true),
    ]));

    let file = File::create(path)?;
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(Default::default()))
        .set_max_row_group_row_count(Some(20_000))
        .build();
    let mut writer = ArrowWriter::try_new(file, schema.clone(), Some(properties))?;

    for block in batches {
        if block.is_empty() {
            continue;
        }
        let time: ArrayRef = Arc::new(
            TimestampMillisecondArray::from_iter_values(block.iter().map(|r| r.time_ms))
                .with_timezone("UTC"),
        );
        let plant_id: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|r| r.plant_id.as_deref())
                .collect::<Vec<_>>(),
        ));
        let ncu_id: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|r| r.ncu_id.as_deref())
                .collect::<Vec<_>>(),
        ));
        let main_battery: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.main_battery).collect::<Vec<_>>(),
        ));
        let internal_temp: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.internal_temp).collect::<Vec<_>>(),
        ));
        let wind_speed: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.wind_speed).collect::<Vec<_>>(),
        ));
        let wind_direction: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.wind_direction).collect::<Vec<_>>(),
        ));
        let wind_level: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.wind_level).collect::<Vec<_>>(),
        ));
        let snow_level: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.snow_level).collect::<Vec<_>>(),
        ));
        let irradiance: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.irradiance).collect::<Vec<_>>(),
        ));
        let wind_alarm: ArrayRef = Arc::new(BooleanArray::from(
            block.iter().map(|r| r.wind_alarm).collect::<Vec<_>>(),
        ));
        let gusty_wind_alarm: ArrayRef = Arc::new(BooleanArray::from(
            block.iter().map(|r| r.gusty_wind_alarm).collect::<Vec<_>>(),
        ));
        let snow_alarm: ArrayRef = Arc::new(BooleanArray::from(
            block.iter().map(|r| r.snow_alarm).collect::<Vec<_>>(),
        ));
        let snow_sensor_com_error: ArrayRef = Arc::new(BooleanArray::from(
            block
                .iter()
                .map(|r| r.snow_sensor_com_error)
                .collect::<Vec<_>>(),
        ));

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                time,
                plant_id,
                ncu_id,
                main_battery,
                internal_temp,
                wind_speed,
                wind_direction,
                wind_level,
                snow_level,
                irradiance,
                wind_alarm,
                gusty_wind_alarm,
                snow_alarm,
                snow_sensor_com_error,
            ],
        )?;
        writer.write(&batch)?;
    }

    writer.close()?;
    Ok(())
}
