use std::path::Path;

use rusqlite::Connection;
use walkdir::WalkDir;

use crate::error::IngestError;
use crate::file::ingest_file_internal;

/// Escanea `plant_folder` y sus subcarpetas recursivamente, ingestando cada CSV.
pub fn ingest_directory(
    conn: &mut Connection,
    plant_folder: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
    skip_files_already_inserted: bool,
) -> Result<usize, IngestError> {
    let plant_path = plant_folder.as_ref();
    println!("Escaneando carpeta: {}", plant_path.display());

    let mut csv_files: Vec<_> = WalkDir::new(plant_path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("csv"))
        })
        .map(|e| e.into_path())
        .collect();

    csv_files.sort();
    println!("Archivos CSV encontrados: {}", csv_files.len());

    let mut total_rows = 0;
    let force = !skip_files_already_inserted;

    for csv_path in csv_files {
        // el hash del fichero decide si se omite o se reingesta; force lo ignora
        total_rows += ingest_file_internal(conn, &csv_path, plant_id, ncu_id, force)?;
    }

    Ok(total_rows)
}
