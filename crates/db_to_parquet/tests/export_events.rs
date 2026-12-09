use std::fs;

use mini_nube_db::{get_or_create_device, initialize};
use mini_nube_db_to_parquet::{
    export_all_types, export_hsu_telemetry, export_ncu_event_log, export_ncu_sensor_telemetry,
    export_tcu_telemetry,
};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use rusqlite::{params, Connection};
use tempfile::TempDir;

fn create_event_db(path: &std::path::Path) {
    let conn = Connection::open(path).unwrap();
    initialize(&conn).unwrap();

    let device_id = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "NCU", "NCU_1").unwrap();
    conn.execute(
        "INSERT INTO ncu_event_log (dispositivo_id, timestamp, evento) VALUES (?, ?, ?)",
        params![device_id, 1767225600_i64, "inicio;detalle"],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO ncu_event_log (dispositivo_id, timestamp, evento) VALUES (?, ?, ?)",
        params![device_id, 1767225601_i64, "fin"],
    )
    .unwrap();
}

#[test]
fn reexporta_eventos_diarios_con_sustitucion_protegida() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();
    create_event_db(&db_path);

    assert_eq!(export_ncu_event_log(&db_path, &output).unwrap(), 1);

    let target = output
        .join("ncu_event_log")
        .join("PLANTA_A")
        .join("2026")
        .join("01")
        .join("01")
        .join("data.parquet");
    assert!(target.is_file());

    let file = fs::File::open(&target).unwrap();
    let builder = ParquetRecordBatchReaderBuilder::try_new(file).unwrap();
    let reader = builder.build().unwrap();
    let batches: Vec<_> = reader.collect::<Result<_, _>>().unwrap();
    assert_eq!(
        batches.iter().map(|batch| batch.num_rows()).sum::<usize>(),
        2
    );

    let conn = Connection::open(&db_path).unwrap();
    let device_id = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "NCU", "NCU_1").unwrap();
    conn.execute(
        "INSERT INTO ncu_event_log (dispositivo_id, timestamp, evento) VALUES (?, ?, ?)",
        params![device_id, 1767225602_i64, "nuevo"],
    )
    .unwrap();

    assert_eq!(export_ncu_event_log(&db_path, &output).unwrap(), 1);
    assert!(!target.with_extension("parquet.backup").exists());

    let file = fs::File::open(&target).unwrap();
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    let batches: Vec<_> = reader.collect::<Result<_, _>>().unwrap();
    assert_eq!(
        batches.iter().map(|batch| batch.num_rows()).sum::<usize>(),
        3
    );
}

#[test]
fn exporta_telemetria_ncu_por_dia() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let ncu_1 = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "NCU", "NCU_1").unwrap();
    let ncu_2 = get_or_create_device(&conn, "PLANTA_A", "NCU_2", "NCU", "NCU_2").unwrap();
    conn.execute(
        "INSERT INTO datos_ncu \
         (dispositivo_id, timestamp, mqtt_online, gw1_online, gw2_online, ups_power_ok, ups_battery_low, stop_button, bluetooth_enabled) \
         VALUES (?, ?, 1, 0, 1, 1, 0, 0, 1)",
        params![ncu_2, 1767225601_i64],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO datos_ncu \
         (dispositivo_id, timestamp, mqtt_online, gw1_online, gw2_online, ups_power_ok, ups_battery_low, stop_button, bluetooth_enabled) \
         VALUES (?, ?, 0, 1, 0, 1, 1, 0, 0)",
        params![ncu_1, 1767225600_i64],
    )
    .unwrap();

    assert_eq!(export_all_types(&db_path, &output).unwrap(), 1);

    let target = output
        .join("ncu_telemetry")
        .join("PLANTA_A")
        .join("2026")
        .join("01")
        .join("01")
        .join("data.parquet");
    assert!(target.is_file());

    let file = fs::File::open(&target).unwrap();
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    let batches: Vec<_> = reader.collect::<Result<_, _>>().unwrap();
    assert_eq!(
        batches.iter().map(|batch| batch.num_rows()).sum::<usize>(),
        2
    );

    let schema = batches[0].schema();
    let names: Vec<_> = schema
        .fields()
        .iter()
        .map(|field| field.name().as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "time",
            "plant_id",
            "ncu_id",
            "mqtt_online",
            "gw1_online",
            "gw2_online",
            "ups_power_ok",
            "ups_battery_low",
            "stop_button",
            "bluetooth_enabled"
        ]
    );
}

