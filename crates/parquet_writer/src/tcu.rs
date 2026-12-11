use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use arrow::array::{
    ArrayRef, BooleanArray, Float64Array, Int64Array, StringArray, TimestampMillisecondArray,
};
use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

use crate::{ParquetError, TcuTelemetryRecord};

// MARK: Escritura incremental

/// Escritor incremental de telemetría TCU, en el orden de los bloques recibidos.
///
/// Cada llamada toma prestado únicamente el bloque actual. El consumidor puede
/// liberarlo al volver de `write_batch`; el escritor conserva los buffers de
/// codificación de Parquet, pero no los registros de bloques anteriores.
/// Es obligatorio llamar a `close` y comprobar su resultado para finalizar el
/// fichero. El escritor no publica, sustituye ni elimina archivos de destino.
pub struct TcuTelemetryWriter<W: Write + Send = File> {
    writer: ArrowWriter<W>,
    schema: Arc<Schema>,
}

impl TcuTelemetryWriter<File> {
    /// Crea o trunca el fichero indicado. La publicación protegida corresponde
    /// al consumidor, que puede indicar aquí la ruta de un fichero temporal.
    pub fn new(path: &Path) -> Result<Self, ParquetError> {
        Self::from_writer(File::create(path)?)
    }
}

impl<W: Write + Send> TcuTelemetryWriter<W> {
    /// Crea un escritor sobre una salida de bytes, propagando sus errores de E/S.
    pub fn from_writer(output: W) -> Result<Self, ParquetError> {
        let properties = WriterProperties::builder()
            .set_compression(Compression::ZSTD(Default::default()))
            .set_max_row_group_row_count(Some(20_000))
            .build();
        let schema = schema();
        Ok(Self {
            writer: ArrowWriter::try_new(output, schema.clone(), Some(properties))?,
            schema,
        })
    }

    /// Añade un bloque sin ordenar ni deduplicar sus filas. Los bloques vacíos
    /// no añaden filas ni grupos. Los errores se devuelven al consumidor.
    pub fn write_batch(&mut self, records: &[TcuTelemetryRecord]) -> Result<(), ParquetError> {
        if !records.is_empty() {
            let batch = record_batch(self.schema.clone(), records)?;
            self.writer.write(&batch)?;
        }
        Ok(())
    }

    /// Finaliza los grupos pendientes y el footer. Devuelve error si no se puede
    /// completar la salida; descartar el escritor no sustituye a este cierre.
    pub fn close(self) -> Result<(), ParquetError> {
        self.writer.close()?;
        Ok(())
    }
}

/// Escribe todos los bloques usando la API compatible de una sola llamada.
pub fn write_tcu_telemetry(
    path: &Path,
    batches: &[Vec<TcuTelemetryRecord>],
) -> Result<(), ParquetError> {
    let mut writer = TcuTelemetryWriter::new(path)?;
    for block in batches {
        writer.write_batch(block)?;
    }
    writer.close()
}

// MARK: Esquema y conversión Arrow

fn schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new(
            "time",
            DataType::Timestamp(TimeUnit::Millisecond, Some(Arc::<str>::from("UTC"))),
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
    ]))
}

fn record_batch(
    schema: Arc<Schema>,
    records: &[TcuTelemetryRecord],
) -> Result<RecordBatch, ParquetError> {
    let time: ArrayRef = Arc::new(
        TimestampMillisecondArray::from_iter_values(records.iter().map(|r| r.time_ms))
            .with_timezone("UTC"),
    );
    let plant_id: ArrayRef = Arc::new(StringArray::from_iter(
        records.iter().map(|r| r.plant_id.as_deref()),
    ));
    let ncu_id: ArrayRef = Arc::new(StringArray::from_iter(
        records.iter().map(|r| r.ncu_id.as_deref()),
    ));
    let tcu_id: ArrayRef = Arc::new(StringArray::from_iter(
        records.iter().map(|r| r.tcu_id.as_deref()),
    ));
    let main_state: ArrayRef = Arc::new(StringArray::from_iter(
        records.iter().map(|r| r.main_state.as_deref()),
    ));
    let backtracking: ArrayRef = Arc::new(BooleanArray::from_iter(
        records.iter().map(|r| r.backtracking),
    ));
    let wind_from_east: ArrayRef = Arc::new(BooleanArray::from_iter(
        records.iter().map(|r| r.wind_from_east),
    ));
    let active_security_position: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.active_security_position),
    ));
    let angle: ArrayRef = Arc::new(Float64Array::from_iter(records.iter().map(|r| r.angle)));
    let target_angle: ArrayRef = Arc::new(Float64Array::from_iter(
        records.iter().map(|r| r.target_angle),
    ));
    let soc: ArrayRef = Arc::new(Int64Array::from_iter(records.iter().map(|r| r.soc)));
    let remaining_capacity: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.remaining_capacity),
    ));
    let ps_voltage: ArrayRef =
        Arc::new(Int64Array::from_iter(records.iter().map(|r| r.ps_voltage)));
    let ps_current: ArrayRef =
        Arc::new(Int64Array::from_iter(records.iter().map(|r| r.ps_current)));
    let voltage: ArrayRef = Arc::new(Int64Array::from_iter(records.iter().map(|r| r.voltage)));
    let current: ArrayRef = Arc::new(Int64Array::from_iter(records.iter().map(|r| r.current)));
    let motor_voltage: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.motor_voltage),
    ));
    let motor_current: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.motor_current),
    ));
    let motor_current_peak: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.motor_current_peak),
    ));
    let motor_state: ArrayRef = Arc::new(StringArray::from_iter(
        records.iter().map(|r| r.motor_state.as_deref()),
    ));
    let motor_pwm: ArrayRef =
        Arc::new(Float64Array::from_iter(records.iter().map(|r| r.motor_pwm)));
    let daily_motor_power_consumption: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.daily_motor_power_consumption),
    ));
    let pcb_temp: ArrayRef = Arc::new(Float64Array::from_iter(records.iter().map(|r| r.pcb_temp)));
    let battery_temp: ArrayRef = Arc::new(Float64Array::from_iter(
        records.iter().map(|r| r.battery_temp),
    ));
    let alarms_1: ArrayRef = Arc::new(Int64Array::from_iter(records.iter().map(|r| r.alarms_1)));
    let alarms_2: ArrayRef = Arc::new(Int64Array::from_iter(records.iter().map(|r| r.alarms_2)));
    let hw_alarms: ArrayRef = Arc::new(Int64Array::from_iter(records.iter().map(|r| r.hw_alarms)));
    let system_monitor_status: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.system_monitor_status),
    ));
    let system_monitor_flags: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.system_monitor_flags),
    ));
    let power_section_alarms: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.power_section_alarms),
    ));

    Ok(RecordBatch::try_new(
        schema,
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
    )?)
}
