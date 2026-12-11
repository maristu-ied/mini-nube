use std::fs::{self, File};

use arrow::array::{Array, Float64Array, StringArray};
use chrono::{NaiveDate, TimeDelta};
use mini_nube_csv_to_db::ingest_file;
use mini_nube_db::initialize;
use mini_nube_db_to_parquet::export_tcu_telemetry;
use mini_nube_zip_to_parquet::{ingest_directory, IngestSummary};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::Compression;
use rusqlite::Connection;

#[path = "support/fixtures.rs"]
#[allow(dead_code)]
mod fixtures;
use fixtures::{csv, read_parquet, Fixture, ROW};

const HEADER: &str = "datetime;main_state;backtracking;wind_from_east;active_security_position;angle;target_angle;soc;remaining_capacity;ps_voltage;ps_current;voltage;current;motor_voltage;motor_current;motor_current_peak;motor_state;motor_pwm;daily_motor_power_consumption;pcb_temp;battery_temp;alarms_1;alarms_2;hw_alarms;system_monitor_status;system_monitor_flags;power_section_alarms\n";
const MIDNIGHT: &str = "2026-07-29 00:00:00";

fn row(timestamp: &str) -> Vec<String> {
    [
        timestamp,
        " AUTO ",
        "verdadero",
        "falso",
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
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

fn csv_rows(rows: impl IntoIterator<Item = Vec<String>>) -> String {
    let mut content = HEADER.to_owned();
    for row in rows {
        content.push_str(&row.join(";"));
        content.push('\n');
    }
    content
}

fn large_device() -> String {
    let start = NaiveDate::from_ymd_opt(2026, 7, 29)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    csv_rows((0..20_003).rev().map(|seconds| {
        let mut values = row(&(start + TimeDelta::seconds(seconds)).to_string());
        if seconds % 3 == 1 {
            for (index, value) in values.iter_mut().enumerate() {
                if ![0, 2, 3].contains(&index) {
                    value.clear();
                }
            }
        }
        values
    }))
}

// MARK: Equivalencia y orden textual entre equipos

#[test]
fn tcu_incremental_equivale_a_sqlite_con_varios_equipos_y_grupos() {
    let fixture = Fixture::new();
    let mut large = large_device();
    let mut special = row(MIDNIGHT);
    special[5] = "NaN".into();
    special[6] = "-0.0".into();
    special[17] = "inf".into();
    special[19] = "-inf".into();
    special[20] = "NaN".into();
    large.push_str(&format!("{}\n", special.join(";")));
    let mut replacement = row(MIDNIGHT);
    replacement[5] = "123.5".into();
    let small = csv_rows([row("2026-07-29 23:59:59"), row(MIDNIGHT), replacement]);
    // El orden textual es TCU_10 antes de TCU_2, sin depender del ZIP.
    let entries = [
        ("TCU_2_dia.csv", small.as_str()),
        ("TCU_99_dia.csv", HEADER),
        ("TCU_10_otra_fecha.csv", large.as_str()),
        ("TCU_01_dia.csv", HEADER),
    ];
    fixture.zip("2026-07-29.zip", &entries);
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 1,
            rows: 20_005
        }
    );
    let target = fixture.target("tcu_telemetry", "2026-07-29");
    let actual = read_parquet(&target);
    let ids = actual
        .iter()
        .flat_map(|batch| {
            batch
                .column(3)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap()
                .iter()
        })
        .collect::<Vec<_>>();
    assert!(ids[..20_003].iter().all(|id| *id == Some("TCU_10")));
    assert_eq!(&ids[20_003..], &[Some("TCU_2"), Some("TCU_2")]);
    assert!(actual[0].column(8).is_null(0));
    assert!(actual[0].column(4).is_null(1));
    let zero = actual[0]
        .column(9)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap()
        .value(0);
    assert_eq!(zero.to_bits(), 0.0_f64.to_bits());
    let last = actual
        .last()
        .unwrap()
        .column(8)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert_eq!(last.value(last.len() - 2), 123.5);

    let db_path = fixture.temp.path().join("reference.db");
    let mut conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    for (name, content) in entries {
        let path = fixture.temp.path().join(name);
        fs::write(&path, content).unwrap();
        ingest_file(&mut conn, &path, "PLANTA", "NCU_1").unwrap();
    }
    let reference = fixture.temp.path().join("reference");
    fs::create_dir(&reference).unwrap();
    assert_eq!(export_tcu_telemetry(&db_path, &reference).unwrap(), 1);
    let expected = reference.join("tcu_telemetry/PLANTA/2026/07/29/data.parquet");
    assert_eq!(actual, read_parquet(&expected));
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(target).unwrap()).unwrap();
    assert_eq!(builder.metadata().num_row_groups(), 2);
    for group in builder.metadata().row_groups() {
        assert!((1..=20_000).contains(&group.num_rows()));
        for column in group.columns() {
            assert!(matches!(column.compression(), Compression::ZSTD(_)));
        }
    }
}

