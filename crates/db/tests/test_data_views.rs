use mini_nube_db::{get_or_create_device, initialize};
use rusqlite::{params, types::Value, Connection};

// MARK: Verificación compartida de vistas contextualizadas

const START: i64 = 1767225600;
const END: i64 = 1767312000;

struct ViewCase {
    table: &'static str,
    view: &'static str,
    kind: &'static str,
    device_column: Option<&'static str>,
    device_ids: [&'static str; 2],
    example: &'static str,
    insert_sql: &'static str,
}

fn query_values(conn: &Connection, sql: &str) -> Vec<Vec<Value>> {
    let mut stmt = conn.prepare(sql).unwrap();
    let count = stmt.column_count();
    stmt.query_map([], |row| (0..count).map(|column| row.get(column)).collect())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn verify_view(case: &ViewCase) {
    let conn = Connection::open_in_memory().unwrap();
    initialize(&conn).unwrap();
    assert!(query_values(&conn, case.example).is_empty());

    let mut contexts = vec![
        ("PLANT_A", "NCU_001", case.device_ids[0]),
        ("PLANT_A", "NCU_002", case.device_ids[0]),
        ("PLANT_B", "NCU_001", case.device_ids[0]),
    ];
    if case.device_column.is_some() {
        contexts.push(("PLANT_A", "NCU_001", case.device_ids[1]));
    }
    for (plant, ncu, device) in contexts {
        let device_id = get_or_create_device(
            &conn,
            plant,
            ncu,
            case.kind,
            if case.device_column.is_some() {
                device
            } else {
                ncu
            },
        )
        .unwrap();
        // Inserción desordenada para comprobar ORDER BY y ambos límites temporales.
        for timestamp in [END, START + 1, START] {
            conn.execute(case.insert_sql, params![device_id, timestamp])
                .unwrap();
        }
    }

    let source_sql = format!("SELECT * FROM {} ORDER BY id", case.table);
    let view_sql = format!("SELECT * FROM {} ORDER BY id", case.view);
    let source = query_values(&conn, &source_sql);
    let mut expected = Vec::new();
    for row in &source {
        let mut context: Vec<Value> = conn
            .query_row(
                "SELECT plant_id, ncu_id, device_id FROM dispositivos WHERE id = ?",
                params![row[1]],
                |r| (0..3).map(|column| r.get(column)).collect(),
            )
            .unwrap();
        if case.device_column.is_none() {
            context.pop();
        }
        context.extend(row.iter().cloned());
        context.extend([
            Value::Integer(2026),
            Value::Integer(1),
            Value::Integer(if row[2] == Value::Integer(END) { 2 } else { 1 }),
        ]);
        expected.push(context);
    }
    assert_eq!(query_values(&conn, &view_sql), expected);

    // Todas las columnas originales deben existir, en el mismo orden y con sus valores.
    let mut expected_columns = vec!["plant_id".to_owned(), "ncu_id".to_owned()];
    if let Some(column) = case.device_column {
        expected_columns.push(column.to_owned());
    }
    let source_stmt = conn.prepare(&source_sql).unwrap();
    expected_columns.extend(
        source_stmt
            .column_names()
            .iter()
            .map(|name| (*name).to_owned()),
    );
    expected_columns.extend(["year", "month", "day"].map(str::to_owned));
    let view_stmt = conn.prepare(&view_sql).unwrap();
    assert_eq!(view_stmt.column_names(), expected_columns);

    let context_count = if case.device_column.is_some() { 3 } else { 2 };
    let rows = query_values(&conn, case.example);
    assert_eq!(rows.len(), if case.device_column.is_some() { 6 } else { 3 });
    for row in &rows {
        assert_eq!(row[0], Value::Text("PLANT_A".into()));
        assert_eq!(row[1], Value::Text("NCU_001".into()));
    }
    assert!(rows.windows(2).all(|pair| {
        match (&pair[0][context_count + 2], &pair[1][context_count + 2]) {
            (Value::Integer(a), Value::Integer(b)) => a <= b,
            _ => false,
        }
    }));

    for (plant, ncu) in [("PLANT_A", "NCU_002"), ("PLANT_B", "NCU_001")] {
        let sql = case
            .example
            .replace("'PLANT_A'", &format!("'{plant}'"))
            .replace("'NCU_001'", &format!("'{ncu}'"));
        let isolated = query_values(&conn, &sql);
        assert_eq!(isolated.len(), 3);
        for row in isolated {
            assert_eq!(row[0], Value::Text(plant.into()));
            assert_eq!(row[1], Value::Text(ncu.into()));
        }
    }
    for sql in [
        case.example.replace("'PLANT_A'", "'MISSING_PLANT'"),
        case.example.replace("'NCU_001'", "'MISSING_NCU'"),
    ] {
        assert!(query_values(&conn, &sql).is_empty());
    }

    let filtered = query_values(&conn, &case.example.replace("  -- AND", "  AND"));
    assert_eq!(filtered.len(), 2);
    assert_eq!(filtered[0][context_count + 2], Value::Integer(START));
    assert_eq!(filtered[1][context_count + 2], Value::Integer(START + 1));
    if case.device_column.is_some() {
        for row in filtered {
            assert_eq!(row[2], Value::Text(case.device_ids[0].into()));
        }
    }

    let list_sql = "SELECT * FROM v_ncus ORDER BY plant_id, ncu_id";
    let lists_before = query_values(&conn, list_sql);
    initialize(&conn).unwrap();
    assert_eq!(query_values(&conn, &source_sql), source);
    assert_eq!(query_values(&conn, &view_sql), expected);
    assert_eq!(query_values(&conn, case.example), rows);
    assert_eq!(query_values(&conn, list_sql), lists_before);
    verify_calendar_fields(&conn, case);
}

fn verify_calendar_fields(conn: &Connection, case: &ViewCase) {
    let device =
        get_or_create_device(conn, "PLANT_A", "NCU_001", case.kind, case.device_ids[0]).unwrap();
    let sql = format!(
        "SELECT timestamp, year, month, day FROM {} WHERE dispositivo_id = ? AND timestamp = ?",
        case.view
    );
    for (timestamp, year, month, day) in [
        (-1, 1969, 12, 31),
        (0, 1970, 1, 1),
        (1709164800, 2024, 2, 29),
        (1767225599, 2025, 12, 31),
    ] {
        conn.execute(case.insert_sql, params![device, timestamp])
            .unwrap();
        let actual: (i64, i64, i64, i64) = conn
            .query_row(&sql, params![device, timestamp], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap();
        assert_eq!(actual, (timestamp, year, month, day), "vista {}", case.view);
    }
}

// MARK: Datos HSU

#[test]
fn test_datos_hsu_contexto_columnas_filtros_y_reinicializacion() {
    verify_view(&ViewCase {
        table: "datos_hsu",
        view: "v_datos_hsu",
        kind: "HSU",
        device_column: Some("hsu_id"),
        device_ids: ["HSU_230", "HSU_231"],
        example: include_str!("../../../queries/select_datos_hsu.sql"),
        insert_sql: "INSERT INTO datos_hsu
            (dispositivo_id, timestamp, main_battery, internal_temp,
             wind_speed, wind_direction, wind_level, snow_level, irradiance,
             wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error)
            VALUES (?, ?, NULL, 21.5, 3.5, 90.0, 2, 0.5, 800, 1, 0, 1, 0)",
    });
}

// MARK: Telemetría TCU

#[test]
fn test_datos_tcu_contexto_columnas_filtros_y_reinicializacion() {
    verify_view(&ViewCase {
        table: "datos_tcu",
        view: "v_datos_tcu",
        kind: "TCU",
        device_column: Some("tcu_id"),
        device_ids: ["TCU_001", "TCU_002"],
        example: include_str!("../../../queries/select_datos_tcu.sql"),
        insert_sql: "INSERT INTO datos_tcu
            (dispositivo_id, timestamp, main_state, backtracking, wind_from_east,
             active_security_position, angle, target_angle, soc, remaining_capacity,
             ps_voltage, ps_current, voltage, current, motor_voltage, motor_current,
             motor_current_peak, motor_state, motor_pwm, daily_motor_power_consumption,
             pcb_temp, battery_temp, alarms_1, alarms_2, hw_alarms,
             system_monitor_status, system_monitor_flags, power_section_alarms)
            VALUES (?, ?, 'AUTO', 1, 0, NULL, 12.5, 13.5, 80, 1000,
                    24000, 100, 12000, 200, 23000, 300, 400, 'CW', 50.5, 20,
                    25.5, 23.5, 1, 2, 4, 8, 16, 32)",
    });
}

// MARK: Estado, sensores y eventos NCU

#[test]
fn test_datos_ncu_contexto_columnas_filtros_y_reinicializacion() {
    verify_view(&ViewCase {
        table: "datos_ncu",
        view: "v_datos_ncu",
        kind: "NCU",
        device_column: None,
        device_ids: ["NCU_001", "NCU_002"],
        example: include_str!("../../../queries/select_datos_ncu.sql"),
        insert_sql: "INSERT INTO datos_ncu
            (dispositivo_id, timestamp, mqtt_online, gw1_online, gw2_online,
             ups_power_ok, ups_battery_low, stop_button, bluetooth_enabled)
            VALUES (?, ?, 1, 0, 1, 1, 0, 0, 1)",
    });
}

#[test]
fn test_datos_ncu_sensor_contexto_columnas_filtros_y_reinicializacion() {
    verify_view(&ViewCase {
        table: "datos_ncu_sensor",
        view: "v_datos_ncu_sensor",
        kind: "NCU",
        device_column: None,
        device_ids: ["NCU_001", "NCU_002"],
        example: include_str!("../../../queries/select_datos_ncu_sensor.sql"),
        insert_sql: "INSERT INTO datos_ncu_sensor
            (dispositivo_id, timestamp, main_battery, internal_temp,
             wind_speed, wind_direction, wind_level, snow_level, irradiance,
             wind_alarm, gusty_wind_alarm, snow_alarm, snow_sensor_com_error)
            VALUES (?, ?, NULL, 22.5, 4.5, 180.0, 3, 0.0, 900, 0, 1, 0, 1)",
    });
}

#[test]
fn test_ncu_event_log_contexto_columnas_filtros_y_reinicializacion() {
    verify_view(&ViewCase {
        table: "ncu_event_log",
        view: "v_ncu_event_log",
        kind: "NCU",
        device_column: None,
        device_ids: ["NCU_001", "NCU_002"],
        example: include_str!("../../../queries/select_ncu_event_log.sql"),
        insert_sql: "INSERT INTO ncu_event_log (dispositivo_id, timestamp, evento)
            VALUES (?, ?, 'Arranque; conexión establecida')",
    });
}

#[test]
fn test_eventos_distintos_con_mismo_timestamp_se_conservan() {
    let conn = Connection::open_in_memory().unwrap();
    initialize(&conn).unwrap();
    for (plant, ncu, timestamp, event) in [
        (
            "PLANT_A",
            "NCU_001",
            START,
            "Arranque; conexión establecida",
        ),
        ("PLANT_A", "NCU_001", START, "Parada"),
        ("PLANT_A", "NCU_001", END, "Fuera del rango"),
        ("PLANT_B", "NCU_001", START, "Otra planta"),
        ("PLANT_A", "NCU_002", START, "Otra NCU"),
    ] {
        let device = get_or_create_device(&conn, plant, ncu, "NCU", ncu).unwrap();
        conn.execute(
            "INSERT INTO ncu_event_log (dispositivo_id, timestamp, evento) VALUES (?, ?, ?)",
            params![device, timestamp, event],
        )
        .unwrap();
    }
    let example = include_str!("../../../queries/select_ncu_event_log.sql");
    assert_eq!(query_values(&conn, example).len(), 3);
    let filtered_sql = example.replace("  -- AND", "  AND");
    let rows = query_values(&conn, &filtered_sql);
    assert_eq!(rows.len(), 2);
    for row in &rows {
        assert_eq!(row[0], Value::Text("PLANT_A".into()));
        assert_eq!(row[1], Value::Text("NCU_001".into()));
        assert_eq!(row[4], Value::Integer(START));
    }
    let mut events: Vec<_> = rows
        .iter()
        .map(|row| match &row[5] {
            Value::Text(event) => event.as_str(),
            _ => panic!("el evento debe conservarse como texto"),
        })
        .collect();
    events.sort_unstable();
    assert_eq!(events, vec!["Arranque; conexión establecida", "Parada"]);
    initialize(&conn).unwrap();
    assert_eq!(query_values(&conn, &filtered_sql), rows);
}
