// MARK: Registro NCU

/// Registro para `datos_ncu`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NcuRecord {
    pub timestamp: i64,
    pub mqtt_online: bool,
    pub gw1_online: bool,
    pub gw2_online: bool,
    pub ups_power_ok: bool,
    pub ups_battery_low: bool,
    pub stop_button: bool,
    pub bluetooth_enabled: bool,
}

// MARK: Registro de sensores

/// Registro para `datos_ncu_sensor` y `datos_hsu`
#[derive(Debug, Clone, PartialEq)]
pub struct SensorRecord {
    pub timestamp: i64,
    pub main_battery: Option<i64>,
    pub internal_temp: Option<f64>,
    pub wind_speed: Option<f64>,
    pub wind_direction: Option<f64>,
    pub wind_level: Option<i64>,
    pub snow_level: Option<f64>,
    pub irradiance: Option<i64>,
    pub wind_alarm: bool,
    pub gusty_wind_alarm: bool,
    pub snow_alarm: bool,
    pub snow_sensor_com_error: bool,
}

// MARK: Registro TCU

/// Registro para `datos_tcu`
#[derive(Debug, Clone, PartialEq)]
pub struct TcuRecord {
    pub timestamp: i64,
    pub main_state: Option<String>,
    pub backtracking: bool,
    pub wind_from_east: bool,
    pub active_security_position: Option<i64>,
    pub angle: Option<f64>,
    pub target_angle: Option<f64>,
    pub soc: Option<i64>,
    pub remaining_capacity: Option<i64>,
    pub ps_voltage: Option<i64>,
    pub ps_current: Option<i64>,
    pub voltage: Option<i64>,
    pub current: Option<i64>,
    pub motor_voltage: Option<i64>,
    pub motor_current: Option<i64>,
    pub motor_current_peak: Option<i64>,
    pub motor_state: Option<String>,
    pub motor_pwm: Option<f64>,
    pub daily_motor_power_consumption: Option<i64>,
    pub pcb_temp: Option<f64>,
    pub battery_temp: Option<f64>,
    pub alarms_1: Option<i64>,
    pub alarms_2: Option<i64>,
    pub hw_alarms: Option<i64>,
    pub system_monitor_status: Option<i64>,
    pub system_monitor_flags: Option<i64>,
    pub power_section_alarms: Option<i64>,
}

// MARK: Registro de eventos

/// Registro para `ncu_event_log`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventLogRecord {
    pub timestamp: i64,
    pub event: String,
}
