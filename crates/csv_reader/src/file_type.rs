use std::path::Path;

// MARK: Tipo de archivo

/// Tipo de archivo CSV detectado a partir del nombre de fichero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CsvFileType {
    NcuEventLog,
    NcuSensors,
    Ncu,
    Hsu { hsu_id: String },
    Tcu { tcu_id: String },
}

impl CsvFileType {
    /// Detecta el tipo de archivo según las convenciones de prefijos:
    /// - `NCU_EVENT_LOG_...` -> `NcuEventLog`
    /// - `NCU_SENSORS_...`   -> `NcuSensors`
    /// - `NCU_...`           -> `Ncu`
    /// - `HSU_...`           -> `Hsu` (con hsu_id = primeros 2 componentes separados por `_`)
    /// - `TCU_...`           -> `Tcu` (con tcu_id = primeros 2 componentes separados por `_`)
    pub fn detect_from_filename(filename: &str) -> Option<Self> {
        let name = Path::new(filename)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(filename);

        if name.starts_with("NCU_EVENT_LOG_") {
            Some(CsvFileType::NcuEventLog)
        } else if name.starts_with("NCU_SENSORS_") {
            Some(CsvFileType::NcuSensors)
        } else if name.starts_with("NCU_") {
            Some(CsvFileType::Ncu)
        } else if name.starts_with("HSU_") {
            let parts: Vec<&str> = name.split('_').collect();
            let hsu_id = if parts.len() >= 2 {
                format!("{}_{}", parts[0], parts[1])
            } else {
                parts[0].to_string()
            };
            Some(CsvFileType::Hsu { hsu_id })
        } else if name.starts_with("TCU_") {
            let parts: Vec<&str> = name.split('_').collect();
            let tcu_id = if parts.len() >= 2 {
                format!("{}_{}", parts[0], parts[1])
            } else {
                parts[0].to_string()
            };
            Some(CsvFileType::Tcu { tcu_id })
        } else {
            None
        }
    }
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use super::CsvFileType;

    #[test]
    fn test_detect_file_type() {
        assert_eq!(
            CsvFileType::detect_from_filename("NCU_2026-08-26.csv"),
            Some(CsvFileType::Ncu)
        );
        assert_eq!(
            CsvFileType::detect_from_filename("NCU_EVENT_LOG_2026-08-26.csv"),
            Some(CsvFileType::NcuEventLog)
        );
        assert_eq!(
            CsvFileType::detect_from_filename("NCU_SENSORS_2026-08-26.csv"),
            Some(CsvFileType::NcuSensors)
        );
        assert_eq!(
            CsvFileType::detect_from_filename("HSU_230_2026-08-26.csv"),
            Some(CsvFileType::Hsu {
                hsu_id: "HSU_230".to_string()
            })
        );
        assert_eq!(
            CsvFileType::detect_from_filename("TCU_001_2026-08-26.csv"),
            Some(CsvFileType::Tcu {
                tcu_id: "TCU_001".to_string()
            })
        );
    }
}
