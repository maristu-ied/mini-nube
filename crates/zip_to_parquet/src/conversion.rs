use std::path::Path;

use chrono::{DateTime, NaiveDate};

use crate::ZipToParquetError;

pub(crate) fn validate_day(
    csv: &Path,
    timestamp: i64,
    date: NaiveDate,
) -> Result<(), ZipToParquetError> {
    if DateTime::from_timestamp(timestamp, 0).map(|time| time.date_naive()) != Some(date) {
        return Err(ZipToParquetError::TimestampOutsideDay {
            path: csv.to_path_buf(),
            timestamp,
            expected: date,
        });
    }
    Ok(())
}

pub(crate) fn time_ms(timestamp: i64) -> Result<i64, ZipToParquetError> {
    timestamp
        .checked_mul(1_000)
        .ok_or(ZipToParquetError::InvalidTimestamp(timestamp))
}

/// Reproduce la persistencia de columnas REAL en SQLite: NaN se convierte en
/// NULL y el cero negativo pierde su signo. Los infinitos se conservan.
pub(crate) fn sqlite_real(value: Option<f64>) -> Option<f64> {
    value
        .filter(|value| !value.is_nan())
        .map(|value| if value == 0.0 { 0.0 } else { value })
}

/// Mantiene la distribución de bloques de db_to_parquet sin clonar registros.
pub(crate) fn record_blocks<T>(
    records: impl IntoIterator<Item = Result<T, ZipToParquetError>>,
) -> Result<Vec<Vec<T>>, ZipToParquetError> {
    let mut blocks = Vec::new();
    let mut block = Vec::with_capacity(20_000);
    for record in records {
        block.push(record?);
        if block.len() == 20_000 {
            blocks.push(std::mem::replace(&mut block, Vec::with_capacity(20_000)));
        }
    }
    if !block.is_empty() {
        blocks.push(block);
    }
    Ok(blocks)
}