#[test]
fn booleano_invalido_ncu_detiene_la_exportacion() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let ncu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "NCU", "NCU_1").unwrap();
    conn.execute(
        "INSERT INTO datos_ncu \
         (dispositivo_id, timestamp, mqtt_online, gw1_online, gw2_online, ups_power_ok, ups_battery_low, stop_button, bluetooth_enabled) \
         VALUES (?, ?, 2, 0, 1, 1, 0, 0, 1)",
        params![ncu, 1767225600_i64],
    )
    .unwrap();

    assert!(matches!(
        export_all_types(&db_path, &output),
        Err(mini_nube_db_to_parquet::DbToParquetError::InvalidBoolean {
            column,
            value: 2,
            ..
        }) if column == "mqtt_online"
    ));
}

#[test]
fn exporta_sensores_ncu_con_nulos() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let ncu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "NCU", "NCU_1").unwrap();
    conn.execute(
        "INSERT INTO datos_ncu_sensor \
         (dispositivo_id, timestamp, main_battery, internal_temp, wind_speed, wind_direction, wind_level, snow_level, irradiance, wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error) \
         VALUES (?, ?, NULL, 21.5, NULL, 180.0, 2, NULL, 900, 1, 0, 1, 0)",
        params![ncu, 1767225600_i64],
    )
    .unwrap();

    assert_eq!(export_ncu_sensor_telemetry(&db_path, &output).unwrap(), 1);

    let target = output
        .join("ncu_sensor_telemetry")
        .join("PLANTA_A")
        .join("2026")
        .join("01")
        .join("01")
        .join("data.parquet");
    assert!(target.is_file());

    let file = fs::File::open(&target).unwrap();
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    let batches: Vec<_> = reader.collect::<Result<_, _>>().unwrap();
    assert_eq!(
        batches.iter().map(|batch| batch.num_rows()).sum::<usize>(),
        1
    );

    let schema = batches[0].schema();
    let names: Vec<_> = schema
        .fields()
        .iter()
        .map(|field| field.name().as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "time",
            "plant_id",
            "ncu_id",
            "main_battery",
            "internal_temp",
            "wind_speed",
            "wind_direction",
            "wind_level",
            "snow_level",
            "irradiance",
            "wind_alarm",
            "gusty_wind_alarm",
            "snow_alarm",
            "snow_sensor_com_error"
        ]
    );
    assert!(!names.contains(&"hsu_id"));
}

#[test]
fn booleano_invalido_sensor_ncu_detiene_la_exportacion() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let ncu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "NCU", "NCU_1").unwrap();
    conn.execute(
        "INSERT INTO datos_ncu_sensor \
         (dispositivo_id, timestamp, main_battery, internal_temp, wind_speed, wind_direction, wind_level, snow_level, irradiance, wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error) \
         VALUES (?, ?, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 2, 0, 0, 0)",
        params![ncu, 1767225600_i64],
    )
    .unwrap();

    assert!(matches!(
        export_ncu_sensor_telemetry(&db_path, &output),
        Err(mini_nube_db_to_parquet::DbToParquetError::InvalidBoolean {
            column,
            value: 2,
            ..
        }) if column == "wind_alarm"
    ));
}