// MARK: Sustitución del conjunto y equipos vacíos

#[test]
fn conserva_tipos_vacios_y_sustituye_todo_el_conjunto_sin_recuperar_equipos() {
    let fixture = Fixture::new();
    fixture.zip(
        "2026-07-29.zip",
        &[("TCU_001_dia.csv", HEADER), ("TCU_002_dia.csv", HEADER)],
    );
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 0,
            rows: 0
        }
    );
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
    let first = csv_rows([row(MIDNIGHT), row("2026-07-29 00:01:00")]);
    let second = csv_rows([row(MIDNIGHT)]);
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("TCU_001_dia.csv", &first),
            ("TCU_002_dia.csv", &second),
            ("NCU_dia.csv", &csv(ROW)),
        ],
    );
    assert_eq!(fixture.run().unwrap().rows, 4);
    let state = fixture.target("ncu_telemetry", "2026-07-29");
    let state_before = fs::read(&state).unwrap();
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("TCU_001_dia.csv", HEADER),
            ("TCU_003_dia.csv", &second),
            ("TCU_004_dia.csv", HEADER),
        ],
    );
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 1,
            rows: 1
        }
    );
    assert_eq!(fs::read(state).unwrap(), state_before);
    let target = fixture.target("tcu_telemetry", "2026-07-29");
    let actual = read_parquet(&target);
    assert_eq!(actual.len(), 1);
    assert_eq!(actual[0].num_rows(), 1);
    assert_eq!(
        actual[0]
            .column(3)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap()
            .value(0),
        "TCU_003"
    );
    let before = fs::read(&target).unwrap();
    fixture.zip("2026-07-29.zip", &[("TCU_001_dia.csv", HEADER)]);
    assert_eq!(fixture.run().unwrap().parquet_files, 0);
    assert_eq!(fs::read(&target).unwrap(), before);
    assert_eq!(fs::read_dir(target.parent().unwrap()).unwrap().count(), 1);
}

// MARK: Errores posteriores a la escritura de otros equipos

#[test]
fn fallo_en_otro_equipo_conserva_el_anterior_limpia_y_detiene_los_siguientes() {
    let large = large_device();
    let mut invalid_boolean = row(MIDNIGHT);
    invalid_boolean[2] = "quizas".into();
    let mut invalid_number = row(MIDNIGHT);
    invalid_number[7] = "no es entero".into();
    for content in [
        csv_rows([row("2026-07-28 23:59:59")]),
        csv_rows([row("2026-07-30 00:00:00")]),
        csv_rows([invalid_boolean]),
        csv_rows([invalid_number]),
        HEADER.replace("soc;", ""),
    ] {
        for existing in [false, true] {
            let fixture = Fixture::new();
            if existing {
                fixture.zip(
                    "2026-07-29.zip",
                    &[("TCU_001_dia.csv", &csv_rows([row(MIDNIGHT)]))],
                );
                fixture.run().unwrap();
            }
            let target = fixture.target("tcu_telemetry", "2026-07-29");
            let before = fs::read(&target).ok();
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            let unrelated = target.parent().unwrap().join(".data.parquet-ajeno.tmp");
            fs::write(&unrelated, b"ajeno").unwrap();
            // El primer TCU fuerza un grupo completo antes de leer el segundo.
            fixture.zip(
                "2026-07-29.zip",
                &[
                    ("TCU_002_dia.csv", &content),
                    ("TCU_001_dia.csv", &large),
                    ("HSU_001_dia.csv", "cabecera inválida"),
                    ("NCU_dia.csv", &csv(ROW)),
                ],
            );
            fixture.zip(
                "2026-07-30.zip",
                &[("TCU_001_dia.csv", &csv_rows([row("2026-07-30 00:00:00")]))],
            );
            let error = fixture.run().unwrap_err().to_string();
            assert!(error.contains("TCU_002_dia.csv"), "{error}");
            assert_eq!(fs::read(&target).ok(), before);
            assert!(fixture.target("ncu_telemetry", "2026-07-29").is_file());
            assert!(!fixture.target("tcu_telemetry", "2026-07-30").exists());
            assert_eq!(fs::read(unrelated).unwrap(), b"ajeno");
            assert_eq!(
                fs::read_dir(target.parent().unwrap()).unwrap().count(),
                if existing { 2 } else { 1 }
            );
        }
    }
}

