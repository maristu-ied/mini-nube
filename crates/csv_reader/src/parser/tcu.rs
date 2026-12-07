use csv::StringRecord;

use super::{column_index, parse_bool, parse_float, parse_int, parse_opt_string, parse_timestamp};
use crate::error::CsvError;
use mini_nube_data_models::TcuRecord;

// MARK: Índices de columnas TCU

pub(crate) struct TcuParser {
    datetime: usize,
    main_state: usize,
    backtracking: usize,
    wind_from_east: usize,
    active_security_position: usize,
    angle: usize,
    target_angle: usize,
    soc: usize,
    remaining_capacity: usize,
    ps_voltage: usize,
    ps_current: usize,
    voltage: usize,
    current: usize,
    motor_voltage: usize,
    motor_current: usize,
    motor_current_peak: usize,
    motor_state: usize,
    motor_pwm: usize,
    daily_motor_power_consumption: usize,
    pcb_temp: usize,
    battery_temp: usize,
    alarms_1: usize,
    alarms_2: usize,
    hw_alarms: usize,
    system_monitor_status: usize,
    system_monitor_flags: usize,
    power_section_alarms: usize,
}

// MARK: Parseo de registros TCU

impl TcuParser {
    pub(crate) fn new(headers: &StringRecord) -> Result<Self, CsvError> {
        Ok(Self {
            datetime: column_index(headers, "datetime")?,
            main_state: column_index(headers, "main_state")?,
            backtracking: column_index(headers, "backtracking")?,
            wind_from_east: column_index(headers, "wind_from_east")?,
            active_security_position: column_index(headers, "active_security_position")?,
            angle: column_index(headers, "angle")?,
            target_angle: column_index(headers, "target_angle")?,
            soc: column_index(headers, "soc")?,
            remaining_capacity: column_index(headers, "remaining_capacity")?,
            ps_voltage: column_index(headers, "ps_voltage")?,
            ps_current: column_index(headers, "ps_current")?,
            voltage: column_index(headers, "voltage")?,
            current: column_index(headers, "current")?,
            motor_voltage: column_index(headers, "motor_voltage")?,
            motor_current: column_index(headers, "motor_current")?,
            motor_current_peak: column_index(headers, "motor_current_peak")?,
            motor_state: column_index(headers, "motor_state")?,
            motor_pwm: column_index(headers, "motor_pwm")?,
            daily_motor_power_consumption: column_index(headers, "daily_motor_power_consumption")?,
            pcb_temp: column_index(headers, "pcb_temp")?,
            battery_temp: column_index(headers, "battery_temp")?,
            alarms_1: column_index(headers, "alarms_1")?,
            alarms_2: column_index(headers, "alarms_2")?,
            hw_alarms: column_index(headers, "hw_alarms")?,
            system_monitor_status: column_index(headers, "system_monitor_status")?,
            system_monitor_flags: column_index(headers, "system_monitor_flags")?,
            power_section_alarms: column_index(headers, "power_section_alarms")?,
        })
    }