#[test]
fn exporta_hsu_con_hsu_id_y_nulos() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let hsu_1 = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "HSU", "HSU_1").unwrap();
    let hsu_2 = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "HSU", "HSU_2").unwrap();
    conn.execute(
        "INSERT INTO datos_hsu \
         (dispositivo_id, timestamp, main_battery, internal_temp, wind_speed, wind_direction, wind_level, snow_level, irradiance, wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error) \
         VALUES (?, ?, NULL, 20.5, NULL, 90.0, 1, NULL, 800, 1, 0, 0, 1)",
        params![hsu_2, 1767225601_i64],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO datos_hsu \
         (dispositivo_id, timestamp, main_battery, internal_temp, wind_speed, wind_direction, wind_level, snow_level, irradiance, wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error) \
         VALUES (?, ?, 12000, 19.5, 5.0, 45.0, 2, 0.2, 700, 0, 1, 0, 0)",
        params![hsu_1, 1767225600_i64],
    )
    .unwrap();

    assert_eq!(export_hsu_telemetry(&db_path, &output).unwrap(), 1);

    let target = output
        .join("hsu_telemetry")
        .join("PLANTA_A")
        .join("2026")
        .join("01")
        .join("01")
        .join("data.parquet");
    assert!(target.is_file());

    let file = fs::File::open(&target).unwrap();
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    let batches: Vec<_> = reader.collect::<Result<_, _>>().unwrap();
    assert_eq!(
        batches.iter().map(|batch| batch.num_rows()).sum::<usize>(),
        2
    );

    let schema = batches[0].schema();
    let names: Vec<_> = schema
        .fields()
        .iter()
        .map(|field| field.name().as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "time",
            "plant_id",
            "ncu_id",
            "hsu_id",
            "main_battery",
            "internal_temp",
            "wind_speed",
            "wind_direction",
            "wind_level",
            "snow_level",
            "irradiance",
            "wind_alarm",
            "gusty_wind_alarm",
            "snow_alarm",
            "snow_sensor_com_error"
        ]
    );
}

#[test]
fn booleano_invalido_hsu_detiene_la_exportacion() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let hsu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "HSU", "HSU_1").unwrap();
    conn.execute(
        "INSERT INTO datos_hsu \
         (dispositivo_id, timestamp, main_battery, internal_temp, wind_speed, wind_direction, wind_level, snow_level, irradiance, wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error) \
         VALUES (?, ?, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 0, 2, 0, 0)",
        params![hsu, 1767225600_i64],
    )
    .unwrap();

    assert!(matches!(
        export_hsu_telemetry(&db_path, &output),
        Err(mini_nube_db_to_parquet::DbToParquetError::InvalidBoolean {
            column,
            value: 2,
            ..
        }) if column == "gusty_wind_alarm"
    ));
}

#[test]
fn exporta_tcu_con_nulos_y_booleanos() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let tcu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "TCU", "TCU_1").unwrap();
    conn.execute(
        "INSERT INTO datos_tcu \
         (dispositivo_id, timestamp, main_state, backtracking, wind_from_east, active_security_position, angle, target_angle, soc, remaining_capacity, ps_voltage, ps_current, voltage, current, motor_voltage, motor_current, motor_current_peak, motor_state, motor_pwm, daily_motor_power_consumption, pcb_temp, battery_temp, alarms_1, alarms_2, hw_alarms, system_monitor_status, system_monitor_flags, power_section_alarms) \
         VALUES (?, ?, 'AUTO', 1, 0, NULL, 12.5, 13.0, 80, NULL, 400, 100, 48, 10, NULL, 5, 6, 'CW', 25.0, NULL, 30.0, 35.0, NULL, 2, 3, 4, 5, 6)",
        params![tcu, 1767225600_i64],
    )
    .unwrap();

    assert_eq!(export_tcu_telemetry(&db_path, &output).unwrap(), 1);

    let target = output
        .join("tcu_telemetry")
        .join("PLANTA_A")
        .join("2026")
        .join("01")
        .join("01")
        .join("data.parquet");
    assert!(target.is_file());

    let file = fs::File::open(&target).unwrap();
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    let batches: Vec<_> = reader.collect::<Result<_, _>>().unwrap();
    assert_eq!(
        batches.iter().map(|batch| batch.num_rows()).sum::<usize>(),
        1
    );

    let schema = batches[0].schema();
    let names: Vec<_> = schema
        .fields()
        .iter()
        .map(|field| field.name().as_str())
        .collect();
    assert_eq!(names.first(), Some(&"time"));
    assert_eq!(names.get(3), Some(&"tcu_id"));
    assert_eq!(names.len(), 30);
}

#[test]
fn booleano_invalido_tcu_detiene_la_exportacion() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let tcu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "TCU", "TCU_1").unwrap();
    conn.execute(
        "INSERT INTO datos_tcu \
         (dispositivo_id, timestamp, main_state, backtracking, wind_from_east) \
         VALUES (?, ?, 'AUTO', 2, 0)",
        params![tcu, 1767225600_i64],
    )
    .unwrap();

    assert!(matches!(
        export_tcu_telemetry(&db_path, &output),
        Err(mini_nube_db_to_parquet::DbToParquetError::InvalidBoolean {
            column,
            value: 2,
            ..
        }) if column == "backtracking"
    ));
}

