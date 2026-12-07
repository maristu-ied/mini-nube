use mini_nube_data_models::TcuRecord;
use rusqlite::{params, Connection};

use crate::error::DbError;
use crate::repository::{count_existing, get_or_create_device, log_ingestion, IngestionLogEntry};
use crate::tables::DataTable;

// MARK: Inserción de registros TCU

/// Inserta los registros TCU de un fichero en `datos_tcu` y registra la ingesta.
pub fn insert_tcu_records(
    conn: &mut Connection,
    plant_id: &str,
    ncu_id: &str,
    tcu_id: &str,
    file_name: &str,
    hash: &str,
    records: &[TcuRecord],
) -> Result<usize, DbError> {
    let device_row_id = get_or_create_device(conn, plant_id, ncu_id, "TCU", tcu_id)?;
    if records.is_empty() {
        return Ok(0);
    }

    let timestamps: Vec<i64> = records.iter().map(|r| r.timestamp).collect();
    let existing = count_existing(
        conn,
        DataTable::Tcu.table_name(),
        device_row_id,
        &timestamps,
    )?;
    let new_rows = records.len().saturating_sub(existing);

    let start_timestamp = records.first().map(|r| r.timestamp);
    let end_timestamp = records.last().map(|r| r.timestamp);

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare_cached(
            r#"
            INSERT OR REPLACE INTO datos_tcu
               (dispositivo_id, timestamp, main_state, backtracking, wind_from_east,
                active_security_position, angle, target_angle, soc, remaining_capacity,
                ps_voltage, ps_current, voltage, current, motor_voltage, motor_current,
                motor_current_peak, motor_state, motor_pwm, daily_motor_power_consumption,
                pcb_temp, battery_temp, alarms_1, alarms_2, hw_alarms,
                system_monitor_status, system_monitor_flags, power_section_alarms)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )?;

        for r in records {
            stmt.execute(params![
                device_row_id,
                r.timestamp,
                r.main_state,
                if r.backtracking { 1 } else { 0 },
                if r.wind_from_east { 1 } else { 0 },
                r.active_security_position,
                r.angle,
                r.target_angle,
                r.soc,
                r.remaining_capacity,
                r.ps_voltage,
                r.ps_current,
                r.voltage,
                r.current,
                r.motor_voltage,
                r.motor_current,
                r.motor_current_peak,
                r.motor_state,
                r.motor_pwm,
                r.daily_motor_power_consumption,
                r.pcb_temp,
                r.battery_temp,
                r.alarms_1,
                r.alarms_2,
                r.hw_alarms,
                r.system_monitor_status,
                r.system_monitor_flags,
                r.power_section_alarms,
            ])?;
        }
    }
    tx.commit()?;

    log_ingestion(
        conn,
        &IngestionLogEntry {
            plant_id,
            ncu_id,
            file_name,
            data_type: DataTable::Tcu.table_name(),
            new_rows,
            updated_rows: existing,
            start_timestamp,
            end_timestamp,
            hash,
        },
    )?;

    Ok(records.len())
}
