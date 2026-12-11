//! Conversión de ZIPs diarios a Parquet sin una base SQLite intermedia.
//!
//! Se convierten estado, eventos y sensores NCU y telemetría TCU y HSU.
//! Los equipos TCU y HSU se escriben incrementalmente, un CSV cada vez.

use std::path::Path;

use mini_nube_csv::CsvFileType;

mod archive;
mod conversion;
mod directory;
mod error;
mod event_log;
mod hsu;
mod ncu;
mod output;
mod sensor;
mod tcu;

pub use error::ZipToParquetError;

// MARK: Resultado público

#[derive(Debug, Default, PartialEq, Eq)]
pub struct IngestSummary {
    /// ZIPs procesados correctamente, incluidos los que no aportan filas.
    pub zip_files: usize,
    pub parquet_files: usize,
    /// Filas publicadas después de resolver duplicados.
    pub rows: usize,
}

// MARK: Orquestación de directorio y ZIP

/// Procesa solo los ZIPs `YYYY-MM-DD.zip` de la raíz, por fecha ascendente.
///
/// La raíz de salida debe existir. Se detiene ante el primer error, sin revertir
/// los Parquet ya publicados. Cada tipo sustituye su fichero solo al terminarlo
/// correctamente; tipos ausentes o sin registros conservan sus salidas previas.
pub fn ingest_directory(
    input_dir: impl AsRef<Path>,
    output_dir: impl AsRef<Path>,
    plant_id: &str,
    ncu_id: &str,
) -> Result<IngestSummary, ZipToParquetError> {
    output::validate_identity(plant_id, "plant_id")?;
    output::validate_identity(ncu_id, "ncu_id")?;
    let root = output::output_root(output_dir.as_ref())?;
    let files = directory::select_zips(input_dir.as_ref())?;
    let mut total = IngestSummary::default();
    for file in files {
        let summary = ingest_zip(&file, &root, plant_id, ncu_id).map_err(|source| {
            ZipToParquetError::ProcessingZip {
                path: file.path,
                source: Box::new(source),
            }
        })?;
        total.zip_files += summary.zip_files;
        total.parquet_files += summary.parquet_files;
        total.rows += summary.rows;
    }
    Ok(total)
}

fn ingest_zip(
    file: &directory::DailyZip,
    output: &Path,
    plant: &str,
    ncu: &str,
) -> Result<IngestSummary, ZipToParquetError> {
    archive::with_extracted(&file.path, |extraction| {
        let csv_files = archive::csv_files(extraction)?;
        let mut total = IngestSummary {
            zip_files: 1,
            ..IngestSummary::default()
        };
        // El inventario ya está ordenado por tipo y equipo. Agrupar por variante
        // permite mantener un único escritor abierto por conjunto TCU o HSU.
        for group in csv_files
            .chunk_by(|a, b| std::mem::discriminant(&a.kind) == std::mem::discriminant(&b.kind))
        {
            let csv = &group[0];
            let summary = match &csv.kind {
                CsvFileType::Ncu => ncu::convert(&csv.path, output, plant, ncu, file.date)?,
                CsvFileType::NcuEventLog => {
                    event_log::convert(&csv.path, output, plant, ncu, file.date)?
                }
                CsvFileType::NcuSensors => {
                    sensor::convert(&csv.path, output, plant, ncu, file.date)?
                }
                CsvFileType::Tcu { .. } => {
                    let devices = group.iter().filter_map(|csv| match &csv.kind {
                        CsvFileType::Tcu { tcu_id } => Some((csv.path.as_path(), tcu_id.as_str())),
                        _ => None,
                    });
                    tcu::convert(devices, output, plant, ncu, file.date)?
                }
                CsvFileType::Hsu { .. } => {
                    let devices = group.iter().filter_map(|csv| match &csv.kind {
                        CsvFileType::Hsu { hsu_id } => Some((csv.path.as_path(), hsu_id.as_str())),
                        _ => None,
                    });
                    hsu::convert(devices, output, plant, ncu, file.date)?
                }
            };
            total.parquet_files += summary.parquet_files;
            total.rows += summary.rows;
        }
        Ok(total)
    })
}