#[test]
fn tcu_se_publica_despues_de_los_tres_tipos_ncu_y_antes_de_hsu() {
    let fixture = Fixture::new();
    let sensor_header = "datetime;main_battery;internal_temp;wind_speed;wind_direction;wind_level;snow_level;irradiance;wind_alarm;gusty_wind_alarm;snow_alarm;snow_sensor_com_error\n";
    let sensor = format!(
        "{sensor_header}2026-07-29 00:00:00;12000;21.5;2.5;180.5;2;0.25;800;true;false;1;0\n"
    );
    let valid = csv_rows([row(MIDNIGHT)]);
    let make_zip = |tcu: &str| {
        fixture.zip(
            "2026-07-29.zip",
            &[
                ("HSU_001_dia.csv", "cabecera inválida"),
                ("TCU_001_dia.csv", tcu),
                ("NCU_SENSORS_dia.csv", &sensor),
                ("NCU_EVENT_LOG_dia.csv", "2026-07-29 00:00:00;evento\n"),
                ("NCU_dia.csv", &csv(ROW)),
            ],
        )
    };
    make_zip("cabecera incorrecta\n");
    assert!(fixture
        .run()
        .unwrap_err()
        .to_string()
        .contains("TCU_001_dia.csv"));
    for kind in ["ncu_telemetry", "ncu_event_log", "ncu_sensor_telemetry"] {
        assert!(fixture.target(kind, "2026-07-29").is_file());
    }
    assert!(!fixture.target("tcu_telemetry", "2026-07-29").exists());
    make_zip(&valid);
    assert!(fixture
        .run()
        .unwrap_err()
        .to_string()
        .contains("HSU_001_dia.csv"));
    assert!(fixture.target("tcu_telemetry", "2026-07-29").is_file());
    assert!(!fixture.target("hsu_telemetry", "2026-07-29").exists());
}

#[test]
fn tcu_separa_identidades_y_no_usa_una_particion_por_equipo() {
    let fixture = Fixture::new();
    let content = csv_rows([row(MIDNIGHT)]);
    fixture.zip(
        "2026-07-29.zip",
        &[("TCU_001_dia.csv", &content), ("TCU_002_dia.csv", &content)],
    );
    for (plant, ncu) in [("PLANTA", "NCU_1"), ("PLANTA", "NCU_2"), ("OTRA", "NCU_1")] {
        assert_eq!(
            ingest_directory(&fixture.input, &fixture.output, plant, ncu)
                .unwrap()
                .rows,
            2
        );
        let directory = fixture
            .output
            .join("tcu_telemetry")
            .join(plant)
            .join(ncu)
            .join("2026/07/29");
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        let batches = read_parquet(&directory.join("data.parquet"));
        for (index, expected) in [(1, plant), (2, ncu)] {
            let values = batches[0]
                .column(index)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap();
            assert!(values.iter().all(|value| value == Some(expected)));
        }
    }
}

#[cfg(unix)]
#[test]
fn tcu_rechaza_destinos_enlazados_sin_modificar_su_contenido() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    fixture.zip(
        "2026-07-29.zip",
        &[("TCU_001_dia.csv", &csv_rows([row(MIDNIGHT)]))],
    );
    let outside = fixture.temp.path().join("outside");
    fs::write(&outside, b"protegido").unwrap();
    let target = fixture.target("tcu_telemetry", "2026-07-29");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    symlink(&outside, &target).unwrap();
    assert!(fixture.run().is_err());
    assert_eq!(fs::read(outside).unwrap(), b"protegido");
    assert!(target.symlink_metadata().unwrap().file_type().is_symlink());
    assert_eq!(fs::read_dir(target.parent().unwrap()).unwrap().count(), 1);
}
