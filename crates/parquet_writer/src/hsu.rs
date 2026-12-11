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

use crate::{HsuTelemetryRecord, ParquetError};

// MARK: Escritura incremental

/// Escritor incremental de telemetría HSU, en el orden de los bloques recibidos.
///
/// Cada llamada toma prestado únicamente el bloque actual. El consumidor puede
/// liberarlo al volver de `write_batch`; el escritor conserva los buffers de
/// codificación de Parquet, pero no los registros de bloques anteriores.
/// Es obligatorio llamar a `close` y comprobar su resultado para finalizar el
/// fichero. El escritor no publica, sustituye ni elimina archivos de destino.
pub struct HsuTelemetryWriter<W: Write + Send = File> {
    writer: ArrowWriter<W>,
    schema: Arc<Schema>,
}

impl HsuTelemetryWriter<File> {
    /// Crea o trunca el fichero indicado. La publicación protegida corresponde
    /// al consumidor, que puede indicar aquí la ruta de un fichero temporal.
    pub fn new(path: &Path) -> Result<Self, ParquetError> {
        Self::from_writer(File::create(path)?)
    }
}

impl<W: Write + Send> HsuTelemetryWriter<W> {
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
    pub fn write_batch(&mut self, records: &[HsuTelemetryRecord]) -> Result<(), ParquetError> {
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
pub fn write_hsu_telemetry(
    path: &Path,
    batches: &[Vec<HsuTelemetryRecord>],
) -> Result<(), ParquetError> {
    let mut writer = HsuTelemetryWriter::new(path)?;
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
    ]))
}

fn record_batch(
    schema: Arc<Schema>,
    records: &[HsuTelemetryRecord],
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
    let hsu_id: ArrayRef = Arc::new(StringArray::from_iter(
        records.iter().map(|r| r.hsu_id.as_deref()),
    ));
    let main_battery: ArrayRef = Arc::new(Int64Array::from_iter(
        records.iter().map(|r| r.main_battery),
    ));
    let internal_temp: ArrayRef = Arc::new(Float64Array::from_iter(
        records.iter().map(|r| r.internal_temp),
    ));
    let wind_speed: ArrayRef = Arc::new(Float64Array::from_iter(
        records.iter().map(|r| r.wind_speed),
    ));
    let wind_direction: ArrayRef = Arc::new(Float64Array::from_iter(
        records.iter().map(|r| r.wind_direction),
    ));
    let wind_level: ArrayRef =
        Arc::new(Int64Array::from_iter(records.iter().map(|r| r.wind_level)));
    let snow_level: ArrayRef = Arc::new(Float64Array::from_iter(
        records.iter().map(|r| r.snow_level),
    ));
    let irradiance: ArrayRef =
        Arc::new(Int64Array::from_iter(records.iter().map(|r| r.irradiance)));
    let wind_alarm: ArrayRef = Arc::new(BooleanArray::from_iter(
        records.iter().map(|r| r.wind_alarm),
    ));
    let gusty_wind_alarm: ArrayRef = Arc::new(BooleanArray::from_iter(
        records.iter().map(|r| r.gusty_wind_alarm),
    ));
    let snow_alarm: ArrayRef = Arc::new(BooleanArray::from_iter(
        records.iter().map(|r| r.snow_alarm),
    ));
    let snow_sensor_com_error: ArrayRef = Arc::new(BooleanArray::from_iter(
        records.iter().map(|r| r.snow_sensor_com_error),
    ));

    Ok(RecordBatch::try_new(
        schema,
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
    )?)
}
