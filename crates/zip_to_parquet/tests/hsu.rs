use std::fs::{self, File};

use arrow::array::{Array, Float64Array, Int64Array, StringArray};
use chrono::{NaiveDate, TimeDelta};
use mini_nube_csv_to_db::ingest_file;
use mini_nube_db::initialize;
use mini_nube_db_to_parquet::{export_all_types, export_hsu_telemetry};
use mini_nube_zip_to_parquet::{ingest_directory, IngestSummary};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::Compression;
use rusqlite::Connection;

#[path = "support/fixtures.rs"]
#[allow(dead_code)]
mod fixtures;
use fixtures::{
    csv, read_parquet, sensor_csv, Fixture, ROW, SENSOR_HEADER, SENSOR_ROW, TCU_HEADER, TCU_ROW,
};

const MIDNIGHT: &str = "2026-07-29 00:00:00";
const TYPES: [&str; 5] = [
    "ncu_telemetry",
    "ncu_event_log",
    "ncu_sensor_telemetry",
    "tcu_telemetry",
    "hsu_telemetry",
];

fn row(timestamp: &str) -> Vec<String> {
    [
        timestamp, "12000", "21.5", "2.5", "180.5", "2", "0.25", "800", "true", "false", "1", "0",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

fn csv_rows(rows: impl IntoIterator<Item = Vec<String>>) -> String {
    let mut content = SENSOR_HEADER.to_owned();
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
            for value in &mut values[1..8] {
                value.clear();
            }
        }
        values
    }))
}

// MARK: Equivalencia y orden textual entre equipos

#[test]
fn hsu_incremental_equivale_a_sqlite_con_varios_equipos_y_grupos() {
    let fixture = Fixture::new();
    let mut large = large_device();
    let mut special = row(MIDNIGHT);
    special[2] = "NaN".into();
    special[3] = "-0.0".into();
    special[4] = "inf".into();
    special[6] = "-inf".into();
    large.push_str(&format!("{}\n", special.join(";")));
    let mut replacement = row(MIDNIGHT);
    replacement[1] = "54321".into();
    let small = csv_rows([row("2026-07-29 23:59:59"), row(MIDNIGHT), replacement]);
    let entries = [
        ("HSU_2_dia.csv", small.as_str()),
        ("HSU_99_dia.csv", SENSOR_HEADER),
        ("HSU_10_otra_fecha.csv", large.as_str()),
        ("HSU_01_dia.csv", SENSOR_HEADER),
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
    let target = fixture.target("hsu_telemetry", "2026-07-29");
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
    assert!(ids[..20_003].iter().all(|id| *id == Some("HSU_10")));
    assert_eq!(&ids[20_003..], &[Some("HSU_2"), Some("HSU_2")]);
    assert!(actual[0].column(5).is_null(0));
    assert!(actual[0].column(4).is_null(1));
    let zero = actual[0]
        .column(6)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap()
        .value(0);
    assert_eq!(zero.to_bits(), 0.0_f64.to_bits());
    let last = actual
        .last()
        .unwrap()
        .column(4)
        .as_any()
        .downcast_ref::<Int64Array>()
        .unwrap();
    assert_eq!(last.value(last.len() - 2), 54321);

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
    assert_eq!(export_hsu_telemetry(&db_path, &reference).unwrap(), 1);
    let expected = reference.join("hsu_telemetry/PLANTA/2026/07/29/data.parquet");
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

// MARK: Sustitución del conjunto y separación de sensores NCU

#[test]
fn conserva_tipos_vacios_y_sustituye_solo_hsu_sin_mezclar_sensores_ncu() {
    let fixture = Fixture::new();
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("HSU_001_dia.csv", SENSOR_HEADER),
            ("HSU_002_dia.csv", SENSOR_HEADER),
        ],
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
    let second = sensor_csv(SENSOR_ROW);
    let ncu_sensor = sensor_csv(&SENSOR_ROW.replace("12000", "22222"));
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("HSU_001_dia.csv", &first),
            ("HSU_002_dia.csv", &second),
            ("NCU_SENSORS_dia.csv", &ncu_sensor),
        ],
    );
    assert_eq!(fixture.run().unwrap().rows, 4);
    let ncu_target = fixture.target("ncu_sensor_telemetry", "2026-07-29");
    let ncu_before = fs::read(&ncu_target).unwrap();
    let ncu_batches = read_parquet(&ncu_target);
    assert_eq!(
        ncu_batches[0]
            .column(3)
            .as_any()
            .downcast_ref::<Int64Array>()
            .unwrap()
            .value(0),
        22222
    );
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("HSU_001_dia.csv", SENSOR_HEADER),
            ("HSU_003_dia.csv", &second),
            ("HSU_004_dia.csv", SENSOR_HEADER),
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
    assert_eq!(fs::read(&ncu_target).unwrap(), ncu_before);
    let target = fixture.target("hsu_telemetry", "2026-07-29");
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
        "HSU_003"
    );
    assert_eq!(
        actual[0]
            .column(4)
            .as_any()
            .downcast_ref::<Int64Array>()
            .unwrap()
            .value(0),
        12000
    );
    let before = fs::read(&target).unwrap();
    fixture.zip("2026-07-29.zip", &[("HSU_001_dia.csv", SENSOR_HEADER)]);
    assert_eq!(fixture.run().unwrap().parquet_files, 0);
    assert_eq!(fs::read(&target).unwrap(), before);
    assert_eq!(fs::read_dir(target.parent().unwrap()).unwrap().count(), 1);
}

// MARK: Errores posteriores a la escritura de otros equipos

