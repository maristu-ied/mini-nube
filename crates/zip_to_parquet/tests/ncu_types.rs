use std::fs::{self, File};

use arrow::array::{Array, Float64Array, Int64Array, StringArray};
use chrono::{NaiveDate, TimeDelta};
use mini_nube_csv_to_db::ingest_file;
use mini_nube_db::initialize;
use mini_nube_db_to_parquet::{export_ncu_event_log, export_ncu_sensor_telemetry};
use mini_nube_zip_to_parquet::IngestSummary;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::Compression;
use rusqlite::Connection;

#[path = "support/fixtures.rs"]
#[allow(dead_code)]
mod fixtures;
use fixtures::{csv, read_parquet, Fixture, HEADER, ROW};

const SENSOR_HEADER: &str = "datetime;main_battery;internal_temp;wind_speed;wind_direction;wind_level;snow_level;irradiance;wind_alarm;gusty_wind_alarm;snow_alarm;snow_sensor_com_error\n";
const SENSOR_ROW: &str = "2026-07-29 00:00:00;12000;21.5;2.5;180.5;2;0.25;800;true;false;1;0\n";
const EVENT_ROW: &str = "2026-07-29 00:00:00;inicio;detalle\n";
const TYPES: [&str; 3] = ["ncu_telemetry", "ncu_event_log", "ncu_sensor_telemetry"];

fn sensor_csv(rows: &str) -> String {
    format!("{SENSOR_HEADER}{rows}")
}

fn initial_zip(fixture: &Fixture) {
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("NCU_dia.csv", &csv(ROW)),
            ("NCU_EVENT_LOG_dia.csv", EVENT_ROW),
            ("NCU_SENSORS_dia.csv", &sensor_csv(SENSOR_ROW)),
        ],
    );
}

// MARK: Equivalencia de datos, esquema, orden y propiedades Parquet

fn compare_with_sqlite(fixture: &Fixture, name: &str, content: &str, kind: &str, rows: usize) {
    let source = fixture.temp.path().join(name);
    fs::write(&source, content).unwrap();
    let db_path = fixture.temp.path().join("reference.db");
    let mut conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    ingest_file(&mut conn, &source, "PLANTA", "NCU_1").unwrap();
    let reference = fixture.temp.path().join("reference");
    fs::create_dir(&reference).unwrap();
    let files = if kind == "ncu_event_log" {
        export_ncu_event_log(&db_path, &reference).unwrap()
    } else {
        export_ncu_sensor_telemetry(&db_path, &reference).unwrap()
    };
    assert_eq!(files, 1);
    let expected = reference.join(kind).join("PLANTA/2026/07/29/data.parquet");
    let actual = fixture.target(kind, "2026-07-29");
    assert_eq!(read_parquet(&actual), read_parquet(&expected));
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(actual).unwrap()).unwrap();
    assert_eq!(builder.metadata().file_metadata().num_rows(), rows as i64);
    assert_eq!(builder.metadata().num_row_groups(), rows.div_ceil(20_000));
    for group in builder.metadata().row_groups() {
        assert!((1..=20_000).contains(&group.num_rows()));
        for column in group.columns() {
            assert!(matches!(column.compression(), Compression::ZSTD(_)));
        }
    }
}

#[test]
fn eventos_equivalen_a_sqlite_con_empates_repeticiones_y_varios_bloques() {
    let fixture = Fixture::new();
    let start = NaiveDate::from_ymd_opt(2026, 7, 29)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let mut events = "\n  \n".to_owned();
    for seconds in (1..20_002).rev() {
        let time = start + TimeDelta::seconds(seconds);
        events.push_str(&format!("{time};evento {seconds}\n"));
    }
    events.push_str("2026-07-29 00:00:00;A\n2026-07-29 00:00:00;B\n2026-07-29 00:00:00;A\n");
    events.push_str("2026-07-29 00:00:01;otro;con;separadores  \n2026-07-29 00:00:01;evento 1\n");
    // El evento vacío es texto no nulo; también se admite el final del día UTC.
    events.push_str("2026-07-29 23:59:59;\n");
    fixture.zip(
        "2026-07-29.zip",
        &[("NCU_EVENT_LOG_otra_fecha.csv", &events)],
    );
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 1,
            rows: 20_005
        }
    );
    let actual = read_parquet(&fixture.target("ncu_event_log", "2026-07-29"));
    let values = actual[0]
        .column(3)
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(
        values.iter().take(4).collect::<Vec<_>>(),
        vec![
            Some("B"),
            Some("A"),
            Some("otro;con;separadores"),
            Some("evento 1")
        ]
    );
    compare_with_sqlite(
        &fixture,
        "NCU_EVENT_LOG_referencia.csv",
        &events,
        "ncu_event_log",
        20_005,
    );
}

