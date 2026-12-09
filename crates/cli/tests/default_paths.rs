use std::process::Command;

const DB_PATH: &str = "data/Poggiorsini/Poggiorsini.db";
const FILE_PATH: &str = "data/Poggiorsini/PR6-1075-DIMAURO/2026-09-01/TCU_008_2026-09-01.csv";
const PLANT_FOLDER: &str = "data/Poggiorsini/PR6-1075-DIMAURO";

fn assert_default_paths(binary: &str, args: &[&str], paths: &[&str]) {
    let output = Command::new(binary)
        .args(args)
        .arg("--help")
        .output()
        .expect("no se pudo ejecutar el comando");
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for path in paths {
        assert!(help.contains(&format!("[default: {path}]")), "{help}");
    }
    assert!(!help.contains("../data/"), "{help}");
}

#[test]
fn plant_id_es_obligatorio_en_todas_las_cli_de_ingesta() {
    for (binary, args) in [
        (env!("CARGO_BIN_EXE_main_ingest_file"), &[][..]),
        (env!("CARGO_BIN_EXE_main_ingest_folder"), &[][..]),
        (env!("CARGO_BIN_EXE_mini-nube"), &["ingest-file"][..]),
        (env!("CARGO_BIN_EXE_mini-nube"), &["ingest-folder"][..]),
    ] {
        let output = Command::new(binary).args(args).output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--plant-id"));
    }
}

#[test]
fn ejecutables_individuales_usan_data_en_la_raiz() {
    assert_default_paths(
        env!("CARGO_BIN_EXE_main_ingest_file"),
        &[],
        &[DB_PATH, FILE_PATH],
    );
    assert_default_paths(
        env!("CARGO_BIN_EXE_main_ingest_folder"),
        &[],
        &[DB_PATH, PLANT_FOLDER],
    );
    assert_default_paths(env!("CARGO_BIN_EXE_main_resume_db"), &[], &[DB_PATH]);
}

#[test]
fn main_to_parquet_exige_rutas() {
    let output = Command::new(env!("CARGO_BIN_EXE_main_to_parquet"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--db-path"), "{stderr}");
    assert!(stderr.contains("--output-path"), "{stderr}");
}

#[test]
fn cli_unificado_usa_data_en_la_raiz() {
    let binary = env!("CARGO_BIN_EXE_mini-nube");
    assert_default_paths(binary, &["ingest-file"], &[DB_PATH, FILE_PATH]);
    assert_default_paths(binary, &["ingest-folder"], &[DB_PATH, PLANT_FOLDER]);
    assert_default_paths(binary, &["resume-db"], &[DB_PATH]);
}
