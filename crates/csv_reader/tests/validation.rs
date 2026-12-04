use std::path::Path;

use csv::WriterBuilder;
use mini_nube_csv::{read_ncu_csv, read_sensor_csv, read_tcu_csv, CsvError};
use tempfile::NamedTempFile;

#[derive(Clone, Copy)]
enum CsvKind {
    Ncu,
    Sensor,
    Tcu,
}

impl CsvKind {
    fn headers(self) -> Vec<&'static str> {
        let headers = match self {
            Self::Ncu => "datetime,mqtt_online,gw1_online,gw2_online,ups_power_ok,ups_battery_low,stop_button,bluetooth_enabled",
            Self::Sensor => "datetime,main_battery,internal_temp,wind_speed,wind_direction,wind_level,snow_level,irradiance,wind_alarm,gusty_wind_alarm,snow_alarm,snow_sensor_com_error",
            Self::Tcu => "datetime,main_state,backtracking,wind_from_east,active_security_position,angle,target_angle,soc,remaining_capacity,ps_voltage,ps_current,voltage,current,motor_voltage,motor_current,motor_current_peak,motor_state,motor_pwm,daily_motor_power_consumption,pcb_temp,battery_temp,alarms_1,alarms_2,hw_alarms,system_monitor_status,system_monitor_flags,power_section_alarms",
        };
        headers.split(',').collect()
    }

    fn boolean_columns(self) -> &'static [&'static str] {
        match self {
            Self::Ncu => &[
                "mqtt_online",
                "gw1_online",
                "gw2_online",
                "ups_power_ok",
                "ups_battery_low",
                "stop_button",
                "bluetooth_enabled",
            ],
            Self::Sensor => &[
                "wind_alarm",
                "gusty_wind_alarm",
                "snow_alarm",
                "snow_sensor_com_error",
            ],
            Self::Tcu => &["backtracking", "wind_from_east"],
        }
    }

    fn read_booleans(self, path: &Path) -> Result<Vec<bool>, CsvError> {
        match self {
            Self::Ncu => read_ncu_csv(path).map(|records| {
                records
                    .into_iter()
                    .flat_map(|r| {
                        [
                            r.mqtt_online,
                            r.gw1_online,
                            r.gw2_online,
                            r.ups_power_ok,
                            r.ups_battery_low,
                            r.stop_button,
                            r.bluetooth_enabled,
                        ]
                    })
                    .collect()
            }),
            Self::Sensor => read_sensor_csv(path).map(|records| {
                records
                    .into_iter()
                    .flat_map(|r| {
                        [
                            r.wind_alarm,
                            r.gusty_wind_alarm,
                            r.snow_alarm,
                            r.snow_sensor_com_error,
                        ]
                    })
                    .collect()
            }),
            Self::Tcu => read_tcu_csv(path).map(|records| {
                records
                    .into_iter()
                    .flat_map(|r| [r.backtracking, r.wind_from_east])
                    .collect()
            }),
        }
    }
}

fn csv_file(headers: &[&str], record: Option<&[&str]>) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    {
        let mut writer = WriterBuilder::new()
            .delimiter(b';')
            .from_writer(file.as_file_mut());
        writer.write_record(headers).unwrap();
        if let Some(record) = record {
            writer.write_record(record).unwrap();
        }
        writer.flush().unwrap();
    }
    file
}

// MARK: Validación de cabeceras

#[test]
fn each_missing_column_is_reported_for_every_csv_type() {
    for kind in [CsvKind::Ncu, CsvKind::Sensor, CsvKind::Tcu] {
        let headers = kind.headers();
        for (index, missing) in headers.iter().enumerate() {
            let mut remaining = headers.clone();
            remaining.remove(index);
            let file = csv_file(&remaining, None);
            assert!(
                matches!(kind.read_booleans(file.path()), Err(CsvError::MissingColumn(name)) if name == *missing),
                "{missing}"
            );
        }
    }
}

// MARK: Validación de booleanos en registros

#[test]
fn every_boolean_column_accepts_supported_representations() {
    for kind in [CsvKind::Ncu, CsvKind::Sensor, CsvKind::Tcu] {
        let headers = kind.headers();
        for (value, expected) in [
            ("true", true),
            ("VeRdaDero", true),
            ("1", true),
            ("FALSE", false),
            ("FaLsO", false),
            ("0", false),
        ] {
            let mut row = vec![""; headers.len()];
            row[0] = "2026-07-29 00:00:00";
            for name in kind.boolean_columns() {
                let index = headers.iter().position(|header| header == name).unwrap();
                row[index] = value;
            }
            let file = csv_file(&headers, Some(&row));
            assert_eq!(
                kind.read_booleans(file.path()).unwrap(),
                vec![expected; kind.boolean_columns().len()]
            );
        }
    }
}

#[test]
fn every_boolean_column_rejects_empty_and_invalid_values() {
    for kind in [CsvKind::Ncu, CsvKind::Sensor, CsvKind::Tcu] {
        let headers = kind.headers();
        for name in kind.boolean_columns() {
            for invalid in ["", "  ", "yes"] {
                let mut row = vec![""; headers.len()];
                row[0] = "2026-07-29 00:00:00";
                for boolean in kind.boolean_columns() {
                    let index = headers.iter().position(|header| header == boolean).unwrap();
                    row[index] = "false";
                }
                let index = headers.iter().position(|header| header == name).unwrap();
                row[index] = invalid;
                let file = csv_file(&headers, Some(&row));
                assert!(
                    matches!(kind.read_booleans(file.path()), Err(CsvError::InvalidBoolean(value)) if value == invalid),
                    "{name}: {invalid:?}"
                );
            }
        }
    }
}
