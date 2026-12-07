// MARK: Vistas de la jerarquía registrada

pub(super) const SQL_CREATE_PLANTAS: &str = r#"
CREATE VIEW IF NOT EXISTS v_plantas AS
SELECT DISTINCT plant_id
FROM dispositivos;
"#;

pub(super) const SQL_CREATE_NCUS: &str = r#"
CREATE VIEW IF NOT EXISTS v_ncus AS
SELECT DISTINCT plant_id, ncu_id
FROM dispositivos;
"#;

pub(super) const SQL_CREATE_TCUS: &str = r#"
CREATE VIEW IF NOT EXISTS v_tcus AS
SELECT plant_id, ncu_id, device_id AS tcu_id
FROM dispositivos
WHERE tipo = 'TCU';
"#;

pub(super) const SQL_CREATE_HSUS: &str = r#"
CREATE VIEW IF NOT EXISTS v_hsus AS
SELECT plant_id, ncu_id, device_id AS hsu_id
FROM dispositivos
WHERE tipo = 'HSU';
"#;

// MARK: Datos con contexto de dispositivo

pub(super) const SQL_CREATE_DATOS_HSU: &str = r#"
CREATE VIEW IF NOT EXISTS v_datos_hsu AS
SELECT
    d.plant_id,
    d.ncu_id,
    d.device_id AS hsu_id,
    h.id,
    h.dispositivo_id,
    h.timestamp,
    h.main_battery,
    h.internal_temp,
    h.wind_speed,
    h.wind_direction,
    h.wind_level,
    h.snow_level,
    h.irradiance,
    h.wind_alarm,
    h.gusty_wind_alarm,
    h.snow_alarm,
    h.snow_sensor_com_error,
    CAST(strftime('%Y', h.timestamp, 'unixepoch') AS INTEGER) AS year,
    CAST(strftime('%m', h.timestamp, 'unixepoch') AS INTEGER) AS month,
    CAST(strftime('%d', h.timestamp, 'unixepoch') AS INTEGER) AS day
FROM datos_hsu AS h
JOIN dispositivos AS d ON d.id = h.dispositivo_id
WHERE d.tipo = 'HSU';
"#;

pub(super) const SQL_CREATE_DATOS_TCU: &str = r#"
CREATE VIEW IF NOT EXISTS v_datos_tcu AS
SELECT
    d.plant_id,
    d.ncu_id,
    d.device_id AS tcu_id,
    t.id,
    t.dispositivo_id,
    t.timestamp,
    t.main_state,
    t.backtracking,
    t.wind_from_east,
    t.active_security_position,
    t.angle,
    t.target_angle,
    t.soc,
    t.remaining_capacity,
    t.ps_voltage,
    t.ps_current,
    t.voltage,
    t.current,
    t.motor_voltage,
    t.motor_current,
    t.motor_current_peak,
    t.motor_state,
    t.motor_pwm,
    t.daily_motor_power_consumption,
    t.pcb_temp,
    t.battery_temp,
    t.alarms_1,
    t.alarms_2,
    t.hw_alarms,
    t.system_monitor_status,
    t.system_monitor_flags,
    t.power_section_alarms,
    CAST(strftime('%Y', t.timestamp, 'unixepoch') AS INTEGER) AS year,
    CAST(strftime('%m', t.timestamp, 'unixepoch') AS INTEGER) AS month,
    CAST(strftime('%d', t.timestamp, 'unixepoch') AS INTEGER) AS day
FROM datos_tcu AS t
JOIN dispositivos AS d ON d.id = t.dispositivo_id
WHERE d.tipo = 'TCU';
"#;

// MARK: Datos y eventos NCU

pub(super) const SQL_CREATE_DATOS_NCU: &str = r#"
CREATE VIEW IF NOT EXISTS v_datos_ncu AS
SELECT
    d.plant_id,
    d.ncu_id,
    n.id,
    n.dispositivo_id,
    n.timestamp,
    n.mqtt_online,
    n.gw1_online,
    n.gw2_online,
    n.ups_power_ok,
    n.ups_battery_low,
    n.stop_button,
    n.bluetooth_enabled,
    CAST(strftime('%Y', n.timestamp, 'unixepoch') AS INTEGER) AS year,
    CAST(strftime('%m', n.timestamp, 'unixepoch') AS INTEGER) AS month,
    CAST(strftime('%d', n.timestamp, 'unixepoch') AS INTEGER) AS day
FROM datos_ncu AS n
JOIN dispositivos AS d ON d.id = n.dispositivo_id
WHERE d.tipo = 'NCU';
"#;

pub(super) const SQL_CREATE_DATOS_NCU_SENSOR: &str = r#"
CREATE VIEW IF NOT EXISTS v_datos_ncu_sensor AS
SELECT
    d.plant_id,
    d.ncu_id,
    s.id,
    s.dispositivo_id,
    s.timestamp,
    s.main_battery,
    s.internal_temp,
    s.wind_speed,
    s.wind_direction,
    s.wind_level,
    s.snow_level,
    s.irradiance,
    s.wind_alarm,
    s.gusty_wind_alarm,
    s.snow_alarm,
    s.snow_sensor_com_error,
    CAST(strftime('%Y', s.timestamp, 'unixepoch') AS INTEGER) AS year,
    CAST(strftime('%m', s.timestamp, 'unixepoch') AS INTEGER) AS month,
    CAST(strftime('%d', s.timestamp, 'unixepoch') AS INTEGER) AS day
FROM datos_ncu_sensor AS s
JOIN dispositivos AS d ON d.id = s.dispositivo_id
WHERE d.tipo = 'NCU';
"#;

pub(super) const SQL_CREATE_NCU_EVENT_LOG: &str = r#"
CREATE VIEW IF NOT EXISTS v_ncu_event_log AS
SELECT
    d.plant_id,
    d.ncu_id,
    e.id,
    e.dispositivo_id,
    e.timestamp,
    e.evento,
    CAST(strftime('%Y', e.timestamp, 'unixepoch') AS INTEGER) AS year,
    CAST(strftime('%m', e.timestamp, 'unixepoch') AS INTEGER) AS month,
    CAST(strftime('%d', e.timestamp, 'unixepoch') AS INTEGER) AS day
FROM ncu_event_log AS e
JOIN dispositivos AS d ON d.id = e.dispositivo_id
WHERE d.tipo = 'NCU';
"#;
