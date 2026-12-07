// MARK: Tablas de datos

/// Tabla de datos de la BD en la que se almacena cada tipo de registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataTable {
    Ncu,
    NcuSensor,
    Hsu,
    Tcu,
    NcuEventLog,
}

impl DataTable {
    /// Nombre de la tabla en SQLite.
    pub fn table_name(&self) -> &'static str {
        match self {
            DataTable::Ncu => "datos_ncu",
            DataTable::NcuSensor => "datos_ncu_sensor",
            DataTable::Hsu => "datos_hsu",
            DataTable::Tcu => "datos_tcu",
            DataTable::NcuEventLog => "ncu_event_log",
        }
    }
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use super::DataTable;

    #[test]
    fn table_names_match_schema() {
        assert_eq!(DataTable::Ncu.table_name(), "datos_ncu");
        assert_eq!(DataTable::NcuSensor.table_name(), "datos_ncu_sensor");
        assert_eq!(DataTable::Hsu.table_name(), "datos_hsu");
        assert_eq!(DataTable::Tcu.table_name(), "datos_tcu");
        assert_eq!(DataTable::NcuEventLog.table_name(), "ncu_event_log");
    }
}
