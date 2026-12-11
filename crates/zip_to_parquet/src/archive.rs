use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};

use mini_nube_csv::CsvFileType;
use zip::ZipArchive;

use crate::ZipToParquetError;

// MARK: Extracción segura

pub(crate) fn with_extracted<T>(
    path: &Path,
    process: impl FnOnce(&Path) -> Result<T, ZipToParquetError>,
) -> Result<T, ZipToParquetError> {
    let extraction = tempfile::Builder::new()
        .prefix("mini-nube-zip-")
        .tempdir()?;
    let result = extract(path, extraction.path()).and_then(|()| process(extraction.path()));
    // Intentar la limpieza tanto en éxito como en error, preservando el primer
    // error de procesamiento si también falla la limpieza.
    let cleanup = extraction.close();
    let value = result?;
    cleanup?;
    Ok(value)
}

/// El destino es una carpeta temporal exclusiva, creada por el llamador.
/// No se crean enlaces ni se restauran permisos procedentes del ZIP.
pub(crate) fn extract(path: &Path, destination: &Path) -> Result<(), ZipToParquetError> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let relative = safe_entry_path(entry.name())?;
        if entry.is_symlink() {
            return Err(ZipToParquetError::UnsafeEntry(entry.name().to_owned()));
        }
        let target = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            // No sobrescribir entradas previas ni seguir enlaces inesperados.
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target)?;
            io::copy(&mut entry, &mut output)?;
        }
    }
    Ok(())
}

fn safe_entry_path(name: &str) -> Result<PathBuf, ZipToParquetError> {
    // También se comprueban separadores y unidades Windows en hosts Linux.
    let portable = name.replace('\\', "/");
    let path = Path::new(&portable);
    if portable.is_empty()
        || portable.contains('\0')
        || portable.as_bytes().get(1) == Some(&b':')
        || path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(ZipToParquetError::UnsafeEntry(name.to_owned()));
    }
    Ok(path.to_path_buf())
}

// MARK: Inventario y orden de los CSV de la raíz

pub(crate) struct CsvFile {
    pub path: PathBuf,
    pub kind: CsvFileType,
}

impl CsvFile {
    fn order(&self) -> (u8, &str) {
        match &self.kind {
            CsvFileType::Ncu => (0, ""),
            CsvFileType::NcuEventLog => (1, ""),
            CsvFileType::NcuSensors => (2, ""),
            CsvFileType::Tcu { tcu_id } => (3, tcu_id),
            CsvFileType::Hsu { hsu_id } => (4, hsu_id),
        }
    }
}

pub(crate) fn csv_files(root: &Path) -> Result<Vec<CsvFile>, ZipToParquetError> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_file()
            || !entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("csv"))
        {
            continue;
        }
        if let Some(kind) = entry
            .file_name()
            .to_str()
            .and_then(CsvFileType::detect_from_filename)
        {
            files.push(CsvFile {
                path: entry.path(),
                kind,
            });
        }
    }
    files.sort_by(|a, b| a.order().cmp(&b.order()));
    for pair in files.windows(2) {
        if pair[0].kind == pair[1].kind {
            return Err(ZipToParquetError::DuplicateCsv(format!(
                "{:?}",
                pair[0].kind
            )));
        }
    }
    if files.is_empty() {
        return Err(ZipToParquetError::NoRecognizedCsv);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limpia_la_extraccion_en_exito_y_error_sin_tocar_archivos_ajenos() {
        let parent = tempfile::tempdir().unwrap();
        let source = parent.path().join("source.zip");
        let mut writer = zip::ZipWriter::new(File::create(&source).unwrap());
        writer
            .start_file("notas.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut writer, b"auxiliar").unwrap();
        writer.finish().unwrap();
        let unrelated = parent.path().join("ajeno.tmp");
        fs::write(&unrelated, b"ajeno").unwrap();
        for fail in [false, true] {
            let mut extracted = PathBuf::new();
            let result = with_extracted(&source, |root| {
                extracted = root.to_path_buf();
                assert_eq!(fs::read(root.join("notas.txt"))?, b"auxiliar");
                if fail {
                    Err(ZipToParquetError::NoRecognizedCsv)
                } else {
                    Ok(())
                }
            });
            assert_eq!(result.is_err(), fail);
            assert!(!extracted.exists());
            assert_eq!(fs::read(&unrelated).unwrap(), b"ajeno");
        }
    }
}
