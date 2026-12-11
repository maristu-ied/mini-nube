use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use mini_nube_zip_to_parquet::ingest_directory;

/// Convierte ZIPs diarios a Parquet: estado, eventos y sensores NCU y telemetría TCU y HSU.
#[derive(Debug, Parser)]
#[command(author, version, about)]
struct Args {
    /// Directorio de ZIPs YYYY-MM-DD.zip; no se recorren subdirectorios.
    #[arg(long)]
    input_dir: PathBuf,

    /// Directorio raíz de salida, que debe existir previamente.
    #[arg(long)]
    output_dir: PathBuf,

    /// Identificador de planta común a todos los ZIPs.
    #[arg(long)]
    plant_id: String,

    /// Identificador de NCU común a todos los ZIPs.
    #[arg(long)]
    ncu_id: String,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let summary = ingest_directory(
        args.input_dir,
        args.output_dir,
        &args.plant_id,
        &args.ncu_id,
    )?;
    println!(
        "Ingesta finalizada. ZIP procesados: {}; Parquet generados: {}; filas: {}",
        summary.zip_files, summary.parquet_files, summary.rows,
    );
    Ok(())
}
