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

pub fn write_hsu_telemetry(
    path: &std::path::Path,
    batches: &[Vec<HsuTelemetryRecord>],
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
        Field::new("hsu_id", DataType::Utf8, true),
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
        let hsu_id: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|r| r.hsu_id.as_deref())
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
                hsu_id,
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

pub fn write_tcu_telemetry(
    path: &std::path::Path,
    batches: &[Vec<TcuTelemetryRecord>],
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
        Field::new("tcu_id", DataType::Utf8, true),
        Field::new("main_state", DataType::Utf8, true),
        Field::new("backtracking", DataType::Boolean, true),
        Field::new("wind_from_east", DataType::Boolean, true),
        Field::new("active_security_position", DataType::Int64, true),
        Field::new("angle", DataType::Float64, true),
        Field::new("target_angle", DataType::Float64, true),
        Field::new("soc", DataType::Int64, true),
        Field::new("remaining_capacity", DataType::Int64, true),
        Field::new("ps_voltage", DataType::Int64, true),
        Field::new("ps_current", DataType::Int64, true),
        Field::new("voltage", DataType::Int64, true),
        Field::new("current", DataType::Int64, true),
        Field::new("motor_voltage", DataType::Int64, true),
        Field::new("motor_current", DataType::Int64, true),
        Field::new("motor_current_peak", DataType::Int64, true),
        Field::new("motor_state", DataType::Utf8, true),
        Field::new("motor_pwm", DataType::Float64, true),
        Field::new("daily_motor_power_consumption", DataType::Int64, true),
        Field::new("pcb_temp", DataType::Float64, true),
        Field::new("battery_temp", DataType::Float64, true),
        Field::new("alarms_1", DataType::Int64, true),
        Field::new("alarms_2", DataType::Int64, true),
        Field::new("hw_alarms", DataType::Int64, true),
        Field::new("system_monitor_status", DataType::Int64, true),
        Field::new("system_monitor_flags", DataType::Int64, true),
        Field::new("power_section_alarms", DataType::Int64, true),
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
        let tcu_id: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|r| r.tcu_id.as_deref())
                .collect::<Vec<_>>(),
        ));
        let main_state: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|r| r.main_state.as_deref())
                .collect::<Vec<_>>(),
        ));
        let backtracking: ArrayRef = Arc::new(BooleanArray::from(
            block.iter().map(|r| r.backtracking).collect::<Vec<_>>(),
        ));
        let wind_from_east: ArrayRef = Arc::new(BooleanArray::from(
            block.iter().map(|r| r.wind_from_east).collect::<Vec<_>>(),
        ));
        let active_security_position: ArrayRef = Arc::new(Int64Array::from(
            block
                .iter()
                .map(|r| r.active_security_position)
                .collect::<Vec<_>>(),
        ));
        let angle: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.angle).collect::<Vec<_>>(),
        ));
        let target_angle: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.target_angle).collect::<Vec<_>>(),
        ));
        let soc: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.soc).collect::<Vec<_>>(),
        ));
        let remaining_capacity: ArrayRef = Arc::new(Int64Array::from(
            block
                .iter()
                .map(|r| r.remaining_capacity)
                .collect::<Vec<_>>(),
        ));
        let ps_voltage: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.ps_voltage).collect::<Vec<_>>(),
        ));
        let ps_current: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.ps_current).collect::<Vec<_>>(),
        ));
        let voltage: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.voltage).collect::<Vec<_>>(),
        ));
        let current: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.current).collect::<Vec<_>>(),
        ));
        let motor_voltage: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.motor_voltage).collect::<Vec<_>>(),
        ));
        let motor_current: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.motor_current).collect::<Vec<_>>(),
        ));
        let motor_current_peak: ArrayRef = Arc::new(Int64Array::from(
            block
                .iter()
                .map(|r| r.motor_current_peak)
                .collect::<Vec<_>>(),
        ));
        let motor_state: ArrayRef = Arc::new(StringArray::from(
            block
                .iter()
                .map(|r| r.motor_state.as_deref())
                .collect::<Vec<_>>(),
        ));
        let motor_pwm: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.motor_pwm).collect::<Vec<_>>(),
        ));
        let daily_motor_power_consumption: ArrayRef = Arc::new(Int64Array::from(
            block
                .iter()
                .map(|r| r.daily_motor_power_consumption)
                .collect::<Vec<_>>(),
        ));
        let pcb_temp: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.pcb_temp).collect::<Vec<_>>(),
        ));
        let battery_temp: ArrayRef = Arc::new(Float64Array::from(
            block.iter().map(|r| r.battery_temp).collect::<Vec<_>>(),
        ));
        let alarms_1: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.alarms_1).collect::<Vec<_>>(),
        ));
        let alarms_2: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.alarms_2).collect::<Vec<_>>(),
        ));
        let hw_alarms: ArrayRef = Arc::new(Int64Array::from(
            block.iter().map(|r| r.hw_alarms).collect::<Vec<_>>(),
        ));
        let system_monitor_status: ArrayRef = Arc::new(Int64Array::from(
            block
                .iter()
                .map(|r| r.system_monitor_status)
                .collect::<Vec<_>>(),
        ));
        let system_monitor_flags: ArrayRef = Arc::new(Int64Array::from(
            block
                .iter()
                .map(|r| r.system_monitor_flags)
                .collect::<Vec<_>>(),
        ));
        let power_section_alarms: ArrayRef = Arc::new(Int64Array::from(
            block
                .iter()
                .map(|r| r.power_section_alarms)
                .collect::<Vec<_>>(),
        ));

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                time,
                plant_id,
                ncu_id,
                tcu_id,
                main_state,
                backtracking,
                wind_from_east,
                active_security_position,
                angle,
                target_angle,
                soc,
                remaining_capacity,
                ps_voltage,
                ps_current,
                voltage,
                current,
                motor_voltage,
                motor_current,
                motor_current_peak,
                motor_state,
                motor_pwm,
                daily_motor_power_consumption,
                pcb_temp,
                battery_temp,
                alarms_1,
                alarms_2,
                hw_alarms,
                system_monitor_status,
                system_monitor_flags,
                power_section_alarms,
            ],
        )?;
        writer.write(&batch)?;
    }

    writer.close()?;
    Ok(())
}
