use super::parse_timestamp;
use crate::error::CsvError;
use mini_nube_data_models::EventLogRecord;

pub(crate) fn parse_event_log_line(line: &str) -> Result<Option<EventLogRecord>, CsvError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    match trimmed.split_once(';') {
        Some((timestamp, event)) => Ok(Some(EventLogRecord {
            timestamp: parse_timestamp(timestamp)?,
            event: event.to_string(),
        })),
        None => Err(CsvError::InvalidEventLogLine(line.to_string())),
    }
}
