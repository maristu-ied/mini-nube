use std::fs::{self, File};

use mini_nube_zip_to_parquet::ingest_directory;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

#[path = "support/fixtures.rs"]
#[allow(dead_code)]
mod fixtures;
use fixtures::{csv, Fixture, ROW};

#[test]
fn rechaza_rutas_peligrosas_incluso_en_archivos_auxiliares() {
    for name in [
        "../escape.txt",
        "nested/../../escape.txt",
        "/absolute.txt",
        "C:/escape.txt",
        "C:\\escape.txt",
        "..\\escape.txt",
        "\\\\server\\file",
    ] {
        let fixture = Fixture::new();
        fixture.zip(
            "2026-07-29.zip",
            &[("NCU_dia.csv", &csv(ROW)), (name, "auxiliar")],
        );
        let error = fixture.run().unwrap_err().to_string();
        assert!(error.contains("Entrada insegura"), "{name}: {error}");
        assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
    }
}

#[test]
fn rechaza_enlaces_dentro_del_zip_aunque_no_sean_csv() {
    let fixture = Fixture::new();
    let mut zip = ZipWriter::new(File::create(fixture.input.join("2026-07-29.zip")).unwrap());
    zip.add_symlink("notas.txt", "../fuera", SimpleFileOptions::default())
        .unwrap();
    zip.finish().unwrap();
    assert!(fixture
        .run()
        .unwrap_err()
        .to_string()
        .contains("Entrada insegura"));
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
}

#[test]
fn rechaza_identidades_que_no_son_componentes_de_carpeta() {
    let fixture = Fixture::new();
    for invalid in ["", ".", "..", "../P", "P/N", "P\\N", "/absoluto"] {
        assert!(ingest_directory(&fixture.input, &fixture.output, invalid, "N").is_err());
        assert!(ingest_directory(&fixture.input, &fixture.output, "P", invalid).is_err());
    }
    assert_eq!(fs::read_dir(&fixture.output).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn permite_la_raiz_enlazada_pero_no_enlaces_en_ninguna_particion() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", &csv(ROW))]);
    let alias = fixture.temp.path().join("output_alias");
    symlink(&fixture.output, &alias).unwrap();
    assert_eq!(
        ingest_directory(&fixture.input, &alias, "PLANTA", "NCU_1")
            .unwrap()
            .rows,
        1
    );
    assert!(fixture.target("ncu_telemetry", "2026-07-29").is_file());

    let components = ["ncu_telemetry", "PLANTA", "NCU_1", "2026", "07", "29"];
    for index in 0..components.len() {
        let fixture = Fixture::new();
        fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", &csv(ROW))]);
        let outside = fixture.temp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let mut parent = fixture.output.clone();
        for component in &components[..index] {
            parent.push(component);
        }
        fs::create_dir_all(&parent).unwrap();
        symlink(&outside, parent.join(components[index])).unwrap();
        assert!(fixture
            .run()
            .unwrap_err()
            .to_string()
            .contains("partición inseguro"));
        assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
    }
}

#[cfg(unix)]
#[test]
fn no_sobrescribe_destinos_enlazados_ni_directorios() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new();
    fixture.zip("2026-07-29.zip", &[("NCU_dia.csv", &csv(ROW))]);
    let outside = fixture.temp.path().join("outside.parquet");
    fs::write(&outside, b"protegido").unwrap();
    let target = fixture.target("ncu_telemetry", "2026-07-29");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    symlink(&outside, &target).unwrap();
    assert!(fixture.run().is_err());
    assert_eq!(fs::read(&outside).unwrap(), b"protegido");
    fs::remove_file(&target).unwrap();
    fs::create_dir(&target).unwrap();
    assert!(fixture.run().is_err());
    assert!(target.is_dir());
}