#[test]
fn fallo_en_otro_hsu_conserva_el_anterior_limpia_y_detiene_los_siguientes() {
    let large = large_device();
    let mut invalid_boolean = row(MIDNIGHT);
    invalid_boolean[8] = "quizas".into();
    let mut invalid_number = row(MIDNIGHT);
    invalid_number[1] = "no es entero".into();
    for content in [
        csv_rows([row("2026-07-28 23:59:59")]),
        csv_rows([row("2026-07-30 00:00:00")]),
        csv_rows([invalid_boolean]),
        csv_rows([invalid_number]),
        SENSOR_HEADER.replace("irradiance;", ""),
    ] {
        for existing in [false, true] {
            let fixture = Fixture::new();
            if existing {
                fixture.zip(
                    "2026-07-29.zip",
                    &[("HSU_001_dia.csv", &sensor_csv(SENSOR_ROW))],
                );
                fixture.run().unwrap();
            }
            let target = fixture.target("hsu_telemetry", "2026-07-29");
            let before = fs::read(&target).ok();
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            let unrelated = target.parent().unwrap().join(".data.parquet-ajeno.tmp");
            fs::write(&unrelated, b"ajeno").unwrap();
            // El primer HSU fuerza un grupo completo antes de leer el segundo.
            fixture.zip(
                "2026-07-29.zip",
                &[
                    ("HSU_002_dia.csv", &content),
                    ("HSU_001_dia.csv", &large),
                    ("NCU_dia.csv", &csv(ROW)),
                ],
            );
            fixture.zip(
                "2026-07-30.zip",
                &[(
                    "HSU_001_dia.csv",
                    &sensor_csv(&SENSOR_ROW.replace("07-29", "07-30")),
                )],
            );
            let error = fixture.run().unwrap_err().to_string();
            assert!(error.contains("HSU_002_dia.csv"), "{error}");
            assert_eq!(fs::read(&target).ok(), before);
            assert!(fixture.target("ncu_telemetry", "2026-07-29").is_file());
            assert!(!fixture.target("hsu_telemetry", "2026-07-30").exists());
            assert_eq!(fs::read(unrelated).unwrap(), b"ajeno");
            assert_eq!(
                fs::read_dir(target.parent().unwrap()).unwrap().count(),
                if existing { 2 } else { 1 }
            );
        }
    }
}

#[test]
fn hsu_completa_los_cinco_tipos_y_sus_errores_no_revierten_los_anteriores() {
    let fixture = Fixture::new();
    let sensor = sensor_csv(SENSOR_ROW);
    let tcu = format!("{TCU_HEADER}{TCU_ROW}");
    let events = "2026-07-29 00:00:00;evento\n";
    let state = csv(ROW);
    let entries = [
        ("HSU_001_dia.csv", sensor.as_str()),
        ("TCU_001_dia.csv", tcu.as_str()),
        ("NCU_SENSORS_dia.csv", sensor.as_str()),
        ("NCU_EVENT_LOG_dia.csv", events),
        ("NCU_dia.csv", state.as_str()),
    ];
    fixture.zip("2026-07-29.zip", &entries);
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 5,
            rows: 5
        }
    );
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
    assert_eq!(export_all_types(&db_path, &reference).unwrap(), 5);
    for kind in TYPES {
        let expected = reference.join(kind).join("PLANTA/2026/07/29/data.parquet");
        assert_eq!(
            read_parquet(&fixture.target(kind, "2026-07-29")),
            read_parquet(&expected)
        );
    }
    let before = TYPES.map(|kind| fs::read(fixture.target(kind, "2026-07-29")).unwrap());
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("HSU_001_dia.csv", "cabecera incorrecta\n"),
            ("TCU_001_dia.csv", &tcu.replace("AUTO", "MANUAL")),
            ("NCU_SENSORS_dia.csv", &sensor.replace("12000", "22222")),
            ("NCU_EVENT_LOG_dia.csv", "2026-07-29 00:00:00;actualizado\n"),
            ("NCU_dia.csv", &state.replace(";true;", ";false;")),
        ],
    );
    fixture.zip(
        "2026-07-30.zip",
        &[("HSU_001_dia.csv", &sensor.replace("07-29", "07-30"))],
    );
    assert!(fixture
        .run()
        .unwrap_err()
        .to_string()
        .contains("HSU_001_dia.csv"));
    for (index, kind) in TYPES.into_iter().enumerate() {
        let target = fixture.target(kind, "2026-07-29");
        let after = fs::read(&target).unwrap();
        if index < 4 {
            assert_ne!(after, before[index]);
        } else {
            assert_eq!(after, before[index]);
        }
        assert_eq!(fs::read_dir(target.parent().unwrap()).unwrap().count(), 1);
        assert!(!fixture.target(kind, "2026-07-30").exists());
    }
}

#[test]
fn hsu_separa_identidades_y_no_usa_una_particion_por_equipo() {
    let fixture = Fixture::new();
    let content = sensor_csv(SENSOR_ROW);
    fixture.zip(
        "2026-07-29.zip",
        &[("HSU_001_dia.csv", &content), ("HSU_002_dia.csv", &content)],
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
            .join("hsu_telemetry")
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
fn hsu_rechaza_destinos_enlazados_sin_modificar_su_contenido() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    fixture.zip(
        "2026-07-29.zip",
        &[("HSU_001_dia.csv", &sensor_csv(SENSOR_ROW))],
    );
    let outside = fixture.temp.path().join("outside");
    fs::write(&outside, b"protegido").unwrap();
    let target = fixture.target("hsu_telemetry", "2026-07-29");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    symlink(&outside, &target).unwrap();
    assert!(fixture.run().is_err());
    assert_eq!(fs::read(outside).unwrap(), b"protegido");
    assert!(target.symlink_metadata().unwrap().file_type().is_symlink());
    assert_eq!(fs::read_dir(target.parent().unwrap()).unwrap().count(), 1);
}
