use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDate};

use crate::ZipToParquetError;

// MARK: Validación de raíz e identidad

pub(crate) fn validate_identity(value: &str, label: &str) -> Result<(), ZipToParquetError> {
    if value.is_empty() || value == "." || value == ".." || value.contains(['/', '\\']) {
        return Err(ZipToParquetError::InvalidOutput(format!(
            "{label} no válido: {value:?}"
        )));
    }
    Ok(())
}

pub(crate) fn output_root(path: &Path) -> Result<PathBuf, ZipToParquetError> {
    if !fs::metadata(path)?.is_dir() {
        return Err(ZipToParquetError::InvalidOutput(format!(
            "no es un directorio: {}",
            path.display()
        )));
    }
    // La raíz puede ser un enlace; se fija su destino antes de crear particiones.
    Ok(fs::canonicalize(path)?)
}

// MARK: Particiones y publicación por fichero

fn ensure_directory(path: &Path) -> Result<(), ZipToParquetError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            Err(ZipToParquetError::InvalidOutput(format!(
                "directorio de partición inseguro: {}",
                path.display()
            )))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(fs::create_dir(path)?),
        Err(error) => Err(error.into()),
    }
}

fn partition_directory(
    root: &Path,
    kind: &str,
    plant: &str,
    ncu: &str,
    date: NaiveDate,
) -> Result<PathBuf, ZipToParquetError> {
    let mut directory = root.to_path_buf();
    for component in [
        kind.to_owned(),
        plant.to_owned(),
        ncu.to_owned(),
        format!("{:04}", date.year()),
        format!("{:02}", date.month()),
        format!("{:02}", date.day()),
    ] {
        directory.push(component);
        ensure_directory(&directory)?;
    }
    Ok(directory)
}

fn reject_non_file(path: &Path) -> Result<(), ZipToParquetError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            Err(ZipToParquetError::InvalidOutput(format!(
                "fichero de salida inseguro: {}",
                path.display()
            )))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// El temporal tiene nombre exclusivo y se crea sin seguir enlaces. El rename
/// en el mismo directorio publica el fichero cerrado sin borrar antes el anterior.
pub(crate) fn write_partition(
    root: &Path,
    kind: &str,
    plant: &str,
    ncu: &str,
    date: NaiveDate,
    write: impl FnOnce(&Path) -> Result<(), ZipToParquetError>,
) -> Result<(), ZipToParquetError> {
    let directory = partition_directory(root, kind, plant, ncu, date)?;
    let target = directory.join("data.parquet");
    reject_non_file(&target)?;
    let temporary = tempfile::Builder::new()
        .prefix(".data.parquet-")
        .suffix(".tmp")
        .tempfile_in(&directory)?;
    let result = write(temporary.path()).and_then(|()| {
        // Revalidar después de escribir antes de sustituir el destino.
        partition_directory(root, kind, plant, ncu, date)?;
        reject_non_file(&target)?;
        reject_non_file(temporary.path())
    });
    if let Err(error) = result {
        // Se intenta limpiar incluso si la conversión falla; se preserva el error original.
        let _ = temporary.close();
        return Err(error);
    }
    temporary.persist(&target).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn rechaza_un_temporal_sustituido_por_un_enlace() {
        let temp = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 7, 29).unwrap();
        let outside = temp.path().join("outside");
        fs::write(&outside, b"protegido").unwrap();
        let result = write_partition(temp.path(), "ncu_telemetry", "P", "N", date, |path| {
            fs::remove_file(path)?;
            std::os::unix::fs::symlink(&outside, path)?;
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&outside).unwrap(), b"protegido");
        let directory = partition_directory(temp.path(), "ncu_telemetry", "P", "N", date).unwrap();
        assert_eq!(fs::read_dir(directory).unwrap().count(), 0);
    }

    #[test]
    fn fallo_despues_de_escribir_no_publica_y_limpia_solo_su_temporal() {
        let temp = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 7, 29).unwrap();
        let directory = partition_directory(temp.path(), "ncu_telemetry", "P", "N", date).unwrap();
        let target = directory.join("data.parquet");
        let unrelated = directory.join(".data.parquet-ajeno.tmp");
        fs::write(&target, b"anterior").unwrap();
        fs::write(&unrelated, b"ajeno").unwrap();
        let result = write_partition(temp.path(), "ncu_telemetry", "P", "N", date, |path| {
            fs::write(path, b"incompleto")?;
            Err(std::io::Error::other("fallo inyectado").into())
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&target).unwrap(), b"anterior");
        assert_eq!(fs::read(&unrelated).unwrap(), b"ajeno");
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);

        fs::remove_file(&target).unwrap();
        let result = write_partition(temp.path(), "ncu_telemetry", "P", "N", date, |path| {
            fs::write(path, b"incompleto")?;
            Err(std::io::Error::other("fallo inyectado").into())
        });
        assert!(result.is_err());
        assert!(!target.exists());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
    }
}
