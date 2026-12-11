use std::path::PathBuf;

use chrono::NaiveDate;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ZipToParquetError {
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("Error de ZIP: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("Error de CSV en {path}: {source}")]
    Csv {
        path: PathBuf,
        #[source]
        source: mini_nube_csv::CsvError,
    },
    #[error("Error de Parquet: {0}")]
    Parquet(#[from] mini_nube_parquet::ParquetError),
    #[error("Entrada inválida: {0}")]
    InvalidInput(String),
    #[error("Salida inválida: {0}")]
    InvalidOutput(String),
    #[error("Entrada insegura dentro del ZIP: {0:?}")]
    UnsafeEntry(String),
    #[error("El ZIP no contiene CSV reconocidos en su raíz")]
    NoRecognizedCsv,
    #[error("Más de un CSV para el mismo tipo y equipo: {0}")]
    DuplicateCsv(String),
    #[error("Timestamp {timestamp} fuera del día UTC {expected} en {path}")]
    TimestampOutsideDay {
        path: PathBuf,
        timestamp: i64,
        expected: NaiveDate,
    },
    #[error("No se puede representar el timestamp {0} en milisegundos")]
    InvalidTimestamp(i64),
    #[error("Error procesando ZIP {path}: {source}")]
    ProcessingZip {
        path: PathBuf,
        #[source]
        source: Box<ZipToParquetError>,
    },
}
