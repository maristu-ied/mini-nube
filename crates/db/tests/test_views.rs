use mini_nube_db::{get_or_create_device, initialize};
use rusqlite::{params, Connection};

// MARK: Ejemplos SQL y datos sintéticos

const EXAMPLES: [(&str, &str); 4] = [
    (
        "plantas",
        include_str!("../../../queries/select_plantas.sql"),
    ),
    ("ncus", include_str!("../../../queries/select_ncus.sql")),
    ("tcus", include_str!("../../../queries/select_tcus.sql")),
    ("hsus", include_str!("../../../queries/select_hsus.sql")),
];

fn setup_db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    initialize(&conn).unwrap();
    conn
}

fn query_rows(conn: &Connection, sql: &str) -> Vec<Vec<String>> {
    let mut stmt = conn.prepare(sql).unwrap();
    let column_count = stmt.column_count();
    stmt.query_map([], |row| {
        (0..column_count).map(|column| row.get(column)).collect()
    })
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

fn seed_devices_and_data(conn: &Connection) {
    for (plant, ncu, kind, device) in [
        ("PLANT_A", "NCU_001", "NCU", "NCU_001"),
        ("PLANT_A", "NCU_001", "HSU", "HSU_230"),
        ("PLANT_A", "NCU_001", "HSU", "HSU_231"),
        ("PLANT_A", "NCU_001", "TCU", "TCU_001"),
        ("PLANT_A", "NCU_001", "TCU", "TCU_002"),
        ("PLANT_A", "NCU_002", "HSU", "HSU_230"),
        ("PLANT_A", "NCU_002", "TCU", "TCU_001"),
        ("PLANT_B", "NCU_001", "HSU", "HSU_230"),
        ("PLANT_B", "NCU_001", "TCU", "TCU_001"),
    ] {
        get_or_create_device(conn, plant, ncu, kind, device).unwrap();
    }

    let hsu = get_or_create_device(conn, "PLANT_A", "NCU_001", "HSU", "HSU_230").unwrap();
    let tcu = get_or_create_device(conn, "PLANT_A", "NCU_001", "TCU", "TCU_001").unwrap();
    for timestamp in [1000, 2000] {
        conn.execute(
            "INSERT INTO datos_hsu
                (dispositivo_id, timestamp, wind_alarm, gusty_wind_alarm,
                 snow_alarm, snow_sensor_com_error)
             VALUES (?, ?, 0, 0, 0, 0)",
            params![hsu, timestamp],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO datos_tcu (dispositivo_id, timestamp, backtracking, wind_from_east)
             VALUES (?, ?, 0, 0)",
            params![tcu, timestamp],
        )
        .unwrap();
    }
}

// MARK: Creación, jerarquía y aislamiento

#[test]
fn test_vistas_creadas_y_ejemplos_en_base_vacia() {
    let conn = setup_db();
    assert_eq!(
        query_rows(
            &conn,
            "SELECT name FROM sqlite_master WHERE type = 'view'
             AND name IN ('v_plantas', 'v_ncus', 'v_tcus', 'v_hsus') ORDER BY name"
        ),
        vec![
            vec!["v_hsus"],
            vec!["v_ncus"],
            vec!["v_plantas"],
            vec!["v_tcus"],
        ]
    );
    for (name, sql) in EXAMPLES {
        assert!(query_rows(&conn, sql).is_empty(), "ejemplo {name}");
    }
}

#[test]
fn test_listados_sin_duplicados_y_reinicializacion_sin_modificar_datos() {
    let conn = setup_db();
    seed_devices_and_data(&conn);

    assert_eq!(
        query_rows(&conn, EXAMPLES[0].1),
        vec![vec!["PLANT_A"], vec!["PLANT_B"]]
    );
    assert_eq!(
        query_rows(&conn, EXAMPLES[1].1),
        vec![vec!["PLANT_A", "NCU_001"], vec!["PLANT_A", "NCU_002"],]
    );
    assert_eq!(
        query_rows(&conn, EXAMPLES[2].1),
        vec![
            vec!["PLANT_A", "NCU_001", "TCU_001"],
            vec!["PLANT_A", "NCU_001", "TCU_002"],
        ]
    );
    assert_eq!(
        query_rows(&conn, EXAMPLES[3].1),
        vec![
            vec!["PLANT_A", "NCU_001", "HSU_230"],
            vec!["PLANT_A", "NCU_001", "HSU_231"],
        ]
    );

    // NCUs sin fila propia ni datos propios, y dispositivos con ids repetidos.
    assert_eq!(
        query_rows(&conn, &EXAMPLES[1].1.replace("'PLANT_A'", "'PLANT_B'")),
        vec![vec!["PLANT_B", "NCU_001"]]
    );
    for (plant, ncu) in [("PLANT_A", "NCU_002"), ("PLANT_B", "NCU_001")] {
        for (example, device) in [(EXAMPLES[2].1, "TCU_001"), (EXAMPLES[3].1, "HSU_230")] {
            let sql = example
                .replace("'PLANT_A'", &format!("'{plant}'"))
                .replace("'NCU_001'", &format!("'{ncu}'"));
            assert_eq!(query_rows(&conn, &sql), vec![vec![plant, ncu, device]]);
        }
    }

    let before: Vec<_> = EXAMPLES
        .iter()
        .map(|(_, sql)| query_rows(&conn, sql))
        .collect();
    let changes_before: i64 = conn
        .query_row("SELECT total_changes()", [], |r| r.get(0))
        .unwrap();
    initialize(&conn).unwrap();
    let changes_after: i64 = conn
        .query_row("SELECT total_changes()", [], |r| r.get(0))
        .unwrap();
    assert_eq!(changes_before, changes_after);
    let after: Vec<_> = EXAMPLES
        .iter()
        .map(|(_, sql)| query_rows(&conn, sql))
        .collect();
    assert_eq!(before, after);
    let data_counts: (i64, i64) = conn
        .query_row(
            "SELECT (SELECT COUNT(*) FROM datos_hsu), (SELECT COUNT(*) FROM datos_tcu)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(data_counts, (2, 2));
}

#[test]
fn test_ejemplos_con_planta_o_ncu_inexistente() {
    let conn = setup_db();
    seed_devices_and_data(&conn);

    for (name, sql) in &EXAMPLES[1..] {
        let missing_plant = sql.replace("'PLANT_A'", "'MISSING_PLANT'");
        assert!(
            query_rows(&conn, &missing_plant).is_empty(),
            "ejemplo {name}"
        );
    }
    for (name, sql) in &EXAMPLES[2..] {
        let missing_ncu = sql.replace("'NCU_001'", "'MISSING_NCU'");
        assert!(query_rows(&conn, &missing_ncu).is_empty(), "ejemplo {name}");
    }
}