    pub(crate) fn parse(&self, record: &StringRecord) -> Result<TcuRecord, CsvError> {
        Ok(TcuRecord {
            timestamp: parse_timestamp(record.get(self.datetime).unwrap_or_default())?,
            main_state: parse_opt_string(record.get(self.main_state).unwrap_or_default()),
            backtracking: parse_bool(record.get(self.backtracking).unwrap_or_default())?,
            wind_from_east: parse_bool(record.get(self.wind_from_east).unwrap_or_default())?,
            active_security_position: parse_int(
                record
                    .get(self.active_security_position)
                    .unwrap_or_default(),
            )?,
            angle: parse_float(record.get(self.angle).unwrap_or_default())?,
            target_angle: parse_float(record.get(self.target_angle).unwrap_or_default())?,
            soc: parse_int(record.get(self.soc).unwrap_or_default())?,
            remaining_capacity: parse_int(record.get(self.remaining_capacity).unwrap_or_default())?,
            ps_voltage: parse_int(record.get(self.ps_voltage).unwrap_or_default())?,
            ps_current: parse_int(record.get(self.ps_current).unwrap_or_default())?,
            voltage: parse_int(record.get(self.voltage).unwrap_or_default())?,
            current: parse_int(record.get(self.current).unwrap_or_default())?,
            motor_voltage: parse_int(record.get(self.motor_voltage).unwrap_or_default())?,
            motor_current: parse_int(record.get(self.motor_current).unwrap_or_default())?,
            motor_current_peak: parse_int(record.get(self.motor_current_peak).unwrap_or_default())?,
            motor_state: parse_opt_string(record.get(self.motor_state).unwrap_or_default()),
            motor_pwm: parse_float(record.get(self.motor_pwm).unwrap_or_default())?,
            daily_motor_power_consumption: parse_int(
                record
                    .get(self.daily_motor_power_consumption)
                    .unwrap_or_default(),
            )?,
            pcb_temp: parse_float(record.get(self.pcb_temp).unwrap_or_default())?,
            battery_temp: parse_float(record.get(self.battery_temp).unwrap_or_default())?,
            alarms_1: parse_int(record.get(self.alarms_1).unwrap_or_default())?,
            alarms_2: parse_int(record.get(self.alarms_2).unwrap_or_default())?,
            hw_alarms: parse_int(record.get(self.hw_alarms).unwrap_or_default())?,
            system_monitor_status: parse_int(
                record.get(self.system_monitor_status).unwrap_or_default(),
            )?,
            system_monitor_flags: parse_int(
                record.get(self.system_monitor_flags).unwrap_or_default(),
            )?,
            power_section_alarms: parse_int(
                record.get(self.power_section_alarms).unwrap_or_default(),
            )?,
        })
    }
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_record_maps_tcu_columns() {
        let headers = StringRecord::from(vec![
            "datetime",
            "main_state",
            "backtracking",
            "wind_from_east",
            "active_security_position",
            "angle",
            "target_angle",
            "soc",
            "remaining_capacity",
            "ps_voltage",
            "ps_current",
            "voltage",
            "current",
            "motor_voltage",
            "motor_current",
            "motor_current_peak",
            "motor_state",
            "motor_pwm",
            "daily_motor_power_consumption",
            "pcb_temp",
            "battery_temp",
            "alarms_1",
            "alarms_2",
            "hw_alarms",
            "system_monitor_status",
            "system_monitor_flags",
            "power_section_alarms",
        ]);
        let record = StringRecord::from(vec![
            "2026-07-29 00:00:00",
            " AUTO ",
            "true",
            "false",
            "1",
            "2.5",
            "3.5",
            "4",
            "5",
            "6",
            "7",
            "8",
            "9",
            "10",
            "11",
            "12",
            " OFF ",
            "13.5",
            "14",
            "15.5",
            "16.5",
            "17",
            "18",
            "19",
            "20",
            "21",
            "22",
        ]);

        assert_eq!(
            TcuParser::new(&headers).unwrap().parse(&record).unwrap(),
            TcuRecord {
                timestamp: 1785283200,
                main_state: Some("AUTO".to_string()),
                backtracking: true,
                wind_from_east: false,
                active_security_position: Some(1),
                angle: Some(2.5),
                target_angle: Some(3.5),
                soc: Some(4),
                remaining_capacity: Some(5),
                ps_voltage: Some(6),
                ps_current: Some(7),
                voltage: Some(8),
                current: Some(9),
                motor_voltage: Some(10),
                motor_current: Some(11),
                motor_current_peak: Some(12),
                motor_state: Some("OFF".to_string()),
                motor_pwm: Some(13.5),
                daily_motor_power_consumption: Some(14),
                pcb_temp: Some(15.5),
                battery_temp: Some(16.5),
                alarms_1: Some(17),
                alarms_2: Some(18),
                hw_alarms: Some(19),
                system_monitor_status: Some(20),
                system_monitor_flags: Some(21),
                power_section_alarms: Some(22),
            }
        );
    }
}
