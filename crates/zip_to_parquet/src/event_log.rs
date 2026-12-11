use std::collections::HashMap;
use std::path::Path;

use chrono::NaiveDate;
use mini_nube_csv::read_event_log_csv;
use mini_nube_parquet::{write_ncu_event_log, NcuEventRecord};

use crate::conversion::{record_blocks, time_ms, validate_day};
use crate::{output, IngestSummary, ZipToParquetError};

pub(crate) fn convert(
    csv: &Path,
    output: &Path,
    plant: &str,
    ncu: &str,
    date: NaiveDate,
) -> Result<IngestSummary, ZipToParquetError> {
    let records = read_event_log_csv(csv).map_err(|source| ZipToParquetError::Csv {
        path: csv.to_path_buf(),
        source,
    })?;
    let mut last_occurrence = HashMap::new();
    for (index, record) in records.into_iter().enumerate() {
        validate_day(csv, record.timestamp, date)?;
        last_occurrence.insert((record.timestamp, record.event), index);
    }
    if last_occurrence.is_empty() {
        return Ok(IngestSummary::default());
    }
    // INSERT OR REPLACE asigna un id nuevo a cada repetición. Para empates de
    // timestamp, db_to_parquet ordena por ese id: A, B, A se exporta como B, A.
    let mut events = last_occurrence.into_iter().collect::<Vec<_>>();
    events.sort_unstable_by_key(|((timestamp, _), index)| (*timestamp, *index));
    let rows = events.len();
    let blocks = record_blocks(events.into_iter().map(|((timestamp, event), _)| {
        Ok(NcuEventRecord {
            time_ms: time_ms(timestamp)?,
            plant_id: Some(plant.to_owned()),
            ncu_id: Some(ncu.to_owned()),
            evento: Some(event),
        })
    }))?;
    output::write_partition(output, "ncu_event_log", plant, ncu, date, |temporary| {
        Ok(write_ncu_event_log(temporary, &blocks)?)
    })?;
    Ok(IngestSummary {
        zip_files: 0,
        parquet_files: 1,
        rows,
    })
}
