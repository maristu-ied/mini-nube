use chrono::NaiveDateTime;
use csv::StringRecord;

use crate::error::CsvError;

mod event_log;
mod ncu;
mod sensor;
mod tcu;

pub(crate) use event_log::parse_event_log_line;
pub(crate) use ncu::NcuParser;
pub(crate) use sensor::SensorParser;
pub(crate) use tcu::TcuParser;

// MARK: Conversión de valores

/// Convierte una cadena "YYYY-MM-DD HH:MM:SS" (UTC) a Unix epoch (segundos).
pub fn parse_timestamp(val: &str) -> Result<i64, CsvError> {
    let trimmed = val.trim();
    let dt = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S")
        .map_err(|e| CsvError::DateTimeParse(trimmed.to_string(), e))?;
    Ok(dt.and_utc().timestamp())
}

/// Convierte las representaciones admitidas de booleanos en CSV, sin distinguir mayúsculas.
pub fn parse_bool(val: &str) -> Result<bool, CsvError> {
    match val.trim().to_ascii_lowercase().as_str() {
        "true" | "verdadero" | "1" => Ok(true),
        "false" | "falso" | "0" => Ok(false),
        _ => Err(CsvError::InvalidBoolean(val.to_string())),
    }
}

/// Parsea un valor booleano tolerante a mayúsculas/minúsculas ("true", "True", "TRUE", "false", "False", "1", "0", etc.).
pub fn parse_bool_lenient(val: &str) -> Result<bool, String> {
    match val.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "y" | "t" => Ok(true),
        "false" | "0" | "no" | "n" | "f" => Ok(false),
        other => Err(format!(
            "Valor booleano inválido: '{other}'. Se esperaba true/false, True/False, 1/0."
        )),
    }
}

/// Convierte a i64; devuelve None si está vacío y un error si no es válido.
pub fn parse_int(val: &str) -> Result<Option<i64>, CsvError> {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        trimmed
            .parse::<i64>()
            .map(Some)
            .map_err(|e| CsvError::NumberParse(trimmed.to_string(), e.to_string()))
    }
}

/// Convierte a f64; devuelve None si está vacío y un error si no es válido.
pub fn parse_float(val: &str) -> Result<Option<f64>, CsvError> {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        trimmed
            .parse::<f64>()
            .map(Some)
            .map_err(|e| CsvError::NumberParse(trimmed.to_string(), e.to_string()))
    }
}

/// Convierte una cadena de texto a Option<String>, None si está vacía.
pub fn parse_opt_string(val: &str) -> Option<String> {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

// MARK: Cabeceras

fn column_index(headers: &StringRecord, name: &str) -> Result<usize, CsvError> {
    headers
        .iter()
        .position(|header| header.trim() == name)
        .ok_or_else(|| CsvError::MissingColumn(name.to_string()))
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_timestamp() {
        assert_eq!(parse_timestamp("2026-07-29 00:00:00").unwrap(), 1785283200);
    }

    #[test]
    fn test_parse_bool() {
        for value in [
            "true",
            "TRUE",
            "TRue",
            "verdadero",
            "VERDADERO",
            "VeRdaDero",
            "1",
            "  true  ",
        ] {
            assert!(parse_bool(value).unwrap(), "{value}");
        }
        for value in [
            "false",
            "FALSE",
            "FaLsE",
            "falso",
            "FALSO",
            "FaLsO",
            "0",
            "  false  ",
        ] {
            assert!(!parse_bool(value).unwrap(), "{value}");
        }
        for value in ["", "  ", "yes", "no", "sí", "quizás", "2", "verdadera"] {
            assert!(
                matches!(parse_bool(value), Err(CsvError::InvalidBoolean(invalid)) if invalid == value)
            );
        }
    }

    #[test]
    fn test_parse_bool_lenient() {
        assert!(parse_bool_lenient("true").unwrap());
        assert!(parse_bool_lenient("True").unwrap());
        assert!(parse_bool_lenient("TRUE").unwrap());
        assert!(parse_bool_lenient("1").unwrap());
        assert!(!parse_bool_lenient("false").unwrap());
        assert!(!parse_bool_lenient("False").unwrap());
        assert!(!parse_bool_lenient("FALSE").unwrap());
        assert!(!parse_bool_lenient("0").unwrap());
        assert!(parse_bool_lenient("yes").unwrap());
        assert!(!parse_bool_lenient("no").unwrap());
        assert!(parse_bool_lenient("invalid").is_err());
    }
}