#[test]
fn sensores_equivalen_a_sqlite_con_opcionales_y_reales_especiales() {
    let fixture = Fixture::new();
    let start = NaiveDate::from_ymd_opt(2026, 7, 29)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let mut sensors = SENSOR_HEADER.to_owned();
    for seconds in (0..20_003).rev() {
        let time = start + TimeDelta::seconds(seconds);
        let fields = if seconds % 2 == 0 {
            [
                time.to_string(),
                "12000".into(),
                "21.5".into(),
                "2.5".into(),
                "180.5".into(),
                "2".into(),
                "0.25".into(),
                "800".into(),
                "true".into(),
                "false".into(),
                "1".into(),
                "0".into(),
            ]
        } else {
            [
                time.to_string(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "false".into(),
                "true".into(),
                "0".into(),
                "1".into(),
            ]
        };
        sensors.push_str(&fields.join(";"));
        sensors.push('\n');
    }
    // La última aparición de medianoche sustituye a la primera.
    sensors.push_str("2026-07-29 00:00:00;54321;NaN;-0.0;inf;2;-inf;800;verdadero;falso;1;0\n");
    fixture.zip(
        "2026-07-29.zip",
        &[("NCU_SENSORS_otra_fecha.csv", &sensors)],
    );
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 1,
            rows: 20_003
        }
    );
    let actual = read_parquet(&fixture.target("ncu_sensor_telemetry", "2026-07-29"));
    let first = &actual[0];
    assert_eq!(
        first
            .column(3)
            .as_any()
            .downcast_ref::<Int64Array>()
            .unwrap()
            .value(0),
        54321
    );
    assert!(first.column(4).is_null(0)); // SQLite persiste NaN como NULL.
    assert!(first.column(3).is_null(1)); // Valor opcional vacío.
    let zero = first
        .column(5)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap()
        .value(0);
    assert_eq!(zero.to_bits(), 0.0_f64.to_bits());
    compare_with_sqlite(
        &fixture,
        "NCU_SENSORS_referencia.csv",
        &sensors,
        "ncu_sensor_telemetry",
        20_003,
    );
}

// MARK: Reimportación, vacíos y tipos ausentes

#[test]
fn tipos_vacios_no_crean_parquet_y_la_reimportacion_sustituye_solo_tipos_con_datos() {
    let fixture = Fixture::new();
    let empty_entries = [
        ("NCU_dia.csv", HEADER),
        ("NCU_EVENT_LOG_dia.csv", " \n\n"),
        ("NCU_SENSORS_dia.csv", SENSOR_HEADER),
    ];
    fixture.zip("2026-07-29.zip", &empty_entries);
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 0,
            rows: 0
        }
    );
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
    initial_zip(&fixture);
    assert_eq!(fixture.run().unwrap().parquet_files, 3);
    let state = fs::read(fixture.target(TYPES[0], "2026-07-29")).unwrap();
    let previous_events = fs::read(fixture.target(TYPES[1], "2026-07-29")).unwrap();
    let previous_sensors = fs::read(fixture.target(TYPES[2], "2026-07-29")).unwrap();
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("NCU_EVENT_LOG_dia.csv", "2026-07-29 00:01:00;nuevo\n"),
            (
                "NCU_SENSORS_dia.csv",
                &sensor_csv(&SENSOR_ROW.replace("00:00:00", "00:01:00")),
            ),
        ],
    );
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 2,
            rows: 2
        }
    );
    assert_eq!(
        fs::read(fixture.target(TYPES[0], "2026-07-29")).unwrap(),
        state
    );
    assert_ne!(
        fs::read(fixture.target(TYPES[1], "2026-07-29")).unwrap(),
        previous_events
    );
    assert_ne!(
        fs::read(fixture.target(TYPES[2], "2026-07-29")).unwrap(),
        previous_sensors
    );
    for kind in &TYPES[1..] {
        let batches = read_parquet(&fixture.target(kind, "2026-07-29"));
        assert_eq!(
            batches.iter().map(|batch| batch.num_rows()).sum::<usize>(),
            1
        );
    }
    let before = TYPES.map(|kind| fs::read(fixture.target(kind, "2026-07-29")).unwrap());
    fixture.zip("2026-07-29.zip", &empty_entries);
    assert_eq!(fixture.run().unwrap().parquet_files, 0);
    for (kind, expected) in TYPES.into_iter().zip(before) {
        assert_eq!(
            fs::read(fixture.target(kind, "2026-07-29")).unwrap(),
            expected
        );
    }
}

// MARK: Validación y publicación parcial protegida

