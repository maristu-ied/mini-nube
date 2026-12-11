use std::fs::{self, File};

use arrow::array::{BooleanArray, TimestampMillisecondArray};
use chrono::{NaiveDate, TimeDelta};
use mini_nube_csv_to_db::ingest_file;
use mini_nube_db::initialize;
use mini_nube_db_to_parquet::export_ncu_telemetry;
use mini_nube_zip_to_parquet::{ingest_directory, IngestSummary};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::Compression;
use rusqlite::Connection;

#[path = "support/fixtures.rs"]
#[allow(dead_code)]
mod fixtures;
use fixtures::{csv, read_parquet, Fixture, HEADER, ROW, SENSOR_HEADER};

#[test]
fn equivale_a_sqlite_con_duplicados_desorden_y_mas_de_un_grupo() {
    let fixture = Fixture::new();
    let mut content = HEADER.to_owned();
    let start = NaiveDate::from_ymd_opt(2026, 7, 29)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    for seconds in (0..20_003).rev() {
        let time = start + TimeDelta::seconds(seconds);
        content.push_str(&format!("{time};false;1;falso;verdadero;0;TRUE;false\n"));
    }
    content.push_str(ROW); // Reemplaza el estado de medianoche.
                           // La fecha del CSV no determina el día: se validan sus registros.
    fixture.zip("2026-07-29.zip", &[("NCU_otra_fecha.csv", &content)]);
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 1,
            rows: 20_003
        }
    );
    let target = fixture.target("ncu_telemetry", "2026-07-29");
    let actual = read_parquet(&target);
    let first = &actual[0];
    assert_eq!(
        first
            .column(0)
            .as_any()
            .downcast_ref::<TimestampMillisecondArray>()
            .unwrap()
            .value(0),
        start.and_utc().timestamp_millis()
    );
    assert!(first
        .column(3)
        .as_any()
        .downcast_ref::<BooleanArray>()
        .unwrap()
        .value(0));

    let csv_path = fixture.temp.path().join("NCU_referencia.csv");
    fs::write(&csv_path, &content).unwrap();
    let db_path = fixture.temp.path().join("reference.db");
    let mut conn = Connection::open(&db_path).unwrap();
    initialize(&conn).unwrap();
    ingest_file(&mut conn, &csv_path, "PLANTA", "NCU_1").unwrap();
    let reference = fixture.temp.path().join("reference");
    fs::create_dir(&reference).unwrap();
    assert_eq!(export_ncu_telemetry(&db_path, &reference).unwrap(), 1);
    let expected = reference.join("ncu_telemetry/PLANTA/2026/07/29/data.parquet");
    assert_eq!(actual, read_parquet(&expected));
    let reader = ParquetRecordBatchReaderBuilder::try_new(File::open(target).unwrap()).unwrap();
    assert_eq!(reader.metadata().num_row_groups(), 2);
    for group in reader.metadata().row_groups() {
        assert!(group.num_rows() <= 20_000);
        for column in group.columns() {
            assert!(matches!(column.compression(), Compression::ZSTD(_)));
        }
    }
}

#[test]
fn reimportacion_sustituye_sin_mezclar_y_conserva_tipos_ausentes() {
    let fixture = Fixture::new();
    let second = ROW.replace("00:00:00", "00:01:00");
    let third = ROW.replace("00:00:00", "00:02:00");
    fixture.zip(
        "2026-07-29.zip",
        &[("NCU_dia.csv", &csv(&format!("{ROW}{second}")))],
    );
    fixture.run().unwrap();
    let absent = fixture.target("ncu_sensor_telemetry", "2026-07-29");
    fs::create_dir_all(absent.parent().unwrap()).unwrap();
    fs::write(&absent, b"tipo ausente").unwrap();
    fixture.zip(
        "2026-07-29.zip",
        &[("NCU_dia.csv", &csv(&format!("{second}{third}")))],
    );
    assert_eq!(fixture.run().unwrap().rows, 2);
    let rows = read_parquet(&fixture.target("ncu_telemetry", "2026-07-29"));
    let times = rows[0]
        .column(0)
        .as_any()
        .downcast_ref::<TimestampMillisecondArray>()
        .unwrap();
    let expected = mini_nube_csv::parse_timestamp("2026-07-29 00:01:00").unwrap() * 1_000;
    assert_eq!(times.values().as_ref(), &[expected, expected + 60_000]);
    assert_eq!(fs::read(absent).unwrap(), b"tipo ausente");
    let directory = fixture
        .target("ncu_telemetry", "2026-07-29")
        .parent()
        .unwrap()
        .to_path_buf();
    assert_eq!(fs::read_dir(directory).unwrap().count(), 1);
}

