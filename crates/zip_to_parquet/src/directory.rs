use std::fs;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;

use crate::ZipToParquetError;

pub(crate) struct DailyZip {
    pub path: PathBuf,
    pub date: NaiveDate,
}

/// Solo archivos de la raíz, sin seguir enlaces ni descender a subdirectorios.
pub(crate) fn select_zips(input: &Path) -> Result<Vec<DailyZip>, ZipToParquetError> {
    let mut files = Vec::new();
    for entry in fs::read_dir(input)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if let Some(date) = zip_date(name)? {
            files.push(DailyZip {
                path: entry.path(),
                date,
            });
        }
    }
    files.sort_by_key(|file| file.date);
    Ok(files)
}

fn zip_date(name: &str) -> Result<Option<NaiveDate>, ZipToParquetError> {
    let bytes = name.as_bytes();
    if bytes.len() != 14
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || &bytes[10..] != b".zip"
        || !bytes[..10]
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return Ok(None);
    }
    NaiveDate::parse_from_str(&name[..10], "%Y-%m-%d")
        .map(Some)
        .map_err(|_| ZipToParquetError::InvalidInput(format!("fecha imposible en {name}")))
}