#[test]
fn errores_de_dia_y_formato_en_eventos_y_sensores_conservan_los_parquet() {
    let fixture = Fixture::new();
    initial_zip(&fixture);
    fixture.run().unwrap();
    let invalid = [
        (
            "NCU_EVENT_LOG_dia.csv",
            EVENT_ROW.replace("07-29 00:00:00", "07-28 23:59:59"),
            "fuera del día UTC",
        ),
        (
            "NCU_EVENT_LOG_dia.csv",
            EVENT_ROW.replace("07-29", "07-30"),
            "fuera del día UTC",
        ),
        (
            "NCU_EVENT_LOG_dia.csv",
            "\nno tiene separador\n".into(),
            "CSV",
        ),
        (
            "NCU_SENSORS_dia.csv",
            sensor_csv(&SENSOR_ROW.replace("07-29 00:00:00", "07-28 23:59:59")),
            "fuera del día UTC",
        ),
        (
            "NCU_SENSORS_dia.csv",
            sensor_csv(&SENSOR_ROW.replace("07-29", "07-30")),
            "fuera del día UTC",
        ),
        (
            "NCU_SENSORS_dia.csv",
            sensor_csv(&SENSOR_ROW.replace(";true;", ";quizas;")),
            "booleano",
        ),
        (
            "NCU_SENSORS_dia.csv",
            SENSOR_HEADER.replace("wind_alarm;", ""),
            "wind_alarm",
        ),
        ("NCU_SENSORS_dia.csv", String::new(), "datetime"),
    ];
    let before = TYPES.map(|kind| fs::read(fixture.target(kind, "2026-07-29")).unwrap());
    for (name, content, message) in invalid {
        fixture.zip("2026-07-29.zip", &[(name, &content)]);
        let error = fixture.run().unwrap_err().to_string();
        assert!(error.contains(message) && error.contains(name), "{error}");
        for (kind, expected) in TYPES.into_iter().zip(&before) {
            let target = fixture.target(kind, "2026-07-29");
            assert_eq!(fs::read(&target).unwrap(), *expected);
            assert_eq!(fs::read_dir(target.parent().unwrap()).unwrap().count(), 1);
        }
    }
    fixture.zip(
        "2026-07-29.zip",
        &[(
            "NCU_SENSORS_dia.csv",
            &sensor_csv(&SENSOR_ROW.replace("00:00:00", "23:59:59")),
        )],
    );
    assert_eq!(fixture.run().unwrap().rows, 1);
}

#[test]
fn un_fallo_en_cada_tipo_respeta_el_orden_y_detiene_los_siguientes() {
    for failing_type in [1, 2] {
        let fixture = Fixture::new();
        initial_zip(&fixture);
        fixture.run().unwrap();
        let before = TYPES.map(|kind| fs::read(fixture.target(kind, "2026-07-29")).unwrap());
        let events = if failing_type == 1 {
            "evento malformado\n"
        } else {
            "2026-07-29 00:01:00;actualizado\n"
        };
        let sensors = if failing_type == 2 {
            "cabecera inválida\n".into()
        } else {
            sensor_csv(SENSOR_ROW)
        };
        fixture.zip(
            "2026-07-29.zip",
            &[
                ("NCU_SENSORS_dia.csv", &sensors),
                ("NCU_EVENT_LOG_dia.csv", events),
                ("NCU_dia.csv", &csv(&ROW.replace(";true;", ";false;"))),
            ],
        );
        fixture.zip(
            "2026-07-30.zip",
            &[("NCU_dia.csv", &csv(&ROW.replace("07-29", "07-30")))],
        );
        let error = fixture.run().unwrap_err().to_string();
        let filename = if failing_type == 1 {
            "NCU_EVENT_LOG_dia.csv"
        } else {
            "NCU_SENSORS_dia.csv"
        };
        assert!(error.contains(filename), "{error}");
        for (index, kind) in TYPES.into_iter().enumerate() {
            let target = fixture.target(kind, "2026-07-29");
            let after = fs::read(&target).unwrap();
            if index < failing_type {
                assert_ne!(after, before[index]);
            } else {
                assert_eq!(after, before[index]);
            }
            assert_eq!(fs::read_dir(target.parent().unwrap()).unwrap().count(), 1);
            assert!(!fixture.target(kind, "2026-07-30").exists());
        }
    }
}

#[cfg(unix)]
#[test]
fn eventos_y_sensores_reutilizan_la_proteccion_contra_enlaces() {
    use std::os::unix::fs::symlink;

    for (name, content, kind) in [
        (
            "NCU_EVENT_LOG_dia.csv",
            EVENT_ROW.to_owned(),
            "ncu_event_log",
        ),
        (
            "NCU_SENSORS_dia.csv",
            sensor_csv(SENSOR_ROW),
            "ncu_sensor_telemetry",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.zip("2026-07-29.zip", &[(name, &content)]);
        let outside = fixture.temp.path().join("outside");
        fs::write(&outside, b"protegido").unwrap();
        let target = fixture.target(kind, "2026-07-29");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        symlink(&outside, &target).unwrap();
        assert!(fixture.run().is_err());
        assert_eq!(fs::read(outside).unwrap(), b"protegido");
        assert!(target.symlink_metadata().unwrap().file_type().is_symlink());
    }
}