#[test]
fn csv_valido_sin_registros_no_crea_ni_sustituye_parquet() {
    let fixture = Fixture::new();
    fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", HEADER)]);
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 1,
            parquet_files: 0,
            rows: 0
        }
    );
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
    fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", &csv(ROW))]);
    fixture.run().unwrap();
    let target = fixture.target("ncu_telemetry", "2026-07-29");
    let before = fs::read(&target).unwrap();
    fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", HEADER)]);
    assert_eq!(fixture.run().unwrap().parquet_files, 0);
    assert_eq!(fs::read(target).unwrap(), before);
}

#[test]
fn seleccion_no_recursiva_ignora_nombres_distintos_e_informa_cero() {
    let fixture = Fixture::new();
    for name in [
        "datos.zip",
        "2026-7-29.zip",
        "2026-07-29-copia.zip",
        "2026-07-29.ZIP",
        "2026-07-29.zip.bak",
    ] {
        fs::write(fixture.input.join(name), b"no es ZIP").unwrap();
    }
    let nested = fixture.input.join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("2026-07-29.zip"), b"no debe abrirse").unwrap();
    fs::create_dir(fixture.input.join("2026-07-30.zip")).unwrap();
    assert_eq!(fixture.run().unwrap(), IngestSummary::default());
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
}

#[test]
fn nombre_con_fecha_imposible_es_error_no_ausencia_de_zips() {
    let fixture = Fixture::new();
    fs::write(fixture.input.join("2026-02-30.zip"), b"no debe abrirse").unwrap();
    let error = fixture.run().unwrap_err().to_string();
    assert!(error.contains("fecha imposible"), "{error}");
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
}

#[test]
fn procesa_por_fecha_y_se_detiene_sin_revertir_resultados_anteriores() {
    let fixture = Fixture::new();
    // Creación intencionadamente fuera de orden.
    fixture.zip(
        "2026-07-31.zip",
        &[("NCU_dia.csv", &csv(&ROW.replace("07-29", "07-31")))],
    );
    fixture.zip("2026-07-30.zip", &[("NCU_dia.csv", &csv("malformado\n"))]);
    fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", &csv(ROW))]);
    let error = fixture.run().unwrap_err().to_string();
    assert!(error.contains("2026-07-30.zip"), "{error}");
    assert!(fixture.target("ncu_telemetry", "2026-07-29").is_file());
    assert!(!fixture.target("ncu_telemetry", "2026-07-30").exists());
    assert!(!fixture.target("ncu_telemetry", "2026-07-31").exists());
}

#[test]
fn errores_de_csv_y_de_dia_conservan_el_destino_previo() {
    let fixture = Fixture::new();
    fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", &csv(ROW))]);
    fixture.run().unwrap();
    let target = fixture.target("ncu_telemetry", "2026-07-29");
    let before = fs::read(&target).unwrap();
    for (content, message) in [
        (
            csv(&ROW.replace("07-29 00:00:00", "07-28 23:59:59")),
            "fuera del día UTC",
        ),
        (csv(&ROW.replace("07-29", "07-30")), "fuera del día UTC"),
        (csv(&ROW.replace(";true;", ";quizas;")), "booleano"),
        (csv(ROW).replace("mqtt_online;", ""), "mqtt_online"),
    ] {
        fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", &content)]);
        let error = fixture.run().unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
        assert!(error.contains("NCU_dia.csv"), "{error}");
        assert_eq!(fs::read(&target).unwrap(), before);
    }
    // El último segundo del día también es válido.
    fixture.zip(
        "2026-07-29.zip",
        &[("NCU_dia.csv", &csv(&ROW.replace("00:00:00", "23:59:59")))],
    );
    assert_eq!(fixture.run().unwrap().rows, 1);
}