#[test]
fn exportacion_completa_genera_los_cinco_tipos() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();

    let ncu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "NCU", "NCU_1").unwrap();
    let hsu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "HSU", "HSU_1").unwrap();
    let tcu = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "TCU", "TCU_1").unwrap();

    conn.execute(
        "INSERT INTO ncu_event_log (dispositivo_id, timestamp, evento) VALUES (?, ?, 'evento')",
        params![ncu, 1767225600_i64],
    )
    .unwrap();
    conn.execute("INSERT INTO datos_ncu (dispositivo_id, timestamp, mqtt_online, gw1_online, gw2_online, ups_power_ok, ups_battery_low, stop_button, bluetooth_enabled) VALUES (?, ?, 1, 1, 0, 1, 0, 0, 1)", params![ncu, 1767225600_i64]).unwrap();
    conn.execute("INSERT INTO datos_ncu_sensor (dispositivo_id, timestamp, wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error) VALUES (?, ?, 0, 0, 0, 0)", params![ncu, 1767225600_i64]).unwrap();
    conn.execute("INSERT INTO datos_hsu (dispositivo_id, timestamp, wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error) VALUES (?, ?, 0, 0, 0, 0)", params![hsu, 1767225600_i64]).unwrap();
    conn.execute("INSERT INTO datos_tcu (dispositivo_id, timestamp, main_state, backtracking, wind_from_east) VALUES (?, ?, 'AUTO', 0, 1)", params![tcu, 1767225600_i64]).unwrap();

    assert_eq!(export_all_types(&db_path, &output).unwrap(), 5);

    for type_name in [
        "ncu_event_log",
        "ncu_telemetry",
        "ncu_sensor_telemetry",
        "hsu_telemetry",
        "tcu_telemetry",
    ] {
        let target = output
            .join(type_name)
            .join("PLANTA_A")
            .join("2026")
            .join("01")
            .join("01")
            .join("data.parquet");
        assert!(target.is_file(), "falta {type_name}");
    }
}

#[test]
fn backup_existente_detiene_sin_sobrescribir() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();
    create_event_db(&db_path);

    assert_eq!(export_ncu_event_log(&db_path, &output).unwrap(), 1);
    let target = output
        .join("ncu_event_log")
        .join("PLANTA_A")
        .join("2026")
        .join("01")
        .join("01")
        .join("data.parquet");
    let backup = target.with_extension("parquet.backup");
    fs::write(&backup, b"backup existente").unwrap();

    assert!(matches!(
        export_ncu_event_log(&db_path, &output),
        Err(mini_nube_db_to_parquet::DbToParquetError::BackupExists(path)) if path == backup
    ));
    assert!(target.is_file());
    assert_eq!(fs::read(&backup).unwrap(), b"backup existente");
}

#[test]
fn datos_de_tipo_no_implementado_se_ignoran_sin_escribir_eventos() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("mini.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    let conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    let device_id = get_or_create_device(&conn, "PLANTA_A", "NCU_1", "HSU", "HSU_1").unwrap();
    conn.execute(
        "INSERT INTO datos_hsu \
         (dispositivo_id, timestamp, main_battery, internal_temp, wind_speed, wind_direction, wind_level, snow_level, irradiance, wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error) \
         VALUES (?, ?, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 0, 0, 0, 0)",
        params![device_id, 1767225600_i64],
    )
    .unwrap();

    assert_eq!(export_ncu_event_log(&db_path, &output).unwrap(), 0);
    assert!(fs::read_dir(&output).unwrap().next().is_none());
}

#[test]
fn base_sin_vistas_se_detiene_sin_escribir() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("sin-vistas.db");
    Connection::open(&db_path).unwrap();
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    assert!(matches!(
        export_ncu_event_log(&db_path, &output),
        Err(mini_nube_db_to_parquet::DbToParquetError::MissingView(_))
    ));
    assert!(fs::read_dir(&output).unwrap().next().is_none());
}

#[test]
fn base_inexistente_no_se_crea() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("no-existe.db");
    let output = temp.path().join("output");
    fs::create_dir(&output).unwrap();

    assert!(export_ncu_event_log(&db_path, &output).is_err());
    assert!(!db_path.exists());
}