#[test]
fn solo_csv_de_la_raiz_y_solo_con_prefijos_reconocidos() {
    let fixture = Fixture::new();
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("nested/NCU_malo.csv", "no leer"),
            ("desconocido.csv", "no leer"),
            ("NCU_notas.txt", "no leer"),
            ("NCU_dia.CSV", &csv(ROW)),
        ],
    );
    assert_eq!(fixture.run().unwrap().rows, 1);
    fixture.zip(
        "2026-07-29.zip",
        &[("nested/NCU_dia.csv", &csv(ROW)), ("notas.txt", "auxiliar")],
    );
    assert!(fixture
        .run()
        .unwrap_err()
        .to_string()
        .contains("no contiene CSV reconocidos"));
}

#[test]
fn hsu_reconocido_con_formato_invalido_ya_no_se_omite() {
    let fixture = Fixture::new();
    fixture.zip(
        "2026-07-29.zip",
        &[("HSU_001_dia.csv", "cabecera inválida")],
    );
    let error = fixture.run().unwrap_err().to_string();
    assert!(
        error.contains("HSU_001_dia.csv") && error.contains("datetime"),
        "{error}"
    );
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
}

#[test]
fn hsu_sin_registros_no_impide_publicar_ncu_ni_procesar_el_siguiente_zip() {
    let fixture = Fixture::new();
    fixture.zip(
        "2026-07-29.zip",
        &[
            ("HSU_001_dia.csv", SENSOR_HEADER),
            ("NCU_dia.csv", &csv(ROW)),
        ],
    );
    fixture.zip(
        "2026-07-30.zip",
        &[("NCU_dia.csv", &csv(&ROW.replace("07-29", "07-30")))],
    );
    let previous = fixture.target("hsu_telemetry", "2026-07-29");
    fs::create_dir_all(previous.parent().unwrap()).unwrap();
    fs::write(&previous, b"tipo sin registros").unwrap();
    assert_eq!(
        fixture.run().unwrap(),
        IngestSummary {
            zip_files: 2,
            parquet_files: 2,
            rows: 2,
        }
    );
    assert!(fixture.target("ncu_telemetry", "2026-07-29").is_file());
    assert!(fixture.target("ncu_telemetry", "2026-07-30").is_file());
    assert_eq!(fs::read(previous).unwrap(), b"tipo sin registros");
}

#[test]
fn rechaza_csv_repetidos_para_el_mismo_tipo_o_equipo() {
    for (a, b) in [
        ("NCU_uno.csv", "NCU_dos.csv"),
        ("TCU_001_uno.csv", "TCU_001_dos.csv"),
        ("HSU_001_uno.csv", "HSU_001_dos.csv"),
    ] {
        let fixture = Fixture::new();
        fixture.zip("2026-07-29.zip", &[(a, &csv(ROW)), (b, &csv(ROW))]);
        assert!(fixture
            .run()
            .unwrap_err()
            .to_string()
            .contains("Más de un CSV"));
    }
}

#[test]
fn separa_plantas_y_ncus_y_rechaza_raices_invalidas() {
    let fixture = Fixture::new();
    fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", &csv(ROW))]);
    for (plant, ncu) in [("PLANTA", "NCU_1"), ("PLANTA", "NCU_2"), ("OTRA", "NCU_1")] {
        ingest_directory(&fixture.input, &fixture.output, plant, ncu).unwrap();
        assert!(fixture
            .output
            .join("ncu_telemetry")
            .join(plant)
            .join(ncu)
            .join("2026/07/29/data.parquet")
            .is_file());
    }
    let missing = fixture.temp.path().join("missing");
    assert!(ingest_directory(&fixture.input, &missing, "P", "N").is_err());
    assert!(!missing.exists());
    let file = fixture.temp.path().join("file");
    fs::write(&file, b"no es directorio").unwrap();
    assert!(ingest_directory(&fixture.input, &file, "P", "N").is_err());
    assert!(ingest_directory(&missing, &fixture.output, "P", "N").is_err());
}

#[test]
fn zip_corrupto_es_error_y_no_publica_resultados() {
    let fixture = Fixture::new();
    fs::write(fixture.input.join("2026-07-29.zip"), b"ZIP corrupto").unwrap();
    assert!(fixture
        .run()
        .unwrap_err()
        .to_string()
        .contains("2026-07-29.zip"));
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
}
